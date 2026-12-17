#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use async_trait::async_trait;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_enterprise::application::{
    Authority, BindAnswer, EnterpriseFeed, EnterpriseIdSource, EnterpriseStore, SignedView,
    StoreAnswer, StoreFacts, StoreRead, ViewAnswer,
};
use nessa_enterprise::domain::{
    Actor, AuditCause, AuditEntry, AuditOutcome, Binding, Change, ClientId, EnterpriseId,
    EnterpriseName, EnterpriseOfOne, EnterpriseRecord, Founder, HeldMark, IdentitySource, InviteId,
    Issuer, MembershipSource, OrgKeys, OrgName, PersonId, Refusal, Revision, ServedEnterprise,
    Subject, DEFAULT_MAX_AGE_MS, SIGNATURE_BYTES,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::wire::{
    decode_request, encode_response, AdminChange, Answer, Call, ErrorCode, Request, Response,
};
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
    async fn found(&self, record: EnterpriseRecord, actor: &Actor, now_ms: u64) -> StoreAnswer {
        self.inner.found(record, actor, now_ms).await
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
}

struct Host {
    authority: Authority,
    store: Arc<dyn EnterpriseStore>,
    feed: Arc<dyn EnterpriseFeed>,
    faults: Arc<Faults>,
    founded: Vec<EnterpriseId>,
    enterprise: EnterpriseId,
    founder: PersonId,
    orgs: Vec<(OrganizationId, EnterpriseId)>,
    max_age_ms: u64,
    boot: String,
}

fn wall_ms() -> u64 {
    let wall = clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis())
        .unwrap_or_default();
    u64::try_from(wall).unwrap_or(u64::MAX)
}

impl Host {
    fn now_ms(&self) -> u64 {
        wall_ms()
    }

    fn issued_at_ms(&self) -> u64 {
        let age = u64::try_from(self.faults.view_age_ms.load(Ordering::SeqCst)).unwrap_or(0);
        wall_ms().saturating_sub(age)
    }
}

fn refused(refusal: Refusal) -> Answer {
    error(ErrorCode::Refused(refusal), refusal.as_str())
}

fn error(code: ErrorCode, message: &str) -> Answer {
    Answer::Error {
        code,
        message: message.to_owned(),
    }
}

fn written(answer: StoreAnswer, conflict: ErrorCode) -> Answer {
    match answer {
        StoreAnswer::Committed(revision) => Answer::Committed(revision),
        StoreAnswer::Unchanged => Answer::Unchanged,
        StoreAnswer::Conflict => error(conflict, conflict.as_str()),
        StoreAnswer::Refused(refusal) => refused(refusal),
        StoreAnswer::UnknownEnterprise => error(ErrorCode::UnknownEnterprise, "no such enterprise"),
        StoreAnswer::Unavailable => error(
            ErrorCode::Unavailable,
            "the store could not write the change with its audit",
        ),
    }
}

fn admin_change(host: &Host, change: AdminChange) -> Change {
    match change {
        AdminChange::Invite {
            organization_name,
            expires_at_ms,
        } => Change::Invite {
            invite: host.authority.ids().invite_id(),
            organization_name,
            expires_at_ms,
        },
        AdminChange::WithdrawInvite { invite } => Change::WithdrawInvite { invite },
        AdminChange::RemoveOrg { organization } => Change::RemoveOrg { organization },
        AdminChange::SetPolicy { policy } => Change::SetPolicy { policy },
        AdminChange::SetIdentity { identity } => Change::SetIdentity { identity },
        AdminChange::SetAdmins { admins } => Change::SetAdmins { admins },
        AdminChange::Rename {
            person,
            display_name,
        } => Change::Rename {
            person,
            display_name,
        },
        AdminChange::Suspend { person } => Change::Suspend { person },
        AdminChange::Restore { person } => Change::Restore { person },
        AdminChange::Remove { person } => Change::Remove { person },
        AdminChange::RecoverAdmin {
            organization,
            person,
        } => Change::RecoverAdmin {
            organization,
            person,
        },
    }
}

async fn holder(host: &Host, organization: &OrganizationId) -> Result<EnterpriseId, Answer> {
    match host.store.holder_of(organization).await {
        Ok(Some(enterprise)) => Ok(enterprise),
        Ok(None) => Err(error(
            ErrorCode::UnknownEnterprise,
            "the organization is not held",
        )),
        Err(_) => Err(error(
            ErrorCode::Unavailable,
            "the authority's store could not be read",
        )),
    }
}

