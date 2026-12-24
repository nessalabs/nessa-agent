use nessa_contract_work::methods::{
    FoldersCreateError, FoldersDeleteError, FoldersMoveError, FoldersRenameError,
};
use nessa_gateway_frame::Refused;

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
    FoldersCreateError {
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        Full => LibraryLimitReached,
        RequestReused => RequestReused,
    } never { NameMoved Cycle KindChanged Malformed }
    FoldersRenameError {
        FolderNotFound => FolderNotFound,
        NameMoved => RevisionMoved,
        RequestReused => RequestReused,
    } never { ProjectNotFound Cycle OtherOwner Full KindChanged Malformed }
    FoldersMoveError {
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        Cycle => FolderCycle,
        OtherOwner => DifferentOwner,
        Full => LibraryLimitReached,
        RequestReused => RequestReused,
    } never { NameMoved KindChanged Malformed }
    FoldersDeleteError {
        FolderNotFound => FolderNotFound,
        RequestReused => RequestReused,
    } never { ProjectNotFound NameMoved Cycle OtherOwner Full KindChanged Malformed }
}
