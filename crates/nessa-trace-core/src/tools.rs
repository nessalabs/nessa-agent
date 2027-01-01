//! Tool execution volume, outcome partition, peak concurrency, and bounded ring-buffer thrash folds.

/// Fixed slot count for tracking consecutive failures per `(tool_key, target_fingerprint)`.
pub const FAIL_STREAK_RING_CAPACITY: usize = 16;

/// Fixed slot count for tracking distinct edited file paths in the oscillation ring buffer.
pub const EDIT_PATH_RING_CAPACITY: usize = 16;

/// Number of recent distinct content hashes retained per tracked file path.
pub const EDIT_BLOB_HISTORY_CAPACITY: usize = 4;

/// Basis-point denominator representing `100.00%` (`10_000` bps).
pub const FULL_SHARE_BPS: u16 = 10_000;

/// Typed terminal classification of a tool call separating faults, governance blocks, and stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolOutcomeClass {
    /// Tool executed to normal completion.
    Ok,
    /// Person explicitly denied a tool permission or app review prompt.
    DeniedByPerson,
    /// Cedar policy, preset mode, or pre-review hook refused the tool before execution.
    DeniedByPolicy,
    /// In-flight or pending tool call was aborted because the turn stopped or cancelled.
    CancelledByStop,
    /// Tool execution exceeded its runtime or transport deadline.
    TimedOut,
    /// Subprocess or command exited with a non-zero status code.
    NonZeroExit {
        /// Process exit status code.
        code: i32,
    },
    /// MCP stand-in or server transport failed before delivering a normal tool payload.
    McpTransportFailure,
    /// Provider or tool implementation reported an execution error (`isError` or tool fault).
    ProviderToolError,
}

impl ToolOutcomeClass {
    /// Stable wire and storage label for this outcome class.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::DeniedByPerson => "denied_by_person",
            Self::DeniedByPolicy => "denied_by_policy",
            Self::CancelledByStop => "cancelled_by_stop",
            Self::TimedOut => "timed_out",
            Self::NonZeroExit { .. } => "non_zero_exit",
            Self::McpTransportFailure => "mcp_transport_failure",
            Self::ProviderToolError => "provider_tool_error",
        }
    }

    /// True when the tool executed and succeeded.
    #[must_use]
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    /// True when the tool actually ran and failed due to an execution or transport fault.
    #[must_use]
    pub const fn is_executed_fault(self) -> bool {
        matches!(
            self,
            Self::TimedOut
                | Self::NonZeroExit { .. }
                | Self::McpTransportFailure
                | Self::ProviderToolError
        )
    }

    /// True when person review or policy blocked the tool before execution.
    #[must_use]
    pub const fn is_governance_block(self) -> bool {
        matches!(self, Self::DeniedByPerson | Self::DeniedByPolicy)
    }

    /// True when turn stop/cancellation aborted the tool call.
    #[must_use]
    pub const fn is_cancelled(self) -> bool {
        matches!(self, Self::CancelledByStop)
    }

    /// True when the tool reached execution (`Ok` or `is_executed_fault`).
    #[must_use]
    pub const fn was_executed(self) -> bool {
        self.is_ok() || self.is_executed_fault()
    }
}

/// Content-hash transition observed on a file-mutating tool call for `A -> B -> A` cycle detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditBlobObservation {
    /// Deterministic 64-bit hash of the normalized target path.
    pub path_hash: u64,
    /// Optional 64-bit content hash before the edit ran.
    pub pre_blob_hash: Option<u64>,
    /// Deterministic 64-bit content hash after the edit ran.
    pub post_blob_hash: u64,
}

/// Pure observation of one tool call within a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolCallObservation {
    /// Deterministic 64-bit key identifying the canonical tool name or kind.
    pub tool_key: u64,
    /// Optional secret-free 64-bit target fingerprint (location or command head, no raw secret args).
    pub target_fingerprint: Option<u64>,
    /// Optional post-approval active execution window `(start_ms, end_ms)`.
    pub exec_window_ms: Option<(u64, u64)>,
    /// Typed terminal outcome of the call.
    pub outcome: ToolOutcomeClass,
    /// Optional post-edit blob observation when a file edit succeeded.
    pub edit: Option<EditBlobObservation>,
}

