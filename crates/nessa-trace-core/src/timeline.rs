//! Conserved 6-way turn and session timeline fold (`O(E log E)` time, `O(E)` space).

/// Activity interval category competing within an active turn window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityKind {
    /// Post-approval active tool execution interval.
    ToolExec,
    /// ACP tool permission prompt or app review waiting on a person.
    UserPermissionWait,
    /// Native question or surfaced `OwnerAsk` (`shown_at_ms..settled_at_ms`) waiting on a person.
    UserQuestionWait,
    /// Decision helper screening interval (`asked_at_ms..shown_at_ms`).
    HelperScreeningWait,
}

/// Half-open `[start_ms, end_ms)` activity interval observed during a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineWindow {
    /// Interval category determining priority under overlap.
    pub kind: ActivityKind,
    /// Inclusive start timestamp in Unix milliseconds.
    pub start_ms: u64,
    /// Exclusive end timestamp in Unix milliseconds.
    pub end_ms: u64,
}

impl TimelineWindow {
    /// Construct a post-approval active tool execution window.
    #[must_use]
    pub const fn tool_exec(start_ms: u64, end_ms: u64) -> Self {
        Self {
            kind: ActivityKind::ToolExec,
            start_ms,
            end_ms,
        }
    }

    /// Construct a person permission-review wait window.
    #[must_use]
    pub const fn user_permission(start_ms: u64, end_ms: u64) -> Self {
        Self {
            kind: ActivityKind::UserPermissionWait,
            start_ms,
            end_ms,
        }
    }

    /// Construct a person question or surfaced `OwnerAsk` wait window.
    #[must_use]
    pub const fn user_question(start_ms: u64, end_ms: u64) -> Self {
        Self {
            kind: ActivityKind::UserQuestionWait,
            start_ms,
            end_ms,
        }
    }

    /// Construct a decision-helper screening wait window.
    #[must_use]
    pub const fn helper_screening(start_ms: u64, end_ms: u64) -> Self {
        Self {
            kind: ActivityKind::HelperScreeningWait,
            start_ms,
            end_ms,
        }
    }
}

/// Split an `OwnerAsk` lifecycle into optional helper-screening and surfaced person-question windows.
#[must_use]
pub fn owner_ask_windows(
    asked_at_ms: u64,
    shown_at_ms: Option<u64>,
    settled_at_ms: u64,
) -> (Option<TimelineWindow>, Option<TimelineWindow>) {
    match shown_at_ms {
        Some(shown_ms) => {
            let screen_end = shown_ms.min(settled_at_ms);
            let screening = (screen_end > asked_at_ms)
                .then_some(TimelineWindow::helper_screening(asked_at_ms, screen_end));
            let question = (settled_at_ms > shown_ms)
                .then_some(TimelineWindow::user_question(shown_ms, settled_at_ms));
            (screening, question)
        }
        None => {
            let screening = (settled_at_ms > asked_at_ms)
                .then_some(TimelineWindow::helper_screening(asked_at_ms, settled_at_ms));
            (screening, None)
        }
    }
}

/// Outer lifecycle timestamps bounding a single turn over `[submitted_ms, settled_ms)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnBounds {
    /// Timestamp when the turn entered the queue or was submitted.
    pub submitted_ms: u64,
    /// Timestamp when active execution started (`None` if cancelled or settled before running).
    pub started_ms: Option<u64>,
    /// Timestamp when the turn settled, cancelled, or was observed.
    pub settled_ms: u64,
}

impl TurnBounds {
    /// Wall-clock turn span `settled_ms.saturating_sub(submitted_ms)`.
    #[must_use]
    pub const fn duration_ms(self) -> u64 {
        self.settled_ms.saturating_sub(self.submitted_ms)
    }
}

/// Conserved 6-way millisecond partition of a turn plus unclipped gross person waits.
///
/// Conservation over `[submitted_ms, settled_ms)` is proved by
/// `proof_atrace_001_timeline_conserved`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnTimeline {
    /// Milliseconds spent queued before execution started.
    pub queue_wait_ms: u64,
    /// Milliseconds with at least one post-approval tool actively running.
    pub tool_exec_ms: u64,
    /// Milliseconds waiting on user permission/app review while no tool was actively running.
    pub waiting_on_user_permission_ms: u64,
    /// Milliseconds waiting on a native question or surfaced `OwnerAsk` while higher priorities were idle.
    pub waiting_on_user_question_ms: u64,
    /// Milliseconds waiting on helper ask screening while higher priorities were idle.
    pub waiting_on_helper_screening_ms: u64,
    /// Residual active execution milliseconds spent in model prefill, reasoning, and streaming.
    pub agent_compute_ms: u64,
    /// Unclipped union of permission wait windows within `[submitted_ms, settled_ms)`.
    pub gross_permission_wait_ms: u64,
    /// Unclipped union of user question wait windows within `[submitted_ms, settled_ms)`.
    pub gross_question_wait_ms: u64,
}

