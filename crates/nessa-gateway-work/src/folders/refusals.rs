use nessa_contract_work::methods::{
    FoldersCreateError, FoldersDeleteError, FoldersMoveError, FoldersRenameError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

use super::{malformed, LibraryRule, NotArranged};

pub(super) trait Unchanged: Sized {
    fn rule(rule: LibraryRule) -> Option<Reason<Self>>;
}

pub(super) fn unchanged<E: Unchanged>(why: NotArranged) -> Refused<E> {
    match why {
        NotArranged::Lost => Refused::UnknownShared(SharedRefusal::Unavailable),
        NotArranged::Refused(LibraryRule::Malformed) => malformed(),
        NotArranged::Refused(rule) => E::rule(rule).map_or(
            Refused::Shared(SharedRefusal::Unavailable),
            Refused::nothing_done,
        ),
    }
}

macro_rules! changes {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl Unchanged for $error {
            fn rule(rule: LibraryRule) -> Option<Reason<Self>> {
                match rule {
                    $(LibraryRule::$rule => Some(reason!(Self, $code)),)*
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
