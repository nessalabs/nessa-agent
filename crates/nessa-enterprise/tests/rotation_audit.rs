mod common;

use common::TestClock;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_data::{PostgresTarget, SqlStore};
use nessa_deployment_core::Epoch;
use nessa_deployment_core::Initiator;
use nessa_enterprise::application::{operator_of, AuditAppended, AuthorityAudit};
use nessa_enterprise::domain::DEFAULT_MAX_AGE_MS;
use nessa_enterprise::domain::{
    AuditNumber, AuthorityAppend, AuthorityAuditEntry, AuthorityEvent, AuthorityHistory,
    AuthorityRotation, NotMade, Operator,
};
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::sql::{
    decode_authority_audit, encode_authority_audit, SqlEnterpriseStore, SCHEMA,
};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

static SEED: AtomicU64 = AtomicU64::new(0);
static OPENED: AtomicUsize = AtomicUsize::new(0);

fn random_bytes() -> [u8; DeviceKey::LENGTH] {
    let mut state = SEED
        .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::SeqCst)
        .wrapping_add(u64::from(std::process::id()))
        .wrapping_add(
            std::time::SystemTime::UNIX_EPOCH
                .elapsed()
                .map(|elapsed| elapsed.subsec_nanos().into())
                .unwrap_or(7),
        )
        | 1;
    let mut bytes = [0; DeviceKey::LENGTH];
    for byte in &mut bytes {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *byte = state.to_le_bytes()[0];
    }
    bytes
}

fn key() -> DeviceKey {
    DeviceKey::new(random_bytes())
}

fn operator() -> Operator {
    let bytes = random_bytes();
    let login = format!("op-{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2]);
    operator_of(&Initiator::operator(&login).unwrap())
}

fn number(value: u64) -> AuditNumber {
    AuditNumber::new(value).unwrap()
}

fn epoch(value: u64) -> Epoch {
    Epoch::new(value).unwrap()
}

fn rotated(
    initiator: &Operator,
    asked: AuditNumber,
    rotation: AuthorityRotation,
) -> AuthorityAppend {
    AuthorityAppend::new(
        Some(initiator.clone()),
        AuthorityEvent::KeyRotated {
            asked,
            epoch: epoch(1 + u64::from(random_bytes()[0])),
            rotation,
            before: u64::from(random_bytes()[1]),
            after: 256 + u64::from(random_bytes()[2]),
        },
    )
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Memory,
    Sqlite,
    Postgres,
}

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
                        "NESSA_POSTGRES_URL is not set; the Postgres audit store did not run"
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
                    schema: format!("authority_audit_test_{}_{n}", std::process::id()),
                }))
            }
        }
    }

    fn sql(&self, at: u64) -> SqlStore {
        match self {
            Self::Memory => panic!("the memory store has no SQL"),
            Self::Sqlite(directory) => {
                let path = directory.path().join("enterprise").join("authority.sqlite");
                nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
                SqlStore::sqlite(&path, SCHEMA, epoch(at)).unwrap()
            }
            Self::Postgres(target) => SqlStore::postgres(target, SCHEMA, epoch(at)).unwrap(),
        }
    }

    fn open(&self, clock: &Arc<TestClock>, at: u64) -> Arc<dyn AuthorityAudit> {
        match self {
            Self::Memory => Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone())),
            Self::Sqlite(_) | Self::Postgres(_) => Arc::new(SqlEnterpriseStore::new(
                self.sql(at),
                DEFAULT_MAX_AGE_MS,
                clock.clone(),
            )),
        }
    }
}

async fn appended(audit: &dyn AuthorityAudit, append: AuthorityAppend) -> AuditNumber {
    match audit.append(vec![append]).await {
        AuditAppended::Appended(numbers) if numbers.len() == 1 => numbers[0],
        other => panic!("expected an append, got {other:?}"),
    }
}

