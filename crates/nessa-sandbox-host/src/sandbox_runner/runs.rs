use std::{
    collections::BTreeMap,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, OnceLock, Weak,
    },
    task::{Context, Poll},
    time::Duration,
};

use nessa_agent_domain::agent_execution::leases::{
    LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal,
};
use nessa_agent_launch::spec::{launch_spec, LaunchAgent};
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    providers::{
        CloseOutcome, HarnessCleanupFuture, HarnessControl, HarnessHost, HarnessLaunch,
        HarnessMcpRelay, HarnessProcess,
    },
};
use nessa_conversation::{
    application::{
        background_tasks::BackgroundRun, LeaseRelease, OrgSandboxes, SandboxFuture, SandboxOpen,
        SandboxPhase, SandboxResetError, SandboxRun, SandboxView,
    },
    domain::{BackgroundCommand, TaskCause, TaskOutcome, TaskPlace, TaskStop},
};
use nessa_deployment::{Epoch, TermTasks};
use nessa_mcp_servers::domain::RELAY_SUBCOMMAND;
use nessa_model_egress::{application::TurnRevocations, domain::RunRef};
use nessa_protocol::{
    lease::{CommandEnd, MAX_DATA_BYTES},
    sandbox_runner::{
        Cleanup, Launch, LeaderFrame, RunnerFrame, StartTask, ACP_CHANNEL, WORKSPACE,
    },
};
use nessa_sandbox::{
    application::{
        ControllerError, EgressConnectionEvent, Initiator, Refusal, SandboxAudit,
        SandboxController, SandboxRecord, SandboxState, Woken,
    },
    domain::{
        lifecycle,
        runs::{Effect, Ended, EntryKind, Lost, Refused, RunTable, StopAsk},
    },
    InstanceKey, SandboxId,
};
use nessa_telemetry::{Fact, Run};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    sync::{broadcast, mpsc, watch},
};

use super::{
    mcp::{McpChannel, SandboxMcp},
    RunnerFrames, RunnerHub,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RunTiming {
    pub idle_sleep: Duration,
    pub stop_margin: Duration,
    pub tick: Duration,
}

impl Default for RunTiming {
    fn default() -> Self {
        Self {
            idle_sleep: Duration::from_secs(15 * 60),
            stop_margin: nessa_protocol::lease::SILENCE_LIMIT,
            tick: Duration::from_secs(1),
        }
    }
}

type Chunk = (u64, Vec<u8>);

struct Pipe {
    output: Option<mpsc::UnboundedSender<Chunk>>,
    channels: BTreeMap<String, mpsc::UnboundedSender<Chunk>>,
    ended: watch::Sender<Option<Ended>>,
    acked: watch::Sender<u64>,
}

struct SideState {
    me: Weak<Side>,
    table: RunTable,
    pipes: BTreeMap<String, Pipe>,
    idle_since_ms: u64,
}

struct Side {
    conversation: String,
    state: Mutex<SideState>,
    linked: watch::Sender<u64>,
}

impl Side {
    fn state(&self) -> MutexGuard<'_, SideState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn bump(&self) {
        self.linked.send_modify(|version| *version += 1);
    }
}

pub struct SandboxRuns {
    me: Weak<SandboxRuns>,
    mcp: OnceLock<(Arc<dyn SandboxMcp>, PathBuf)>,
    revocations: Option<Arc<dyn TurnRevocations>>,
    hub: OnceLock<Weak<RunnerHub>>,
    controller: Arc<SandboxController>,
    audit: Arc<dyn SandboxAudit>,
    sides: Mutex<BTreeMap<SandboxId, Arc<Side>>>,
    failed: Mutex<BTreeMap<String, u64>>,
    changes: broadcast::Sender<String>,
    timing: RunTiming,
    tasks: TermTasks,
}

