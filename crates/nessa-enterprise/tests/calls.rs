mod common;

use async_trait::async_trait;
use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_data::{PostgresTarget, SqlStore};
use nessa_enterprise::application::{
    AdminChange, Answer, Authority, AuthorityCalls, BindAnswer, Call, Caller, EnterpriseFeed,
    EnterpriseIdSource, EnterprisePolicyEvaluator, EnterpriseSigner, EnterpriseStore, ErrorCode,
    StoreAnswer, StoreFacts, StoreRead, StoreUnavailable, ViewAnswer, MAX_ATTEMPTS,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AuditEntry, AuditOutcome, Change, EnterpriseId, EnterpriseRecord, HeldMark,
    InviteId, JoiningPeople, Milliseconds, OrgName, PersonId, Refusal, Revision, ShareSubject,
    DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::signer::AuthoritySigner;
use nessa_enterprise::infrastructure::sql::{SqlEnterpriseStore, SCHEMA};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

const STEPS: usize = 40;
const SEEDS: u64 = 6;
const ORGS: [&str; 3] = ["o1", "o2", "o3"];

static SIGNER: LazyLock<Arc<AuthoritySigner>> =
    LazyLock::new(|| Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap()));

struct Counter(AtomicU8, AtomicU8);

impl EnterpriseIdSource for Counter {
    fn person_id(&self) -> PersonId {
        person(100 + self.0.fetch_add(1, Ordering::SeqCst))
    }

    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!("solo-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }

    fn invite_id(&self) -> InviteId {
        invite(&format!("invite-{}", self.1.fetch_add(1, Ordering::SeqCst)))
    }
}

trait Stores: EnterpriseStore + EnterpriseFeed {}

impl<T: EnterpriseStore + EnterpriseFeed> Stores for T {}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Memory,
    Sqlite,
    Postgres,
}

static OPENED: AtomicUsize = AtomicUsize::new(0);

enum Place {
    Memory,
    Sqlite(tempfile::TempDir),
    Postgres(PostgresTarget),
}

impl Place {
    fn new(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Memory => Some(Self::Memory),
            Kind::Sqlite => Some(Self::Sqlite(tempfile::tempdir().unwrap())),
            Kind::Postgres => {
                let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
                    eprintln!(
                        "NESSA_POSTGRES_URL is not set; the Postgres enterprise store did not run"
                    );
                    return None;
                };
                let database = nessa_postgres::BlockingDatabase::open(
                    &url,
                    nessa_postgres::PoolOptions::default(),
                )
                .unwrap();
                let n = OPENED.fetch_add(1, Ordering::SeqCst);
                Some(Self::Postgres(PostgresTarget {
                    database,
                    schema: format!("enterprise_calls_{}_{n}", std::process::id()),
                }))
            }
        }
    }

    fn open(&self, clock: &Arc<TestClock>) -> Arc<dyn Stores> {
        let epoch = nessa_deployment_core::Epoch::new(1).unwrap();
        let sql = match self {
            Self::Memory => {
                return Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
            }
            Self::Sqlite(directory) => {
                let path = directory.path().join("enterprise").join("authority.sqlite");
                nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
                SqlStore::sqlite(&path, SCHEMA, epoch).unwrap()
            }
            Self::Postgres(target) => SqlStore::postgres(target, SCHEMA, epoch).unwrap(),
        };
        Arc::new(SqlEnterpriseStore::new(
            sql,
            DEFAULT_MAX_AGE_MS,
            clock.clone(),
        ))
    }
}

struct Side {
    _place: Place,
    clock: Arc<TestClock>,
    store: Arc<dyn Stores>,
}

