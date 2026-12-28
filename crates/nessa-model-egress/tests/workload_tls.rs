use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_launch::protocol::TurnTokenClaims;
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment_core::{DeploymentId, StoreIncarnation};
use nessa_model_egress::application::contract_tests::prices::FixedPrices;
use nessa_model_egress::application::contract_tests::token::{cached, claims, TestSigner};
use nessa_model_egress::application::{
    Egress, EgressParts, EgressStore, EgressStoreError, ModelKeys, ProviderKey, TokenMint,
    TokenVerifier, TurnTokenMint,
};
use nessa_model_egress::domain::price::ModelPrice;
use nessa_model_egress::domain::{CacheTtl, PriceTable};
use nessa_model_egress::infrastructure::fake::{plain_usage, FakeAnswer, FakeGateway};
use nessa_model_egress::infrastructure::route_term::{CachedTerm, TermRead};
use nessa_model_egress::infrastructure::workload_tls::{
    workload_peer, IssueServer, ServerCertificate, WorkloadListener,
};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};
use nessa_sandbox::application::{SandboxSecrets, WorkloadCertificate, WorkloadIssuer};
use nessa_sandbox::infrastructure::{
    issue_egress_server, write_test_root, MemorySandboxSecrets, SecretWorkloadIssuer,
};
use nessa_sandbox::{Generation, InstanceKey, SandboxId};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsConnector;

const DEPLOYMENT: &str = "dep-acme";
const CHAT: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";
const OTHER_CHAT: &str = "1b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

struct Keys;

#[async_trait]
impl ModelKeys for Keys {
    async fn key(
        &self,
        _: &str,
        _: &str,
        _: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        Ok(Some(ProviderKey::new("sk-team".to_owned())))
    }
}

fn price() -> ModelPrice {
    ModelPrice {
        input: 3_000_000,
        cache_read: 300_000,
        cache_write: BTreeMap::from([(CacheTtl::M5, 3_750_000), (CacheTtl::H1, 6_000_000)]),
        output: 15_000_000,
        server_tool_use: 10_000_000_000,
        max_output_tokens: 1_000,
        max_server_tool_uses: 0,
        max_input_tokens: 1_000_000,
        long_context: None,
    }
}

fn key(conversation: &str) -> InstanceKey {
    InstanceKey {
        sandbox: SandboxId::for_conversation(conversation).unwrap(),
        store: StoreIncarnation::from_bytes([1; 16]),
        generation: Generation::new(1).unwrap(),
    }
}

fn deployment() -> DeploymentId {
    DeploymentId::new(DEPLOYMENT).unwrap()
}

struct World {
    address: std::net::SocketAddr,
    secrets: Arc<MemorySandboxSecrets>,
    mint: TokenMint,
    anthropic: Arc<FakeGateway>,
    _directory: tempfile::TempDir,
}

async fn world() -> World {
    let secrets = Arc::new(MemorySandboxSecrets::default());
    let root = write_test_root(secrets.as_ref()).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let ledger = Ledger::over(
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap(),
    );
    ledger.hold(3_600_000).await.unwrap();
    let signer = TestSigner::generate();
    let read: TermRead = Arc::new(|| Box::pin(async { Ok(Some(cached(1, 2))) }));
    let anthropic = Arc::new(FakeGateway::new(EgressProvider::Anthropic));
    let egress = Arc::new(Egress::new(EgressParts {
        refusals: Arc::new(nessa_model_egress::application::NoRefusalWatch),
        deployment: DEPLOYMENT.into(),
        term: Arc::new(CachedTerm::new(read, Duration::ZERO, None)),
        verifier: Arc::new(TokenVerifier::new(Arc::new(signer.check()), DEPLOYMENT)),
        store: Arc::new(ledger),
        keys: Arc::new(Keys),
        gateways: vec![anthropic.clone()],
        prices: Arc::new(FixedPrices::with(PriceTable::single(
            "p1",
            EgressProvider::Anthropic,
            "m",
            price(),
        ))),
    }));
    let issuing: Arc<dyn SandboxSecrets> = secrets.clone();
    let issue: IssueServer = Arc::new(move || {
        let issued =
            issue_egress_server(issuing.as_ref(), &deployment(), Duration::from_secs(3600))
                .map_err(|error| std::io::Error::other(format!("{error:?}")))?;
        Ok(ServerCertificate {
            chain_pem: issued.certificate.chain_pem,
            key_pem: issued.certificate.key_pem,
            not_after_ms: issued.certificate.not_after_ms,
        })
    });
    let listening = WorkloadListener::new(issue, &root, DEPLOYMENT).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(listening.serve(listener, egress, std::future::pending()));
    World {
        address,
        secrets,
        mint: TokenMint::new(Arc::new(signer)),
        anthropic,
        _directory: directory,
    }
}

async fn workload(world: &World, conversation: &str) -> WorkloadCertificate {
    SecretWorkloadIssuer::new(world.secrets.clone())
        .issue(&key(conversation), &deployment(), Duration::from_secs(600))
        .await
        .unwrap()
}

fn roots(chain_pem: &str) -> RootCertStore {
    let mut roots = RootCertStore::empty();
    for root in CertificateDer::pem_slice_iter(chain_pem.as_bytes()).skip(1) {
        roots.add(root.unwrap()).unwrap();
    }
    roots
}