impl SandboxRuns {
    pub fn new(
        controller: Arc<SandboxController>,
        audit: Arc<dyn SandboxAudit>,
        revocations: Option<Arc<dyn TurnRevocations>>,
        timing: RunTiming,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            mcp: OnceLock::new(),
            revocations,
            hub: OnceLock::new(),
            controller,
            audit,
            sides: Mutex::new(BTreeMap::new()),
            failed: Mutex::new(BTreeMap::new()),
            changes: broadcast::channel(256).0,
            timing,
            tasks: TermTasks::new(),
        })
    }

    pub fn attach(&self, hub: &Arc<RunnerHub>) {
        let _ = self.hub.set(Arc::downgrade(hub));
    }

    pub fn serve_mcp(&self, mcp: Arc<dyn SandboxMcp>, stand_in: PathBuf) {
        let _ = self.mcp.set((mcp, stand_in));
    }

    fn hub(&self) -> Option<Arc<RunnerHub>> {
        self.hub.get().and_then(Weak::upgrade)
    }

    fn now_ms(&self) -> u64 {
        self.controller.now_ms()
    }

    fn lost_after_ms(&self) -> u64 {
        u64::try_from(self.controller.budgets().lost_runner.as_millis()).unwrap_or(u64::MAX)
    }

    fn side(&self, sandbox: &SandboxId) -> Arc<Side> {
        let mut sides = self
            .sides
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sides
            .entry(sandbox.clone())
            .or_insert_with(|| {
                Arc::new_cyclic(|me| Side {
                    conversation: sandbox.conversation().to_owned(),
                    state: Mutex::new(SideState {
                        me: me.clone(),
                        table: RunTable::new(self.lost_after_ms()),
                        pipes: BTreeMap::new(),
                        idle_since_ms: self.now_ms(),
                    }),
                    linked: watch::Sender::new(0),
                })
            })
            .clone()
    }

    fn all_sides(&self) -> Vec<Arc<Side>> {
        self.sides
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }

    fn publish(&self, conversation: &str) {
        let _ = self.changes.send(conversation.to_owned());
    }

    fn apply(&self, side: &Side, state: &mut SideState, effects: Vec<Effect>) {
        let mut settled = false;
        let mut effects = std::collections::VecDeque::from(effects);
        while let Some(effect) = effects.pop_front() {
            match effect {
                Effect::Send(connection, frame) => {
                    let Some(key) = state.table.adopted_key().cloned() else {
                        continue;
                    };
                    let launched = launched_run(&frame);
                    let bound = bound_run(&frame);
                    let sent = match self.hub() {
                        Some(hub) => hub.send_to(&key, connection, frame),
                        None => Err(super::NotSent::NotConnected),
                    };
                    if let (Err(why), Some(run)) = (&sent, bound) {
                        tracing::debug!(sandbox = %key, %run, ?why, "a run's execution was not sent; the next tick sends it again");
                        state.table.bind_not_sent(&run);
                    }
                    if let (Err(why), Some(run)) = (sent, launched) {
                        if matches!(why, super::NotSent::Snapshotting) {
                            tracing::debug!(sandbox = %key, %run, "a launch waits for a snapshot");
                        } else {
                            tracing::info!(sandbox = %key, %run, ?why, "a launch was not sent");
                        }
                        state.table.not_sent(&run, self.now_ms());
                    }
                }
                Effect::Opened {
                    run,
                    channel,
                    server,
                } => {
                    let served = self.open_channel(side, state, &run, &channel, server);
                    if !served {
                        let mut closing = Vec::new();
                        state.table.close_channel(&run, &channel, &mut closing);
                        effects.extend(closing);
                    }
                }
                Effect::Deliver {
                    run,
                    channel,
                    seq,
                    data,
                } => {
                    let output = state.pipes.get(&run).and_then(|pipe| {
                        if channel == ACP_CHANNEL {
                            pipe.output.as_ref()
                        } else {
                            pipe.channels.get(&channel)
                        }
                    });
                    if let Some(output) = output {
                        let _ = output.send((seq, data));
                    }
                }
                Effect::EndOfOutput { run, channel } => {
                    if let Some(pipe) = state.pipes.get_mut(&run) {
                        if channel == ACP_CHANNEL {
                            pipe.output = None;
                        } else {
                            pipe.channels.remove(&channel);
                        }
                        pipe.acked.send_modify(|version| *version += 1);
                    }
                }
                Effect::Ended { run, ended } => {
                    if let Some(pipe) = state.pipes.get(&run) {
                        pipe.ended.send_replace(Some(ended));
                        pipe.acked.send_modify(|version| *version += 1);
                    }
                    settled = true;
                }
                Effect::Forgot { run } => {
                    state.pipes.remove(&run);
                    settled = true;
                }
                Effect::Report { run, report } => {
                    if let Err(failure) = self.audit.connection(EgressConnectionEvent {
                        conversation: side.conversation.clone(),
                        run,
                        report,
                    }) {
                        tracing::warn!(%failure, conversation = %side.conversation, "an egress connection was not recorded");
                    }
                }
                Effect::Revoke {
                    run,
                    execution,
                    cmd_epoch,
                } => self.revoke(side, run, execution, cmd_epoch),
                Effect::Refresh {
                    run,
                    execution,
                    key,
                    connection,
                } => self.refresh(side, run, execution, key, connection),
                Effect::Dropped(why) => {
                    tracing::debug!(conversation = %side.conversation, ?why, "a runner frame was dropped");
                }
            }
        }
        if state.table.busy() {
            state.idle_since_ms = self.now_ms();
        }
        if settled {
            side.bump();
        }
    }

    fn open_channel(
        &self,
        side: &Side,
        state: &mut SideState,
        run: &str,
        channel: &str,
        server: String,
    ) -> bool {
        let (Some(mcp), Some(runs), Some(me), Ok(runtime)) = (
            self.mcp.get().map(|(mcp, _)| mcp.clone()),
            self.me.upgrade(),
            state.me.upgrade(),
            tokio::runtime::Handle::try_current(),
        ) else {
            return false;
        };
        let Some(pipe) = state.pipes.get_mut(run) else {
            return false;
        };
        let (output, chunks) = mpsc::unbounded_channel();
        pipe.channels.insert(channel.to_owned(), output);
        let wire = Wire {
            runs,
            side: me,
            run: run.to_owned(),
            channel: channel.to_owned(),
        };
        let stream = McpStream {
            input: WireInput {
                wire: wire.clone(),
                waiting: None,
            },
            output: WireOutput {
                wire,
                chunks,
                buffer: Vec::new(),
                at: 0,
            },
        };
        let channel = McpChannel {
            conversation: side.conversation.clone(),
            server,
        };
        runtime.spawn(async move { mcp.serve(channel, stream).await });
        true
    }

    fn revoke(&self, side: &Side, run: String, execution: String, cmd_epoch: u64) {
        let Some(runs) = self.me.upgrade() else {
            return;
        };
        let Some(side) = runs
            .all_sides()
            .into_iter()
            .find(|each| std::ptr::eq(Arc::as_ptr(each), side))
        else {
            return;
        };
        let turn = Epoch::new(cmd_epoch).map(|run_epoch| RunRef {
            store: self.controller.term().store,
            conversation: side.conversation.clone(),
            turn: execution.clone(),
            run_epoch,
        });
        self.tasks.spawn_future(async move {
            let done = match (&runs.revocations, turn) {
                (None, _) => Ok(()),
                (Some(revocations), Ok(turn)) => revocations
                    .revoke(&turn)
                    .await
                    .map_err(|error| error.to_string()),
                (Some(_), Err(error)) => Err(error.to_string()),
            };
            runs.with_side(&side, |state, effects| match done {
                Ok(()) => state.table.revoked(&run, &execution, effects),
                Err(error) => {
                    tracing::warn!(%error, conversation = %side.conversation, %run, "a finished turn was not revoked at the egress; the next tick asks again");
                    state.table.revoke_failed(&run, &execution);
                }
            });
        });
    }

    fn refresh(
        &self,
        side: &Side,
        run: String,
        execution: String,
        key: InstanceKey,
        connection: u64,
    ) {
        let Some(runs) = self.me.upgrade() else {
            return;
        };
        let Some(side) = runs
            .all_sides()
            .into_iter()
            .find(|each| std::ptr::eq(Arc::as_ptr(each), side))
        else {
            return;
        };
        self.tasks.spawn_future(async move {
            let sent = match runs.hub() {
                None => Ok(()),
                Some(hub) => hub.refresh_moved(&key, connection).await,
            };
            runs.with_side(&side, |state, effects| match sent {
                Ok(()) | Err(super::NotSent::PolicyUnavailable) => {
                    state.table.refreshed(&run, &execution, connection, effects)
                }
                Err(why) => {
                    tracing::debug!(?why, conversation = %side.conversation, %run, "a turn's allow set was not sent; the next tick asks again");
                    state.table.refresh_failed(&run, &execution, connection);
                }
            });
        });
    }

    fn with_side<T>(
        &self,
        side: &Side,
        change: impl FnOnce(&mut SideState, &mut Vec<Effect>) -> T,
    ) -> T {
        let mut state = side.state();
        let mut effects = Vec::new();
        let answer = change(&mut state, &mut effects);
        self.apply(side, &mut state, effects);
        answer
    }

    async fn ready(&self, side: &Side, key: &InstanceKey, budget: Duration) -> bool {
        let deadline = nessa_timer::clock::now() + budget;
        loop {
            let mut linked = side.linked.subscribe();
            if side.state().table.adopted_key() == Some(key) {
                return true;
            }
            match nessa_timer::clock::timeout_at(deadline, linked.changed()).await {
                Ok(Ok(())) => {}
                Ok(Err(_)) | Err(_) => return false,
            }
        }
    }

    async fn until_open(&self, side: &Side) {
        loop {
            let mut linked = side.linked.subscribe();
            if !side.state().table.closing() {
                return;
            }
            if linked.changed().await.is_err() {
                return;
            }
        }
    }

    async fn close(&self, side: &Side, drained_within: Duration) -> Result<(), Refused> {
        let mut draining_since = None;
        loop {
            let mut linked = side.linked.subscribe();
            let refused = side.state().table.close();
            let wait = match refused {
                Ok(()) => {
                    side.bump();
                    return Ok(());
                }
                Err(Refused::Closing) => {
                    draining_since = None;
                    None
                }
                Err(Refused::Draining) => {
                    let since = *draining_since.get_or_insert_with(nessa_timer::clock::now);
                    Some(since + drained_within)
                }
                Err(refused) => return Err(refused),
            };
            let changed = match wait {
                Some(deadline) => {
                    match nessa_timer::clock::timeout_at(deadline, linked.changed()).await {
                        Ok(changed) => changed,
                        Err(_) => return Err(Refused::Busy),
                    }
                }
                None => linked.changed().await,
            };
            if changed.is_err() {
                return Err(Refused::Closing);
            }
        }
    }

    fn reopen(&self, side: &Side) {
        {
            let mut state = side.state();
            state.table.reopen();
            state.idle_since_ms = self.now_ms();
        }
        side.bump();
    }

    fn instance(&self, side: &Side) -> Option<Option<SandboxRecord>> {
        if !side.state().table.needs_record() {
            return None;
        }
        self.controller.record(&side.conversation).ok()
    }

    fn note_failure(&self, conversation: &str) {
        self.failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(conversation.to_owned(), self.now_ms().max(1));
        self.publish(conversation);
    }

    fn clear_failure(&self, conversation: &str) {
        let cleared = self
            .failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(conversation)
            .is_some();
        if cleared {
            self.publish(conversation);
        }
    }

    async fn open_entry(
        self: &Arc<Self>,
        conversation: &str,
        run: &str,
        kind: EntryKind,
        initiator: Initiator,
    ) -> Result<Opened, LeaseRefusal> {
        let sandbox = SandboxId::for_conversation(conversation)
            .map_err(|_| LeaseRefusal::EnvironmentNotGranted)?;
        let side = self.side(&sandbox);
        for _ in 0..3 {
            self.until_open(&side).await;
            let closings = side.state().table.closings();
            let woken = self.controller.wake(conversation, initiator.clone()).await;
            self.publish(conversation);
            let key = match woken {
                Ok(Woken::Asked(key) | Woken::AlreadyLive(key)) => key,
                Err(error) => {
                    tracing::info!(%error, %conversation, "the sandbox did not wake");
                    self.note_failure(conversation);
                    return Err(wake_refusal(&error));
                }
            };
            if !self
                .ready(&side, &key, self.controller.budgets().wake)
                .await
            {
                let table = &side.state().table;
                if table.closing() || table.closings() != closings {
                    continue;
                }
                self.note_failure(conversation);
                return Err(LeaseRefusal::EnvironmentUnreachable);
            }
            let epoch = self.controller.term().epoch.get();
            let (output, input) = mpsc::unbounded_channel();
            let opened = {
                let mut state = side.state();
                if state.table.closing() {
                    None
                } else {
                    Some(match state.table.open(run, kind, key.clone(), epoch) {
                        Ok(()) => {
                            state.pipes.insert(
                                run.to_owned(),
                                Pipe {
                                    output: Some(output),
                                    channels: BTreeMap::new(),
                                    ended: watch::Sender::new(None),
                                    acked: watch::Sender::new(0),
                                },
                            );
                            state.idle_since_ms = self.now_ms();
                            Ok(())
                        }
                        Err(_) => Err(LeaseRefusal::EnvironmentNotGranted),
                    })
                }
            };
            match opened {
                None => continue,
                Some(Err(refusal)) => return Err(refusal),
                Some(Ok(())) => {
                    self.clear_failure(conversation);
                    return Ok(Opened {
                        side,
                        epoch,
                        output: Mutex::new(Some(input)),
                    });
                }
            }
        }
        Err(LeaseRefusal::EnvironmentUnreachable)
    }

    fn stop(&self, side: &Side, run: &str, ask: StopAsk) {
        let now = self.now_ms();
        self.with_side(side, |state, effects| {
            state.table.stop(run, ask, now, effects)
        });
    }

    async fn ended(&self, side: &Side, run: &str, within: Option<Duration>) -> Option<Ended> {
        let mut ended = side.state().pipes.get(run)?.ended.subscribe();
        let waited = async {
            ended
                .wait_for(Option::is_some)
                .await
                .ok()
                .and_then(|ended| ended.clone())
        };
        match within {
            Some(within) => nessa_timer::clock::timeout(within, waited)
                .await
                .ok()
                .flatten(),
            None => waited.await,
        }
    }

    fn accounted(&self, conversation: &str, run: &str) -> Option<LeaseCleanup> {
        let sandbox = SandboxId::for_conversation(conversation).ok()?;
        {
            let side = self.side(&sandbox);
            let state = side.state();
            if let Some(entry) = state.table.entry(run) {
                match (entry.ended(), release(entry.ended())) {
                    (_, LeaseRelease::Released(cleanup)) => return Some(cleanup),
                    (None, _) => return None,
                    (Some(_), _) => {}
                }
            }
        }
        let record = self.controller.record(conversation).ok()?;
        let Some(record) = record else {
            return Some(LeaseCleanup::NotHeld);
        };
        match record.state {
            SandboxState::Awake { .. } => {}
            SandboxState::Asleep => return Some(LeaseCleanup::NotHeld),
            _ => return None,
        }
        let side = self.side(&record.sandbox);
        let state = side.state();
        match state.table.holds(&record.instance_key(), run) {
            Some(false) => Some(LeaseCleanup::NotHeld),
            Some(true) | None => None,
        }
    }

    async fn until_accounted(self: Arc<Self>, conversation: String, run: String) {
        let mut changes = self.changes.subscribe();
        while self.accounted(&conversation, &run).is_none() {
            tokio::select! {
                _ = changes.recv() => {}
                () = nessa_timer::clock::sleep(self.timing.tick) => {}
            }
        }
    }

    fn let_go(&self, side: &Side, run: &str) {
        let now = self.now_ms();
        self.with_side(side, |state, effects| {
            if state.table.entry(run).is_none() {
                state.pipes.remove(run);
            }
            state.table.let_go(run, now, effects);
        });
    }

    fn view_of(&self, conversation: &str) -> Option<SandboxView> {
        let failed = self
            .failed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(conversation)
            .copied();
        let record = match self.controller.record(conversation) {
            Ok(record) => record,
            Err(error) => {
                tracing::info!(%error, %conversation, "the sandbox record could not be read");
                return None;
            }
        };
        let record = record?;
        let generation = record.generation.get();
        let since = |ms: u64| ms.max(1);
        let wake_budget_ms =
            u64::try_from(self.controller.budgets().wake.as_millis()).unwrap_or(u64::MAX);
        let view = |phase, since_ms, wake_budget_ms| SandboxView {
            phase,
            generation,
            since_ms,
            wake_budget_ms,
        };
        Some(match (record.state, failed) {
            (SandboxState::Destroying, _) => return None,
            (SandboxState::Waking { asked_at_ms, .. }, _) => view(
                SandboxPhase::Waking,
                since(asked_at_ms),
                Some(wake_budget_ms),
            ),
            (SandboxState::Awake { since_ms, .. }, _) => {
                view(SandboxPhase::Awake, since(since_ms), None)
            }
            (SandboxState::Stopping { asked_at_ms }, _) => {
                view(SandboxPhase::Sleeping, since(asked_at_ms), None)
            }
            (SandboxState::Asleep, Some(failed)) => view(SandboxPhase::Unavailable, failed, None),
            (SandboxState::Asleep, None) => {
                view(SandboxPhase::Asleep, since(record.last_active_ms), None)
            }
        })
    }

    async fn reset_now(
        self: Arc<Self>,
        conversation: String,
        person: String,
    ) -> Result<Option<SandboxView>, SandboxResetError> {
        let conversation = conversation.as_str();
        let sandbox = SandboxId::for_conversation(conversation)
            .map_err(|_| SandboxResetError::Unavailable)?;
        let side = self.side(&sandbox);
        let drained = self.controller.budgets().lost_runner * 2 + self.timing.stop_margin;
        match self.close(&side, drained).await {
            Ok(()) => {}
            Err(Refused::Busy) => return Err(SandboxResetError::TurnRunning),
            Err(_) => return Err(SandboxResetError::Unavailable),
        }
        let reopen = Reopen {
            runs: &self,
            side: &side,
        };
        let reset = match self.hub() {
            Some(hub) => {
                self.controller
                    .reset(conversation, Initiator::Person(person), hub.as_ref())
                    .await
            }
            None => Err(ControllerError::NotServing),
        };
        drop(reopen);
        self.publish(conversation);
        match reset {
            Ok(()) => {
                self.clear_failure(conversation);
                match self.controller.record(conversation) {
                    Ok(None) => Ok(Some(SandboxView {
                        phase: SandboxPhase::Asleep,
                        generation: 0,
                        since_ms: self.now_ms().max(1),
                        wake_budget_ms: None,
                    })),
                    Ok(Some(_)) => self
                        .view_of(conversation)
                        .map(Some)
                        .ok_or(SandboxResetError::Unavailable),
                    Err(error) => {
                        tracing::info!(%error, %conversation, "the reset sandbox's record could not be read");
                        Err(SandboxResetError::Unavailable)
                    }
                }
            }
            Err(ControllerError::NotLeading) => Err(SandboxResetError::NotLeading),
            Err(ControllerError::Refused(Refusal::Reset(_))) => Err(SandboxResetError::TurnRunning),
            Err(error) => {
                tracing::info!(%error, %conversation, "the sandbox was not reset");
                Err(SandboxResetError::Unavailable)
            }
        }
    }

    pub async fn maintain(self: Arc<Self>) {
        let mut tick = nessa_timer::clock::interval(self.timing.tick);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            self.tick_once().await;
        }
    }

    pub async fn tick_once(self: &Arc<Self>) {
        let now = self.now_ms();
        let idle_after = u64::try_from(self.timing.idle_sleep.as_millis()).unwrap_or(u64::MAX);
        for side in self.all_sides() {
            let record = self.instance(&side);
            let sleep = self.with_side(&side, |state, effects| {
                state.table.tick(now, effects);
                if let Some(record) = &record {
                    let serving = record.as_ref().and_then(lifecycle::serving_key);
                    state.table.owed_only_to(serving.as_ref());
                    if let Some(record) = record {
                        if matches!(
                            record.state,
                            SandboxState::Awake { .. } | SandboxState::Waking { .. }
                        ) {
                            state.table.launch_queued(&record.instance_key(), effects);
                        }
                    }
                }
                state.table.adopted_key().is_some()
                    && now.saturating_sub(state.idle_since_ms) >= idle_after
                    && state.table.close().is_ok()
            });
            if sleep {
                side.bump();
                let runs = Arc::clone(self);
                self.tasks.spawn_future(
                    Run::of_work("sandbox_sleep").carry(async move { runs.sleep(&side).await }),
                );
            }
        }
        self.prune();
    }

    fn prune(&self) {
        let mut sides = self
            .sides
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sides.retain(|_, side| {
            if Arc::strong_count(side) > 1 {
                return true;
            }
            let state = side.state();
            !(state.table.unused() && state.pipes.is_empty())
        });
    }

    async fn sleep(&self, side: &Side) {
        let reopen = Reopen { runs: self, side };
        let slept = match self.hub() {
            Some(hub) => {
                self.controller
                    .sleep(&side.conversation, Initiator::Leader, hub.as_ref())
                    .await
            }
            None => Err(ControllerError::NotServing),
        };
        if let Err(error) = &slept {
            tracing::info!(%error, conversation = %side.conversation, "an idle sandbox did not sleep");
            if let Some(cause) = error.left_undone() {
                Run::here().raise(
                    Fact::new("sandbox.sleep_failed")
                        .id("conversation", &side.conversation)
                        .word("cause", cause),
                );
            }
        }
        drop(reopen);
        self.publish(&side.conversation);
    }
}

