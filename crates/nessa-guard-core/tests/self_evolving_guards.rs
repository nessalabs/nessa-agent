use nessa_guard_core::{
    ContextUsage, HumanDecision, PermissionEvolutionCore, PermissionEvolutionProposal,
    PermissionObservation, SpinDetectorCore, SpinStep, SpinVerdict, ToolCallKind, ToolCallOutcome,
};

fn obs<Scope>(
    scope_key: Scope,
    human_decision: HumanDecision,
    wait_ms: u64,
    reversal_within_60s: bool,
    existing_auto_rule: bool,
) -> PermissionObservation<Scope> {
    PermissionObservation {
        scope_key,
        human_decision,
        wait_ms,
        followed_by_stop_or_undo_within_60s: reversal_within_60s,
        existing_auto_rule,
    }
}

fn call<Id>(
    tool_id: Id,
    target_fingerprint: Id,
    kind: ToolCallKind,
    outcome: ToolCallOutcome,
) -> SpinStep<Id> {
    SpinStep::ToolCall {
        tool_id,
        target_fingerprint,
        kind,
        outcome,
    }
}

fn edit<Id>(path_id: Id, before_blob: Option<Id>, after_blob: Id) -> SpinStep<Id> {
    SpinStep::FileEdit {
        path_id,
        before_blob,
        after_blob,
    }
}

fn usage(burned_tokens_since_user_input: u64, context_window_tokens: u64) -> SpinStep<u32> {
    SpinStep::ContextUsage(ContextUsage {
        burned_tokens_since_user_input,
        context_window_tokens,
    })
}

#[test]
fn spec_eguard_001_no_unsafe_allow_suggestion() {
    let mut denied = PermissionEvolutionCore::<&str>::new();
    assert_eq!(
        denied.observe(obs("cmd:test", HumanDecision::Deny, 2_000, false, false)),
        None
    );
    for _ in 0..8 {
        assert_eq!(
            denied.observe(obs("cmd:test", HumanDecision::Allow, 10_000, false, false)),
            None
        );
    }

    let mut reversed = PermissionEvolutionCore::<&str>::new();
    assert_eq!(
        reversed.observe(obs("cmd:clean", HumanDecision::Allow, 8_000, true, false)),
        None
    );
    for _ in 0..8 {
        assert_eq!(
            reversed.observe(obs("cmd:clean", HumanDecision::Allow, 10_000, false, false)),
            None
        );
    }

    let mut bounded = PermissionEvolutionCore::<u8, 2>::new();
    assert_eq!(
        bounded.observe(obs(1, HumanDecision::Deny, 1_000, false, false)),
        None
    );
    assert_eq!(
        bounded.observe(obs(2, HumanDecision::Deny, 1_000, false, false)),
        None
    );
    assert_eq!(
        bounded.observe(obs(3, HumanDecision::Allow, 10_000, false, false)),
        None
    );
    assert!(bounded.overflow_had_deny_or_reversal());
    for _ in 0..6 {
        assert_eq!(
            bounded.observe(obs(1, HumanDecision::Allow, 10_000, false, false)),
            None
        );
        assert_eq!(
            bounded.observe(obs(3, HumanDecision::Allow, 10_000, false, false)),
            None
        );
    }
}

