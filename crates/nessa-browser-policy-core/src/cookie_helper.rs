/// Most helpers one enterprise file may list.
pub const MAX_COOKIE_HELPERS: usize = 8;
/// Most exact hosts one helper may list.
pub const MAX_HELPER_HOSTS: usize = 8;
/// Most arguments one helper may pass.
pub const MAX_HELPER_ARGS: usize = 16;
/// Longest argument, in bytes.
pub const MAX_HELPER_ARG_BYTES: usize = 256;
/// Longest command path, in bytes.
pub const MAX_HELPER_COMMAND_BYTES: usize = 1024;
/// Longest cookie name, in bytes.
pub const MAX_COOKIE_NAME_BYTES: usize = 128;
/// Longest token a helper may print, in bytes.
pub const MAX_COOKIE_VALUE_BYTES: usize = 4096;
/// Shortest cache a helper may ask for, in seconds.
pub const MIN_CACHE_SECONDS: u32 = 30;
/// Longest cache a helper may ask for, in seconds.
pub const MAX_CACHE_SECONDS: u32 = 86_400;
/// How long a failed helper waits before a navigation may run it again.
pub const HELPER_RETRY_MS: u64 = 30_000;

/// How the cookie is sent across sites.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum SameSite {
    /// Sent on every request, including from other sites.
    None,
    /// Sent on top-level navigations from other sites.
    Lax,
    /// Sent only from the same site.
    Strict,
}

/// The cookie a helper's output becomes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HelperCookie {
    name: String,
    same_site: SameSite,
    http_only: bool,
}

impl HelperCookie {
    /// A cookie name of RFC 6265 token characters, up to
    /// [`MAX_COOKIE_NAME_BYTES`].
    pub fn new(name: &str, same_site: SameSite, http_only: bool) -> Option<Self> {
        if !is_valid_cookie_name(name.as_bytes()) {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            same_site,
            http_only,
        })
    }

    /// The cookie name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The `SameSite` attribute.
    pub fn same_site(&self) -> SameSite {
        self.same_site
    }

    /// Whether page scripts are kept from reading it.
    pub fn http_only(&self) -> bool {
        self.http_only
    }
}

/// Validate a cookie name as 1..=[`MAX_COOKIE_NAME_BYTES`] RFC 6265 token bytes.
pub fn is_valid_cookie_name(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= MAX_COOKIE_NAME_BYTES && name.iter().copied().all(token_byte)
}

/// Validate a helper's stdout as a cookie value slice: one trailing `\n` or `\r\n`
/// is removed, and what is left must be 1 to [`MAX_COOKIE_VALUE_BYTES`] cookie-octet bytes.
pub fn validate_cookie_value(output: &[u8]) -> Option<&[u8]> {
    let mut end = output.len();
    if end > 0 && output[end - 1] == b'\n' {
        end -= 1;
    }
    if end > 0 && output[end - 1] == b'\r' {
        end -= 1;
    }
    let trimmed = &output[..end];
    if trimmed.is_empty() || trimmed.len() > MAX_COOKIE_VALUE_BYTES {
        return None;
    }
    let mut index = 0;
    while index < trimmed.len() {
        if !cookie_octet(trimmed[index]) {
            return None;
        }
        index += 1;
    }
    Some(trimmed)
}

/// The helper's stdout as a cookie value: one trailing line end is removed,
/// and what is left must be 1 to [`MAX_COOKIE_VALUE_BYTES`] cookie-octet
/// bytes.
pub fn cookie_value(output: &[u8]) -> Option<String> {
    let trimmed = validate_cookie_value(output)?;
    String::from_utf8(trimmed.to_vec()).ok()
}

/// Whether `command` is an absolute Unix or Windows command path without NUL bytes.
pub fn absolute_command(command: &str) -> bool {
    if command.is_empty() || command.len() > MAX_HELPER_COMMAND_BYTES || command.contains('\0') {
        return false;
    }
    let unix = command.starts_with('/');
    let bytes = command.as_bytes();
    let windows = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    unix || windows
}

