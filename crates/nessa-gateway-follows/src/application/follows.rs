use super::{
    ports::{Access, Followed, Writer},
    serving::{LastWord, Serving},
};
use crate::domain::{limits::Limits, place::GatewayName};
use std::{collections::HashMap, sync::Arc};
use tokio::{sync::Semaphore, task::AbortHandle};

/// Why an open was turned down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOpened {
    /// The id is empty, too long, or names a follow that is still open.
    BadId,
    /// The connection follows as much as it may.
    TooMany,
    /// The connection closed.
    Closed,
}

/// One open: what to follow, for whom, and from where.
pub struct Opening<S, A> {
    pub follow_id: String,
    /// The place the client sent, as it sent it.
    pub after: Option<String>,
    pub source: S,
    pub access: A,
}

/// The follows of one connection. They end with it.
pub struct Follows<W> {
    writer: W,
    name: Arc<GatewayName>,
    limits: Limits,
    turns: Arc<Semaphore>,
    open: HashMap<String, AbortHandle>,
}

impl<W: Writer> Follows<W> {
    pub fn new(writer: W, name: Arc<GatewayName>, limits: Limits) -> Self {
        Self {
            writer,
            name,
            limits,
            turns: Arc::new(Semaphore::new(limits.reads_at_once)),
            open: HashMap::new(),
        }
    }

    /// Takes the follow on, before any read. What it reads, and whether the
    /// caller may, comes through the writer.
    pub fn open<S, A>(&mut self, opening: Opening<S, A>) -> Result<(), NotOpened>
    where
        S: Followed,
        A: Access<Caller = S::Caller>,
    {
        self.open.retain(|_, task| !task.is_finished());
        let Opening {
            follow_id,
            after,
            source,
            access,
        } = opening;
        if follow_id.is_empty()
            || follow_id.len() > Limits::MOST_FOLLOW_ID_BYTES
            || self.open.contains_key(&follow_id)
        {
            return Err(NotOpened::BadId);
        }
        if self.open.len() >= self.limits.follows {
            return Err(NotOpened::TooMany);
        }
        let outlet = self.writer.outlet(&follow_id).ok_or(NotOpened::Closed)?;
        let serving = Serving {
            after: after.and_then(|after| self.name.unmark(&after)),
            follow_id: follow_id.clone(),
            source,
            access,
            outlet: LastWord::new(outlet),
            name: self.name.clone(),
            turns: self.turns.clone(),
            limits: self.limits,
        };
        let task = tokio::spawn(serving.run());
        self.open.insert(follow_id, task.abort_handle());
        Ok(())
    }

    /// Ends its work and frees its place. A frame that is on its way may still
    /// be written; the client drops it by its id. Stopping one that is not open
    /// does nothing.
    pub fn stop(&mut self, follow_id: &str) {
        if let Some(task) = self.open.remove(follow_id) {
            task.abort();
        }
    }
}

impl<W> Drop for Follows<W> {
    fn drop(&mut self) {
        for task in self.open.values() {
            task.abort();
        }
    }
}
