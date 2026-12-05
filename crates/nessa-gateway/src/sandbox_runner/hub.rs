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
        GitCredentialAnswer, GitCredentialMint, GitCredentialRefusal, Keepalive, LeaderFrame,
        Refused, RefusedReason, RunnerFrame, Secret, Snapshot, SnapshotFailure, SnapshotUpload,
        Snapshotted,
    },
};
use nessa_sandbox::{
    application::{
        egress_policy, Admitted, AllowSet, Closing, ControllerError, Presence, PresignedUpload,
        RunnerAdmission, RunnerLink, RunnerSnapshot, SESSION_RENEWAL,
    },
    InstanceKey, SandboxId,
};
use tokio::sync::{mpsc, oneshot};

use super::{GitCredentialSource, TurnTokenMinter};

pub trait RunnerFrames: Send + Sync + 'static {
    fn frame(&self, key: &InstanceKey, frame: RunnerFrame);
}

pub struct DropRunFrames;

impl RunnerFrames for DropRunFrames {
    fn frame(&self, key: &InstanceKey, frame: RunnerFrame) {
        tracing::debug!(sandbox = %key, ?frame, "no conversation reads this sandbox's frames yet");
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HubTiming {
    pub handshake: Duration,
    pub keepalive: Duration,
    pub silence: Duration,
    pub renewal: Duration,
    pub snapshot: Duration,
}

impl Default for HubTiming {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(10),
            keepalive: KEEPALIVE_INTERVAL,
            silence: SILENCE_LIMIT,
            renewal: SESSION_RENEWAL,
            snapshot: Duration::from_secs(600),
        }
    }
}

#[derive(Debug)]
enum Outgoing {
    Frame(Box<LeaderFrame>),
    Close(Option<RefusedReason>),
}

type SnapshotAnswer = Result<Snapshotted, SnapshotFailure>;

struct Live {
    key: InstanceKey,
    admitted: Admitted,
    connection: u64,
    outbox: mpsc::UnboundedSender<Outgoing>,
    snapshots: BTreeMap<String, oneshot::Sender<SnapshotAnswer>>,
    egress_revision: u64,
}

#[derive(Default)]
struct Links {
    live: BTreeMap<SandboxId, Live>,
    last_seen: BTreeMap<InstanceKey, tokio::time::Instant>,
    next: u64,
}

pub struct RunnerHub {
    admission: Arc<RunnerAdmission>,
    turn_tokens: Arc<dyn TurnTokenMinter>,
    git: Arc<dyn GitCredentialSource>,
    frames: Arc<dyn RunnerFrames>,
    timing: HubTiming,
    started: tokio::time::Instant,
    links: Mutex<Links>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct NotConnected;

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

    fn links(&self) -> MutexGuard<'_, Links> {
        self.links
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn send(&self, key: &InstanceKey, frame: LeaderFrame) -> Result<(), NotConnected> {
        let links = self.links();
        let live = links
            .live
            .get(&key.sandbox)
            .filter(|live| &live.key == key)
            .ok_or(NotConnected)?;
        live.outbox
            .send(Outgoing::Frame(Box::new(frame)))
            .map_err(|_| NotConnected)
    }

    pub async fn refresh_egress(&self, key: &InstanceKey) -> Result<(), NotConnected> {
        let admitted = {
            let links = self.links();
            links
                .live
                .get(&key.sandbox)
                .filter(|live| &live.key == key)
                .map(|live| live.admitted.clone())
                .ok_or(NotConnected)?
        };
        let allow = self
            .admission
            .allow_set(&admitted)
            .await
            .map_err(|_| NotConnected)?;
        let revision = {
            let mut links = self.links();
            let live = links
                .live
                .get_mut(&key.sandbox)
                .filter(|live| &live.key == key)
                .ok_or(NotConnected)?;
            live.egress_revision += 1;
            live.egress_revision
        };
        self.send(
            key,
            LeaderFrame::EgressPolicy(egress_policy(&allow, revision)),
        )
    }

