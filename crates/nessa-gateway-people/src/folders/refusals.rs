use nessa_contract_people::methods::{
    FolderGrantsListError, FolderGrantsRevokeError, FolderGrantsSetError,
};
use nessa_conversation::application::{FolderGrantError, WalkRefusal};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;

use super::invalid;

pub(super) trait FromFolders: Sized {
    const UNAVAILABLE: Self;

    fn unusable(folder: WalkRefusal) -> Option<Self>;

    fn conflict() -> Option<Self>;

    fn asked(error: FolderGrantError) -> Refused<Self> {
        let said = |code: Option<Self>| Refused::Because(code.unwrap_or(Self::UNAVAILABLE));
        match error {
            FolderGrantError::Invalid => invalid(),
            FolderGrantError::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
            FolderGrantError::NotRecorded => Refused::Because(Self::UNAVAILABLE),
            FolderGrantError::Unusable(folder) => said(Self::unusable(folder)),
            FolderGrantError::Conflict => said(Self::conflict()),
            FolderGrantError::Unavailable => Refused::Unknown(Self::UNAVAILABLE),
        }
    }
}

pub(super) trait NamesADevice: FromFolders {
    const NOT_PAIRED: Self;
}

impl FromFolders for FolderGrantsSetError {
    const UNAVAILABLE: Self = Self::Unavailable;

    fn unusable(folder: WalkRefusal) -> Option<Self> {
        match folder {
            WalkRefusal::Missing => Some(Self::PathNotFound),
            WalkRefusal::Special => Some(Self::NotAFolder),
            WalkRefusal::Unsupported => Some(Self::FolderNotSupported),
            WalkRefusal::Leaves
            | WalkRefusal::NotFolder
            | WalkRefusal::TooLarge
            | WalkRefusal::Io => None,
        }
    }

    fn conflict() -> Option<Self> {
        Some(Self::RequestReused)
    }
}

impl NamesADevice for FolderGrantsSetError {
    const NOT_PAIRED: Self = Self::DeviceNotPaired;
}

impl FromFolders for FolderGrantsRevokeError {
    const UNAVAILABLE: Self = Self::Unavailable;

    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }

    fn conflict() -> Option<Self> {
        Some(Self::RequestReused)
    }
}

impl NamesADevice for FolderGrantsRevokeError {
    const NOT_PAIRED: Self = Self::DeviceNotPaired;
}

impl FromFolders for FolderGrantsListError {
    const UNAVAILABLE: Self = Self::Unavailable;

    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }

    fn conflict() -> Option<Self> {
        None
    }
}
