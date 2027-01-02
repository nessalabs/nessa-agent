use crate::spin_detector::PathEditHistory;
use crate::{
    ContextUsage, FailureStreak, HumanDecision, PermissionEvolutionCore,
    PermissionEvolutionProposal, PermissionObservation, ScopePermissionState, SpinDetectorCore,
    SpinStep, SpinVerdict, ToolCallKind, ToolCallOutcome, SCOPED_ALLOW_MIN_CONSECUTIVE_ALLOWS,
    SCOPED_ALLOW_MIN_CUMULATIVE_WAIT_MS,
};

fn any_scope_entry() -> Option<(u8, ScopePermissionState)> {
    kani::any::<bool>().then(|| {
        (
            kani::any(),
            ScopePermissionState {
                consecutive_human_allows: kani::any(),
                consecutive_human_denies: kani::any(),
                human_denies: kani::any(),
                cumulative_wait_ms: kani::any(),
                post_allow_reversals: kani::any(),
                auto_rule_reversals: kani::any(),
                tainted_by_prior_eviction: kani::any(),
            },
        )
    })
}

fn any_path_entry() -> Option<PathEditHistory<u8>> {
    kani::any::<bool>().then(|| PathEditHistory {
        path_id: kani::any(),
        prev2_blob: kani::any::<bool>().then(kani::any),
        prev1_blob: kani::any::<bool>().then(kani::any),
        alternating_states: kani::any(),
    })
}

