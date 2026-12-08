use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use axum::extract::ws::{Message, WebSocket};
use nessa_agent_launch::protocol::{MintAnswer, MintRefusal, MintRequest};
use nessa_protocol::{
    lease::{KEEPALIVE_INTERVAL, SILENCE_LIMIT},
    sandbox_runner::{
        EgressPolicy, GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal, Keepalive,
        LeaderFrame, Refused, RefusedReason, RunnerFrame, Secret, Snapshot, SnapshotFailure,
        SnapshotUpload, Snapshotted,
    },
};
use nessa_sandbox::{
    application::{
        egress_policy, AdmissionRefused, Admitted, Adoption, AllowSet, Closing, ControllerError,
        Presence, PresignedUpload, RunHold, RunnerAdmission, RunnerLink, RunnerSnapshot,
        SESSION_RENEWAL,
    },
    InstanceKey, SandboxId,
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinSet,
};

use super::{GitCredentialSource, TurnTokenMinter};

pub trait RunnerFrames: Send + Sync + 'static {
    fn frame(&self, key: &InstanceKey, connection: u64, frame: RunnerFrame);
    fn closed(&self, key: &InstanceKey, connection: u64);
}

pub struct DropRunFrames;

impl RunnerFrames for DropRunFrames {
    fn frame(&self, key: &InstanceKey, connection: u64, frame: RunnerFrame) {
        tracing::debug!(sandbox = %key, connection, ?frame, "no conversation reads this sandbox's frames");
    }

    fn closed(&self, key: &InstanceKey, connection: u64) {
        tracing::debug!(sandbox = %key, connection, "a runner connection closed");
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HubTiming {
    pub handshake: Duration,
    pub keepalive: Duration,
    pub silence: Duration,
    pub renewal: Duration,
    pub snapshot: Duration,
    pub in_flight: usize,
    pub write: Duration,
}

impl Default for HubTiming {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(10),
            keepalive: KEEPALIVE_INTERVAL,
            silence: SILENCE_LIMIT,
            renewal: SESSION_RENEWAL,
            snapshot: Duration::from_secs(600),
            in_flight: 32,
            write: SILENCE_LIMIT,
        }
    }
}

#[derive(Debug)]
enum Outgoing {
    Frame(Box<LeaderFrame>),
    Close(Option<RefusedReason>),
}

type SnapshotAnswer = Result<Snapshotted, SnapshotFailure>;

type Closer = Arc<std::sync::OnceLock<Option<RefusedReason>>>;

struct Live {
    key: InstanceKey,
    admitted: Admitted,
    allow: AllowSet,
    allow_revision: u64,
    retired: bool,
    connection: u64,
    outbox: mpsc::UnboundedSender<Outgoing>,
    closing: Closer,
    snapshots: BTreeMap<String, oneshot::Sender<SnapshotAnswer>>,
    egress_revision: u64,
    adopting_since: Option<nessa_timer::clock::Instant>,
}

#[derive(Default)]
struct Links {
    live: BTreeMap<SandboxId, Live>,
    last_seen: BTreeMap<InstanceKey, nessa_timer::clock::Instant>,
    next: u64,
    derivations: u64,
    derived: BTreeMap<SandboxId, u64>,
    holds: BTreeMap<SandboxId, u64>,
    uploaded: BTreeMap<SandboxId, (InstanceKey, String, RunnerSnapshot)>,
}

impl Links {
    fn derive(&mut self, sandbox: &SandboxId) {
        self.derivations += 1;
        self.derived.insert(sandbox.clone(), self.derivations);
    }
}

pub struct RunnerHub {
    admission: Arc<RunnerAdmission>,
    turn_tokens: Arc<dyn TurnTokenMinter>,
    git: Arc<dyn GitCredentialSource>,
    frames: Arc<dyn RunnerFrames>,
    timing: HubTiming,
    started: nessa_timer::clock::Instant,
    links: Mutex<Links>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotSent {
    NotConnected,
    Snapshotting,
    PolicyUnavailable,
}

impl RunnerHub {
    pub fn new(
        admission: Arc<RunnerAdmission>,
        turn_tokens: Arc<dyn TurnTokenMinter>,
        git: Arc<dyn GitCredentialSource>,
        frames: Arc<dyn RunnerFrames>,
        timing: HubTiming,
    ) -> Self {
        Self {
            admission,
            turn_tokens,
            git,
            frames,
            timing,
            started: nessa_timer::clock::now(),
            links: Mutex::new(Links::default()),
        }
    }