impl TurnTimeline {
    /// Zeroed turn timeline.
    pub const ZERO: Self = Self {
        queue_wait_ms: 0,
        tool_exec_ms: 0,
        waiting_on_user_permission_ms: 0,
        waiting_on_user_question_ms: 0,
        waiting_on_helper_screening_ms: 0,
        agent_compute_ms: 0,
        gross_permission_wait_ms: 0,
        gross_question_wait_ms: 0,
    };

    /// Total duration across the 6 conserved buckets.
    #[must_use]
    pub const fn total_ms(&self) -> u64 {
        self.queue_wait_ms
            .saturating_add(self.tool_exec_ms)
            .saturating_add(self.waiting_on_user_permission_ms)
            .saturating_add(self.waiting_on_user_question_ms)
            .saturating_add(self.waiting_on_helper_screening_ms)
            .saturating_add(self.agent_compute_ms)
    }

    /// Post-queue active duration across the 5 running buckets.
    #[must_use]
    pub const fn active_ms(&self) -> u64 {
        self.tool_exec_ms
            .saturating_add(self.waiting_on_user_permission_ms)
            .saturating_add(self.waiting_on_user_question_ms)
            .saturating_add(self.waiting_on_helper_screening_ms)
            .saturating_add(self.agent_compute_ms)
    }

    /// Combined conserved milliseconds waiting on the person (permissions plus surfaced questions).
    #[must_use]
    pub const fn human_wait_ms(&self) -> u64 {
        self.waiting_on_user_permission_ms
            .saturating_add(self.waiting_on_user_question_ms)
    }

    /// Check exact 128-bit conservation and gross-wait bounds against `bounds`.
    #[must_use]
    pub fn holds_conservation(&self, bounds: TurnBounds) -> bool {
        let expected = u128::from(bounds.duration_ms());
        let sum = u128::from(self.queue_wait_ms)
            + u128::from(self.tool_exec_ms)
            + u128::from(self.waiting_on_user_permission_ms)
            + u128::from(self.waiting_on_user_question_ms)
            + u128::from(self.waiting_on_helper_screening_ms)
            + u128::from(self.agent_compute_ms);
        let total = bounds.duration_ms();
        sum == expected
            && self.waiting_on_user_permission_ms <= self.gross_permission_wait_ms
            && self.gross_permission_wait_ms <= total
            && self.waiting_on_user_question_ms <= self.gross_question_wait_ms
            && self.gross_question_wait_ms <= total
    }
}

/// Session-wide sum of folded turn timelines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionTimeline {
    /// Number of turns folded into this session summary.
    pub turn_count: u32,
    /// Cumulative queue wait milliseconds across turns.
    pub queue_wait_ms: u64,
    /// Cumulative active tool execution milliseconds across turns.
    pub tool_exec_ms: u64,
    /// Cumulative conserved person permission wait milliseconds across turns.
    pub waiting_on_user_permission_ms: u64,
    /// Cumulative conserved person question wait milliseconds across turns.
    pub waiting_on_user_question_ms: u64,
    /// Cumulative conserved helper screening wait milliseconds across turns.
    pub waiting_on_helper_screening_ms: u64,
    /// Cumulative residual agent compute milliseconds across turns.
    pub agent_compute_ms: u64,
    /// Cumulative unclipped gross permission wait milliseconds across turns.
    pub gross_permission_wait_ms: u64,
    /// Cumulative unclipped gross question wait milliseconds across turns.
    pub gross_question_wait_ms: u64,
}