struct Reopen<'a> {
    runs: &'a SandboxRuns,
    side: &'a Side,
}

impl Drop for Reopen<'_> {
    fn drop(&mut self) {
        self.runs.reopen(self.side);
    }
}

struct Opened {
    side: Arc<Side>,
    epoch: u64,
    output: Mutex<Option<mpsc::UnboundedReceiver<Chunk>>>,
}

fn bound_run(frame: &LeaderFrame) -> Option<String> {
    match frame {
        LeaderFrame::RunBound(bound) => Some(bound.run.clone()),
        _ => None,
    }
}

fn launched_run(frame: &LeaderFrame) -> Option<String> {
    match frame {
        LeaderFrame::Launch(launch) => Some(launch.run.clone()),
        LeaderFrame::StartTask(task) => Some(task.run.clone()),
        _ => None,
    }
}

fn wake_refusal(error: &ControllerError) -> LeaseRefusal {
    match error {
        ControllerError::Refused(Refusal::Wake(_)) | ControllerError::Invalid(_) => {
            LeaseRefusal::EnvironmentNotGranted
        }
        _ => LeaseRefusal::EnvironmentUnreachable,
    }
}

fn initiator(person: Option<&str>) -> Initiator {
    match person {
        Some(person) => Initiator::Person(person.to_owned()),
        None => Initiator::Leader,
    }
}

