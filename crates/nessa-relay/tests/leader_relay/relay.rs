use super::{relay_endpoint, stand_by, RelayTiming, Serving};
use async_trait::async_trait;
use axum::{routing::get, Router};
use nessa_deployment::application::{
    IdentityUnavailable, LeaderRoute, Leadership, WorkloadCredentials, WorkloadIdentity,
};
use nessa_deployment::infrastructure::MemoryLease;
use nessa_deployment::{DeploymentId, RelayAddress, SlotId, StoreIncarnation};
use nessa_sandbox::application::WorkloadIssuer;
use nessa_sandbox::domain::{Generation, InstanceKey, SandboxId};
use nessa_sandbox::infrastructure::MemoryWorkloadIssuer;
use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

const NAME: &str = "acme.replicas.nessa.internal";
const TTL: Duration = Duration::from_secs(30);

fn pem(label: &str, der: &[u8]) -> String {
    use base64::Engine;
    let body = base64::engine::general_purpose::STANDARD.encode(der);
    let lines: Vec<&str> = body
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).unwrap())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

struct Authority {
    root_pem: String,
    issuer: Issuer<'static, KeyPair>,
}

impl Authority {
    fn new() -> Self {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        let key = KeyPair::generate().unwrap();
        let root = params.self_signed(&key).unwrap();
        Self {
            root_pem: pem("CERTIFICATE", root.der()),
            issuer: Issuer::new(params, key),
        }
    }

    fn trusting(&self, roots: &[&str]) -> Arc<dyn WorkloadIdentity> {
        let mut params = CertificateParams::new(vec![NAME.to_owned()]).unwrap();
        params.extended_key_usages = vec![
            ExtendedKeyUsagePurpose::ServerAuth,
            ExtendedKeyUsagePurpose::ClientAuth,
        ];
        let key = KeyPair::generate().unwrap();
        let leaf = params.signed_by(&key, &self.issuer).unwrap();
        Arc::new(Fixed(WorkloadCredentials {
            certificate_chain_pem: pem("CERTIFICATE", leaf.der()).into_bytes(),
            private_key_pem: pem("PRIVATE KEY", &key.serialize_der()).into_bytes(),
            trust_roots_pem: roots.concat().into_bytes(),
            peer_name: NAME.to_owned(),
        }))
    }

    fn identity(&self, name: &str, trusted: &Authority) -> Arc<dyn WorkloadIdentity> {
        let mut params = CertificateParams::new(vec![name.to_owned()]).unwrap();
        params.extended_key_usages = vec![
            ExtendedKeyUsagePurpose::ServerAuth,
            ExtendedKeyUsagePurpose::ClientAuth,
        ];
        let key = KeyPair::generate().unwrap();
        let leaf = params.signed_by(&key, &self.issuer).unwrap();
        Arc::new(Fixed(WorkloadCredentials {
            certificate_chain_pem: pem("CERTIFICATE", leaf.der()).into_bytes(),
            private_key_pem: pem("PRIVATE KEY", &key.serialize_der()).into_bytes(),
            trust_roots_pem: trusted.root_pem.clone().into_bytes(),
            peer_name: NAME.to_owned(),
        }))
    }
}

struct Fixed(WorkloadCredentials);

#[async_trait]
impl WorkloadIdentity for Fixed {
    async fn credentials(&self) -> Result<WorkloadCredentials, IdentityUnavailable> {
        Ok(self.0.clone())
    }
}

fn timing() -> RelayTiming {
    RelayTiming {
        handshake: Duration::from_secs(5),
        route_wait: Duration::from_millis(300),
        route_poll: Duration::from_millis(20),
    }
}

struct Pair {
    lease: Arc<MemoryLease>,
    standby_address: std::net::SocketAddr,
    serving: watch::Sender<Serving>,
    relay_address: RelayAddress,
}

async fn pair(
    leader_identity: Arc<dyn WorkloadIdentity>,
    standby_identity: Arc<dyn WorkloadIdentity>,
) -> Pair {
    let lease = Arc::new(MemoryLease::new(TTL));
    let relay = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_address = RelayAddress::new(relay.local_addr().unwrap().to_string()).unwrap();
    let (serving, watching) = watch::channel(Serving::Standby);
    tokio::spawn(relay_endpoint(relay, leader_identity, watching, timing()));
    let product = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let standby_address = product.local_addr().unwrap();
    let standby = stand_by(
        product,
        SlotId::new("b").unwrap(),
        lease.clone() as Arc<dyn LeaderRoute>,
        standby_identity,
        timing(),
    );
    std::mem::forget(standby);
    Pair {
        lease,
        standby_address,
        serving,
        relay_address,
    }
}

