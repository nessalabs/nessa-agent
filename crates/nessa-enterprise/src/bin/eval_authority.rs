#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use async_trait::async_trait;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_enterprise::application::{
    AuthorityCalls, Call, Caller, EnterpriseFeed, EnterpriseIdSource, EnterpriseSigner,
    EnterpriseStore, StoreAnswer, StoreFacts, StoreRead, ViewAnswer,
};
use nessa_enterprise::domain::{
    Actor, AuditCause, AuditEntry, AuditOutcome, Binding, Change, ClientId, EnterpriseId,
    EnterpriseName, EnterpriseOfOne, EnterpriseRecord, Founder, HeldMark, IdentitySource, InviteId,
    Issuer, MembershipSource, OrgKeys, OrgName, PersonId, Refusal, Revision, ServedEnterprise,
    Subject, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::signer::AuthoritySigner;
use nessa_enterprise::infrastructure::wire::{decode_request, encode_response, Request, Response};
use nessa_timer::clock;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

const ACTOR_HEADER: &str = "x-nessa-eval-actor";
const ORGANIZATION_PREFIX: &str = "organization:";
const BOOT_HEADER: &str = "x-nessa-eval-boot";

struct Options {
    call_port: u16,
    control_port: u16,
    seed: u64,
    enterprise: EnterpriseId,
    founder_subject: Subject,
    identity: IdentitySource,
    orgs: Vec<(OrganizationId, OrgKeys)>,
    max_age_ms: u64,
}

fn options(arguments: Vec<String>) -> Result<Options, String> {
    let mut named: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut words = arguments.into_iter();
    while let Some(flag) = words.next() {
        let Some(name) = flag.strip_prefix("--") else {
            return Err(format!("expected a --flag, found {flag}"));
        };
        let value = words.next().ok_or(format!("--{name} needs a value"))?;
        named.entry(name.to_owned()).or_default().push(value);
    }
    let one = |name: &str| -> Result<String, String> {
        match named.get(name).map(Vec::as_slice) {
            Some([value]) => Ok(value.clone()),
            _ => Err(format!("give --{name} exactly once")),
        }
    };
    let number = |name: &str| -> Result<u64, String> {
        one(name)?
            .parse::<u64>()
            .map_err(|error| format!("--{name}: {error}"))
    };
    let port = |name: &str| -> Result<u16, String> {
        u16::try_from(number(name)?).map_err(|error| format!("--{name}: {error}"))
    };
    let mut orgs = Vec::new();
    for entry in named.get("org").cloned().unwrap_or_default() {
        let (organization, key) = entry
            .split_once('=')
            .ok_or(format!("--org takes <organization>=<key>, found {entry}"))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(key)
            .map_err(|error| format!("--org {organization}: {error}"))?;
        let bytes: [u8; DeviceKey::LENGTH] = bytes
            .try_into()
            .map_err(|_| format!("--org {organization}: a key is {} bytes", DeviceKey::LENGTH))?;
        orgs.push((
            OrganizationId::new(organization).map_err(|error| error.to_string())?,
            OrgKeys::new(vec![DeviceKey::new(bytes)]).map_err(|error| error.to_string())?,
        ));
    }
    Ok(Options {
        call_port: port("call-port")?,
        control_port: port("control-port")?,
        seed: number("seed")?,
        enterprise: EnterpriseId::new(one("enterprise")?).map_err(|error| error.to_string())?,
        founder_subject: Subject::new(one("founder-subject")?)
            .map_err(|error| error.to_string())?,
        identity: IdentitySource {
            issuer: Issuer::new(one("issuer")?).map_err(|error| error.to_string())?,
            client: ClientId::new(one("client")?).map_err(|error| error.to_string())?,
            membership: MembershipSource::TokenClaim,
        },
        orgs,
        max_age_ms: match named.get("max-age-ms") {
            Some(_) => number("max-age-ms")?,
            None => DEFAULT_MAX_AGE_MS,
        },
    })
}

struct SeededIds {
    seed: u64,
    next: AtomicU64,
}

impl SeededIds {
    fn draw(&self) -> u64 {
        self.next.fetch_add(1, Ordering::SeqCst)
    }
}

impl EnterpriseIdSource for SeededIds {
    fn person_id(&self) -> PersonId {
        let mut bytes = [0u8; 17];
        bytes[..8].copy_from_slice(&self.seed.to_be_bytes());
        bytes[8..16].copy_from_slice(&self.draw().to_be_bytes());
        PersonId::from_random(bytes)
    }

    fn enterprise_id(&self) -> EnterpriseId {
        EnterpriseId::new(format!("ent-eval-{}-{}", self.seed, self.draw()))
            .unwrap_or_else(|_| unreachable!("a short ascii id is valid"))
    }

    fn invite_id(&self) -> InviteId {
        InviteId::new(format!("inv-eval-{}-{}", self.seed, self.draw()))
            .unwrap_or_else(|_| unreachable!("a short ascii id is valid"))
    }
}

#[derive(Default)]
struct Faults {
    unavailable: AtomicBool,
    view_age_ms: AtomicI64,
}

struct FaultyStore {
    inner: Arc<dyn EnterpriseStore>,
    faults: Arc<Faults>,
}

#[async_trait]
impl EnterpriseStore for FaultyStore {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        self.inner.found(record, actor).await
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        self.inner.read(enterprise).await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        self.inner.holder_of(organization).await
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        if self.faults.unavailable.load(Ordering::SeqCst) {
            return StoreAnswer::Unavailable;
        }
        self.inner.apply(enterprise, expected, change, facts).await
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        self.inner.audit(enterprise).await
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        self.inner.record_at(enterprise, revision).await
    }

    async fn leaving(
        &self,
    ) -> StoreRead<
        Vec<(
            EnterpriseId,
            OrganizationId,
            nessa_enterprise::domain::Milliseconds,
        )>,
    > {
        self.inner.leaving().await
    }
}

