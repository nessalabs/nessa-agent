//! Where a message is, whichever of its runs is the newest.
//!
//! ```text
//! an id ─▶ the newest run ─▶ does this agent hold it? ─yes─▶ waits, runs, settles
//!                                     └─no─▶ what was saved ─▶ owed, over
//! ```
//! [`Agent::find`] is the one answer, given under the scheduler lock. Stopping, resuming
//! and declining act on it before they let that lock go, so nothing moves the message in
//! between. The model is `docs/state/tla/services/sdk/TurnGoesOn.tla`.

use super::{
    resumption::OwedTurn,
    saved_resumption, saved_turns,
    scheduling::Scheduler,
    submissions::{saved_result, Settled, Settlement},
    Agent, TurnFeed,
};
use crate::agent_execution::sessions::SessionSnapshot;
use nessa_agent_core::fate::{Owing, Stands};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, InvocationStage};
use std::sync::Arc;
use tokio::sync::watch;

/// Where a message is.
pub(super) enum Place {
    /// It waits for its turn.
    Waits,
    /// Its turn has come, and its outcome is not known yet.
    Runs,
    /// Its outcome is known here, or it was stopped, and that is being saved.
    Settles(watch::Receiver<Settlement>),
    /// This agent does not hold it, and it is not over.
    Owed(OwedTurn, Owing),
    /// It is over for good.
    Over,
}

/// A message that the session knows.
pub(super) struct Found {
    /// The id it was sent under.
    pub message: ExecutionId,
    /// Its newest run.
    pub run: ExecutionId,
    pub place: Place,
}

/// A message's newest run, for somebody who reads it.
pub(crate) struct Followed {
    pub message: ExecutionId,
    pub run: ExecutionId,
    pub feed: Arc<TurnFeed>,
    pub result: watch::Receiver<Settlement>,
}

impl Agent {
    /// The message that `id` names, by the id it was sent under or by that of one of its
    /// runs. The id of a steered message that joined a running turn names that turn's.
    /// `None` when the session does not know it. Linear in the history.
    pub(super) async fn find(&self, scheduler: &Scheduler, id: &ExecutionId) -> Option<Found> {
        let lifecycle = &self.inner.lifecycle;
        let active = lifecycle.active();
        let held = |run: &ExecutionId| scheduler.holds(run) || active.as_ref() == Some(run);
        let read = |snapshot: Option<&SessionSnapshot>| {
            let snapshot = snapshot?;
            let mut id = id.clone();
            loop {
                let (index, stands) = saved_turns::stands(snapshot, &id, held)?;
                let record = &snapshot.invocations[index];
                let joined = record.scheduling.last();
                let joined = joined.filter(|edge| edge.stage == InvocationStage::Injected);
                match joined.and_then(|edge| edge.target.clone()) {
                    Some(target) => id = target,
                    None => {
                        let run = record.request.execution_id.clone();
                        let turn = OwedTurn::of(index, record);
                        return Some((run, turn, stands));
                    }
                }
            }
        };
        let (run, turn, stands) = self.inner.manager.read_observed(read).await?;
        let place = match stands {
            Stands::Owed(owing) => Place::Owed(turn, owing),
            Stands::Over => Place::Over,
            Stands::Held if scheduler.waits(&run) => Place::Waits,
            Stands::Held if lifecycle.runs(&run) => Place::Runs,
            Stands::Held => match scheduler.settlement(&run) {
                Some(settlement) => Place::Settles(settlement),
                None => Place::Runs,
            },
        };
        Some(Found {
            message: self.message_id(&run).await,
            run,
            place,
        })
    }

    /// Follow the newest run of the message that `id` names. The feed says first that it
    /// began late when events were missed, or when an earlier run had some.
    pub(crate) async fn follow_message(&self, id: &ExecutionId) -> Option<Followed> {
        let scheduler = self.inner.scheduler.lock().await;
        let Found { message, run, .. } = self.find(&scheduler, id).await?;
        let feed = self.follow(run.clone());
        let manager = &self.inner.manager;
        if message != run || manager.held(&run).await.is_some_and(|held| held.began) {
            feed.began_late();
        }
        let result = match scheduler.settlement(&run) {
            Some(result) => result,
            None => {
                let saved = saved_result(&manager.submission(&run).await?);
                let settled = Settled::of(manager, &run, saved).await;
                watch::channel(Some(settled)).1
            }
        };
        Some(Followed {
            message,
            run,
            feed,
            result,
        })
    }

    /// The id under which the message of the run `run` was sent.
    pub(super) async fn message_id(&self, run: &ExecutionId) -> ExecutionId {
        self.inner
            .manager
            .read_invocations(|history| saved_resumption::message_id(history, run).clone())
            .await
    }

    /// The message whose run `run` this agent holds, or `run` itself.
    pub(crate) fn message_of(&self, run: &ExecutionId) -> ExecutionId {
        self.inner.lifecycle.message_of(run)
    }
}