async fn ask_then_rotated(kind: Kind) {
    let Some(place) = Place::new(kind) else {
        return;
    };
    let clock = Arc::new(TestClock::default());
    let audit = place.open(&clock, 1);
    let initiator = operator();
    let rotation = AuthorityRotation {
        from: key(),
        to: key(),
    };
    clock.set(1_000 + u64::from(random_bytes()[0]));
    let asked_at = clock.unix_now();
    let asked = appended(
        &*audit,
        AuthorityAppend::asked(initiator.clone(), rotation.from),
    )
    .await;
    assert_eq!(asked, AuditNumber::FIRST);
    clock.set(asked_at + 5);
    let record = rotated(&initiator, asked, rotation);
    assert_eq!(appended(&*audit, record.clone()).await, number(2));
    let history = audit.read().await.unwrap();
    let entries = history.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].at_ms(), asked_at);
    assert_eq!(entries[0].initiator(), Some(&initiator));
    assert_eq!(entries[1].at_ms(), asked_at + 5);
    assert_eq!(entries[1].append(), &record);
    assert!(history.open_asks().is_empty());
}

trait UnixNow {
    fn unix_now(&self) -> u64;
}

impl UnixNow for TestClock {
    fn unix_now(&self) -> u64 {
        nessa_auth::application::ports::Clock::unix_milliseconds(self)
    }
}

async fn impossible_refused(kind: Kind) {
    let Some(place) = Place::new(kind) else {
        return;
    };
    let clock = Arc::new(TestClock::default());
    let audit = place.open(&clock, 1);
    let initiator = operator();
    let from = key();
    let asked = appended(&*audit, AuthorityAppend::asked(initiator.clone(), from)).await;
    let refusals = [
        rotated(&initiator, number(9), AuthorityRotation { from, to: key() }),
        rotated(
            &initiator,
            asked,
            AuthorityRotation {
                from: key(),
                to: key(),
            },
        ),
        rotated(&operator(), asked, AuthorityRotation { from, to: key() }),
        AuthorityAppend::new(
            Some(operator()),
            AuthorityEvent::RotationFound {
                asked: None,
                epoch: None,
                rotation: AuthorityRotation {
                    from: key(),
                    to: key(),
                },
            },
        ),
        AuthorityAppend::new(None, AuthorityEvent::RotationAsked { from: key() }),
        AuthorityAppend::new(
            Some(initiator.clone()),
            AuthorityEvent::KeyRotated {
                asked,
                epoch: epoch(1),
                rotation: AuthorityRotation { from, to: key() },
                before: 7,
                after: 7,
            },
        ),
    ];
    for refused in refusals {
        assert!(matches!(
            audit.append(vec![refused]).await,
            AuditAppended::Refused(_)
        ));
    }
    let settled = AuthorityAppend::new(
        Some(initiator.clone()),
        AuthorityEvent::RotationNotMade {
            asked,
            reason: NotMade::Moved,
        },
    );
    appended(&*audit, settled.clone()).await;
    assert!(matches!(
        audit.append(vec![settled]).await,
        AuditAppended::Refused(_)
    ));
    assert_eq!(audit.read().await.unwrap().entries().len(), 2);
}

async fn kept_after_reopen(kind: Kind) {
    let Some(place) = Place::new(kind) else {
        return;
    };
    let clock = Arc::new(TestClock::default());
    let initiator = operator();
    let rotation = AuthorityRotation {
        from: key(),
        to: key(),
    };
    let written = {
        let audit = place.open(&clock, 1);
        let asked = appended(
            &*audit,
            AuthorityAppend::asked(initiator.clone(), rotation.from),
        )
        .await;
        appended(&*audit, rotated(&initiator, asked, rotation)).await;
        audit.read().await.unwrap()
    };
    let reopened = place.open(&clock, 1).read().await.unwrap();
    assert_eq!(reopened, written);
}

async fn deposed_appends_nothing(kind: Kind) {
    let Some(place) = Place::new(kind) else {
        return;
    };
    let clock = Arc::new(TestClock::default());
    let old = place.open(&clock, 1);
    let initiator = operator();
    let from = key();
    let asked = appended(&*old, AuthorityAppend::asked(initiator.clone(), from)).await;
    let newer = place.open(&clock, 2);
    let rotation = AuthorityRotation { from, to: key() };
    assert_eq!(
        old.append(vec![rotated(&initiator, asked, rotation)]).await,
        AuditAppended::Deposed
    );
    assert_eq!(
        old.append(vec![AuthorityAppend::asked(operator(), key())])
            .await,
        AuditAppended::Deposed
    );
    let history = newer.read().await.unwrap();
    assert_eq!(history.entries().len(), 1);
    assert_eq!(history.open_asks().len(), 1);
}

