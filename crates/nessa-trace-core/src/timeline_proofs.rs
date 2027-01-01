use super::timeline::{
    fold_turn_timeline, owner_ask_windows, ActivityKind, SessionTimeline, TimelineWindow,
    TurnBounds,
};

fn any_activity_kind() -> ActivityKind {
    match kani::any::<u8>() % 4 {
        0 => ActivityKind::ToolExec,
        1 => ActivityKind::UserPermissionWait,
        2 => ActivityKind::UserQuestionWait,
        _ => ActivityKind::HelperScreeningWait,
    }
}

fn any_window() -> TimelineWindow {
    TimelineWindow {
        kind: any_activity_kind(),
        start_ms: kani::any(),
        end_ms: kani::any(),
    }
}

fn any_bounds() -> TurnBounds {
    let submitted_ms: u64 = kani::any();
    let has_start: bool = kani::any();
    let started_ms = if has_start { Some(kani::any()) } else { None };
    let settled_ms: u64 = kani::any();
    TurnBounds {
        submitted_ms,
        started_ms,
        settled_ms,
    }
}

#[kani::proof]
#[kani::unwind(10)]
fn proof_atrace_001_timeline_conserved() {
    let bounds = any_bounds();
    let windows = [any_window(), any_window(), any_window()];
    let folded = fold_turn_timeline(bounds, &windows);

    assert!(folded.holds_conservation(bounds));
    assert_eq!(folded.total_ms(), bounds.duration_ms());

    kani::cover!(bounds.duration_ms() == 0);
    kani::cover!(folded.queue_wait_ms > 0 && folded.tool_exec_ms > 0);
    kani::cover!(
        folded.gross_permission_wait_ms > folded.waiting_on_user_permission_ms
            && folded.waiting_on_user_permission_ms == 0
    );
    kani::cover!(folded.waiting_on_helper_screening_ms > 0 && folded.agent_compute_ms > 0);
}

#[kani::proof]
#[kani::unwind(12)]
fn proof_atrace_001_parallel_tool_dominates_waits() {
    let submitted_ms = u64::from(kani::any::<u16>());
    let start_offset = u64::from(kani::any::<u16>());
    let span = u64::from(kani::any::<u16>());
    kani::assume(span > 0);

    let active_start = submitted_ms + start_offset;
    let settled_ms = active_start + span;
    let bounds = TurnBounds {
        submitted_ms,
        started_ms: Some(active_start),
        settled_ms,
    };

    let (ask_screen, ask_question) =
        owner_ask_windows(active_start, Some(active_start + (span / 2)), settled_ms);
    let screen_window = ask_screen.unwrap_or(TimelineWindow::helper_screening(0, 0));
    let question_window = ask_question.unwrap_or(TimelineWindow::user_question(0, 0));

    let windows = [
        TimelineWindow::tool_exec(active_start, settled_ms),
        TimelineWindow::user_permission(active_start, settled_ms),
        screen_window,
        question_window,
    ];
    let folded = fold_turn_timeline(bounds, &windows);

    assert!(folded.holds_conservation(bounds));
    assert_eq!(folded.queue_wait_ms, start_offset);
    assert_eq!(folded.tool_exec_ms, span);
    assert_eq!(folded.waiting_on_user_permission_ms, 0);
    assert_eq!(folded.waiting_on_user_question_ms, 0);
    assert_eq!(folded.waiting_on_helper_screening_ms, 0);
    assert_eq!(folded.agent_compute_ms, 0);
    assert_eq!(folded.gross_permission_wait_ms, span);

    kani::cover!(span >= 4 && folded.gross_question_wait_ms > 0);
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_atrace_001_session_sum_conserved() {
    let b1 = TurnBounds {
        submitted_ms: u64::from(kani::any::<u32>()),
        started_ms: kani::any::<bool>().then(|| u64::from(kani::any::<u32>())),
        settled_ms: u64::from(kani::any::<u32>()),
    };
    let b2 = TurnBounds {
        submitted_ms: u64::from(kani::any::<u32>()),
        started_ms: kani::any::<bool>().then(|| u64::from(kani::any::<u32>())),
        settled_ms: u64::from(kani::any::<u32>()),
    };
    let w1 = [TimelineWindow {
        kind: any_activity_kind(),
        start_ms: u64::from(kani::any::<u32>()),
        end_ms: u64::from(kani::any::<u32>()),
    }];
    let w2 = [TimelineWindow {
        kind: any_activity_kind(),
        start_ms: u64::from(kani::any::<u32>()),
        end_ms: u64::from(kani::any::<u32>()),
    }];

    let t1 = fold_turn_timeline(b1, &w1);
    let t2 = fold_turn_timeline(b2, &w2);
    let mut session = SessionTimeline::new();
    session.record_turn(t1);
    session.record_turn(t2);

    assert_eq!(session.turn_count, 2);
    assert_eq!(session.total_ms(), b1.duration_ms() + b2.duration_ms());
    assert_eq!(
        session.human_wait_ms(),
        t1.human_wait_ms() + t2.human_wait_ms()
    );

    kani::cover!(t1.total_ms() > 0 && t2.total_ms() > 0);
}