fn router() -> Router {
    Router::new().route("/who", get(|| async { "leader" }))
}

async fn ask(address: std::net::SocketAddr) -> String {
    let mut socket = TcpStream::connect(address).await.unwrap();
    socket
        .write_all(b"GET /who HTTP/1.1\r\nHost: relay.test\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut answer = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), socket.read_to_string(&mut answer))
        .await
        .expect("the socket answers or closes");
    answer
}

async fn lead(pair: &Pair, publish: bool) -> nessa_deployment::application::Term {
    let leadership = Leadership::join(pair.lease.clone(), &SlotId::new("a").unwrap(), TTL / 4)
        .await
        .unwrap();
    let term = leadership.try_lead().await.unwrap().unwrap();
    if publish {
        pair.lease
            .publish(term.grant(), &pair.relay_address)
            .await
            .unwrap();
    }
    term
}

#[tokio::test]
async fn a_standby_relays_a_socket_to_the_leader_at_its_epoch() {
    let authority = Authority::new();
    let pair = pair(
        authority.identity(NAME, &authority),
        authority.identity(NAME, &authority),
    )
    .await;
    let term = lead(&pair, true).await;
    pair.serving.send_replace(Serving::Leading {
        standing: term.standing(),
        router: router(),
    });
    let answer = ask(pair.standby_address).await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.ends_with("leader"), "{answer}");
}

#[tokio::test]
async fn a_target_that_no_longer_leads_at_the_route_epoch_refuses() {
    let authority = Authority::new();
    let pair = pair(
        authority.identity(NAME, &authority),
        authority.identity(NAME, &authority),
    )
    .await;
    let term = lead(&pair, true).await;
    let stale = term.standing();
    pair.serving.send_replace(Serving::Leading {
        standing: stale,
        router: router(),
    });
    drop(term);
    assert_eq!(
        ask(pair.standby_address).await,
        "",
        "closed plainly, nothing served"
    );
}

#[tokio::test]
async fn a_replica_still_waiting_refuses_a_relay() {
    let authority = Authority::new();
    let pair = pair(
        authority.identity(NAME, &authority),
        authority.identity(NAME, &authority),
    )
    .await;
    let _term = lead(&pair, true).await;
    assert_eq!(ask(pair.standby_address).await, "");
}

#[tokio::test]
async fn with_no_route_the_standby_closes_the_socket_plainly() {
    let authority = Authority::new();
    let pair = pair(
        authority.identity(NAME, &authority),
        authority.identity(NAME, &authority),
    )
    .await;
    let term = lead(&pair, false).await;
    pair.serving.send_replace(Serving::Leading {
        standing: term.standing(),
        router: router(),
    });
    assert_eq!(ask(pair.standby_address).await, "");
}

#[tokio::test]
async fn only_a_replica_of_this_deployment_may_relay() {
    let authority = Authority::new();
    let stranger = Authority::new();
    for standby in [
        stranger.identity(NAME, &authority),
        authority.identity("other.replicas.nessa.internal", &authority),
    ] {
        let pair = pair(authority.identity(NAME, &authority), standby).await;
        let term = lead(&pair, true).await;
        pair.serving.send_replace(Serving::Leading {
            standing: term.standing(),
            router: router(),
        });
        assert_eq!(ask(pair.standby_address).await, "");
    }
}

async fn sandbox_identity(
    issuer: &MemoryWorkloadIssuer,
    trusted: &Authority,
) -> Arc<dyn WorkloadIdentity> {
    let key = InstanceKey {
        sandbox: SandboxId::for_conversation("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5").unwrap(),
        store: StoreIncarnation::from_bytes([1; 16]),
        generation: Generation::FIRST,
    };
    let deployment = DeploymentId::new("acme").unwrap();
    let certificate = issuer.issue(&key, &deployment, TTL).await.unwrap();
    assert!(certificate
        .chain_pem
        .contains("-----BEGIN CERTIFICATE-----"));
    assert!(key
        .workload_name(&deployment)
        .ends_with(".sandboxes.acme.nessa.internal"));
    Arc::new(Fixed(WorkloadCredentials {
        certificate_chain_pem: certificate.chain_pem.clone().into_bytes(),
        private_key_pem: certificate.key_pem.as_bytes().to_vec(),
        trust_roots_pem: trusted.root_pem.clone().into_bytes(),
        peer_name: NAME.to_owned(),
    }))
}

