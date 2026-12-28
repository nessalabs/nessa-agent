use super::{
    connection::{NativeConnectionCompletion, NativeConnectionTask},
    NativeConnectionError, NativeConnectionFailure, NativeEnrollmentConnections, RelayPermit,
    TunnelPermit,
};
use nessa_auth_pairing::{adapters::pairing::CryptoRng, adapters::pairing::RngCore};
use nessa_protocol::pairing::socket::worker_fault;
use nessa_timer::clock;
use socket2::{SockRef, TcpKeepalive};
use std::{
    future::Future,
    io::{Error as IoError, ErrorKind, Result as IoResult},
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream as TokioTcpStream},
    task::{JoinError, JoinSet},
};

const SILENT_BEFORE_ASKED: Duration = Duration::from_secs(60);
const ASKED_AGAIN: Duration = Duration::from_secs(15);
#[cfg(any(target_os = "linux", target_os = "android"))]
const UNACKNOWLEDGED_BEFORE_ENDED: Duration = Duration::from_secs(180);

const FIRST_PAUSE: Duration = Duration::from_millis(50);
const LONGEST_PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub enum Accepted {
    Connection(TcpStream),
    Relayed(TcpStream, RelayPermit),
    Tunneled(TcpStream, TunnelPermit),
    AcceptFailed(IoError),
    ConnectionUnusable(IoError),
}

pub trait EnrollmentAccept: Send {
    fn accept(&mut self) -> impl Future<Output = Accepted> + Send;
}

pub struct TcpEnrollmentAccept(TcpListener);
impl TcpEnrollmentAccept {
    pub fn new(socket: TcpListener) -> Self {
        Self(socket)
    }
    pub fn local_address(&self) -> IoResult<SocketAddr> {
        self.0.local_addr()
    }
}
impl EnrollmentAccept for TcpEnrollmentAccept {
    async fn accept(&mut self) -> Accepted {
        match self.0.accept().await {
            Ok((stream, _)) => match end_when_silent(&stream).and_then(|()| stream.into_std()) {
                Ok(stream) => Accepted::Connection(stream),
                Err(error) => Accepted::ConnectionUnusable(error),
            },
            Err(error) => Accepted::AcceptFailed(error),
        }
    }
}