    pub fn admission(&self) -> &Arc<RunnerAdmission> {
        &self.admission
    }

    pub fn uploaded(&self, key: &InstanceKey, upload: &str) -> Option<RunnerSnapshot> {
        self.links()
            .uploaded
            .get(&key.sandbox)
            .filter(|(of, id, _)| of == key && id == upload)
            .map(|(_, _, taken)| taken.clone())
    }

    fn links(&self) -> MutexGuard<'_, Links> {
        self.links
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn send(&self, key: &InstanceKey, frame: LeaderFrame) -> Result<(), NotSent> {
        self.send_on(key, None, frame)
    }

    pub fn send_to(
        &self,
        key: &InstanceKey,
        connection: u64,
        frame: LeaderFrame,
    ) -> Result<(), NotSent> {
        self.send_on(key, Some(connection), frame)
    }

    fn send_on(
        &self,
        key: &InstanceKey,
        connection: Option<u64>,
        frame: LeaderFrame,
    ) -> Result<(), NotSent> {
        let links = self.links();
        let live = links
            .live
            .get(&key.sandbox)
            .filter(|live| {
                &live.key == key
                    && live.closing.get().is_none()
                    && connection.is_none_or(|connection| live.connection == connection)
            })
            .ok_or(NotSent::NotConnected)?;
        if matches!(
            frame,
            LeaderFrame::Launch(_) | LeaderFrame::StartTask(_) | LeaderFrame::RunBound(_)
        ) && (links.holds.contains_key(&key.sandbox) || !live.snapshots.is_empty())
        {
            return Err(NotSent::Snapshotting);
        }
        live.outbox
            .send(Outgoing::Frame(Box::new(frame)))
            .map_err(|_| NotSent::NotConnected)
    }

    pub async fn refresh_moved(&self, key: &InstanceKey, connection: u64) -> Result<(), NotSent> {
        let (admitted, held) = {
            let links = self.links();
            let live = links
                .live
                .get(&key.sandbox)
                .filter(|live| &live.key == key && live.connection == connection)
                .ok_or(NotSent::NotConnected)?;
            (live.admitted.clone(), live.allow.read.clone())
        };
        if let Ok(reading) = self.admission.reading(&admitted).await {
            let unmoved = self
                .links()
                .live
                .get(&key.sandbox)
                .filter(|live| &live.key == key && live.connection == connection)
                .map(|live| live.allow.read == held && held == reading);
            match unmoved {
                None => return Err(NotSent::NotConnected),
                Some(true) => return Ok(()),
                Some(false) => {}
            }
        }
        self.refresh_on(key, Some(connection)).await
    }

    pub async fn refresh_egress(&self, key: &InstanceKey) -> Result<(), NotSent> {
        self.refresh_on(key, None).await
    }

    async fn refresh_on(&self, key: &InstanceKey, only: Option<u64>) -> Result<(), NotSent> {
        let (admitted, connection, revision) = {
            let mut links = self.links();
            links.derive(&key.sandbox);
            if !links.live.get(&key.sandbox).is_some_and(|live| {
                &live.key == key && only.is_none_or(|only| live.connection == only)
            }) {
                return Err(NotSent::NotConnected);
            }
            let live = links
                .live
                .get_mut(&key.sandbox)
                .ok_or(NotSent::NotConnected)?;
            live.egress_revision += 1;
            (live.admitted.clone(), live.connection, live.egress_revision)
        };
        match self.admission.allow_set(&admitted).await {
            Ok(allow) => self.publish_allow(key, connection, revision, &allow),
            Err(refused) => {
                tracing::warn!(sandbox = %key, ?refused, "the egress allow set could not be derived; the connection keeps nothing allowed");
                self.publish_allow(key, connection, revision, &AllowSet::default())?;
                Err(NotSent::PolicyUnavailable)
            }
        }
    }

