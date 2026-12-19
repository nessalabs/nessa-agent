use nessa_browser_policy_core::{
    desk_finished, desk_not_set, slot_navigate, HelperSlot, SlotFinished, SlotNavigated,
};
pub use nessa_browser_policy_core::{RunFault, RunId, HELPER_RETRY_MS};

use crate::domain::{cookie_value, CookieHelper, CookieHelpers, HelperHost};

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

/// A token to set before reloading the views that waited.
#[derive(Clone, Eq, PartialEq)]
pub struct Injection<S> {
    /// The run that made it.
    pub run: RunId,
    /// The hosts that receive it, each host-only.
    pub hosts: Vec<HelperHost>,
    /// The cookie name.
    pub name: String,
    /// The cookie value. Never logged.
    pub value: String,
    /// The cookie's `SameSite`.
    pub same_site: crate::domain::SameSite,
    /// The cookie's `HttpOnly`.
    pub http_only: bool,
    /// How long the cookie lives, in seconds.
    pub max_age: u32,
    /// The views to reload once, if each is still on one of `hosts`.
    pub waiting: Vec<S>,
}

impl<S> std::fmt::Debug for Injection<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Injection")
            .field("run", &self.run)
            .field("hosts", &self.hosts)
            .field("name", &self.name)
            .field("value", &"<redacted>")
            .finish()
    }
}

/// What a finished run asks of the host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Finished<S> {
    /// The run is not the one the desk holds. Nothing is set or reloaded.
    Stale,
    /// Write the audit line, set the cookie, then reload the waiting views.
    Inject(Injection<S>),
    /// Write the audit line. Nothing is set or reloaded.
    Failed {
        /// The hosts the helper serves.
        hosts: Vec<HelperHost>,
        /// The cookie name.
        name: String,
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

/// The one owner of each helper's cache, run and waiting views.
///
/// Time is passed in as milliseconds on a clock the caller reads; the desk
/// never reads one.
#[derive(Clone, Debug)]
pub struct HelperDesk<S> {
    helpers: CookieHelpers,
    slots: Vec<HelperSlot<Vec<S>>>,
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
            .map(|_| HelperSlot::cold())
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
        match slot_navigate(&mut self.slots[index], surface, now, &mut self.next_run) {
            SlotNavigated::Nothing => Navigated::Nothing,
            SlotNavigated::Waiting => Navigated::Waiting,
            SlotNavigated::Start(run) => {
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
        let outcome = output.and_then(|bytes| cookie_value(bytes).ok_or(RunFault::Output));
        let helpers = self.helpers.helpers();
        match desk_finished(
            &mut self.slots,
            run,
            outcome,
            |index| helpers[index].cache_seconds(),
            now,
        ) {
            SlotFinished::Stale => Finished::Stale,
            SlotFinished::Inject {
                index,
                run,
                value,
                waiting,
            } => Finished::Inject(injection(&helpers[index], run, value, waiting)),
            SlotFinished::Failed { index, fault } => {
                let helper = &helpers[index];
                Finished::Failed {
                    hosts: helper.hosts().to_vec(),
                    name: helper.cookie().name().to_owned(),
                    fault,
                }
            }
        }
    }

    /// The host could not write the audit line or set the cookie for `run`.
    /// The helper counts as failed, so the next navigation after the retry
    /// time runs it again.
    pub fn not_set(&mut self, run: RunId, now: u64) {
        desk_not_set(&mut self.slots, run, now);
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
                last_fault: slot.last_fault(),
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
}

fn injection<S>(helper: &CookieHelper, run: RunId, value: String, waiting: Vec<S>) -> Injection<S> {
    Injection {
        run,
        hosts: helper.hosts().to_vec(),
        name: helper.cookie().name().to_owned(),
        value,
        same_site: helper.cookie().same_site(),
        http_only: helper.cookie().http_only(),
        max_age: helper.cache_seconds(),
        waiting,
    }
}