fn cleaned(cleanup: Cleanup) -> Result<CloseOutcome, AgentError> {
    if cleanup.confirmed {
        Ok(CloseOutcome {
            forced: cleanup.forced,
        })
    } else {
        Err(AgentError::CleanupUncertain)
    }
}

fn close_outcome(ended: Option<&Ended>) -> Result<CloseOutcome, AgentError> {
    match ended {
        Some(Ended::Exited { cleanup, .. } | Ended::Lost(Lost::Killed(cleanup))) => {
            cleaned(*cleanup)
        }
        Some(
            Ended::NeverLaunched | Ended::Refused(_) | Ended::Lost(Lost::NotSent | Lost::NotHeld),
        ) => Ok(CloseOutcome { forced: false }),
        Some(Ended::Task(task)) => cleaned(task.cleanup),
        Some(Ended::Lost(_)) | None => Err(AgentError::CleanupUncertain),
    }
}

fn release(ended: Option<&Ended>) -> LeaseRelease {
    match ended {
        Some(Ended::Exited { cleanup, .. } | Ended::Lost(Lost::Killed(cleanup)))
            if cleanup.confirmed =>
        {
            LeaseRelease::Released(LeaseCleanup::Confirmed {
                forced: cleanup.forced,
            })
        }
        Some(
            Ended::NeverLaunched | Ended::Refused(_) | Ended::Lost(Lost::NotSent | Lost::NotHeld),
        ) => LeaseRelease::Released(LeaseCleanup::NotHeld),
        _ => LeaseRelease::Unanswered,
    }
}

