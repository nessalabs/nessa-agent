//! The envelope on a bridge call.
//!
//! `now` is a moment the caller already read. Comparing it with the deadline
//! does not read the clock.

use nessa_timer::Moment;

use crate::identity::{Deadline, DocumentToken, PolicyRevision, RequestId, TabId};

/// A request id, the revisions, and the deadline for one bridge call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimedCall {
    request: RequestId,
    grant_revision: PolicyRevision,
    applied_revision: PolicyRevision,
    deadline: Deadline,
    now: Moment,
}

impl TimedCall {
    /// A call whose deadline is compared with `now`.
    pub fn new(
        request: RequestId,
        grant_revision: PolicyRevision,
        applied_revision: PolicyRevision,
        deadline: Deadline,
        now: Moment,
    ) -> Self {
        Self {
            request,
            grant_revision,
            applied_revision,
            deadline,
            now,
        }
    }

    /// The request id. A repeat is the same effect.
    pub fn request(&self) -> &RequestId {
        &self.request
    }

    /// The revision the grant was stamped with.
    pub fn grant_revision(&self) -> PolicyRevision {
        self.grant_revision
    }

    /// The revision the host has applied.
    pub fn applied_revision(&self) -> PolicyRevision {
        self.applied_revision
    }

    /// When the call is too late to start.
    pub fn deadline(&self) -> Deadline {
        self.deadline
    }

    /// The moment the caller is judging the deadline against.
    pub fn now(&self) -> Moment {
        self.now
    }
}

/// A [`TimedCall`] plus the tab and the document the grant approved.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectCall {
    timed: TimedCall,
    tab: TabId,
    approved_document: DocumentToken,
}

impl EffectCall {
    /// A call against one tab and the document token the person approved.
    pub fn new(timed: TimedCall, tab: TabId, approved_document: DocumentToken) -> Self {
        Self {
            timed,
            tab,
            approved_document,
        }
    }

    /// The timed part of this call.
    pub fn timed(&self) -> &TimedCall {
        &self.timed
    }

    /// The request id.
    pub fn request(&self) -> &RequestId {
        self.timed.request()
    }

    /// The grant revision.
    pub fn grant_revision(&self) -> PolicyRevision {
        self.timed.grant_revision()
    }

    /// The revision the host has applied.
    pub fn applied_revision(&self) -> PolicyRevision {
        self.timed.applied_revision()
    }

    /// The deadline.
    pub fn deadline(&self) -> Deadline {
        self.timed.deadline()
    }

    /// The moment the deadline is compared with.
    pub fn now(&self) -> Moment {
        self.timed.now()
    }

    /// The tab the call names.
    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// The document token the grant approved.
    pub fn approved_document(&self) -> DocumentToken {
        self.approved_document
    }
}
