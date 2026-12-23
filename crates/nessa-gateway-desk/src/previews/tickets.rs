use std::collections::HashMap;
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_session_view::domain::ConversationId;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use super::connections::connect_owned;
use super::{PreviewConnections, PreviewStream};

const PREVIEWS_AT_ONCE: usize = 32;
const PREVIEWS_OF_ONE_WORKER: usize = 12;
const STREAMS_OF_ONE_PREVIEW: usize = 16;
const SERVICE_MAY_TAKE: Duration = Duration::from_secs(5);
const HELD_WITHIN: Duration = Duration::from_secs(15);
const ASKED_AGAIN_EVERY: Duration = Duration::from_secs(1);

#[async_trait]
pub trait MayPreview: Send + Sync {
    async fn still(&self, session: &AuthenticatedSession) -> bool;
}

#[async_trait]
pub trait AttachedWorkers: Send + Sync {
    async fn of(
        &self,
        session: &AuthenticatedSession,
        conversation: &ConversationId,
    ) -> Option<watch::Receiver<u32>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPreview {
    NoWorker,
    NoService,
    TooMany,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShown {
    NoSuchTicket,
    NotAllowed,
    OutOfTurn,
    TooManyStreams,
}

struct Preview {
    session: AuthenticatedSession,
    conversation: ConversationId,
    port: u16,
    worker: watch::Receiver<u32>,
    held: AtomicBool,
    closed: watch::Sender<bool>,
    streams: Arc<Semaphore>,
}

pub struct Held(Arc<Preview>);

impl Held {
    pub async fn closed(&self) {
        is_set(&mut self.0.closed.subscribe()).await;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.closed.send_replace(true);
    }
}

pub struct StreamPlace {
    closed: watch::Receiver<bool>,
    _taken: OwnedSemaphorePermit,
}

impl StreamPlace {
    pub async fn ends(&mut self) {
        is_set(&mut self.closed).await;
    }
}

async fn is_set(signal: &mut watch::Receiver<bool>) {
    let _ = signal.wait_for(|set| *set).await;
}

pub struct Previews {
    may: Arc<dyn MayPreview>,
    workers: Arc<dyn AttachedWorkers>,
    connections: Arc<dyn PreviewConnections>,
    gateway_closes: watch::Receiver<bool>,
    open: Mutex<HashMap<Uuid, Arc<Preview>>>,
}

impl Previews {
    pub fn new(
        may: Arc<dyn MayPreview>,
        workers: Arc<dyn AttachedWorkers>,
        connections: Arc<dyn PreviewConnections>,
        gateway_closes: watch::Receiver<bool>,
    ) -> Arc<Self> {
        Arc::new(Self {
            may,
            workers,
            connections,
            gateway_closes,
            open: Mutex::default(),
        })
    }

    pub async fn open(
        self: &Arc<Self>,
        session: &AuthenticatedSession,
        conversation: ConversationId,
        port: NonZeroU16,
    ) -> Result<Uuid, NoPreview> {
        let worker = self.workers.of(session, &conversation).await;
        let preview = Arc::new(Preview {
            session: session.clone(),
            conversation,
            port: port.get(),
            worker: worker.ok_or(NoPreview::NoWorker)?,
            held: AtomicBool::new(false),
            closed: watch::Sender::new(false),
            streams: Arc::new(Semaphore::new(STREAMS_OF_ONE_PREVIEW)),
        });
        nessa_timer::clock::timeout(SERVICE_MAY_TAKE, self.speaks_http(&preview))
            .await
            .ok()
            .flatten()
            .ok_or(NoPreview::NoService)?;
        let ticket = self.give_a_ticket(&preview)?;
        tokio::spawn(self.clone().watch_over(ticket, preview.clone()));
        tracing::info!(
            conversation = %preview.conversation,
            port = preview.port,
            principal = %preview.session.context().principal_id().as_str(),
            "preview admitted"
        );
        Ok(ticket)
    }

    pub async fn hold(&self, ticket: Uuid) -> Result<Held, NotShown> {
        let preview = self.shown(ticket).await?;
        if preview.held.swap(true, Ordering::AcqRel) {
            return Err(NotShown::OutOfTurn);
        }
        Ok(Held(preview))
    }

    pub async fn connect(
        &self,
        ticket: Uuid,
    ) -> Result<(Box<dyn PreviewStream>, StreamPlace), NotShown> {
        let preview = self.shown(ticket).await?;
        if !preview.held.load(Ordering::Acquire) {
            return Err(NotShown::OutOfTurn);
        }
        let place = preview.streams.clone().try_acquire_owned();
        let place = place.map_err(|_| NotShown::TooManyStreams)?;
        let stream = self.reach(&preview).await.ok_or(NotShown::NotAllowed)?;
        let closed = preview.closed.subscribe();
        let _taken = place;
        Ok((stream, StreamPlace { closed, _taken }))
    }

    fn all(&self) -> MutexGuard<'_, HashMap<Uuid, Arc<Preview>>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn give_a_ticket(&self, preview: &Arc<Preview>) -> Result<Uuid, NoPreview> {
        let mut all = self.all();
        let of_this_worker = all
            .values()
            .filter(|other| other.worker.same_channel(&preview.worker))
            .count();
        if all.len() >= PREVIEWS_AT_ONCE || of_this_worker >= PREVIEWS_OF_ONE_WORKER {
            return Err(NoPreview::TooMany);
        }
        let ticket = Uuid::new_v4();
        all.insert(ticket, preview.clone());
        Ok(ticket)
    }

    async fn shown(&self, ticket: Uuid) -> Result<Arc<Preview>, NotShown> {
        let preview = self.all().get(&ticket).cloned();
        let preview = preview.ok_or(NotShown::NoSuchTicket)?;
        let open = !*preview.closed.borrow() && matches!(preview.worker.has_changed(), Ok(false));
        if !open || !self.still_allowed(&preview).await {
            return Err(NotShown::NotAllowed);
        }
        Ok(preview)
    }

    async fn still_allowed(&self, preview: &Preview) -> bool {
        if !self.may.still(&preview.session).await {
            return false;
        }
        let worker = self
            .workers
            .of(&preview.session, &preview.conversation)
            .await;
        worker.is_some_and(|worker| {
            worker.same_channel(&preview.worker) && matches!(worker.has_changed(), Ok(false))
        })
    }

    async fn reach(&self, preview: &Preview) -> Option<Box<dyn PreviewStream>> {
        let mut closed = preview.closed.subscribe();
        tokio::select! {
            biased;
            () = is_set(&mut closed) => None,
            stream = connect_owned(self.connections.as_ref(), preview.port, &preview.worker) => stream,
        }
    }

    async fn speaks_http(&self, preview: &Preview) -> Option<()> {
        let mut stream = self.reach(preview).await?;
        let port = preview.port;
        let asks =
            format!("HEAD / HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(asks.as_bytes()).await.ok()?;
        let mut prefix = [0; 7];
        stream.read_exact(&mut prefix).await.ok()?;
        (prefix == *b"HTTP/1.").then_some(())
    }

    async fn watch_over(self: Arc<Self>, ticket: Uuid, preview: Arc<Preview>) {
        let cause = self.until_it_ends(&preview).await;
        self.all().remove(&ticket);
        preview.closed.send_replace(true);
        tracing::info!(
            conversation = %preview.conversation,
            port = preview.port,
            principal = %preview.session.context().principal_id().as_str(),
            cause,
            "preview closed"
        );
    }

    async fn until_it_ends(&self, preview: &Preview) -> &'static str {
        let held_too_late = nessa_timer::clock::sleep(HELD_WITHIN);
        tokio::pin!(held_too_late);
        let mut ask_again = nessa_timer::clock::interval(ASKED_AGAIN_EVERY);
        let mut worker = preview.worker.clone();
        let mut closed = preview.closed.subscribe();
        let mut gateway_closes = self.gateway_closes.clone();
        loop {
            tokio::select! {
                _ = worker.changed() => return "worker closed",
                () = is_set(&mut gateway_closes) => return "gateway closed",
                () = is_set(&mut closed) => return "control closed",
                () = &mut held_too_late, if !preview.held.load(Ordering::Acquire) => {
                    return "control timed out";
                }
                _ = ask_again.tick() => if !self.still_allowed(preview).await {
                    return "access revoked";
                },
            }
        }
    }
}
