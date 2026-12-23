use nessa_gateway_frame::Refused;
use nessa_protocol::product::methods::{
    FolderCreateError, FolderDeleteError, FolderMoveError, FolderRenameError,
};

use super::{malformed, LibraryRule, NotArranged};

pub(super) trait Unchanged: Sized {
    const LOST: Self;

    fn rule(rule: LibraryRule) -> Option<Self>;
}

pub(super) fn unchanged<E: Unchanged>(why: NotArranged) -> Refused<E> {
    match why {
        NotArranged::Lost => Refused::Unknown(E::LOST),
        NotArranged::Refused(LibraryRule::Malformed) => malformed(),
        NotArranged::Refused(rule) => Refused::Because(E::rule(rule).unwrap_or(E::LOST)),
    }
}

macro_rules! changes {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl Unchanged for $error {
            const LOST: Self = Self::LibraryStorageUnavailable;

            fn rule(rule: LibraryRule) -> Option<Self> {
                match rule {
                    $(LibraryRule::$rule => Some(Self::$code),)*
                    $(LibraryRule::$never)|* => None,
                }
            }
        }
    )*};
}

changes! {
    FolderCreateError {
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        Full => LibraryLimitReached,
        RequestReused => RequestConflict,
    } never { NameMoved Cycle KindChanged Malformed }
    FolderRenameError {
        FolderNotFound => FolderNotFound,
        NameMoved => StaleChange,
        RequestReused => RequestConflict,
    } never { ProjectNotFound Cycle OtherOwner Full KindChanged Malformed }
    FolderMoveError {
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        Cycle => FolderCycle,
        OtherOwner => DifferentOwner,
        Full => LibraryLimitReached,
        RequestReused => RequestConflict,
    } never { NameMoved KindChanged Malformed }
    FolderDeleteError {
        FolderNotFound => FolderNotFound,
        RequestReused => RequestConflict,
    } never { ProjectNotFound NameMoved Cycle OtherOwner Full KindChanged Malformed }
}
