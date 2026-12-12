//! The lifecycle trait.

use crate::identity::{DocumentToken, PolicyRevision, TabId};

/// Whether a tab's view is on screen, parked, or closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TabResidency {
    /// The view is open.
    Live,
    /// The view is parked and can be restored.
    Parked,
    /// The view is closed.
    Closed,
}

/// The view registry the later phases call instead of the preview pane.
pub trait BrowserHostLifecycle: Send {
    /// Close every live or parked view.
    ///
    /// A tab that was already closed stays closed and is not reopened later.
    fn close_all_views(&mut self);

    /// Reopen the views [`Self::close_all_views`] closed, each with a new document token.
    fn reopen_all_views(&mut self);

    /// Record `revision` as the policy revision the host has applied.
    ///
    /// This does not close or reopen views.
    fn apply_policy_revision(&mut self, revision: PolicyRevision);

    /// The residency of `tab`, or nothing when the tab is unknown.
    fn tab_state(&self, tab: TabId) -> Option<TabResidency>;

    /// The document token of `tab`, or nothing when the tab is unknown.
    fn document_token(&self, tab: TabId) -> Option<DocumentToken>;

    /// The revision last passed to [`Self::apply_policy_revision`], or zero before any.
    fn applied_policy_revision(&self) -> PolicyRevision;
}
