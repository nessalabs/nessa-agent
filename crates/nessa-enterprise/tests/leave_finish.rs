mod common;

use common::*;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use nessa_data::SqlStore;
use nessa_deployment::Epoch;
use nessa_enterprise::application::{
    AdminChange, Answer, Authority, AuthorityCalls, Call, Caller, EnterpriseIdSource,
    EnterpriseSigner, EnterpriseStore, LeaveFinisher, SignedView, SignerFault, StoreAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AuditCause, AuditOutcome, Change, EnterpriseId, EnterpriseView, InviteId,
    JoiningPeople, Milliseconds, OrgName, OrgState, PersonId, Refusal, Revision,
    DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::sql::{SqlEnterpriseStore, SCHEMA};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;

const BASE_MS: u64 = 1_700_000_000_000;

struct PausedClock {
    now_ms: AtomicU64,
}

impl PausedClock {
    fn new(start_ms: u64) -> Arc<Self> {
        Arc::new(Self {
            now_ms: AtomicU64::new(start_ms),
        })
    }

    async fn advance_ms(&self, delta_ms: u64) {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
        tokio::time::advance(Duration::from_millis(delta_ms)).await;
        tokio::task::yield_now().await;
    }

    fn get(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

impl Clock for PausedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

struct SeqIds(AtomicU64);

impl SeqIds {
    fn new() -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(1)))
    }
}

impl EnterpriseIdSource for SeqIds {
    fn enterprise_id(&self) -> EnterpriseId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        EnterpriseId::new(format!("ent-seq-{n}")).unwrap()
    }

    fn person_id(&self) -> PersonId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        let mut bytes = [0u8; 17];
        bytes[..8].copy_from_slice(&n.to_be_bytes());
        PersonId::from_random(bytes)
    }

    fn invite_id(&self) -> InviteId {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        InviteId::new(format!("inv-seq-{n}")).unwrap()
    }
}

struct NoopSigner;

#[async_trait::async_trait]
impl EnterpriseSigner for NoopSigner {
    async fn current_key(&self) -> Result<nessa_auth::domain::pairing::DeviceKey, SignerFault> {
        Ok(key(9))
    }

    async fn sign(&self, _view: EnterpriseView) -> Result<SignedView, SignerFault> {
        Err(SignerFault::Unavailable)
    }
}

fn open_sqlite_store(
    dir: &Path,
    epoch_num: u64,
    max_age_ms: u64,
    clock: Arc<dyn Clock>,
) -> Arc<SqlEnterpriseStore> {
    let db_dir = dir.join("db");
    nessa_local_storage::create_directory(&db_dir).unwrap();
    let sql = SqlStore::sqlite(
        &db_dir.join("enterprise.db"),
        SCHEMA,
        Epoch::new(epoch_num).unwrap(),
    )
    .unwrap();
    Arc::new(SqlEnterpriseStore::new(sql, max_age_ms, clock))
}

async fn seed_joined_org(
    store: &Arc<dyn EnterpriseStore>,
    policy: &Arc<CedarEnterprisePolicy>,
    ids: &Arc<SeqIds>,
    enterprise_id: &EnterpriseId,
    org_id: &OrganizationId,
    now_ms: u64,
) -> (PersonId, Revision) {
    let authority = Authority::new(store.clone(), policy.clone(), ids.clone());
    let admin = person(1);
    let ent_record = served(enterprise_id.as_str(), admin.clone(), "founder-sub");
    assert!(matches!(
        store.found(ent_record, &Actor::Person(admin.clone())).await,
        StoreAnswer::Committed(_)
    ));

    let invite_id = invite("inv-join-1");
    let rev = match authority
        .apply(
            enterprise_id,
            Revision::new(1).unwrap(),
            &Actor::Person(admin.clone()),
            &Change::Invite {
                invite: invite_id.clone(),
                organization_name: OrgName::new("Org Alpha").unwrap(),
                expires_at_ms: Milliseconds::new(now_ms + 3_600_000).unwrap(),
            },
        )
        .await
    {
        StoreAnswer::Committed(rev) => rev,
        other => panic!("invite failed: {other:?}"),
    };

    let of_one_id = ids.enterprise_id();
    let of_one_record = of_one(of_one_id.as_str(), org_id, 1);
    assert!(matches!(
        store
            .found(of_one_record, &Actor::Organization(org_id.clone()))
            .await,
        StoreAnswer::Committed(_)
    ));

    let acceptance = Acceptance {
        invite: invite_id,
        enterprise: enterprise_id.clone(),
        organization: org_id.clone(),
        current_enterprise: of_one_id,
        keys: keys(1),
        origin: None,
        people: JoiningPeople::new(Vec::new()).unwrap(),
    };
    let rev = match authority
        .apply(
            enterprise_id,
            rev,
            &Actor::Organization(org_id.clone()),
            &Change::Join { acceptance },
        )
        .await
    {
        StoreAnswer::Committed(rev) => rev,
        other => panic!("join failed: {other:?}"),
    };
    (admin, rev)
}