async fn reconcile_settles_a_crashed_run(kind: Kind) {
    let Some(place) = Place::new(kind) else {
        return;
    };
    let clock = Arc::new(TestClock::default());
    let audit = place.open(&clock, 1);
    let maker = operator();
    let abandoned = operator();
    let first = key();
    let rotation = AuthorityRotation {
        from: first,
        to: key(),
    };
    let crashed = appended(&*audit, AuthorityAppend::asked(maker.clone(), first)).await;
    let orphan = AuthorityRotation {
        from: rotation.to,
        to: key(),
    };
    let stale = appended(&*audit, AuthorityAppend::asked(abandoned.clone(), key())).await;
    let plan = audit
        .read()
        .await
        .unwrap()
        .reconcile(&[rotation, orphan])
        .unwrap();
    let AuditAppended::Appended(numbers) = audit.append(plan).await else {
        panic!("the reconcile plan is appended in one write");
    };
    assert_eq!(numbers.len(), 3);
    let history = audit.read().await.unwrap();
    assert!(history.open_asks().is_empty());
    let events: Vec<_> = history.entries()[2..]
        .iter()
        .map(|entry| (entry.initiator().cloned(), entry.event().clone()))
        .collect();
    assert_eq!(
        events,
        vec![
            (
                Some(maker),
                AuthorityEvent::RotationFound {
                    asked: Some(crashed),
                    epoch: None,
                    rotation,
                },
            ),
            (
                None,
                AuthorityEvent::RotationFound {
                    asked: None,
                    epoch: None,
                    rotation: orphan,
                },
            ),
            (
                Some(abandoned),
                AuthorityEvent::RotationNotMade {
                    asked: stale,
                    reason: NotMade::Deposed,
                },
            ),
        ]
    );
    assert!(history.reconcile(&[rotation, orphan]).unwrap().is_empty());
}

macro_rules! scenario {
    ($name:ident, $case:ident, $kind:expr) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            $case($kind).await;
        }
    };
}

scenario!(
    spec_entorg_026_ask_then_rotated_memory,
    ask_then_rotated,
    Kind::Memory
);
scenario!(
    spec_entorg_026_ask_then_rotated_sqlite,
    ask_then_rotated,
    Kind::Sqlite
);
scenario!(
    spec_entorg_026_ask_then_rotated_postgres,
    ask_then_rotated,
    Kind::Postgres
);
scenario!(
    spec_entorg_026_impossible_refused_memory,
    impossible_refused,
    Kind::Memory
);
scenario!(
    spec_entorg_026_impossible_refused_sqlite,
    impossible_refused,
    Kind::Sqlite
);
scenario!(
    spec_entorg_026_impossible_refused_postgres,
    impossible_refused,
    Kind::Postgres
);
scenario!(
    spec_entorg_026_kept_after_reopen_sqlite,
    kept_after_reopen,
    Kind::Sqlite
);
scenario!(
    spec_entorg_026_kept_after_reopen_postgres,
    kept_after_reopen,
    Kind::Postgres
);
scenario!(
    spec_entorg_026_deposed_appends_nothing_sqlite,
    deposed_appends_nothing,
    Kind::Sqlite
);
scenario!(
    spec_entorg_026_deposed_appends_nothing_postgres,
    deposed_appends_nothing,
    Kind::Postgres
);
scenario!(
    spec_entorg_026_reconcile_settles_a_crashed_run_memory,
    reconcile_settles_a_crashed_run,
    Kind::Memory
);
scenario!(
    spec_entorg_026_reconcile_settles_a_crashed_run_sqlite,
    reconcile_settles_a_crashed_run,
    Kind::Sqlite
);
scenario!(
    spec_entorg_026_reconcile_settles_a_crashed_run_postgres,
    reconcile_settles_a_crashed_run,
    Kind::Postgres
);

