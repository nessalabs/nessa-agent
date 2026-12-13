//! Effect outcomes. A lost answer is `Unconfirmed`, never `Refused`.

use crate::identity::RequestId;

/// Why an effect did not run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// The document token is not the one the grant approved.
    DocumentMismatch,
    /// The tab is parked or closed.
    TabNotLive,
    /// The grant's revision is not the revision the host has applied.
    RevisionNotApplied,
    /// The tab is not in the registry.
    UnknownTab,
    /// This request id was already used for a different effect.
    RequestConflict,
    /// The act batch was empty. [`crate::bridge::ActBatch`] rejects that before a call.
    EmptyAct,
}

/// What the host reports for one request.
///
/// `Ok` carries the request it belongs to. `Refused` means the effect did not
/// run. `Unconfirmed` means the deadline passed or the answer was lost; the
/// effect may have run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EffectOutcome<T> {
    /// The effect ran and this answer was delivered for `request`.
    Ok {
        /// The request this answer belongs to.
        request: RequestId,
        /// The delivered body.
        body: T,
    },
    /// The host decided not to run the effect.
    Refused {
        /// The request that was refused.
        request: RequestId,
        /// Why it did not run.
        reason: Refusal,
    },
    /// No delivered answer. The effect may already have run.
    Unconfirmed {
        /// The request whose answer is missing.
        request: RequestId,
    },
}

impl<T> EffectOutcome<T> {
    /// The request this outcome is about.
    pub fn request(&self) -> &RequestId {
        match self {
            Self::Ok { request, .. }
            | Self::Refused { request, .. }
            | Self::Unconfirmed { request } => request,
        }
    }
}