impl RunnerFrames for SandboxRuns {
    fn frame(&self, key: &InstanceKey, connection: u64, frame: RunnerFrame) {
        let side = self.side(&key.sandbox);
        let linked = matches!(frame, RunnerFrame::Hello(_) | RunnerFrame::Adopted(_));
        let acked = match &frame {
            RunnerFrame::Ack(ack) => Some(ack.run.clone()),
            RunnerFrame::OutputClosed(closed) => Some(closed.run.clone()),
            _ => None,
        };
        let now = self.now_ms();
        self.with_side(&side, |state, effects| {
            match &frame {
                RunnerFrame::Hello(hello) => {
                    state
                        .table
                        .hello(connection, key, &hello.runs, now, effects)
                }
                RunnerFrame::Adopted(adopted) => {
                    state.table.adopted(connection, &adopted.killed, effects)
                }
                other => state.table.frame(connection, key, other, effects),
            }
            if let Some(pipe) = acked.as_ref().and_then(|run| state.pipes.get(run)) {
                pipe.acked.send_modify(|version| *version += 1);
            }
        });
        if linked {
            side.bump();
            self.publish(&side.conversation);
        }
    }

    fn closed(&self, key: &InstanceKey, connection: u64) {
        let side = self.side(&key.sandbox);
        let now = self.now_ms();
        self.with_side(&side, |state, _| state.table.closed(connection, now));
        side.bump();
        self.publish(&side.conversation);
    }
}