#[test]
fn spec_entorg_026_codec_round_trip() {
    let initiator = operator();
    let rotation = AuthorityRotation {
        from: key(),
        to: key(),
    };
    let entries = [
        AuthorityAppend::asked(initiator.clone(), rotation.from),
        rotated(&initiator, number(1), rotation),
        AuthorityAppend::new(
            Some(initiator.clone()),
            AuthorityEvent::RotationNotMade {
                asked: number(3),
                reason: NotMade::Unavailable,
            },
        ),
        AuthorityAppend::new(
            None,
            AuthorityEvent::RotationFound {
                asked: None,
                epoch: Some(epoch(4)),
                rotation,
            },
        ),
    ];
    for append in entries {
        let entry = AuthorityAuditEntry::stamped(append, u64::from(random_bytes()[0]) + 1);
        let body = encode_authority_audit(&entry).unwrap();
        assert_eq!(decode_authority_audit(&body).unwrap(), entry);
    }
    assert!(decode_authority_audit(
        br#"{"atMs":1,"initiator":"nobody","event":{"kind":"rotationAsked","from":"AA"}}"#
    )
    .is_err());
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Ask(usize, usize),
    Rotated(usize, usize, usize),
    NotMade(usize, usize),
    Found(Option<usize>, usize, usize),
}

struct Pool {
    keys: Vec<DeviceKey>,
    operators: Vec<Operator>,
}

impl Pool {
    fn fresh() -> Self {
        Self {
            keys: (0..3).map(|_| key()).collect(),
            operators: (0..2).map(|_| operator()).collect(),
        }
    }

    fn rotation(&self, from: usize) -> AuthorityRotation {
        AuthorityRotation {
            from: self.keys[from],
            to: self.keys[(from + 1) % self.keys.len()],
        }
    }

    fn append(&self, step: Step) -> AuthorityAppend {
        let ask = |at: usize| number(u64::try_from(at).unwrap() + 1);
        match step {
            Step::Ask(who, from) => {
                AuthorityAppend::asked(self.operators[who].clone(), self.keys[from])
            }
            Step::Rotated(who, at, from) => {
                rotated(&self.operators[who], ask(at), self.rotation(from))
            }
            Step::NotMade(who, at) => AuthorityAppend::new(
                Some(self.operators[who].clone()),
                AuthorityEvent::RotationNotMade {
                    asked: ask(at),
                    reason: NotMade::Deposed,
                },
            ),
            Step::Found(at, who, from) => AuthorityAppend::new(
                at.map(|_| self.operators[who].clone()),
                AuthorityEvent::RotationFound {
                    asked: at.map(ask),
                    epoch: None,
                    rotation: self.rotation(from),
                },
            ),
        }
    }
}

fn steps(len: usize) -> Vec<Step> {
    let mut all = Vec::new();
    for who in 0..2 {
        for from in 0..2 {
            all.push(Step::Ask(who, from));
            all.push(Step::Found(None, who, from));
            for at in 0..len {
                all.push(Step::Rotated(who, at, from));
                all.push(Step::Found(Some(at), who, from));
            }
        }
        for at in 0..len {
            all.push(Step::NotMade(who, at));
        }
    }
    all
}

fn oracle(pool: &Pool, held: &[Step], next: Step) -> bool {
    let asks: Vec<Option<(usize, usize)>> = held
        .iter()
        .map(|step| match step {
            Step::Ask(who, from) => Some((*who, *from)),
            _ => None,
        })
        .collect();
    let settled = |at: usize| {
        held.iter().any(|step| {
            matches!(step, Step::Rotated(_, a, _) | Step::NotMade(_, a) | Step::Found(Some(a), _, _) if *a == at)
        })
    };
    let audited_from = |from: usize| {
        held.iter()
            .any(|step| matches!(step, Step::Rotated(_, _, f) | Step::Found(_, _, f) if *f == from))
    };
    let open = |at: usize| asks.get(at).copied().flatten().filter(|_| !settled(at));
    let _ = pool;
    match next {
        Step::Ask(..) => true,
        Step::Found(None, _, from) => !audited_from(from),
        Step::NotMade(who, at) => open(at).is_some_and(|(asker, _)| asker == who),
        Step::Rotated(who, at, from) | Step::Found(Some(at), who, from) => {
            !audited_from(from)
                && open(at).is_some_and(|(asker, asked_from)| asker == who && asked_from == from)
        }
    }
}

