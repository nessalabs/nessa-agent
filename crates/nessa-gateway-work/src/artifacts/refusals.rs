use nessa_contract_work::methods::{
    ArtifactsCreateBlankError, ArtifactsDeleteError, ArtifactsLinkSessionError, ArtifactsListError,
    ArtifactsListSessionsError, ArtifactsMarkOpenedError, ArtifactsMoveError, ArtifactsRenameError,
    ArtifactsUnlinkSessionError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

use super::{malformed, ArtifactRule, Failed};

pub(super) trait Lost: Sized {
    fn read() -> Refused<Self>;

    fn changed() -> Refused<Self>;

    fn rule(rule: ArtifactRule) -> Option<Reason<Self>>;
}

pub(super) fn unread<E: Lost>(why: Failed) -> Refused<E> {
    match why {
        Failed::Refused(rule) => refused(rule),
        Failed::Lost => E::read(),
    }
}

pub(super) fn unchanged<E: Lost>(why: Failed) -> Refused<E> {
    match why {
        Failed::Refused(rule) => refused(rule),
        Failed::Lost => E::changed(),
    }
}

fn refused<E: Lost>(rule: ArtifactRule) -> Refused<E> {
    match rule {
        ArtifactRule::Malformed => malformed(),
        ArtifactRule::NoneKept => Refused::Shared(SharedRefusal::NotSupported),
        rule => E::rule(rule).map_or_else(E::read, Refused::nothing_done),
    }
}

macro_rules! rules {
    ($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* }) => {
        fn rule(rule: ArtifactRule) -> Option<Reason<Self>> {
            match rule {
                $(ArtifactRule::$rule => Some(reason!($error, $code)),)*
                $(ArtifactRule::$never)|* | ArtifactRule::NoneKept => None,
            }
        }
    };
}

macro_rules! kept_by_the_library {
    ($($error:ident { $($rules:tt)* } never { $($never:ident)* })*) => {$(
        impl Lost for $error {
            fn read() -> Refused<Self> {
                Refused::Shared(SharedRefusal::Unavailable)
            }

            fn changed() -> Refused<Self> {
                Refused::UnknownShared(SharedRefusal::Unavailable)
            }

            rules! { $error { $($rules)* } never { $($never)* } }
        }
    )*};
}

macro_rules! kept_with_chats {
    ($($error:ident { $($rules:tt)* } never { $($never:ident)* })*) => {$(
        impl Lost for $error {
            fn read() -> Refused<Self> {
                Refused::Shared(SharedRefusal::Unavailable)
            }

            fn changed() -> Refused<Self> {
                Refused::UnknownShared(SharedRefusal::Unavailable)
            }

            rules! { $error { $($rules)* } never { $($never)* } }
        }
    )*};
}

kept_with_chats! {
    ArtifactsListError {
    } never {
        ArtifactNotFound ChatNotFound FolderNotFound ProjectNotFound NameMoved
        OtherOwner KindChanged StorageFull LinksFull RequestReused Malformed
    }
    ArtifactsMarkOpenedError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => SessionNotFound,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull LinksFull
        RequestReused Malformed
    }
}

kept_by_the_library! {
    ArtifactsListSessionsError {
        ArtifactNotFound => ArtifactNotFound,
    } never {
        ChatNotFound FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged
        StorageFull LinksFull RequestReused Malformed
    }
    ArtifactsCreateBlankError {
        ArtifactNotFound => ArtifactNotFound,
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        StorageFull => ArtifactStorageFull,
        RequestReused => RequestReused,
    } never { ChatNotFound NameMoved KindChanged LinksFull Malformed }
    ArtifactsRenameError {
        ArtifactNotFound => ArtifactNotFound,
        NameMoved => RevisionMoved,
        KindChanged => TypeChanged,
        RequestReused => RequestReused,
    } never {
        ChatNotFound FolderNotFound ProjectNotFound OtherOwner StorageFull LinksFull
        Malformed
    }
    ArtifactsMoveError {
        ArtifactNotFound => ArtifactNotFound,
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        RequestReused => RequestReused,
    } never { ChatNotFound NameMoved KindChanged StorageFull LinksFull Malformed }
    ArtifactsDeleteError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => ArtifactNotFound,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged
        StorageFull LinksFull RequestReused Malformed
    }
    ArtifactsLinkSessionError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => SessionNotFound,
        LinksFull => LinkLimitReached,
        RequestReused => RequestReused,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull Malformed
    }
    ArtifactsUnlinkSessionError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => SessionNotFound,
        RequestReused => RequestReused,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull LinksFull
        Malformed
    }
}
