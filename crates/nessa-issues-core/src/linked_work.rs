//! Pure linked-work rollup, review state, generation fencing, freshness, and budget decisions.

use crate::lifecycle::MAX_EXTERNAL;

pub const MAX_PULLS: usize = 10;
pub const MAX_CHECKS: usize = 50;
pub const MAX_LINKED_ISSUES: usize = MAX_EXTERNAL;

pub const FRESH_WHILE_RUNNING_MS: u64 = 30_000;
pub const FRESH_MS: u64 = 300_000;
pub const REFRESH_FLOOR_MS: u64 = 10_000;
pub const RATE_LIMIT_PAUSE_MS: u64 = 60_000;
pub const MAX_FETCHES: usize = 4;
pub const MAX_HELD: usize = 256;
pub const MAX_CHANGES: usize = 64;
pub const MAX_MARKED_REPOSITORIES: usize = 64;

pub type SignInMark = (u64, u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Refresh {
    Cached,
    Now,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum PullState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PullState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Draft => "draft",
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum CheckState {
    Passed,
    Failed,
    Running,
    Queued,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ReviewState {
    None,
    Unknown,
    Commented,
    Approved,
    ChangesRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct CheckSummary {
    pub any: bool,
    pub failed: bool,
    pub active: bool,
}

impl CheckSummary {
    pub fn of(states: impl IntoIterator<Item = CheckState>, whole: bool) -> Self {
        let mut summary = Self {
            active: !whole,
            ..Self::default()
        };
        for state in states {
            summary.any = true;
            match state {
                CheckState::Failed => summary.failed = true,
                CheckState::Running | CheckState::Queued => summary.active = true,
                CheckState::Passed | CheckState::Skipped => {}
            }
        }
        summary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Roll {
    Merged,
    Failed,
    Passed,
    Running,
    NoChecks,
}

pub fn roll_of(state: PullState, summary: CheckSummary) -> Roll {
    if state == PullState::Merged {
        return Roll::Merged;
    }
    if summary.failed {
        Roll::Failed
    } else if summary.active {
        Roll::Running
    } else if summary.any {
        Roll::Passed
    } else {
        Roll::NoChecks
    }
}

pub fn is_checking(state: PullState, summary: CheckSummary) -> bool {
    state != PullState::Merged && summary.active
}

pub fn review_of<'a>(
    reviews: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (Vec<String>, ReviewState) {
    let mut reviewers: Vec<String> = Vec::new();
    let mut latest: Vec<&str> = Vec::new();
    for (login, state) in reviews {
        if !matches!(
            state,
            "APPROVED" | "CHANGES_REQUESTED" | "COMMENTED" | "DISMISSED"
        ) {
            continue;
        }
        match reviewers.iter().position(|known| known == login) {
            Some(at) if state != "COMMENTED" => latest[at] = state,
            Some(_) => {}
            None => {
                reviewers.push(login.to_owned());
                latest.push(state);
            }
        }
    }
    let who = |decided: &str| -> Vec<String> {
        reviewers
            .iter()
            .zip(&latest)
            .filter(|(_, state)| **state == decided)
            .map(|(login, _)| login.clone())
            .collect()
    };
    for (decided, state) in [
        ("CHANGES_REQUESTED", ReviewState::ChangesRequested),
        ("APPROVED", ReviewState::Approved),
        ("COMMENTED", ReviewState::Commented),
    ] {
        let named = who(decided);
        if !named.is_empty() {
            return (named, state);
        }
    }
    (Vec::new(), ReviewState::None)
}

pub fn check_state(status: &str, conclusion: Option<&str>) -> CheckState {
    match (status, conclusion) {
        ("completed", Some("success" | "neutral")) => CheckState::Passed,
        ("completed", Some("skipped")) => CheckState::Skipped,
        ("completed", _) => CheckState::Failed,
        ("in_progress", _) => CheckState::Running,
        _ => CheckState::Queued,
    }
}

/// Returns true iff the live sign-in generation matches the expected generation.
pub fn generation_matches(current: Option<SignInMark>, expected: SignInMark) -> bool {
    current == Some(expected)
}

/// Freshness window in milliseconds for a cached linked-work entry.
pub fn freshness_window_ms(refresh: Refresh, running: bool) -> u64 {
    match refresh {
        Refresh::Now => REFRESH_FLOOR_MS,
        Refresh::Cached if running => FRESH_WHILE_RUNNING_MS,
        Refresh::Cached => FRESH_MS,
    }
}

/// Returns true iff a cached entry read at `read_at_ms` is still fresh at `now_ms`.
pub fn is_entry_fresh(
    now_ms: u64,
    read_at_ms: u64,
    refresh: Refresh,
    running: bool,
    marked: bool,
) -> bool {
    if marked {
        return false;
    }
    now_ms.saturating_sub(read_at_ms) < freshness_window_ms(refresh, running)
}

/// Computes the updated rate-limit deadline without overflowing `u64`.
pub fn next_rate_limit_until(current_limited_until: u64, now_ms: u64) -> u64 {
    current_limited_until.max(now_ms.saturating_add(RATE_LIMIT_PAUSE_MS))
}

/// Detects whether a bounded change log of length `len` starting at `first_seq`
/// has dropped events after sequence number `after`, without overflowing `u64`.
pub fn has_change_gap(first_seq: Option<u64>, len: usize, after: u64) -> bool {
    len >= MAX_CHANGES && first_seq.is_some_and(|first| first.saturating_sub(after) > 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct HeldMeta {
    pub read_at: u64,
    pub running: bool,
    pub marked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheDecision {
    ServeFresh,
    ServeStaleRateLimited { retry_at: u64 },
    RateLimited { retry_at: u64 },
    Fetch,
    SignedOut,
}

/// Pure cache-lookup decision given generation, timestamps (`u64`), and optional held entry metadata.
pub fn decide_cache_lookup(
    current_generation: Option<SignInMark>,
    expected_generation: SignInMark,
    now_ms: u64,
    limited_until: u64,
    held: Option<HeldMeta>,
    refresh: Refresh,
) -> CacheDecision {
    if !generation_matches(current_generation, expected_generation) {
        return CacheDecision::SignedOut;
    }
    if let Some(meta) = held {
        if is_entry_fresh(now_ms, meta.read_at, refresh, meta.running, meta.marked) {
            return CacheDecision::ServeFresh;
        }
    }
    if now_ms < limited_until {
        return match held {
            Some(_) => CacheDecision::ServeStaleRateLimited {
                retry_at: limited_until,
            },
            None => CacheDecision::RateLimited {
                retry_at: limited_until,
            },
        };
    }
    CacheDecision::Fetch
}

/// Generic generation-fenced, budget-bounded cache core with stack-allocated storage.
///
/// Parameterized by key `K`, value `V`, generation `G`, and capacity `CAP` so Kani proofs
/// verify generation fencing and budget invariants with zero heap allocations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FencedCacheCore<K, V, G = SignInMark, const CAP: usize = MAX_HELD> {
    max_held: usize,
    entries: [Option<(K, V, G)>; CAP],
    len: usize,
}

impl<K: PartialEq, V, G: Copy + PartialEq, const CAP: usize> FencedCacheCore<K, V, G, CAP> {
    pub fn new(max_held: usize) -> Self {
        Self {
            max_held: max_held.min(CAP),
            entries: [const { None }; CAP],
            len: 0,
        }
    }

    pub fn max_held(&self) -> usize {
        self.max_held
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, key: &K) -> Option<(&V, G)> {
        let mut i = 0;
        while i < self.len {
            if let Some((k, v, gen)) = &self.entries[i] {
                if k == key {
                    return Some((v, *gen));
                }
            }
            i += 1;
        }
        None
    }

    fn remove_at(&mut self, pos: usize) {
        if pos >= self.len {
            return;
        }
        self.entries[pos] = None;
        let mut i = pos;
        while i + 1 < self.len {
            self.entries[i] = self.entries[i + 1].take();
            i += 1;
        }
        self.len -= 1;
    }

    /// Drops every entry whose generation does not match `current`.
    /// When `current` is `None` (signed out), clears all entries.
    pub fn fence(&mut self, current: Option<G>) {
        match current {
            None => {
                let mut i = 0;
                while i < self.len {
                    self.entries[i] = None;
                    i += 1;
                }
                self.len = 0;
            }
            Some(gen) => {
                let mut write = 0;
                let mut read = 0;
                while read < self.len {
                    let keep = self.entries[read]
                        .as_ref()
                        .is_some_and(|(_, _, entry_gen)| *entry_gen == gen);
                    if keep {
                        if write != read {
                            self.entries[write] = self.entries[read].take();
                        }
                        write += 1;
                    } else {
                        self.entries[read] = None;
                    }
                    read += 1;
                }
                self.len = write;
            }
        }
    }

    /// Attempts to write `(key, value)` tagged with `write_generation` while live generation is `current`.
    ///
    /// Always fences existing entries to `current`. Rejects stale writes (`current != Some(write_generation)`)
    /// and enforces `self.len() <= self.max_held`.
    pub fn try_write(
        &mut self,
        current: Option<G>,
        write_generation: G,
        key: K,
        value: V,
    ) -> bool {
        self.fence(current);
        if current != Some(write_generation) {
            return false;
        }
        if self.max_held == 0 {
            return true;
        }
        let mut existing_pos = None;
        let mut i = 0;
        while i < self.len {
            if self.entries[i].as_ref().is_some_and(|(k, _, _)| k == &key) {
                existing_pos = Some(i);
                break;
            }
            i += 1;
        }
        if let Some(pos) = existing_pos {
            self.remove_at(pos);
        }
        while self.len >= self.max_held {
            self.remove_at(0);
        }
        self.entries[self.len] = Some((key, value, write_generation));
        self.len += 1;
        true
    }

    pub fn all_match_generation(&self, generation: G) -> bool {
        let mut i = 0;
        while i < self.len {
            if !self.entries[i]
                .as_ref()
                .is_some_and(|(_, _, entry_gen)| *entry_gen == generation)
            {
                return false;
            }
            i += 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_and_change_gap_handle_u64_max_without_overflow() {
        assert_eq!(next_rate_limit_until(0, u64::MAX), u64::MAX);
        assert_eq!(next_rate_limit_until(u64::MAX, 100), u64::MAX);
        assert!(!has_change_gap(Some(u64::MAX), MAX_CHANGES, u64::MAX));
        assert!(!has_change_gap(Some(10), MAX_CHANGES, 9));
        assert!(has_change_gap(Some(11), MAX_CHANGES, 9));
        assert!(!has_change_gap(Some(11), MAX_CHANGES - 1, 9));
    }

    #[test]
    fn fenced_cache_rejects_stale_writes_and_bounds_capacity() {
        let mut cache = FencedCacheCore::<u8, u8, SignInMark, 4>::new(2);
        assert!(cache.try_write(Some((1, 0)), (1, 0), 1, 10));
        assert!(cache.try_write(Some((1, 0)), (1, 0), 2, 20));
        assert!(cache.try_write(Some((1, 0)), (1, 0), 3, 30));
        assert_eq!(cache.len(), 2);
        assert!(cache.get(&1).is_none());
        // Stale write from generation (1, 0) when live is (2, 0) is rejected and clears old entries.
        assert!(!cache.try_write(Some((2, 0)), (1, 0), 4, 40));
        assert!(cache.is_empty());
    }
}
