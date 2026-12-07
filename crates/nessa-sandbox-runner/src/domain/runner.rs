use std::collections::{BTreeMap, BTreeSet, VecDeque};

use nessa_agent_launch::{
    protocol::{HelperAnswer, HelperRefusal, MintAnswer, MintRefusal, MintRequest},
    spec::EgressProvider,
};
use nessa_protocol::{
    lease::CommandEnd,
    sandbox_runner::{
        Accounted, Ack, Activity, Adopt, Adopted, Cleanup, Data, Draining, EgressConnection,
        EgressPolicy, Exited, GitCredentialAnswer, GitCredentialMint, Hello, HelloRun,
        HelloTimings, Keepalive, Killed, Launch, LaunchRefusal, LaunchRefused, LeaderFrame,
        McpOpened, Output, OutputClosed, RunKind, RunnerFrame, Secret, SnapshotFailed,
        SnapshotFailure, SnapshotUpload, Snapshotted, StartTask, Started, TaskEnded,
        WorkloadCertificatePem, MAX_DATA_BYTES,
    },
};

use crate::domain::egress::allows;

pub const MAX_UNACKED_BYTES: u64 = nessa_protocol::sandbox_runner::MAX_UNACKED_OUTPUT_BYTES;
pub const KEEPALIVE_MS: u64 = nessa_protocol::lease::KEEPALIVE_INTERVAL.as_millis() as u64;
pub const SILENCE_MS: u64 = nessa_protocol::lease::SILENCE_LIMIT.as_millis() as u64;
pub const GRACE_MS: u64 = nessa_protocol::sandbox_runner::RUN_GRACE.as_millis() as u64;
pub use nessa_protocol::sandbox_runner::{ACP_CHANNEL, MCP_CHANNEL_PREFIX};
pub const ROOT_UID: u32 = 0;
pub const HELPER_V1: u8 = nessa_agent_launch::protocol::HELPER_VERSION;
pub const OWED_RUNS: usize = 4;
pub const KEPT_REPORTS: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BootFacts {
    pub sandbox: String,
    pub store_incarnation: String,
    pub generation: u64,
    pub instance: String,
    pub bootstrap: Secret,
    pub protocol: String,
    pub build: String,
    pub setup_ms: u64,
    pub restore_ms: u64,
}

