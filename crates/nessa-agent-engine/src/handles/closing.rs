//! What a close did.

use super::Aftermath;

/// What a close released. [`Agent::close`](super::Agent::close) answers with it,
/// and so does a [`CloseError`](super::CloseError).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseReport {
    released: bool,
    forced: bool,
    also: Aftermath,
}

impl CloseReport {
    pub(super) fn new(released: bool, forced: bool, also: Aftermath) -> Self {
        Self {
            released,
            forced,
            also,
        }
    }

    /// Whether the agent program has ended and everything it used is free. The
    /// session can be opened again once every handle of this agent is dropped.
    pub fn released(&self) -> bool {
        self.released
    }

    /// Whether the program did not end when it was asked, and was killed.
    pub fn forced(&self) -> bool {
        self.forced
    }

    /// What failed, now or earlier.
    pub fn also(&self) -> &Aftermath {
        &self.also
    }
}
