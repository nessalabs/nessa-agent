use super::{not_built, refused, BuildersProblem, PageProblem, PagesProblem};

#[test]
fn only_an_unconfirmed_page_change_may_have_happened() {
    assert!(!refused(PageProblem::Unconfirmed).is_sure());
    for problem in [
        PageProblem::InvalidRequest,
        PageProblem::TurnEnded,
        PageProblem::LimitReached(None),
        PageProblem::Paused { for_everyone: None },
    ] {
        assert!(refused(problem).is_sure());
    }
}

#[test]
fn a_build_that_may_have_reached_the_cloud_is_not_called_undone() {
    for problem in [
        PagesProblem::Unconfirmed.into(),
        PagesProblem::Malformed.into(),
        BuildersProblem::AuditUnfinished,
        BuildersProblem::StorageUnavailable,
    ] {
        assert!(!not_built(problem).is_sure());
    }
    for problem in [
        PagesProblem::Unavailable.into(),
        PagesProblem::Changed.into(),
        PagesProblem::LimitReached(None).into(),
        BuildersProblem::InvalidLink,
        BuildersProblem::AuditUnavailable,
        BuildersProblem::VaultLocked,
        BuildersProblem::RequestReused,
    ] {
        assert!(not_built(problem).is_sure());
    }
}