    fn publish_allow(
        &self,
        key: &InstanceKey,
        connection: u64,
        revision: u64,
        allow: &AllowSet,
    ) -> Result<(), NotSent> {
        let mut links = self.links();
        let live = links
            .live
            .get_mut(&key.sandbox)
            .filter(|live| &live.key == key && live.connection == connection)
            .ok_or(NotSent::NotConnected)?;
        if revision <= live.allow_revision {
            return Ok(());
        }
        live.allow_revision = revision;
        live.allow = allow.clone();
        live.outbox
            .send(Outgoing::Frame(Box::new(LeaderFrame::EgressPolicy(
                egress_policy(allow, revision),
            ))))
            .map_err(|_| NotSent::NotConnected)
    }

    pub async fn serve(self: Arc<Self>, mut socket: WebSocket) {
        let hello =
            match nessa_timer::clock::timeout(self.timing.handshake, next_frame(&mut socket)).await
            {
                Ok(Some(RunnerFrame::Hello(hello))) => hello,
                Ok(Some(other)) => {
                    tracing::info!(?other, "a runner's first frame was not hello");
                    close(&mut socket, self.timing.write).await;
                    return;
                }
                Ok(None) | Err(_) => return,
            };
        let ticket = self.links().derivations;
        let adoption =
            match nessa_timer::clock::timeout(self.timing.silence, self.admission.admit(&hello))
                .await
            {
                Ok(Ok(adoption)) => adoption,
                Ok(Err(refused)) => {
                    refuse(&mut socket, refused.0, self.timing.write).await;
                    return;
                }
                Err(_) => {
                    close(&mut socket, self.timing.write).await;
                    return;
                }
            };
        let mut adoption = adoption;
        let admitted = adoption.admitted.clone();
        let (outbox, inbox) = mpsc::unbounded_channel();
        let closing = Closer::default();
        let Some((connection, stale)) =
            self.register(&admitted, &adoption.allow, ticket, outbox, closing.clone())
        else {
            refuse(&mut socket, RefusedReason::Superseded, self.timing.write).await;
            return;
        };
        if !self.still_serving(&admitted) {
            self.unregister(&admitted.key, connection);
            refuse(&mut socket, RefusedReason::Superseded, self.timing.write).await;
            return;
        }
        if stale {
            adoption.adopt.egress_policy = egress_policy(&AllowSet::default(), 0);
        }
        let adopt = LeaderFrame::Adopt(adoption.adopt);
        if send(&mut socket, &adopt, self.timing.write).await.is_err() {
            self.unregister(&admitted.key, connection);
            return;
        }
        self.frames
            .frame(&admitted.key, connection, RunnerFrame::Hello(hello));
        if stale {
            let hub = Arc::clone(&self);
            let key = admitted.key.clone();
            tokio::spawn(async move {
                if let Err(error) = hub.refresh_egress(&key).await {
                    tracing::info!(?error, sandbox = %key, "a stale adoption's allow set was not refreshed");
                }
            });
        }
        self.run(socket, admitted.clone(), connection, inbox, closing)
            .await;
        self.unregister(&admitted.key, connection);
    }

    fn still_serving(&self, admitted: &Admitted) -> bool {
        match self
            .admission
            .controller()
            .serving(&admitted.key, admitted.instance)
        {
            Ok(serving) => serving,
            Err(error) => {
                tracing::info!(%error, sandbox = %admitted.key, "serving not confirmed; the runner dials again");
                false
            }
        }
    }

    fn register(
        &self,
        admitted: &Admitted,
        allow: &AllowSet,
        ticket: u64,
        outbox: mpsc::UnboundedSender<Outgoing>,
        closing: Closer,
    ) -> Option<(u64, bool)> {
        let key = &admitted.key;
        let mut links = self.links();
        if links
            .live
            .get(&key.sandbox)
            .is_some_and(|live| live.key.store == key.store && live.key.generation > key.generation)
        {
            return None;
        }
        links.next += 1;
        let connection = links.next;
        let stale = links
            .derived
            .get(&key.sandbox)
            .is_some_and(|derived| *derived > ticket);
        let allow = if stale {
            AllowSet::default()
        } else {
            allow.clone()
        };
        links
            .last_seen
            .retain(|seen, _| seen.sandbox != key.sandbox);
        let replaced = links.live.insert(
            key.sandbox.clone(),
            Live {
                key: key.clone(),
                admitted: admitted.clone(),
                allow,
                allow_revision: 0,
                retired: false,
                connection,
                outbox,
                closing,
                snapshots: BTreeMap::new(),
                egress_revision: 0,
                adopting_since: Some(nessa_timer::clock::now()),
            },
        );
        if let Some(replaced) = replaced {
            let reason = (replaced.key != *key).then_some(RefusedReason::Superseded);
            shut(&replaced, reason);
        }
        Some((connection, stale))
    }

