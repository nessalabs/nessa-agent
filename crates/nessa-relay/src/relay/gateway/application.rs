use nessa_auth_ports::application::org_relay::OrgRelayServe;
use nessa_device_pairing::tunnel::application::DeviceTunnelSecrets;
use nessa_protocol::relay::wire::{next_frame, read_frame, write_frame};
use nessa_protocol::relay::{
    Credential, GatewayKey, JoinToken, PublishedOrigin, RelayFrame, JOIN_DEADLINE, PING_INTERVAL,
    PREAMBLE_DEADLINE,
};
use nessa_timer::{within, Timer};
use std::{future::Future, io, pin::Pin, sync::Arc, time::Duration};
use tokio::{
    io::{split, AsyncRead, AsyncWrite},
    sync::{mpsc, watch},
    task::JoinSet,
};

const SILENCE: Duration = Duration::from_secs(PING_INTERVAL.as_secs() * 2);

#[derive(Debug, Clone, Copy)]
pub struct Backoff {
    pub first: Duration,
    pub most: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(1),
            most: Duration::from_secs(60),
        }
    }
}

pub type PortFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait RelayDial<S>: Send + Sync {
    fn dial(&self) -> PortFuture<'_, io::Result<S>>;
}

pub trait RelayKey: Send + Sync {
    fn key(&self) -> GatewayKey;
    fn prove(&self, challenge: &[u8; 32]) -> Option<[u8; 64]>;
    fn sign_origin(&self, origin: &[u8]) -> Option<[u8; 64]>;
}

pub trait RelayAdmission<P>: Send + Sync {
    fn admit(&self) -> Option<P>;
}

pub struct Relayed<S, P> {
    pub stream: S,
    pub permit: P,
}

pub struct ThroughRelay<S, P> {
    pub dial: Arc<dyn RelayDial<S>>,
    pub key: Arc<dyn RelayKey>,
    pub admission: Arc<dyn RelayAdmission<P>>,
    pub timer: Arc<dyn Timer>,
    pub joined: mpsc::Sender<Relayed<S, P>>,
    pub address: watch::Receiver<Option<PublishedOrigin>>,
    pub secrets: Arc<dyn DeviceTunnelSecrets>,
    pub org: Option<watch::Receiver<Option<OrgRelayServe>>>,
}

impl<S, P> ThroughRelay<S, P>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    P: Send + 'static,
{
    pub async fn serve(self, backoff: Backoff, mut stop: watch::Receiver<bool>) {
        let mut wait = backoff.first;
        let mut org = self.org.clone();
        loop {
            if let Some(org) = org.as_mut() {
                org.borrow_and_update();
            }
            let registered = tokio::select! {
                biased;
                () = stopped(&mut stop) => return,
                registered = self.register() => registered,
            };
            match registered {
                Ok(stream) => {
                    let since = self.timer.now();
                    self.serve_registration(stream, stop.clone(), org.clone())
                        .await;
                    if self.timer.now().since(since) >= backoff.most {
                        wait = backoff.first;
                    }
                }
                Err(Unregistered::Unprovable) => {
                    tracing::error!("the gateway key cannot make its relay proof; not registering");
                    return;
                }
                Err(Unregistered::Unlinked) => {
                    let Some(org) = org.as_mut() else { return };
                    tokio::select! {
                        biased;
                        () = stopped(&mut stop) => return,
                        changed = org.changed() => if changed.is_err() { return },
                    }
                    wait = backoff.first;
                    continue;
                }
                Err(Unregistered::Failed(error)) => {
                    tracing::warn!(%error, ?wait, "registering with the relay failed")
                }
            }
            tokio::select! {
                biased;
                () = stopped(&mut stop) => return,
                () = self.timer.sleep(wait) => {}
            }
            wait = (wait * 2).min(backoff.most);
        }
    }

    async fn register(&self) -> Result<S, Unregistered> {
        let deadline = self.timer.now() + PREAMBLE_DEADLINE;
        let key = self.key.key();
        let credential = match &self.org {
            None => None,
            Some(org) => {
                let registration = org
                    .borrow()
                    .as_ref()
                    .map(|serve| serve.registration.clone().into_bytes())
                    .ok_or(Unregistered::Unlinked)?;
                Some(Credential::new(registration).ok_or(Unregistered::Unlinked)?)
            }
        };
        let preamble = async {
            let mut stream = self.dial.dial().await?;
            write_frame(&mut stream, RelayFrame::Serve { key }).await?;
            let RelayFrame::Challenge { nonce } = read_frame(&mut stream).await? else {
                return Err(unexpected("a challenge").into());
            };
            if let Some(bytes) = credential {
                write_frame(&mut stream, RelayFrame::Credential { bytes }).await?;
            }
            let signature = self.key.prove(&nonce).ok_or(Unregistered::Unprovable)?;
            write_frame(&mut stream, RelayFrame::Proof { signature }).await?;
            match read_frame(&mut stream).await? {
                RelayFrame::Registered => Ok::<_, Unregistered>(stream),
                _ => Err(unexpected("Registered").into()),
            }
        };
        within(&*self.timer, deadline, preamble)
            .await
            .unwrap_or_else(|_| Err(io::Error::from(io::ErrorKind::TimedOut).into()))
    }