async fn relayed(leader: Arc<dyn WorkloadIdentity>, standby: Arc<dyn WorkloadIdentity>) -> String {
    let pair = pair(leader, standby).await;
    let term = lead(&pair, true).await;
    pair.serving.send_replace(Serving::Leading {
        standing: term.standing(),
        router: router(),
    });
    ask(pair.standby_address).await
}

#[tokio::test]
async fn a_sandbox_certificate_is_refused_by_the_relay_roots() {
    let authority = Authority::new();
    let sandboxes = MemoryWorkloadIssuer::generate().unwrap();
    let answer = relayed(
        authority.identity(NAME, &authority),
        sandbox_identity(&sandboxes, &authority).await,
    )
    .await;
    assert_eq!(answer, "", "the sandbox root is not a relay trust root");
}

#[tokio::test]
async fn a_sandbox_certificate_is_refused_by_name_even_under_a_trusted_root() {
    let authority = Authority::new();
    let second = Authority::new();
    let sandboxes = MemoryWorkloadIssuer::generate().unwrap();
    let roots = [
        authority.root_pem.as_str(),
        second.root_pem.as_str(),
        sandboxes.root_pem(),
    ];
    let served = relayed(
        authority.trusting(&roots),
        second.identity(NAME, &authority),
    )
    .await;
    assert!(
        served.ends_with("leader"),
        "a replica under any trusted root is served: {served}"
    );
    let answer = relayed(
        authority.trusting(&roots),
        sandbox_identity(&sandboxes, &authority).await,
    )
    .await;
    assert_eq!(answer, "", "a sandbox name is not the replica name");
}

struct Stalled;

#[async_trait]
impl LeaderRoute for Stalled {
    async fn publish(
        &self,
        _grant: &nessa_deployment::application::LeaseGrant,
        _address: &RelayAddress,
    ) -> Result<nessa_deployment::application::Published, nessa_deployment::application::LeaseError>
    {
        std::future::pending().await
    }

    async fn route(
        &self,
    ) -> Result<
        Option<nessa_deployment::application::Route>,
        nessa_deployment::application::LeaseError,
    > {
        std::future::pending().await
    }
}

#[tokio::test]
async fn a_route_store_that_never_answers_still_closes_the_socket_in_time() {
    let authority = Authority::new();
    let product = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = product.local_addr().unwrap();
    let standby = stand_by(
        product,
        SlotId::new("b").unwrap(),
        Arc::new(Stalled),
        authority.identity(NAME, &authority),
        timing(),
    );
    let started = std::time::Instant::now();
    assert_eq!(ask(address).await, "");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "closed after the route wait, not when the store answers"
    );
    drop(standby);
}

#[tokio::test]
async fn standby_stop_drains_in_flight_connections_and_returns_listener() {
    let authority = Authority::new();
    let product = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = product.local_addr().unwrap();
    let standby = stand_by(
        product,
        SlotId::new("b").unwrap(),
        Arc::new(Stalled),
        authority.identity(NAME, &authority),
        RelayTiming {
            handshake: Duration::from_secs(5),
            route_wait: Duration::from_secs(30),
            route_poll: Duration::from_secs(5),
        },
    );
    let mut client = TcpStream::connect(address).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    let stopped = tokio::time::timeout(Duration::from_secs(2), standby.stop())
        .await
        .expect("stop drains promptly")
        .expect("stop returns listener");
    assert_eq!(stopped.local_addr().unwrap(), address);
    let mut buf = [0u8; 1];
    let n = tokio::time::timeout(Duration::from_secs(2), client.read(&mut buf))
        .await
        .expect("client sees EOF after drain")
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn standby_enforces_connection_semaphore_limit() {
    let authority = Authority::new();
    let product = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = product.local_addr().unwrap();
    let standby = super::standby::stand_by_with_limit(
        product,
        SlotId::new("b").unwrap(),
        Arc::new(Stalled),
        authority.identity(NAME, &authority),
        RelayTiming {
            handshake: Duration::from_secs(5),
            route_wait: Duration::from_secs(30),
            route_poll: Duration::from_secs(5),
        },
        1,
    );
    let _first = TcpStream::connect(address).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut second = TcpStream::connect(address).await.unwrap();
    let mut buf = [0u8; 1];
    let n = tokio::time::timeout(Duration::from_secs(2), second.read(&mut buf))
        .await
        .expect("second connection rejected immediately when semaphore is full")
        .unwrap();
    assert_eq!(n, 0);
    let _ = standby.stop().await.unwrap();
}