    fn unregister(&self, key: &InstanceKey, connection: u64) {
        self.forget(key, connection);
        self.frames.closed(key, connection);
    }

    fn forget(&self, key: &InstanceKey, connection: u64) {
        let mut links = self.links();
        let retired = match links.live.get(&key.sandbox) {
            Some(live) if live.connection == connection => live.retired,
            Some(_) => return,
            None => false,
        };
        links.live.remove(&key.sandbox);
        links
            .last_seen
            .retain(|seen, _| seen.sandbox != key.sandbox);
        if !retired {
            links
                .last_seen
                .insert(key.clone(), nessa_timer::clock::now());
        }
    }

    async fn run(
        self: &Arc<Self>,
        mut socket: WebSocket,
        mut admitted: Admitted,
        connection: u64,
        mut inbox: mpsc::UnboundedReceiver<Outgoing>,
        closing: Closer,
    ) {
        let mut keepalive = nessa_timer::clock::interval(self.timing.keepalive);
        keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut renewal = nessa_timer::clock::interval(self.timing.renewal);
        renewal.tick().await;
        let mut heard = nessa_timer::clock::now();
        let mut work: JoinSet<Done> = JoinSet::new();
        let mut renewing = false;
        loop {
            if let Some(reason) = closing.get() {
                match reason {
                    Some(reason) => refuse(&mut socket, *reason, self.timing.write).await,
                    None => close(&mut socket, self.timing.write).await,
                }
                return;
            }
            if nessa_timer::clock::now() >= heard + self.timing.silence {
                tracing::info!(sandbox = %admitted.key, "the runner went silent; closing");
                close(&mut socket, self.timing.write).await;
                return;
            }
            let silence = nessa_timer::clock::sleep_until(heard + self.timing.silence);
            tokio::select! {
                outgoing = inbox.recv() => match outgoing {
                    Some(Outgoing::Frame(_)) if closing.get().is_some() => {}
                    Some(Outgoing::Frame(frame)) => {
                        if send(&mut socket, &frame, self.timing.write).await.is_err() {
                            return;
                        }
                    }
                    Some(Outgoing::Close(Some(reason))) => {
                        refuse(&mut socket, reason, self.timing.write).await;
                        return;
                    }
                    Some(Outgoing::Close(None)) | None => {
                        close(&mut socket, self.timing.write).await;
                        return;
                    }
                },
                Some(done) = work.join_next(), if !work.is_empty() => match done {
                    Ok(Done::Answer(Some(answer))) => {
                        if send(&mut socket, &answer, self.timing.write).await.is_err() {
                            return;
                        }
                    }
                    Ok(Done::Answer(None)) => {}
                    Ok(Done::Renewed(revision, renewed)) => {
                        renewing = false;
                        match renewed {
                            Ok(mut adoption) if self.still_serving(&adoption.admitted) => {
                                admitted = adoption.admitted;
                                let Some(policy) =
                                    self.renewed(&admitted, connection, revision, &adoption.allow)
                                else {
                                    refuse(&mut socket, RefusedReason::Superseded, self.timing.write).await;
                                    return;
                                };
                                adoption.adopt.egress_policy = policy;
                                if send(&mut socket, &LeaderFrame::Adopt(adoption.adopt), self.timing.write).await.is_err() {
                                    return;
                                }
                            }
                            Ok(_) => {
                                refuse(&mut socket, RefusedReason::Superseded, self.timing.write).await;
                                return;
                            }
                            Err(refused) => {
                                refuse(&mut socket, refused.0, self.timing.write).await;
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, sandbox = %admitted.key, "a runner request task failed");
                    }
                },
                incoming = next_frame(&mut socket), if work.len() < self.timing.in_flight => {
                    let Some(frame) = incoming else { return };
                    heard = nessa_timer::clock::now();
                    if matches!(
                        frame,
                        RunnerFrame::TurnTokenMint(_) | RunnerFrame::GitCredentialMint(_)
                    ) {
                        let hub = Arc::clone(self);
                        let asked = admitted.clone();
                        work.spawn(async move {
                            Done::Answer(hub.answer(&asked, connection, frame).await)
                        });
                    } else if let Some(answer) = self.answer(&admitted, connection, frame).await {
                        if send(&mut socket, &answer, self.timing.write).await.is_err() {
                            return;
                        }
                    }
                }
                _ = keepalive.tick() => {
                    if send(&mut socket, &LeaderFrame::Keepalive(Keepalive {}), self.timing.write).await.is_err() {
                        return;
                    }
                }
                _ = renewal.tick(), if !renewing => {
                    let Some(revision) = self.next_egress_revision(&admitted.key, connection) else {
                        refuse(&mut socket, RefusedReason::Superseded, self.timing.write).await;
                        return;
                    };
                    renewing = true;
                    let hub = Arc::clone(self);
                    let asked = admitted.clone();
                    work.spawn(async move {
                        Done::Renewed(revision, hub.admission.renew(&asked, revision).await)
                    });
                }
                _ = silence => {
                    tracing::info!(sandbox = %admitted.key, "the runner went silent; closing");
                    close(&mut socket, self.timing.write).await;
                    return;
                }
            }
        }
    }

    fn renewed(
        &self,
        admitted: &Admitted,
        connection: u64,
        revision: u64,
        allow: &AllowSet,
    ) -> Option<EgressPolicy> {
        let mut links = self.links();
        let live = links
            .live
            .get_mut(&admitted.key.sandbox)
            .filter(|live| live.key == admitted.key && live.connection == connection)?;
        if revision > live.allow_revision {
            live.allow_revision = revision;
            live.allow = allow.clone();
        }
        live.admitted = admitted.clone();
        Some(egress_policy(&live.allow, live.allow_revision))
    }

    fn next_egress_revision(&self, key: &InstanceKey, connection: u64) -> Option<u64> {
        let mut links = self.links();
        if links
            .live
            .get(&key.sandbox)
            .is_some_and(|live| &live.key == key && live.connection == connection)
        {
            links.derive(&key.sandbox);
        }
        links
            .live
            .get_mut(&key.sandbox)
            .filter(|live| &live.key == key && live.connection == connection)
            .map(|live| {
                live.egress_revision += 1;
                live.egress_revision
            })
    }

    fn allow(&self, key: &InstanceKey, connection: u64) -> AllowSet {
        self.links()
            .live
            .get(&key.sandbox)
            .filter(|live| &live.key == key && live.connection == connection)
            .map(|live| live.allow.clone())
            .unwrap_or_default()
    }

    async fn answer(
        &self,
        admitted: &Admitted,
        connection: u64,
        frame: RunnerFrame,
    ) -> Option<LeaderFrame> {
        let term = self.admission.controller().term();
        match frame {
            RunnerFrame::Keepalive(_) => None,
            RunnerFrame::TurnTokenMint(request) => {
                Some(LeaderFrame::TurnToken(if self.still_serving(admitted) {
                    self.mint_turn_token(admitted, &request).await
                } else {
                    MintAnswer::Refused {
                        request: request.request.clone(),
                        reason: MintRefusal::RunNotLive,
                    }
                }))
            }
            RunnerFrame::GitCredentialMint(request) => {
                let allow = self.allow(&admitted.key, connection);
                let answer = if request.cmd_epoch != term.epoch.get() {
                    refused_git(&request, GitCredentialRefusal::EpochMismatch)
                } else if request.conversation != admitted.conversation
                    || !self.still_serving(admitted)
                {
                    refused_git(&request, GitCredentialRefusal::RunNotLive)
                } else if !allow
                    .git_hosts
                    .iter()
                    .any(|host| host.as_str() == request.host)
                {
                    refused_git(&request, GitCredentialRefusal::HostNotConnected)
                } else {
                    self.git.mint(admitted, &request, &allow).await
                };
                Some(LeaderFrame::GitCredential(answer))
            }
            RunnerFrame::Snapshotted(answer) => {
                self.settle_snapshot(&admitted.key, answer.request.clone(), Ok(answer));
                None
            }
            RunnerFrame::SnapshotFailed(failed) => {
                self.settle_snapshot(&admitted.key, failed.request.clone(), Err(failed.reason));
                None
            }
            RunnerFrame::Hello(_) => Some(LeaderFrame::Refused(Refused {
                reason: RefusedReason::ProtocolMismatch,
            })),
            other => {
                if matches!(other, RunnerFrame::Adopted(_)) {
                    let since = self
                        .links()
                        .live
                        .get_mut(&admitted.key.sandbox)
                        .filter(|live| live.key == admitted.key && live.connection == connection)
                        .and_then(|live| live.adopting_since.take());
                    if let Some(since) = since {
                        let waited = nessa_timer::clock::now().duration_since(since);
                        self.admission
                            .adopted_after(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
                    }
                }
                self.frames.frame(&admitted.key, connection, other);
                None
            }
        }
    }

    async fn mint_turn_token(&self, admitted: &Admitted, request: &MintRequest) -> MintAnswer {
        let term = self.admission.controller().term();
        let refused = |reason| MintAnswer::Refused {
            request: request.request.clone(),
            reason,
        };
        if request.store_incarnation != term.store.to_string() {
            return refused(MintRefusal::IncarnationMismatch);
        }
        if request.epoch != term.epoch.get() {
            return refused(MintRefusal::EpochMismatch);
        }
        if request.conversation_id != admitted.conversation {
            return refused(MintRefusal::RunNotLive);
        }
        self.turn_tokens.mint(admitted, request, term).await
    }

    fn settle_snapshot(&self, key: &InstanceKey, request: String, answer: SnapshotAnswer) {
        let waiter = self
            .links()
            .live
            .get_mut(&key.sandbox)
            .filter(|live| &live.key == key)
            .and_then(|live| live.snapshots.remove(&request));
        match waiter {
            Some(waiter) => {
                let _ = waiter.send(answer);
            }
            None => tracing::info!(sandbox = %key, %request, "a snapshot answer nobody waits for"),
        }
    }
}

struct PendingSnapshot<'a> {
    hub: &'a RunnerHub,
    key: &'a InstanceKey,
    request: String,
}

impl Drop for PendingSnapshot<'_> {
    fn drop(&mut self) {
        if let Some(live) = self
            .hub
            .links()
            .live
            .get_mut(&self.key.sandbox)
            .filter(|live| &live.key == self.key)
        {
            live.snapshots.remove(&self.request);
        }
    }
}

enum Done {
    Answer(Option<LeaderFrame>),
    Renewed(u64, Result<Adoption, AdmissionRefused>),
}

fn refused_git(request: &GitCredentialMint, reason: GitCredentialRefusal) -> GitCredentialAnswer {
    GitCredentialAnswer::Refused {
        request: request.request.clone(),
        reason,
    }
}

async fn next_frame(socket: &mut WebSocket) -> Option<RunnerFrame> {
    loop {
        let message = socket.recv().await?.ok()?;
        let bytes = match message {
            Message::Text(text) => text.as_bytes().to_vec(),
            Message::Binary(bytes) => bytes.to_vec(),
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Close(_) => return None,
        };
        match RunnerFrame::decode(&bytes) {
            Ok(frame) => return Some(frame),
            Err(error) => {
                tracing::info!(%error, "a runner sent an unreadable frame; closing");
                return None;
            }
        }
    }
}

fn shut(live: &Live, reason: Option<RefusedReason>) {
    let _ = live.closing.set(reason);
    let _ = live.outbox.send(Outgoing::Close(reason));
}

async fn send(socket: &mut WebSocket, frame: &LeaderFrame, limit: Duration) -> Result<(), ()> {
    let bytes = frame.encode().map_err(|error| {
        tracing::warn!(%error, "a leader frame did not encode");
    })?;
    let text = String::from_utf8(bytes).map_err(|_| ())?;
    write(socket, Message::Text(text.into()), limit).await
}

async fn write(socket: &mut WebSocket, message: Message, limit: Duration) -> Result<(), ()> {
    match nessa_timer::clock::timeout(limit, socket.send(message)).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(_)) | Err(_) => Err(()),
    }
}

