use std::{sync::Arc, time::Duration};

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

use crate::{
    application::ports::{Answers, Disk, Inbox, LeaderLink, Network, Processes, Snapshots},
    domain::runner::{Effect, Event, Runner},
};

pub const TICK: Duration = Duration::from_secs(1);

pub struct Ports {
    pub leader: Arc<dyn LeaderLink>,
    pub processes: Arc<dyn Processes>,
    pub answers: Arc<dyn Answers>,
    pub network: Arc<dyn Network>,
    pub snapshots: Arc<dyn Snapshots>,
    pub disk: Arc<dyn Disk>,
}

pub struct Service {
    runner: Runner,
    ports: Ports,
    inbox: Inbox,
    events: UnboundedReceiver<Event>,
}

impl Service {
    pub fn new(runner: Runner, ports: Ports) -> Self {
        let (inbox, events) = unbounded_channel();
        Self {
            runner,
            ports,
            inbox,
            events,
        }
    }

    pub fn inbox(&self) -> Inbox {
        self.inbox.clone()
    }

    pub async fn run(mut self) -> i32 {
        let started = nessa_timer::clock::now();
        let now_ms = || {
            nessa_timer::clock::now()
                .duration_since(started)
                .as_millis() as u64
        };
        for effect in self.runner.start() {
            if let Some(code) = self.apply(effect) {
                return code;
            }
        }
        let mut ticks = nessa_timer::clock::interval(TICK);
        loop {
            let event = tokio::select! {
                event = self.events.recv() => match event {
                    Some(event) => event,
                    None => return 1,
                },
                _ = ticks.tick() => Event::Tick { disk_bytes: self.ports.disk.used_bytes() },
            };
            for effect in self.runner.handle(now_ms(), event) {
                if let Some(code) = self.apply(effect) {
                    return code;
                }
            }
        }
    }

    fn apply(&self, effect: Effect) -> Option<i32> {
        let ports = &self.ports;
        match effect {
            Effect::Dial => ports.leader.dial(self.inbox.clone()),
            Effect::Send(connection, frame) => ports.leader.send(connection, frame),
            Effect::Close(connection) => ports.leader.close(connection),
            Effect::Configure(adoption) => ports.network.configure(*adoption),
            Effect::ApplyEgressPolicy(policy) => ports.network.egress_policy(policy),
            Effect::Launch { run, uid, launch } => {
                ports
                    .processes
                    .launch(run, uid, *launch, self.inbox.clone())
            }
            Effect::StartTask { run, uid, task } => {
                ports
                    .processes
                    .start_task(run, uid, task, self.inbox.clone())
            }
            Effect::WriteInput { run, channel, data } => {
                ports.processes.write_input(&run, &channel, data)
            }
            Effect::CloseInput { run, channel } => ports.processes.close_input(&run, &channel),
            Effect::Stop {
                run,
                grace_ms,
                kill_ms,
            } => ports.processes.stop(&run, grace_ms, kill_ms),
            Effect::Kill { run } => ports.processes.kill(&run),
            Effect::Sweep { uid } => ports.processes.sweep(uid, self.inbox.clone()),
            Effect::AnswerHelper { ticket, answer } => ports.answers.helper(ticket, answer),
            Effect::AnswerGit { ticket, answer } => ports.answers.git(ticket, answer),
            Effect::AnswerEgress { ticket, allowed } => ports.answers.egress(ticket, allowed),
            Effect::AnswerMcp { ticket, bound } => ports.answers.mcp(ticket, bound),
            Effect::AnswerSnapshotBusy { ticket } => ports.answers.snapshot_busy(ticket),
            Effect::TakeSnapshot {
                request,
                upload,
                max_bytes,
            } => ports
                .snapshots
                .take(request, upload, max_bytes, self.inbox.clone()),
            Effect::Exit(code) => return Some(code),
        }
        None
    }
}