/// Aggregated tool volume, reliability, concurrency, and thrash metrics for a turn or session.
///
/// Outcome partition conservation is proved by `proof_atrace_002_tool_outcome_partition_conserved`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolExecutionSummary {
    /// Total tool calls observed across all outcomes.
    pub total_calls: u32,
    /// Calls ending in `ToolOutcomeClass::Ok`.
    pub ok_calls: u32,
    /// Calls that reached execution (`ok_calls + executed_faults`).
    pub executed_calls: u32,
    /// Calls that failed during execution (`TimedOut`, `NonZeroExit`, `McpTransportFailure`, `ProviderToolError`).
    pub executed_faults: u32,
    /// Calls refused before execution (`DeniedByPerson`, `DeniedByPolicy`).
    pub governance_blocks: u32,
    /// Calls aborted by turn stop/cancellation (`CancelledByStop`).
    pub cancelled_calls: u32,
    /// Peak tool calls observed within any single turn.
    pub max_calls_in_turn: u32,
    /// Peak simultaneously executing post-approval tool calls within any turn.
    pub max_concurrent_calls: u32,
    /// Active tool execution time share in basis points (`0..=10_000`).
    pub tool_active_share_bps: u16,
    /// Peak consecutive execution failure streak on any tracked `(tool_key, target_fingerprint)`.
    pub consecutive_fail_streak: u32,
    /// Count of `A -> B -> A` (or `A -> ... -> B -> A`) file content cycles detected.
    pub edit_oscillation_count: u32,
}

impl ToolExecutionSummary {
    /// Check outcome partition invariants (`total_calls == ok + faults + blocks + cancelled`).
    #[must_use]
    pub fn holds_partition(&self) -> bool {
        let exec = u64::from(self.ok_calls) + u64::from(self.executed_faults);
        let all = exec + u64::from(self.governance_blocks) + u64::from(self.cancelled_calls);
        exec == u64::from(self.executed_calls)
            && all == u64::from(self.total_calls)
            && self.tool_active_share_bps <= FULL_SHARE_BPS
    }
}

