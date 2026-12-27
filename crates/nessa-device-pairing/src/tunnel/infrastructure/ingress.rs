use super::super::application::DeviceTunnelSecrets;
use crate::infrastructure::{
    Accepted, EnrollmentAccept, NativeEnrollmentConnections, TunnelPermit,
};
use nessa_client_core::tunnel::{bridge, loopback_pair, websocket_config};
use nessa_protocol::tunnel::{TunnelSecret, TUNNEL_PATH, TUNNEL_SECRET_HEADER};
use nessa_timer::clock;
use std::{
    io,
    net::TcpStream as StdStream,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{mpsc, watch, OwnedSemaphorePermit, Semaphore},
    task::JoinSet,
};
use tokio_tungstenite::tungstenite::{
    handshake::server::{ErrorResponse, Request, Response},
    http::StatusCode,
};

const UPGRADE_DEADLINE: Duration = Duration::from_secs(10);
const PREAUTH_CAPACITY: usize = 4;
const PAIR_DEADLINE: Duration = Duration::from_secs(5);

pub struct Tunneled<P = TunnelPermit> {
    pub stream: StdStream,
    pub permit: P,
}

pub trait TunnelAdmission<P>: Send + Sync {
    fn admit(&self) -> Option<P>;
}

impl TunnelAdmission<TunnelPermit> for NativeEnrollmentConnections {
    fn admit(&self) -> Option<TunnelPermit> {
        self.tunnel_permit()
    }
}

#[cfg_attr(not(unix), allow(dead_code))]
pub struct TunnelIngress<P = TunnelPermit> {
    listener: TcpListener,
    admission: Arc<dyn TunnelAdmission<P>>,
    secrets: Arc<dyn DeviceTunnelSecrets>,
    joined: mpsc::Sender<Tunneled<P>>,
}

#[cfg_attr(not(unix), allow(dead_code))]
impl<P: Send + 'static> TunnelIngress<P> {
    pub fn new(
        listener: TcpListener,
        admission: Arc<dyn TunnelAdmission<P>>,
        secrets: Arc<dyn DeviceTunnelSecrets>,
        joined: mpsc::Sender<Tunneled<P>>,
    ) -> Self {
        Self {
            listener,
            admission,
            secrets,
            joined,
        }
    }

    pub async fn serve(self, mut stop: watch::Receiver<bool>) {
        let mut bridges = JoinSet::new();
        let preauth = Arc::new(Semaphore::new(PREAUTH_CAPACITY));
        loop {
            let accepted = tokio::select! {
                biased;
                _ = stop.wait_for(|stopped| *stopped) => return,
                Some(_) = bridges.join_next(), if !bridges.is_empty() => continue,
                accepted = self.listener.accept() => accepted,
            };
            let stream = match accepted {
                Ok((stream, _)) => stream,
                Err(error) => {
                    tracing::debug!(kind = ?error.kind(), "tunnel ingress accept failed");
                    tokio::select! {
                        biased;
                        _ = stop.wait_for(|stopped| *stopped) => return,
                        () = clock::sleep(Duration::from_millis(50)) => {}
                    }
                    continue;
                }
            };
            let Ok(slot) = preauth.clone().try_acquire_owned() else {
                drop(stream);
                continue;
            };
            let admission = self.admission.clone();
            let secrets = self.secrets.clone();
            let joined = self.joined.clone();
            bridges.spawn(async move {
                if let Err(error) = take(stream, admission, secrets, joined, slot).await {
                    tracing::debug!(%error, "tunnel connection refused");
                }
            });
        }
    }
}

#[allow(clippy::result_large_err)]
async fn take<P: Send>(
    stream: tokio::net::TcpStream,
    admission: Arc<dyn TunnelAdmission<P>>,
    secrets: Arc<dyn DeviceTunnelSecrets>,
    joined: mpsc::Sender<Tunneled<P>>,
    slot: OwnedSemaphorePermit,
) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let held: Arc<Mutex<Option<P>>> = Arc::new(Mutex::new(None));
    let held_in = held.clone();
    let upgrade = tokio_tungstenite::accept_hdr_async_with_config(
        stream,
        move |request: &Request, response: Response| {
            admit_request(request, response, &secrets, &admission, &held_in)
        },
        Some(websocket_config()),
    );
    let websocket = nessa_timer::clock::timeout(UPGRADE_DEADLINE, upgrade)
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let permit = held
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .take()
        .ok_or_else(|| io::Error::from(io::ErrorKind::PermissionDenied))?;
    drop(slot);
    let (ours, theirs) = loopback_pair(PAIR_DEADLINE).await?;
    joined
        .send(Tunneled {
            stream: theirs,
            permit,
        })
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::NotConnected))?;
    bridge(websocket, ours).await;
    Ok(())
}

#[allow(clippy::result_large_err)]
fn admit_request<P>(
    request: &Request,
    response: Response,
    secrets: &Arc<dyn DeviceTunnelSecrets>,
    admission: &Arc<dyn TunnelAdmission<P>>,
    held: &Mutex<Option<P>>,
) -> Result<Response, ErrorResponse> {
    let presented = presented_secret(request)?;
    if !secrets.accepts(&presented) {
        return Err(refused(StatusCode::UNAUTHORIZED));
    }
    let Some(permit) = admission.admit() else {
        return Err(refused(StatusCode::SERVICE_UNAVAILABLE));
    };
    *held.lock().unwrap_or_else(|error| error.into_inner()) = Some(permit);
    Ok(response)
}

#[allow(clippy::result_large_err)]
fn presented_secret(request: &Request) -> Result<[u8; 32], ErrorResponse> {
    let path = request.uri().path();
    let from_path = if path == TUNNEL_PATH {
        None
    } else if let Some(rest) = path.strip_prefix(TUNNEL_PATH) {
        let rest = rest
            .strip_prefix('/')
            .filter(|rest| !rest.is_empty() && !rest.contains('/'));
        let Some(rest) = rest else {
            return Err(refused(StatusCode::NOT_FOUND));
        };
        Some(rest)
    } else {
        return Err(refused(StatusCode::NOT_FOUND));
    };
    if let Some(value) = request.headers().get(TUNNEL_SECRET_HEADER) {
        let Ok(text) = value.to_str() else {
            return Err(refused(StatusCode::UNAUTHORIZED));
        };
        return TunnelSecret::decode(text)
            .map(|secret| *secret.expose())
            .ok_or_else(|| refused(StatusCode::UNAUTHORIZED));
    }
    from_path
        .and_then(TunnelSecret::decode)
        .map(|secret| *secret.expose())
        .ok_or_else(|| refused(StatusCode::UNAUTHORIZED))
}

fn refused(status: StatusCode) -> ErrorResponse {
    let mut refused = ErrorResponse::new(None);
    *refused.status_mut() = status;
    refused
}

pub struct TunneledAccept<A> {
    socket: A,
    joined: mpsc::Receiver<Tunneled>,
    open: bool,
}

impl<A> TunneledAccept<A> {
    pub fn new(socket: A, joined: mpsc::Receiver<Tunneled>) -> Self {
        Self {
            socket,
            joined,
            open: true,
        }
    }
}

impl<A: EnrollmentAccept> EnrollmentAccept for TunneledAccept<A> {
    async fn accept(&mut self) -> Accepted {
        loop {
            tokio::select! {
                accepted = self.socket.accept() => return accepted,
                tunneled = self.joined.recv(), if self.open => match tunneled {
                    Some(Tunneled { stream, permit }) => return Accepted::Tunneled(stream, permit),
                    None => self.open = false,
                },
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/tunnel/ingress.rs"]
mod tests;
