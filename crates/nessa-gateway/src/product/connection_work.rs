use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{
    Connected, ConnectionGone, ConnectionId, ConnectionIds, Event, OnConnection, OnConnections,
    Opened, Tell, UntilItEnds,
};
use tokio::sync::{mpsc, watch, Semaphore};

use super::socket::QueuedResponse;

#[derive(Default)]
pub struct ConnectionWork {
    ids: ConnectionIds,
    areas: OnConnections,
}

impl ConnectionWork {
    pub(super) fn of(areas: OnConnections) -> Self {
        Self {
            ids: ConnectionIds::default(),
            areas,
        }
    }

    pub(super) fn open(
        &self,
        session: &AuthenticatedSession,
        lane: mpsc::WeakSender<QueuedResponse>,
        slots: Arc<Semaphore>,
    ) -> (ConnectionId, UntilItEnds) {
        let id = self.ids.next();
        let (live, ended) = watch::channel(());
        let kept = self.areas.opened(Opened {
            id,
            organization: session.context().organization_id().clone(),
            principal: session.context().principal_id().clone(),
            tell: Arc::new(SocketTell { lane, slots, ended }),
        });
        (id, Box::new((live, kept)))
    }

    pub(super) fn connected(
        &self,
        session: &AuthenticatedSession,
        connection: Option<ConnectionId>,
        client: Option<&str>,
    ) -> Connected {
        Connected {
            session: session.clone(),
            connection: connection.unwrap_or_else(|| self.ids.next()),
            client: client.map(Arc::from),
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
        lane.send(QueuedResponse::pushed(event.name, event.payload, slot))
            .await
            .map_err(|_| ConnectionGone)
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