impl Side {
    async fn open(kind: Kind) -> Option<Self> {
        let place = Place::new(kind)?;
        let clock = Arc::new(TestClock::default());
        let store = place.open(&clock);
        for record in [
            served("ent-e", person(1), "sub-1"),
            of_one("solo-o1", &org("o1"), 11),
            of_one("solo-o2", &org("o2"), 12),
        ] {
            let revision = record.revision();
            assert_eq!(
                store.found(record, &Actor::Authority).await,
                StoreAnswer::Committed(revision)
            );
        }
        Some(Self {
            _place: place,
            clock,
            store,
        })
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> Vec<AuditEntry> {
        self.store.audit(enterprise).await.unwrap()
    }

    async fn read(&self, enterprise: &EnterpriseId) -> Option<EnterpriseRecord> {
        self.store.read(enterprise).await.unwrap()
    }
}

fn policy() -> Arc<CedarEnterprisePolicy> {
    Arc::new(CedarEnterprisePolicy::new().unwrap())
}

fn signer() -> Arc<dyn EnterpriseSigner> {
    Arc::new(SIGNER.clone())
}

fn test_address() -> nessa_enterprise::domain::AuthorityAddress {
    nessa_enterprise::domain::AuthorityAddress::new(
        nessa_types::http_origin::HttpOrigin::parse("https://authority.example").unwrap(),
        [0x55; nessa_enterprise::domain::DIGEST_BYTES],
    )
}

fn calls_over(store: Arc<dyn EnterpriseStore>, feed: Arc<dyn EnterpriseFeed>) -> AuthorityCalls {
    AuthorityCalls::new(
        store,
        feed,
        policy(),
        Arc::new(Counter(AtomicU8::new(0), AtomicU8::new(0))),
        signer(),
        test_address(),
    )
}

fn admin_caller() -> Caller {
    admin_of("ent-e")
}

fn admin_of(acting_on: &str) -> Caller {
    Caller::Admin {
        person: person(1),
        via: org("o1"),
        enterprise: enterprise(acting_on),
    }
}

fn acceptance(invite: InviteId, organization: &OrganizationId, current: &str) -> Acceptance {
    acceptance_into("ent-e", invite, organization, current)
}

fn acceptance_into(
    into: &str,
    invite: InviteId,
    organization: &OrganizationId,
    current: &str,
) -> Acceptance {
    Acceptance {
        invite,
        enterprise: enterprise(into),
        organization: organization.clone(),
        current_enterprise: enterprise(current),
        keys: keys(20),
        origin: None,
        people: JoiningPeople::default(),
    }
}

fn invite_change(expires: u64) -> AdminChange {
    AdminChange::Invite {
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: Milliseconds::new(expires).unwrap(),
    }
}

struct Oracle {
    authority: Authority,
    store: Arc<dyn Stores>,
    signer: Arc<AuthoritySigner>,
}

fn coded(code: ErrorCode) -> Answer {
    Answer::Error {
        code,
        message: String::new(),
    }
}

fn stored(answer: StoreAnswer, conflict: ErrorCode, held: bool) -> Answer {
    match answer {
        StoreAnswer::Committed(revision) => Answer::Committed(revision),
        StoreAnswer::Unchanged => Answer::Unchanged,
        StoreAnswer::Conflict => coded(conflict),
        StoreAnswer::Refused(refusal) => coded(ErrorCode::Refused(refusal)),
        StoreAnswer::UnknownEnterprise if held => coded(ErrorCode::Unavailable),
        StoreAnswer::UnknownEnterprise => coded(ErrorCode::UnknownEnterprise),
        StoreAnswer::Unavailable => coded(ErrorCode::Unavailable),
    }
}

impl Oracle {
    async fn held(&self, organization: &OrganizationId) -> Result<EnterpriseId, Answer> {
        match self.store.holder_of(organization).await {
            Ok(Some(enterprise)) => Ok(enterprise),
            Ok(None) => Err(coded(ErrorCode::UnknownEnterprise)),
            Err(StoreUnavailable) => Err(coded(ErrorCode::Unavailable)),
        }
    }

    async fn write(&self, caller: &OrganizationId, change: Change) -> Answer {
        match self.held(caller).await {
            Ok(enterprise) => stored(
                self.authority
                    .apply_current(&enterprise, &Actor::Organization(caller.clone()), &change)
                    .await,
                ErrorCode::Busy,
                true,
            ),
            Err(answer) => answer,
        }
    }