/// Whether `byte` is an RFC 6265 token byte.
pub fn token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

/// Whether `byte` is an RFC 6265 cookie-octet.
pub const fn cookie_octet(byte: u8) -> bool {
    matches!(
        byte,
        0x21 | 0x23..=0x2B | 0x2D..=0x3A | 0x3C..=0x5B | 0x5D..=0x7E
    )
}

/// One helper run, named by the desk. Ids never repeat in one desk.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RunId(u64);

impl RunId {
    /// The number, for a channel back to the desk.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Rebuild an id the desk handed out.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

/// Why a run did not produce a token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RunFault {
    /// The command path is not a file.
    Missing,
    /// The process did not start.
    Spawn,
    /// The process ran past the timeout and was stopped.
    Timeout,
    /// The process exited with a failure status.
    Exit,
    /// The output was empty, too long, or not cookie characters.
    Output,
    /// The audit line or the cookie store refused the token.
    NotSet,
}

impl RunFault {
    /// The word written to the audit line and shown in Settings.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Spawn => "spawn",
            Self::Timeout => "timeout",
            Self::Exit => "exit",
            Self::Output => "output",
            Self::NotSet => "notSet",
        }
    }
}

/// Deduplicated waiting-view collection used by [`HelperSlot`].
pub trait WaitingList<S>: Default {
    /// Insert `surface` if not already present. Returns `true` if inserted.
    fn push_unique(&mut self, surface: S) -> bool;

    /// Whether `surface` is currently waiting.
    fn contains_surface(&self, surface: &S) -> bool;

    /// Number of waiting surfaces.
    fn len(&self) -> usize;

    /// Whether no surfaces are waiting.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<S: Eq> WaitingList<S> for Vec<S> {
    fn push_unique(&mut self, surface: S) -> bool {
        if self.contains(&surface) {
            return false;
        }
        self.push(surface);
        true
    }

    fn contains_surface(&self, surface: &S) -> bool {
        self.contains(surface)
    }

    fn len(&self) -> usize {
        Vec::len(self)
    }
}

/// Stack-allocated fixed-capacity waiting list for allocation-free verification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedWaiting<S: Copy, const N: usize> {
    items: [Option<S>; N],
    len: usize,
}

impl<S: Copy, const N: usize> Default for FixedWaiting<S, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: Copy, const N: usize> FixedWaiting<S, N> {
    /// An empty waiting list.
    pub const fn new() -> Self {
        Self {
            items: [None; N],
            len: 0,
        }
    }

    /// Count how many slots hold `surface`.
    pub fn count(&self, surface: &S) -> usize
    where
        S: Eq,
    {
        let mut total = 0;
        let mut index = 0;
        while index < self.len {
            if let Some(item) = &self.items[index] {
                if item == surface {
                    total += 1;
                }
            }
            index += 1;
        }
        total
    }
}

impl<S: Copy + Eq, const N: usize> WaitingList<S> for FixedWaiting<S, N> {
    fn push_unique(&mut self, surface: S) -> bool {
        if self.contains_surface(&surface) {
            return false;
        }
        if self.len >= N {
            return false;
        }
        self.items[self.len] = Some(surface);
        self.len += 1;
        true
    }

    fn contains_surface(&self, surface: &S) -> bool {
        let mut index = 0;
        while index < self.len {
            if let Some(item) = &self.items[index] {
                if item == surface {
                    return true;
                }
            }
            index += 1;
        }
        false
    }

    fn len(&self) -> usize {
        self.len
    }
}

/// Lifecycle phase of a single cookie helper slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotPhase<W> {
    /// Never run, or reset by a helper-list replacement.
    Cold,
    /// A helper process is in flight with `waiting` views queued to reload once.
    Running {
        /// The active run identifier.
        run: RunId,
        /// Views waiting for this run's cookie.
        waiting: W,
    },
    /// A valid cookie was injected and stays fresh until `until` (milliseconds).
    Fresh {
        /// The run that produced the fresh cookie.
        run: RunId,
        /// Exclusive freshness deadline in milliseconds.
        until: u64,
    },
    /// The last run failed; retry is suppressed until `until` (milliseconds).
    Failed {
        /// Exclusive backoff deadline in milliseconds.
        until: u64,
    },
}