async fn close(socket: &mut WebSocket, limit: Duration) {
    let _ = write(socket, Message::Close(None), limit).await;
}

async fn refuse(socket: &mut WebSocket, reason: RefusedReason, limit: Duration) {
    if send(socket, &LeaderFrame::Refused(Refused { reason }), limit)
        .await
        .is_ok()
    {
        close(socket, limit).await;
    }
}

#[async_trait]
impl RunnerLink for RunnerHub {
    fn presence(&self, key: &InstanceKey) -> Presence {
        let links = self.links();
        if links
            .live
            .get(&key.sandbox)
            .is_some_and(|live| &live.key == key)
        {
            return Presence::Connected;
        }
        let since = links.last_seen.get(key).copied().unwrap_or(self.started);
        Presence::AbsentFor(nessa_timer::clock::now().saturating_duration_since(since))
    }

    fn close(&self, key: &InstanceKey, why: Closing) {
        let mut links = self.links();
        let retired = matches!(why, Closing::Reset | Closing::Destroyed);
        if retired {
            links.last_seen.remove(key);
        }
        if let Some(live) = links
            .live
            .get_mut(&key.sandbox)
            .filter(|live| &live.key == key)
        {
            live.retired |= retired;
            let reason = match why {
                Closing::Sleeping => None,
                Closing::Reset | Closing::Superseded => Some(RefusedReason::Superseded),
                Closing::Destroyed => Some(RefusedReason::Destroyed),
            };
            shut(live, reason);
        }
    }

    fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold> {
        let mut links = self.links();
        if links.holds.contains_key(&key.sandbox) {
            return None;
        }
        links.next += 1;
        let hold = links.next;
        links.holds.insert(key.sandbox.clone(), hold);
        Some(RunHold(hold))
    }

    fn release_runs(&self, key: &InstanceKey, hold: RunHold) {
        let mut links = self.links();
        if links.holds.get(&key.sandbox) == Some(&hold.0) {
            links.holds.remove(&key.sandbox);
        }
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        hold: RunHold,
        upload: Option<PresignedUpload>,
    ) -> Result<RunnerSnapshot, ControllerError> {
        let epoch = self.admission.controller().term().epoch.get();
        let (sender, answer) = oneshot::channel();
        let upload_id = upload.as_ref().map(|upload| upload.id.clone());
        let request = {
            let mut links = self.links();
            links.next += 1;
            let request = format!("snapshot-{}", links.next);
            if links.holds.get(&key.sandbox) != Some(&hold.0) {
                return Err(ControllerError::NotServing);
            }
            let live = links
                .live
                .get_mut(&key.sandbox)
                .filter(|live| &live.key == key)
                .ok_or(ControllerError::NotServing)?;
            live.snapshots.insert(request.clone(), sender);
            live.outbox
                .send(Outgoing::Frame(Box::new(LeaderFrame::Snapshot(Snapshot {
                    request: request.clone(),
                    cmd_epoch: epoch,
                    upload: upload.map(|upload| SnapshotUpload {
                        url: Secret(upload.url),
                        expires_at_ms: upload.expires_at_ms,
                        max_bytes: upload.max_bytes,
                    }),
                }))))
                .map_err(|_| ControllerError::NotServing)?;
            request
        };
        let pending = PendingSnapshot {
            hub: self,
            key,
            request,
        };
        let answered = nessa_timer::clock::timeout(self.timing.snapshot, answer).await;
        drop(pending);
        let answered = match answered {
            Ok(Ok(answered)) => answered,
            Ok(Err(_)) => return Err(ControllerError::NotServing),
            Err(_) => {
                return Err(ControllerError::Runner(
                    "the snapshot took too long".to_owned(),
                ));
            }
        };
        match answered {
            Ok(snapshotted) if snapshotted.cmd_epoch == epoch => {
                let taken = RunnerSnapshot {
                    bytes: snapshotted.bytes,
                    sha256: nessa_sandbox::domain::parse_hex(&snapshotted.sha256).ok_or_else(
                        || {
                            ControllerError::Runner(
                                "a snapshot digest is not sha256 hex".to_owned(),
                            )
                        },
                    )?,
                };
                if let Some(id) = upload_id {
                    self.links()
                        .uploaded
                        .insert(key.sandbox.clone(), (key.clone(), id, taken.clone()));
                }
                Ok(taken)
            }
            Ok(_) => Err(ControllerError::Runner(
                "a snapshot answered another epoch's request".to_owned(),
            )),
            Err(failure) => Err(ControllerError::Runner(format!(
                "the runner did not snapshot: {failure:?}"
            ))),
        }
    }
}