    pub async fn serve(self: Arc<Self>, mut socket: WebSocket) {
        let hello = match tokio::time::timeout(self.timing.handshake, next_frame(&mut socket)).await
        {
            Ok(Some(RunnerFrame::Hello(hello))) => hello,
            Ok(Some(other)) => {
                tracing::info!(?other, "a runner's first frame was not hello");
                let _ = socket.send(Message::Close(None)).await;
                return;
            }
            Ok(None) | Err(_) => return,
        };
        let adoption = match self.admission.admit(&hello).await {
            Ok(adoption) => adoption,
            Err(refused) => {
                refuse(&mut socket, refused.0).await;
                return;
            }
        };
        let admitted = adoption.admitted.clone();
        let (outbox, inbox) = mpsc::unbounded_channel();
        let connection = self.register(&admitted, outbox);
        let adopt = LeaderFrame::Adopt(adoption.adopt);
        if send(&mut socket, &adopt).await.is_err() {
            self.unregister(&admitted.key, connection);
            return;
        }
        self.frames.frame(&admitted.key, RunnerFrame::Hello(hello));
        self.run(socket, admitted.clone(), adoption.allow, inbox)
            .await;
        self.unregister(&admitted.key, connection);
    }

    fn register(&self, admitted: &Admitted, outbox: mpsc::UnboundedSender<Outgoing>) -> u64 {
        let key = &admitted.key;
        let mut links = self.links();
        links.next += 1;
        let connection = links.next;
        let replaced = links.live.insert(
            key.sandbox.clone(),
            Live {
                key: key.clone(),
                admitted: admitted.clone(),
                connection,
                outbox,
                snapshots: BTreeMap::new(),
                egress_revision: 0,
            },
        );
        if let Some(replaced) = replaced {
            let reason = (replaced.key != *key).then_some(RefusedReason::Superseded);
            let _ = replaced.outbox.send(Outgoing::Close(reason));
        }
        connection
    }

    fn unregister(&self, key: &InstanceKey, connection: u64) {
        let mut links = self.links();
        if links
            .live
            .get(&key.sandbox)
            .is_some_and(|live| live.connection == connection)
        {
            links.live.remove(&key.sandbox);
        }
        let now = nessa_timer::clock::now();
        links.last_seen.insert(key.clone(), now);
    }

    async fn run(
        &self,
        mut socket: WebSocket,
        mut admitted: Admitted,
        mut allow: AllowSet,
        mut inbox: mpsc::UnboundedReceiver<Outgoing>,
    ) {
        let mut keepalive = tokio::time::interval(self.timing.keepalive);
        keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut renewal = tokio::time::interval(self.timing.renewal);
        renewal.tick().await;
        let mut heard = nessa_timer::clock::now();
        loop {
            let silence = nessa_timer::clock::sleep_until(heard + self.timing.silence);
            tokio::select! {
                incoming = next_frame(&mut socket) => {
                    let Some(frame) = incoming else { return };
                    heard = nessa_timer::clock::now();
                    if let Some(answer) = self.answer(&admitted, &allow, frame).await {
                        if send(&mut socket, &answer).await.is_err() {
                            return;
                        }
                    }
                }
                outgoing = inbox.recv() => match outgoing {
                    Some(Outgoing::Frame(frame)) => {
                        if send(&mut socket, &frame).await.is_err() {
                            return;
                        }
                    }
                    Some(Outgoing::Close(Some(reason))) => {
                        refuse(&mut socket, reason).await;
                        return;
                    }
                    Some(Outgoing::Close(None)) | None => {
                        let _ = socket.send(Message::Close(None)).await;
                        return;
                    }
                },
                _ = keepalive.tick() => {
                    if send(&mut socket, &LeaderFrame::Keepalive(Keepalive {})).await.is_err() {
                        return;
                    }
                }
                _ = renewal.tick() => {
                    let revision = self.next_egress_revision(&admitted.key);
                    match self.admission.renew(&admitted, revision).await {
                        Ok(adoption) => {
                            admitted = adoption.admitted;
                            allow = adoption.allow;
                            self.renewed(&admitted);
                            if send(&mut socket, &LeaderFrame::Adopt(adoption.adopt)).await.is_err() {
                                return;
                            }
                        }
                        Err(refused) => {
                            refuse(&mut socket, refused.0).await;
                            return;
                        }
                    }
                }
                _ = silence => {
                    tracing::info!(sandbox = %admitted.key, "the runner went silent; closing");
                    let _ = socket.send(Message::Close(None)).await;
                    return;
                }
            }
        }
    }