    async fn answer(&self, caller: &Caller, call: Call, now_ms: u64) -> Answer {
        match (caller, call) {
            (
                Caller::Admin {
                    person,
                    enterprise: acting_on,
                    ..
                },
                Call::Admin {
                    expected, change, ..
                },
            ) => match change {
                AdminChange::Invite {
                    organization_name,
                    expires_at_ms,
                } => {
                    let record = match self.store.read(acting_on).await {
                        Ok(Some(record)) => record,
                        Ok(None) => return coded(ErrorCode::UnknownEnterprise),
                        Err(_) => return coded(ErrorCode::Unavailable),
                    };
                    let invite = self.authority.ids().invite_id();
                    let change = Change::Invite {
                        invite: invite.clone(),
                        organization_name: organization_name.clone(),
                        expires_at_ms,
                    };
                    match self
                        .authority
                        .apply(acting_on, expected, &Actor::Person(person.clone()), &change)
                        .await
                    {
                        StoreAnswer::Committed(revision) => {
                            let address = test_address();
                            Answer::Invited {
                                revision,
                                invite: nessa_enterprise::domain::InviteRef::of(&invite),
                                token: Box::new(nessa_enterprise::domain::InviteToken {
                                    enterprise: acting_on.clone(),
                                    enterprise_name: record.name().clone(),
                                    invite,
                                    organization_name,
                                    expires_at_ms,
                                    issued_at_ms: Milliseconds::new(now_ms).unwrap(),
                                    authority: address,
                                    view_key: self.signer.current_key().await.unwrap(),
                                }),
                            }
                        }
                        other => stored(other, ErrorCode::Conflict, false),
                    }
                }
                AdminChange::Rename {
                    person: target,
                    display_name,
                } => stored(
                    self.authority
                        .apply(
                            acting_on,
                            expected,
                            &Actor::Person(person.clone()),
                            &Change::Rename {
                                person: target,
                                display_name,
                            },
                        )
                        .await,
                    ErrorCode::Conflict,
                    false,
                ),
                other => panic!("the programs do not send {other:?}"),
            },
            (
                Caller::Organization(caller),
                Call::View {
                    organization,
                    after,
                },
            ) => {
                if *caller != organization {
                    if let Err(answer) = self.held(caller).await {
                        return answer;
                    }
                    return coded(ErrorCode::Refused(Refusal::NotPermitted));
                }
                if let Err(answer) = self.held(caller).await {
                    return answer;
                }
                match self.store.view(&organization, after, now_ms).await {
                    ViewAnswer::View(view) => {
                        let roots = nessa_enterprise::domain::AuthorityTlsRoots::single(
                            *test_address().tls_root_sha256(),
                        );
                        Answer::View(
                            self.signer
                                .sign_view(view.with_authority_tls_roots(roots))
                                .unwrap(),
                        )
                    }
                    ViewAnswer::NotModified => Answer::NotModified,
                    ViewAnswer::NotHeld => coded(ErrorCode::UnknownEnterprise),
                    ViewAnswer::Unavailable => coded(ErrorCode::Unavailable),
                }
            }
            (Caller::Organization(caller), Call::Join { acceptance, .. }) => stored(
                self.authority
                    .apply_current(
                        &acceptance.enterprise.clone(),
                        &Actor::Organization(caller.clone()),
                        &Change::Join { acceptance },
                    )
                    .await,
                ErrorCode::Busy,
                false,
            ),
            (Caller::Organization(caller), Call::Leave { organization }) => {
                self.write(caller, Change::Leave { organization }).await
            }
            (Caller::Organization(caller), Call::Publish { publication }) => {
                self.write(caller, Change::Publish { publication }).await
            }
            (
                Caller::Organization(caller),
                Call::Offer {
                    subject,
                    offer_revision,
                },
            ) => {
                let change = Change::Offer {
                    resource_org: caller.clone(),
                    subject,
                    offer_revision,
                };
                self.write(caller, change).await
            }
            (
                Caller::Organization(caller),
                Call::WithdrawOffer {
                    subject,
                    offer_revision,
                },
            ) => {
                let change = Change::WithdrawOffer {
                    resource_org: caller.clone(),
                    subject,
                    offer_revision,
                };
                self.write(caller, change).await
            }
            (
                Caller::Organization(caller),
                Call::Bind {
                    binding,
                    email,
                    display_name,
                },
            ) => match self.held(caller).await {
                Ok(enterprise) => match self
                    .authority
                    .bind(
                        &enterprise,
                        &Actor::Organization(caller.clone()),
                        binding,
                        email,
                        display_name,
                    )
                    .await
                {
                    Ok((person, revision)) => Answer::Bound { person, revision },
                    Err(BindAnswer::Refused(refusal)) => coded(ErrorCode::Refused(refusal)),
                    Err(BindAnswer::Busy) => coded(ErrorCode::Busy),
                    Err(BindAnswer::UnknownEnterprise | BindAnswer::Unavailable) => {
                        coded(ErrorCode::Unavailable)
                    }
                },
                Err(answer) => answer,
            },
            (_, call) => panic!("the programs do not send {call:?}"),
        }
    }
}

fn plain(answer: Answer) -> Answer {
    match answer {
        Answer::Error { code, .. } => coded(code),
        other => other,
    }
}

struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn org(&mut self) -> OrganizationId {
        let index = usize::try_from(self.below(3)).unwrap();
        org(ORGS[index])
    }
}

