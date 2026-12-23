use nessa_conversation::application::{FolderGrantError, WalkRefusal};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    DirectoryGrantsError, DirectoryRevokeError, DirectoryShareError,
};
use nessa_session_view::read_scope::ReadRefusal;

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

impl FromFolders for DirectoryShareError {
    const UNAVAILABLE: Self = Self::DirectoryUnavailable;

    fn unusable(folder: WalkRefusal) -> Option<Self> {
        match folder {
            WalkRefusal::Missing => Some(Self::NotFound),
            WalkRefusal::Special => Some(Self::NotAFile),
            WalkRefusal::Unsupported => Some(Self::Unsupported),
            WalkRefusal::Leaves
            | WalkRefusal::NotFolder
            | WalkRefusal::TooLarge
            | WalkRefusal::Io => None,
        }
    }

    fn conflict() -> Option<Self> {
        Some(Self::RequestConflict)
    }
}

impl NamesADevice for DirectoryShareError {
    const NOT_PAIRED: Self = Self::ShareTargetNotPaired;
}

impl FromFolders for DirectoryRevokeError {
    const UNAVAILABLE: Self = Self::DirectoryUnavailable;

    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }

    fn conflict() -> Option<Self> {
        Some(Self::RequestConflict)
    }
}

impl NamesADevice for DirectoryRevokeError {
    const NOT_PAIRED: Self = Self::ShareTargetNotPaired;
}

impl FromFolders for DirectoryGrantsError {
    const UNAVAILABLE: Self = Self::DirectoryUnavailable;

    fn unusable(_: WalkRefusal) -> Option<Self> {
        None
    }

    fn conflict() -> Option<Self> {
        None
    }
}

pub(super) fn no_binding<E>(refusal: ReadRefusal) -> Refused<E> {
    Refused::Shared(match refusal {
        ReadRefusal::Unauthorized => SharedRefusal::NotSignedIn,
        ReadRefusal::Unverifiable => SharedRefusal::Unavailable,
        ReadRefusal::WrongOwner
        | ReadRefusal::InvalidRequest
        | ReadRefusal::Forbidden
        | ReadRefusal::WrongReceiver
        | ReadRefusal::StaleEpoch => SharedRefusal::NotAllowed,
    })
}
