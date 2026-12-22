use crate::decision_helper::{
    apply_screening_verdict, auto_pick_due_if_shown, fold_agreement, initial_screening_state,
    next_helper_turn_step, sweep_screening_deadline, AskScreeningKind, EasyChoices,
    HelperCapabilities, HelperTurnStep, ScreeningPhase, ScreeningVerdictKind,
    ScreeningVerdictResult, HELPER_TURN_RETRY_WINDOW_MS, SCREENING_TIMEOUT_MS,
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
fn proof_late_verdict_always_dropped_and_settling_verdicts_only_eligible() {
    let kind = any_kind();
    let verdict = any_verdict();
    let shown_at_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();

    assert_eq!(
        apply_screening_verdict(ScreeningPhase::Shown { shown_at_ms }, kind, verdict, now_ms,),
        ScreeningVerdictResult::DroppedLate
    );
    assert_eq!(
        apply_screening_verdict(ScreeningPhase::Settled, kind, verdict, now_ms,),
        ScreeningVerdictResult::DroppedLate
    );
    let screening = ScreeningPhase::Screening {
        deadline_ms: shown_at_ms,
    };
    let answer_res = apply_screening_verdict(
        screening,
        AskScreeningKind::Decision,
        ScreeningVerdictKind::Answer,
        now_ms,
    );
    assert_eq!(answer_res, ScreeningVerdictResult::AnswerEligible);
    let return_res = apply_screening_verdict(
        screening,
        AskScreeningKind::Decision,
        ScreeningVerdictKind::Return,
        now_ms,
    );
    assert_eq!(return_res, ScreeningVerdictResult::ReturnEligible);
}

#[kani::proof]
fn proof_unshown_ask_never_has_auto_pick_due() {
    let pause_end_ms: Option<u64> = kani::any();
    let wait_ms: u64 = kani::any();
    assert_eq!(auto_pick_due_if_shown(None, pause_end_ms, wait_ms), None);

    let shown_at_ms: u64 = kani::any();
    assert_eq!(
        auto_pick_due_if_shown(Some(shown_at_ms), pause_end_ms, wait_ms),
        Some(auto_pick_due_ms(shown_at_ms, pause_end_ms, wait_ms))
    );
}

#[kani::proof]
fn proof_owed_helper_turn_is_submitted_until_closed_and_never_unowed() {
    let owed: bool = kani::any();
    let closed: bool = kani::any();
    let helper_on: bool = kani::any();
    let owed_since_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();
    let step = next_helper_turn_step(owed, closed, helper_on, owed_since_ms, now_ms);
    let expired = now_ms.saturating_sub(owed_since_ms) >= HELPER_TURN_RETRY_WINDOW_MS;
    assert_eq!(step == HelperTurnStep::Nothing, !owed || closed);
    assert_eq!(
        step == HelperTurnStep::Submit,
        owed && !closed && helper_on && !expired
    );
    kani::cover!(step == HelperTurnStep::Submit);
    kani::cover!(step == HelperTurnStep::CloseUnsent);
    kani::cover!(step == HelperTurnStep::Nothing);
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

#[kani::proof]
fn proof_helper_answers_only_when_chosen_and_screening() {
    let level = match kani::any::<u8>() % 3 {
        0 => EasyChoices::You,
        1 => EasyChoices::Wait,
        _ => EasyChoices::Helper,
    };
    let screen_on: bool = kani::any();
    assert_eq!(
        level.helper_answers(screen_on),
        screen_on && level == EasyChoices::Helper
    );
    assert_eq!(level.picks_after_wait(), level != EasyChoices::You);
    if level.helper_answers(screen_on) {
        assert!(level.picks_after_wait());
    }
    kani::cover!(level.helper_answers(screen_on));
}

#[kani::proof]
fn proof_answer_never_settles_an_unscreened_kind() {
    let kind = any_kind();
    let result = apply_screening_verdict(
        ScreeningPhase::Screening {
            deadline_ms: kani::any(),
        },
        kind,
        ScreeningVerdictKind::Answer,
        kani::any(),
    );
    assert_eq!(
        result == ScreeningVerdictResult::AnswerEligible,
        kind == AskScreeningKind::Decision
    );
}