impl SessionTimeline {
    /// Empty session timeline accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            turn_count: 0,
            queue_wait_ms: 0,
            tool_exec_ms: 0,
            waiting_on_user_permission_ms: 0,
            waiting_on_user_question_ms: 0,
            waiting_on_helper_screening_ms: 0,
            agent_compute_ms: 0,
            gross_permission_wait_ms: 0,
            gross_question_wait_ms: 0,
        }
    }

    /// Fold one completed or in-flight turn timeline into the session totals (`O(1)`).
    pub fn record_turn(&mut self, turn: TurnTimeline) {
        self.turn_count = self.turn_count.saturating_add(1);
        self.queue_wait_ms = self.queue_wait_ms.saturating_add(turn.queue_wait_ms);
        self.tool_exec_ms = self.tool_exec_ms.saturating_add(turn.tool_exec_ms);
        self.waiting_on_user_permission_ms = self
            .waiting_on_user_permission_ms
            .saturating_add(turn.waiting_on_user_permission_ms);
        self.waiting_on_user_question_ms = self
            .waiting_on_user_question_ms
            .saturating_add(turn.waiting_on_user_question_ms);
        self.waiting_on_helper_screening_ms = self
            .waiting_on_helper_screening_ms
            .saturating_add(turn.waiting_on_helper_screening_ms);
        self.agent_compute_ms = self.agent_compute_ms.saturating_add(turn.agent_compute_ms);
        self.gross_permission_wait_ms = self
            .gross_permission_wait_ms
            .saturating_add(turn.gross_permission_wait_ms);
        self.gross_question_wait_ms = self
            .gross_question_wait_ms
            .saturating_add(turn.gross_question_wait_ms);
    }

    /// Total duration across the 6 conserved session buckets.
    #[must_use]
    pub const fn total_ms(&self) -> u64 {
        self.queue_wait_ms
            .saturating_add(self.tool_exec_ms)
            .saturating_add(self.waiting_on_user_permission_ms)
            .saturating_add(self.waiting_on_user_question_ms)
            .saturating_add(self.waiting_on_helper_screening_ms)
            .saturating_add(self.agent_compute_ms)
    }

    /// Post-queue active duration across the 5 running session buckets.
    #[must_use]
    pub const fn active_ms(&self) -> u64 {
        self.tool_exec_ms
            .saturating_add(self.waiting_on_user_permission_ms)
            .saturating_add(self.waiting_on_user_question_ms)
            .saturating_add(self.waiting_on_helper_screening_ms)
            .saturating_add(self.agent_compute_ms)
    }

    /// Combined conserved session milliseconds waiting on the person.
    #[must_use]
    pub const fn human_wait_ms(&self) -> u64 {
        self.waiting_on_user_permission_ms
            .saturating_add(self.waiting_on_user_question_ms)
    }
}