struct RunLease {
    runs: Arc<SandboxRuns>,
    opened: Opened,
    run: String,
    conversation: String,
    agent: LaunchAgent,
    started: AtomicBool,
}

impl RunLease {
    fn wire(&self) -> Wire {
        Wire {
            runs: self.runs.clone(),
            side: self.opened.side.clone(),
            run: self.run.clone(),
            channel: ACP_CHANNEL.to_owned(),
        }
    }

    fn ask_stop(&self, ask: StopAsk) {
        self.runs.stop(&self.opened.side, &self.run, ask);
    }

    fn accounted(&self) -> Option<LeaseCleanup> {
        self.runs.accounted(&self.conversation, &self.run)
    }

    fn stop_within(&self, ask: StopAsk) -> Duration {
        Duration::from_millis(ask.grace_ms.saturating_add(ask.kill_ms))
            + self.runs.timing.stop_margin
    }
}

struct SandboxLease(Arc<RunLease>);

impl SandboxRun for SandboxLease {
    fn turn_starting(&self, execution: &str) {
        let lease = &self.0;
        let bound = lease.runs.with_side(&lease.opened.side, |state, effects| {
            state.table.bind(&lease.run, execution, effects)
        });
        if let Err(refused) = bound {
            tracing::info!(conversation = %lease.conversation, run = %lease.run, ?refused, "a turn's execution was not bound to its run");
        }
    }

    fn host(&self) -> Arc<dyn HarnessHost> {
        Arc::new(SandboxHarnessHost {
            lease: self.0.clone(),
            workspace: PathBuf::from(WORKSPACE),
        })
    }

    fn ends(&self) -> SandboxFuture<'static, LeaseEndCause> {
        let lease = self.0.clone();
        Box::pin(async move {
            let _ = lease.runs.ended(&lease.opened.side, &lease.run, None).await;
            LeaseEndCause::Lost
        })
    }

    fn end(&self, _cause: LeaseEndCause) -> SandboxFuture<'_, LeaseRelease> {
        Box::pin(async move {
            let lease = &self.0;
            let ask = StopAsk {
                grace_ms: 2_000,
                kill_ms: 5_000,
            };
            lease.ask_stop(ask);
            let ended = lease
                .runs
                .ended(&lease.opened.side, &lease.run, Some(lease.stop_within(ask)))
                .await;
            let released = release(ended.as_ref());
            lease.runs.let_go(&lease.opened.side, &lease.run);
            match released {
                LeaseRelease::Unanswered => lease
                    .accounted()
                    .map_or(LeaseRelease::Unanswered, LeaseRelease::Released),
                released => released,
            }
        })
    }

    fn accounted(&self) -> SandboxFuture<'static, ()> {
        let lease = &self.0;
        Box::pin(
            Arc::clone(&lease.runs).until_accounted(lease.conversation.clone(), lease.run.clone()),
        )
    }
}

impl Drop for SandboxLease {
    fn drop(&mut self) {
        self.0.runs.let_go(&self.0.opened.side, &self.0.run);
    }
}

pub struct SandboxHarnessHost {
    lease: Arc<RunLease>,
    workspace: PathBuf,
}

impl HarnessMcpRelay for SandboxHarnessHost {
    fn command(&self, _program: &Path, arguments: &[String]) -> Option<(PathBuf, Vec<String>)> {
        let (_, stand_in) = self.lease.runs.mcp.get()?;
        let (server, configuration) = relayed(arguments)?;
        Some((
            stand_in.clone(),
            vec![server.to_owned(), configuration.to_owned()],
        ))
    }
}

impl HarnessHost for SandboxHarnessHost {
    fn mcp_relay(&self) -> Option<&dyn HarnessMcpRelay> {
        Some(self)
    }

    fn workspace(&self) -> &Path {
        &self.workspace
    }

    fn model_credential_helper(&self) -> Option<String> {
        launch_spec(self.lease.agent).session.credential_helper()
    }

    fn start(&self, launch: HarnessLaunch) -> Result<HarnessProcess, AgentError> {
        let lease = &self.lease;
        let mut binding = BTreeMap::new();
        for (name, value) in launch.environment {
            match (name.into_string(), value.into_string()) {
                (Ok(name), Ok(value)) => {
                    binding.insert(name, value);
                }
                _ => {
                    return Err(AgentError::InvalidInput(
                        "a harness variable is not text".to_owned(),
                    ))
                }
            }
        }
        if lease.started.swap(true, Ordering::SeqCst) {
            return Err(AgentError::Closed);
        }
        let output = lease
            .opened
            .output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .ok_or(AgentError::Closed)?;
        let frame = LeaderFrame::Launch(Box::new(Launch {
            run: lease.run.clone(),
            cmd_epoch: lease.opened.epoch,
            conversation: lease.conversation.clone(),
            agent: launch_spec(lease.agent),
            binding,
        }));
        lease
            .runs
            .with_side(&lease.opened.side, |state, effects| {
                state
                    .table
                    .launch(&lease.run, frame, lease.runs.now_ms(), effects)
            })
            .map_err(|_| AgentError::Closed)?;
        Ok(HarnessProcess {
            input: Box::new(RunInput {
                _lease: lease.clone(),
                wire: WireInput {
                    wire: lease.wire(),
                    waiting: None,
                },
            }),
            output: Box::new(RunOutput {
                _lease: lease.clone(),
                wire: WireOutput {
                    wire: lease.wire(),
                    chunks: output,
                    buffer: Vec::new(),
                    at: 0,
                },
            }),
            control: Box::new(RunControl {
                lease: lease.clone(),
                settled: false,
            }),
        })
    }
}

