use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    ArtifactChatsError, ArtifactCreateError, ArtifactDeleteError, ArtifactLibraryError,
    ArtifactLinkError, ArtifactMoveError, ArtifactOpenedError, ArtifactRenameError,
    ArtifactUnlinkError,
};

use super::{malformed, ArtifactRule, Failed};

pub(super) trait Lost: Sized {
    fn read() -> Refused<Self>;

    fn changed() -> Refused<Self>;

    fn rule(rule: ArtifactRule) -> Option<Self>;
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
        rule => E::rule(rule).map_or_else(E::read, Refused::Because),
    }
}

macro_rules! rules {
    ($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* }) => {
        fn rule(rule: ArtifactRule) -> Option<Self> {
            match rule {
                $(ArtifactRule::$rule => Some($error::$code),)*
                $(ArtifactRule::$never)|* | ArtifactRule::NoneKept => None,
            }
        }
    };
}

macro_rules! kept_by_the_library {
    ($($error:ident { $($rules:tt)* } never { $($never:ident)* })*) => {$(
        impl Lost for $error {
            fn read() -> Refused<Self> {
                Refused::Because(Self::LibraryStorageUnavailable)
            }

            fn changed() -> Refused<Self> {
                Refused::Unknown(Self::LibraryStorageUnavailable)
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
    ArtifactLibraryError {
    } never {
        ArtifactNotFound ChatNotFound FolderNotFound ProjectNotFound NameMoved
        OtherOwner KindChanged StorageFull LinksFull RequestReused Malformed
    }
    ArtifactOpenedError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => ConversationNotFound,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull LinksFull
        RequestReused Malformed
    }
}

kept_by_the_library! {
    ArtifactChatsError {
        ArtifactNotFound => ArtifactNotFound,
    } never {
        ChatNotFound FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged
        StorageFull LinksFull RequestReused Malformed
    }
    ArtifactCreateError {
        ArtifactNotFound => ArtifactNotFound,
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        StorageFull => ArtifactStorageFull,
        RequestReused => RequestConflict,
    } never { ChatNotFound NameMoved KindChanged LinksFull Malformed }
    ArtifactRenameError {
        ArtifactNotFound => ArtifactNotFound,
        NameMoved => StaleChange,
        KindChanged => TypeChanged,
        RequestReused => RequestConflict,
    } never {
        ChatNotFound FolderNotFound ProjectNotFound OtherOwner StorageFull LinksFull
        Malformed
    }
    ArtifactMoveError {
        ArtifactNotFound => ArtifactNotFound,
        FolderNotFound => FolderNotFound,
        ProjectNotFound => ProjectNotFound,
        OtherOwner => DifferentOwner,
        RequestReused => RequestConflict,
    } never { ChatNotFound NameMoved KindChanged StorageFull LinksFull Malformed }
    ArtifactDeleteError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => ArtifactNotFound,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged
        StorageFull LinksFull RequestReused Malformed
    }
    ArtifactLinkError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => ConversationNotFound,
        LinksFull => LinksFull,
        RequestReused => RequestConflict,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull Malformed
    }
    ArtifactUnlinkError {
        ArtifactNotFound => ArtifactNotFound,
        ChatNotFound => ConversationNotFound,
        RequestReused => RequestConflict,
    } never {
        FolderNotFound ProjectNotFound NameMoved OtherOwner KindChanged StorageFull LinksFull
        Malformed
    }
}
