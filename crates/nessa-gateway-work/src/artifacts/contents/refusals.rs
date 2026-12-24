use nessa_contract_work::methods::{
    ArtifactsAddCommentError, ArtifactsAddReplyError, ArtifactsAddVersionError, ArtifactsGetError,
    ArtifactsListCommentsError, ArtifactsListRepliesError, ArtifactsListVersionsError,
    ArtifactsResolveCommentError,
};
use nessa_gateway_frame::{reason, Reason, Refused};
use nessa_product_values::SharedRefusal;

use super::super::malformed;
use super::{Closed, ContentRule, Failed};

pub(super) trait Told: Sized {
    fn rule(rule: ContentRule) -> Option<Reason<Self>>;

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
            Refused::nothing_done,
        ),
    }
}

macro_rules! told {
    ($($error:ident { $($rule:ident => $code:ident,)* } never { $($never:ident)* })*) => {$(
        impl Told for $error {
            fn rule(rule: ContentRule) -> Option<Reason<Self>> {
                match rule {
                    ContentRule::ArtifactNotFound => Some(reason!(Self, ArtifactNotFound)),
                    ContentRule::ChatNotFound => Some(reason!(Self, SessionNotFound)),
                    $(ContentRule::$rule => Some(reason!(Self, $code)),)*
                    $(ContentRule::$never |)* ContentRule::Malformed | ContentRule::NoneKept => None,
                }
            }
        }
    )*};
}

told! {
    ArtifactsGetError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsListVersionsError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsListCommentsError {
    } never {
        OthersChat CommentGone Full TooOften RequestReused Stale
        ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsListRepliesError {
        CommentGone => CommentTargetGone,
    } never {
        OthersChat Full TooOften RequestReused Stale ReplaceRequired
        NotADocument VersionCap UploadNotHeld
    }
    ArtifactsAddCommentError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        Full => Quota,
        TooOften => RateLimited,
        RequestReused => RequestReused,
    } never {
        Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsAddReplyError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        Full => Quota,
        TooOften => RateLimited,
        RequestReused => RequestReused,
    } never {
        Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsResolveCommentError {
        OthersChat => CapabilitiesRefused,
        CommentGone => CommentTargetGone,
        TooOften => RateLimited,
        RequestReused => RequestReused,
    } never {
        Full Stale ReplaceRequired NotADocument VersionCap UploadNotHeld
    }
    ArtifactsAddVersionError {
        OthersChat => CapabilitiesRefused,
        Full => Quota,
        RequestReused => RequestReused,
        Stale => RevisionMoved,
        ReplaceRequired => ReplaceRequired,
        NotADocument => NotADocument,
        VersionCap => VersionLimitReached,
        UploadNotHeld => AttachmentNotFound,
    } never {
        CommentGone TooOften
    }
}
