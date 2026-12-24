use super::{applied, code};
use crate::application::{ChannelError, CopyRefusal, FolderRefusal};
use nessa_product_values::Applied;

#[test]
fn spec_sessarea_062_each_refusal_has_its_code_and_says_whether_anything_happened() {
    use Applied::{No, Unknown};
    for (error, told, happened) in [
        (ChannelError::InvalidInput, "invalid_request", No),
        (ChannelError::Forbidden, "not_allowed", No),
        (ChannelError::NotConfigured, "not_supported", No),
        (
            ChannelError::Folder(FolderRefusal::NotFound),
            "project_folder_not_found",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::NotADirectory),
            "project_folder_not_a_directory",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::Refused),
            "project_folder_refused",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::Unavailable),
            "unavailable",
            No,
        ),
        (
            ChannelError::ResourceNotFound,
            "project_resource_not_found",
            No,
        ),
        (ChannelError::LimitReached, "project_limit_reached", No),
        (ChannelError::RequestConflict, "request_reused", No),
        (ChannelError::Storage, "unavailable", Unknown),
        (ChannelError::Unavailable, "busy", Unknown),
        (ChannelError::PlaceChanged, "revision_moved", No),
        (ChannelError::BoxNotFound, "box_not_found", No),
        (ChannelError::OwnerRequired, "owner_required", No),
        (ChannelError::HoldsIssues, "project_holds_issues", Unknown),
        (
            ChannelError::ProfileNotUsable,
            "profile_not_usable",
            Unknown,
        ),
        (
            ChannelError::Copy(CopyRefusal::TooLarge),
            "project_folder_too_large",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Gone),
            "folder_pack_gone",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Invalid),
            "invalid_request",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Mismatch),
            "folder_pack_mismatch",
            Unknown,
        ),
        (
            ChannelError::Copy(CopyRefusal::Unavailable),
            "unavailable",
            Unknown,
        ),
    ] {
        assert_eq!(code(error).as_str(), told, "{error:?}");
        assert_eq!(applied(error), happened, "{error:?}");
    }
}