fn client(trusted: &str, presented: Option<&WorkloadCertificate>) -> ClientConfig {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots(trusted));
    match presented {
        Some(certificate) => builder
            .with_client_auth_cert(
                CertificateDer::pem_slice_iter(certificate.chain_pem.as_bytes())
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap(),
                PrivateKeyDer::from_pem_slice(certificate.key_pem.as_bytes()).unwrap(),
            )
            .unwrap(),
        None => builder.with_no_client_auth(),
    }
}

fn token(world: &World, workload: &str) -> String {
    let now = nessa_model_egress::application::proxy::now_ms();
    world
        .mint
        .mint(&TurnTokenClaims {
            deployment: DEPLOYMENT.into(),
            workload: workload.to_owned(),
            exp: now + 60_000,
            ..claims()
        })
        .unwrap()
}

async fn ask(world: &World, config: ClientConfig, token: &str) -> std::io::Result<u16> {
    let stream = TcpStream::connect(world.address).await?;
    let name = ServerName::try_from(format!("egress.{DEPLOYMENT}.nessa.internal")).unwrap();
    let mut tls = TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await?;
    let body = r#"{"model":"m","max_tokens":100,"messages":[]}"#;
    let request = format!(
        "POST /anthropic/v1/messages HTTP/1.1\r\nhost: egress\r\nx-api-key: {token}\r\ncontent-type: application/json\r\nanthropic-version: 2023-06-01\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    tls.write_all(request.as_bytes()).await?;
    let mut answer = Vec::new();
    tls.read_to_end(&mut answer).await?;
    let answer = String::from_utf8_lossy(&answer);
    let status = answer
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| std::io::Error::other(format!("no status in {answer:?}")))?;
    Ok(status)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ttoken_003_a_sandbox_reaches_the_model_only_with_its_own_certificate_and_token() {
    let world = world().await;
    let mine = workload(&world, CHAT).await;
    let theirs = workload(&world, OTHER_CHAT).await;
    let my_name = key(CHAT).workload_name(&deployment());
    world.anthropic.then(FakeAnswer::Usage(plain_usage(10, 5)));
    assert_eq!(
        ask(
            &world,
            client(&mine.chain_pem, Some(&mine)),
            &token(&world, &my_name)
        )
        .await
        .unwrap(),
        200
    );
    assert_eq!(world.anthropic.seen().len(), 1);
    assert_eq!(
        ask(
            &world,
            client(&mine.chain_pem, Some(&theirs)),
            &token(&world, &my_name)
        )
        .await
        .unwrap(),
        401,
        "another sandbox's certificate does not carry this sandbox's token"
    );
    assert!(
        ask(
            &world,
            client(&mine.chain_pem, None),
            &token(&world, &my_name)
        )
        .await
        .is_err(),
        "a turn token is useless without a workload certificate"
    );
    let elsewhere = Arc::new(MemorySandboxSecrets::default());
    write_test_root(elsewhere.as_ref()).unwrap();
    let foreign = SecretWorkloadIssuer::new(elsewhere)
        .issue(&key(CHAT), &deployment(), Duration::from_secs(600))
        .await
        .unwrap();
    assert!(
        ask(
            &world,
            client(&mine.chain_pem, Some(&foreign)),
            &token(&world, &my_name)
        )
        .await
        .is_err(),
        "a certificate from another sandbox root is refused at the handshake"
    );
    assert_eq!(world.anthropic.seen().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ttoken_004_the_egress_answers_only_as_its_own_name() {
    let world = world().await;
    let mine = workload(&world, CHAT).await;
    let stream = TcpStream::connect(world.address).await.unwrap();
    let wrong = ServerName::try_from("egress.elsewhere.nessa.internal").unwrap();
    let refused = TlsConnector::from(Arc::new(client(&mine.chain_pem, Some(&mine))))
        .connect(wrong, stream)
        .await;
    assert!(refused.is_err());
}

#[test]
fn spec_ttoken_003_a_peer_is_the_one_sandbox_name_its_certificate_holds() {
    let root = rcgen::KeyPair::generate().unwrap();
    let mut authority = rcgen::CertificateParams::default();
    authority.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let issuer = rcgen::Issuer::new(authority, root);
    let leaf = |names: Vec<&str>| {
        let params =
            rcgen::CertificateParams::new(names.into_iter().map(str::to_owned).collect::<Vec<_>>())
                .unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        params.signed_by(&key, &issuer).unwrap().der().to_vec()
    };
    let named = format!("sbx-1.sandboxes.{DEPLOYMENT}.nessa.internal");
    assert_eq!(
        workload_peer(&leaf(vec![&named]), DEPLOYMENT),
        Some(named.clone())
    );
    for refused in [
        leaf(vec!["sbx-1.sandboxes.other.nessa.internal"]),
        leaf(vec![&named, "sbx-2.sandboxes.dep-acme.nessa.internal"]),
        leaf(vec![&format!("egress.{DEPLOYMENT}.nessa.internal")]),
        leaf(vec!["local:dep-acme"]),
        leaf(vec![]),
    ] {
        assert_eq!(workload_peer(&refused, DEPLOYMENT), None);
    }
}