async fn revision_of(side: &Side) -> Revision {
    side.read(&enterprise("ent-e")).await.unwrap().revision()
}

async fn step(rng: &mut Seeded, side: &Side, invites: &mut Vec<InviteId>) -> (Caller, Call) {
    match rng.below(10) {
        0 => {
            let current = revision_of(side).await;
            let expected = if rng.below(4) == 0 {
                Revision::new(current.get().saturating_sub(1).max(1)).unwrap()
            } else {
                current
            };
            invites.push(invite(&format!("invite-{}", invites.len())));
            let acting_on = if rng.below(6) == 0 {
                "ent-missing"
            } else {
                "ent-e"
            };
            (
                admin_of(acting_on),
                Call::Admin {
                    session: String::new(),
                    expected,
                    change: invite_change(1_000_000),
                },
            )
        }
        1 => {
            let caller = rng.org();
            let organization = if rng.below(3) == 0 {
                rng.org()
            } else {
                caller.clone()
            };
            let into = if rng.below(6) == 0 {
                "ent-missing"
            } else {
                "ent-e"
            };
            let index =
                usize::try_from(rng.below(u64::try_from(invites.len()).unwrap() + 1)).unwrap();
            let invite = invites
                .get(index)
                .cloned()
                .unwrap_or_else(|| invite("invite-none"));
            let current = format!("solo-{}", organization.as_str());
            (
                Caller::Organization(caller),
                Call::Join {
                    acceptance: acceptance_into(into, invite, &organization, &current),
                },
            )
        }
        2 => {
            let caller = rng.org();
            let organization = if rng.below(3) == 0 {
                rng.org()
            } else {
                caller.clone()
            };
            (Caller::Organization(caller), Call::Leave { organization })
        }
        6 => {
            let caller = rng.org();
            let organization = if rng.below(3) == 0 {
                rng.org()
            } else {
                caller.clone()
            };
            let seed = [11, 12, 20][usize::try_from(rng.below(3)).unwrap()];
            let publication = Published::new(rng.below(3) + 1).build(&organization, seed);
            (Caller::Organization(caller), Call::Publish { publication })
        }
        7 | 8 => {
            let subject = ShareSubject::Person(person(1 + u8::try_from(rng.below(2)).unwrap()));
            let offer_revision = Revision::new(rng.below(3) + 1).unwrap();
            let call = if rng.below(2) == 0 {
                Call::Offer {
                    subject,
                    offer_revision,
                }
            } else {
                Call::WithdrawOffer {
                    subject,
                    offer_revision,
                }
            };
            (Caller::Organization(rng.org()), call)
        }
        9 => {
            let expected = revision_of(side).await;
            (
                admin_caller(),
                Call::Admin {
                    session: String::new(),
                    expected,
                    change: AdminChange::Rename {
                        person: person(1 + u8::try_from(rng.below(2)).unwrap()),
                        display_name: named("Renamed"),
                    },
                },
            )
        }
        3 | 4 => {
            let caller = rng.org();
            let organization = if rng.below(3) == 0 {
                rng.org()
            } else {
                caller.clone()
            };
            let after = None::<HeldMark>;
            (
                Caller::Organization(caller),
                Call::View {
                    organization,
                    after,
                },
            )
        }
        _ => {
            let subject = format!("sub-{}", rng.below(4));
            (
                Caller::Organization(rng.org()),
                Call::Bind {
                    binding: binding(&subject),
                    email: None,
                    display_name: named("Person"),
                },
            )
        }
    }
}

