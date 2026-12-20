use crate::domain::{cookie_values, CookieHelpers, HelperHost, SameSite};

/// How long a failed helper waits before a navigation may run it again.
pub const HELPER_RETRY_MS: u64 = 30_000;
/// How long the desk waits for the host to report the end of an apply
/// before a navigation may start a new run. The host always reports; this
/// is an end the desk reaches on its own if a report is lost.
pub const APPLY_LIMIT_MS: u64 = 300_000;

/// One helper run, named by the desk. Ids never repeat in one desk.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct RunId(u64);

impl RunId {
    /// The number, for a channel back to the desk.
    pub fn get(self) -> u64 {
        self.0
    }

    /// Rebuild an id the desk handed out.
    pub fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

/// Why a run did not produce a token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunFault {
    /// The command path is not a file.
    Missing,
    /// The process did not start.
    Spawn,
    /// The process ran past the timeout and was stopped.
    Timeout,
    /// The process exited with a failure status.
    Exit,
    /// The output was not one valid `name=value` line per declared cookie.
    Output,
    /// See [`ApplyFault::NotSet`].
    NotSet,
    /// See [`ApplyFault::NotStored`].
    NotStored,
}

impl RunFault {
    /// The word written to the audit line and shown in Settings.
    pub fn code(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Spawn => "spawn",
            Self::Timeout => "timeout",
            Self::Exit => "exit",
            Self::Output => "output",
            Self::NotSet => "notSet",
            Self::NotStored => "notStored",
        }
    }
}

/// Why the host could not keep an accepted run's cookies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyFault {
    /// An audit line could not be written, no kept-profile store was open,
    /// or the store refused a cookie with an error.
    NotSet,
    /// The store reported success, but a cookie read back was missing,
    /// different, or given to a subdomain.
    NotStored,
}

impl ApplyFault {
    /// The run fault Settings and the audit line show.
    pub fn code(self) -> RunFault {
        match self {
            Self::NotSet => RunFault::NotSet,
            Self::NotStored => RunFault::NotStored,
        }
    }
}

/// A run the host should start now.
#[derive(Clone, Eq, PartialEq)]
pub struct HelperRun {
    /// The id to send back with the result.
    pub run: RunId,
    /// The absolute command.
    pub command: String,
    /// Its arguments.
    pub args: Vec<String>,
}

impl std::fmt::Debug for HelperRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HelperRun")
            .field("run", &self.run)
            .field("command", &self.command)
            .field("args", &self.args.len())
            .finish()
    }
}

/// What a navigation asks of the host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Navigated {
    /// No helper serves this navigation, or its token is still fresh.
    Nothing,
    /// A run is already going; this view will be reloaded with the others.
    Waiting,
    /// Start this run. The navigation itself goes ahead.
    Start(HelperRun),
}

/// One cookie of an injection. Its value is never logged.
#[derive(Clone, Eq, PartialEq)]
pub struct InjectedCookie {
    /// The cookie name.
    pub name: String,
    /// The cookie value.
    pub value: String,
    /// The cookie's `SameSite`.
    pub same_site: SameSite,
    /// The cookie's `HttpOnly`.
    pub http_only: bool,
}

impl std::fmt::Debug for InjectedCookie {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InjectedCookie")
            .field("name", &self.name)
            .field("value", &"<redacted>")
            .finish()
    }
}

/// Every cookie to set on every host before reloading the views that waited.
/// All of them are set, or none stays.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Injection<S> {
    /// The run that made it.
    pub run: RunId,
    /// The hosts that receive every cookie, each host-only.
    pub hosts: Vec<HelperHost>,
    /// The declared cookies with this run's values, in declared order.
    pub cookies: Vec<InjectedCookie>,
    /// How long the cookies live, in seconds.
    pub max_age: u32,
    /// The views to reload once, if each is still on one of `hosts`.
    pub waiting: Vec<S>,
}

