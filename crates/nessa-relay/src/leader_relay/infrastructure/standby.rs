use super::{wire, RelayTiming};
use nessa_deployment::application::{
    relay_target, Admission, LeaderRoute, RelayTarget, Route, WorkloadIdentity,
};
use nessa_deployment::SlotId;
use nessa_enterprise::infrastructure::served::tls;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;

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
    let (stop, mut stopped) = oneshot::channel();
    let standby = Standby {
        me,
        route,
        identity,
        timing,
    };
    let task = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                _ = &mut stopped => return listener,
                accepted = listener.accept() => match accepted {
                    Ok((client, _)) => {
                        tokio::spawn(standby.clone().relay(client));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "standby accept failed");
                        nessa_timer::clock::sleep(standby.timing.route_poll).await;
                    }
                },
            }
        }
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
