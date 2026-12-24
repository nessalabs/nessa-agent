use super::{applied, code};
use crate::application::{ChannelError, CopyRefusal, FolderRefusal};
use nessa_product_values::Applied;

#[test]
fn spec_sessarea_062_each_refusal_has_its_code_and_says_whether_anything_happened() {
    use Applied::{No, Unknown};
    for (error, told, happened) in [
        (ChannelError::InvalidInput, "invalid_request", No),
        (ChannelError::Forbidden, "forbidden", No),
        (
            ChannelError::NotConfigured,
            "conversations_not_configured",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::NotFound),
            "channel_folder_not_found",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::NotADirectory),
            "channel_folder_not_a_directory",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::Refused),
            "channel_folder_refused",
            No,
        ),
        (
            ChannelError::Folder(FolderRefusal::Unavailable),
            "channel_storage_unavailable",
            No,
        ),
        (
            ChannelError::ResourceNotFound,
            "channel_resource_not_found",
            No,
        ),
        (ChannelError::LimitReached, "channel_limit_reached", No),
        (
            ChannelError::RequestConflict,
            "channel_request_conflict",
            No,
        ),
        (
            ChannelError::Storage,
            "channel_storage_unavailable",
            Unknown,
        ),
        (
            ChannelError::Unavailable,
            "temporarily_unavailable",
            Unknown,
        ),
        (ChannelError::PlaceChanged, "place_changed", No),
        (ChannelError::BoxNotFound, "box_not_found", No),
        (ChannelError::OwnerRequired, "owner_required", No),
        (ChannelError::HoldsIssues, "channel_holds_issues", Unknown),
        (
            ChannelError::ProfileNotUsable,
            "profile_not_usable",
            Unknown,
        ),
        (
            ChannelError::Copy(CopyRefusal::TooLarge),
            "channel_folder_too_large",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Gone),
            "channel_copy_gone",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Invalid),
            "invalid_request",
            No,
        ),
        (
            ChannelError::Copy(CopyRefusal::Mismatch),
            "channel_copy_mismatch",
            Unknown,
        ),
        (
            ChannelError::Copy(CopyRefusal::Unavailable),
            "channel_storage_unavailable",
            Unknown,
        ),
    ] {
        assert_eq!(code(error).as_str(), told, "{error:?}");
        assert_eq!(applied(error), happened, "{error:?}");
    }
}