/// Pure per-helper state slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HelperSlot<W> {
    phase: SlotPhase<W>,
    last_fault: Option<RunFault>,
}

impl<W> HelperSlot<W> {
    /// A cold slot with no recorded fault.
    pub const fn cold() -> Self {
        Self {
            phase: SlotPhase::Cold,
            last_fault: None,
        }
    }

    /// Current lifecycle phase.
    pub fn phase(&self) -> &SlotPhase<W> {
        &self.phase
    }

    /// Last run fault, cleared on a successful finish.
    pub const fn last_fault(&self) -> Option<RunFault> {
        self.last_fault
    }

    /// Reset this slot to cold and clear its fault.
    pub fn reset(&mut self) {
        self.phase = SlotPhase::Cold;
        self.last_fault = None;
    }

    /// Whether this slot is currently running `run`.
    pub fn is_running(&self, run: RunId) -> bool {
        matches!(&self.phase, SlotPhase::Running { run: held, .. } if *held == run)
    }
}

/// Outcome of navigating to a slot's host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotNavigated {
    /// Token is still fresh or in failure backoff; no run starts.
    Nothing,
    /// A run is already in flight; this surface was recorded to reload with it.
    Waiting,
    /// Start a new run with this id.
    Start(RunId),
}

/// Outcome of finishing a helper run on a desk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SlotFinished<T, W> {
    /// The run id does not match any active run. Nothing is set or reloaded.
    Stale,
    /// The run succeeded; inject `value` and reload each view in `waiting` once.
    Inject {
        /// Index of the slot that finished.
        index: usize,
        /// The run id that produced the value.
        run: RunId,
        /// The validated cookie value payload.
        value: T,
        /// The deduplicated views to reload once.
        waiting: W,
    },
    /// The run failed; record `fault` and wait before retrying.
    Failed {
        /// Index of the slot that failed.
        index: usize,
        /// Why the run failed.
        fault: RunFault,
    },
}

/// Advance `slot` when `surface` navigates to its host at `now` (ms).
pub fn slot_navigate<S, W: WaitingList<S>>(
    slot: &mut HelperSlot<W>,
    surface: S,
    now: u64,
    next_run: &mut u64,
) -> SlotNavigated {
    match &mut slot.phase {
        SlotPhase::Running { waiting, .. } => {
            waiting.push_unique(surface);
            SlotNavigated::Waiting
        }
        SlotPhase::Fresh { until, .. } | SlotPhase::Failed { until } if now < *until => {
            SlotNavigated::Nothing
        }
        _ => {
            let Some(after) = next_run.checked_add(1) else {
                return SlotNavigated::Nothing;
            };
            let run = RunId(*next_run);
            *next_run = after;
            let mut waiting = W::default();
            waiting.push_unique(surface);
            slot.phase = SlotPhase::Running { run, waiting };
            SlotNavigated::Start(run)
        }
    }
}

/// Complete `run` across `slots` at `now` (ms).
///
/// If `run` is not currently active in any slot, returns [`SlotFinished::Stale`]
/// without mutating any slot.
pub fn desk_finished<W, T>(
    slots: &mut [HelperSlot<W>],
    run: RunId,
    outcome: Result<T, RunFault>,
    cache_seconds_for: impl FnOnce(usize) -> u32,
    now: u64,
) -> SlotFinished<T, W> {
    let Some(index) = slots.iter().position(|slot| slot.is_running(run)) else {
        return SlotFinished::Stale;
    };
    let slot = &mut slots[index];
    let SlotPhase::Running { waiting, .. } = core::mem::replace(&mut slot.phase, SlotPhase::Cold)
    else {
        return SlotFinished::Stale;
    };
    match outcome {
        Ok(value) => {
            let cache_ms = u64::from(cache_seconds_for(index)) * 1000;
            slot.phase = SlotPhase::Fresh {
                run,
                until: now.saturating_add(cache_ms),
            };
            slot.last_fault = None;
            SlotFinished::Inject {
                index,
                run,
                value,
                waiting,
            }
        }
        Err(fault) => {
            slot.phase = SlotPhase::Failed {
                until: now.saturating_add(HELPER_RETRY_MS),
            };
            slot.last_fault = Some(fault);
            SlotFinished::Failed { index, fault }
        }
    }
}