    async fn serve_registration(
        &self,
        stream: S,
        mut stop: watch::Receiver<bool>,
        mut org: Option<watch::Receiver<Option<OrgRelayServe>>>,
    ) {
        let (reader, mut writer) = split(stream);
        let mut reading = Box::pin(next_frame(reader));
        let mut legs = JoinSet::new();
        let mut silent = self.timer.now() + SILENCE;
        let mut published = self.address.clone();
        let mut watch_address = true;
        let current = *published.borrow_and_update();
        if let Some(origin) = current {
            if !self.publish(&mut writer, origin).await {
                return;
            }
        }
        loop {
            tokio::select! {
                biased;
                () = stopped(&mut stop) => return,
                Some(_) = legs.join_next(), if !legs.is_empty() => {}
                (reader, frame) = &mut reading => {
                    silent = self.timer.now() + SILENCE;
                    match frame {
                        Ok(RelayFrame::Ping) => {
                            let answered = tokio::select! {
                                biased;
                                () = stopped(&mut stop) => return,
                                answered = self.send(&mut writer, RelayFrame::Pong) => answered,
                            };
                            if !answered {
                                return;
                            }
                        }
                        Ok(RelayFrame::Incoming { token }) => self.incoming(&mut legs, token),
                        Ok(RelayFrame::Admit { token, nonce, mac }) => {
                            let allow = self.secrets.authorize_lookup(&self.key.key(), &nonce, &mac);
                            let frame = if allow {
                                RelayFrame::Allow { token }
                            } else {
                                RelayFrame::Deny { token }
                            };
                            let answered = tokio::select! {
                                biased;
                                () = stopped(&mut stop) => return,
                                answered = self.send(&mut writer, frame) => answered,
                            };
                            if !answered {
                                return;
                            }
                        }
                        Ok(other) => {
                            tracing::debug!(frame = ?other, "relay sent an unexpected frame");
                            return;
                        }
                        Err(error) => {
                            tracing::info!(kind = ?error.kind(), "relay registration ended");
                            return;
                        }
                    }
                    reading = Box::pin(next_frame(reader));
                }
                changed = published.changed(), if watch_address => {
                    match changed {
                        Ok(()) => {
                            let origin = match *published.borrow_and_update() {
                                Some(origin) => origin,
                                None => PublishedOrigin::clear(),
                            };
                            if !self.publish(&mut writer, origin).await {
                                return;
                            }
                        }
                        Err(_) => watch_address = false,
                    }
                }
                () = self.timer.sleep_until(silent) => {
                    tracing::info!("relay registration went silent");
                    return;
                }
                _ = changed(&mut org) => return,
            }
        }
    }

    fn incoming(&self, legs: &mut JoinSet<()>, token: JoinToken) {
        let Some(permit) = self.admission.admit() else {
            tracing::debug!("relay permits all held; a relayed reader is not accepted");
            return;
        };
        let dial = self.dial.clone();
        let key = self.key.key();
        let timer = self.timer.clone();
        let joined = self.joined.clone();
        legs.spawn(async move {
            let deadline = timer.now() + JOIN_DEADLINE;
            let leg = async {
                let mut stream = dial.dial().await?;
                write_frame(&mut stream, RelayFrame::Accept { key, token }).await?;
                match read_frame(&mut stream).await? {
                    RelayFrame::Joined => Ok(stream),
                    _ => Err(unexpected("Joined")),
                }
            };
            match within(&*timer, deadline, leg).await {
                Ok(Ok(stream)) => {
                    let _ = joined.send(Relayed { stream, permit }).await;
                }
                Ok(Err(error)) => tracing::debug!(kind = ?error.kind(), "relay accept failed"),
                Err(_) => tracing::debug!("relay accept timed out"),
            }
        });
    }

    async fn publish(
        &self,
        stream: &mut (impl AsyncWrite + Unpin),
        origin: PublishedOrigin,
    ) -> bool {
        let Some(frame) = self.signed_publish(origin) else {
            tracing::error!("the gateway key cannot sign its tunnel origin");
            return true;
        };
        self.send(stream, frame).await
    }

    fn signed_publish(&self, origin: PublishedOrigin) -> Option<RelayFrame> {
        if origin.as_bytes().is_empty() {
            return Some(RelayFrame::Publish {
                origin: Box::new(PublishedOrigin::clear()),
            });
        }
        let text = origin.text()?;
        let signature = self.key.sign_origin(text.as_bytes())?;
        Some(RelayFrame::Publish {
            origin: Box::new(PublishedOrigin::signed(&signature, text)?),
        })
    }

    async fn send(&self, stream: &mut (impl AsyncWrite + Unpin), frame: RelayFrame) -> bool {
        let deadline = self.timer.now() + PING_INTERVAL;
        matches!(
            within(&*self.timer, deadline, write_frame(stream, frame)).await,
            Ok(Ok(()))
        )
    }
}

async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

async fn changed(org: &mut Option<watch::Receiver<Option<OrgRelayServe>>>) {
    match org {
        Some(org) => {
            if org.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
        None => std::future::pending().await,
    }
}

#[derive(Debug)]
enum Unregistered {
    Unprovable,
    Unlinked,
    Failed(io::Error),
}

impl From<io::Error> for Unregistered {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

fn unexpected(wanted: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("the relay did not answer with {wanted}"),
    )
}

#[cfg(test)]
#[path = "../../../tests/relay/gateway.rs"]
mod tests;