/// Fold a slice of turn timelines into a `SessionTimeline` (`O(T)` time, `O(1)` space).
#[must_use]
pub fn fold_session_timelines(turns: &[TurnTimeline]) -> SessionTimeline {
    let mut session = SessionTimeline::new();
    for &turn in turns {
        session.record_turn(turn);
    }
    session
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointDelta {
    ActiveOpen,
    ActiveClose,
    Open(ActivityKind),
    Close(ActivityKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SweepPoint {
    at_ms: u64,
    delta: PointDelta,
}

const STACK_POINT_CAP: usize = 16;

fn insertion_sort_points(points: &mut [SweepPoint]) {
    let mut i = 1;
    while i < points.len() {
        let current = points[i];
        let mut j = i;
        while j > 0 && points[j - 1].at_ms > current.at_ms {
            points[j] = points[j - 1];
            j -= 1;
        }
        points[j] = current;
        i += 1;
    }
}

fn push_clamped_points<F: FnMut(SweepPoint)>(
    bounds: TurnBounds,
    active_start_ms: u64,
    windows: &[TimelineWindow],
    mut push: F,
) {
    if active_start_ms < bounds.settled_ms {
        push(SweepPoint {
            at_ms: active_start_ms,
            delta: PointDelta::ActiveOpen,
        });
        push(SweepPoint {
            at_ms: bounds.settled_ms,
            delta: PointDelta::ActiveClose,
        });
    }
    for window in windows {
        let start = window
            .start_ms
            .clamp(bounds.submitted_ms, bounds.settled_ms);
        let end = window.end_ms.clamp(bounds.submitted_ms, bounds.settled_ms);
        if start < end {
            push(SweepPoint {
                at_ms: start,
                delta: PointDelta::Open(window.kind),
            });
            push(SweepPoint {
                at_ms: end,
                delta: PointDelta::Close(window.kind),
            });
        }
    }
}

fn sweep_sorted_points(queue_wait_ms: u64, points: &[SweepPoint]) -> TurnTimeline {
    let mut out = TurnTimeline {
        queue_wait_ms,
        ..TurnTimeline::ZERO
    };
    let mut in_active: i32 = 0;
    let mut open_tool: i32 = 0;
    let mut open_perm: i32 = 0;
    let mut open_quest: i32 = 0;
    let mut open_helper: i32 = 0;

    let mut idx = 0;
    while idx < points.len() {
        let current_ms = points[idx].at_ms;
        while idx < points.len() && points[idx].at_ms == current_ms {
            match points[idx].delta {
                PointDelta::ActiveOpen => in_active += 1,
                PointDelta::ActiveClose => in_active -= 1,
                PointDelta::Open(ActivityKind::ToolExec) => open_tool += 1,
                PointDelta::Close(ActivityKind::ToolExec) => open_tool -= 1,
                PointDelta::Open(ActivityKind::UserPermissionWait) => open_perm += 1,
                PointDelta::Close(ActivityKind::UserPermissionWait) => open_perm -= 1,
                PointDelta::Open(ActivityKind::UserQuestionWait) => open_quest += 1,
                PointDelta::Close(ActivityKind::UserQuestionWait) => open_quest -= 1,
                PointDelta::Open(ActivityKind::HelperScreeningWait) => open_helper += 1,
                PointDelta::Close(ActivityKind::HelperScreeningWait) => open_helper -= 1,
            }
            idx += 1;
        }
        if idx < points.len() {
            let dt = points[idx].at_ms - current_ms;
            if open_perm > 0 {
                out.gross_permission_wait_ms += dt;
            }
            if open_quest > 0 {
                out.gross_question_wait_ms += dt;
            }
            if in_active > 0 {
                if open_tool > 0 {
                    out.tool_exec_ms += dt;
                } else if open_perm > 0 {
                    out.waiting_on_user_permission_ms += dt;
                } else if open_quest > 0 {
                    out.waiting_on_user_question_ms += dt;
                } else if open_helper > 0 {
                    out.waiting_on_helper_screening_ms += dt;
                } else {
                    out.agent_compute_ms += dt;
                }
            }
        }
    }
    out
}

/// Fold a turn's intervals into a conserved 6-way `TurnTimeline` (`O(E log E)` time, `O(E)` space).
///
/// Priority under concurrent active intervals:
/// `queue_wait_ms > tool_exec_ms > waiting_on_user_permission_ms > waiting_on_user_question_ms > waiting_on_helper_screening_ms > agent_compute_ms`.
#[must_use]
pub fn fold_turn_timeline(bounds: TurnBounds, windows: &[TimelineWindow]) -> TurnTimeline {
    let total_ms = bounds.duration_ms();
    if total_ms == 0 {
        return TurnTimeline::ZERO;
    }

    let active_start_ms = match bounds.started_ms {
        Some(raw) => raw.clamp(bounds.submitted_ms, bounds.settled_ms),
        None => bounds.settled_ms,
    };
    let queue_wait_ms = active_start_ms - bounds.submitted_ms;

    let max_points = 2usize.saturating_add(windows.len().saturating_mul(2));
    if max_points <= STACK_POINT_CAP {
        let mut buf = [SweepPoint {
            at_ms: 0,
            delta: PointDelta::ActiveOpen,
        }; STACK_POINT_CAP];
        let mut len = 0;
        push_clamped_points(bounds, active_start_ms, windows, |point| {
            buf[len] = point;
            len += 1;
        });
        insertion_sort_points(&mut buf[..len]);
        sweep_sorted_points(queue_wait_ms, &buf[..len])
    } else {
        let mut points = Vec::with_capacity(max_points);
        push_clamped_points(bounds, active_start_ms, windows, |point| points.push(point));
        points.sort_unstable_by_key(|point| point.at_ms);
        sweep_sorted_points(queue_wait_ms, &points)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        fold_session_timelines, fold_turn_timeline, owner_ask_windows, TimelineWindow, TurnBounds,
        TurnTimeline,
    };

    #[test]
    fn spec_atrace_001_timeline_conserved() {
        let bounds = TurnBounds {
            submitted_ms: 1_000,
            started_ms: Some(1_150),
            settled_ms: 3_000,
        };
        let (screening, surfaced) = owner_ask_windows(1_900, Some(2_100), 2_500);
        let windows = [
            TimelineWindow::user_permission(1_200, 1_500),
            TimelineWindow::tool_exec(1_500, 1_800),
            screening.expect("screening window"),
            surfaced.expect("surfaced ask window"),
        ];
        let folded = fold_turn_timeline(bounds, &windows);
        assert!(folded.holds_conservation(bounds));
        assert_eq!(
            folded,
            TurnTimeline {
                queue_wait_ms: 150,
                tool_exec_ms: 300,
                waiting_on_user_permission_ms: 300,
                waiting_on_user_question_ms: 400,
                waiting_on_helper_screening_ms: 200,
                agent_compute_ms: 650,
                gross_permission_wait_ms: 300,
                gross_question_wait_ms: 400,
            }
        );
        assert_eq!(folded.total_ms(), 2_000);
        assert_eq!(folded.active_ms(), 1_850);
        assert_eq!(folded.human_wait_ms(), 700);
    }

    #[test]
    fn spec_atrace_001_parallel_tool_dominates_waits() {
        let bounds = TurnBounds {
            submitted_ms: 100,
            started_ms: Some(200),
            settled_ms: 1_200,
        };
        let windows = [
            TimelineWindow::tool_exec(300, 900),
            TimelineWindow::user_permission(400, 1_000),
            TimelineWindow::user_question(500, 1_100),
            TimelineWindow::helper_screening(450, 1_150),
        ];
        let folded = fold_turn_timeline(bounds, &windows);
        assert!(folded.holds_conservation(bounds));
        assert_eq!(folded.queue_wait_ms, 100);
        assert_eq!(folded.tool_exec_ms, 600);
        assert_eq!(folded.waiting_on_user_permission_ms, 100);
        assert_eq!(folded.waiting_on_user_question_ms, 100);
        assert_eq!(folded.waiting_on_helper_screening_ms, 50);
        assert_eq!(folded.agent_compute_ms, 150);
        assert_eq!(folded.gross_permission_wait_ms, 600);
        assert_eq!(folded.gross_question_wait_ms, 600);
    }

    #[test]
    fn spec_atrace_001_out_of_order_and_zero_length_bounds() {
        let inverted = TurnBounds {
            submitted_ms: 5_000,
            started_ms: Some(4_000),
            settled_ms: 4_500,
        };
        assert_eq!(
            fold_turn_timeline(inverted, &[TimelineWindow::tool_exec(4_100, 4_400)]),
            TurnTimeline::ZERO
        );

        let never_started = TurnBounds {
            submitted_ms: 1_000,
            started_ms: None,
            settled_ms: 1_750,
        };
        let queued_only = fold_turn_timeline(
            never_started,
            &[
                TimelineWindow::tool_exec(1_200, 1_200),
                TimelineWindow::tool_exec(1_500, 1_300),
            ],
        );
        assert!(queued_only.holds_conservation(never_started));
        assert_eq!(queued_only.queue_wait_ms, 750);
        assert_eq!(queued_only.active_ms(), 0);

        let mut many_windows = Vec::new();
        for step in 0..20u64 {
            let base = 1_000 + step * 50;
            many_windows.push(TimelineWindow::tool_exec(base, base + 30));
            many_windows.push(TimelineWindow::user_permission(base + 10, base + 40));
        }
        let heap_bounds = TurnBounds {
            submitted_ms: 900,
            started_ms: Some(1_000),
            settled_ms: 2_200,
        };
        let heap_folded = fold_turn_timeline(heap_bounds, &many_windows);
        assert!(heap_folded.holds_conservation(heap_bounds));
        assert_eq!(heap_folded.queue_wait_ms, 100);
        assert_eq!(heap_folded.tool_exec_ms, 600);
        assert_eq!(heap_folded.waiting_on_user_permission_ms, 200);
        assert_eq!(heap_folded.gross_permission_wait_ms, 600);

        let session = fold_session_timelines(&[queued_only, heap_folded]);
        assert_eq!(session.turn_count, 2);
        assert_eq!(session.total_ms(), 750 + 1_300);
    }

    #[test]
    fn spec_atrace_003_permission_wait_separated_from_tool_exec() {
        let bounds = TurnBounds {
            submitted_ms: 10_000,
            started_ms: Some(10_050),
            settled_ms: 16_050,
        };
        let permission_requested_ms = 10_200;
        let permission_answered_ms = 14_200;
        let post_approval_tool_start_ms = 14_200;
        let tool_completed_ms = 14_450;

        let folded = fold_turn_timeline(
            bounds,
            &[
                TimelineWindow::user_permission(permission_requested_ms, permission_answered_ms),
                TimelineWindow::tool_exec(post_approval_tool_start_ms, tool_completed_ms),
            ],
        );
        assert!(folded.holds_conservation(bounds));
        assert_eq!(folded.waiting_on_user_permission_ms, 4_000);
        assert_eq!(folded.tool_exec_ms, 250);
        assert_eq!(folded.queue_wait_ms, 50);
        assert_eq!(folded.agent_compute_ms, 1_750);
    }
}
