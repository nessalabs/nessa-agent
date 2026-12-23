use super::shared_use;
use crate::conversation::application::SharedUse;

/// The commands a share can admit are named in one place: Drive and Comment
/// commands, and reading or pausing a person's own questions. Nothing else.
#[test]
fn a_share_admits_only_drive_comment_and_its_persons_questions() {
    assert_eq!(shared_use("conversation.send"), Some(SharedUse::Drive));
    assert_eq!(shared_use("conversation.message"), Some(SharedUse::Comment));
    assert_eq!(shared_use("conversation.decisions"), Some(SharedUse::Drive));
    assert_eq!(
        shared_use("conversation.pauseAutoPick"),
        Some(SharedUse::Drive)
    );
    assert_eq!(shared_use("conversation.remove"), None);
    assert_eq!(shared_use("conversation.setModel"), None);
}
