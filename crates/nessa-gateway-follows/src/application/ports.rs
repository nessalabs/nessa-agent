use super::ending::{Ended, Refusal};
use crate::domain::{
    part::{Part, Told},
    place::Place,
};
use async_trait::async_trait;
use nessa_timer::clock::Instant;
use serde::Serialize;
use std::time::Duration;

/// Why a source did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// It may work later: a busy store, or one that is being opened.
    Again(Option<Refusal>),
    /// The caller may not read it, or it is gone.
    Refused(Refusal),
}

impl From<NotRead> for Ended {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Again(why) => Self::Again(why),
            NotRead::Refused(why) => Self::Refused(why),
        }
    }
}

/// What woke a follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
    Changed,
    /// The source will tell nothing more. The client opens again.
    Closed,
}

/// What one read found.
#[derive(Clone, Debug)]
pub struct Read<Change> {
    /// In the order the caller takes them. When the last one has `more`, it has
    /// a place, and the next read goes on from there at once.
    pub parts: Vec<Part<Change>>,
    /// Read again after this long, for facts nobody announces.
    pub look_again: Option<Duration>,
}

impl<Change> Read<Change> {
    pub fn of(parts: Vec<Part<Change>>) -> Self {
        Self {
            parts,
            look_again: None,
        }
    }
}

/// A thing that can be followed. It watches from the moment it is made, so a
/// change during its first read wakes it. Every implementation passes
/// [`contract_tests`](crate::contract_tests).
#[async_trait]
pub trait Followed: Send + 'static {
    /// Who reads, as [`Access`] just admitted them.
    type Caller: Send + Sync;
    type Change: Serialize + Send;

    /// Returns once something may have changed since the last time it
    /// returned. Dropping the wait loses no notice.
    async fn changed(&mut self) -> Woken;

    /// What there is to tell after `after`. A place that no longer counts gets
    /// a fresh start, never an error.
    async fn read(
        &mut self,
        caller: &Self::Caller,
        after: Option<&Place>,
    ) -> Result<Read<Self::Change>, NotRead>;

    /// How long to gather changes before one read of them.
    fn gathers(&self) -> Duration {
        Duration::ZERO
    }
}

/// Asks whether the caller may read what they follow, now.
#[async_trait]
pub trait Access: Send + Sync + 'static {
    type Caller: Send + Sync;

    async fn admit(&self) -> Result<Self::Caller, NotRead>;
}

/// What became of one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Yes,
    /// Not by its deadline, or the connection closed.
    No,
    /// It fits no frame.
    TooLarge,
}

/// The connection's one writer.
pub trait Writer: Send + Sync + 'static {
    type Outlet: Outlet;

    /// A way out for one follow. `None` once the connection closed.
    fn outlet(&self, follow_id: &str) -> Option<Self::Outlet>;
}

/// One follow's way to the writer. Dropping it takes back what the writer has
/// not begun to write.
#[async_trait]
pub trait Outlet: Send + 'static {
    async fn write(&mut self, told: Told, by: Instant) -> Written;

    /// The last thing it says. It is written by a deadline, or the connection
    /// closes, so a caller never waits on a follow that is gone.
    fn end(self, ended: Ended);
}
