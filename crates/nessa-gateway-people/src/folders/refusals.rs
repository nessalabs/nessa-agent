use nessa_contract_people::methods::{
    FolderAsksAnswerError, FolderGrantsListError, FolderGrantsRevokeError, FolderGrantsSetError,
    LinkedFoldersAddError, LinkedFoldersListError, LinkedFoldersRemoveError,
};
use nessa_conversation::application::{FolderGrantError, WalkRefusal};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use super::invalid;

pub(super) trait FromFolders: Sized {
    fn unusable(folder: WalkRefusal) -> Option<Self>;

    fn gone() -> Option<Self> {
        None
    }

    fn too_many() -> Option<Self> {
        None
    }

    fn asked(error: FolderGrantError) -> Refused<Self> {
        match error {
            FolderGrantError::Invalid => invalid(),
            FolderGrantError::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
            FolderGrantError::NotRecorded => Refused::Shared(SharedRefusal::Unavailable),
            FolderGrantError::Unusable(folder) => Self::unusable(folder).map_or(
                Refused::Shared(SharedRefusal::Unavailable),
                Refused::Because,
            ),
            FolderGrantError::TooMany => Self::too_many().map_or(
                Refused::Shared(SharedRefusal::Unavailable),
                Refused::Because,
            ),
            FolderGrantError::Gone => Self::gone().map_or(
                Refused::Shared(SharedRefusal::Unavailable),
                Refused::Because,
            ),
            FolderGrantError::Conflict => Refused::Shared(SharedRefusal::RequestReused),
            FolderGrantError::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        }
    }
}

pub(super) trait NamesADevice: FromFolders {
    const NOT_PAIRED: Self;
}

impl FromFolders for FolderGrantsSetError {
    fn unusable(folder: WalkRefusal) -> Option<Self> {
        match folder {
            WalkRefusal::Missing => Some(Self::PathNotFound),
            WalkRefusal::Special => Some(Self::NotAFolder),
            WalkRefusal::Unsupported => Some(Self::FolderNotSupported),
            WalkRefusal::Leaves
            | WalkRefusal::NotFolder
            | WalkRefusal::Exists
            | WalkRefusal::Changed
            | WalkRefusal::TooLarge
            | WalkRefusal::Io => None,
        }
    }
}

impl NamesADevice for FolderGrantsSetError {
    const NOT_PAIRED: Self = Self::DeviceNotPaired;
}

impl FromFolders for FolderGrantsRevokeError {
    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }
}

impl NamesADevice for FolderGrantsRevokeError {
    const NOT_PAIRED: Self = Self::DeviceNotPaired;
}

impl FromFolders for FolderGrantsListError {
    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }
}

impl FromFolders for LinkedFoldersAddError {
    fn unusable(folder: WalkRefusal) -> Option<Self> {
        match folder {
            WalkRefusal::Missing => Some(Self::PathNotFound),
            WalkRefusal::Special | WalkRefusal::NotFolder => Some(Self::NotAFolder),
            WalkRefusal::Unsupported => Some(Self::FolderNotSupported),
            WalkRefusal::Leaves
            | WalkRefusal::Exists
            | WalkRefusal::Changed
            | WalkRefusal::TooLarge
            | WalkRefusal::Io => None,
        }
    }

    fn too_many() -> Option<Self> {
        Some(Self::TooManyFolders)
    }
}

impl FromFolders for FolderAsksAnswerError {
    fn unusable(folder: WalkRefusal) -> Option<Self> {
        match folder {
            WalkRefusal::Missing => Some(Self::PathNotFound),
            WalkRefusal::Special | WalkRefusal::NotFolder => Some(Self::NotAFolder),
            WalkRefusal::Unsupported => Some(Self::FolderNotSupported),
            WalkRefusal::Leaves
            | WalkRefusal::Exists
            | WalkRefusal::Changed
            | WalkRefusal::TooLarge
            | WalkRefusal::Io => None,
        }
    }

    fn too_many() -> Option<Self> {
        Some(Self::TooManyFolders)
    }

    fn gone() -> Option<Self> {
        Some(Self::FolderAskGone)
    }
}

impl FromFolders for LinkedFoldersRemoveError {
    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }
}

impl FromFolders for LinkedFoldersListError {
    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }
}