#[derive(Clone)]
struct Wire {
    runs: Arc<SandboxRuns>,
    side: Arc<Side>,
    run: String,
    channel: String,
}

struct WireInput {
    wire: Wire,
    waiting: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}

impl WireInput {
    fn poll_write(
        &mut self,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        loop {
            if let Some(waiting) = self.waiting.as_mut() {
                match waiting.as_mut().poll(context) {
                    Poll::Ready(()) => self.waiting = None,
                    Poll::Pending => return Poll::Pending,
                }
            }
            let wire = &self.wire;
            let take = buffer.len().min(MAX_DATA_BYTES);
            let (written, acked) = wire.runs.with_side(&wire.side, |state, effects| {
                let acked = state
                    .pipes
                    .get(&wire.run)
                    .map(|pipe| pipe.acked.subscribe());
                (
                    state
                        .table
                        .write(&wire.run, &wire.channel, &buffer[..take], effects),
                    acked,
                )
            });
            match (written, acked) {
                (Ok(()), _) => return Poll::Ready(Ok(take)),
                (Err(Refused::Full), Some(mut acked)) => {
                    self.waiting = Some(Box::pin(async move {
                        let _ = acked.changed().await;
                    }));
                }
                _ => return Poll::Ready(Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))),
            }
        }
    }
}

struct WireOutput {
    wire: Wire,
    chunks: mpsc::UnboundedReceiver<Chunk>,
    buffer: Vec<u8>,
    at: usize,
}

impl WireOutput {
    fn poll_read(
        &mut self,
        context: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        loop {
            if self.at < self.buffer.len() {
                let take = out.remaining().min(self.buffer.len() - self.at);
                let at = self.at;
                out.put_slice(&self.buffer[at..at + take]);
                self.at += take;
                return Poll::Ready(Ok(()));
            }
            match self.chunks.poll_recv(context) {
                Poll::Ready(Some((seq, data))) => {
                    let wire = &self.wire;
                    wire.runs.with_side(&wire.side, |state, effects| {
                        state.table.read(&wire.run, &wire.channel, seq, effects)
                    });
                    self.buffer = data;
                    self.at = 0;
                }
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

struct RunInput {
    _lease: Arc<RunLease>,
    wire: WireInput,
}

impl AsyncWrite for RunInput {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.wire.poll_write(context, buffer)
    }

    fn poll_flush(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: Pin<&mut Self>,
        _context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        let wire = &self.wire.wire;
        let _ = wire.runs.with_side(&wire.side, |state, effects| {
            state.table.close_input(&wire.run, effects)
        });
        Poll::Ready(Ok(()))
    }
}

struct RunOutput {
    _lease: Arc<RunLease>,
    wire: WireOutput,
}

impl AsyncRead for RunOutput {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        self.wire.poll_read(context, out)
    }
}

pub struct McpStream {
    input: WireInput,
    output: WireOutput,
}

impl AsyncWrite for McpStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.input.poll_write(context, buffer)
    }

    fn poll_flush(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: Pin<&mut Self>,
        _context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

impl AsyncRead for McpStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        self.output.poll_read(context, out)
    }
}

impl Drop for McpStream {
    fn drop(&mut self) {
        let wire = &self.input.wire;
        wire.runs.with_side(&wire.side, |state, effects| {
            state.table.close_channel(&wire.run, &wire.channel, effects)
        });
    }
}

fn relayed(arguments: &[String]) -> Option<(&str, &str)> {
    match arguments {
        [subcommand, _socket, server, configuration] if subcommand == RELAY_SUBCOMMAND => {
            Some((server, configuration))
        }
        _ => None,
    }
}

struct RunControl {
    lease: Arc<RunLease>,
    settled: bool,
}

impl HarnessControl for RunControl {
    fn cleanup(&mut self, grace: Duration, kill_timeout: Duration) -> HarnessCleanupFuture<'_> {
        Box::pin(async move {
            let ask = StopAsk {
                grace_ms: u64::try_from(grace.as_millis()).unwrap_or(u64::MAX),
                kill_ms: u64::try_from(kill_timeout.as_millis()).unwrap_or(u64::MAX),
            };
            let lease = self.lease.clone();
            lease.ask_stop(ask);
            let ended = lease
                .runs
                .ended(&lease.opened.side, &lease.run, Some(lease.stop_within(ask)))
                .await;
            let outcome =
                close_outcome(ended.as_ref()).or_else(|uncertain| match lease.accounted() {
                    Some(LeaseCleanup::Confirmed { forced }) => Ok(CloseOutcome { forced }),
                    Some(LeaseCleanup::NotHeld) => Ok(CloseOutcome { forced: false }),
                    None => Err(uncertain),
                });
            self.settled = outcome.is_ok();
            outcome
        })
    }
}

impl Drop for RunControl {
    fn drop(&mut self) {
        if !self.settled {
            self.lease.ask_stop(StopAsk {
                grace_ms: 0,
                kill_ms: 0,
            });
        }
    }
}

#[derive(Clone)]
pub struct OrgSandboxService(pub Arc<SandboxRuns>);

