use crate::application::{ChannelError, CopyRefusal, FolderRefusal};
use nessa_product_values::shapes::ChannelErrorCode;
use nessa_product_values::Applied;

pub fn code(error: ChannelError) -> ChannelErrorCode {
    match error {
        ChannelError::InvalidInput => ChannelErrorCode::InvalidRequest,
        ChannelError::Forbidden => ChannelErrorCode::Forbidden,
        ChannelError::NotConfigured => ChannelErrorCode::ConversationsNotConfigured,
        ChannelError::Folder(FolderRefusal::NotFound) => ChannelErrorCode::ChannelFolderNotFound,
        ChannelError::Folder(FolderRefusal::NotADirectory) => {
            ChannelErrorCode::ChannelFolderNotADirectory
        }
        ChannelError::Folder(FolderRefusal::Refused) => ChannelErrorCode::ChannelFolderRefused,
        ChannelError::Folder(FolderRefusal::Unavailable) | ChannelError::Storage => {
            ChannelErrorCode::ChannelStorageUnavailable
        }
        ChannelError::ResourceNotFound => ChannelErrorCode::ChannelResourceNotFound,
        ChannelError::LimitReached => ChannelErrorCode::ChannelLimitReached,
        ChannelError::RequestConflict => ChannelErrorCode::ChannelRequestConflict,
        ChannelError::Unavailable => ChannelErrorCode::TemporarilyUnavailable,
        ChannelError::PlaceChanged => ChannelErrorCode::PlaceChanged,
        ChannelError::BoxNotFound => ChannelErrorCode::BoxNotFound,
        ChannelError::HoldsIssues => ChannelErrorCode::ChannelHoldsIssues,
        ChannelError::OwnerRequired => ChannelErrorCode::OwnerRequired,
        ChannelError::ProfileNotUsable => ChannelErrorCode::ProfileNotUsable,
        ChannelError::Copy(CopyRefusal::TooLarge) => ChannelErrorCode::ChannelFolderTooLarge,
        ChannelError::Copy(CopyRefusal::Gone) => ChannelErrorCode::ChannelCopyGone,
        ChannelError::Copy(CopyRefusal::Mismatch) => ChannelErrorCode::ChannelCopyMismatch,
        ChannelError::Copy(CopyRefusal::Invalid) => ChannelErrorCode::InvalidRequest,
        ChannelError::Copy(CopyRefusal::Unavailable) => ChannelErrorCode::ChannelStorageUnavailable,
    }
}

pub fn applied(error: ChannelError) -> Applied {
    match error {
        ChannelError::InvalidInput
        | ChannelError::Forbidden
        | ChannelError::NotConfigured
        | ChannelError::Folder(_)
        | ChannelError::ResourceNotFound
        | ChannelError::LimitReached
        | ChannelError::RequestConflict
        | ChannelError::PlaceChanged
        | ChannelError::BoxNotFound
        | ChannelError::OwnerRequired
        | ChannelError::Copy(CopyRefusal::TooLarge | CopyRefusal::Gone | CopyRefusal::Invalid) => {
            Applied::No
        }
        ChannelError::Storage
        | ChannelError::Unavailable
        | ChannelError::HoldsIssues
        | ChannelError::ProfileNotUsable
        | ChannelError::Copy(CopyRefusal::Mismatch | CopyRefusal::Unavailable) => Applied::Unknown,
    }
}

#[cfg(test)]
#[path = "../tests/conversation/refused_channel.rs"]
mod tests;
