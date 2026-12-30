use super::{wire, RelayTiming};
use nessa_deployment::application::{
    relay_target, Admission, LeaderRoute, RelayTarget, Route, WorkloadIdentity,
};
use nessa_deployment::SlotId;
use nessa_enterprise::infrastructure::served::tls;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio_rustls::TlsConnector;

const MAX_CONNECTIONS: usize = 1024;

pub struct StandbyRelay {
    stop: oneshot::Sender<()>,
    task: JoinHandle<TcpListener>,
}

impl StandbyRelay {
    pub async fn stop(self) -> std::io::Result<TcpListener> {
        let _ = self.stop.send(());
        self.task.await.map_err(std::io::Error::other)
    }
}

#[derive(Clone)]
struct Standby {
    me: SlotId,
    route: Arc<dyn LeaderRoute>,
    identity: Arc<dyn WorkloadIdentity>,
    timing: RelayTiming,
}

pub fn stand_by(
    listener: TcpListener,
    me: SlotId,
    route: Arc<dyn LeaderRoute>,
    identity: Arc<dyn WorkloadIdentity>,
    timing: RelayTiming,
) -> StandbyRelay {
    stand_by_with_limit(listener, me, route, identity, timing, MAX_CONNECTIONS)
}

pub(super) fn stand_by_with_limit(
    listener: TcpListener,
    me: SlotId,
    route: Arc<dyn LeaderRoute>,
    identity: Arc<dyn WorkloadIdentity>,
    timing: RelayTiming,
    max_connections: usize,
) -> StandbyRelay {
    let (stop, mut stopped) = oneshot::channel();
    let standby = Standby {
        me,
        route,
        identity,
        timing,
    };
    let limit = Arc::new(Semaphore::new(max_connections));
    let task = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                biased;
                _ = &mut stopped => break,
                Some(_) = connections.join_next(), if !connections.is_empty() => {}
                accepted = listener.accept() => match accepted {
                    Ok((client, _)) => {
                        let Ok(permit) = limit.clone().try_acquire_owned() else {
                            tracing::debug!("standby relay at its connection limit; closed one");
                            continue;
                        };
                        let standby = standby.clone();
                        connections.spawn(async move {
                            standby.relay(client).await;
                            drop(permit);
                        });
                    }
                    Err(error) => {
                        tracing::warn!(%error, "standby accept failed");
                        tokio::select! {
                            biased;
                            _ = &mut stopped => break,
                            () = nessa_timer::clock::sleep(standby.timing.route_poll) => {}
                        }
                    }
                },
            }
        }
        connections.shutdown().await;
        listener
    });
    StandbyRelay { stop, task }
}

impl Standby {
    async fn relay(self, mut client: TcpStream) {
        let Some(leader) = self.leader().await else {
            tracing::info!("no leader to relay to; closing the socket");
            return;
        };
        let dialed = nessa_timer::clock::timeout(self.timing.handshake, self.dial(&leader)).await;
        let mut upstream = match dialed {
            Ok(Ok(Some(upstream))) => upstream,
            Ok(Ok(None)) => {
                tracing::info!(
                    epoch = leader.epoch.get(),
                    "the leader refused the relay; closing the socket"
                );
                return;
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "relay to the leader failed; closing the socket");
                return;
            }
            Err(_) => {
                tracing::warn!("relay to the leader took too long; closing the socket");
                return;
            }
        };
        if let Err(error) = tokio::io::copy_bidirectional(&mut client, &mut upstream).await {
            tracing::debug!(%error, "relayed socket ended");
        }
    }

    async fn leader(&self) -> Option<Route> {
        nessa_timer::clock::timeout(self.timing.route_wait, self.poll_leader())
            .await
            .ok()
    }

    async fn poll_leader(&self) -> Route {
        loop {
            if let Ok(route) = self.route.route().await {
                if let RelayTarget::Leader(route) = relay_target(route, &self.me) {
                    return route;
                }
            }
            nessa_timer::clock::sleep(self.timing.route_poll).await;
        }
    }

    async fn dial(
        &self,
        leader: &Route,
    ) -> std::io::Result<Option<tokio_rustls::client::TlsStream<TcpStream>>> {
        let credentials = self
            .identity
            .credentials()
            .await
            .map_err(std::io::Error::other)?;
        let dialing = tls::dialing(&credentials)?;
        let tcp = TcpStream::connect(leader.address.as_str()).await?;
        tcp.set_nodelay(true)?;
        let mut upstream = TlsConnector::from(dialing.config)
            .connect(dialing.name, tcp)
            .await?;
        Ok(match wire::ask(&mut upstream, leader.epoch).await? {
            Admission::Serve => Some(upstream),
            Admission::Refuse => None,
        })
    }
}
