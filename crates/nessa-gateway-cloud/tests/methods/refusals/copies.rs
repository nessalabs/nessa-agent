use super::{may_be_done, ChangeProblem};

#[test]
fn a_change_of_copies_is_surely_undone_only_when_it_was_refused_for_what_it_asked() {
    for (problem, sure) in [
        (ChangeProblem::ArtifactNotFound, true),
        (ChangeProblem::NotCopyable, true),
        (ChangeProblem::RequestReused, true),
        (ChangeProblem::VaultLocked, false),
        (ChangeProblem::NotConnected, false),
        (ChangeProblem::AccountKeyMissing, false),
        (ChangeProblem::CloudUnavailable, false),
        (ChangeProblem::StorageUnavailable, false),
    ] {
        assert_eq!(!may_be_done(&problem), sure);
    }
}
