use super::enablement::CommandInitiator;
use super::host_runtimes::{HostRuntimes, RuntimeUpdate, UpdateStart};
use super::local_host_runtimes::settled_status;
use futures_util::FutureExt;
use nessa_protocol::agents::REMEMBERED_RECHECKS;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, RuntimeState, UpdateTrouble};
use nessa_types::agents::AgentId;
use std::collections::VecDeque;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

pub const FOUND_AGAIN_LIMIT: Duration = Duration::from_secs(60);
const STOP_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdaterEnd {
    Finished,
    Failed,
    TimedOut,
    NotWanted,
    Interrupted,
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
    pub result: UpdateResult,
    pub found: AgentRuntimeStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateResult {
    Updated,
    Unchanged,
    AnotherProgram,
    NotRun,
    Trouble(UpdateTrouble),
}

impl UpdateResult {
    fn of(end: UpdaterEnd, update: &RuntimeUpdate, found: &AgentRuntimeStatus) -> Self {
        let ready = found.state == RuntimeState::Ready;
        let same_program = found.path.as_deref() == update.plan.program.to_str();
        match end {
            UpdaterEnd::TimedOut => Self::Trouble(UpdateTrouble::TimedOut),
            UpdaterEnd::Failed | UpdaterEnd::Interrupted => Self::Trouble(UpdateTrouble::Failed),
            UpdaterEnd::Finished if found.state == RuntimeState::Resolving => {
                Self::Trouble(UpdateTrouble::Failed)
            }
            UpdaterEnd::Finished if !ready => Self::Trouble(UpdateTrouble::NotEnough),
            UpdaterEnd::NotWanted if !ready => Self::Trouble(UpdateTrouble::Failed),
            UpdaterEnd::NotWanted => Self::NotRun,
            UpdaterEnd::Finished if !same_program => Self::AnotherProgram,
            UpdaterEnd::Finished if found.version != Some(update.plan.version.to_string()) => {
                Self::Updated
            }
            UpdaterEnd::Finished => Self::Unchanged,
        }
    }

    pub fn trouble(self) -> Option<UpdateTrouble> {
        match self {
            Self::Trouble(trouble) => Some(trouble),
            Self::Updated | Self::Unchanged | Self::AnotherProgram | Self::NotRun => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Updated => "updated",
            Self::Unchanged => "unchanged",
            Self::AnotherProgram => "another_program",
            Self::NotRun => "not_run",
            Self::Trouble(trouble) => trouble.name(),
        }
    }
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
    Stopping,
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
    asked: Mutex<Asked>,
    turn: Arc<tokio::sync::Mutex<()>>,
    stopping: watch::Sender<bool>,
}

#[derive(Default)]
struct Asked {
    answered: VecDeque<Answered>,
    running: Vec<tokio::task::JoinHandle<()>>,
}

impl UpdateCommands {
    pub fn new(updater: Arc<dyn RuntimeUpdater>, audit: Arc<dyn UpdateAudit>) -> Self {
        Self {
            updater,
            audit,
            asked: Mutex::default(),
            turn: Arc::default(),
            stopping: watch::channel(false).0,
        }
    }

    pub fn start(
        &self,
        runtimes: &Arc<dyn HostRuntimes>,
        command: &UpdateCommand,
    ) -> Result<Vec<(AgentId, u64)>, UpdateRefusal> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let Asked { answered, running } = &mut *asked;
        if *self.stopping.borrow() {
            return Err(UpdateRefusal::Stopping);
        }
        running.retain(|update| !update.is_finished());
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
                        update: *update,
                    };
                    if self.audit.requested(&requested).is_err() {
                        unrecorded = true;
                        continue;
                    }
                    slot.trouble = Some(UpdateTrouble::Failed);
                    running.push(tokio::spawn(carry_out(
                        self.updater.clone(),
                        self.audit.clone(),
                        self.turn.clone(),
                        self.stopping.subscribe(),
                        slot,
                        requested,
                    )));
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

    pub async fn stop(&self) {
        let mut running = {
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            self.stopping.send_replace(true);
            std::mem::take(&mut asked.running)
        };
        let recorded = nessa_timer::clock::timeout(STOP_LIMIT, async {
            for update in &mut running {
                let _ = update.await;
            }
        })
        .await;
        if recorded.is_err() {
            tracing::warn!("an update was stopped before its outcome was recorded");
            running.iter().for_each(tokio::task::JoinHandle::abort);
        }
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
    mut stopping: watch::Receiver<bool>,
    mut slot: Slot,
    requested: RequestedUpdate,
) {
    let (runtimes, agent) = (slot.runtimes.clone(), slot.agent);
    let update = &requested.update;
    let ended = OnceLock::new();
    let work = async {
        let end = {
            let _turn = turn.lock().await;
            found_again(runtimes.as_ref(), agent).await;
            if runtimes.still_wanted(update) {
                let run = AssertUnwindSafe(updater.run(update)).catch_unwind();
                run.await.unwrap_or(UpdaterEnd::Failed)
            } else {
                UpdaterEnd::NotWanted
            }
        };
        let _ = ended.set(end);
        runtimes.updater_ended(agent);
        (end, found_again(runtimes.as_ref(), agent).await)
    };
    let (end, found) = tokio::select! {
        done = work => done,
        _ = stopping.wait_for(|stopping| *stopping) => {
            let end = ended.get().copied().unwrap_or(UpdaterEnd::Interrupted);
            (end, AgentRuntimeStatus::resolving(agent, update.generation))
        }
    };
    let result = UpdateResult::of(end, update, &found);
    let outcome = UpdateOutcome {
        updater: end,
        result,
        found,
    };
    let recorded = nessa_telemetry::blocking(move || audit.finished(&requested, &outcome)).await;
    slot.trouble = match recorded {
        Ok(Ok(())) => result.trouble(),
        Ok(Err(UpdateAuditFailed)) | Err(_) => Some(UpdateTrouble::NotRecorded),
    };
}

async fn found_again(runtimes: &dyn HostRuntimes, agent: AgentId) -> AgentRuntimeStatus {
    nessa_timer::clock::timeout(FOUND_AGAIN_LIMIT, settled_status(runtimes, agent))
        .await
        .unwrap_or_else(|_| runtimes.status(agent))
}

#[cfg(test)]
#[path = "../../../tests/agents/runtime_updates.rs"]
mod tests;
