use crate::decision_helper::{
    apply_screening_verdict, auto_pick_due_if_shown, can_dispatch_learn, can_dispatch_reason,
    can_settle_given_shown, fold_agreement, initial_screening_state, is_ask_visible_in_queue,
    sweep_screening_deadline, AskScreeningKind, HelperCapabilities, ScreeningPhase,
    ScreeningVerdictKind, ScreeningVerdictResult, TurnDispatchDecision, SCREENING_TIMEOUT_MS,
};
use crate::decision_voice_lease::auto_pick_due_ms;

fn any_kind() -> AskScreeningKind {
    match kani::any::<u8>() % 3 {
        0 => AskScreeningKind::Decision,
        1 => AskScreeningKind::Access,
        _ => AskScreeningKind::RuleQuestion,
    }
}

fn any_verdict() -> ScreeningVerdictKind {
    match kani::any::<u8>() % 3 {
        0 => ScreeningVerdictKind::Surface,
        1 => ScreeningVerdictKind::Return,
        _ => ScreeningVerdictKind::Answer,
    }
}

fn any_caps() -> HelperCapabilities {
    HelperCapabilities {
        screen_on: kani::any(),
        send_back_on: kani::any(),
        answer_on: kani::any(),
        helper_available: kani::any(),
    }
}

#[kani::proof]
fn proof_access_and_rule_asks_never_screened() {
    let caps = any_caps();
    let asked_at_ms: u64 = kani::any();
    let (access_phase, access_deadline) =
        initial_screening_state(AskScreeningKind::Access, caps, asked_at_ms);
    assert_eq!(
        access_phase,
        ScreeningPhase::Shown {
            shown_at_ms: asked_at_ms
        }
    );
    assert_eq!(access_deadline, None);

    let (rule_phase, rule_deadline) =
        initial_screening_state(AskScreeningKind::RuleQuestion, caps, asked_at_ms);
    assert_eq!(
        rule_phase,
        ScreeningPhase::Shown {
            shown_at_ms: asked_at_ms
        }
    );
    assert_eq!(rule_deadline, None);
    kani::cover!(caps.screen_on && caps.helper_available);
}

#[kani::proof]
fn proof_screening_deadline_always_surfaces_when_due() {
    let caps = HelperCapabilities {
        screen_on: true,
        send_back_on: kani::any(),
        answer_on: false,
        helper_available: true,
    };
    let asked_at_ms: u64 = kani::any();
    let (phase, deadline) = initial_screening_state(AskScreeningKind::Decision, caps, asked_at_ms);
    let expected_deadline = asked_at_ms.saturating_add(SCREENING_TIMEOUT_MS);
    assert_eq!(deadline, Some(expected_deadline));

    let now_ms: u64 = kani::any();
    let surfaced = sweep_screening_deadline(phase, now_ms);
    if now_ms >= expected_deadline {
        assert_eq!(surfaced, Some(now_ms));
    } else {
        assert_eq!(surfaced, None);
    }
    kani::cover!(surfaced.is_some());
    kani::cover!(surfaced.is_none());
}

#[kani::proof]
fn proof_late_verdict_always_dropped_and_answer_disabled() {
    let kind = any_kind();
    let verdict = any_verdict();
    let send_back_on: bool = kani::any();
    let answer_on: bool = kani::any();
    let shown_at_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();

    assert_eq!(
        apply_screening_verdict(
            ScreeningPhase::Shown { shown_at_ms },
            kind,
            verdict,
            send_back_on,
            answer_on,
            now_ms,
        ),
        ScreeningVerdictResult::DroppedLate
    );
    assert_eq!(
        apply_screening_verdict(
            ScreeningPhase::Settled,
            kind,
            verdict,
            send_back_on,
            answer_on,
            now_ms,
        ),
        ScreeningVerdictResult::DroppedLate
    );
    let screening = ScreeningPhase::Screening {
        deadline_ms: shown_at_ms,
    };
    let answer_res = apply_screening_verdict(
        screening,
        AskScreeningKind::Decision,
        ScreeningVerdictKind::Answer,
        send_back_on,
        answer_on,
        now_ms,
    );
    assert_eq!(answer_res, ScreeningVerdictResult::RejectedDisabled);
    kani::cover!(send_back_on && answer_on);
}

#[kani::proof]
fn proof_unshown_ask_never_has_auto_pick_due_or_ui_settle() {
    let pause_end_ms: Option<u64> = kani::any();
    let wait_ms: u64 = kani::any();
    assert_eq!(auto_pick_due_if_shown(None, pause_end_ms, wait_ms), None);
    assert!(!is_ask_visible_in_queue(None));
    assert!(!can_settle_given_shown(false, false, None));
    assert!(can_settle_given_shown(true, false, None));
    assert!(can_settle_given_shown(false, true, None));

    let shown_at_ms: u64 = kani::any();
    assert!(is_ask_visible_in_queue(Some(shown_at_ms)));
    assert_eq!(
        auto_pick_due_if_shown(Some(shown_at_ms), pause_end_ms, wait_ms),
        Some(auto_pick_due_ms(shown_at_ms, pause_end_ms, wait_ms))
    );
    assert!(!can_settle_given_shown(false, true, Some(shown_at_ms)));
}

#[kani::proof]
fn proof_learn_and_reason_exactly_once_and_confirm_only() {
    let is_confirmed: bool = kani::any();
    let already_sent: bool = kani::any();
    let decision = can_dispatch_learn(is_confirmed, already_sent);
    assert_eq!(
        decision == TurnDispatchDecision::Send,
        is_confirmed && !already_sent
    );
    assert_eq!(
        can_dispatch_learn(is_confirmed, true) == TurnDispatchDecision::Send,
        false
    );

    let has_reason: bool = kani::any();
    let reason_sent: bool = kani::any();
    let reason_decision = can_dispatch_reason(has_reason, reason_sent);
    assert_eq!(
        reason_decision == TurnDispatchDecision::Send,
        has_reason && !reason_sent
    );
    kani::cover!(decision == TurnDispatchDecision::Send);
    kani::cover!(decision == TurnDispatchDecision::SkipAlreadySent);
    kani::cover!(decision == TurnDispatchDecision::SkipNotConfirmed);
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_agreement_fold_bounded_and_exact() {
    let rows: [(Option<u8>, Option<u8>, bool); 4] = [
        (kani::any(), kani::any(), kani::any()),
        (kani::any(), kani::any(), kani::any()),
        (kani::any(), kani::any(), kani::any()),
        (kani::any(), kani::any(), kani::any()),
    ];
    let counts = fold_agreement(&rows);
    assert!(counts.guessed <= counts.predicted);
    assert!(counts.predicted <= 4);

    let mut expected_guessed = 0u64;
    let mut expected_predicted = 0u64;
    let mut i = 0usize;
    while i < 4 {
        let (p, a, by_person) = rows[i];
        if by_person {
            if let (Some(pv), Some(av)) = (p, a) {
                expected_predicted += 1;
                if pv == av {
                    expected_guessed += 1;
                }
            }
        }
        i += 1;
    }
    assert_eq!(counts.guessed, expected_guessed);
    assert_eq!(counts.predicted, expected_predicted);
    kani::cover!(counts.guessed > 0 && counts.guessed < counts.predicted);
}