/// Deterministic 64-bit FNV-1a hash over UTF-8 bytes for non-secret structural identifiers.
#[must_use]
pub const fn hash_identifier_64(value: &str) -> u64 {
    let bytes = value.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

/// Compute a secret-free 64-bit structural target fingerprint from canonical tool name/kind and normalized target.
#[must_use]
pub const fn fingerprint_tool_target(
    canonical_tool_or_kind: &str,
    normalized_location_or_argv0: Option<&str>,
) -> u64 {
    let mut hash = hash_identifier_64(canonical_tool_or_kind);
    hash ^= 0xff;
    hash = hash.wrapping_mul(0x0100_0000_01b3);
    if let Some(target) = normalized_location_or_argv0 {
        let bytes = target.as_bytes();
        let mut idx = 0;
        while idx < bytes.len() {
            hash ^= bytes[idx] as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
            idx += 1;
        }
    }
    hash
}

/// Compute a clamped basis-point share (`0..=10_000`) without 64-bit overflow.
#[must_use]
pub fn compute_share_bps(numerator_ms: u64, denominator_ms: u64) -> u16 {
    if denominator_ms == 0 {
        return 0;
    }
    let clamped = numerator_ms.min(denominator_ms);
    if clamped == denominator_ms {
        return FULL_SHARE_BPS;
    }
    if let Some(prod) = clamped.checked_mul(u64::from(FULL_SHARE_BPS)) {
        return (prod / denominator_ms) as u16;
    }
    let scaled = (u128::from(clamped) * u128::from(FULL_SHARE_BPS)) / u128::from(denominator_ms);
    scaled as u16
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FailStreakSlot {
    tool_key: u64,
    target_fingerprint: Option<u64>,
    streak: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PathBlobSlot {
    path_hash: u64,
    blobs: [u64; EDIT_BLOB_HISTORY_CAPACITY],
    len: u8,
}

impl PathBlobSlot {
    const fn new(path_hash: u64) -> Self {
        Self {
            path_hash,
            blobs: [0; EDIT_BLOB_HISTORY_CAPACITY],
            len: 0,
        }
    }

    fn push_distinct(&mut self, blob_hash: u64) -> bool {
        let current_len = self.len as usize;
        if current_len > 0 && self.blobs[current_len - 1] == blob_hash {
            return false;
        }
        let mut oscillated = false;
        if current_len >= 2 {
            let mut idx = 0;
            while idx + 1 < current_len {
                if self.blobs[idx] == blob_hash {
                    oscillated = true;
                    break;
                }
                idx += 1;
            }
        }
        if current_len < EDIT_BLOB_HISTORY_CAPACITY {
            self.blobs[current_len] = blob_hash;
            self.len += 1;
        } else {
            let mut idx = 1;
            while idx < EDIT_BLOB_HISTORY_CAPACITY {
                self.blobs[idx - 1] = self.blobs[idx];
                idx += 1;
            }
            self.blobs[EDIT_BLOB_HISTORY_CAPACITY - 1] = blob_hash;
        }
        oscillated
    }
}

/// Bounded-memory (`O(1)` stack) session tool and thrash accumulator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolTracker {
    total_calls: u32,
    ok_calls: u32,
    executed_calls: u32,
    executed_faults: u32,
    governance_blocks: u32,
    cancelled_calls: u32,
    max_calls_in_turn: u32,
    max_concurrent_calls: u32,
    max_fail_streak: u32,
    edit_oscillation_count: u32,
    fail_ring: [Option<FailStreakSlot>; FAIL_STREAK_RING_CAPACITY],
    fail_len: usize,
    fail_cursor: usize,
    edit_ring: [Option<PathBlobSlot>; EDIT_PATH_RING_CAPACITY],
    edit_len: usize,
    edit_cursor: usize,
}

impl Default for ToolTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolTracker {
    /// Construct an empty `ToolTracker` with fixed-size stack ring buffers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            total_calls: 0,
            ok_calls: 0,
            executed_calls: 0,
            executed_faults: 0,
            governance_blocks: 0,
            cancelled_calls: 0,
            max_calls_in_turn: 0,
            max_concurrent_calls: 0,
            max_fail_streak: 0,
            edit_oscillation_count: 0,
            fail_ring: [None; FAIL_STREAK_RING_CAPACITY],
            fail_len: 0,
            fail_cursor: 0,
            edit_ring: [None; EDIT_PATH_RING_CAPACITY],
            edit_len: 0,
            edit_cursor: 0,
        }
    }

    /// Fold all tool call observations from a single turn (`O(C log C)` for concurrency, `O(1)` space for thrash).
    pub fn record_turn(&mut self, calls: &[ToolCallObservation]) {
        let turn_count = u32::try_from(calls.len()).unwrap_or(u32::MAX);
        if turn_count > self.max_calls_in_turn {
            self.max_calls_in_turn = turn_count;
        }
        let turn_concurrency = peak_turn_concurrency(calls);
        if turn_concurrency > self.max_concurrent_calls {
            self.max_concurrent_calls = turn_concurrency;
        }
        for call in calls {
            self.record_call_outcome(call);
        }
    }

    fn record_call_outcome(&mut self, call: &ToolCallObservation) {
        self.total_calls = self.total_calls.saturating_add(1);
        if call.outcome.is_ok() {
            self.ok_calls = self.ok_calls.saturating_add(1);
            self.executed_calls = self.executed_calls.saturating_add(1);
            self.reset_fail_streak(call.tool_key, call.target_fingerprint);
            if let Some(edit) = call.edit {
                self.record_edit_blob(edit);
            }
        } else if call.outcome.is_executed_fault() {
            self.executed_faults = self.executed_faults.saturating_add(1);
            self.executed_calls = self.executed_calls.saturating_add(1);
            self.bump_fail_streak(call.tool_key, call.target_fingerprint);
        } else if call.outcome.is_governance_block() {
            self.governance_blocks = self.governance_blocks.saturating_add(1);
        } else if call.outcome.is_cancelled() {
            self.cancelled_calls = self.cancelled_calls.saturating_add(1);
        }
    }

    fn bump_fail_streak(&mut self, tool_key: u64, target_fingerprint: Option<u64>) {
        let mut idx = 0;
        while idx < self.fail_len {
            if let Some(slot) = &mut self.fail_ring[idx] {
                if slot.tool_key == tool_key && slot.target_fingerprint == target_fingerprint {
                    slot.streak = slot.streak.saturating_add(1);
                    if slot.streak > self.max_fail_streak {
                        self.max_fail_streak = slot.streak;
                    }
                    return;
                }
            }
            idx += 1;
        }
        self.fail_ring[self.fail_cursor] = Some(FailStreakSlot {
            tool_key,
            target_fingerprint,
            streak: 1,
        });
        if self.fail_len < FAIL_STREAK_RING_CAPACITY {
            self.fail_len += 1;
        }
        self.fail_cursor += 1;
        if self.fail_cursor == FAIL_STREAK_RING_CAPACITY {
            self.fail_cursor = 0;
        }
        if self.max_fail_streak < 1 {
            self.max_fail_streak = 1;
        }
    }

    fn reset_fail_streak(&mut self, tool_key: u64, target_fingerprint: Option<u64>) {
        let mut idx = 0;
        while idx < self.fail_len {
            if let Some(slot) = &mut self.fail_ring[idx] {
                if slot.tool_key == tool_key && slot.target_fingerprint == target_fingerprint {
                    slot.streak = 0;
                    return;
                }
            }
            idx += 1;
        }
    }

    fn record_edit_blob(&mut self, edit: EditBlobObservation) {
        let mut idx = 0;
        while idx < self.edit_len {
            if let Some(slot) = &mut self.edit_ring[idx] {
                if slot.path_hash == edit.path_hash {
                    if slot.len == 0 {
                        if let Some(pre) = edit.pre_blob_hash {
                            let _ = slot.push_distinct(pre);
                        }
                    }
                    if slot.push_distinct(edit.post_blob_hash) {
                        self.edit_oscillation_count = self.edit_oscillation_count.saturating_add(1);
                    }
                    return;
                }
            }
            idx += 1;
        }

        let mut fresh = PathBlobSlot::new(edit.path_hash);
        if let Some(pre) = edit.pre_blob_hash {
            let _ = fresh.push_distinct(pre);
        }
        let _ = fresh.push_distinct(edit.post_blob_hash);
        self.edit_ring[self.edit_cursor] = Some(fresh);
        if self.edit_len < EDIT_PATH_RING_CAPACITY {
            self.edit_len += 1;
        }
        self.edit_cursor += 1;
        if self.edit_cursor == EDIT_PATH_RING_CAPACITY {
            self.edit_cursor = 0;
        }
    }

    /// Snapshot the accumulated summary with `tool_active_share_bps` over `active_duration_ms`.
    #[must_use]
    pub fn summary(&self, tool_exec_ms: u64, active_duration_ms: u64) -> ToolExecutionSummary {
        ToolExecutionSummary {
            total_calls: self.total_calls,
            ok_calls: self.ok_calls,
            executed_calls: self.executed_calls,
            executed_faults: self.executed_faults,
            governance_blocks: self.governance_blocks,
            cancelled_calls: self.cancelled_calls,
            max_calls_in_turn: self.max_calls_in_turn,
            max_concurrent_calls: self.max_concurrent_calls,
            tool_active_share_bps: compute_share_bps(tool_exec_ms, active_duration_ms),
            consecutive_fail_streak: self.max_fail_streak,
            edit_oscillation_count: self.edit_oscillation_count,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum EdgeKind {
    Close,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ConcurrencyEdge {
    at_ms: u64,
    kind: EdgeKind,
}

const STACK_CONCURRENCY_EDGES: usize = 16;

fn insertion_sort_edges(edges: &mut [ConcurrencyEdge]) {
    let mut i = 1;
    while i < edges.len() {
        let current = edges[i];
        let mut j = i;
        while j > 0 && edges[j - 1] > current {
            edges[j] = edges[j - 1];
            j -= 1;
        }
        edges[j] = current;
        i += 1;
    }
}

fn sweep_concurrency_edges(edges: &[ConcurrencyEdge], any_executed: bool) -> u32 {
    let mut running: u32 = 0;
    let mut peak: u32 = 0;
    for edge in edges {
        match edge.kind {
            EdgeKind::Close => running = running.saturating_sub(1),
            EdgeKind::Open => {
                running = running.saturating_add(1);
                if running > peak {
                    peak = running;
                }
            }
        }
    }
    if peak == 0 && any_executed {
        1
    } else {
        peak
    }
}

/// Compute peak simultaneous active tool execution within a turn (`O(C log C)`).
#[must_use]
pub fn peak_turn_concurrency(calls: &[ToolCallObservation]) -> u32 {
    let mut any_executed = false;
    let max_edges = calls.len().saturating_mul(2);
    if max_edges <= STACK_CONCURRENCY_EDGES {
        let mut buf = [ConcurrencyEdge {
            at_ms: 0,
            kind: EdgeKind::Close,
        }; STACK_CONCURRENCY_EDGES];
        let mut len = 0;
        for call in calls {
            if !call.outcome.was_executed() {
                continue;
            }
            any_executed = true;
            if let Some((start_ms, end_ms)) = call.exec_window_ms {
                if start_ms < end_ms {
                    buf[len] = ConcurrencyEdge {
                        at_ms: start_ms,
                        kind: EdgeKind::Open,
                    };
                    buf[len + 1] = ConcurrencyEdge {
                        at_ms: end_ms,
                        kind: EdgeKind::Close,
                    };
                    len += 2;
                }
            }
        }
        insertion_sort_edges(&mut buf[..len]);
        sweep_concurrency_edges(&buf[..len], any_executed)
    } else {
        let mut edges = Vec::with_capacity(max_edges);
        for call in calls {
            if !call.outcome.was_executed() {
                continue;
            }
            any_executed = true;
            if let Some((start_ms, end_ms)) = call.exec_window_ms {
                if start_ms < end_ms {
                    edges.push(ConcurrencyEdge {
                        at_ms: start_ms,
                        kind: EdgeKind::Open,
                    });
                    edges.push(ConcurrencyEdge {
                        at_ms: end_ms,
                        kind: EdgeKind::Close,
                    });
                }
            }
        }
        edges.sort_unstable();
        sweep_concurrency_edges(&edges, any_executed)
    }
}

/// Fold slices of per-turn tool calls into a `ToolExecutionSummary`.
#[must_use]
pub fn fold_session_tools(
    turns: &[&[ToolCallObservation]],
    tool_exec_ms: u64,
    active_duration_ms: u64,
) -> ToolExecutionSummary {
    let mut tracker = ToolTracker::new();
    for turn in turns {
        tracker.record_turn(turn);
    }
    tracker.summary(tool_exec_ms, active_duration_ms)
}

#[cfg(test)]
mod tests {
    use super::{
        fingerprint_tool_target, fold_session_tools, hash_identifier_64, EditBlobObservation,
        ToolCallObservation, ToolOutcomeClass,
    };

    #[test]
    fn spec_atrace_002_tool_outcomes_and_bounded_thrash_rings() {
        let bash_key = hash_identifier_64("bash");
        let edit_key = hash_identifier_64("edit");
        let read_key = hash_identifier_64("read");
        let cargo_target = Some(fingerprint_tool_target("bash", Some("cargo")));
        let path_a = hash_identifier_64("src/lib.rs");

        let turn_one = [
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: cargo_target,
                exec_window_ms: Some((100, 300)),
                outcome: ToolOutcomeClass::NonZeroExit { code: 101 },
                edit: None,
            },
            ToolCallObservation {
                tool_key: read_key,
                target_fingerprint: Some(fingerprint_tool_target("read", Some("src/lib.rs"))),
                exec_window_ms: Some((200, 350)),
                outcome: ToolOutcomeClass::Ok,
                edit: None,
            },
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: cargo_target,
                exec_window_ms: Some((350, 500)),
                outcome: ToolOutcomeClass::NonZeroExit { code: 101 },
                edit: None,
            },
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: Some(fingerprint_tool_target("bash", Some("rm"))),
                exec_window_ms: None,
                outcome: ToolOutcomeClass::DeniedByPerson,
                edit: None,
            },
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: Some(fingerprint_tool_target("bash", Some("curl"))),
                exec_window_ms: None,
                outcome: ToolOutcomeClass::DeniedByPolicy,
                edit: None,
            },
        ];

        let turn_two = [
            ToolCallObservation {
                tool_key: edit_key,
                target_fingerprint: Some(path_a),
                exec_window_ms: Some((600, 650)),
                outcome: ToolOutcomeClass::Ok,
                edit: Some(EditBlobObservation {
                    path_hash: path_a,
                    pre_blob_hash: Some(0xAAAA),
                    post_blob_hash: 0xBBBB,
                }),
            },
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: cargo_target,
                exec_window_ms: Some((650, 750)),
                outcome: ToolOutcomeClass::TimedOut,
                edit: None,
            },
            ToolCallObservation {
                tool_key: edit_key,
                target_fingerprint: Some(path_a),
                exec_window_ms: Some((750, 800)),
                outcome: ToolOutcomeClass::Ok,
                edit: Some(EditBlobObservation {
                    path_hash: path_a,
                    pre_blob_hash: Some(0xBBBB),
                    post_blob_hash: 0xAAAA,
                }),
            },
            ToolCallObservation {
                tool_key: bash_key,
                target_fingerprint: cargo_target,
                exec_window_ms: Some((800, 850)),
                outcome: ToolOutcomeClass::Ok,
                edit: None,
            },
            ToolCallObservation {
                tool_key: read_key,
                target_fingerprint: None,
                exec_window_ms: None,
                outcome: ToolOutcomeClass::CancelledByStop,
                edit: None,
            },
        ];

        let summary = fold_session_tools(&[&turn_one, &turn_two], 600, 1_200);
        assert!(summary.holds_partition());
        assert_eq!(summary.total_calls, 10);
        assert_eq!(summary.ok_calls, 4);
        assert_eq!(summary.executed_faults, 3);
        assert_eq!(summary.executed_calls, 7);
        assert_eq!(summary.governance_blocks, 2);
        assert_eq!(summary.cancelled_calls, 1);
        assert_eq!(summary.max_calls_in_turn, 5);
        assert_eq!(summary.max_concurrent_calls, 2);
        assert_eq!(summary.tool_active_share_bps, 5_000);
        assert_eq!(summary.consecutive_fail_streak, 3);
        assert_eq!(summary.edit_oscillation_count, 1);
    }

    #[test]
    fn spec_atrace_003_tool_outcome_and_secret_free_fingerprint() {
        let fp_one = fingerprint_tool_target("bash", Some("git"));
        let fp_two = fingerprint_tool_target("bash", Some("git"));
        let fp_other = fingerprint_tool_target("bash", Some("cargo"));
        assert_eq!(fp_one, fp_two);
        assert_ne!(fp_one, fp_other);

        let sequential = [
            ToolCallObservation {
                tool_key: hash_identifier_64("bash"),
                target_fingerprint: Some(fp_one),
                exec_window_ms: Some((100, 200)),
                outcome: ToolOutcomeClass::McpTransportFailure,
                edit: None,
            },
            ToolCallObservation {
                tool_key: hash_identifier_64("bash"),
                target_fingerprint: Some(fp_other),
                exec_window_ms: Some((200, 300)),
                outcome: ToolOutcomeClass::ProviderToolError,
                edit: None,
            },
        ];
        let summary = fold_session_tools(&[&sequential], 200, 400);
        assert!(summary.holds_partition());
        assert_eq!(summary.max_concurrent_calls, 1);
        assert_eq!(summary.executed_faults, 2);
        assert_eq!(summary.consecutive_fail_streak, 1);
    }
}