    fn renewed(&self, admitted: &Admitted) {
        if let Some(live) = self
            .links()
            .live
            .get_mut(&admitted.key.sandbox)
            .filter(|live| live.key == admitted.key)
        {
            live.admitted = admitted.clone();
        }
    }

    fn next_egress_revision(&self, key: &InstanceKey) -> u64 {
        let mut links = self.links();
        links
            .live
            .get_mut(&key.sandbox)
            .filter(|live| &live.key == key)
            .map(|live| {
                live.egress_revision += 1;
                live.egress_revision
            })
            .unwrap_or(0)
    }

    async fn answer(
        &self,
        admitted: &Admitted,
        allow: &AllowSet,
        frame: RunnerFrame,
    ) -> Option<LeaderFrame> {
        let term = self.admission.controller().term();
        match frame {
            RunnerFrame::Keepalive(_) => None,
            RunnerFrame::TurnTokenMint(request) => Some(LeaderFrame::TurnToken(
                self.mint_turn_token(admitted, &request).await,
            )),
            RunnerFrame::GitCredentialMint(request) => {
                let answer = if request.cmd_epoch != term.epoch.get() {
                    refused_git(&request, GitCredentialRefusal::EpochMismatch)
                } else if request.conversation != admitted.conversation {
                    refused_git(&request, GitCredentialRefusal::RunNotLive)
                } else if !allow
                    .git_hosts
                    .iter()
                    .any(|host| host.as_str() == request.host)
                {
                    refused_git(&request, GitCredentialRefusal::HostNotConnected)
                } else {
                    self.git.mint(admitted, &request, allow).await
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
                self.frames.frame(&admitted.key, other);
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
        self.turn_tokens.mint(admitted, request).await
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

async fn send(socket: &mut WebSocket, frame: &LeaderFrame) -> Result<(), ()> {
    let bytes = frame.encode().map_err(|error| {
        tracing::warn!(%error, "a leader frame did not encode");
    })?;
    let text = String::from_utf8(bytes).map_err(|_| ())?;
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|_| ())
}

async fn refuse(socket: &mut WebSocket, reason: RefusedReason) {
    let _ = send(socket, &LeaderFrame::Refused(Refused { reason })).await;
    let _ = socket.send(Message::Close(None)).await;
}

fn hex(bytes: &str) -> Option<[u8; 32]> {
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(bytes.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(out)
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
        let links = self.links();
        if let Some(live) = links.live.get(&key.sandbox).filter(|live| &live.key == key) {
            let reason = match why {
                Closing::Sleeping => None,
                Closing::Reset | Closing::Superseded => Some(RefusedReason::Superseded),
                Closing::Destroyed => Some(RefusedReason::Destroyed),
            };
            let _ = live.outbox.send(Outgoing::Close(reason));
        }
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        upload: Option<PresignedUpload>,
    ) -> Result<RunnerSnapshot, ControllerError> {
        let epoch = self.admission.controller().term().epoch.get();
        let (sender, answer) = oneshot::channel();
        let request = {
            let mut links = self.links();
            links.next += 1;
            let request = format!("snapshot-{}", links.next);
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
        let answered = tokio::time::timeout(self.timing.snapshot, answer).await;
        let answered = match answered {
            Ok(Ok(answered)) => answered,
            Ok(Err(_)) => return Err(ControllerError::NotServing),
            Err(_) => {
                self.settle_snapshot(key, request, Err(SnapshotFailure::Busy));
                return Err(ControllerError::Runner(
                    "the snapshot took too long".to_owned(),
                ));
            }
        };
        match answered {
            Ok(snapshotted) if snapshotted.cmd_epoch == epoch => Ok(RunnerSnapshot {
                bytes: snapshotted.bytes,
                sha256: hex(&snapshotted.sha256).ok_or_else(|| {
                    ControllerError::Runner("a snapshot digest is not sha256 hex".to_owned())
                })?,
            }),
            Ok(_) => Err(ControllerError::Runner(
                "a snapshot answered another epoch's request".to_owned(),
            )),
            Err(failure) => Err(ControllerError::Runner(format!(
                "the runner did not snapshot: {failure:?}"
            ))),
        }
    }
}
