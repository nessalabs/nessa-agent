use std::collections::{BTreeMap, BTreeSet, VecDeque};

use nessa_protocol::sandbox_runner::{
    Ack, Cleanup, Data, EgressConnection, HelloRun, Input, InputClosed, Killed, LaunchRefusal,
    LeaderFrame, McpOpened, RunBound, RunnerFrame, Stop, TaskEnded, ACP_CHANNEL, MAX_DATA_BYTES,
    MCP_CHANNEL_PREFIX,
};

use super::InstanceKey;

pub const MAX_UNACKED_INPUT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_KEPT_REPORTS: usize = 256;
pub const MAX_ABANDONED: usize = 64;
pub const MAX_MCP_CHANNELS: usize = 16;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Refreshing {
    execution: String,
    asked_on: Option<u64>,
}

fn ask_refresh(run: &str, entry: &mut Entry, adopted: Option<u64>, effects: &mut Vec<Effect>) {
    let (Some(owed), Some(connection)) = (entry.refreshing.as_mut(), adopted) else {
        return;
    };
    if owed.asked_on == Some(connection) {
        return;
    }
    owed.asked_on = Some(connection);
    effects.push(Effect::Refresh {
        run: run.to_owned(),
        execution: owed.execution.clone(),
        key: entry.key.clone(),
        connection,
    });
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    Turn,
    Task,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Lost {
    Unreachable,
    NotHeld,
    Killed(Cleanup),
    Superseded,
    OutputGap,
    NotSent,
    Unanswered,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ended {
    NeverLaunched,
    Exited {
        cleanup: Cleanup,
        workspace_changed: bool,
    },
    Refused(LaunchRefusal),
    Task(Box<TaskEnded>),
    Lost(Lost),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Phase {
    Unlaunched,
    Queued,
    Launching,
    Live,
    Stopping,
    Ended(Ended),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StopAsk {
    pub grace_ms: u64,
    pub kill_ms: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Outputs {
    next: u64,
    read: u64,
    closed: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Inputs {
    next: u64,
    unacked: VecDeque<(u64, Vec<u8>)>,
    bytes: u64,
    closed: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Stream {
    output: Outputs,
    input: Inputs,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    kind: EntryKind,
    key: InstanceKey,
    cmd_epoch: u64,
    phase: Phase,
    started: bool,
    stop: Option<StopAsk>,
    stop_by_ms: Option<u64>,
    launch: Option<LeaderFrame>,
    execution: Option<String>,
    bind_owed: bool,
    revoking: BTreeMap<String, bool>,
    refreshing: Option<Refreshing>,
    queued_since_ms: Option<u64>,
    let_go: bool,
    output: Outputs,
    input: Inputs,
    channels: BTreeMap<String, Stream>,
    reports: Vec<EgressConnection>,
}

impl Entry {
    pub fn kind(&self) -> EntryKind {
        self.kind
    }

    pub fn key(&self) -> &InstanceKey {
        &self.key
    }

    pub fn cmd_epoch(&self) -> u64 {
        self.cmd_epoch
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn ended(&self) -> Option<&Ended> {
        match &self.phase {
            Phase::Ended(ended) => Some(ended),
            _ => None,
        }
    }

    pub fn unacked_input_bytes(&self) -> u64 {
        self.input.bytes
    }

    pub fn channels(&self) -> impl Iterator<Item = &str> {
        self.channels.keys().map(String::as_str)
    }

    fn input(&self, channel: &str) -> Option<&Inputs> {
        if channel == ACP_CHANNEL {
            Some(&self.input)
        } else {
            self.channels.get(channel).map(|stream| &stream.input)
        }
    }

    fn input_mut(&mut self, channel: &str) -> Option<&mut Inputs> {
        if channel == ACP_CHANNEL {
            Some(&mut self.input)
        } else {
            self.channels
                .get_mut(channel)
                .map(|stream| &mut stream.input)
        }
    }

    fn output_mut(&mut self, channel: &str) -> Option<&mut Outputs> {
        if channel == ACP_CHANNEL {
            (self.kind == EntryKind::Turn).then_some(&mut self.output)
        } else {
            self.channels
                .get_mut(channel)
                .map(|stream| &mut stream.output)
        }
    }

    pub fn let_go(&self) -> bool {
        self.let_go
    }

    pub fn execution(&self) -> Option<&str> {
        self.execution.as_deref()
    }

    fn launched(&self) -> bool {
        matches!(self.phase, Phase::Launching | Phase::Live | Phase::Stopping)
    }

    fn serves_channels(&self) -> bool {
        self.started && matches!(self.phase, Phase::Live | Phase::Stopping)
    }

    fn takes_input(&self) -> bool {
        self.serves_channels() && self.revoking.is_empty() && self.refreshing.is_none()
    }

    fn sends(&self, channel: &str) -> bool {
        if channel == ACP_CHANNEL {
            self.takes_input()
        } else {
            self.serves_channels()
        }
    }

    pub fn revoking(&self) -> impl Iterator<Item = &str> {
        self.revoking.keys().map(String::as_str)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Link {
    connection: u64,
    key: InstanceKey,
    adopted: bool,
    listed: BTreeSet<(String, u64)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dropped {
    ForeignLink,
    UnknownRun,
    OtherEpoch,
    OtherKey,
    AfterEnd,
    Channel,
    Repeat,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    Send(u64, LeaderFrame),
    Opened {
        run: String,
        channel: String,
        server: String,
    },
    Deliver {
        run: String,
        channel: String,
        seq: u64,
        data: Vec<u8>,
    },
    EndOfOutput {
        run: String,
        channel: String,
    },
    Ended {
        run: String,
        ended: Ended,
    },
    Forgot {
        run: String,
    },
    Report {
        run: String,
        report: EgressConnection,
    },
    Revoke {
        run: String,
        execution: String,
        cmd_epoch: u64,
    },
    Refresh {
        run: String,
        execution: String,
        key: InstanceKey,
        connection: u64,
    },
    Dropped(Dropped),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refused {
    Exists,
    Unknown,
    NotOpen,
    Full,
    Closed,
    Closing,
    Busy,
    Draining,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunTable {
    lost_after_ms: u64,
    link: Option<Link>,
    unlinked_since_ms: Option<u64>,
    entries: BTreeMap<String, Entry>,
    abandoned: Vec<(InstanceKey, String, u64)>,
    unconfirmed: Vec<(InstanceKey, String)>,
    closing: bool,
    closings: u64,
}

impl RunTable {
    pub fn new(lost_after_ms: u64) -> Self {
        Self {
            lost_after_ms,
            link: None,
            unlinked_since_ms: None,
            entries: BTreeMap::new(),
            abandoned: Vec::new(),
            unconfirmed: Vec::new(),
            closing: false,
            closings: 0,
        }
    }

    pub fn closing(&self) -> bool {
        self.closing
    }

    pub fn closings(&self) -> u64 {
        self.closings
    }

    pub fn close(&mut self) -> Result<(), Refused> {
        if self.closing {
            return Err(Refused::Closing);
        }
        let open = self
            .entries
            .values()
            .filter(|entry| entry.ended().is_none());
        let mut draining = false;
        for entry in open {
            if !entry.let_go {
                return Err(Refused::Busy);
            }
            draining = true;
        }
        if draining {
            return Err(Refused::Draining);
        }
        self.closing = true;
        self.closings += 1;
        Ok(())
    }

    pub fn reopen(&mut self) {
        self.closing = false;
    }

    pub fn needs_record(&self) -> bool {
        !self.abandoned.is_empty()
            || !self.unconfirmed.is_empty()
            || self
                .entries
                .values()
                .any(|entry| entry.phase == Phase::Queued)
    }

    pub fn launch_queued(&mut self, awake: &InstanceKey, effects: &mut Vec<Effect>) {
        if self.adopted_key() == Some(awake) {
            self.send_queued(effects);
        }
    }

    pub fn owed_only_to(&mut self, live: Option<&InstanceKey>) {
        self.abandoned.retain(|(owner, _, _)| Some(owner) == live);
        self.unconfirmed.retain(|(owner, _)| Some(owner) == live);
    }

    pub fn unused(&self) -> bool {
        self.entries.is_empty()
            && self.link.is_none()
            && self.abandoned.is_empty()
            && self.unconfirmed.is_empty()
            && !self.closing
    }

    pub fn entry(&self, run: &str) -> Option<&Entry> {
        self.entries.get(run)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&String, &Entry)> {
        self.entries.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn busy(&self) -> bool {
        self.entries.values().any(|entry| entry.ended().is_none())
    }

    pub fn adopted_key(&self) -> Option<&InstanceKey> {
        self.link
            .as_ref()
            .filter(|link| link.adopted)
            .map(|link| &link.key)
    }

    pub fn open(
        &mut self,
        run: &str,
        kind: EntryKind,
        key: InstanceKey,
        cmd_epoch: u64,
    ) -> Result<(), Refused> {
        if self.closing {
            return Err(Refused::Closing);
        }
        if self.entries.contains_key(run) {
            return Err(Refused::Exists);
        }
        self.entries.insert(
            run.to_owned(),
            Entry {
                kind,
                key,
                cmd_epoch,
                phase: Phase::Unlaunched,
                started: false,
                stop: None,
                stop_by_ms: None,
                launch: None,
                execution: None,
                bind_owed: false,
                revoking: BTreeMap::new(),
                refreshing: None,
                queued_since_ms: None,
                let_go: false,
                output: Outputs::default(),
                input: Inputs::default(),
                channels: BTreeMap::new(),
                reports: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn let_go(&mut self, run: &str, now_ms: u64, effects: &mut Vec<Effect>) {
        let Some(entry) = self.entries.get(run) else {
            return;
        };
        if entry.ended().is_some() {
            self.entries.remove(run);
            effects.push(Effect::Forgot {
                run: run.to_owned(),
            });
            return;
        }
        if let Some(entry) = self.entries.get_mut(run) {
            entry.let_go = true;
        }
        self.stop(
            run,
            StopAsk {
                grace_ms: 0,
                kill_ms: 0,
            },
            now_ms,
            effects,
        );
    }

    fn connection(&self) -> u64 {
        self.link.as_ref().map_or(0, |link| link.connection)
    }

    fn adopted_on(&self, key: &InstanceKey) -> Option<u64> {
        self.link
            .as_ref()
            .filter(|link| link.adopted && link.key == *key)
            .map(|link| link.connection)
    }

    fn sendable(&self, entry: &Entry) -> bool {
        self.link
            .as_ref()
            .is_some_and(|link| link.adopted && link.key == entry.key)
    }

    pub fn launch(
        &mut self,
        run: &str,
        frame: LeaderFrame,
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) -> Result<(), Refused> {
        let to = self.connection();
        let entry = self.entries.get(run).ok_or(Refused::Unknown)?;
        if entry.phase != Phase::Unlaunched {
            return Err(Refused::NotOpen);
        }
        let sendable = self.sendable(entry);
        let foreign = self.link.as_ref().is_some_and(|link| link.key != entry.key);
        if foreign {
            self.end(run, Ended::Lost(Lost::Superseded), effects);
            return Ok(());
        }
        let adopted = self.adopted_on(&entry.key);
        if let Some(entry) = self.entries.get_mut(run) {
            if entry.kind == EntryKind::Task {
                entry.phase = Phase::Queued;
                entry.queued_since_ms.get_or_insert(now_ms);
                entry.refreshing = Some(Refreshing {
                    execution: run.to_owned(),
                    asked_on: None,
                });
                ask_refresh(run, entry, adopted, effects);
            } else if sendable {
                entry.phase = Phase::Launching;
                effects.push(Effect::Send(to, frame.clone()));
                entry.bind_owed = false;
                if let Some(bound) = bound_frame(run, entry) {
                    effects.push(Effect::Send(to, bound));
                }
            } else {
                entry.phase = Phase::Queued;
                entry.queued_since_ms.get_or_insert(now_ms);
            }
            entry.launch = Some(frame);
        }
        Ok(())
    }

    pub fn bind(
        &mut self,
        run: &str,
        execution: &str,
        effects: &mut Vec<Effect>,
    ) -> Result<(), Refused> {
        let to = self.connection();
        let entry = self.entries.get(run).ok_or(Refused::Unknown)?;
        if entry.kind != EntryKind::Turn {
            return Err(Refused::NotOpen);
        }
        if entry.ended().is_some() {
            return Err(Refused::Closed);
        }
        if entry.execution.as_deref() == Some(execution) {
            return Ok(());
        }
        let sendable = self.sendable(entry) && entry.launched();
        let adopted = self.adopted_on(&entry.key);
        let entry = self.entries.get_mut(run).ok_or(Refused::Unknown)?;
        if let Some(before) = entry.execution.replace(execution.to_owned()) {
            entry.revoking.remove(execution);
            entry.revoking.insert(before.clone(), true);
            effects.push(Effect::Revoke {
                run: run.to_owned(),
                execution: before,
                cmd_epoch: entry.cmd_epoch,
            });
        }
        entry.refreshing = Some(Refreshing {
            execution: execution.to_owned(),
            asked_on: None,
        });
        ask_refresh(run, entry, adopted, effects);
        entry.bind_owed = false;
        if let Some(frame) = bound_frame(run, entry).filter(|_| sendable) {
            effects.push(Effect::Send(to, frame));
        }
        Ok(())
    }

    pub fn refreshed(
        &mut self,
        run: &str,
        execution: &str,
        connection: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(entry) = self.entries.get(run) else {
            return;
        };
        let owed = Refreshing {
            execution: execution.to_owned(),
            asked_on: Some(connection),
        };
        if entry.refreshing.as_ref() != Some(&owed)
            || self.adopted_on(&entry.key) != Some(connection)
        {
            return;
        }
        let queued = entry.phase == Phase::Queued;
        if let Some(entry) = self.entries.get_mut(run) {
            entry.refreshing = None;
        }
        if queued {
            self.send_queued(effects);
        } else {
            self.flush_input(run, effects);
        }
    }

    pub fn refresh_failed(&mut self, run: &str, execution: &str, connection: u64) {
        if let Some(owed) = self
            .entries
            .get_mut(run)
            .and_then(|entry| entry.refreshing.as_mut())
        {
            if owed.execution == execution && owed.asked_on == Some(connection) {
                owed.asked_on = None;
            }
        }
    }

    pub fn revoked(&mut self, run: &str, execution: &str, effects: &mut Vec<Effect>) {
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        if entry.revoking.remove(execution).is_none() || !entry.revoking.is_empty() {
            return;
        }
        if self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry))
        {
            self.flush_input(run, effects);
        }
    }

    pub fn revoke_failed(&mut self, run: &str, execution: &str) {
        if let Some(asked) = self
            .entries
            .get_mut(run)
            .and_then(|entry| entry.revoking.get_mut(execution))
        {
            *asked = false;
        }
    }

    fn flush_input(&self, run: &str, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let Some(entry) = self.entries.get(run) else {
            return;
        };
        if !entry.takes_input() {
            return;
        }
        for (seq, data) in &entry.input.unacked {
            effects.push(Effect::Send(
                to,
                input_frame(run, entry.cmd_epoch, ACP_CHANNEL, *seq, data),
            ));
        }
        if entry.input.closed {
            effects.push(Effect::Send(
                to,
                input_closed_frame(run, entry.cmd_epoch, ACP_CHANNEL),
            ));
        }
    }

    pub fn bind_not_sent(&mut self, run: &str) {
        if let Some(entry) = self.entries.get_mut(run) {
            entry.bind_owed = entry.execution.is_some() && entry.ended().is_none();
        }
    }

    pub fn not_sent(&mut self, run: &str, now_ms: u64) {
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        if entry.phase == Phase::Launching && !entry.started {
            entry.phase = Phase::Queued;
            entry.queued_since_ms.get_or_insert(now_ms);
        }
    }

    fn send_queued(&mut self, effects: &mut Vec<Effect>) {
        let Some(key) = self.adopted_key().cloned() else {
            return;
        };
        let to = self.connection();
        for (run, entry) in &mut self.entries {
            if entry.key == key && entry.phase == Phase::Queued {
                if entry.kind == EntryKind::Task && entry.refreshing.is_some() {
                    ask_refresh(run, entry, Some(to), effects);
                    continue;
                }
                if let Some(frame) = entry.launch.clone() {
                    entry.phase = Phase::Launching;
                    effects.push(Effect::Send(to, frame));
                    entry.bind_owed = false;
                    if let Some(frame) = bound_frame(run, entry) {
                        effects.push(Effect::Send(to, frame));
                    }
                }
            }
        }
    }

    pub fn write(
        &mut self,
        run: &str,
        channel: &str,
        data: &[u8],
        effects: &mut Vec<Effect>,
    ) -> Result<(), Refused> {
        let to = self.connection();
        let sendable = {
            let entry = self.entries.get(run).ok_or(Refused::Unknown)?;
            if entry.ended().is_some() || entry.phase == Phase::Unlaunched {
                return Err(Refused::Closed);
            }
            let input = entry.input(channel).ok_or(Refused::Closed)?;
            if input.closed {
                return Err(Refused::Closed);
            }
            if input.bytes.saturating_add(data.len() as u64) > MAX_UNACKED_INPUT_BYTES {
                return Err(Refused::Full);
            }
            self.sendable(entry) && entry.sends(channel)
        };
        let entry = self.entries.get_mut(run).ok_or(Refused::Unknown)?;
        let cmd_epoch = entry.cmd_epoch;
        let input = entry.input_mut(channel).ok_or(Refused::Closed)?;
        for chunk in data.chunks(MAX_DATA_BYTES) {
            let seq = input.next;
            input.next += 1;
            input.unacked.push_back((seq, chunk.to_vec()));
            input.bytes += chunk.len() as u64;
            if sendable {
                effects.push(Effect::Send(
                    to,
                    input_frame(run, cmd_epoch, channel, seq, chunk),
                ));
            }
        }
        Ok(())
    }

    pub fn close_input(&mut self, run: &str, effects: &mut Vec<Effect>) -> Result<(), Refused> {
        let to = self.connection();
        let sendable = {
            let entry = self.entries.get(run).ok_or(Refused::Unknown)?;
            if entry.input.closed {
                return Ok(());
            }
            self.sendable(entry) && entry.takes_input()
        };
        let entry = self.entries.get_mut(run).ok_or(Refused::Unknown)?;
        entry.input.closed = true;
        if sendable {
            effects.push(Effect::Send(
                to,
                input_closed_frame(run, entry.cmd_epoch, ACP_CHANNEL),
            ));
        }
        Ok(())
    }

    pub fn close_channel(&mut self, run: &str, channel: &str, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let sendable = self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry) && entry.serves_channels());
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        let cmd_epoch = entry.cmd_epoch;
        let Some(stream) = entry.channels.get_mut(channel) else {
            return;
        };
        if stream.input.closed {
            return;
        }
        stream.input.closed = true;
        stream.input.unacked.clear();
        stream.input.bytes = 0;
        if !stream.output.closed {
            stream.output.closed = true;
            effects.push(Effect::EndOfOutput {
                run: run.to_owned(),
                channel: channel.to_owned(),
            });
        }
        if sendable {
            effects.push(Effect::Send(
                to,
                input_closed_frame(run, cmd_epoch, channel),
            ));
        }
    }

    pub fn read(&mut self, run: &str, channel: &str, seq: u64, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let sendable = self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry));
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        let live = entry.ended().is_none();
        let cmd_epoch = entry.cmd_epoch;
        let Some(output) = entry.output_mut(channel) else {
            return;
        };
        if seq >= output.next || seq < output.read {
            return;
        }
        output.read = seq + 1;
        if sendable && live {
            effects.push(Effect::Send(to, ack_frame(run, cmd_epoch, channel, seq)));
        }
    }

    pub fn stop(&mut self, run: &str, ask: StopAsk, now_ms: u64, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let lost_after_ms = self.lost_after_ms;
        let Some(entry) = self.entries.get(run) else {
            return;
        };
        let stricter = match (&entry.phase, entry.stop) {
            (Phase::Launching | Phase::Live, _) => true,
            (Phase::Stopping, Some(asked)) => {
                ask.grace_ms < asked.grace_ms || ask.kill_ms < asked.kill_ms
            }
            (Phase::Unlaunched | Phase::Queued, _) => {
                self.end(run, Ended::NeverLaunched, effects);
                return;
            }
            _ => false,
        };
        if !stricter {
            return;
        }
        let sendable = self.sendable(entry);
        if let Some(entry) = self.entries.get_mut(run) {
            let ask = match entry.stop {
                Some(asked) => StopAsk {
                    grace_ms: ask.grace_ms.min(asked.grace_ms),
                    kill_ms: ask.kill_ms.min(asked.kill_ms),
                },
                None => ask,
            };
            let by = now_ms
                .saturating_add(ask.grace_ms)
                .saturating_add(ask.kill_ms)
                .saturating_add(lost_after_ms);
            entry.phase = Phase::Stopping;
            entry.stop = Some(ask);
            entry.stop_by_ms = Some(entry.stop_by_ms.map_or(by, |earlier| earlier.min(by)));
            if sendable {
                effects.push(Effect::Send(to, stop_frame(run, entry.cmd_epoch, ask)));
            }
        }
    }

    pub fn hello(
        &mut self,
        connection: u64,
        key: &InstanceKey,
        runs: &[HelloRun],
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) {
        self.unlinked_since_ms.get_or_insert(now_ms);
        self.link = Some(Link {
            connection,
            key: key.clone(),
            adopted: false,
            listed: runs
                .iter()
                .map(|run| (run.run.clone(), run.cmd_epoch))
                .collect(),
        });
        let foreign: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.key != *key && entry.ended().is_none())
            .map(|(run, _)| run.clone())
            .collect();
        for run in foreign {
            self.end(&run, Ended::Lost(Lost::Superseded), effects);
        }
    }

    pub fn adopted(&mut self, connection: u64, killed: &[Killed], effects: &mut Vec<Effect>) {
        let to = self.connection();
        let Some(link) = self
            .link
            .as_mut()
            .filter(|link| link.connection == connection)
        else {
            effects.push(Effect::Dropped(Dropped::ForeignLink));
            return;
        };
        if link.adopted {
            effects.push(Effect::Dropped(Dropped::Repeat));
            return;
        }
        link.adopted = true;
        let key = link.key.clone();
        let listed = link.listed.clone();
        self.unlinked_since_ms = None;
        let runs: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.key == key && entry.launched())
            .map(|(run, _)| run.clone())
            .collect();
        let foreign: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.key != key && entry.ended().is_none())
            .map(|(run, _)| run.clone())
            .collect();
        for run in foreign {
            self.end(&run, Ended::Lost(Lost::Superseded), effects);
        }
        self.send_queued(effects);
        for run in runs {
            let Some(entry) = self.entries.get(&run) else {
                continue;
            };
            let epoch = entry.cmd_epoch;
            if let Some(gone) = killed
                .iter()
                .find(|gone| gone.run == run && gone.cmd_epoch == epoch)
            {
                self.end(&run, Ended::Lost(Lost::Killed(gone.cleanup)), effects);
                continue;
            }
            if !listed.contains(&(run.clone(), epoch)) {
                self.end(&run, Ended::Lost(Lost::NotHeld), effects);
                continue;
            }
            if let Some(entry) = self.entries.get_mut(&run) {
                entry.bind_owed = false;
                if let Some(execution) = entry.execution.clone() {
                    entry.refreshing = Some(Refreshing {
                        execution,
                        asked_on: None,
                    });
                    ask_refresh(&run, entry, Some(connection), effects);
                }
            }
            self.resend(&run, effects);
        }
        for gone in killed {
            self.settle_abandoned(&key, &gone.run, gone.cmd_epoch, gone.cleanup);
        }
        self.abandoned
            .retain(|(owner, run, epoch)| *owner != key || listed.contains(&(run.clone(), *epoch)));
        for (owner, run, epoch) in &self.abandoned {
            if *owner == key {
                effects.push(Effect::Send(
                    to,
                    stop_frame(
                        run,
                        *epoch,
                        StopAsk {
                            grace_ms: 0,
                            kill_ms: 0,
                        },
                    ),
                ));
            }
        }
    }

    fn settle_abandoned(&mut self, key: &InstanceKey, run: &str, epoch: u64, cleanup: Cleanup) {
        let owed = self.abandoned.len();
        self.abandoned
            .retain(|(owner, owed, at)| !(owner == key && owed == run && *at == epoch));
        if self.abandoned.len() == owed {
            return;
        }
        if cleanup.confirmed {
            if let Some(link) = self.link.as_mut().filter(|link| link.key == *key) {
                link.listed.remove(&(run.to_owned(), epoch));
            }
        } else {
            self.unconfirmed.push((key.clone(), run.to_owned()));
        }
    }

    fn resend(&mut self, run: &str, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        if let Some(frame) = bound_frame(run, entry) {
            effects.push(Effect::Send(to, frame));
        }
        if let Some(ask) = entry.stop {
            effects.push(Effect::Send(to, stop_frame(run, entry.cmd_epoch, ask)));
        }
        self.flush_input(run, effects);
        let Some(entry) = self.entries.get(run) else {
            return;
        };
        if entry.output.read > 0 {
            effects.push(Effect::Send(
                to,
                ack_frame(run, entry.cmd_epoch, ACP_CHANNEL, entry.output.read - 1),
            ));
        }
        if !entry.serves_channels() {
            return;
        }
        for (channel, stream) in &entry.channels {
            for (seq, data) in &stream.input.unacked {
                effects.push(Effect::Send(
                    to,
                    input_frame(run, entry.cmd_epoch, channel, *seq, data),
                ));
            }
            if stream.input.closed {
                effects.push(Effect::Send(
                    to,
                    input_closed_frame(run, entry.cmd_epoch, channel),
                ));
            }
            if stream.output.read > 0 {
                effects.push(Effect::Send(
                    to,
                    ack_frame(run, entry.cmd_epoch, channel, stream.output.read - 1),
                ));
            }
        }
    }

    pub fn closed(&mut self, connection: u64, now_ms: u64) {
        if self
            .link
            .as_ref()
            .is_some_and(|link| link.connection == connection)
        {
            self.link = None;
            self.unlinked_since_ms.get_or_insert(now_ms);
        }
    }

    pub fn tick(&mut self, now_ms: u64, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let adopted = self.adopted_key().cloned();
        for (run, entry) in &mut self.entries {
            for (execution, asked) in &mut entry.revoking {
                if !*asked {
                    *asked = true;
                    effects.push(Effect::Revoke {
                        run: run.clone(),
                        execution: execution.clone(),
                        cmd_epoch: entry.cmd_epoch,
                    });
                }
            }
            let on = adopted
                .as_ref()
                .filter(|key| **key == entry.key)
                .map(|_| to);
            ask_refresh(run, entry, on, effects);
            if entry.bind_owed && entry.launched() && adopted.as_ref() == Some(&entry.key) {
                entry.bind_owed = false;
                if let Some(frame) = bound_frame(run, entry) {
                    effects.push(Effect::Send(to, frame));
                }
            }
        }
        let unanswered: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                entry.phase == Phase::Stopping && entry.stop_by_ms.is_some_and(|by| now_ms >= by)
            })
            .map(|(run, _)| run.clone())
            .collect();
        for run in unanswered {
            self.end(&run, Ended::Lost(Lost::Unanswered), effects);
        }
        let lost_after_ms = self.lost_after_ms;
        let waited: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                entry.phase == Phase::Queued
                    && entry
                        .queued_since_ms
                        .is_some_and(|since| now_ms.saturating_sub(since) >= lost_after_ms)
            })
            .map(|(run, _)| run.clone())
            .collect();
        for run in waited {
            self.end(&run, Ended::Lost(Lost::NotSent), effects);
        }
        let Some(since) = self.unlinked_since_ms else {
            return;
        };
        if now_ms.saturating_sub(since) < self.lost_after_ms {
            return;
        }
        let open: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.ended().is_none())
            .map(|(run, _)| run.clone())
            .collect();
        for run in open {
            let lost = match self.entries.get(&run).map(|entry| &entry.phase) {
                Some(Phase::Queued) => Lost::NotSent,
                _ => Lost::Unreachable,
            };
            self.end(&run, Ended::Lost(lost), effects);
        }
    }

    pub fn holds(&self, key: &InstanceKey, run: &str) -> Option<bool> {
        if self.entries.contains_key(run)
            || self
                .abandoned
                .iter()
                .any(|(owner, owed, _)| owner == key && owed == run)
            || self
                .unconfirmed
                .iter()
                .any(|(owner, unsure)| owner == key && unsure == run)
        {
            return None;
        }
        self.link
            .as_ref()
            .filter(|link| link.adopted && link.key == *key)
            .map(|link| link.listed.iter().any(|(listed, _)| listed == run))
    }

    pub fn unlinked_since(&self) -> Option<u64> {
        self.unlinked_since_ms
    }

    pub fn frame(
        &mut self,
        connection: u64,
        key: &InstanceKey,
        frame: &RunnerFrame,
        effects: &mut Vec<Effect>,
    ) {
        if !self
            .link
            .as_ref()
            .is_some_and(|link| link.connection == connection && link.key == *key)
        {
            effects.push(Effect::Dropped(Dropped::ForeignLink));
            return;
        }
        let Some((run, cmd_epoch)) = run_of(frame) else {
            return;
        };
        let word = match frame {
            RunnerFrame::Exited(exited) => Some(exited.cleanup),
            RunnerFrame::TaskEnded(ended) => Some(ended.cleanup),
            _ => None,
        };
        if let Some(cleanup) = word {
            if self
                .entries
                .get(run)
                .is_none_or(|entry| entry.ended().is_some())
            {
                self.settle_abandoned(key, run, cmd_epoch, cleanup);
            }
        }
        let Some(entry) = self.entries.get(run) else {
            effects.push(Effect::Dropped(Dropped::UnknownRun));
            return;
        };
        if entry.key != *key {
            effects.push(Effect::Dropped(Dropped::OtherKey));
            return;
        }
        if entry.cmd_epoch != cmd_epoch {
            effects.push(Effect::Dropped(Dropped::OtherEpoch));
            return;
        }
        if entry.ended().is_some() || entry.phase == Phase::Unlaunched {
            effects.push(Effect::Dropped(Dropped::AfterEnd));
            return;
        }
        let run = run.to_owned();
        match frame {
            RunnerFrame::Started(_) => {
                if !entry.started {
                    self.started(&run, effects);
                } else {
                    effects.push(Effect::Dropped(Dropped::Repeat));
                }
            }
            RunnerFrame::LaunchRefused(refused) => {
                self.end(&run, Ended::Refused(refused.reason), effects);
            }
            RunnerFrame::McpOpened(opened) => self.opened(&run, opened, effects),
            RunnerFrame::Output(output) => self.output(&run, output, effects),
            RunnerFrame::OutputClosed(closed) => {
                let Some(entry) = self.entries.get_mut(&run) else {
                    return;
                };
                let Some(output) = entry.output_mut(&closed.channel) else {
                    effects.push(Effect::Dropped(Dropped::Channel));
                    return;
                };
                if !output.closed {
                    output.closed = true;
                    effects.push(Effect::EndOfOutput {
                        run,
                        channel: closed.channel.clone(),
                    });
                }
                entry.channels.remove(&closed.channel);
            }
            RunnerFrame::Ack(ack) => {
                let Some(input) = self
                    .entries
                    .get_mut(&run)
                    .and_then(|entry| entry.input_mut(&ack.channel))
                else {
                    effects.push(Effect::Dropped(Dropped::Channel));
                    return;
                };
                while input
                    .unacked
                    .front()
                    .is_some_and(|(seq, _)| *seq <= ack.seq)
                {
                    if let Some((_, data)) = input.unacked.pop_front() {
                        input.bytes = input.bytes.saturating_sub(data.len() as u64);
                    }
                }
            }
            RunnerFrame::Exited(exited) => {
                if entry.kind == EntryKind::Turn {
                    self.end(
                        &run,
                        Ended::Exited {
                            cleanup: exited.cleanup,
                            workspace_changed: exited.workspace_changed,
                        },
                        effects,
                    );
                } else {
                    effects.push(Effect::Dropped(Dropped::Channel));
                }
            }
            RunnerFrame::TaskEnded(ended) => {
                if entry.kind == EntryKind::Task {
                    self.end(&run, Ended::Task(Box::new(ended.clone())), effects);
                } else {
                    effects.push(Effect::Dropped(Dropped::Channel));
                }
            }
            RunnerFrame::EgressConnection(report) => {
                if let Some(entry) = self.entries.get_mut(&run) {
                    if entry.reports.contains(report) {
                        effects.push(Effect::Dropped(Dropped::Repeat));
                    } else {
                        if entry.reports.len() >= MAX_KEPT_REPORTS {
                            entry.reports.remove(0);
                        }
                        entry.reports.push(report.clone());
                        effects.push(Effect::Report {
                            run,
                            report: report.clone(),
                        });
                    }
                }
            }
            _ => effects.push(Effect::Dropped(Dropped::Channel)),
        }
    }

    fn started(&mut self, run: &str, effects: &mut Vec<Effect>) {
        let sendable = self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry));
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        entry.started = true;
        entry.launch = None;
        entry.queued_since_ms = None;
        if entry.phase == Phase::Launching {
            entry.phase = Phase::Live;
        }
        if sendable {
            self.flush_input(run, effects);
        }
    }

    fn opened(&mut self, run: &str, opened: &McpOpened, effects: &mut Vec<Effect>) {
        let to = self.connection();
        let sendable = self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry));
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        if entry.channels.contains_key(&opened.channel) {
            effects.push(Effect::Dropped(Dropped::Repeat));
            return;
        }
        let stand_in = opened.channel.starts_with(MCP_CHANNEL_PREFIX);
        let admitted = stand_in
            && entry.kind == EntryKind::Turn
            && entry.serves_channels()
            && entry.channels.len() < MAX_MCP_CHANNELS;
        if !admitted {
            effects.push(Effect::Dropped(Dropped::Channel));
            if sendable && stand_in {
                effects.push(Effect::Send(
                    to,
                    input_closed_frame(run, entry.cmd_epoch, &opened.channel),
                ));
            }
            return;
        }
        entry
            .channels
            .insert(opened.channel.clone(), Stream::default());
        effects.push(Effect::Opened {
            run: run.to_owned(),
            channel: opened.channel.clone(),
            server: opened.server.clone(),
        });
    }

    fn output(
        &mut self,
        run: &str,
        output: &nessa_protocol::sandbox_runner::Output,
        effects: &mut Vec<Effect>,
    ) {
        let to = self.connection();
        let sendable = self
            .entries
            .get(run)
            .is_some_and(|entry| self.sendable(entry));
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        let cmd_epoch = entry.cmd_epoch;
        let channel = output.channel.as_str();
        let agent = channel == ACP_CHANNEL;
        let Some(stream) = entry.output_mut(channel) else {
            effects.push(Effect::Dropped(Dropped::Channel));
            if sendable && channel.starts_with(MCP_CHANNEL_PREFIX) {
                effects.push(Effect::Send(
                    to,
                    input_closed_frame(run, cmd_epoch, channel),
                ));
            }
            return;
        };
        if stream.closed {
            effects.push(Effect::Dropped(Dropped::AfterEnd));
            return;
        }
        if output.seq < stream.next {
            effects.push(Effect::Dropped(Dropped::Repeat));
            if sendable && output.seq < stream.read {
                effects.push(Effect::Send(
                    to,
                    ack_frame(run, cmd_epoch, channel, stream.read - 1),
                ));
            }
            return;
        }
        if output.seq > stream.next {
            if !agent {
                effects.push(Effect::Dropped(Dropped::Channel));
                self.close_channel(run, channel, effects);
                return;
            }
            if sendable {
                let ask = StopAsk {
                    grace_ms: 0,
                    kill_ms: 0,
                };
                effects.push(Effect::Send(to, stop_frame(run, cmd_epoch, ask)));
            }
            self.end(run, Ended::Lost(Lost::OutputGap), effects);
            return;
        }
        stream.next += 1;
        effects.push(Effect::Deliver {
            run: run.to_owned(),
            channel: channel.to_owned(),
            seq: output.seq,
            data: output.data.0.clone(),
        });
    }

    fn end(&mut self, run: &str, ended: Ended, effects: &mut Vec<Effect>) {
        let Some(entry) = self.entries.get_mut(run) else {
            return;
        };
        if entry.ended().is_some() {
            return;
        }
        let abandoned = entry.launched()
            && matches!(
                ended,
                Ended::Lost(
                    Lost::Unreachable
                        | Lost::OutputGap
                        | Lost::NotSent
                        | Lost::Superseded
                        | Lost::Unanswered
                )
            );
        if abandoned {
            if self.abandoned.len() >= MAX_ABANDONED {
                self.abandoned.remove(0);
            }
            self.abandoned
                .push((entry.key.clone(), run.to_owned(), entry.cmd_epoch));
        }
        let unconfirmed = match &ended {
            Ended::Exited { cleanup, .. } | Ended::Lost(Lost::Killed(cleanup)) => {
                !cleanup.confirmed
            }
            Ended::Task(task) => !task.cleanup.confirmed,
            _ => false,
        };
        if unconfirmed {
            self.unconfirmed.push((entry.key.clone(), run.to_owned()));
        }
        entry.phase = Phase::Ended(ended.clone());
        entry.input.unacked.clear();
        entry.input.bytes = 0;
        if !entry.output.closed {
            entry.output.closed = true;
            effects.push(Effect::EndOfOutput {
                run: run.to_owned(),
                channel: ACP_CHANNEL.to_owned(),
            });
        }
        for (channel, stream) in std::mem::take(&mut entry.channels) {
            if !stream.output.closed {
                effects.push(Effect::EndOfOutput {
                    run: run.to_owned(),
                    channel,
                });
            }
        }
        entry.launch = None;
        let forget = entry.let_go;
        effects.push(Effect::Ended {
            run: run.to_owned(),
            ended,
        });
        if forget {
            self.entries.remove(run);
            effects.push(Effect::Forgot {
                run: run.to_owned(),
            });
        }
    }
}

