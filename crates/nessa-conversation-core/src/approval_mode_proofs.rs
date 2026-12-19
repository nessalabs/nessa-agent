use super::approval_mode::{
    resolve_step_down, resolved_mode, valid_persisted_target_mode, ApprovalMode, ModeStep,
    PriorModeProbe,
};

#[kani::proof]
fn proof_approval_mode_never_escalates() {
    let prior = kani::any::<ApprovalMode>();
    let probe = kani::any::<PriorModeProbe>();
    let step = resolve_step_down(prior, probe);
    let target = resolved_mode(prior, probe);

    match step {
        ModeStep::Preserve(mode) => {
            kani::cover!(mode == ApprovalMode::Ask);
            kani::cover!(mode == ApprovalMode::Auto);
            kani::cover!(mode == ApprovalMode::Full);
            assert_eq!(probe, PriorModeProbe::Available);
            assert_eq!(mode, prior);
            assert_eq!(target, Some(prior));
        }
        ModeStep::StepDownToAsk => {
            kani::cover!(prior == ApprovalMode::Auto);
            kani::cover!(prior == ApprovalMode::Full);
            assert_eq!(probe, PriorModeProbe::ApprovalModeUnavailable);
            assert_ne!(prior, ApprovalMode::Ask);
            assert_eq!(target, Some(ApprovalMode::Ask));
        }
        ModeStep::PropagateError => {
            kani::cover!(probe == PriorModeProbe::OtherError);
            kani::cover!(
                probe == PriorModeProbe::ApprovalModeUnavailable && prior == ApprovalMode::Ask
            );
            assert!(
                probe == PriorModeProbe::OtherError
                    || (probe == PriorModeProbe::ApprovalModeUnavailable
                        && prior == ApprovalMode::Ask)
            );
            assert_eq!(target, None);
        }
    }

    if let Some(mode) = target {
        // Never escalates permissiveness: Ask < Auto < Full.
        assert!(mode <= prior);
        // Every resolved target mode satisfies the persisted switch-row invariant.
        assert!(valid_persisted_target_mode(prior, mode));
    }
}

#[kani::proof]
fn proof_persisted_target_mode_never_escalates() {
    let prior = kani::any::<ApprovalMode>();
    let target = kani::any::<ApprovalMode>();
    let valid = valid_persisted_target_mode(prior, target);

    kani::cover!(valid && target == prior);
    kani::cover!(valid && target < prior);
    kani::cover!(!valid && target > prior);
    kani::cover!(!valid && target < prior);

    if valid {
        assert!(target <= prior);
        assert!(target == prior || target == ApprovalMode::Ask);
    }
}