/// What a finished run asks of the host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Finished<S> {
    /// The run is not the one the desk holds. Nothing is set or reloaded.
    Stale,
    /// Write the audit lines, set every cookie, read them back, then tell
    /// the desk [`HelperDesk::applied`] or [`HelperDesk::not_applied`].
    Inject(Injection<S>),
    /// Write the audit lines. Nothing is set or reloaded.
    Failed {
        /// The hosts the helper serves.
        hosts: Vec<HelperHost>,
        /// The declared cookie names.
        names: Vec<String>,
        /// Why.
        fault: RunFault,
    },
}

/// One helper as Settings shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HelperStatus {
    /// The hosts, in file order.
    pub hosts: Vec<String>,
    /// The absolute command, for the host to check it is present.
    pub command: String,
    /// The last run's fault, until a run succeeds.
    pub last_fault: Option<RunFault>,
}

#[derive(Clone, Debug)]
enum Phase<S> {
    Cold,
    Running {
        run: RunId,
        waiting: Vec<S>,
    },
    /// The host is putting this run's cookies in the store. Views that
    /// navigate meanwhile wait for the end of the apply.
    Applying {
        run: RunId,
        waiting: Vec<S>,
        since: u64,
    },
    Fresh {
        until: u64,
    },
    Failed {
        until: u64,
    },
}

#[derive(Clone, Debug)]
struct Slot<S> {
    phase: Phase<S>,
    last_fault: Option<RunFault>,
}

/// The one owner of each helper's cache, run and waiting views.
///
/// Time is passed in as milliseconds on a clock the caller reads; the desk
/// never reads one.
#[derive(Clone, Debug)]
pub struct HelperDesk<S> {
    helpers: CookieHelpers,
    slots: Vec<Slot<S>>,
    next_run: u64,
}

impl<S: Clone + Eq> Default for HelperDesk<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Clone + Eq> HelperDesk<S> {
    /// A desk with no helpers.
    pub fn new() -> Self {
        Self {
            helpers: CookieHelpers::empty(),
            slots: Vec::new(),
            next_run: 1,
        }
    }

    /// Use a new helper list. Every helper starts cold, and every run in
    /// flight becomes stale.
    pub fn replace(&mut self, helpers: CookieHelpers) {
        self.slots = helpers
            .helpers()
            .iter()
            .map(|_| Slot {
                phase: Phase::Cold,
                last_fault: None,
            })
            .collect();
        self.helpers = helpers;
    }

    /// Whether any helper is configured.
    pub fn is_empty(&self) -> bool {
        self.helpers.helpers().is_empty()
    }

    /// A view of the kept profile navigates to `url` at `now`.
    pub fn navigate(&mut self, surface: S, url: &str, now: u64) -> Navigated {
        let Some(index) = self.helper_for(url) else {
            return Navigated::Nothing;
        };
        let slot = &mut self.slots[index];
        let lost = matches!(slot.phase, Phase::Applying { since, .. }
            if now >= since.saturating_add(APPLY_LIMIT_MS));
        match &mut slot.phase {
            Phase::Running { waiting, .. } | Phase::Applying { waiting, .. } if !lost => {
                if !waiting.contains(&surface) {
                    waiting.push(surface);
                }
                Navigated::Waiting
            }
            Phase::Fresh { until } | Phase::Failed { until } if now < *until => Navigated::Nothing,
            phase => {
                // Views that waited on an apply that never reported wait on
                // the new run instead.
                let mut waiting = match phase {
                    Phase::Applying { waiting, .. } => std::mem::take(waiting),
                    _ => Vec::new(),
                };
                if !waiting.contains(&surface) {
                    waiting.push(surface);
                }
                let run = RunId(self.next_run);
                self.next_run += 1;
                slot.phase = Phase::Running { run, waiting };
                let helper = &self.helpers.helpers()[index];
                Navigated::Start(HelperRun {
                    run,
                    command: helper.command().to_owned(),
                    args: helper.args().to_vec(),
                })
            }
        }
    }

