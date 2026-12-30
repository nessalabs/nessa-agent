use super::{wire, RelayTiming};
use axum::Router;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto;
use hyper_util::service::TowerToHyperService;
use nessa_deployment::application::{admit, Admission, Standing, WorkloadIdentity};
use nessa_enterprise::infrastructure::served::tls;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio_rustls::server::TlsStream;
use tokio_rustls::TlsAcceptor;

#[derive(Clone)]
pub enum Serving {
    Standby,
    Leading { standing: Standing, router: Router },
}

pub async fn relay_endpoint(
    listener: TcpListener,
    identity: Arc<dyn WorkloadIdentity>,
    serving: watch::Receiver<Serving>,
    timing: RelayTiming,
) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(answer(
                    stream,
                    Arc::clone(&identity),
                    serving.clone(),
                    timing,
                ));
            }
            Err(error) => {
                tracing::warn!(%error, "relay endpoint accept failed");
                nessa_timer::clock::sleep(timing.route_poll).await;
            }
        }
    }
}

async fn answer(
    stream: TcpStream,
    identity: Arc<dyn WorkloadIdentity>,
    serving: watch::Receiver<Serving>,
    timing: RelayTiming,
) {
    let admitted =
        nessa_timer::clock::timeout(timing.handshake, admit_one(stream, identity, serving)).await;
    let (tls, router) = match admitted {
        Ok(Ok(Some(admitted))) => admitted,
        Ok(Ok(None)) => return,
        Ok(Err(error)) => {
            tracing::warn!(%error, "relayed socket refused");
            return;
        }
        Err(_) => {
            tracing::warn!("relayed socket took too long to name its epoch");
            return;
        }
    };
    let served = auto::Builder::new(TokioExecutor::new())
        .serve_connection_with_upgrades(TokioIo::new(tls), TowerToHyperService::new(router))
        .await;
    if let Err(error) = served {
        tracing::debug!(%error, "relayed socket ended");
    }
}

async fn admit_one(
    stream: TcpStream,
    identity: Arc<dyn WorkloadIdentity>,
    serving: watch::Receiver<Serving>,
) -> std::io::Result<Option<(TlsStream<TcpStream>, Router)>> {
    let credentials = identity
        .credentials()
        .await
        .map_err(std::io::Error::other)?;
    let accepting = tls::accepting(&credentials)?;
    let mut stream = TlsAcceptor::from(accepting.config).accept(stream).await?;
    if !tls::peer_is_named(stream.get_ref().1, &accepting.name) {
        tracing::warn!("relay peer is not a replica of this deployment");
        return Ok(None);
    }
    let Some(expected) = wire::expected(&mut stream).await? else {
        return Ok(None);
    };
    let current = serving.borrow().clone();
    let (admission, router) = match current {
        Serving::Leading { standing, router } => {
            (admit(standing.leading_at(), expected), Some(router))
        }
        Serving::Standby => (Admission::Refuse, None),
    };
    wire::answer(&mut stream, admission).await?;
    Ok(match (admission, router) {
        (Admission::Serve, Some(router)) => Some((stream, router)),
        _ => {
            tracing::info!(
                expected = expected.get(),
                "relayed socket refused: not leading at that epoch"
            );
            None
        }
    })
}
