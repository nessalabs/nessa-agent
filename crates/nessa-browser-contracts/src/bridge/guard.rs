//! Whether an effect may start.
//!
//! The deadline is first. A moment that has passed is [`Admission::Expired`]
//! even when the document token would also mismatch, so a late call is not
//! reported as refused.

use super::Refusal;
use crate::identity::DocumentToken;
use crate::lifecycle::TabResidency;

use super::{EffectCall, TimedCall};

/// The view facts admission needs. The caller reads them from its own registry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TabView {
    /// Whether the view is live, parked, or closed.
    pub residency: TabResidency,
    /// The document currently committed in the tab.
    pub document: DocumentToken,
}

/// The decision to start an effect, refuse it, or treat the call as late.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Admission {
    /// The effect may run.
    Proceed,
    /// The effect must not run, and the answer is a refusal.
    Refuse(Refusal),
    /// The deadline has passed. Nothing runs, and the answer is unconfirmed.
    Expired,
}

/// Deadline and applied-revision check for a call that has no tab yet.
pub fn admission_timed(call: &TimedCall) -> Admission {
    if call.deadline().has_passed(call.now()) {
        return Admission::Expired;
    }
    if call.grant_revision() != call.applied_revision() {
        return Admission::Refuse(Refusal::RevisionNotApplied);
    }
    Admission::Proceed
}

/// [`admission_timed`], then whether `tab` may be used.
///
/// `allow_parked` lets a parked tab through. A closed tab is refused.
pub fn admission_tab(call: &TimedCall, tab: Option<&TabView>, allow_parked: bool) -> Admission {
    match admission_timed(call) {
        Admission::Proceed => {}
        earlier => return earlier,
    }
    let Some(tab) = tab else {
        return Admission::Refuse(Refusal::UnknownTab);
    };
    let usable = match tab.residency {
        TabResidency::Live => true,
        TabResidency::Parked => allow_parked,
        TabResidency::Closed => false,
    };
    if usable {
        Admission::Proceed
    } else {
        Admission::Refuse(Refusal::TabNotLive)
    }
}

/// [`admission_tab`] for a live tab, then the approved document token.
///
/// A passed deadline is [`Admission::Expired`] before the token is compared.
pub fn admission(call: &EffectCall, tab: Option<&TabView>) -> Admission {
    match admission_tab(call.timed(), tab, false) {
        Admission::Proceed => {}
        earlier => return earlier,
    }
    let Some(tab) = tab else {
        return Admission::Refuse(Refusal::UnknownTab);
    };
    if tab.document != call.approved_document() {
        return Admission::Refuse(Refusal::DocumentMismatch);
    }
    Admission::Proceed
}