    /// The run `run` ended with `output` at `now`.
    pub fn finished(
        &mut self,
        run: RunId,
        output: Result<&[u8], RunFault>,
        now: u64,
    ) -> Finished<S> {
        let Some(index) = self.running(run) else {
            return Finished::Stale;
        };
        let helper = self.helpers.helpers()[index].clone();
        let slot = &mut self.slots[index];
        let Phase::Running { waiting, .. } = std::mem::replace(&mut slot.phase, Phase::Cold) else {
            return Finished::Stale;
        };
        match output.and_then(|bytes| {
            cookie_values(helper.cookies(), bytes)
                .map(|values| {
                    values
                        .into_iter()
                        .map(|(cookie, value)| InjectedCookie {
                            name: cookie.name().to_owned(),
                            value,
                            same_site: cookie.same_site(),
                            http_only: cookie.http_only(),
                        })
                        .collect::<Vec<_>>()
                })
                .ok_or(RunFault::Output)
        }) {
            Ok(cookies) => {
                slot.phase = Phase::Applying {
                    run,
                    waiting: Vec::new(),
                    since: now,
                };
                Finished::Inject(Injection {
                    run,
                    hosts: helper.hosts().to_vec(),
                    cookies,
                    max_age: helper.cache_seconds(),
                    waiting,
                })
            }
            Err(fault) => {
                slot.phase = Phase::Failed {
                    until: now.saturating_add(HELPER_RETRY_MS),
                };
                slot.last_fault = Some(fault);
                Finished::Failed {
                    hosts: helper.hosts().to_vec(),
                    names: helper
                        .cookies()
                        .iter()
                        .map(|cookie| cookie.name().to_owned())
                        .collect(),
                    fault,
                }
            }
        }
    }

    /// The host kept every cookie of `run` at `now`. The token is fresh for
    /// the cache time. Returns the views that navigated during the apply,
    /// to reload with the injection's own, or `None` when the helper list
    /// changed during the apply: then nothing is reloaded.
    pub fn applied(&mut self, run: RunId, now: u64) -> Option<Vec<S>> {
        let index = self.applying(run)?;
        let cache = u64::from(self.helpers.helpers()[index].cache_seconds()) * 1000;
        let slot = &mut self.slots[index];
        let Phase::Applying { waiting, .. } = std::mem::replace(
            &mut slot.phase,
            Phase::Fresh {
                until: now.saturating_add(cache),
            },
        ) else {
            return None;
        };
        slot.last_fault = None;
        Some(waiting)
    }

    /// The host could not write an audit line or keep every cookie of
    /// `run`. The helper counts as failed, so the next navigation after the
    /// retry time runs it again. Nothing is reloaded.
    pub fn not_applied(&mut self, run: RunId, fault: ApplyFault, now: u64) {
        if let Some(index) = self.applying(run) {
            let slot = &mut self.slots[index];
            slot.phase = Phase::Failed {
                until: now.saturating_add(HELPER_RETRY_MS),
            };
            slot.last_fault = Some(fault.code());
        }
    }

    /// Each helper, for Settings.
    pub fn status(&self) -> Vec<HelperStatus> {
        self.helpers
            .helpers()
            .iter()
            .zip(&self.slots)
            .map(|(helper, slot)| HelperStatus {
                hosts: helper
                    .hosts()
                    .iter()
                    .map(|host| host.as_str().to_owned())
                    .collect(),
                command: helper.command().to_owned(),
                last_fault: slot.last_fault,
            })
            .collect()
    }

    fn helper_for(&self, url: &str) -> Option<usize> {
        let parsed = url::Url::parse(url).ok()?;
        if parsed.scheme() != "https" {
            return None;
        }
        self.helpers.for_host(parsed.host_str()?)
    }

    fn applying(&self, run: RunId) -> Option<usize> {
        self.slots.iter().position(
            |slot| matches!(&slot.phase, Phase::Applying { run: held, .. } if *held == run),
        )
    }

    fn running(&self, run: RunId) -> Option<usize> {
        self.slots.iter().position(
            |slot| matches!(&slot.phase, Phase::Running { run: held, .. } if *held == run),
        )
    }
}