fn walk(
    pool: &Pool,
    held: &mut Vec<Step>,
    history: &AuthorityHistory,
    depth: usize,
    seen: &mut usize,
) {
    if depth == 0 {
        return;
    }
    for step in steps(held.len()) {
        let append = pool.append(step);
        let expected = oracle(pool, held, step);
        let mut next = history.clone();
        let admitted = next.append(AuthorityAuditEntry::stamped(append, 1)).is_ok();
        assert_eq!(admitted, expected, "{held:?} then {step:?}");
        *seen += 1;
        if admitted {
            held.push(step);
            check_reconcile(pool, &next);
            walk(pool, held, &next, depth - 1, seen);
            held.pop();
        }
    }
}

fn check_reconcile(pool: &Pool, history: &AuthorityHistory) {
    for kept in [
        vec![],
        vec![pool.rotation(0)],
        vec![pool.rotation(0), pool.rotation(1)],
    ] {
        let mut after = history.clone();
        let opened: Vec<_> = history.open_asks();
        for append in history.reconcile(&kept).unwrap() {
            after
                .append(AuthorityAuditEntry::stamped(append, 2))
                .expect("a reconcile plan is a possible history");
        }
        assert!(after.open_asks().is_empty());
        assert!(after.reconcile(&kept).unwrap().is_empty());
        for entry in &after.entries()[history.entries().len()..] {
            if let AuthorityEvent::RotationFound {
                asked: Some(asked), ..
            } = entry.event()
            {
                let ask = opened.iter().find(|ask| ask.number == *asked).unwrap();
                assert_eq!(entry.initiator(), Some(&ask.initiator));
            }
        }
        for rotation in &kept {
            assert!(after.entries().iter().any(|entry| matches!(
                entry.event(),
                AuthorityEvent::KeyRotated { rotation: r, .. } | AuthorityEvent::RotationFound { rotation: r, .. }
                    if r == rotation
            )));
        }
    }
}

#[test]
fn prop_entorg_026_append_admits_exactly_possible_histories() {
    for _ in 0..3 {
        let pool = Pool::fresh();
        let mut seen = 0;
        walk(
            &pool,
            &mut Vec::new(),
            &AuthorityHistory::default(),
            3,
            &mut seen,
        );
        assert!(seen > 1_000);
    }
}

struct UnavailableAudit;

#[async_trait::async_trait]
impl AuthorityAudit for UnavailableAudit {
    async fn append(&self, _appends: Vec<AuthorityAppend>) -> AuditAppended {
        AuditAppended::Unavailable
    }

    async fn read(&self) -> nessa_enterprise::application::StoreRead<AuthorityHistory> {
        Ok(AuthorityHistory::default())
    }
}

struct CrashAfterAskAudit {
    inner: Arc<dyn AuthorityAudit>,
    fail_on_second_append: std::sync::atomic::AtomicBool,
    appends: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl AuthorityAudit for CrashAfterAskAudit {
    async fn append(&self, appends: Vec<AuthorityAppend>) -> AuditAppended {
        let count = self
            .appends
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if count >= 1
            && self
                .fail_on_second_append
                .load(std::sync::atomic::Ordering::SeqCst)
        {
            return AuditAppended::Unavailable;
        }
        self.inner.append(appends).await
    }

    async fn read(&self) -> nessa_enterprise::application::StoreRead<AuthorityHistory> {
        self.inner.read().await
    }
}

struct StubRotator {
    current: DeviceKey,
    kept: Vec<AuthorityRotation>,
    result: nessa_enterprise::application::RotateAttempt,
}

#[async_trait::async_trait]
impl nessa_enterprise::application::KeyRotator for StubRotator {
    async fn snapshot(
        &self,
    ) -> Result<(DeviceKey, Vec<AuthorityRotation>), nessa_enterprise::application::RotateAttempt>
    {
        Ok((self.current, self.kept.clone()))
    }

    async fn rotate(&self, _from: &DeviceKey) -> nessa_enterprise::application::RotateAttempt {
        self.result
    }
}

#[tokio::test]
async fn spec_entorg_026_rotation_recorded_with_initiator() {
    let clock = Arc::new(TestClock::default());
    clock.set(1_700_000_000_000);
    let audit = MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock);
    let signer = Arc::new(
        nessa_enterprise::infrastructure::signer::AuthoritySigner::ephemeral("org-rot").unwrap(),
    );
    let before_key = signer.key().unwrap();
    let initiator = operator();

