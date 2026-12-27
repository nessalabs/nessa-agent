use super::child::ChildGateway;
use super::host::{DeploymentHost, Refusal};
use nessa_gateway::server::entrypoint::origin::HEALTH;
use nessa_deployment::DeploymentId;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UnixStream};
use tokio::sync::Semaphore;

pub const PLACEMENT_EPOCH_HEADER: &str = "Nessa-Placement-Epoch";
pub const MAX_HEAD_BYTES: usize = 32 * 1024;
const ACCEPT_PAUSE: Duration = Duration::from_millis(50);

pub trait Hosts: Send + Sync + 'static {
    fn deployment(&self, host: &str) -> Option<DeploymentId>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrontTiming {
    pub head: Duration,
    pub admit: Duration,
    pub connect: Duration,
    pub connections: usize,
}

impl Default for FrontTiming {
    fn default() -> Self {
        Self {
            head: Duration::from_secs(10),
            admit: Duration::from_secs(150),
            connect: Duration::from_secs(5),
            connections: 16 * 1024,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Head {
    pub host: String,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadError {
    Incomplete,
    Malformed,
}

pub fn head_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|at| at + 4)
}

pub fn read_head(bytes: &[u8]) -> Result<Head, HeadError> {
    let end = head_end(bytes).ok_or(HeadError::Incomplete)?;
    let text = std::str::from_utf8(&bytes[..end - 4]).map_err(|_| HeadError::Malformed)?;
    let mut lines = text.split("\r\n");
    let request = lines.next().ok_or(HeadError::Malformed)?;
    if request.contains(['\r', '\n']) {
        return Err(HeadError::Malformed);
    }
    let mut request = request.split(' ');
    let (Some(method), Some(target), Some(version), None) = (
        request.next(),
        request.next(),
        request.next(),
        request.next(),
    ) else {
        return Err(HeadError::Malformed);
    };
    if method.is_empty() || !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(HeadError::Malformed);
    }
    let mut host = None;
    for line in lines {
        if line.contains(['\r', '\n']) {
            return Err(HeadError::Malformed);
        }
        let (name, value) = line.split_once(':').ok_or(HeadError::Malformed)?;
        if name.is_empty() || name.contains(|c: char| c.is_ascii_whitespace()) {
            return Err(HeadError::Malformed);
        }
        if name.eq_ignore_ascii_case("host") && host.replace(value.trim()).is_some() {
            return Err(HeadError::Malformed);
        }
    }
    let host = host.filter(|host| !host.is_empty() && !host.contains(char::is_whitespace));
    Ok(Head {
        host: host.ok_or(HeadError::Malformed)?.to_ascii_lowercase(),
        path: target.split('?').next().unwrap_or(target).to_owned(),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    Healthy,
    BadRequest,
    Misdirected(u64),
    Unavailable,
}

pub fn answer(answer: Answer) -> String {
    let (status, extra, body) = match answer {
        Answer::Healthy => ("200 OK", String::new(), "ok"),
        Answer::BadRequest => ("400 Bad Request", String::new(), ""),
        Answer::Misdirected(epoch) => (
            "421 Misdirected Request",
            format!("{PLACEMENT_EPOCH_HEADER}: {epoch}\r\n"),
            "",
        ),
        Answer::Unavailable => (
            "503 Service Unavailable",
            "Retry-After: 1\r\n".to_owned(),
            "",
        ),
    };
    format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub struct Front {
    host: DeploymentHost<ChildGateway>,
    hosts: Arc<dyn Hosts>,
    timing: FrontTiming,
    connections: Arc<Semaphore>,
}

enum Route {
    Answer(Answer),
    Forward(Arc<ChildGateway>),
}

impl Front {
    pub fn new(
        host: DeploymentHost<ChildGateway>,
        hosts: Arc<dyn Hosts>,
        timing: FrontTiming,
    ) -> Arc<Self> {
        Arc::new(Self {
            host,
            hosts,
            timing,
            connections: Arc::new(Semaphore::new(timing.connections)),
        })
    }

    pub async fn serve(self: Arc<Self>, listener: TcpListener) -> std::io::Result<()> {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                clock::sleep(ACCEPT_PAUSE).await;
                continue;
            };
            let Ok(permit) = self.connections.clone().try_acquire_owned() else {
                continue;
            };
            let front = self.clone();
            tokio::spawn(async move {
                front.connection(stream).await;
                drop(permit);
            });
        }
    }

    async fn head(&self, stream: &mut TcpStream) -> Result<(Head, Vec<u8>), Answer> {
        let mut bytes = Vec::with_capacity(2048);
        let read = async {
            loop {
                match read_head(&bytes) {
                    Ok(head) => return Ok(head),
                    Err(HeadError::Malformed) => return Err(Some(Answer::BadRequest)),
                    Err(HeadError::Incomplete) if bytes.len() >= MAX_HEAD_BYTES => {
                        return Err(Some(Answer::BadRequest))
                    }
                    Err(HeadError::Incomplete) => {}
                }
                let mut chunk = [0u8; 2048];
                let room = chunk.len().min(MAX_HEAD_BYTES - bytes.len());
                match stream.read(&mut chunk[..room]).await {
                    Ok(0) | Err(_) => return Err(None),
                    Ok(read) => bytes.extend_from_slice(&chunk[..read]),
                }
            }
        };
        let head = tokio::select! {
            head = read => head,
            () = clock::sleep(self.timing.head) => Err(None),
        };
        match head {
            Ok(head) => Ok((head, bytes)),
            Err(answer) => Err(answer.unwrap_or(Answer::BadRequest)),
        }
    }

    async fn route(&self, head: &Head) -> Route {
        let Some(deployment) = self.hosts.deployment(&head.host) else {
            return Route::Answer(if head.path == HEALTH {
                Answer::Healthy
            } else {
                Answer::Misdirected(1)
            });
        };
        let admitted = tokio::select! {
            admitted = self.host.admit(&deployment) => admitted,
            () = clock::sleep(self.timing.admit) => Err(Refusal::Unavailable),
        };
        match admitted {
            Ok(runtime) => Route::Forward(runtime),
            Err(Refusal::Misdirected { placement_epoch }) => {
                Route::Answer(Answer::Misdirected(placement_epoch.get()))
            }
            Err(Refusal::Unavailable) => Route::Answer(Answer::Unavailable),
        }
    }

    async fn connection(&self, mut stream: TcpStream) {
        let (head, read) = match self.head(&mut stream).await {
            Ok(read) => read,
            Err(refused) => {
                let _ = stream.write_all(answer(refused).as_bytes()).await;
                return;
            }
        };
        let runtime = match self.route(&head).await {
            Route::Forward(runtime) => runtime,
            Route::Answer(refused) => {
                let _ = stream.write_all(answer(refused).as_bytes()).await;
                return;
            }
        };
        let connected = tokio::select! {
            connected = UnixStream::connect(runtime.socket()) => connected.ok(),
            () = clock::sleep(self.timing.connect) => None,
        };
        let Some(mut gateway) = connected else {
            let _ = stream
                .write_all(answer(Answer::Unavailable).as_bytes())
                .await;
            return;
        };
        if gateway.write_all(&read).await.is_err() {
            return;
        }
        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut stream, &mut gateway) => {}
            () = runtime.gone() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::cell::child::{ChildFactory, Launch, Launches, Probe, Process, Spawner, Timing};
    use async_trait::async_trait;
    use nessa_deployment::application::{OrgTenancy, Revision, TenancyState, TenancyStore};
    use nessa_deployment::infrastructure::MemoryTenancy;
    use nessa_deployment::Epoch;
    use std::net::SocketAddr;
    use std::path::{Path, PathBuf};
    use tokio::net::UnixListener;
    use tokio::sync::Notify;

    struct Quiet(Arc<Notify>);

    #[async_trait]
    impl Process for Quiet {
        async fn exited(&mut self) {
            self.0.notified().await;
        }

        fn terminate(&mut self) {
            self.0.notify_one();
        }

        fn kill(&mut self) {
            self.0.notify_one();
        }
    }

    struct Fixed(PathBuf);

    #[async_trait]
    impl Spawner for Fixed {
        async fn spawn(&self, _launch: &Launch) -> Result<Box<dyn Process>, String> {
            Ok(Box::new(Quiet(Arc::new(Notify::new()))))
        }
    }

    #[async_trait]
    impl Probe for Fixed {
        async fn healthy(&self, _sockets: &Path) -> Option<PathBuf> {
            Some(self.0.clone())
        }
    }

    impl Launches for Fixed {
        fn launch(&self, _tenancy: &OrgTenancy) -> Result<Launch, String> {
            Ok(Launch {
                program: "nessa".into(),
                arguments: Vec::new(),
                environment: Vec::new(),
                sockets: self.0.clone(),
            })
        }
    }

    struct Names;

    impl Hosts for Names {
        fn deployment(&self, host: &str) -> Option<DeploymentId> {
            let label = host.strip_suffix(".cell.test")?;
            DeploymentId::new(label).ok()
        }
    }

    async fn put(store: &MemoryTenancy, name: &str, state: TenancyState, epoch: u64) {
        let deployment = DeploymentId::new(name).unwrap();
        let stored = store.read(&deployment).await.unwrap();
        store
            .put(
                stored.map(|row| row.revision),
                OrgTenancy {
                    deployment,
                    organization: "o1".into(),
                    state,
                    placement_epoch: Epoch::new(epoch).unwrap(),
                    revision: Revision::new(1),
                },
            )
            .await
            .unwrap();
    }

    fn echo() -> PathBuf {
        let address = tempfile::tempdir().unwrap().keep().join("gateway.sock");
        let listener = UnixListener::bind(&address).unwrap();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut seen = Vec::new();
                    let mut chunk = [0u8; 1024];
                    while head_end(&seen).is_none() {
                        let read = stream.read(&mut chunk).await.unwrap();
                        seen.extend_from_slice(&chunk[..read]);
                    }
                    let body = String::from_utf8_lossy(&seen).into_owned();
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    stream.write_all(reply.as_bytes()).await.unwrap();
                });
            }
        });
        address
    }

    async fn front(store: &MemoryTenancy) -> SocketAddr {
        front_of(store, echo()).await
    }

    async fn front_of(store: &MemoryTenancy, socket: PathBuf) -> SocketAddr {
        let gateway = Arc::new(Fixed(socket));
        let factory = Arc::new(ChildFactory::new(
            gateway.clone(),
            gateway.clone(),
            gateway,
            Timing {
                probe_every: Duration::from_millis(1),
                ..Timing::default()
            },
        ));
        let host = DeploymentHost::new(Arc::new(store.clone()), factory);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(Front::new(host, Arc::new(Names), FrontTiming::default()).serve(listener));
        address
    }

    async fn ask(front: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(front).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    }

    #[tokio::test]
    async fn spec_cellfront_003_a_request_reaches_the_gateway_of_its_host_unchanged() {
        let store = MemoryTenancy::new();
        put(&store, "acme", TenancyState::Serving, 3).await;
        let front = front(&store).await;
        let request = "GET /connection HTTP/1.1\r\nHost: acme.cell.test\r\nX-Trace: 1\r\n\r\n";
        let reply = ask(front, request).await;
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.ends_with(request), "{reply}");
    }

    #[tokio::test]
    async fn spec_cellfront_003_a_gateway_that_is_gone_gets_no_bytes_and_the_request_is_unavailable(
    ) {
        let store = MemoryTenancy::new();
        put(&store, "acme", TenancyState::Serving, 3).await;
        let gone = echo();
        std::fs::remove_file(&gone).unwrap();
        let front = front_of(&store, gone).await;
        let reply = ask(front, "GET / HTTP/1.1\r\nHost: acme.cell.test\r\n\r\n").await;
        assert_eq!(reply, answer(Answer::Unavailable));
    }

    #[tokio::test]
    async fn spec_cellfront_003_a_host_the_cell_does_not_serve_is_misdirected_with_the_row_epoch() {
        let store = MemoryTenancy::new();
        put(&store, "acme", TenancyState::Suspended, 9).await;
        let front = front(&store).await;
        let suspended = ask(front, "GET / HTTP/1.1\r\nHost: acme.cell.test\r\n\r\n").await;
        assert_eq!(suspended, answer(Answer::Misdirected(9)));
        let unplaced = ask(front, "GET / HTTP/1.1\r\nHost: bolt.cell.test\r\n\r\n").await;
        assert_eq!(unplaced, answer(Answer::Misdirected(1)));
        let unknown = ask(front, "GET / HTTP/1.1\r\nHost: other.example\r\n\r\n").await;
        assert_eq!(unknown, answer(Answer::Misdirected(1)));
        let health = ask(front, "GET /health HTTP/1.1\r\nHost: 10.0.0.4\r\n\r\n").await;
        assert_eq!(health, answer(Answer::Healthy));
        let bad = ask(front, "GET / HTTP/1.1\r\n\r\n").await;
        assert_eq!(bad, answer(Answer::BadRequest));
    }

    fn head(text: &str) -> Result<Head, HeadError> {
        read_head(text.as_bytes())
    }

    #[test]
    fn spec_cellfront_001_a_head_names_its_host_and_path() {
        assert_eq!(
            head("GET /connection?x=1 HTTP/1.1\r\nUser-Agent: a b\r\nHOST: Acme.Example.com \r\n\r\nbody"),
            Ok(Head {
                host: "acme.example.com".into(),
                path: "/connection".into()
            })
        );
        assert_eq!(
            head("GET /health HTTP/1.0\r\nhost: 127.0.0.1:7420\r\n\r\n"),
            Ok(Head {
                host: "127.0.0.1:7420".into(),
                path: "/health".into()
            })
        );
    }

    #[test]
    fn spec_cellfront_001_a_head_that_cannot_name_one_host_is_refused() {
        for text in [
            "GET / HTTP/1.1\r\n\r\n",
            "GET / HTTP/1.1\r\nHost:\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\nhost: b\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\nHost: a\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a b\r\n\r\n",
            "GET / HTTP/1.1\r\nHost : a\r\n\r\n",
            "GET / HTTP/1.1\r\n Host: a\r\n\r\n",
            "GET / HTTP/1.1\r\nno colon\r\n\r\n",
            "GET http://a/ HTTP/1.1\r\nHost: a\r\n\r\n",
            "GET / HTTP/2.0\r\nHost: a\r\n\r\n",
            "PRI * HTTP/2.0\r\n\r\n",
            "GET /  HTTP/1.1\r\nHost: a\r\n\r\n",
            "GET /\r\nHost: a\r\n\r\n",
            "GET / HTTP/1.1\r\nX: y\nHost: b\r\nHost: a\r\n\r\n",
            "GET / HTTP/1.1\r\nX: y\rHost: b\r\nHost: a\r\n\r\n",
        ] {
            assert_eq!(head(text), Err(HeadError::Malformed), "{text:?}");
        }
        assert_eq!(
            read_head(b"GET / HTTP/1.1\r\nHost: \xff\r\n\r\n"),
            Err(HeadError::Malformed)
        );
        assert_eq!(
            head("GET / HTTP/1.1\r\nHost: a\r\n"),
            Err(HeadError::Incomplete)
        );
    }

    #[test]
    fn spec_cellfront_002_a_refusal_says_what_the_router_needs() {
        assert_eq!(
            answer(Answer::Misdirected(7)),
            "HTTP/1.1 421 Misdirected Request\r\nNessa-Placement-Epoch: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert_eq!(
            answer(Answer::Unavailable),
            "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        assert!(answer(Answer::Healthy).ends_with("\r\n\r\nok"));
    }
}