fn run_of(frame: &RunnerFrame) -> Option<(&str, u64)> {
    match frame {
        RunnerFrame::Started(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::LaunchRefused(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::Output(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::OutputClosed(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::Ack(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::McpOpened(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::Exited(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::TaskEnded(frame) => Some((&frame.run, frame.cmd_epoch)),
        RunnerFrame::EgressConnection(frame) => Some((&frame.run, frame.cmd_epoch)),
        _ => None,
    }
}

fn input_frame(run: &str, cmd_epoch: u64, channel: &str, seq: u64, data: &[u8]) -> LeaderFrame {
    LeaderFrame::Input(Input {
        run: run.to_owned(),
        cmd_epoch,
        channel: channel.to_owned(),
        seq,
        data: Data(data.to_vec()),
    })
}

fn input_closed_frame(run: &str, cmd_epoch: u64, channel: &str) -> LeaderFrame {
    LeaderFrame::InputClosed(InputClosed {
        run: run.to_owned(),
        cmd_epoch,
        channel: channel.to_owned(),
    })
}

fn ack_frame(run: &str, cmd_epoch: u64, channel: &str, seq: u64) -> LeaderFrame {
    LeaderFrame::Ack(Ack {
        run: run.to_owned(),
        cmd_epoch,
        channel: channel.to_owned(),
        seq,
    })
}

fn bound_frame(run: &str, entry: &Entry) -> Option<LeaderFrame> {
    entry.execution.as_ref().map(|execution| {
        LeaderFrame::RunBound(RunBound {
            run: run.to_owned(),
            cmd_epoch: entry.cmd_epoch,
            execution_id: execution.clone(),
        })
    })
}

fn stop_frame(run: &str, cmd_epoch: u64, ask: StopAsk) -> LeaderFrame {
    LeaderFrame::Stop(Stop {
        run: run.to_owned(),
        cmd_epoch,
        grace_ms: ask.grace_ms,
        kill_ms: ask.kill_ms,
    })
}