    let outcome = nessa_enterprise::application::rotate_key_audited(
        &audit,
        initiator.clone(),
        &signer.rotator(Epoch::FIRST),
    )
    .await
    .unwrap();

    let (asked, settled, evidence) = match outcome {
        nessa_enterprise::application::RotationOutcome::Rotated {
            asked,
            settled,
            evidence,
        } => (asked, settled, evidence),
        other => panic!("expected Rotated, got {other:?}"),
    };
    assert_eq!(asked, number(1));
    assert_eq!(settled, number(2));
    assert_eq!(evidence.rotation.from, before_key);
    assert_eq!(evidence.rotation.to, signer.key().unwrap());
    assert!(evidence.after > evidence.before);

    let history = audit.read().await.unwrap();
    assert_eq!(history.entries().len(), 2);
    assert_eq!(history.entries()[0].initiator(), Some(&initiator));
    assert_eq!(history.entries()[1].initiator(), Some(&initiator));
    assert!(matches!(
        history.entries()[1].event(),
        AuthorityEvent::KeyRotated {
            asked: a,
            rotation,
            before,
            after,
            ..
        } if *a == asked
            && *rotation == evidence.rotation
            && *before == evidence.before
            && *after == evidence.after
    ));
}

#[tokio::test]
async fn spec_entorg_026_audit_down_rotates_nothing() {
    let signer = Arc::new(
        nessa_enterprise::infrastructure::signer::AuthoritySigner::ephemeral("org-down").unwrap(),
    );
    let before_key = signer.key().unwrap();
    let audit = UnavailableAudit;

    let err = nessa_enterprise::application::rotate_key_audited(
        &audit,
        operator(),
        &signer.rotator(Epoch::FIRST),
    )
    .await
    .unwrap_err();
    assert_eq!(
        err,
        nessa_enterprise::application::RotationAuditError::AuditUnavailable
    );
    assert_eq!(signer.key().unwrap(), before_key);
    assert!(signer.kept_rotations().unwrap().is_empty());
}

#[tokio::test]
async fn spec_entorg_026_moved_keyring_recorded_not_made() {
    let clock = Arc::new(TestClock::default());
    clock.set(1_700_000_000_000);
    let audit = MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock);
    let initiator = operator();
    let rotator = StubRotator {
        current: key(),
        kept: Vec::new(),
        result: nessa_enterprise::application::RotateAttempt::Moved,
    };

    let outcome =
        nessa_enterprise::application::rotate_key_audited(&audit, initiator.clone(), &rotator)
            .await
            .unwrap();
    assert_eq!(
        outcome,
        nessa_enterprise::application::RotationOutcome::Moved {
            asked: number(1),
            settled: number(2),
        }
    );

    let history = audit.read().await.unwrap();
    assert_eq!(history.entries().len(), 2);
    assert_eq!(
        history.entries()[1].event(),
        &AuthorityEvent::RotationNotMade {
            asked: number(1),
            reason: NotMade::Moved,
        }
    );
    assert_eq!(history.entries()[1].initiator(), Some(&initiator));
}