async fn yield_many() {
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(2));
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_finisher_finishes_at_due() {
    let clock = PausedClock::new(BASE_MS);
    let memory = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let store: Arc<dyn EnterpriseStore> = memory.clone();
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let signer = Arc::new(NoopSigner);
    let enterprise_id = enterprise("ent-1");
    let org_id = org("org-1");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy.clone(), ids.clone()));
    let (finisher, wake) = LeaveFinisher::new(authority, store.clone(), ids.clone(), clock.clone());
    let calls = AuthorityCalls::in_process(store.clone(), memory, policy, ids, signer)
        .with_leave_wake(wake);

    let handle = tokio::spawn(finisher.run());
    yield_many().await;

    let answer = calls
        .answer(
            &Caller::Organization(org_id.clone()),
            Call::Leave {
                organization: org_id.clone(),
            },
            clock.get(),
        )
        .await;
    assert!(matches!(answer, Answer::Committed(_)));
    yield_many().await;

    let record = store.read(&enterprise_id).await.unwrap().unwrap();
    let due_ms = record
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();
    assert_eq!(record.org_state(&org_id), Some(OrgState::Leaving));

    clock.advance_ms(due_ms - clock.get()).await;
    yield_many().await;
    assert_eq!(
        store
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Leaving)
    );

    clock.advance_ms(1).await;
    yield_many().await;

    let finished = store.read(&enterprise_id).await.unwrap().unwrap();
    assert_eq!(finished.org_state(&org_id), Some(OrgState::Left));
    let new_holder = store.holder_of(&org_id).await.unwrap().unwrap();
    assert_ne!(new_holder, enterprise_id);

    let audit = store.audit(&enterprise_id).await.unwrap();
    assert!(audit.iter().any(|entry| {
        *entry.actor() == Actor::Authority
            && matches!(
                entry.cause(),
                AuditCause::Request { change, .. }
                    if matches!(change.as_ref(), Change::FinishLeave { organization, .. } if organization == &org_id)
            )
            && matches!(entry.outcome(), AuditOutcome::Committed { .. })
    }));

    handle.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_finisher_survives_restart() {
    let dir = TempDir::new().unwrap();
    let clock = PausedClock::new(BASE_MS);
    let sql = open_sqlite_store(dir.path(), 1, DEFAULT_MAX_AGE_MS, clock.clone());
    let store: Arc<dyn EnterpriseStore> = sql.clone();
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-restart");
    let org_id = org("org-restart");

    let (admin, rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy.clone(), ids.clone()));
    let (finisher1, wake1) =
        LeaveFinisher::new(authority, store.clone(), ids.clone(), clock.clone());
    let calls = AuthorityCalls::in_process(
        store.clone(),
        sql,
        policy.clone(),
        ids.clone(),
        Arc::new(NoopSigner),
    )
    .with_leave_wake(wake1);
    let h1 = tokio::spawn(finisher1.run());
    yield_many().await;

    let answer = calls
        .answer(
            &Caller::Admin {
                person: admin,
                via: org_id.clone(),
                enterprise: enterprise_id.clone(),
            },
            Call::Admin {
                session: "s".to_owned(),
                expected: rev,
                change: AdminChange::RemoveOrg {
                    organization: org_id.clone(),
                },
            },
            clock.get(),
        )
        .await;
    assert!(matches!(answer, Answer::Committed(_)));
    yield_many().await;

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    h1.abort();
    drop(calls);

    let sql2 = open_sqlite_store(dir.path(), 1, DEFAULT_MAX_AGE_MS, clock.clone());
    let store2: Arc<dyn EnterpriseStore> = sql2;
    let authority2 = Arc::new(Authority::new(store2.clone(), policy, ids.clone()));
    let (finisher2, _wake2) = LeaveFinisher::new(authority2, store2.clone(), ids, clock.clone());
    let h2 = tokio::spawn(finisher2.run());
    yield_many().await;

    clock.advance_ms(due_ms - clock.get() + 1).await;
    yield_many().await;

    assert_eq!(
        store2
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    assert_ne!(
        store2.holder_of(&org_id).await.unwrap().unwrap(),
        enterprise_id
    );
    h2.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_finisher_after_leader_change() {
    let dir = TempDir::new().unwrap();
    let clock = PausedClock::new(BASE_MS);
    let replica1 = open_sqlite_store(dir.path(), 1, DEFAULT_MAX_AGE_MS, clock.clone());
    let store1: Arc<dyn EnterpriseStore> = replica1;
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-leader");
    let org_id = org("org-leader");

    let (_admin, _rev) =
        seed_joined_org(&store1, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority1 = Authority::new(store1.clone(), policy.clone(), ids.clone());
    assert!(matches!(
        authority1
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let due_ms = store1
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    let replica2 = open_sqlite_store(dir.path(), 2, DEFAULT_MAX_AGE_MS / 2, clock.clone());
    let store2: Arc<dyn EnterpriseStore> = replica2;
    let authority2 = Arc::new(Authority::new(store2.clone(), policy, ids.clone()));
    let (finisher2, _wake2) = LeaveFinisher::new(authority2, store2.clone(), ids, clock.clone());
    let h2 = tokio::spawn(finisher2.run());
    yield_many().await;

    clock.advance_ms(DEFAULT_MAX_AGE_MS / 2 + 1).await;
    yield_many().await;
    assert_eq!(
        store2
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Leaving)
    );

    clock.advance_ms(due_ms - clock.get() + 1).await;
    yield_many().await;
    assert_eq!(
        store2
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    h2.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_deposed_finisher_commits_nothing() {
    let dir = TempDir::new().unwrap();
    let clock = PausedClock::new(BASE_MS);
    let replica1 = open_sqlite_store(dir.path(), 1, DEFAULT_MAX_AGE_MS, clock.clone());
    let store1: Arc<dyn EnterpriseStore> = replica1;
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-deposed");
    let org_id = org("org-deposed");

    let (_admin, _rev) =
        seed_joined_org(&store1, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority1 = Arc::new(Authority::new(store1.clone(), policy, ids.clone()));
    assert!(matches!(
        authority1
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let record_before = store1.read(&enterprise_id).await.unwrap().unwrap();
    let due_ms = record_before
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();
    let rev_before = record_before.revision();
    let audit_before = store1.audit(&enterprise_id).await.unwrap().len();

    let (finisher1, _wake1) = LeaveFinisher::new(authority1, store1.clone(), ids, clock.clone());
    let h1 = tokio::spawn(finisher1.run());
    yield_many().await;

    let replica2 = open_sqlite_store(dir.path(), 2, DEFAULT_MAX_AGE_MS, clock.clone());

    clock.advance_ms(due_ms - clock.get() + 1_000).await;
    yield_many().await;

    let record_after = replica2.read(&enterprise_id).await.unwrap().unwrap();
    assert_eq!(record_after.org_state(&org_id), Some(OrgState::Leaving));
    assert_eq!(record_after.revision(), rev_before);
    assert_eq!(
        replica2.audit(&enterprise_id).await.unwrap().len(),
        audit_before
    );
    h1.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_finished_elsewhere_dropped() {
    let clock = PausedClock::new(BASE_MS);
    let store: Arc<dyn EnterpriseStore> =
        Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-elsewhere");
    let org_id = org("org-elsewhere");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    assert!(matches!(
        authority
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    let (finisher, wake) =
        LeaveFinisher::new(authority.clone(), store.clone(), ids.clone(), clock.clone());
    let handle = tokio::spawn(finisher.run());
    yield_many().await;
    drop(wake);

    clock.advance_ms(due_ms - clock.get()).await;
    yield_many().await;

    clock.now_ms.fetch_add(1, Ordering::SeqCst);
    let external_of_one = ids.enterprise_id();
    assert!(matches!(
        authority
            .apply_current(
                &enterprise_id,
                &Actor::Authority,
                &Change::FinishLeave {
                    organization: org_id.clone(),
                    next_of_one: external_of_one.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    tokio::time::advance(Duration::from_millis(1)).await;
    yield_many().await;

    assert!(handle.await.is_ok());
    assert_eq!(
        store.holder_of(&org_id).await.unwrap(),
        Some(external_of_one)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_020_finisher_never_audits_not_due() {
    let clock = PausedClock::new(BASE_MS);
    let store: Arc<dyn EnterpriseStore> =
        Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-no-not-due");
    let org_id = org("org-no-not-due");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    assert!(matches!(
        authority
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    let (finisher, wake) = LeaveFinisher::new(authority, store.clone(), ids, clock.clone());
    let handle = tokio::spawn(finisher.run());
    yield_many().await;

    for step in 0..10u64 {
        wake.arm(enterprise_id.clone(), org_id.clone());
        yield_many().await;
        if step < 9 {
            let remaining = due_ms.saturating_sub(clock.get());
            let jump = remaining / (10 - step);
            if jump > 0 {
                clock.advance_ms(jump).await;
                yield_many().await;
            }
        }
    }

    let remaining = due_ms.saturating_sub(clock.get());
    if remaining > 0 {
        clock.advance_ms(remaining).await;
        yield_many().await;
    }
    wake.arm(enterprise_id.clone(), org_id.clone());
    yield_many().await;

    let audit_before_due = store.audit(&enterprise_id).await.unwrap();
    assert!(!audit_before_due
        .iter()
        .any(|entry| { matches!(entry.outcome(), AuditOutcome::Refused(Refusal::LeaveNotDue)) }));

    clock.advance_ms(1).await;
    yield_many().await;

    assert_eq!(
        store
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    let audit_after = store.audit(&enterprise_id).await.unwrap();
    assert!(!audit_after
        .iter()
        .any(|entry| { matches!(entry.outcome(), AuditOutcome::Refused(Refusal::LeaveNotDue)) }));

    handle.abort();
}

#[tokio::test(start_paused = true)]
async fn finisher_backs_off_on_store_clock_skew_and_recovers() {
    let store_clock = PausedClock::new(BASE_MS);
    let finisher_clock = PausedClock::new(BASE_MS);
    let store: Arc<dyn EnterpriseStore> = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        store_clock.clone(),
    ));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-skew");
    let org_id = org("org-skew");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    assert!(matches!(
        authority
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    let (finisher, _wake) =
        LeaveFinisher::new(authority, store.clone(), ids, finisher_clock.clone());
    let handle = tokio::spawn(finisher.run());
    yield_many().await;

    let delta = due_ms - BASE_MS + 1;
    finisher_clock.advance_ms(delta).await;
    yield_many().await;

    let not_due_count = store
        .audit(&enterprise_id)
        .await
        .unwrap()
        .iter()
        .filter(|entry| matches!(entry.outcome(), AuditOutcome::Refused(Refusal::LeaveNotDue)))
        .count();
    assert_eq!(not_due_count, 1);

    store_clock.now_ms.store(due_ms + 100, Ordering::SeqCst);
    finisher_clock.advance_ms(100).await;
    yield_many().await;

    assert_eq!(
        store
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    handle.abort();
}

#[tokio::test(start_paused = true)]
async fn finisher_reconciles_committed_but_unacknowledged_leave() {
    struct UnacknowledgedLeaveStore {
        inner: Arc<MemoryAuthority>,
    }

    #[async_trait::async_trait]
    impl EnterpriseStore for UnacknowledgedLeaveStore {
        async fn found(
            &self,
            record: nessa_enterprise::domain::EnterpriseRecord,
            actor: &Actor,
        ) -> StoreAnswer {
            self.inner.found(record, actor).await
        }
        async fn read(
            &self,
            enterprise: &EnterpriseId,
        ) -> nessa_enterprise::application::StoreRead<
            Option<nessa_enterprise::domain::EnterpriseRecord>,
        > {
            self.inner.read(enterprise).await
        }
        async fn holder_of(
            &self,
            organization: &OrganizationId,
        ) -> nessa_enterprise::application::StoreRead<Option<EnterpriseId>> {
            self.inner.holder_of(organization).await
        }
        async fn apply(
            &self,
            enterprise: &EnterpriseId,
            expected: Revision,
            change: &Change,
            facts: nessa_enterprise::application::StoreFacts<'_>,
        ) -> StoreAnswer {
            let answer = self.inner.apply(enterprise, expected, change, facts).await;
            if matches!(change, Change::Leave { .. }) && matches!(answer, StoreAnswer::Committed(_))
            {
                return StoreAnswer::Unavailable;
            }
            answer
        }
        async fn audit(
            &self,
            enterprise: &EnterpriseId,
        ) -> nessa_enterprise::application::StoreRead<Vec<nessa_enterprise::domain::AuditEntry>>
        {
            self.inner.audit(enterprise).await
        }
        async fn record_at(
            &self,
            enterprise: &EnterpriseId,
            revision: Revision,
        ) -> nessa_enterprise::application::StoreRead<
            Option<nessa_enterprise::domain::EnterpriseRecord>,
        > {
            self.inner.record_at(enterprise, revision).await
        }
        async fn leaving(
            &self,
        ) -> nessa_enterprise::application::StoreRead<
            Vec<(EnterpriseId, OrganizationId, Milliseconds)>,
        > {
            self.inner.leaving().await
        }
    }

    let clock = PausedClock::new(BASE_MS);
    let inner = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let store: Arc<dyn EnterpriseStore> = Arc::new(UnacknowledgedLeaveStore {
        inner: inner.clone(),
    });
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-unack");
    let org_id = org("org-unack");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy.clone(), ids.clone()));
    let (finisher, wake) = LeaveFinisher::new(authority, store.clone(), ids.clone(), clock.clone());
    let calls = AuthorityCalls::in_process(store.clone(), inner, policy, ids, Arc::new(NoopSigner))
        .with_leave_wake(wake);

    let handle = tokio::spawn(finisher.run());
    yield_many().await;

    let answer = calls
        .answer(
            &Caller::Organization(org_id.clone()),
            Call::Leave {
                organization: org_id.clone(),
            },
            clock.get(),
        )
        .await;
    assert!(matches!(answer, Answer::Error { .. }));
    yield_many().await;

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    clock.advance_ms(due_ms - clock.get() + 1).await;
    yield_many().await;

    assert_eq!(
        store
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    handle.abort();
}

#[tokio::test(start_paused = true)]
async fn finisher_rediscovers_leave_committed_after_caller_cancellation() {
    let clock = PausedClock::new(BASE_MS);
    let store: Arc<dyn EnterpriseStore> =
        Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
    let ids = SeqIds::new();
    let enterprise_id = enterprise("ent-cancelled");
    let org_id = org("org-cancelled");

    let (_admin, _rev) =
        seed_joined_org(&store, &policy, &ids, &enterprise_id, &org_id, BASE_MS).await;

    let authority = Arc::new(Authority::new(store.clone(), policy, ids.clone()));
    let (finisher, _wake) =
        LeaveFinisher::new(authority.clone(), store.clone(), ids, clock.clone());
    let handle = tokio::spawn(finisher.run());
    yield_many().await;

    assert!(matches!(
        authority
            .apply_current(
                &enterprise_id,
                &Actor::Organization(org_id.clone()),
                &Change::Leave {
                    organization: org_id.clone(),
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));

    let due_ms = store
        .read(&enterprise_id)
        .await
        .unwrap()
        .unwrap()
        .org(&org_id)
        .unwrap()
        .leave_due_at_ms()
        .unwrap()
        .get();

    clock.advance_ms(due_ms - clock.get() + 31_000).await;
    yield_many().await;

    assert_eq!(
        store
            .read(&enterprise_id)
            .await
            .unwrap()
            .unwrap()
            .org_state(&org_id),
        Some(OrgState::Left)
    );
    handle.abort();
}