async fn program(kind: Kind, seed: u64) {
    let (Some(through), Some(direct)) = (Side::open(kind).await, Side::open(kind).await) else {
        return;
    };
    let calls = calls_over(through.store.clone(), through.store.clone());
    let oracle = Oracle {
        authority: Authority::new(
            direct.store.clone(),
            policy(),
            Arc::new(Counter(AtomicU8::new(0), AtomicU8::new(0))),
        ),
        store: direct.store.clone(),
        signer: SIGNER.clone(),
    };
    let mut rng = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut invites = Vec::new();
    for at in 0..STEPS {
        let now_ms = 1_000 + u64::try_from(at).unwrap() * 1_000;
        through.clock.set(now_ms);
        direct.clock.set(now_ms);
        let (caller, call) = step(&mut rng, &through, &mut invites).await;
        let got = plain(calls.answer(&caller, call.clone(), now_ms).await);
        let want = plain(oracle.answer(&caller, call.clone(), now_ms).await);
        assert_eq!(got, want, "seed {seed} step {at}: {caller:?} {call:?}");
    }
    let mut enterprises = vec![
        enterprise("ent-e"),
        enterprise("solo-o1"),
        enterprise("solo-o2"),
    ];
    for organization in ORGS {
        if let Some(held) = through.store.holder_of(&org(organization)).await.unwrap() {
            enterprises.push(held);
        }
    }
    for id in enterprises {
        assert_eq!(through.read(&id).await, direct.read(&id).await, "{id:?}");
        assert_eq!(through.audit(&id).await, direct.audit(&id).await, "{id:?}");
    }
}

