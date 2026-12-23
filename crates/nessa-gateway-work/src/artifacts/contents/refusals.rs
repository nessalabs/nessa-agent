use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::methods::{
    ArtifactCommentError, ArtifactCommentsError, ArtifactGetError, ArtifactRepliesError,
    ArtifactReplyError, ArtifactResolveError, ArtifactReviseError, ArtifactVersionsError,
};

use super::super::malformed;
use super::{Closed, ContentRule, Failed};

pub(super) trait Told: Sized {
    fn rule(rule: ContentRule) -> Option<Self>;

    fn closed(closed: Closed) -> Refused<Self> {
        match closed {
            Closed::Shared(shared) => Refused::Shared(shared),
            Closed::NoChat => refused(ContentRule::ChatNotFound),
            Closed::OthersChat => refused(ContentRule::OthersChat),
        }
    }
}

pub(super) fn unread<E: Told>(why: Failed) -> Refused<E> {
    match why {
        Failed::Refused(rule) => refused(rule),
        Failed::NotStarted | Failed::Lost => Refused::Shared(SharedRefusal::Unavailable),
    }
}

pub(super) fn unchanged<E: Told>(why: Failed) -> Refused<E> {
    match why {
        Failed::Refused(rule) => refused(rule),
        Failed::NotStarted => Refused::Shared(SharedRefusal::Unavailable),
        Failed::Lost => Refused::UnknownShared(SharedRefusal::Unavailable),
    }
}

fn refused<E: Told>(rule: ContentRule) -> Refused<E> {
    match rule {
        ContentRule::Malformed => malformed(),
        ContentRule::NoneKept => Refused::Shared(SharedRefusal::NotSupported),
        rule => E::rule(rule).map_or(
            Refused::Shared(SharedRefusal::Unavailable),
            Refused::Because,
        ),
    }
}

macro_rules! told {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl Told for $error {
            fn rule(rule: ContentRule) -> Option<Self> {
                match rule {
                    ContentRule::ArtifactNotFound => Some(Self::ArtifactNotFound),
                    ContentRule::ChatNotFound => Some(Self::ConversationNotFound),
                    $(ContentRule::$rule => Some(Self::$code),)*
                    $(ContentRule::$never |)* ContentRule::Malformed | ContentRule::NoneKept => None,
                }
            }
        }
    )*};
}

told! {
    ArtifactGetError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactVersionsError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactCommentsError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactRepliesError {
        CommentGone => CommentTargetGone,
    } never {
        OthersChat Full TooOften RequestReused Stale ReplaceRequired
        NotADocument VersionCap UploadNotHeld
    }
    ArtifactCommentError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        Full => Quota,
        TooOften => RateLimited,
        RequestReused => IdempotencyConflict,
    } never {
        Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactReplyError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        Full => Quota,
        TooOften => RateLimited,
        RequestReused => IdempotencyConflict,
    } never {
        Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactResolveError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        TooOften => RateLimited,
        RequestReused => IdempotencyConflict,
    } never {
        Full Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactReviseError {
        OthersChat => CapabilitiesRefused,
        Full => Quota,
        RequestReused => IdempotencyConflict,
        Stale => StaleVersion,
        ReplaceRequired => ReplaceRequired,
        NotADocument => NotADocument,
        VersionCap => VersionCap,
        UploadNotHeld => AttachmentNotFound,
    } never {
        CommentGone TooOften
    }
}