async fn answer(host: &Host, caller: OrganizationId, call: Call) -> Answer {
    let now_ms = host.now_ms();
    let as_org = Actor::Organization(caller.clone());
    match call {
        Call::View {
            organization,
            after,
        } => view(host, &organization, after, host.issued_at_ms()).await,
        Call::Publish { publication } => {
            let enterprise = match holder(host, publication.organization()).await {
                Ok(found) => found,
                Err(answer) => return answer,
            };
            let change = Change::Publish { publication };
            written(
                host.authority
                    .apply_current(&enterprise, &as_org, &change, now_ms)
                    .await,
                ErrorCode::Busy,
            )
        }
        Call::Join { acceptance, .. } => {
            let enterprise = acceptance.enterprise.clone();
            let change = Change::Join { acceptance };
            written(
                host.authority
                    .apply_current(&enterprise, &as_org, &change, now_ms)
                    .await,
                ErrorCode::Busy,
            )
        }
        Call::Leave { organization } => {
            let enterprise = match holder(host, &organization).await {
                Ok(found) => found,
                Err(answer) => return answer,
            };
            let change = Change::Leave { organization };
            written(
                host.authority
                    .apply_current(&enterprise, &as_org, &change, now_ms)
                    .await,
                ErrorCode::Busy,
            )
        }
        Call::Bind {
            binding,
            email,
            display_name,
        } => bind(host, &caller, binding, email, display_name, now_ms).await,
        Call::Offer {
            subject,
            offer_revision,
        } => {
            let enterprise = match holder(host, &caller).await {
                Ok(found) => found,
                Err(answer) => return answer,
            };
            let change = Change::Offer {
                resource_org: caller,
                subject,
                offer_revision,
            };
            written(
                host.authority
                    .apply_current(&enterprise, &as_org, &change, now_ms)
                    .await,
                ErrorCode::Busy,
            )
        }
        Call::WithdrawOffer {
            subject,
            offer_revision,
        } => {
            let enterprise = match holder(host, &caller).await {
                Ok(found) => found,
                Err(answer) => return answer,
            };
            let change = Change::WithdrawOffer {
                resource_org: caller,
                subject,
                offer_revision,
            };
            written(
                host.authority
                    .apply_current(&enterprise, &as_org, &change, now_ms)
                    .await,
                ErrorCode::Busy,
            )
        }
        Call::Admin {
            session,
            expected,
            change,
        } => {
            let Ok(person) = PersonId::new(session) else {
                return error(
                    ErrorCode::Malformed,
                    "the stand-in reads a session as a person id",
                );
            };
            let change = admin_change(host, change);
            written(
                host.authority
                    .apply(
                        &host.enterprise,
                        expected,
                        &Actor::Person(person),
                        &change,
                        now_ms,
                    )
                    .await,
                ErrorCode::Conflict,
            )
        }
    }
}

async fn view(
    host: &Host,
    organization: &OrganizationId,
    after: Option<HeldMark>,
    now_ms: u64,
) -> Answer {
    match host.feed.view(organization, after, now_ms).await {
        ViewAnswer::View(view) => Answer::View(SignedView {
            view,
            signature: [0u8; SIGNATURE_BYTES],
            rotations: Vec::new(),
        }),
        ViewAnswer::NotModified => Answer::NotModified,
        ViewAnswer::NotHeld => error(ErrorCode::UnknownEnterprise, "the organization is not held"),
        ViewAnswer::Unavailable => error(
            ErrorCode::Unavailable,
            "the authority's store could not be read",
        ),
    }
}

async fn bind(
    host: &Host,
    caller: &OrganizationId,
    binding: Binding,
    email: Option<nessa_enterprise::domain::VerifiedEmail>,
    display_name: PersonName,
    now_ms: u64,
) -> Answer {
    let enterprise = match holder(host, caller).await {
        Ok(found) => found,
        Err(answer) => return answer,
    };
    let actor = Actor::Organization(caller.clone());
    match host
        .authority
        .bind(&enterprise, &actor, binding, email, display_name, now_ms)
        .await
    {
        Ok(person) => Answer::Bound(person),
        Err(BindAnswer::Refused(refusal)) => refused(refusal),
        Err(BindAnswer::Busy) => error(ErrorCode::Busy, "retries ran out under contention"),
        Err(BindAnswer::UnknownEnterprise) => {
            error(ErrorCode::UnknownEnterprise, "no such enterprise")
        }
        Err(BindAnswer::Unavailable) => error(
            ErrorCode::Unavailable,
            "the store could not write the change with its audit",
        ),
    }
}

fn caller(headers: &HeaderMap) -> Option<OrganizationId> {
    let value = headers.get(ACTOR_HEADER)?.to_str().ok()?;
    OrganizationId::new(value.strip_prefix(ORGANIZATION_PREFIX)?).ok()
}

async fn call(
    State(host): State<Arc<Host>>,
    headers: HeaderMap,
    body: String,
) -> (StatusCode, [(&'static str, String); 1], String) {
    let boot = [(BOOT_HEADER, host.boot.clone())];
    let request = match decode_request(&body) {
        Ok(request) => request,
        Err(problem) => return (StatusCode::BAD_REQUEST, boot, problem.0),
    };
    let Request { id, call } = request;
    let Some(organization) = caller(&headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            boot,
            format!("send {ACTOR_HEADER}: organization:<id>"),
        );
    };
    let views_another =
        matches!(&call, Call::View { organization: viewed, .. } if *viewed != organization);
    if views_another {
        return (
            StatusCode::FORBIDDEN,
            boot,
            format!("{} may view only itself", organization.as_str()),
        );
    }
    let response = Response {
        id,
        answer: answer(&host, organization, call).await,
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
    let memory = Arc::new(MemoryAuthority::new(options.max_age_ms));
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
            0,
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
                0,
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
    let feed: Arc<dyn EnterpriseFeed> = memory;
    let policy = CedarEnterprisePolicy::new()?;
    Ok(Host {
        authority: Authority::new(store.clone(), Arc::new(policy), ids),
        store,
        feed,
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
