use super::{
    not_built, refused, BuildersProblem, PageErrorCode, PageProblem, PagesProblem, Refusal,
};

#[test]
fn a_page_change_that_reached_its_owner_may_have_happened() {
    for problem in [
        PageProblem::Unconfirmed,
        PageProblem::LimitReached(None),
        PageProblem::StorageUnavailable,
        PageProblem::InvalidRequest,
    ] {
        assert!(!refused(problem).is_sure());
    }
    for problem in [
        PagesProblem::Unconfirmed.into(),
        PagesProblem::LimitReached(None).into(),
        BuildersProblem::StorageUnavailable,
        BuildersProblem::InvalidLink,
    ] {
        assert!(!not_built(problem).is_sure());
    }
    assert!(Refusal::own(PageErrorCode::VaultLocked.as_str()).is_sure());
}
