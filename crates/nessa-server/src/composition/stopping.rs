use axum::{serve::Listener, Router};
use nessa_timer::clock;
use std::{future::Future, io::Error, net::SocketAddr, pin::pin, time::Duration};
use tokio::{net::TcpStream, sync::watch, task::JoinError};

pub(super) const READS_END: Duration = Duration::from_secs(10);
const CLEANUP_ENDS: Duration = Duration::from_secs(20);
const CONNECTIONS_END: Duration = Duration::from_secs(1);

#[cfg(unix)]
pub(super) type UnixListener = tokio::net::UnixListener;
#[cfg(not(unix))]
pub(super) type UnixListener = std::convert::Infallible;

pub(super) async fn serve_with_cleanup(
    listener: impl Listener<Io = TcpStream, Addr = SocketAddr>,
    unix: Option<UnixListener>,
    router: Router,
    signal: impl Future<Output = ()> + Send + 'static,
    cleanup: impl Future<Output = ()> + Send + 'static,
) -> (Result<(), Error>, Result<(), JoinError>) {
    let (stop, stopped) = watch::channel(false);
    let mut cleanup = tokio::spawn(async move {
        signal.await;
        let _ = stop.send(true);
        if clock::timeout(CLEANUP_ENDS, cleanup).await.is_err() {
            tracing::error!("the gateway's cleanup took too long and was cut off");
        }
    });
    let mut serving = pin!(serve(listener, unix, router, stopped));
    tokio::select! {
        served = &mut serving => (served, cleanup.await),
        cleaned = &mut cleanup => {
            let served = clock::timeout(CONNECTIONS_END, serving).await;
            let served = served.unwrap_or_else(|_| {
                tracing::warn!("connections were still open when the gateway stopped");
                Ok(())
            });
            (served, cleaned)
        }
    }
}

async fn serve(
    listener: impl Listener<Io = TcpStream, Addr = SocketAddr>,
    unix: Option<UnixListener>,
    router: Router,
    stopped: watch::Receiver<bool>,
) -> Result<(), Error> {
    let until_stopped = |mut stopped: watch::Receiver<bool>| async move {
        let _ = stopped.wait_for(|stopped| *stopped).await;
    };
    #[cfg(unix)]
    let unix = unix.map(|unix| {
        let serving = axum::serve(unix, router.clone())
            .with_graceful_shutdown(until_stopped(stopped.clone()));
        let task = tokio::spawn(async move { serving.await });
        task
    });
    #[cfg(not(unix))]
    let unix: Option<tokio::task::JoinHandle<Result<(), Error>>> = unix.map(|never| match never {});
    let served = axum::serve(listener, router)
        .with_graceful_shutdown(until_stopped(stopped))
        .await;
    match unix {
        Some(unix) => match unix.await {
            Ok(unix_served) => served.and(unix_served),
            Err(error) => served.and(Err(Error::other(error.to_string()))),
        },
        None => served,
    }
}

#[cfg(test)]
#[path = "../../tests/composition/stopping.rs"]
mod tests;
