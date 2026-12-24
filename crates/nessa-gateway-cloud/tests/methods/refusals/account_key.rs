use super::{not_changed, AccountKeyProblem, ChangeProblem, KeyServiceProblem};

#[test]
fn a_key_change_that_may_have_reached_the_cloud_is_not_called_undone() {
    for (problem, sure) in [
        (AccountKeyProblem::VaultLocked, true),
        (AccountKeyProblem::NotConnected, true),
        (AccountKeyProblem::AlreadyExists, true),
        (AccountKeyProblem::Replaced { version: 2 }, true),
        (AccountKeyProblem::ApprovalNumberWrong, true),
        (KeyServiceProblem::SignInRequired.into(), true),
        (KeyServiceProblem::KeyInUse.into(), false),
        (AccountKeyProblem::NotTrusted, false),
        (AccountKeyProblem::StorageUnavailable, false),
        (AccountKeyProblem::AuditUnavailable, false),
    ] {
        assert_eq!(not_changed(ChangeProblem::Key(problem)).is_sure(), sure);
    }
    assert!(not_changed(ChangeProblem::NotConfirmed).is_sure());
    assert!(not_changed(ChangeProblem::RequestReused).is_sure());
}
