use crate::application::{ChannelError, CopyRefusal, FolderRefusal};
use nessa_product_values::shapes::ProjectErrorCode;
use nessa_product_values::Applied;

pub fn code(error: ChannelError) -> ProjectErrorCode {
    match error {
        ChannelError::InvalidInput => ProjectErrorCode::InvalidRequest,
        ChannelError::Forbidden => ProjectErrorCode::NotAllowed,
        ChannelError::NotConfigured => ProjectErrorCode::NotSupported,
        ChannelError::Folder(FolderRefusal::NotFound) => ProjectErrorCode::ProjectFolderNotFound,
        ChannelError::Folder(FolderRefusal::NotADirectory) => {
            ProjectErrorCode::ProjectFolderNotADirectory
        }
        ChannelError::Folder(FolderRefusal::Refused) => ProjectErrorCode::ProjectFolderRefused,
        ChannelError::Folder(FolderRefusal::Unavailable) | ChannelError::Storage => {
            ProjectErrorCode::Unavailable
        }
        ChannelError::ResourceNotFound => ProjectErrorCode::ProjectResourceNotFound,
        ChannelError::LimitReached => ProjectErrorCode::ProjectLimitReached,
        ChannelError::RequestConflict => ProjectErrorCode::RequestReused,
        ChannelError::Unavailable => ProjectErrorCode::Busy,
        ChannelError::PlaceChanged => ProjectErrorCode::RevisionMoved,
        ChannelError::BoxNotFound => ProjectErrorCode::BoxNotFound,
        ChannelError::HoldsIssues => ProjectErrorCode::ProjectHoldsIssues,
        ChannelError::OwnerRequired => ProjectErrorCode::OwnerRequired,
        ChannelError::ProfileNotUsable => ProjectErrorCode::ProfileNotUsable,
        ChannelError::Copy(CopyRefusal::TooLarge) => ProjectErrorCode::ProjectFolderTooLarge,
        ChannelError::Copy(CopyRefusal::Gone) => ProjectErrorCode::FolderPackGone,
        ChannelError::Copy(CopyRefusal::Mismatch) => ProjectErrorCode::FolderPackMismatch,
        ChannelError::Copy(CopyRefusal::Invalid) => ProjectErrorCode::InvalidRequest,
        ChannelError::Copy(CopyRefusal::Unavailable) => ProjectErrorCode::Unavailable,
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