impl std::ops::Deref for OrgSandboxService {
    type Target = Arc<SandboxRuns>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl OrgSandboxes for OrgSandboxService {
    fn open<'a>(
        &'a self,
        open: SandboxOpen<'a>,
    ) -> SandboxFuture<'a, Result<Arc<dyn SandboxRun>, LeaseRefusal>> {
        Box::pin(async move {
            let agent = LaunchAgent::named(open.agent).ok_or(LeaseRefusal::AgentUnavailable)?;
            let run = open.lease.as_str().to_owned();
            let opened = self
                .open_entry(
                    open.conversation,
                    &run,
                    EntryKind::Turn,
                    initiator(open.initiator),
                )
                .await?;
            Ok(Arc::new(SandboxLease(Arc::new(RunLease {
                runs: Arc::clone(&self.0),
                opened,
                run,
                conversation: open.conversation.to_owned(),
                agent,
                started: AtomicBool::new(false),
            }))) as Arc<dyn SandboxRun>)
        })
    }

    fn account<'a>(
        &'a self,
        conversation: &'a str,
        lease: &'a LeaseId,
    ) -> SandboxFuture<'a, Option<LeaseCleanup>> {
        Box::pin(async move { self.0.accounted(conversation, lease.as_str()) })
    }

    fn view(&self, conversation: &str) -> Option<SandboxView> {
        self.view_of(conversation)
    }

    fn reset<'a>(
        &'a self,
        conversation: &'a str,
        person: &'a str,
    ) -> SandboxFuture<'a, Result<Option<SandboxView>, SandboxResetError>> {
        let runs = Arc::clone(&self.0);
        let task =
            nessa_telemetry::spawn(runs.reset_now(conversation.to_owned(), person.to_owned()));
        Box::pin(async move { task.await.unwrap_or(Err(SandboxResetError::Unavailable)) })
    }

    fn changes(&self) -> broadcast::Receiver<String> {
        self.changes.subscribe()
    }

    fn task(
        &self,
        conversation: String,
        command: BackgroundCommand,
        mut stop: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome> {
        Box::pin(async move {
            let mut outcome = TaskOutcome::not_started();
            outcome.ran_in = TaskPlace::Sandbox;
            if stop.borrow().is_some() {
                outcome.cause = TaskCause::Cancelled;
                return outcome;
            }
            let run = uuid::Uuid::new_v4().to_string();
            let opened = match self
                .open_entry(&conversation, &run, EntryKind::Task, Initiator::Leader)
                .await
            {
                Ok(opened) => opened,
                Err(refusal) => {
                    outcome.error = Some(format!("the sandbox did not take the task: {refusal:?}"));
                    return outcome;
                }
            };
            let side = opened.side.clone();
            let guard = TaskGuard {
                runs: self,
                side: side.clone(),
                run: run.clone(),
            };
            if stop.borrow().is_some() {
                outcome.cause = TaskCause::Cancelled;
                return outcome;
            }
            let timeout_ms = command.timeout_seconds().saturating_mul(1_000);
            let frame = LeaderFrame::StartTask(StartTask {
                run: run.clone(),
                cmd_epoch: opened.epoch,
                argv: vec![
                    "/bin/bash".to_owned(),
                    "--noprofile".to_owned(),
                    "--norc".to_owned(),
                    "-c".to_owned(),
                    command.text().to_owned(),
                ],
                cwd: WORKSPACE.to_owned(),
                timeout_ms,
            });
            let now = self.now_ms();
            let launched = self.with_side(&side, |state, effects| {
                state.table.launch(&run, frame, now, effects)
            });
            if launched.is_err() {
                drop(guard);
                outcome.error = Some("the task was not launched".to_owned());
                return outcome;
            }
            let stopped = async {
                if stop.borrow().is_none() && stop.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            let ended = tokio::select! {
                ended = self.ended(&side, &run, None) => ended,
                _ = stopped => {
                    let ask = StopAsk { grace_ms: 200, kill_ms: 2_000 };
                    self.stop(&side, &run, ask);
                    let within = Duration::from_millis(ask.grace_ms + ask.kill_ms) + self.timing.stop_margin;
                    self.ended(&side, &run, Some(within)).await
                }
            };
            drop(guard);
            task_outcome(outcome, ended)
        })
    }
}

struct TaskGuard<'a> {
    runs: &'a SandboxRuns,
    side: Arc<Side>,
    run: String,
}

impl Drop for TaskGuard<'_> {
    fn drop(&mut self) {
        self.runs.let_go(&self.side, &self.run);
    }
}

fn task_outcome(mut outcome: TaskOutcome, ended: Option<Ended>) -> TaskOutcome {
    match ended {
        Some(Ended::Task(task)) => {
            outcome.cleanup_verified = task.cleanup.confirmed;
            outcome.cause = match task.end {
                CommandEnd::Exited { code } => {
                    outcome.exit_code = Some(code);
                    TaskCause::Exited
                }
                CommandEnd::Signalled { signal } => {
                    outcome.signal = Some(signal.to_string());
                    TaskCause::Exited
                }
                CommandEnd::TimedOut => TaskCause::TimedOut,
                CommandEnd::Stopped | CommandEnd::Drained => TaskCause::Cancelled,
                CommandEnd::NotStarted => TaskCause::SpawnFailed,
                CommandEnd::Unknown => TaskCause::WorkerFailed,
            };
            outcome.stdout = String::from_utf8_lossy(&task.stdout.0).into_owned();
            outcome.stderr = String::from_utf8_lossy(&task.stderr.0).into_owned();
            outcome.output_complete = true;
        }
        Some(Ended::NeverLaunched) => outcome.cause = TaskCause::Cancelled,
        Some(Ended::Refused(refusal)) => {
            outcome.cause = TaskCause::SpawnFailed;
            outcome.error = Some(format!("the sandbox refused the task: {refusal:?}"));
        }
        Some(Ended::Lost(lost)) => {
            outcome.cause = TaskCause::Interrupted;
            outcome.error = Some(format!("the sandbox lost the task: {lost:?}"));
        }
        Some(Ended::Exited { .. }) | None => {
            outcome.cause = TaskCause::Interrupted;
            outcome.error = Some("the task's end was not observed".to_owned());
        }
    }
    outcome
}