impl BootFacts {
    pub fn conversation(&self) -> &str {
        self.sandbox.strip_prefix("sbx-").unwrap_or(&self.sandbox)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UidPool {
    Isolated { first: u32, last: u32 },
    Shared(u32),
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ConnectionId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Ticket(pub u64);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Connected(ConnectionId),
    Disconnected(ConnectionId),
    Frame(ConnectionId, LeaderFrame),
    Tick {
        disk_bytes: u64,
    },
    RunStarted {
        run: String,
    },
    RunNotStarted {
        run: String,
        reason: LaunchRefusal,
    },
    ProcessOutput {
        run: String,
        channel: String,
        data: Vec<u8>,
    },
    ChannelClosed {
        run: String,
        channel: String,
    },
    RunGone {
        run: String,
        cleanup: Cleanup,
        workspace_changed: bool,
    },
    TaskGone {
        run: String,
        end: CommandEnd,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        cleanup: Cleanup,
    },
    McpConnected {
        ticket: Ticket,
        uid: u32,
        server: String,
    },
    HelperAsked {
        ticket: Ticket,
        uid: u32,
        provider: EgressProvider,
    },
    GitAsked {
        ticket: Ticket,
        uid: u32,
        host: String,
    },
    EgressAsked {
        ticket: Ticket,
        uid: u32,
        host: String,
        port: u16,
    },
    EgressClosed {
        ticket: Ticket,
        bytes_up: u64,
        bytes_down: u64,
    },
    SnapshotAsked {
        ticket: Ticket,
        max_bytes: u64,
    },
    SnapshotFinished {
        request: SnapshotRequest,
        outcome: Result<SnapshotTaken, SnapshotFailure>,
    },
    Terminating,
    Swept {
        uid: u32,
        confirmed: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SnapshotRequest {
    Leader { request: String, cmd_epoch: u64 },
    Local { ticket: Ticket },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotTaken {
    pub bytes: u64,
    pub sha256: String,
    pub tree: String,
    pub head: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GitAnswer {
    Issued { username: String, password: Secret },
    Refused,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Adoption {
    pub proxy: String,
    pub certificate: WorkloadCertificatePem,
    pub egress_policy: EgressPolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    Dial,
    Send(ConnectionId, RunnerFrame),
    Close(ConnectionId),
    Configure(Box<Adoption>),
    ApplyEgressPolicy(EgressPolicy),
    Launch {
        run: String,
        uid: u32,
        launch: Box<Launch>,
    },
    StartTask {
        run: String,
        uid: u32,
        task: StartTask,
    },
    WriteInput {
        run: String,
        channel: String,
        data: Vec<u8>,
    },
    CloseInput {
        run: String,
        channel: String,
    },
    Stop {
        run: String,
        grace_ms: u64,
        kill_ms: u64,
    },
    Kill {
        run: String,
    },
    Sweep {
        uid: u32,
    },
    AnswerHelper {
        ticket: Ticket,
        answer: HelperAnswer,
    },
    AnswerGit {
        ticket: Ticket,
        answer: GitAnswer,
    },
    AnswerEgress {
        ticket: Ticket,
        allowed: bool,
    },
    AnswerMcp {
        ticket: Ticket,
        bound: Option<(String, String)>,
    },
    TakeSnapshot {
        request: SnapshotRequest,
        upload: Option<SnapshotUpload>,
        max_bytes: Option<u64>,
    },
    AnswerSnapshotBusy {
        ticket: Ticket,
    },
    Exit(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Starting,
    Live,
    Stopping,
    Killing,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct OutStream {
    next_seq: u64,
    unacked: VecDeque<(u64, Data)>,
    closed: bool,
    unread: bool,
    answered: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Run {
    pub kind: RunKind,
    pub cmd_epoch: u64,
    pub uid: u32,
    pub phase: Phase,
    pub conversation: String,
    pub execution: Option<String>,
    outputs: BTreeMap<String, OutStream>,
    inputs: BTreeMap<String, u64>,
    pub unacked_bytes: u64,
    mcp_next: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Owed {
    cmd_epoch: u64,
    outputs: BTreeMap<String, OutStream>,
    end: RunnerFrame,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingAdopt {
    epoch: u64,
    waiting: BTreeSet<String>,
    killed: Vec<Killed>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct EgressAttempt {
    run: String,
    cmd_epoch: u64,
    host: String,
    port: u16,
    revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Runner {
    boot: BootFacts,
    pool: UidPool,
    adopted: u64,
    adopter: Option<ConnectionId>,
    current: Option<ConnectionId>,
    session: Option<Secret>,
    egress: Option<EgressPolicy>,
    idle_report_ms: u64,
    runs: BTreeMap<String, Run>,
    gone: BTreeMap<String, Cleanup>,
    owed: VecDeque<(String, Owed)>,
    kept: VecDeque<RunnerFrame>,
    quarantined: BTreeSet<u32>,
    sweeping: BTreeSet<u32>,
    pending_adopt: Option<PendingAdopt>,
    snapshotting: Option<SnapshotRequest>,
    exiting: Option<i32>,
    draining: bool,
    mints: BTreeMap<String, Ticket>,
    gits: BTreeMap<String, Ticket>,
    egress_attempts: BTreeMap<Ticket, EgressAttempt>,
    next_request: u64,
    last_heard_ms: u64,
    last_sent_ms: u64,
    last_activity_ms: u64,
    disconnected_since_ms: Option<u64>,
    disk_bytes: u64,
}

impl Runner {
    pub fn new(boot: BootFacts, pool: UidPool) -> Self {
        Self {
            boot,
            pool,
            adopted: 0,
            adopter: None,
            current: None,
            session: None,
            egress: None,
            idle_report_ms: 0,
            runs: BTreeMap::new(),
            gone: BTreeMap::new(),
            owed: VecDeque::new(),
            kept: VecDeque::new(),
            quarantined: BTreeSet::new(),
            sweeping: BTreeSet::new(),
            pending_adopt: None,
            snapshotting: None,
            exiting: None,
            draining: false,
            mints: BTreeMap::new(),
            gits: BTreeMap::new(),
            egress_attempts: BTreeMap::new(),
            next_request: 0,
            last_heard_ms: 0,
            last_sent_ms: 0,
            last_activity_ms: 0,
            disconnected_since_ms: Some(0),
            disk_bytes: 0,
        }
    }

    pub fn start(&self) -> Vec<Effect> {
        vec![Effect::Dial]
    }

    pub fn adopted(&self) -> u64 {
        self.adopted
    }

    pub fn adopter(&self) -> Option<ConnectionId> {
        self.adopter
    }

    pub fn runs(&self) -> &BTreeMap<String, Run> {
        &self.runs
    }

    pub fn egress_policy(&self) -> Option<&EgressPolicy> {
        self.egress.as_ref()
    }

    pub fn is_snapshotting(&self) -> bool {
        self.snapshotting.is_some()
    }

    pub fn is_exiting(&self) -> bool {
        self.exiting.is_some()
    }

    pub fn boot(&self) -> &BootFacts {
        &self.boot
    }

    pub fn handle(&mut self, now_ms: u64, event: Event) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            Event::Connected(connection) => self.connected(now_ms, connection, &mut effects),
            Event::Disconnected(connection) => self.disconnected(now_ms, connection, &mut effects),
            Event::Frame(connection, frame) => {
                if self.current == Some(connection) {
                    self.last_heard_ms = now_ms;
                    self.frame(now_ms, connection, frame, &mut effects);
                }
            }
            Event::Tick { disk_bytes } => {
                self.disk_bytes = disk_bytes;
                self.tick(now_ms, &mut effects)
            }
            Event::RunStarted { run } => self.run_started(&run, &mut effects),
            Event::RunNotStarted { run, reason } => {
                self.run_not_started(&run, reason, &mut effects)
            }
            Event::ProcessOutput { run, channel, data } => {
                self.process_output(&run, &channel, data, &mut effects)
            }
            Event::ChannelClosed { run, channel } => {
                self.channel_closed(&run, &channel, &mut effects)
            }
            Event::RunGone {
                run,
                cleanup,
                workspace_changed,
            } => self.run_gone(&run, cleanup, Some(workspace_changed), None, &mut effects),
            Event::TaskGone {
                run,
                end,
                stdout,
                stderr,
                cleanup,
            } => self.run_gone(
                &run,
                cleanup,
                None,
                Some((end, stdout, stderr)),
                &mut effects,
            ),
            Event::McpConnected {
                ticket,
                uid,
                server,
            } => self.mcp_connected(ticket, uid, server, &mut effects),
            Event::HelperAsked {
                ticket,
                uid,
                provider,
            } => self.helper_asked(ticket, uid, provider, &mut effects),
            Event::GitAsked { ticket, uid, host } => {
                self.git_asked(ticket, uid, host, &mut effects)
            }
            Event::EgressAsked {
                ticket,
                uid,
                host,
                port,
            } => self.egress_asked(ticket, uid, host, port, &mut effects),
            Event::EgressClosed {
                ticket,
                bytes_up,
                bytes_down,
            } => self.egress_closed(ticket, bytes_up, bytes_down, &mut effects),
            Event::SnapshotAsked { ticket, max_bytes } => {
                if !self.quiet() || self.exiting.is_some() {
                    effects.push(Effect::AnswerSnapshotBusy { ticket });
                } else {
                    let request = SnapshotRequest::Local { ticket };
                    self.snapshotting = Some(request.clone());
                    effects.push(Effect::TakeSnapshot {
                        request,
                        upload: None,
                        max_bytes: Some(max_bytes),
                    });
                }
            }
            Event::SnapshotFinished { request, outcome } => {
                self.snapshot_finished(request, outcome, &mut effects)
            }
            Event::Terminating => self.terminating(&mut effects),
            Event::Swept { uid, confirmed } => {
                if self.sweeping.remove(&uid) && confirmed {
                    self.quarantined.remove(&uid);
                }
            }
        }
        for effect in &effects {
            if matches!(effect, Effect::Send(..)) {
                self.last_sent_ms = now_ms;
            }
        }
        effects
    }

    fn send(&self, frame: RunnerFrame, effects: &mut Vec<Effect>) {
        if let Some(connection) = self.current {
            effects.push(Effect::Send(connection, frame));
        }
    }

    fn send_to_adopter(&self, frame: RunnerFrame, effects: &mut Vec<Effect>) {
        if let (Some(current), Some(adopter)) = (self.current, self.adopter) {
            if current == adopter {
                effects.push(Effect::Send(current, frame));
            }
        }
    }

    fn send_or_keep(&mut self, frame: RunnerFrame, effects: &mut Vec<Effect>) {
        if self.leader_reachable() {
            self.send_to_adopter(frame, effects);
            return;
        }
        if self.kept.len() >= KEPT_REPORTS {
            self.kept.pop_front();
        }
        self.kept.push_back(frame);
    }

    pub fn kept(&self) -> usize {
        self.kept.len()
    }

    fn connected(&mut self, now_ms: u64, connection: ConnectionId, effects: &mut Vec<Effect>) {
        if self.exiting.is_some() {
            effects.push(Effect::Close(connection));
            return;
        }
        if let Some(previous) = self.current.replace(connection) {
            effects.push(Effect::Close(previous));
        }
        self.last_heard_ms = now_ms;
        let credential = self
            .session
            .clone()
            .unwrap_or_else(|| self.boot.bootstrap.clone());
        let hello = Hello {
            protocol: self.boot.protocol.clone(),
            build: self.boot.build.clone(),
            sandbox: self.boot.sandbox.clone(),
            store_incarnation: self.boot.store_incarnation.clone(),
            generation: self.boot.generation,
            instance: self.boot.instance.clone(),
            credential,
            adopted: (self.adopted > 0).then_some(self.adopted),
            runs: self
                .runs
                .iter()
                .map(|(run, state)| HelloRun {
                    run: run.clone(),
                    cmd_epoch: state.cmd_epoch,
                    kind: state.kind,
                })
                .collect(),
            timings: HelloTimings {
                setup_ms: self.boot.setup_ms,
                restore_ms: self.boot.restore_ms,
                dial_ms: self
                    .disconnected_since_ms
                    .map_or(0, |since| now_ms.saturating_sub(since)),
            },
        };
        effects.push(Effect::Send(connection, RunnerFrame::Hello(hello)));
    }

    fn disconnected(&mut self, now_ms: u64, connection: ConnectionId, effects: &mut Vec<Effect>) {
        if self.current != Some(connection) {
            return;
        }
        self.lose_connection(now_ms, effects);
    }

    fn lose_connection(&mut self, now_ms: u64, effects: &mut Vec<Effect>) {
        self.current = None;
        self.disconnected_since_ms.get_or_insert(now_ms);
        for (_, ticket) in std::mem::take(&mut self.mints) {
            effects.push(Effect::AnswerHelper {
                ticket,
                answer: HelperAnswer::Refused {
                    v: HELPER_V1,
                    refused: HelperRefusal::LeaderUnreachable,
                },
            });
        }
        for (_, ticket) in std::mem::take(&mut self.gits) {
            effects.push(Effect::AnswerGit {
                ticket,
                answer: GitAnswer::Refused,
            });
        }
        if self.exiting.is_none() {
            effects.push(Effect::Dial);
        }
    }

    fn commands_from(&self, connection: ConnectionId) -> bool {
        self.adopted > 0 && self.adopter == Some(connection) && self.exiting.is_none()
    }

    fn frame(
        &mut self,
        now_ms: u64,
        connection: ConnectionId,
        frame: LeaderFrame,
        effects: &mut Vec<Effect>,
    ) {
        match frame {
            LeaderFrame::Adopt(adopt) => self.adopt(now_ms, connection, adopt, effects),
            LeaderFrame::Refused(refused) => {
                if refused.reason.is_final() {
                    self.exit_after_runs(0, effects);
                } else {
                    effects.push(Effect::Close(connection));
                    self.lose_connection(now_ms, effects);
                }
            }
            LeaderFrame::Keepalive(Keepalive {}) => {}
            other if !self.commands_from(connection) => drop(other),
            LeaderFrame::EgressPolicy(policy) => {
                if self
                    .egress
                    .as_ref()
                    .is_none_or(|known| policy.revision >= known.revision)
                {
                    self.egress = Some(policy.clone());
                    effects.push(Effect::ApplyEgressPolicy(policy));
                }
            }
            LeaderFrame::Launch(launch) => self.launch(*launch, effects),
            LeaderFrame::StartTask(task) => self.start_task(task, effects),
            LeaderFrame::RunBound(bound) => {
                if let Some(run) = self.runs.get_mut(&bound.run) {
                    if run.cmd_epoch == bound.cmd_epoch && run.kind == RunKind::Turn {
                        run.execution = Some(bound.execution_id);
                    }
                }
            }
            LeaderFrame::Input(input) => {
                let Some(run) = self.runs.get_mut(&input.run) else {
                    return;
                };
                if run.cmd_epoch != input.cmd_epoch
                    || !matches!(run.phase, Phase::Live | Phase::Stopping)
                {
                    return;
                }
                let next = run.inputs.entry(input.channel.clone()).or_insert(0);
                if input.seq > *next {
                    return;
                }
                run.outputs
                    .entry(input.channel.clone())
                    .or_default()
                    .answered = true;
                if input.seq == *next {
                    *next += 1;
                    effects.push(Effect::WriteInput {
                        run: input.run.clone(),
                        channel: input.channel.clone(),
                        data: input.data.0,
                    });
                }
                let ack = Ack {
                    run: input.run,
                    cmd_epoch: input.cmd_epoch,
                    channel: input.channel,
                    seq: input.seq,
                };
                self.send(RunnerFrame::Ack(ack), effects);
            }
            LeaderFrame::InputClosed(closed) => {
                if let Some(run) = self
                    .runs
                    .get_mut(&closed.run)
                    .filter(|run| run.cmd_epoch == closed.cmd_epoch)
                {
                    if closed.channel.starts_with(MCP_CHANNEL_PREFIX) {
                        let stream = run.outputs.entry(closed.channel.clone()).or_default();
                        stream.answered = true;
                        stream.unread = true;
                        let freed: u64 = stream
                            .unacked
                            .drain(..)
                            .map(|(_, data)| data.0.len() as u64)
                            .sum();
                        run.unacked_bytes = run.unacked_bytes.saturating_sub(freed);
                    }
                    effects.push(Effect::CloseInput {
                        run: closed.run,
                        channel: closed.channel,
                    });
                }
            }
            LeaderFrame::Ack(ack) => {
                if let Some((_, owed)) = self
                    .owed
                    .iter_mut()
                    .find(|(name, owed)| *name == ack.run && owed.cmd_epoch == ack.cmd_epoch)
                {
                    if let Some(stream) = owed.outputs.get_mut(&ack.channel) {
                        stream.unacked.retain(|(seq, _)| *seq > ack.seq);
                    }
                }
                if let Some(run) = self.runs.get_mut(&ack.run) {
                    if run.cmd_epoch != ack.cmd_epoch {
                        return;
                    }
                    if let Some(stream) = run.outputs.get_mut(&ack.channel) {
                        stream.answered = true;
                        while stream
                            .unacked
                            .front()
                            .is_some_and(|(seq, _)| *seq <= ack.seq)
                        {
                            if let Some((_, data)) = stream.unacked.pop_front() {
                                run.unacked_bytes =
                                    run.unacked_bytes.saturating_sub(data.0.len() as u64);
                            }
                        }
                    }
                }
            }
            LeaderFrame::Stop(stop) => {
                if let Some(run) = self.runs.get_mut(&stop.run) {
                    if run.cmd_epoch == stop.cmd_epoch
                        && matches!(run.phase, Phase::Starting | Phase::Live)
                    {
                        run.phase = Phase::Stopping;
                        effects.push(Effect::Stop {
                            run: stop.run,
                            grace_ms: stop.grace_ms,
                            kill_ms: stop.kill_ms,
                        });
                    }
                }
            }
            LeaderFrame::Account(account) => {
                let accounted = Accounted {
                    held: self.runs.contains_key(&account.run),
                    cleanup: self.gone.get(&account.run).copied(),
                    run: account.run,
                };
                self.send(RunnerFrame::Accounted(accounted), effects);
            }
            LeaderFrame::Snapshot(snapshot) => {
                let failure = if snapshot.cmd_epoch != self.adopted {
                    Some(SnapshotFailure::StaleEpoch)
                } else if !self.quiet() {
                    Some(SnapshotFailure::Busy)
                } else {
                    None
                };
                match failure {
                    Some(reason) => self.send(
                        RunnerFrame::SnapshotFailed(SnapshotFailed {
                            request: snapshot.request,
                            cmd_epoch: snapshot.cmd_epoch,
                            reason,
                        }),
                        effects,
                    ),
                    None => {
                        let request = SnapshotRequest::Leader {
                            request: snapshot.request,
                            cmd_epoch: snapshot.cmd_epoch,
                        };
                        self.snapshotting = Some(request.clone());
                        effects.push(Effect::TakeSnapshot {
                            request,
                            upload: snapshot.upload,
                            max_bytes: None,
                        });
                    }
                }
            }
            LeaderFrame::GitCredential(answer) => {
                let (request, answer) = match answer {
                    GitCredentialAnswer::Issued {
                        request,
                        username,
                        password,
                        ..
                    } => (request, GitAnswer::Issued { username, password }),
                    GitCredentialAnswer::Refused { request, .. } => (request, GitAnswer::Refused),
                };
                if let Some(ticket) = self.gits.remove(&request) {
                    effects.push(Effect::AnswerGit { ticket, answer });
                }
            }
            LeaderFrame::TurnToken(answer) => {
                let (request, answer) = match answer {
                    MintAnswer::Issued {
                        request,
                        token,
                        expires_at_ms,
                    } => (
                        request,
                        HelperAnswer::Token {
                            v: HELPER_V1,
                            token,
                            expires_at_ms,
                        },
                    ),
                    MintAnswer::Refused { request, reason } => (
                        request,
                        HelperAnswer::Refused {
                            v: HELPER_V1,
                            refused: match reason {
                                MintRefusal::RunNotLive => HelperRefusal::NoLiveTurn,
                                MintRefusal::EpochMismatch
                                | MintRefusal::IncarnationMismatch
                                | MintRefusal::ModelAccountMissing => HelperRefusal::NotThisTurn,
                            },
                        },
                    ),
                };
                if let Some(ticket) = self.mints.remove(&request) {
                    effects.push(Effect::AnswerHelper { ticket, answer });
                }
            }
        }
    }

    fn adopt(
        &mut self,
        now_ms: u64,
        connection: ConnectionId,
        adopt: Adopt,
        effects: &mut Vec<Effect>,
    ) {
        if adopt.store_incarnation != self.boot.store_incarnation {
            self.exit_after_runs(0, effects);
            return;
        }
        if adopt.epoch < self.adopted {
            effects.push(Effect::Close(connection));
            self.lose_connection(now_ms, effects);
            return;
        }
        let rose = adopt.epoch > self.adopted;
        self.adopted = adopt.epoch;
        self.adopter = Some(connection);
        self.disconnected_since_ms = None;
        self.session = Some(adopt.session);
        self.idle_report_ms = adopt.idle_report_ms;
        if rose
            || self
                .egress
                .as_ref()
                .is_none_or(|known| adopt.egress_policy.revision >= known.revision)
        {
            self.egress = Some(adopt.egress_policy.clone());
        }
        effects.push(Effect::Configure(Box::new(Adoption {
            proxy: adopt.proxy,
            certificate: adopt.workload_certificate,
            egress_policy: self.egress.clone().unwrap_or(adopt.egress_policy),
        })));
        let below: Vec<String> = self
            .runs
            .iter()
            .filter(|(_, run)| run.cmd_epoch < adopt.epoch)
            .map(|(name, _)| name.clone())
            .collect();
        for name in &below {
            self.kill(name, effects);
        }
        let mut pending = match self.pending_adopt.take() {
            Some(mut pending) => {
                pending.epoch = adopt.epoch;
                pending
            }
            None => PendingAdopt {
                epoch: adopt.epoch,
                waiting: BTreeSet::new(),
                killed: Vec::new(),
            },
        };
        pending.waiting.extend(below);
        self.pending_adopt = Some(pending);
        if rose {
            self.owed.clear();
        } else {
            self.settle_unanswered(effects);
            self.resume_streams(effects);
        }
        for frame in std::mem::take(&mut self.kept) {
            self.send_to_adopter(frame, effects);
        }
        self.finish_adopt(effects);
    }

    fn finish_adopt(&mut self, effects: &mut Vec<Effect>) {
        let ready = self
            .pending_adopt
            .as_ref()
            .is_some_and(|pending| pending.waiting.is_empty());
        if !ready {
            return;
        }
        if let Some(pending) = self.pending_adopt.take() {
            self.send_to_adopter(
                RunnerFrame::Adopted(Adopted {
                    epoch: pending.epoch,
                    killed: pending.killed,
                }),
                effects,
            );
        }
    }

    fn settle_unanswered(&mut self, effects: &mut Vec<Effect>) {
        let adopted = self.adopted;
        for (name, run) in &mut self.runs {
            if run.cmd_epoch != adopted || !matches!(run.phase, Phase::Live | Phase::Stopping) {
                continue;
            }
            let mut freed = 0u64;
            for (channel, stream) in &mut run.outputs {
                if !channel.starts_with(MCP_CHANNEL_PREFIX)
                    || stream.answered
                    || stream.closed
                    || stream.unread
                {
                    continue;
                }
                stream.unread = true;
                freed += stream
                    .unacked
                    .drain(..)
                    .map(|(_, data)| data.0.len() as u64)
                    .sum::<u64>();
                effects.push(Effect::CloseInput {
                    run: name.clone(),
                    channel: channel.clone(),
                });
            }
            run.unacked_bytes = run.unacked_bytes.saturating_sub(freed);
        }
    }

    fn resume_streams(&self, effects: &mut Vec<Effect>) {
        for (name, owed) in &self.owed {
            if owed.cmd_epoch != self.adopted {
                continue;
            }
            self.replay_outputs(name, owed.cmd_epoch, &owed.outputs, effects);
            self.send_to_adopter(owed.end.clone(), effects);
        }
        for (name, run) in &self.runs {
            if run.cmd_epoch != self.adopted || !matches!(run.phase, Phase::Live | Phase::Stopping)
            {
                continue;
            }
            self.replay_outputs(name, run.cmd_epoch, &run.outputs, effects);
        }
    }

    fn replay_outputs(
        &self,
        name: &str,
        cmd_epoch: u64,
        outputs: &BTreeMap<String, OutStream>,
        effects: &mut Vec<Effect>,
    ) {
        for (channel, stream) in outputs {
            for (seq, data) in &stream.unacked {
                self.send_to_adopter(
                    RunnerFrame::Output(Output {
                        run: name.to_owned(),
                        cmd_epoch,
                        channel: channel.clone(),
                        seq: *seq,
                        data: data.clone(),
                    }),
                    effects,
                );
            }
            if stream.closed {
                self.send_to_adopter(
                    RunnerFrame::OutputClosed(OutputClosed {
                        run: name.to_owned(),
                        cmd_epoch,
                        channel: channel.clone(),
                    }),
                    effects,
                );
            }
        }
    }

    fn owe(
        &mut self,
        name: &str,
        cmd_epoch: u64,
        outputs: BTreeMap<String, OutStream>,
        end: RunnerFrame,
    ) {
        self.owed.retain(|(owed, _)| owed != name);
        if self.owed.len() >= OWED_RUNS {
            self.owed.pop_front();
        }
        self.owed.push_back((
            name.to_owned(),
            Owed {
                cmd_epoch,
                outputs,
                end,
            },
        ));
    }

    pub fn owed(&self) -> impl Iterator<Item = (&str, u64)> {
        self.owed
            .iter()
            .map(|(name, owed)| (name.as_str(), owed.cmd_epoch))
    }

    fn kill(&mut self, name: &str, effects: &mut Vec<Effect>) {
        if let Some(run) = self.runs.get_mut(name) {
            if run.phase != Phase::Killing {
                run.phase = Phase::Killing;
                effects.push(Effect::Kill {
                    run: name.to_owned(),
                });
            }
        }
    }

    fn exit_after_runs(&mut self, code: i32, effects: &mut Vec<Effect>) {
        self.exiting = Some(code);
        let names: Vec<String> = self.runs.keys().cloned().collect();
        for name in names {
            self.kill(&name, effects);
        }
        if let Some(current) = self.current.take() {
            effects.push(Effect::Close(current));
        }
        if self.runs.is_empty() {
            effects.push(Effect::Exit(code));
        }
    }

    fn free_uid(&self) -> Option<u32> {
        match self.pool {
            UidPool::Shared(uid) => Some(uid),
            UidPool::Isolated { first, last } => {
                let held: BTreeSet<u32> = self
                    .runs
                    .values()
                    .map(|run| run.uid)
                    .chain(self.quarantined.iter().copied())
                    .collect();
                (first..=last).find(|uid| !held.contains(uid))
            }
        }
    }

    fn refusal_of(&self, cmd_epoch: u64, kind: RunKind) -> Option<LaunchRefusal> {
        if cmd_epoch != self.adopted {
            return Some(LaunchRefusal::StaleEpoch);
        }
        if self.snapshotting.is_some() || self.draining {
            return Some(LaunchRefusal::Busy);
        }
        if kind == RunKind::Turn && self.runs.values().any(|run| run.kind == RunKind::Turn) {
            return Some(LaunchRefusal::Busy);
        }
        None
    }

    fn launch(&mut self, launch: Launch, effects: &mut Vec<Effect>) {
        if let Some(run) = self.runs.get(&launch.run) {
            if run.cmd_epoch == launch.cmd_epoch && run.phase == Phase::Live {
                let started = Started {
                    run: launch.run,
                    cmd_epoch: run.cmd_epoch,
                    uid: run.uid,
                };
                self.send(RunnerFrame::Started(started), effects);
            }
            return;
        }
        let spec_names: BTreeSet<&String> = launch
            .agent
            .identity_environment
            .keys()
            .chain(launch.agent.runtime_environment.keys())
            .chain(std::iter::once(&launch.agent.native_home.variable))
            .collect();
        let refusal = self
            .refusal_of(launch.cmd_epoch, RunKind::Turn)
            .or_else(|| {
                launch
                    .binding
                    .keys()
                    .any(|name| spec_names.contains(name))
                    .then_some(LaunchRefusal::LaunchSpecInvalid)
            });
        let uid = match refusal {
            Some(reason) => Err(reason),
            None => self.free_uid().ok_or(LaunchRefusal::UserPoolExhausted),
        };
        match uid {
            Err(reason) => self.send(
                RunnerFrame::LaunchRefused(LaunchRefused {
                    run: launch.run,
                    cmd_epoch: launch.cmd_epoch,
                    reason,
                }),
                effects,
            ),
            Ok(uid) => {
                self.runs.insert(
                    launch.run.clone(),
                    Run::new(
                        RunKind::Turn,
                        launch.cmd_epoch,
                        uid,
                        launch.conversation.clone(),
                    ),
                );
                effects.push(Effect::Launch {
                    run: launch.run.clone(),
                    uid,
                    launch: Box::new(launch),
                });
            }
        }
    }

    fn start_task(&mut self, task: StartTask, effects: &mut Vec<Effect>) {
        if self.runs.contains_key(&task.run) {
            return;
        }
        let uid = match self.refusal_of(task.cmd_epoch, RunKind::Task) {
            Some(reason) => Err(reason),
            None => self.free_uid().ok_or(LaunchRefusal::UserPoolExhausted),
        };
        match uid {
            Err(reason) => self.send(
                RunnerFrame::LaunchRefused(LaunchRefused {
                    run: task.run,
                    cmd_epoch: task.cmd_epoch,
                    reason,
                }),
                effects,
            ),
            Ok(uid) => {
                self.runs.insert(
                    task.run.clone(),
                    Run::new(
                        RunKind::Task,
                        task.cmd_epoch,
                        uid,
                        self.boot.conversation().to_owned(),
                    ),
                );
                effects.push(Effect::StartTask {
                    run: task.run.clone(),
                    uid,
                    task,
                });
            }
        }
    }

    fn run_started(&mut self, name: &str, effects: &mut Vec<Effect>) {
        let Some(run) = self.runs.get_mut(name) else {
            return;
        };
        if run.phase != Phase::Starting {
            return;
        }
        run.phase = Phase::Live;
        let started = Started {
            run: name.to_owned(),
            cmd_epoch: run.cmd_epoch,
            uid: run.uid,
        };
        let current = run.cmd_epoch == self.adopted;
        if current && run.kind == RunKind::Turn {
            self.send_to_adopter(RunnerFrame::Started(started), effects);
        }
    }

    fn run_not_started(&mut self, name: &str, reason: LaunchRefusal, effects: &mut Vec<Effect>) {
        let Some(run) = self.runs.remove(name) else {
            return;
        };
        self.gone.insert(
            name.to_owned(),
            Cleanup {
                confirmed: true,
                forced: false,
            },
        );
        let refused = RunnerFrame::LaunchRefused(LaunchRefused {
            run: name.to_owned(),
            cmd_epoch: run.cmd_epoch,
            reason,
        });
        self.send_to_adopter(refused.clone(), effects);
        if run.cmd_epoch == self.adopted && self.exiting.is_none() {
            self.owe(name, run.cmd_epoch, BTreeMap::new(), refused);
        }
        self.settle_waits(name, None, effects);
    }

    fn process_output(
        &mut self,
        name: &str,
        channel: &str,
        data: Vec<u8>,
        effects: &mut Vec<Effect>,
    ) {
        let adopted = self.adopted;
        let Some(run) = self.runs.get_mut(name) else {
            return;
        };
        if run.cmd_epoch != adopted || !matches!(run.phase, Phase::Live | Phase::Stopping) {
            return;
        }
        let stream = run.outputs.entry(channel.to_owned()).or_default();
        if stream.closed || stream.unread {
            return;
        }
        let mut frames = Vec::new();
        for chunk in data.chunks(MAX_DATA_BYTES) {
            let seq = stream.next_seq;
            stream.next_seq += 1;
            stream.unacked.push_back((seq, Data(chunk.to_vec())));
            run.unacked_bytes += chunk.len() as u64;
            frames.push(Output {
                run: name.to_owned(),
                cmd_epoch: run.cmd_epoch,
                channel: channel.to_owned(),
                seq,
                data: Data(chunk.to_vec()),
            });
        }
        if run.unacked_bytes > MAX_UNACKED_BYTES {
            self.kill(name, effects);
            return;
        }
        for frame in frames {
            self.send_to_adopter(RunnerFrame::Output(frame), effects);
        }
    }

    fn channel_closed(&mut self, name: &str, channel: &str, effects: &mut Vec<Effect>) {
        let adopted = self.adopted;
        let Some(run) = self.runs.get_mut(name) else {
            return;
        };
        if run.cmd_epoch != adopted || !matches!(run.phase, Phase::Live | Phase::Stopping) {
            return;
        }
        let stream = run.outputs.entry(channel.to_owned()).or_default();
        if stream.closed {
            return;
        }
        stream.closed = true;
        if channel.starts_with(MCP_CHANNEL_PREFIX) {
            let freed: u64 = stream
                .unacked
                .drain(..)
                .map(|(_, data)| data.0.len() as u64)
                .sum();
            run.unacked_bytes = run.unacked_bytes.saturating_sub(freed);
        }
        let closed = OutputClosed {
            run: name.to_owned(),
            cmd_epoch: run.cmd_epoch,
            channel: channel.to_owned(),
        };
        self.send_to_adopter(RunnerFrame::OutputClosed(closed), effects);
    }

    fn run_gone(
        &mut self,
        name: &str,
        cleanup: Cleanup,
        workspace_changed: Option<bool>,
        task: Option<(CommandEnd, Vec<u8>, Vec<u8>)>,
        effects: &mut Vec<Effect>,
    ) {
        let Some(run) = self.runs.remove(name) else {
            return;
        };
        self.gone.insert(name.to_owned(), cleanup);
        if !cleanup.confirmed && matches!(self.pool, UidPool::Isolated { .. }) {
            self.quarantined.insert(run.uid);
        }
        let killed_by_adopt = self
            .pending_adopt
            .as_ref()
            .is_some_and(|pending| pending.waiting.contains(name));
        if !killed_by_adopt && run.cmd_epoch == self.adopted && self.exiting.is_none() {
            let frame = match task {
                Some((end, stdout, stderr)) => RunnerFrame::TaskEnded(TaskEnded {
                    run: name.to_owned(),
                    cmd_epoch: run.cmd_epoch,
                    end,
                    stdout: Data(tail(stdout)),
                    stderr: Data(tail(stderr)),
                    cleanup,
                }),
                None => RunnerFrame::Exited(Exited {
                    run: name.to_owned(),
                    cmd_epoch: run.cmd_epoch,
                    cleanup,
                    workspace_changed: workspace_changed.unwrap_or(false),
                }),
            };
            self.send_to_adopter(frame.clone(), effects);
            self.owe(name, run.cmd_epoch, run.outputs, frame);
        }
        self.settle_waits(
            name,
            Some(Killed {
                run: name.to_owned(),
                cmd_epoch: run.cmd_epoch,
                cleanup,
            }),
            effects,
        );
    }

    fn settle_waits(&mut self, name: &str, killed: Option<Killed>, effects: &mut Vec<Effect>) {
        if let Some(pending) = self.pending_adopt.as_mut() {
            if pending.waiting.remove(name) {
                pending.killed.extend(killed);
            }
        }
        self.finish_adopt(effects);
        if let Some(code) = self.exiting {
            if self.runs.is_empty() {
                effects.push(Effect::Exit(code));
            }
        }
    }

    fn live_run_of_uid(&self, uid: u32, kinds: &[RunKind]) -> Option<(&String, &Run)> {
        if matches!(self.pool, UidPool::Shared(_)) {
            return self.runs.iter().find(|(_, run)| {
                kinds.contains(&run.kind)
                    && run.phase == Phase::Live
                    && run.cmd_epoch == self.adopted
            });
        }
        self.runs.iter().find(|(_, run)| {
            run.uid == uid
                && kinds.contains(&run.kind)
                && run.phase == Phase::Live
                && run.cmd_epoch == self.adopted
        })
    }

    fn mcp_connected(
        &mut self,
        ticket: Ticket,
        uid: u32,
        server: String,
        effects: &mut Vec<Effect>,
    ) {
        let Some(name) = self
            .live_run_of_uid(uid, &[RunKind::Turn])
            .filter(|_| self.leader_reachable())
            .map(|(name, _)| name.clone())
        else {
            effects.push(Effect::AnswerMcp {
                ticket,
                bound: None,
            });
            return;
        };
        let Some(run) = self.runs.get_mut(&name) else {
            return;
        };
        let channel = format!("{MCP_CHANNEL_PREFIX}{}", run.mcp_next);
        run.mcp_next += 1;
        let opened = McpOpened {
            run: name.clone(),
            cmd_epoch: run.cmd_epoch,
            channel: channel.clone(),
            server,
        };
        self.send_to_adopter(RunnerFrame::McpOpened(opened), effects);
        effects.push(Effect::AnswerMcp {
            ticket,
            bound: Some((name, channel)),
        });
    }

    fn request_id(&mut self, kind: &str) -> String {
        self.next_request += 1;
        format!("{kind}-{}", self.next_request)
    }

    fn leader_reachable(&self) -> bool {
        self.current.is_some() && self.current == self.adopter
    }

    fn helper_asked(
        &mut self,
        ticket: Ticket,
        uid: u32,
        provider: EgressProvider,
        effects: &mut Vec<Effect>,
    ) {
        let refusal = |refused| Effect::AnswerHelper {
            ticket,
            answer: HelperAnswer::Refused {
                v: HELPER_V1,
                refused,
            },
        };
        let Some((name, run)) = self.live_run_of_uid(uid, &[RunKind::Turn]) else {
            let any_turn = self
                .runs
                .values()
                .any(|run| run.kind == RunKind::Turn && run.phase == Phase::Live);
            effects.push(refusal(if any_turn {
                HelperRefusal::NotThisTurn
            } else {
                HelperRefusal::NoLiveTurn
            }));
            return;
        };
        let Some(execution) = run.execution.clone() else {
            effects.push(refusal(HelperRefusal::NoLiveTurn));
            return;
        };
        if !self.leader_reachable() {
            effects.push(refusal(HelperRefusal::LeaderUnreachable));
            return;
        }
        let conversation = run.conversation.clone();
        let run_epoch = run.cmd_epoch;
        let _ = name;
        let request = self.request_id("mint");
        self.mints.insert(request.clone(), ticket);
        let mint = MintRequest {
            request,
            conversation_id: conversation,
            execution_id: execution,
            run_epoch,
            epoch: self.adopted,
            store_incarnation: self.boot.store_incarnation.clone(),
            provider,
        };
        self.send_to_adopter(RunnerFrame::TurnTokenMint(mint), effects);
    }

    fn git_asked(&mut self, ticket: Ticket, uid: u32, host: String, effects: &mut Vec<Effect>) {
        let run = if uid == ROOT_UID && matches!(self.pool, UidPool::Isolated { .. }) {
            Some(None)
        } else {
            self.live_run_of_uid(uid, &[RunKind::Turn, RunKind::Task])
                .map(|(name, _)| Some(name.clone()))
        };
        let (Some(run), true) = (run, self.leader_reachable()) else {
            effects.push(Effect::AnswerGit {
                ticket,
                answer: GitAnswer::Refused,
            });
            return;
        };
        let request = self.request_id("git");
        self.gits.insert(request.clone(), ticket);
        let mint = GitCredentialMint {
            request,
            run,
            cmd_epoch: self.adopted,
            conversation: self.boot.conversation().to_owned(),
            host,
        };
        self.send_to_adopter(RunnerFrame::GitCredentialMint(mint), effects);
    }

    fn egress_asked(
        &mut self,
        ticket: Ticket,
        uid: u32,
        host: String,
        port: u16,
        effects: &mut Vec<Effect>,
    ) {
        let Some((name, run)) = self.live_run_of_uid(uid, &[RunKind::Turn, RunKind::Task]) else {
            effects.push(Effect::AnswerEgress {
                ticket,
                allowed: false,
            });
            return;
        };
        let (name, cmd_epoch) = (name.clone(), run.cmd_epoch);
        let revision = self.egress.as_ref().map_or(0, |policy| policy.revision);
        let allowed = self
            .egress
            .as_ref()
            .is_some_and(|policy| allows(policy, &host, port));
        effects.push(Effect::AnswerEgress { ticket, allowed });
        if allowed {
            self.egress_attempts.insert(
                ticket,
                EgressAttempt {
                    run: name,
                    cmd_epoch,
                    host,
                    port,
                    revision,
                },
            );
        } else {
            let report = EgressConnection {
                run: name,
                cmd_epoch,
                host,
                port,
                allowed: false,
                policy_revision: revision,
                bytes_up: 0,
                bytes_down: 0,
            };
            self.send_or_keep(RunnerFrame::EgressConnection(report), effects);
        }
    }

    fn egress_closed(
        &mut self,
        ticket: Ticket,
        bytes_up: u64,
        bytes_down: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(attempt) = self.egress_attempts.remove(&ticket) else {
            return;
        };
        let report = EgressConnection {
            run: attempt.run,
            cmd_epoch: attempt.cmd_epoch,
            host: attempt.host,
            port: attempt.port,
            allowed: true,
            policy_revision: attempt.revision,
            bytes_up,
            bytes_down,
        };
        self.send_or_keep(RunnerFrame::EgressConnection(report), effects);
    }

    fn snapshot_finished(
        &mut self,
        request: SnapshotRequest,
        outcome: Result<SnapshotTaken, SnapshotFailure>,
        effects: &mut Vec<Effect>,
    ) {
        if self.snapshotting.as_ref() != Some(&request) {
            return;
        }
        self.snapshotting = None;
        if let SnapshotRequest::Leader { request, cmd_epoch } = request {
            let frame = match outcome {
                Ok(taken) => RunnerFrame::Snapshotted(Snapshotted {
                    request,
                    cmd_epoch,
                    bytes: taken.bytes,
                    sha256: taken.sha256,
                    head: taken.head,
                }),
                Err(reason) => RunnerFrame::SnapshotFailed(SnapshotFailed {
                    request,
                    cmd_epoch,
                    reason,
                }),
            };
            self.send_or_keep(frame, effects);
        }
    }

    fn terminating(&mut self, effects: &mut Vec<Effect>) {
        if self.draining {
            return;
        }
        self.draining = true;
        self.send_to_adopter(RunnerFrame::Draining(Draining {}), effects);
        self.exit_after_runs(0, effects);
    }

    fn tick(&mut self, now_ms: u64, effects: &mut Vec<Effect>) {
        if let Some(current) = self.current {
            if now_ms.saturating_sub(self.last_heard_ms) >= SILENCE_MS {
                effects.push(Effect::Close(current));
                self.lose_connection(now_ms, effects);
            } else if now_ms.saturating_sub(self.last_sent_ms) >= KEEPALIVE_MS {
                effects.push(Effect::Send(current, RunnerFrame::Keepalive(Keepalive {})));
            }
        }
        if let Some(since) = self.disconnected_since_ms {
            if now_ms.saturating_sub(since) >= GRACE_MS {
                let names: Vec<String> = self.runs.keys().cloned().collect();
                for name in names {
                    self.kill(&name, effects);
                }
            }
        }
        if self.exiting.is_none() {
            for uid in &self.quarantined {
                if self.sweeping.insert(*uid) {
                    effects.push(Effect::Sweep { uid: *uid });
                }
            }
        }
        if self.idle_report_ms > 0
            && now_ms.saturating_sub(self.last_activity_ms) >= self.idle_report_ms
        {
            self.last_activity_ms = now_ms;
            self.send_to_adopter(RunnerFrame::Activity(self.activity()), effects);
        }
    }

    pub fn quarantined(&self) -> &BTreeSet<u32> {
        &self.quarantined
    }

    pub fn sweeping(&self) -> &BTreeSet<u32> {
        &self.sweeping
    }

    fn quiet(&self) -> bool {
        self.runs.is_empty() && self.snapshotting.is_none() && self.quarantined.is_empty()
    }

    pub fn activity(&self) -> Activity {
        let count = |kind| self.runs.values().filter(|run| run.kind == kind).count() as u32;
        Activity {
            runs: count(RunKind::Turn),
            tasks: count(RunKind::Task),
            disk_bytes: self.disk_bytes,
        }
    }
}

fn tail(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.len() > MAX_DATA_BYTES {
        bytes.drain(..bytes.len() - MAX_DATA_BYTES);
    }
    bytes
}

impl Run {
    fn new(kind: RunKind, cmd_epoch: u64, uid: u32, conversation: String) -> Self {
        Self {
            kind,
            cmd_epoch,
            uid,
            phase: Phase::Starting,
            conversation,
            execution: None,
            outputs: BTreeMap::new(),
            inputs: BTreeMap::new(),
            unacked_bytes: 0,
            mcp_next: 0,
        }
    }
}
