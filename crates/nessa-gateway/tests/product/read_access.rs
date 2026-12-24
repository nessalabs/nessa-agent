use super::shared_use;
use crate::conversation::application::SharedUse;

/// The commands a share can admit are named in one place: Drive and Comment
/// commands, and reading or pausing a person's own questions. Nothing else.
#[test]
fn a_share_admits_only_drive_comment_and_its_persons_questions() {
    assert_eq!(shared_use("sessions.send"), Some(SharedUse::Drive));
    assert_eq!(shared_use("sessions.addNote"), Some(SharedUse::Comment));
    assert_eq!(shared_use("sessions.listDecisions"), Some(SharedUse::Drive));
    assert_eq!(shared_use("decisions.setAutoPick"), Some(SharedUse::Drive));
    assert_eq!(shared_use("turns.remove"), None);
    assert_eq!(shared_use("sessions.setModel"), None);
}