struct FaultyFeed {
    inner: Arc<dyn EnterpriseFeed>,
    faults: Arc<Faults>,
}

#[async_trait]
impl EnterpriseFeed for FaultyFeed {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> ViewAnswer {
        let age = u64::try_from(self.faults.view_age_ms.load(Ordering::SeqCst)).unwrap_or(0);
        self.inner
            .view(organization, after, now_ms.saturating_sub(age))
            .await
    }
}

struct Host {
    calls: AuthorityCalls,
    store: Arc<dyn EnterpriseStore>,
    faults: Arc<Faults>,
    founded: Vec<EnterpriseId>,
    enterprise: EnterpriseId,
    founder: PersonId,
    orgs: Vec<(OrganizationId, EnterpriseId)>,
    max_age_ms: u64,
    boot: String,
}

struct WallClock;

impl Clock for WallClock {
    fn unix_milliseconds(&self) -> u64 {
        wall_ms()
    }
}

fn wall_ms() -> u64 {
    let wall = clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis())
        .unwrap_or_default();
    u64::try_from(wall).unwrap_or(u64::MAX)
}

fn caller(host: &Host, headers: &HeaderMap, call: &Call) -> Option<Caller> {
    let value = headers.get(ACTOR_HEADER)?.to_str().ok()?;
    let organization = OrganizationId::new(value.strip_prefix(ORGANIZATION_PREFIX)?).ok()?;
    Some(match call {
        Call::Admin { session, .. } => Caller::Admin {
            person: PersonId::new(session.clone()).ok()?,
            via: organization,
            enterprise: host.enterprise.clone(),
        },
        _ => Caller::Organization(organization),
    })
}