#[test]
fn spec_eguard_002_denials_never_trigger_spin() {
    let mut detector = SpinDetectorCore::<u32>::new();
    assert_eq!(detector.observe(usage(60_000, 200_000)), None);
    for _ in 0..20 {
        assert_eq!(
            detector.observe(call(
                7,
                99,
                ToolCallKind::Command,
                ToolCallOutcome::DeniedByPerson
            )),
            None
        );
        assert_eq!(
            detector.observe(call(
                7,
                99,
                ToolCallKind::Action,
                ToolCallOutcome::DeniedByPolicy
            )),
            None
        );
    }
    assert_eq!(detector.executed_tool_calls_since_user_input(), 0);
    assert_eq!(detector.executed_faults_since_user_input(), 0);

    for target in 0..12 {
        let outcome = if target < 7 {
            ToolCallOutcome::ExecutedFault
        } else {
            ToolCallOutcome::Succeeded
        };
        let _ = detector.observe(call(100 + target, target, ToolCallKind::Action, outcome));
    }
    assert_eq!(
        detector.observe(call(
            500,
            1,
            ToolCallKind::Command,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            501,
            2,
            ToolCallKind::VerificationCommand,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(detector.passing_verifications_since_user_input(), 1);
}

#[test]
fn spec_eguard_003_scoped_allow_threshold() {
    let mut core = PermissionEvolutionCore::<&str>::new();
    for _ in 0..4 {
        assert_eq!(
            core.observe(obs(
                "cmd:pnpm-test",
                HumanDecision::Allow,
                7_000,
                false,
                false
            )),
            None
        );
    }
    assert_eq!(
        core.observe(obs(
            "cmd:pnpm-test",
            HumanDecision::Allow,
            1_500,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "cmd:pnpm-test",
            HumanDecision::Allow,
            500,
            false,
            false
        )),
        Some(PermissionEvolutionProposal::SuggestScopedAllow {
            scope_key: "cmd:pnpm-test",
        })
    );
    assert_eq!(
        core.observe(obs(
            "cmd:pnpm-test",
            HumanDecision::Allow,
            5_000,
            false,
            true
        )),
        None
    );
}

#[test]
fn spec_eguard_003_pause_auto_rule_on_reversals() {
    let mut core = PermissionEvolutionCore::<&str>::new();
    assert_eq!(
        core.observe(obs("folder:/tmp/work", HumanDecision::Allow, 0, true, true)),
        None
    );
    assert_eq!(
        core.observe(obs(
            "folder:/tmp/work",
            HumanDecision::Allow,
            0,
            false,
            true
        )),
        None
    );
    assert_eq!(
        core.observe(obs("folder:/tmp/work", HumanDecision::Allow, 0, true, true)),
        Some(PermissionEvolutionProposal::SuggestPauseAutoRule {
            scope_key: "folder:/tmp/work",
        })
    );
    assert_eq!(
        core.observe(obs(
            "folder:/tmp/work",
            HumanDecision::Allow,
            0,
            false,
            true
        )),
        None
    );
}

#[test]
fn spec_eguard_003_scoped_forbid_on_consecutive_denies() {
    let mut core = PermissionEvolutionCore::<&str>::new();
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Deny,
            1_000,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Deny,
            1_000,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Allow,
            1_000,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Deny,
            1_000,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Deny,
            1_000,
            false,
            false
        )),
        None
    );
    assert_eq!(
        core.observe(obs(
            "site:bad.example",
            HumanDecision::Deny,
            1_000,
            false,
            false
        )),
        Some(PermissionEvolutionProposal::SuggestScopedForbid {
            scope_key: "site:bad.example",
        })
    );
}

#[test]
fn spec_eguard_004_identical_failure_streak_ignores_denials_and_reads() {
    let mut detector = SpinDetectorCore::<u64>::new();
    assert_eq!(
        detector.observe(call(
            10,
            42,
            ToolCallKind::Command,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            20,
            100,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            30,
            200,
            ToolCallKind::Command,
            ToolCallOutcome::DeniedByPerson
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            10,
            42,
            ToolCallKind::Command,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            21,
            101,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            31,
            201,
            ToolCallKind::Action,
            ToolCallOutcome::DeniedByPolicy
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            10,
            42,
            ToolCallKind::Command,
            ToolCallOutcome::ExecutedFault
        )),
        Some(SpinVerdict::IdenticalFailureStreak { count: 3 })
    );
    assert_eq!(detector.executed_faults_since_user_input(), 4);

    let mut read_spin = SpinDetectorCore::<u64>::new();
    assert_eq!(
        read_spin.observe(call(
            22,
            102,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(
        read_spin.observe(call(
            20,
            100,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(
        read_spin.observe(call(
            22,
            102,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(
        read_spin.observe(call(
            22,
            102,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::ExecutedFault
        )),
        Some(SpinVerdict::IdenticalFailureStreak { count: 3 })
    );
}

#[test]
fn spec_eguard_004_edit_revert_oscillation_with_failing_command() {
    let mut detector = SpinDetectorCore::<u64>::new();
    assert_eq!(detector.observe(edit(1, Some(100), 200)), None);
    assert_eq!(
        detector.observe(call(
            9,
            90,
            ToolCallKind::VerificationCommand,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
    assert_eq!(detector.observe(edit(1, Some(200), 100)), None);
    assert_eq!(
        detector.observe(edit(1, Some(100), 200)),
        Some(SpinVerdict::EditRevertOscillation { cycles: 1 })
    );
    assert_eq!(
        detector.observe(call(
            9,
            90,
            ToolCallKind::VerificationCommand,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(
        detector.observe(call(
            9,
            91,
            ToolCallKind::Command,
            ToolCallOutcome::ExecutedFault
        )),
        None
    );
}

#[test]
fn spec_eguard_004_unproductive_context_burn() {
    let mut detector = SpinDetectorCore::<u32>::new();
    for step_idx in 0..11 {
        let outcome = if step_idx < 6 {
            ToolCallOutcome::ExecutedFault
        } else {
            ToolCallOutcome::Succeeded
        };
        assert_eq!(
            detector.observe(call(
                1_000 + step_idx,
                step_idx,
                ToolCallKind::NonCommandRead,
                outcome
            )),
            None
        );
    }
    assert_eq!(detector.observe(usage(49_999, 200_000)), None);
    assert_eq!(
        detector.observe(call(
            2_000,
            99,
            ToolCallKind::NonCommandRead,
            ToolCallOutcome::Succeeded
        )),
        None
    );
    assert_eq!(
        detector.observe(usage(50_000, 200_000)),
        Some(SpinVerdict::UnproductiveContextBurn)
    );
    assert_eq!(detector.observe(SpinStep::UserInput), None);
    assert_eq!(detector.executed_tool_calls_since_user_input(), 0);
}
