//! Pure approval-mode step-down resolution for conversation switches.
//!
//! When switching agents or models, the target selection is probed with `prior_mode`.
//! If that fails with `ApprovalModeUnavailable` and `prior_mode != Ask`, the switch
//! steps down to `Ask`. Otherwise `prior_mode` is preserved or the error is propagated.
//! A switch never escalates approval mode.

/// Persisted approval mode ordered from least permissive (`Ask`) to most permissive (`Full`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum ApprovalMode {
    /// Prompt the user for every guarded action.
    Ask,
    /// Allow standard actions automatically while asking for elevated ones.
    Auto,
    /// Full autonomy without interactive approval prompts.
    Full,
}

/// Outcome of probing whether the target agent/model offers `prior_mode`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum PriorModeProbe {
    /// The target selection offers `prior_mode`.
    Available,
    /// The target selection refused `prior_mode` with `ApprovalModeUnavailable`.
    ApprovalModeUnavailable,
    /// Probing failed for another reason that must propagate without step-down.
    OtherError,
}

/// Action to take after probing `prior_mode` on the target selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModeStep {
    /// Keep `prior_mode` without stepping down.
    Preserve(ApprovalMode),
    /// Step down to [`ApprovalMode::Ask`] and resolve under `Ask`.
    StepDownToAsk,
    /// Propagate the probe error without stepping down.
    PropagateError,
}

/// Decide whether to preserve `prior_mode`, step down to `Ask`, or propagate an error.
#[must_use]
pub fn resolve_step_down(prior_mode: ApprovalMode, probe: PriorModeProbe) -> ModeStep {
    match probe {
        PriorModeProbe::Available => ModeStep::Preserve(prior_mode),
        PriorModeProbe::ApprovalModeUnavailable if prior_mode != ApprovalMode::Ask => {
            ModeStep::StepDownToAsk
        }
        PriorModeProbe::ApprovalModeUnavailable | PriorModeProbe::OtherError => {
            ModeStep::PropagateError
        }
    }
}

/// The resulting target approval mode when resolution succeeds, or `None` when an error propagates.
#[must_use]
pub fn resolved_mode(prior_mode: ApprovalMode, probe: PriorModeProbe) -> Option<ApprovalMode> {
    match resolve_step_down(prior_mode, probe) {
        ModeStep::Preserve(mode) => Some(mode),
        ModeStep::StepDownToAsk => Some(ApprovalMode::Ask),
        ModeStep::PropagateError => None,
    }
}

/// Whether a persisted `target_mode` on a switch row is valid relative to `prior_mode`.
///
/// A switch may only keep `prior_mode` or step down to `Ask`; it may never escalate
/// or change to an unrelated mode (such as `Full -> Auto`).
#[must_use]
pub fn valid_persisted_target_mode(prior_mode: ApprovalMode, target_mode: ApprovalMode) -> bool {
    target_mode == prior_mode || target_mode == ApprovalMode::Ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_preserves_prior_mode() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto, ApprovalMode::Full] {
            assert_eq!(
                resolve_step_down(mode, PriorModeProbe::Available),
                ModeStep::Preserve(mode)
            );
            assert_eq!(resolved_mode(mode, PriorModeProbe::Available), Some(mode));
        }
    }

    #[test]
    fn unavailable_steps_down_non_ask_to_ask() {
        assert_eq!(
            resolve_step_down(ApprovalMode::Full, PriorModeProbe::ApprovalModeUnavailable),
            ModeStep::StepDownToAsk
        );
        assert_eq!(
            resolve_step_down(ApprovalMode::Auto, PriorModeProbe::ApprovalModeUnavailable),
            ModeStep::StepDownToAsk
        );
        assert_eq!(
            resolve_step_down(ApprovalMode::Ask, PriorModeProbe::ApprovalModeUnavailable),
            ModeStep::PropagateError
        );
    }

    #[test]
    fn other_error_always_propagates() {
        for mode in [ApprovalMode::Ask, ApprovalMode::Auto, ApprovalMode::Full] {
            assert_eq!(
                resolve_step_down(mode, PriorModeProbe::OtherError),
                ModeStep::PropagateError
            );
        }
    }

    #[test]
    fn persisted_target_mode_rejects_escalation_and_full_to_auto() {
        assert!(valid_persisted_target_mode(
            ApprovalMode::Full,
            ApprovalMode::Full
        ));
        assert!(valid_persisted_target_mode(
            ApprovalMode::Full,
            ApprovalMode::Ask
        ));
        assert!(!valid_persisted_target_mode(
            ApprovalMode::Full,
            ApprovalMode::Auto
        ));
        assert!(!valid_persisted_target_mode(
            ApprovalMode::Ask,
            ApprovalMode::Auto
        ));
        assert!(!valid_persisted_target_mode(
            ApprovalMode::Ask,
            ApprovalMode::Full
        ));
        assert!(!valid_persisted_target_mode(
            ApprovalMode::Auto,
            ApprovalMode::Full
        ));
    }
}