/// Mark a freshly-finished `run` as failed with [`RunFault::NotSet`] at `now` (ms).
///
/// Returns `true` if a matching fresh slot was transitioned to failed.
pub fn desk_not_set<W>(slots: &mut [HelperSlot<W>], run: RunId, now: u64) -> bool {
    let mut updated = false;
    for slot in slots {
        if matches!(slot.phase, SlotPhase::Fresh { run: held, .. } if held == run) {
            slot.phase = SlotPhase::Failed {
                until: now.saturating_add(HELPER_RETRY_MS),
            };
            slot.last_fault = Some(RunFault::NotSet);
            updated = true;
        }
    }
    updated
}

/// Reset every slot to cold without rewinding `next_run`, rendering all in-flight runs stale.
pub fn desk_reset<W>(slots: &mut [HelperSlot<W>]) {
    for slot in slots {
        slot.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cookie_value, desk_finished, desk_not_set, desk_reset, slot_navigate, FixedWaiting,
        HelperSlot, RunFault, RunId, SlotFinished, SlotNavigated, HELPER_RETRY_MS,
    };

    #[test]
    fn duplicate_finish_and_replace_are_stale() {
        let mut slots = [HelperSlot::<FixedWaiting<u8, 4>>::cold()];
        let mut next_run = 1;

        let SlotNavigated::Start(r1) = slot_navigate(&mut slots[0], 7, 100, &mut next_run) else {
            panic!("expected start");
        };
        assert_eq!(
            slot_navigate(&mut slots[0], 7, 105, &mut next_run),
            SlotNavigated::Waiting
        );
        let SlotFinished::Inject { waiting, .. } =
            desk_finished(&mut slots, r1, Ok(()), |_| 60, 200)
        else {
            panic!("expected inject");
        };
        assert_eq!(waiting.count(&7), 1);

        // Duplicate finish of same run must be rejected as stale.
        assert_eq!(
            desk_finished(&mut slots, r1, Ok(()), |_| 60, 250),
            SlotFinished::Stale
        );

        // Not-set transitions fresh to failed with retry backoff.
        assert!(desk_not_set(&mut slots, r1, 300));
        assert_eq!(
            slot_navigate(&mut slots[0], 7, 300 + HELPER_RETRY_MS - 1, &mut next_run),
            SlotNavigated::Nothing
        );

        // After retry window, new run starts; reset makes it stale.
        let SlotNavigated::Start(r2) =
            slot_navigate(&mut slots[0], 7, 300 + HELPER_RETRY_MS, &mut next_run)
        else {
            panic!("expected retry start");
        };
        assert_ne!(r1, r2);
        desk_reset(&mut slots);
        assert_eq!(
            desk_finished(&mut slots, r2, Ok(()), |_| 60, 40_000),
            SlotFinished::Stale
        );
        assert_eq!(
            desk_finished(
                &mut slots,
                RunId::from_raw(999),
                Err::<(), _>(RunFault::Exit),
                |_| 60,
                40_000
            ),
            SlotFinished::Stale
        );
    }

    #[test]
    fn cookie_value_trims_single_crlf() {
        assert_eq!(cookie_value(b"abc123\r\n").as_deref(), Some("abc123"));
        assert_eq!(cookie_value(b"abc123\n\n"), None);
        assert_eq!(cookie_value(b""), None);
    }
}
