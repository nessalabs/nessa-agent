use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{
    AskAgain, Connected, ConnectionGone, ConnectionId, ConnectionIds, Event, OnConnection,
    OnConnections, Opened, Tell, UntilItEnds,
};
use tokio::sync::{mpsc, watch, Semaphore};

use crate::product::operational_limits::EVENT_SLOTS;

use super::writer::{QueuedResponse, WireResponse};

#[derive(Default)]
pub(crate) struct ConnectionWork {
    ids: ConnectionIds,
    areas: OnConnections,
}

impl ConnectionWork {
    pub(in crate::product) fn of(areas: OnConnections) -> Self {
        Self {
            ids: ConnectionIds::default(),
            areas,
        }
    }

    pub(in crate::product::socket) fn next(&self) -> ConnectionId {
        self.ids.next()
    }

    pub(in crate::product::socket) fn open(
        &self,
        id: ConnectionId,
        session: &AuthenticatedSession,
        lane: mpsc::WeakSender<QueuedResponse>,
    ) -> UntilItEnds {
        let (live, ended) = watch::channel(());
        let slots = Arc::new(Semaphore::new(EVENT_SLOTS));
        let kept = self.areas.opened(Opened {
            id,
            organization: session.context().organization_id().clone(),
            principal: session.context().principal_id().clone(),
            credential: session.context().credential_id().clone(),
            tell: Arc::new(SocketTell { lane, slots, ended }),
        });
        Box::new((live, kept))
    }

    pub(in crate::product) fn connected(
        &self,
        session: &AuthenticatedSession,
        connection: Option<ConnectionId>,
        client: Option<&str>,
        asks: Arc<dyn AskAgain>,
    ) -> Connected {
        Connected {
            session: session.clone(),
            connection: connection.unwrap_or_else(|| self.ids.next()),
            client: client.map(Arc::from),
            asks,
        }
    }
}

struct SocketTell {
    lane: mpsc::WeakSender<QueuedResponse>,
    slots: Arc<Semaphore>,
    ended: watch::Receiver<()>,
}

impl SocketTell {
    async fn queue(&self, event: Event) -> Result<(), ConnectionGone> {
        let slot = self.slots.clone().acquire_owned().await;
        let slot = slot.map_err(|_| ConnectionGone)?;
        let lane = self.lane.upgrade().ok_or(ConnectionGone)?;
        let queued = QueuedResponse {
            message: WireResponse::Pushed {
                name: event.name,
                payload: Box::new(event.payload),
            },
            _slot: Arc::new(slot),
            _record_work: None,
            _mount: None,
        };
        lane.send(queued).await.map_err(|_| ConnectionGone)
    }
}

#[async_trait]
impl Tell for SocketTell {
    async fn tell(&self, event: Event) -> Result<(), ConnectionGone> {
        let mut ended = self.ended.clone();
        tokio::select! {
            biased;
            _ = ended.changed() => Err(ConnectionGone),
            queued = self.queue(event) => queued,
        }
    }
}