fn any_spin_step() -> SpinStep<u8> {
    match kani::any::<u8>() & 3 {
        0 => SpinStep::UserInput,
        1 => SpinStep::ToolCall {
            tool_id: kani::any(),
            target_fingerprint: kani::any(),
            kind: match kani::any::<u8>() & 3 {
                0 => ToolCallKind::Command,
                1 => ToolCallKind::VerificationCommand,
                2 => ToolCallKind::NonCommandRead,
                _ => ToolCallKind::Action,
            },
            outcome: match kani::any::<u8>() & 3 {
                0 => ToolCallOutcome::Succeeded,
                1 => ToolCallOutcome::ExecutedFault,
                2 => ToolCallOutcome::DeniedByPerson,
                _ => ToolCallOutcome::DeniedByPolicy,
            },
        },
        2 => SpinStep::FileEdit {
            path_id: kani::any(),
            before_blob: kani::any::<bool>().then(kani::any),
            after_blob: kani::any(),
        },
        _ => SpinStep::ContextUsage(ContextUsage {
            burned_tokens_since_user_input: kani::any(),
            context_window_tokens: kani::any(),
        }),
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_eguard_001_no_unsafe_allow_suggestion() {
    assert!(PermissionEvolutionCore::<u8, 2>::new().invariant());
    let mut core = PermissionEvolutionCore::<u8, 2> {
        entries: [any_scope_entry(), any_scope_entry()],
        overflow_had_deny_or_reversal: kani::any(),
    };
    kani::assume(core.invariant());

    let obs = PermissionObservation {
        scope_key: kani::any(),
        human_decision: if kani::any() {
            HumanDecision::Allow
        } else {
            HumanDecision::Deny
        },
        wait_ms: kani::any(),
        followed_by_stop_or_undo_within_60s: kani::any(),
        existing_auto_rule: kani::any(),
    };
    let had_prior_taint = core.overflow_had_deny_or_reversal()
        || core
            .state_for(obs.scope_key)
            .is_some_and(ScopePermissionState::is_tainted);
    let has_current_deny_or_reversal =
        obs.human_decision == HumanDecision::Deny || obs.followed_by_stop_or_undo_within_60s;

    let proposal = core.observe(obs);
    assert!(core.invariant());

    if had_prior_taint || has_current_deny_or_reversal || obs.existing_auto_rule {
        assert!(!matches!(
            proposal,
            Some(PermissionEvolutionProposal::SuggestScopedAllow { .. })
        ));
    }
    if matches!(
        proposal,
        Some(PermissionEvolutionProposal::SuggestScopedAllow { .. })
    ) {
        let after = core.state_for(obs.scope_key).unwrap_or_default();
        assert!(after.consecutive_human_allows() >= SCOPED_ALLOW_MIN_CONSECUTIVE_ALLOWS);
        assert!(after.human_denies() == 0);
        assert!(after.cumulative_wait_ms() >= SCOPED_ALLOW_MIN_CUMULATIVE_WAIT_MS);
        assert!(after.post_allow_reversals() == 0);
        assert!(!after.is_tainted());
        assert!(!obs.existing_auto_rule);
        kani::cover!();
    }
    kani::cover!(
        had_prior_taint
            && obs.human_decision == HumanDecision::Allow
            && !obs.followed_by_stop_or_undo_within_60s
            && !obs.existing_auto_rule
            && proposal.is_none()
    );
    kani::cover!(matches!(
        proposal,
        Some(PermissionEvolutionProposal::SuggestPauseAutoRule { .. })
    ));
    kani::cover!(matches!(
        proposal,
        Some(PermissionEvolutionProposal::SuggestScopedForbid { .. })
    ));
}

#[kani::proof]
#[kani::unwind(4)]
fn proof_eguard_002_denials_never_trigger_spin() {
    assert!(SpinDetectorCore::<u8, 2>::new().invariant());
    let mut detector = SpinDetectorCore::<u8, 2> {
        streak: kani::any::<bool>().then(|| FailureStreak {
            tool_id: kani::any(),
            target_fingerprint: kani::any(),
            count: kani::any(),
        }),
        read_streak: kani::any::<bool>().then(|| FailureStreak {
            tool_id: kani::any(),
            target_fingerprint: kani::any(),
            count: kani::any(),
        }),
        paths: [any_path_entry(), any_path_entry()],
        next_evict_slot: usize::from(kani::any::<bool>()),
        failed_command_since_pass: kani::any(),
        executed_tool_calls_since_user_input: kani::any(),
        executed_faults_since_user_input: kani::any(),
        passing_verifications_since_user_input: kani::any(),
        context_usage: ContextUsage {
            burned_tokens_since_user_input: kani::any(),
            context_window_tokens: kani::any(),
        },
    };
    kani::assume(detector.invariant());

    let step = any_spin_step();
    let streak_before = detector.identical_failure_streak();
    let calls_before = detector.executed_tool_calls_since_user_input();
    let faults_before = detector.executed_faults_since_user_input();

    let verdict = detector.observe(step);
    assert!(detector.invariant());

    if let SpinStep::ToolCall { kind, outcome, .. } = step {
        if outcome.is_denial() {
            assert!(verdict.is_none());
            assert!(detector.identical_failure_streak() == streak_before);
            assert!(detector.executed_tool_calls_since_user_input() == calls_before);
            assert!(detector.executed_faults_since_user_input() == faults_before);
            kani::cover!(outcome == ToolCallOutcome::DeniedByPerson);
            kani::cover!(outcome == ToolCallOutcome::DeniedByPolicy);
        }
        if outcome == ToolCallOutcome::Succeeded
            && matches!(
                kind,
                ToolCallKind::Command | ToolCallKind::VerificationCommand
            )
        {
            assert!(verdict.is_none());
            assert!(detector.identical_failure_streak().is_none());
            kani::cover!(kind == ToolCallKind::Command);
            kani::cover!(kind == ToolCallKind::VerificationCommand);
        }
    }
    kani::cover!(matches!(
        verdict,
        Some(SpinVerdict::IdenticalFailureStreak { .. })
    ));
    kani::cover!(matches!(
        verdict,
        Some(SpinVerdict::EditRevertOscillation { .. })
    ));
    kani::cover!(matches!(
        verdict,
        Some(SpinVerdict::UnproductiveContextBurn)
    ));
}