fn end_when_silent(stream: &TokioTcpStream) -> IoResult<()> {
    let socket = SockRef::from(stream);
    let asked = TcpKeepalive::new()
        .with_time(SILENT_BEFORE_ASKED)
        .with_interval(ASKED_AGAIN);
    socket.set_tcp_keepalive(&asked)?;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    socket.set_tcp_user_timeout(Some(UNACKNOWLEDGED_BEFORE_ENDED))?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AcceptStep {
    Skip,
    Pause,
    Stop,
}
fn accept_step(error: &IoError) -> AcceptStep {
    let code = error.raw_os_error();
    if code.is_some_and(|code| LISTENER_INVALID.contains(&code)) {
        return AcceptStep::Stop;
    }
    if matches!(
        error.kind(),
        ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::Interrupted
    ) || code.is_some_and(|code| CONNECTION_FAILED.contains(&code))
    {
        return AcceptStep::Skip;
    }
    AcceptStep::Pause
}
#[cfg(unix)]
const LISTENER_INVALID: [i32; 4] = [libc::EBADF, libc::EINVAL, libc::ENOTSOCK, libc::EFAULT];
#[cfg(windows)]
const LISTENER_INVALID: [i32; 4] = [10009, 10022, 10038, 10014];
#[cfg(not(any(unix, windows)))]
const LISTENER_INVALID: [i32; 0] = [];
#[cfg(target_os = "linux")]
const CONNECTION_FAILED: [i32; 10] = [
    libc::ENETDOWN,
    libc::EPROTO,
    libc::ENOPROTOOPT,
    libc::EHOSTDOWN,
    libc::ENONET,
    libc::EHOSTUNREACH,
    libc::EOPNOTSUPP,
    libc::ENETUNREACH,
    libc::EPERM,
    libc::ETIMEDOUT,
];
#[cfg(all(unix, not(target_os = "linux")))]
const CONNECTION_FAILED: [i32; 9] = [
    libc::ENETDOWN,
    libc::EPROTO,
    libc::ENOPROTOOPT,
    libc::EHOSTDOWN,
    libc::EHOSTUNREACH,
    libc::EOPNOTSUPP,
    libc::ENETUNREACH,
    libc::EPERM,
    libc::ETIMEDOUT,
];
#[cfg(not(unix))]
const CONNECTION_FAILED: [i32; 0] = [];

pub struct NativeEnrollmentListener<A: EnrollmentAccept = TcpEnrollmentAccept> {
    socket: Option<A>,
    connections: Arc<NativeEnrollmentConnections>,
}
impl<A: EnrollmentAccept> NativeEnrollmentListener<A> {
    pub fn new(socket: A, connections: Arc<NativeEnrollmentConnections>) -> Self {
        Self {
            socket: Some(socket),
            connections,
        }
    }
    pub async fn run<R, E, S, F>(mut self, entropy: E, stop: S, failed: F) -> IoResult<()>
    where
        R: RngCore + CryptoRng + Send + 'static,
        E: Fn() -> R,
        S: Future<Output = ()>,
        F: FnOnce(ErrorKind),
    {
        let mut socket = self
            .socket
            .take()
            .expect("socket is present until run consumes the listener");
        let mut tasks = JoinSet::new();
        let mut pause: Option<Duration> = None;
        tokio::pin!(stop);
        let outcome = loop {
            let accepted = tokio::select! {
                biased;
                () = &mut stop => break Ok(()),
                Some(result) = tasks.join_next(), if !tasks.is_empty() => {
                    observe(result);
                    continue;
                }
                accepted = socket.accept() => accepted,
            };
            let error = match accepted {
                Accepted::Connection(stream) => {
                    pause = None;
                    dispatch(self.connections.start(stream, entropy()), &mut tasks);
                    continue;
                }
                Accepted::Relayed(stream, permit) => {
                    dispatch(
                        self.connections.start_relayed(stream, permit, entropy()),
                        &mut tasks,
                    );
                    continue;
                }
                Accepted::Tunneled(stream, permit) => {
                    dispatch(
                        self.connections.start_tunneled(stream, permit, entropy()),
                        &mut tasks,
                    );
                    continue;
                }
                Accepted::ConnectionUnusable(error) => {
                    tracing::debug!(kind = ?error.kind(), "Native enrollment connection unusable");
                    continue;
                }
                Accepted::AcceptFailed(error) => error,
            };
            match accept_step(&error) {
                AcceptStep::Skip => {
                    tracing::debug!(kind = ?error.kind(), "Native enrollment accept skipped");
                }
                AcceptStep::Pause => {
                    let wait = pause.map_or(FIRST_PAUSE, |last| (last * 2).min(LONGEST_PAUSE));
                    pause = Some(wait);
                    tracing::warn!(?wait, kind = ?error.kind(), "Native enrollment accept failed; pausing");
                    tokio::select! {
                        biased;
                        () = &mut stop => break Ok(()),
                        () = clock::sleep(wait) => {}
                    }
                }
                AcceptStep::Stop => break Err(error),
            }
        };
        drop(socket);
        self.connections.close();
        finish(outcome, failed, &mut tasks, &self.connections).await
    }
}
async fn finish(
    outcome: IoResult<()>,
    failed: impl FnOnce(ErrorKind),
    tasks: &mut JoinSet<NativeConnectionCompletion>,
    connections: &NativeEnrollmentConnections,
) -> IoResult<()> {
    if let Err(error) = &outcome {
        failed(error.kind());
    }
    while let Some(result) = tasks.join_next().await {
        observe(result);
    }
    connections.shutdown().await;
    outcome
}
impl<A: EnrollmentAccept> Drop for NativeEnrollmentListener<A> {
    fn drop(&mut self) {
        self.connections.close();
    }
}
fn dispatch(
    started: Result<NativeConnectionTask, NativeConnectionError>,
    tasks: &mut JoinSet<NativeConnectionCompletion>,
) {
    match started {
        Ok(task) => {
            tasks.spawn(task.complete());
        }
        Err(error) if error.failure == NativeConnectionFailure::Capacity => {}
        Err(error) => tracing::debug!(?error, "Native enrollment dispatch refused"),
    }
}
fn observe(result: Result<NativeConnectionCompletion, JoinError>) {
    match result.map(|completion| completion.into_result()) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::debug!(?error, "Native enrollment peer refused"),
        Err(error) => {
            tracing::debug!(fault = ?worker_fault(error), "Native enrollment observer fault")
        }
    }
}

#[cfg(test)]
#[path = "../../tests/accepted_socket.rs"]
mod accepted_socket_tests;