#[tokio::test]
async fn spec_entorg_026_deposed_after_ask_appends_nothing() {
    let dir = tempfile::TempDir::new().unwrap();
    let db_dir = dir.path().join("db");
    nessa_local_storage::create_directory(&db_dir).unwrap();
    let db_path = db_dir.join("enterprise.db");
    let clock = Arc::new(TestClock::default());
    clock.set(1_700_000_000_000);

    let sql1 = SqlStore::sqlite(&db_path, SCHEMA, epoch(1)).unwrap();
    let store1 = SqlEnterpriseStore::new(sql1, DEFAULT_MAX_AGE_MS, clock.clone());
    let initiator = operator();

    struct DeposingRotator {
        current: DeviceKey,
        db_path: std::path::PathBuf,
    }
    #[async_trait::async_trait]
    impl nessa_enterprise::application::KeyRotator for DeposingRotator {
        async fn snapshot(
            &self,
        ) -> Result<(DeviceKey, Vec<AuthorityRotation>), nessa_enterprise::application::RotateAttempt>
        {
            Ok((self.current, Vec::new()))
        }
        async fn rotate(&self, _from: &DeviceKey) -> nessa_enterprise::application::RotateAttempt {
            let _ = SqlStore::sqlite(&self.db_path, SCHEMA, epoch(2)).unwrap();
            nessa_enterprise::application::RotateAttempt::Deposed
        }
    }

    let rotator = DeposingRotator {
        current: key(),
        db_path: db_path.clone(),
    };
    let err =
        nessa_enterprise::application::rotate_key_audited(&store1, initiator.clone(), &rotator)
            .await
            .unwrap_err();
    assert_eq!(
        err,
        nessa_enterprise::application::RotationAuditError::Deposed
    );

    let sql2 = SqlStore::sqlite(&db_path, SCHEMA, epoch(2)).unwrap();
    let store2 = SqlEnterpriseStore::new(sql2, DEFAULT_MAX_AGE_MS, clock);
    let history_before = store2.read().await.unwrap();
    assert_eq!(history_before.entries().len(), 1);
    assert!(matches!(
        history_before.entries()[0].event(),
        AuthorityEvent::RotationAsked { .. }
    ));

    let settled = nessa_enterprise::application::reconcile_rotation_audit(&store2, &[])
        .await
        .unwrap();
    assert_eq!(settled, vec![number(2)]);
    let history_after = store2.read().await.unwrap();
    assert_eq!(
        history_after.entries()[1].event(),
        &AuthorityEvent::RotationNotMade {
            asked: number(1),
            reason: NotMade::Deposed,
        }
    );
    assert_eq!(history_after.entries()[1].initiator(), Some(&initiator));
}

#[tokio::test]
async fn spec_entorg_026_crash_after_rotate_reconciled() {
    let clock = Arc::new(TestClock::default());
    clock.set(1_700_000_000_000);
    let backing = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let crash_audit = CrashAfterAskAudit {
        inner: backing.clone(),
        fail_on_second_append: std::sync::atomic::AtomicBool::new(true),
        appends: std::sync::atomic::AtomicUsize::new(0),
    };
    let signer = Arc::new(
        nessa_enterprise::infrastructure::signer::AuthoritySigner::ephemeral("org-crash").unwrap(),
    );
    let before_key = signer.key().unwrap();
    let initiator = operator();

    let err = nessa_enterprise::application::rotate_key_audited(
        &crash_audit,
        initiator.clone(),
        &signer.rotator(Epoch::FIRST),
    )
    .await
    .unwrap_err();
    assert_eq!(
        err,
        nessa_enterprise::application::RotationAuditError::AuditUnavailable
    );
    let after_key = signer.key().unwrap();
    assert_ne!(before_key, after_key);

    let kept = signer.kept_rotations().unwrap();
    assert_eq!(kept.len(), 1);
    let settled = nessa_enterprise::application::reconcile_rotation_audit(backing.as_ref(), &kept)
        .await
        .unwrap();
    assert_eq!(settled, vec![number(2)]);

    let history = backing.read().await.unwrap();
    assert_eq!(history.entries().len(), 2);
    assert_eq!(history.entries()[1].initiator(), Some(&initiator));
    assert_eq!(
        history.entries()[1].event(),
        &AuthorityEvent::RotationFound {
            asked: Some(number(1)),
            epoch: None,
            rotation: AuthorityRotation {
                from: before_key,
                to: after_key,
            },
        }
    );
}

#[test]
fn spec_entorg_026_restored_history_checked() {
    let initiator = operator();
    let rotation = AuthorityRotation {
        from: key(),
        to: key(),
    };
    let missing_ask = vec![AuthorityAuditEntry::stamped(
        rotated(&initiator, number(1), rotation),
        1,
    )];
    assert!(AuthorityHistory::restored(missing_ask).is_err());

    let double_settled = vec![
        AuthorityAuditEntry::stamped(AuthorityAppend::asked(initiator.clone(), rotation.from), 1),
        AuthorityAuditEntry::stamped(rotated(&initiator, number(1), rotation), 2),
        AuthorityAuditEntry::stamped(
            AuthorityAppend::new(
                Some(initiator),
                AuthorityEvent::RotationNotMade {
                    asked: number(1),
                    reason: NotMade::Deposed,
                },
            ),
            3,
        ),
    ];
    assert!(AuthorityHistory::restored(double_settled).is_err());
}
