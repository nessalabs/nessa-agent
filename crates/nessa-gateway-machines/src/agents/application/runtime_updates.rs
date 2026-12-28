use super::enablement::CommandInitiator;
use super::host_runtimes::{HostRuntimes, RuntimeUpdate, UpdateStart};
use super::local_host_runtimes::settled_status;
use nessa_protocol::agents::REMEMBERED_RECHECKS;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, RuntimeState, UpdateTrouble};
use nessa_types::agents::AgentId;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub const FOUND_AGAIN_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdaterEnd {
    Finished,
    Failed,
    TimedOut,
}

pub type UpdaterRun = Pin<Box<dyn Future<Output = UpdaterEnd> + Send>>;

pub trait RuntimeUpdater: Send + Sync {
    fn run(&self, update: &RuntimeUpdate) -> UpdaterRun;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateCommand {
    pub agent: Option<AgentId>,
    pub request_id: String,
    pub initiator: CommandInitiator,
    pub gateway_epoch: String,
}

#[derive(Clone, Debug)]
pub struct RequestedUpdate {
    pub command: UpdateCommand,
    pub update: RuntimeUpdate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateOutcome {
    pub updater: UpdaterEnd,
    pub trouble: Option<UpdateTrouble>,
    pub found: AgentRuntimeStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateAuditFailed;

pub trait UpdateAudit: Send + Sync {
    fn requested(&self, requested: &RequestedUpdate) -> Result<(), UpdateAuditFailed>;
    fn finished(
        &self,
        requested: &RequestedUpdate,
        outcome: &UpdateOutcome,
    ) -> Result<(), UpdateAuditFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateRefusal {
    Managed,
    RequestReused,
    Audit,
}

struct Answered {
    principal: String,
    request_id: String,
    agent: Option<AgentId>,
    generations: Vec<(AgentId, u64)>,
}

pub struct UpdateCommands {
    updater: Arc<dyn RuntimeUpdater>,
    audit: Arc<dyn UpdateAudit>,
    answered: Mutex<VecDeque<Answered>>,
    turn: Arc<tokio::sync::Mutex<()>>,
}

impl UpdateCommands {
    pub fn new(updater: Arc<dyn RuntimeUpdater>, audit: Arc<dyn UpdateAudit>) -> Self {
        Self {
            updater,
            audit,
            answered: Mutex::default(),
            turn: Arc::default(),
        }
    }

    pub fn start(
        &self,
        runtimes: &Arc<dyn HostRuntimes>,
        command: &UpdateCommand,
    ) -> Result<Vec<(AgentId, u64)>, UpdateRefusal> {
        let mut answered = self.answered.lock().unwrap_or_else(PoisonError::into_inner);
        let principal = &command.initiator.principal_id;
        if let Some(first) = answered
            .iter()
            .find(|each| &each.principal == principal && each.request_id == command.request_id)
        {
            return if first.agent == command.agent {
                Ok(first.generations.clone())
            } else {
                Err(UpdateRefusal::RequestReused)
            };
        }
        let covered = match command.agent {
            Some(agent) => vec![runtimes.status(agent)],
            None => runtimes.statuses(),
        };
        if !covered.is_empty()
            && covered
                .iter()
                .all(|status| status.state == RuntimeState::Managed)
        {
            return Err(UpdateRefusal::Managed);
        }
        let mut generations = Vec::new();
        let mut unrecorded = false;
        for AgentRuntimeStatus { agent, .. } in covered {
            match runtimes.begin_update(agent) {
                UpdateStart::Nothing => {}
                UpdateStart::Running(generation) => generations.push((agent, generation)),
                UpdateStart::Started(update) => {
                    let generation = update.generation;
                    let mut slot = Slot {
                        runtimes: runtimes.clone(),
                        agent,
                        trouble: Some(UpdateTrouble::NotRecorded),
                    };
                    let requested = RequestedUpdate {
                        command: command.clone(),
                        update,
                    };
                    if self.audit.requested(&requested).is_err() {
                        unrecorded = true;
                        continue;
                    }
                    slot.trouble = Some(UpdateTrouble::Failed);
                    tokio::spawn(carry_out(
                        self.updater.clone(),
                        self.audit.clone(),
                        self.turn.clone(),
                        slot,
                        requested,
                    ));
                    generations.push((agent, generation));
                }
            }
        }
        if unrecorded && generations.is_empty() {
            return Err(UpdateRefusal::Audit);
        }
        if answered.len() == REMEMBERED_RECHECKS {
            answered.pop_front();
        }
        answered.push_back(Answered {
            principal: principal.clone(),
            request_id: command.request_id.clone(),
            agent: command.agent,
            generations: generations.clone(),
        });
        Ok(generations)
    }
}

struct Slot {
    runtimes: Arc<dyn HostRuntimes>,
    agent: AgentId,
    trouble: Option<UpdateTrouble>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.runtimes.finish_update(self.agent, self.trouble);
    }
}

async fn carry_out(
    updater: Arc<dyn RuntimeUpdater>,
    audit: Arc<dyn UpdateAudit>,
    turn: Arc<tokio::sync::Mutex<()>>,
    mut slot: Slot,
    requested: RequestedUpdate,
) {
    let end = {
        let _turn = turn.lock().await;
        updater.run(&requested.update).await
    };
    slot.runtimes.updater_ended(slot.agent);
    let found = nessa_timer::clock::timeout(
        FOUND_AGAIN_LIMIT,
        settled_status(slot.runtimes.as_ref(), slot.agent),
    )
    .await
    .unwrap_or_else(|_| slot.runtimes.status(slot.agent));
    let outcome = UpdateOutcome {
        updater: end,
        trouble: trouble(end, found.state),
        found,
    };
    let trouble = outcome.trouble;
    let recorded = nessa_telemetry::blocking(move || audit.finished(&requested, &outcome)).await;
    slot.trouble = match recorded {
        Ok(Ok(())) => trouble,
        Ok(Err(UpdateAuditFailed)) | Err(_) => Some(UpdateTrouble::NotRecorded),
    };
}

fn trouble(end: UpdaterEnd, found: RuntimeState) -> Option<UpdateTrouble> {
    match (end, found) {
        (UpdaterEnd::Finished, RuntimeState::Ready) => None,
        (UpdaterEnd::Finished, RuntimeState::Resolving) | (UpdaterEnd::Failed, _) => {
            Some(UpdateTrouble::Failed)
        }
        (UpdaterEnd::Finished, _) => Some(UpdateTrouble::NotEnough),
        (UpdaterEnd::TimedOut, _) => Some(UpdateTrouble::TimedOut),
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/runtime_updates.rs"]
mod tests;