async fn call(
    State(host): State<Arc<Host>>,
    headers: HeaderMap,
    body: String,
) -> (StatusCode, [(&'static str, String); 1], String) {
    let boot = [(BOOT_HEADER, host.boot.clone())];
    let now_ms = wall_ms();
    let request = match decode_request(&body) {
        Ok(request) => request,
        Err(problem) => return (StatusCode::BAD_REQUEST, boot, problem.0),
    };
    let Request { id, frame } = request;
    let call = frame.call;
    let Some(caller) = caller(&host, &headers, &call) else {
        return (
            StatusCode::UNAUTHORIZED,
            boot,
            format!(
                "send {ACTOR_HEADER}: organization:<id>, and an admin session that is a person id"
            ),
        );
    };
    let response = Response {
        id,
        answer: host.calls.answer(&caller, call, now_ms).await,
    };
    match encode_response(&response) {
        Ok(frame) => (StatusCode::OK, boot, frame.to_string()),
        Err(problem) => (StatusCode::INTERNAL_SERVER_ERROR, boot, problem.0),
    }
}

async fn health(State(host): State<Arc<Host>>) -> Json<Value> {
    Json(json!({
        "enterprise": host.enterprise.as_str(),
        "founder": host.founder.as_str(),
        "boot": host.boot,
        "refusals": Refusal::ALL.iter().map(|refusal| refusal.as_str()).collect::<Vec<_>>(),
        "maxAgeMs": host.max_age_ms,
        "orgs": host.orgs.iter().map(|(organization, of_one)| json!({
            "organization": organization.as_str(),
            "ofOne": of_one.as_str(),
        })).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FaultChange {
    unavailable: Option<bool>,
    view_age_ms: Option<u64>,
}

async fn faults(State(host): State<Arc<Host>>, Json(change): Json<FaultChange>) -> Json<Value> {
    if let Some(unavailable) = change.unavailable {
        host.faults.unavailable.store(unavailable, Ordering::SeqCst);
    }
    if let Some(age) = change.view_age_ms {
        host.faults
            .view_age_ms
            .store(i64::try_from(age).unwrap_or(i64::MAX), Ordering::SeqCst);
    }
    Json(json!({
        "unavailable": host.faults.unavailable.load(Ordering::SeqCst),
        "viewAgeMs": host.faults.view_age_ms.load(Ordering::SeqCst),
    }))
}

fn invited(entry: &AuditEntry) -> Option<&str> {
    match entry.cause() {
        AuditCause::Request { change, .. } => match change.as_ref() {
            Change::Invite { invite, .. } => Some(invite.as_str()),
            _ => None,
        },
        AuditCause::Founding => None,
    }
}

fn outcome(entry: &AuditEntry) -> Value {
    match entry.outcome() {
        AuditOutcome::Founded { revision } => {
            json!({ "outcome": "founded", "revision": revision.get() })
        }
        AuditOutcome::Committed {
            revision,
            retired,
            created,
        } => json!({
            "outcome": "committed",
            "revision": revision.get(),
            "retired": retired.as_ref().map(EnterpriseId::as_str),
            "created": created.as_ref().map(EnterpriseId::as_str),
            "invite": invited(entry),
        }),
        AuditOutcome::SplitFrom {
            enterprise,
            revision,
        } => json!({
            "outcome": "splitFrom",
            "enterprise": enterprise.as_str(),
            "revision": revision.get(),
        }),
        AuditOutcome::RetiredInto {
            enterprise,
            revision,
        } => json!({
            "outcome": "retiredInto",
            "enterprise": enterprise.as_str(),
            "revision": revision.get(),
        }),
        AuditOutcome::Refused(refusal) => {
            json!({ "outcome": "refused", "refusal": refusal.as_str() })
        }
    }
}

const SETTLE_TRIES: usize = 16;

async fn records(State(host): State<Arc<Host>>) -> (StatusCode, Json<Value>) {
    let mut last = pass(&host).await;
    for _ in 0..SETTLE_TRIES {
        let next = pass(&host).await;
        if next.revisions == last.revisions {
            return (
                StatusCode::OK,
                Json(json!({ "boot": host.boot, "enterprises": next.rows })),
            );
        }
        last = next;
    }
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "error": "the enterprises kept changing while they were read" })),
    )
}

struct Pass {
    revisions: Vec<(EnterpriseId, Option<u64>)>,
    rows: Vec<Value>,
}

async fn pass(host: &Host) -> Pass {
    let mut seen: BTreeSet<EnterpriseId> = BTreeSet::new();
    let mut waiting: VecDeque<EnterpriseId> = host.founded.iter().cloned().collect();
    let mut revisions = Vec::new();
    let mut rows = Vec::new();
    while let Some(enterprise) = waiting.pop_front() {
        if !seen.insert(enterprise.clone()) {
            continue;
        }
        let audit = host.store.audit(&enterprise).await.unwrap_or_default();
        let record = host.store.read(&enterprise).await.ok().flatten();
        for entry in &audit {
            if let AuditOutcome::Committed {
                retired, created, ..
            } = entry.outcome()
            {
                waiting.extend(retired.iter().chain(created.iter()).cloned());
            }
        }
        let revision = record.as_ref().map(|kept| kept.revision().get());
        revisions.push((enterprise.clone(), revision));
        rows.push(json!({
            "enterprise": enterprise.as_str(),
            "revision": revision,
            "orgs": record.as_ref().map(|kept| kept.orgs().map(|row| json!({
                "organization": row.organization().as_str(),
                "state": row.state().as_str(),
            })).collect::<Vec<_>>()).unwrap_or_default(),
            "audit": audit.iter().map(outcome).collect::<Vec<_>>(),
        }));
    }
    Pass { revisions, rows }
}

async fn found(options: &Options, faults: Arc<Faults>) -> Result<Host, String> {
    let memory = Arc::new(MemoryAuthority::new(
        options.max_age_ms,
        Arc::new(WallClock),
    ));
    let ids = Arc::new(SeededIds {
        seed: options.seed,
        next: AtomicU64::new(0),
    });
    let founder = ids.person_id();
    let named = |text: &str| PersonName::new(text).map_err(|error| error.to_string());
    memory
        .found(
            EnterpriseRecord::served(ServedEnterprise {
                id: options.enterprise.clone(),
                name: EnterpriseName::new("Eval enterprise").map_err(|error| error.to_string())?,
                identity: options.identity.clone(),
                founder: Founder {
                    person: founder.clone(),
                    binding: Binding {
                        issuer: options.identity.issuer.clone(),
                        client: options.identity.client.clone(),
                        subject: options.founder_subject.clone(),
                    },
                    email: None,
                    display_name: named("Founder")?,
                },
            }),
            &Actor::Authority,
        )
        .await
        .committed()?;
    let mut founded = vec![options.enterprise.clone()];
    let mut orgs = Vec::new();
    for (organization, keys) in &options.orgs {
        let of_one = ids.enterprise_id();
        let name = OrgName::new(organization.as_str()).map_err(|error| error.to_string())?;
        memory
            .found(
                EnterpriseRecord::of_one(EnterpriseOfOne {
                    id: of_one.clone(),
                    name: EnterpriseName::from(&name),
                    identity: options.identity.clone(),
                    organization: organization.clone(),
                    organization_name: name,
                    keys: keys.clone(),
                    origin: None,
                }),
                &Actor::Authority,
            )
            .await
            .committed()?;
        founded.push(of_one.clone());
        orgs.push((organization.clone(), of_one));
    }
    let store: Arc<dyn EnterpriseStore> = Arc::new(FaultyStore {
        inner: memory.clone(),
        faults: faults.clone(),
    });
    let feed: Arc<dyn EnterpriseFeed> = Arc::new(FaultyFeed {
        inner: memory,
        faults: faults.clone(),
    });
    let policy = CedarEnterprisePolicy::new()?;
    let signer = AuthoritySigner::ephemeral(options.enterprise.as_str())
        .map_err(|error| format!("the eval authority's signer: {error}"))?;
    let signer: Arc<dyn EnterpriseSigner> = Arc::new(Arc::new(signer));
    let address = nessa_enterprise::domain::AuthorityAddress::new(
        nessa_types::http_origin::HttpOrigin::parse("http://127.0.0.1:1")
            .expect("eval stand-in origin"),
        [0u8; nessa_enterprise::domain::DIGEST_BYTES],
    );
    Ok(Host {
        calls: AuthorityCalls::new(store.clone(), feed, Arc::new(policy), ids, signer, address),
        store,
        faults,
        founded,
        enterprise: options.enterprise.clone(),
        founder,
        orgs,
        max_age_ms: options.max_age_ms,
        boot: format!("{}-{}", std::process::id(), wall_ms()),
    })
}

async fn serve(options: Options) -> Result<(), String> {
    let host = Arc::new(found(&options, Arc::new(Faults::default())).await?);
    let calls = Router::new()
        .route("/call", post(call))
        .with_state(host.clone());
    let control = Router::new()
        .route("/eval/health", get(health))
        .route("/eval/faults", post(faults))
        .route("/eval/records", get(records))
        .with_state(host);
    let bind = |port: u16| async move {
        tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
            .await
            .map_err(|error| format!("bind 127.0.0.1:{port}: {error}"))
    };
    let call_listener = bind(options.call_port).await?;
    let control_listener = bind(options.control_port).await?;
    let served = tokio::try_join!(
        axum::serve(call_listener, calls),
        axum::serve(control_listener, control),
    );
    served.map(|_| ()).map_err(|error| error.to_string())
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    let parsed = options(std::env::args().skip(1).collect());
    let outcome = match parsed {
        Ok(options) => serve(options).await,
        Err(problem) => Err(problem),
    };
    match outcome {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("nessa-enterprise-eval: {problem}");
            std::process::ExitCode::FAILURE
        }
    }
}

trait Committed {
    fn committed(self) -> Result<(), String>;
}

impl Committed for StoreAnswer {
    fn committed(self) -> Result<(), String> {
        match self {
            StoreAnswer::Committed(_) => Ok(()),
            StoreAnswer::Refused(refusal) => Err(refusal.as_str().to_owned()),
            other => Err(format!("{other:?}")),
        }
    }
}