async fn every_seed(kind: Kind) {
    for seed in 1..=SEEDS {
        program(kind, seed).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prop_entorg_021_calls_answer_as_the_authority_memory() {
    every_seed(Kind::Memory).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prop_entorg_021_calls_answer_as_the_authority_sqlite() {
    every_seed(Kind::Sqlite).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prop_entorg_021_calls_answer_as_the_authority_postgres() {
    every_seed(Kind::Postgres).await;
}

struct Faulty {
    inner: Arc<dyn Stores>,
    conflicts: bool,
    unread: bool,
    unread_record: bool,
    gone: Option<EnterpriseId>,
    attempts: AtomicUsize,
}

#[async_trait]
impl EnterpriseStore for Faulty {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        self.inner.found(record, actor).await
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        if self.unread || self.unread_record {
            return Err(StoreUnavailable);
        }
        self.inner.read(enterprise).await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        if self.unread {
            return Err(StoreUnavailable);
        }
        match &self.gone {
            Some(gone) => Ok(Some(gone.clone())),
            None => self.inner.holder_of(organization).await,
        }
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        if self.conflicts {
            return StoreAnswer::Conflict;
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

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
        self.inner.leaving().await
    }
}

#[derive(Default)]
struct Fault {
    conflicts: bool,
    unread: bool,
    unread_record: bool,
    gone: Option<&'static str>,
}

async fn faulty(kind: Kind, fault: Fault) -> Option<(Side, Arc<Faulty>, AuthorityCalls)> {
    let Fault {
        conflicts,
        unread,
        unread_record,
        gone,
    } = fault;
    let side = Side::open(kind).await?;
    let store = Arc::new(Faulty {
        inner: side.store.clone(),
        conflicts,
        unread,
        unread_record,
        gone: gone.map(enterprise),
        attempts: AtomicUsize::new(0),
    });
    let calls = calls_over(store.clone(), side.store.clone());
    Some((side, store, calls))
}

fn code_of(answer: Answer) -> ErrorCode {
    match answer {
        Answer::Error { code, .. } => code,
        other => panic!("expected an error, got {other:?}"),
    }
}

async fn busy_after_retries(kind: Kind) {
    let Some((side, store, calls)) = faulty(
        kind,
        Fault {
            conflicts: true,
            ..Fault::default()
        },
    )
    .await
    else {
        return;
    };
    let before = side.audit(&enterprise("solo-o1")).await;
    let leave = Call::Leave {
        organization: org("o1"),
    };
    let answer = calls
        .answer(&Caller::Organization(org("o1")), leave, 1_000)
        .await;
    assert_eq!(code_of(answer), ErrorCode::Busy);
    assert_eq!(side.audit(&enterprise("solo-o1")).await, before);
    assert_eq!(store.attempts.load(Ordering::SeqCst), MAX_ATTEMPTS);
}

async fn stale_admin_conflict(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let current = revision_of(&side).await;
    let fresh = Call::Admin {
        session: String::new(),
        expected: current,
        change: invite_change(1_000_000),
    };
    assert!(matches!(
        calls.answer(&admin_caller(), fresh, 1_000).await,
        Answer::Invited { .. }
    ));
    let stale = Call::Admin {
        session: String::new(),
        expected: current,
        change: invite_change(1_000_000),
    };
    assert_eq!(
        code_of(calls.answer(&admin_caller(), stale, 2_000).await),
        ErrorCode::Conflict
    );
    assert_eq!(revision_of(&side).await.get(), current.get() + 1);
}

async fn unread_store_unavailable(kind: Kind) {
    let Some((_side, _store, calls)) = faulty(
        kind,
        Fault {
            unread: true,
            ..Fault::default()
        },
    )
    .await
    else {
        return;
    };
    let o1 = Caller::Organization(org("o1"));
    for call in [
        Call::Leave {
            organization: org("o1"),
        },
        Call::View {
            organization: org("o1"),
            after: None,
        },
        Call::Bind {
            binding: binding("sub-9"),
            email: None,
            display_name: named("Person"),
        },
    ] {
        assert_eq!(
            code_of(calls.answer(&o1, call, 1_000).await),
            ErrorCode::Unavailable
        );
    }
}

async fn holder_gone_after_lookup_unavailable(kind: Kind) {
    let Some((_side, _store, calls)) = faulty(
        kind,
        Fault {
            gone: Some("solo-retired"),
            ..Fault::default()
        },
    )
    .await
    else {
        return;
    };
    let o1 = Caller::Organization(org("o1"));
    let leave = Call::Leave {
        organization: org("o1"),
    };
    assert_eq!(
        code_of(calls.answer(&o1, leave, 1_000).await),
        ErrorCode::Unavailable
    );
    let bind = Call::Bind {
        binding: binding("sub-9"),
        email: None,
        display_name: named("Person"),
    };
    assert_eq!(
        code_of(calls.answer(&o1, bind, 1_000).await),
        ErrorCode::Unavailable
    );
    let view = Call::View {
        organization: org("o1"),
        after: None,
    };
    assert_eq!(
        code_of(calls.answer(&o1, view, 1_000).await),
        ErrorCode::Unavailable
    );
}

async fn unread_record_view_unavailable(kind: Kind) {
    let Some((_side, _store, calls)) = faulty(
        kind,
        Fault {
            unread_record: true,
            ..Fault::default()
        },
    )
    .await
    else {
        return;
    };
    let view = Call::View {
        organization: org("o1"),
        after: None,
    };
    assert_eq!(
        code_of(
            calls
                .answer(&Caller::Organization(org("o1")), view, 1_000)
                .await
        ),
        ErrorCode::Unavailable
    );
}

async fn caller_kind_must_match_the_call(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let before = revision_of(&side).await;
    let admin_call = Call::Admin {
        session: String::new(),
        expected: before,
        change: invite_change(1_000_000),
    };
    assert_eq!(
        code_of(
            calls
                .answer(&Caller::Organization(org("o1")), admin_call, 1_000)
                .await
        ),
        ErrorCode::Malformed
    );
    let leave = Call::Leave {
        organization: org("o1"),
    };
    assert_eq!(
        code_of(calls.answer(&admin_caller(), leave, 1_000).await),
        ErrorCode::Malformed
    );
    assert_eq!(revision_of(&side).await, before);
    assert_eq!(
        side.store.holder_of(&org("o1")).await.unwrap(),
        Some(enterprise("solo-o1"))
    );
}

async fn other_org_leave_forbidden(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let o1 = Caller::Organization(org("o1"));
    let before = side.audit(&enterprise("solo-o2")).await;
    let own = side.audit(&enterprise("solo-o1")).await.len();
    for named in ["o2", "o3"] {
        let leave = Call::Leave {
            organization: org(named),
        };
        assert_eq!(
            code_of(calls.answer(&o1, leave, 1_000).await),
            ErrorCode::Refused(Refusal::NotPermitted),
            "{named}"
        );
    }
    assert_eq!(side.audit(&enterprise("solo-o2")).await, before);
    let after = side.audit(&enterprise("solo-o1")).await;
    assert_eq!(after.len(), own + 2);
    for entry in &after[own..] {
        assert_eq!(
            entry.outcome(),
            &AuditOutcome::Refused(Refusal::NotPermitted)
        );
        assert_eq!(entry.actor(), &Actor::Organization(org("o1")));
    }
}

async fn other_org_join_forbidden(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let invited = calls
        .answer(
            &admin_caller(),
            Call::Admin {
                session: String::new(),
                expected: revision_of(&side).await,
                change: invite_change(1_000_000),
            },
            1_000,
        )
        .await;
    assert!(matches!(invited, Answer::Invited { .. }), "{invited:?}");
    let before = side.audit(&enterprise("ent-e")).await.len();
    let join = Call::Join {
        acceptance: acceptance(invite("invite-0"), &org("o2"), "solo-o2"),
    };
    assert_eq!(
        code_of(
            calls
                .answer(&Caller::Organization(org("o1")), join, 2_000)
                .await
        ),
        ErrorCode::Refused(Refusal::NotPermitted)
    );
    let after = side.audit(&enterprise("ent-e")).await;
    assert_eq!(after.len(), before + 1);
    assert_eq!(after[before].actor(), &Actor::Organization(org("o1")));
    assert_eq!(
        after[before].outcome(),
        &AuditOutcome::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        side.store.holder_of(&org("o2")).await.unwrap(),
        Some(enterprise("solo-o2"))
    );
}

async fn missing_enterprise_unknown(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let before = side.audit(&enterprise("ent-e")).await;
    let join = Call::Join {
        acceptance: acceptance_into("ent-missing", invite("invite-0"), &org("o1"), "solo-o1"),
    };
    assert_eq!(
        code_of(
            calls
                .answer(&Caller::Organization(org("o1")), join, 1_000)
                .await
        ),
        ErrorCode::UnknownEnterprise
    );
    let admin = Call::Admin {
        session: String::new(),
        expected: revision_of(&side).await,
        change: invite_change(1_000_000),
    };
    assert_eq!(
        code_of(calls.answer(&admin_of("ent-missing"), admin, 1_000).await),
        ErrorCode::UnknownEnterprise
    );
    assert_eq!(side.audit(&enterprise("ent-e")).await, before);
    assert_eq!(
        side.store.holder_of(&org("o1")).await.unwrap(),
        Some(enterprise("solo-o1"))
    );
}

async fn other_org_view_forbidden(kind: Kind) {
    let Some(side) = Side::open(kind).await else {
        return;
    };
    let calls = calls_over(side.store.clone(), side.store.clone());
    let o1 = Caller::Organization(org("o1"));
    let other = Call::View {
        organization: org("o2"),
        after: None,
    };
    assert_eq!(
        code_of(calls.answer(&o1, other, 1_000).await),
        ErrorCode::Refused(Refusal::NotPermitted)
    );
    let own = Call::View {
        organization: org("o1"),
        after: None,
    };
    let Answer::View(signed) = calls.answer(&o1, own, 1_000).await else {
        panic!("an organization reads its own view");
    };
    assert_eq!(signed.view.organization(), &org("o1"));
    let policy = CedarEnterprisePolicy::new().unwrap();
    let record = side.read(&enterprise("solo-o1")).await.unwrap();
    let actor = Actor::Organization(org("o1"));
    assert!(policy.may_view(&actor, &org("o1"), &record));
    assert!(!policy.may_view(&actor, &org("o2"), &record));
    assert!(!policy.may_view(&Actor::Person(person(1)), &org("o1"), &record));
    assert!(!policy.may_view(&Actor::Authority, &org("o1"), &record));
}

macro_rules! on_every_store {
    ($($case:ident: $memory:ident, $sqlite:ident, $postgres:ident;)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $memory() {
                $case(Kind::Memory).await;
            }

            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $sqlite() {
                $case(Kind::Sqlite).await;
            }

            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $postgres() {
                $case(Kind::Postgres).await;
            }
        )*
    };
}

on_every_store! {
    busy_after_retries:
        spec_entorg_021_busy_after_retries_memory,
        spec_entorg_021_busy_after_retries_sqlite,
        spec_entorg_021_busy_after_retries_postgres;
    stale_admin_conflict:
        spec_entorg_021_stale_admin_conflict_memory,
        spec_entorg_021_stale_admin_conflict_sqlite,
        spec_entorg_021_stale_admin_conflict_postgres;
    unread_store_unavailable:
        spec_entorg_021_unread_store_unavailable_memory,
        spec_entorg_021_unread_store_unavailable_sqlite,
        spec_entorg_021_unread_store_unavailable_postgres;
    holder_gone_after_lookup_unavailable:
        spec_entorg_021_holder_gone_after_lookup_unavailable_memory,
        spec_entorg_021_holder_gone_after_lookup_unavailable_sqlite,
        spec_entorg_021_holder_gone_after_lookup_unavailable_postgres;
    unread_record_view_unavailable:
        spec_entorg_021_unread_record_view_unavailable_memory,
        spec_entorg_021_unread_record_view_unavailable_sqlite,
        spec_entorg_021_unread_record_view_unavailable_postgres;
    caller_kind_must_match_the_call:
        spec_entorg_021_caller_kind_must_match_the_call_memory,
        spec_entorg_021_caller_kind_must_match_the_call_sqlite,
        spec_entorg_021_caller_kind_must_match_the_call_postgres;
    other_org_leave_forbidden:
        spec_entorg_021_other_org_leave_forbidden_memory,
        spec_entorg_021_other_org_leave_forbidden_sqlite,
        spec_entorg_021_other_org_leave_forbidden_postgres;
    other_org_join_forbidden:
        spec_entorg_021_other_org_join_forbidden_memory,
        spec_entorg_021_other_org_join_forbidden_sqlite,
        spec_entorg_021_other_org_join_forbidden_postgres;
    missing_enterprise_unknown:
        spec_entorg_021_missing_enterprise_unknown_memory,
        spec_entorg_021_missing_enterprise_unknown_sqlite,
        spec_entorg_021_missing_enterprise_unknown_postgres;
    other_org_view_forbidden:
        spec_entorg_021_other_org_view_forbidden_memory,
        spec_entorg_021_other_org_view_forbidden_sqlite,
        spec_entorg_021_other_org_view_forbidden_postgres;
}
