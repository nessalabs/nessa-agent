use std::sync::Arc;

use nessa_agent_launch::protocol::{OriginKind, Payer, PayerKind, TurnAccounts};
use nessa_agent_launch::spec::EgressProvider;
use nessa_deployment_core::{Epoch, StoreIncarnation};

use crate::application::{
    AdmitRequest, Attribution, CostLimitStore, DayRecord, DayRecorded, EgressStore,
    EgressStoreError, Held, LimitApplied, PayerDays, ProviderDays, RowEnd, RowQuery,
    TurnRevocations, UsageGrouping, UsageQuery, UsageTotal, UsageWindow,
};
use crate::domain::{
    set_fingerprint, Admission, BudgetScope, CostLimit, CostLimitChange, CostMicros, LedgerOutcome,
    LedgerRow, LimitActor, LimitPeriod, PriorCostLimit, RequestId, RunRef, TokenUsage, UtcDay,
    MAX_COST_LIMITS,
};

pub struct LedgerUnderTest {
    pub store: Arc<dyn EgressStore>,
    pub revocations: Arc<dyn TurnRevocations>,
    pub limits: Arc<dyn CostLimitStore>,
    pub usage: Arc<dyn UsageQuery>,
    pub days: Arc<dyn ProviderDays>,
    pub set_clock: Arc<dyn Fn(Option<u64>) + Send + Sync>,
    pub restarted: Arc<dyn Fn() -> Arc<dyn EgressStore> + Send + Sync>,
}

const ORG: &str = "org_acme";
const DAY: u64 = 86_400_000;
const HOUR: u64 = 3_600_000;
const NOW: u64 = 1_764_979_200_000 + 3_600_000;

pub fn incarnation(byte: u8) -> StoreIncarnation {
    StoreIncarnation::from_bytes([byte; 16])
}

pub fn run(store: u8, turn: &str, epoch: u64) -> RunRef {
    RunRef {
        store: incarnation(store),
        conversation: "conv_1".into(),
        turn: turn.into(),
        run_epoch: Epoch::new(epoch).unwrap(),
    }
}

fn request_id(n: u64) -> RequestId {
    let mut random = [0u8; 10];
    random[2..].copy_from_slice(&n.to_be_bytes());
    RequestId::v7(NOW, random)
}

fn attribution() -> Attribution {
    Attribution {
        organization: ORG.into(),
        owning_group: "grp_red".into(),
        initiator: "user_alice".into(),
        origin_kind: OriginKind::Person,
        payer: Payer {
            kind: PayerKind::Team,
            group: "grp_red".into(),
            fallback: false,
        },
        provider: EgressProvider::Anthropic,
        model: "model-fake".into(),
        price_version: "test-1".into(),
    }
}

fn accounts(person: &str, team: Option<&str>) -> TurnAccounts {
    TurnAccounts {
        organization: ORG.into(),
        team: team.map(str::to_owned),
        person: person.into(),
    }
}

fn admit_request(n: u64, run: &RunRef, reserve: i64) -> AdmitRequest {
    AdmitRequest {
        request: request_id(n),
        run: run.clone(),
        accounts: accounts("user_alice", Some("grp_red")),
        reserve: CostMicros::new(reserve).unwrap(),
        attribution: attribution(),
    }
}

fn settled_row(n: u64, run: &RunRef, cost: i64, reserved: i64) -> LedgerRow {
    let usage = TokenUsage {
        uncached_input: 10,
        output: 5,
        ..TokenUsage::default()
    };
    attribution().row(
        request_id(n),
        run,
        RowEnd {
            outcome: LedgerOutcome::Settled,
            usage: Some(usage),
            cost: CostMicros::new(cost).unwrap(),
            reserved: CostMicros::new(reserved).unwrap(),
            provider_request_id: Some(format!("req_{n}")),
        },
    )
}

fn limit(scope: BudgetScope, period: LimitPeriod, micros: i64) -> CostLimit {
    CostLimit {
        scope,
        period,
        limit: CostMicros::new(micros).unwrap(),
        set_by: "user_ada".into(),
        set_at_ms: 0,
        revision: 0,
    }
}

async fn all_rows(store: &dyn EgressStore) -> Vec<LedgerRow> {
    let mut rows = Vec::new();
    let mut cursor = None;
    loop {
        let page = store
            .rows(&RowQuery {
                owning_group: None,
                organization: None,
                from_ms: 0,
                to_ms: u64::MAX >> 2,
                conversation: None,
                cursor,
                limit: 7,
            })
            .await
            .unwrap();
        rows.extend(page.rows);
        match page.next {
            Some(next) => cursor = Some(next),
            None => return rows,
        }
    }
}

async fn set_limit(limits: &dyn CostLimitStore, request: &str, cost: CostLimit) -> u64 {
    let revision = limits.list().await.unwrap().revision;
    let actor = LimitActor::direct(cost.set_by);
    match limits
        .put(
            request,
            revision,
            &cost.scope,
            cost.period,
            cost.limit,
            &actor,
        )
        .await
        .unwrap()
    {
        LimitApplied::Applied { revision } => revision,
        other => panic!("{other:?}"),
    }
}

pub async fn counters_match_ledger(store: &dyn EgressStore) {
    let rows = all_rows(store).await;
    let accounts = store.accounts().await.unwrap();
    for account in &accounts.accounts {
        let expected: i64 = rows
            .iter()
            .filter(|row| account.period.period.key(row.admitted_at_ms) == account.period)
            .filter(|row| match &account.scope {
                BudgetScope::Organization => row.organization == ORG,
                BudgetScope::Team(team) => &row.owning_group == team,
                BudgetScope::Person(person) => &row.initiator == person,
            })
            .map(|row| row.cost.get())
            .sum();
        assert_eq!(
            account.settled.get(),
            expected,
            "CountersMatchLedger on {account:?}"
        );
    }
}

pub const HOLD_MS: u64 = 3_600_000;

pub async fn held(ledger: LedgerUnderTest) -> LedgerUnderTest {
    assert!(matches!(
        ledger.store.hold(HOLD_MS).await.unwrap(),
        Held::Holding { .. }
    ));
    ledger
}

pub async fn ledger_suite(fresh: impl Fn() -> LedgerUnderTest) {
    settling_twice_writes_one_row(held(fresh()).await).await;
    revocation_refuses_admission_and_keeps_rows(held(fresh()).await).await;
    concurrent_admissions_never_exceed_a_limit(held(fresh()).await).await;
    lowered_limit_is_seen_by_the_next_admission(held(fresh()).await).await;
    every_account_is_booked_limited_or_not(held(fresh()).await).await;
    late_settle_lands_in_its_admission_period(held(fresh()).await).await;
    rows_of_another_incarnation_are_ignored(held(fresh()).await).await;
    pages_stay_stable_under_concurrent_settles(held(fresh()).await).await;
    refusal_writes_a_zero_cost_row_and_a_refusal(held(fresh()).await).await;
    limit_writes_are_compare_and_set_and_idempotent(held(fresh()).await).await;
    the_limit_after_the_last_is_full(held(fresh()).await).await;
    a_restart_forfeits_the_permits_it_did_not_admit(held(fresh()).await).await;
    a_second_process_waits_for_the_hold(fresh()).await;
    concurrent_limit_writes_apply_once_per_revision(held(fresh()).await).await;
    a_limit_carries_the_revision_that_set_it(held(fresh()).await).await;
    spend_reads_only_the_current_periods(held(fresh()).await).await;
    rows_filter_by_owning_group(held(fresh()).await).await;
    a_request_id_names_one_command(held(fresh()).await).await;
    removing_no_limit_changes_nothing(held(fresh()).await).await;
    cost_limit_changes_keep_who_before_after_and_when(held(fresh()).await).await;
    rows_page_in_admission_order(held(fresh()).await).await;
    usage_sums_by_organization_team_and_person(held(fresh()).await).await;
    usage_leaves_out_refusals_other_windows_and_other_organizations(held(fresh()).await).await;
    provider_day_suite(fresh).await;
}

async fn provider_day_suite(fresh: impl Fn() -> LedgerUnderTest) {
    a_provider_day_is_written_and_charged_once(fresh()).await;
    a_provider_day_waits_for_its_open_requests(fresh()).await;
    a_provider_day_under_the_ledger_is_carried_to_the_next_day(fresh()).await;
}

async fn a_second_process_waits_for_the_hold(ledger: LedgerUnderTest) {
    let first = held(ledger).await;
    let second = (first.restarted)();
    let Held::Busy { until_ms } = second.hold(HOLD_MS).await.unwrap() else {
        panic!("a live hold was taken");
    };
    assert!(
        matches!(first.store.hold(HOLD_MS).await.unwrap(), Held::Holding { until_ms: renewed } if renewed >= until_ms)
    );
    assert_eq!(second.reconcile().await.ok(), None);
}

async fn concurrent_limit_writes_apply_once_per_revision(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let mut writes = Vec::new();
    for n in 0..12u32 {
        let limits = Arc::clone(&ledger.limits);
        writes.push(tokio::spawn(async move {
            limits
                .put(
                    &format!("race-{n}"),
                    0,
                    &BudgetScope::Team("grp_red".into()),
                    LimitPeriod::Day,
                    CostMicros::new(100 + i64::from(n)).unwrap(),
                    &LimitActor::direct("user_ada"),
                )
                .await
                .unwrap()
        }));
    }
    let mut applied = 0;
    for write in writes {
        match write.await.unwrap() {
            LimitApplied::Applied { revision } => {
                assert_eq!(revision, 1);
                applied += 1;
            }
            LimitApplied::Stale { revision } => assert_eq!(revision, 1),
            LimitApplied::Full => panic!("one limit cannot fill the table"),
            LimitApplied::Reused => panic!("each racer names its own request"),
        }
    }
    assert_eq!(applied, 1);
    let mut same = Vec::new();
    for _ in 0..6 {
        let limits = Arc::clone(&ledger.limits);
        same.push(tokio::spawn(async move {
            limits
                .put(
                    "same-request",
                    1,
                    &BudgetScope::Organization,
                    LimitPeriod::Month,
                    CostMicros::new(900).unwrap(),
                    &LimitActor::direct("user_ada"),
                )
                .await
                .unwrap()
        }));
    }
    for write in same {
        assert_eq!(write.await.unwrap(), LimitApplied::Applied { revision: 2 });
    }
    assert_eq!(ledger.limits.list().await.unwrap().revision, 2);
    assert_eq!(ledger.limits.changes().await.unwrap().len(), 2);
}

async fn a_restart_forfeits_the_permits_it_did_not_admit(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    for n in 1..=3 {
        assert!(matches!(
            ledger
                .store
                .admit(&admit_request(n, &run, 100))
                .await
                .unwrap(),
            Admission::Admitted { .. }
        ));
    }
    ledger
        .store
        .settle(&settled_row(1, &run, 40, 100))
        .await
        .unwrap();
    assert_eq!(ledger.store.reconcile().await.unwrap(), 0);
    let restarted = (ledger.restarted)();
    assert!(matches!(
        restarted.hold(HOLD_MS).await.unwrap(),
        Held::Busy { .. }
    ));
    assert!(matches!(
        restarted.admit(&admit_request(4, &run, 100)).await,
        Err(EgressStoreError::NotHolder)
    ));
    assert!(matches!(
        ledger.store.hold(0).await.unwrap(),
        Held::Holding { .. }
    ));
    assert_eq!(ledger.store.hold(HOLD_MS).await.unwrap(), Held::Lapsed);
    assert!(matches!(
        restarted.hold(HOLD_MS).await.unwrap(),
        Held::Holding { .. }
    ));
    assert!(matches!(
        restarted.admit(&admit_request(4, &run, 100)).await.unwrap(),
        Admission::Admitted { .. }
    ));
    assert_eq!(restarted.reconcile().await.unwrap(), 2);
    assert_eq!(restarted.reconcile().await.unwrap(), 0);
    let rows = all_rows(&*restarted).await;
    let forfeits: Vec<_> = rows
        .iter()
        .filter(|row| row.outcome == LedgerOutcome::Forfeit)
        .collect();
    assert_eq!(forfeits.len(), 2);
    assert!(forfeits
        .iter()
        .all(|row| row.cost.get() == 100 && row.run == run && row.payer == attribution().payer));
    let late = settled_row(2, &run, 10, 100);
    assert!(matches!(
        ledger.store.settle(&late).await,
        Err(EgressStoreError::NotHolder)
    ));
    assert!(matches!(
        ledger.store.admit(&admit_request(5, &run, 100)).await,
        Err(EgressStoreError::NotHolder)
    ));
    assert_eq!(all_rows(&*restarted).await.len(), 3);
    let reserved: i64 = restarted
        .accounts()
        .await
        .unwrap()
        .accounts
        .iter()
        .map(|account| account.reserved.get())
        .max()
        .unwrap();
    assert_eq!(reserved, 100);
    counters_match_ledger(&*restarted).await;
}

async fn settling_twice_writes_one_row(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(1, &run, 100))
            .await
            .unwrap(),
        Admission::Admitted { .. }
    ));
    let row = settled_row(1, &run, 40, 100);
    ledger.store.settle(&row).await.unwrap();
    ledger.store.settle(&row).await.unwrap();
    let rows = all_rows(&*ledger.store).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].request_id, row.request_id);
    assert_eq!(rows[0].cost.get(), 40);
    assert_eq!(rows[0].admitted_at_ms, NOW);
    let accounts = ledger.store.accounts().await.unwrap();
    assert!(accounts
        .accounts
        .iter()
        .all(|account| account.reserved == CostMicros::ZERO));
    counters_match_ledger(&*ledger.store).await;
}

async fn revocation_refuses_admission_and_keeps_rows(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &run, 100))
        .await
        .unwrap();
    ledger.revocations.revoke(&run).await.unwrap();
    ledger.revocations.revoke(&run).await.unwrap();
    assert_eq!(
        ledger
            .store
            .admit(&admit_request(2, &run, 100))
            .await
            .unwrap(),
        Admission::Revoked
    );
    ledger
        .store
        .settle(&settled_row(1, &run, 40, 100))
        .await
        .unwrap();
    assert_eq!(all_rows(&*ledger.store).await.len(), 1);
    let next = RunRef {
        run_epoch: Epoch::new(2).unwrap(),
        ..run.clone()
    };
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(3, &next, 100))
            .await
            .unwrap(),
        Admission::Admitted { .. }
    ));
}

async fn concurrent_admissions_never_exceed_a_limit(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    set_limit(
        &*ledger.limits,
        "limit-1",
        limit(BudgetScope::Team("grp_red".into()), LimitPeriod::Day, 300),
    )
    .await;
    let run = run(1, "turn_1", 1);
    let mut admissions = Vec::new();
    for n in 0..12u64 {
        let store = Arc::clone(&ledger.store);
        let request = admit_request(100 + n, &run, 100);
        admissions.push(tokio::spawn(
            async move { store.admit(&request).await.unwrap() },
        ));
    }
    let mut admitted = 0;
    for admission in admissions {
        if matches!(admission.await.unwrap(), Admission::Admitted { .. }) {
            admitted += 1;
        }
    }
    assert_eq!(admitted, 3, "HardCapAtEveryAdmission");
    let team = ledger
        .store
        .accounts()
        .await
        .unwrap()
        .accounts
        .into_iter()
        .find(|account| {
            account.scope == BudgetScope::Team("grp_red".into())
                && account.period.period == LimitPeriod::Day
        })
        .unwrap();
    assert_eq!(team.reserved.get(), 300);
    counters_match_ledger(&*ledger.store).await;
}

async fn lowered_limit_is_seen_by_the_next_admission(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let person = BudgetScope::Person("user_alice".into());
    set_limit(
        &*ledger.limits,
        "limit-1",
        limit(person.clone(), LimitPeriod::Month, 1000),
    )
    .await;
    let run = run(1, "turn_1", 1);
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(1, &run, 100))
            .await
            .unwrap(),
        Admission::Admitted { .. }
    ));
    set_limit(
        &*ledger.limits,
        "limit-2",
        limit(person.clone(), LimitPeriod::Month, 150),
    )
    .await;
    match ledger
        .store
        .admit(&admit_request(2, &run, 100))
        .await
        .unwrap()
    {
        Admission::Refused { scope, period, .. } => {
            assert_eq!(scope, person);
            assert_eq!(period, LimitPeriod::Month);
        }
        other => panic!("{other:?}"),
    }
}

async fn every_account_is_booked_limited_or_not(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &run, 100))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(1, &run, 70, 100))
        .await
        .unwrap();
    let accounts = ledger.store.accounts().await.unwrap().accounts;
    assert_eq!(
        accounts.len(),
        6,
        "organization, team and person, each by day and month"
    );
    assert!(accounts.iter().all(|account| account.settled.get() == 70));
    set_limit(
        &*ledger.limits,
        "limit-1",
        limit(BudgetScope::Organization, LimitPeriod::Day, 100),
    )
    .await;
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(2, &run, 31))
            .await
            .unwrap(),
        Admission::Refused {
            scope: BudgetScope::Organization,
            ..
        }
    ));
    counters_match_ledger(&*ledger.store).await;
}

async fn late_settle_lands_in_its_admission_period(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &run, 100))
        .await
        .unwrap();
    (ledger.set_clock)(Some(NOW + 40 * DAY));
    ledger
        .store
        .settle(&settled_row(1, &run, 60, 100))
        .await
        .unwrap();
    let rows = all_rows(&*ledger.store).await;
    assert_eq!(rows[0].admitted_at_ms, NOW);
    assert_eq!(rows[0].settled_at_ms, Some(NOW + 40 * DAY));
    let accounts = ledger.store.accounts().await.unwrap().accounts;
    let day = LimitPeriod::Day.key(NOW);
    assert!(accounts
        .iter()
        .filter(|account| account.period.period == LimitPeriod::Day)
        .all(|account| account.period == day && account.settled.get() == 60));
    counters_match_ledger(&*ledger.store).await;
}

async fn rows_of_another_incarnation_are_ignored(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    set_limit(
        &*ledger.limits,
        "limit-1",
        limit(
            BudgetScope::Person("user_alice".into()),
            LimitPeriod::Day,
            50,
        ),
    )
    .await;
    let old = run(1, "turn_1", 1);
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(1, &old, 100))
            .await
            .unwrap(),
        Admission::Refused { .. }
    ));
    ledger.revocations.revoke(&old).await.unwrap();
    let restored = run(2, "turn_1", 1);
    assert!(ledger
        .revocations
        .refusal(&restored.store, &restored.conversation, &restored.turn)
        .await
        .unwrap()
        .is_none());
    assert!(ledger
        .revocations
        .refusal(&old.store, &old.conversation, &old.turn)
        .await
        .unwrap()
        .is_some());
    set_limit(
        &*ledger.limits,
        "limit-2",
        limit(
            BudgetScope::Person("user_alice".into()),
            LimitPeriod::Day,
            500,
        ),
    )
    .await;
    assert!(matches!(
        ledger
            .store
            .admit(&admit_request(2, &restored, 100))
            .await
            .unwrap(),
        Admission::Admitted { .. }
    ));
    assert_eq!(
        ledger
            .store
            .admit(&admit_request(3, &old, 100))
            .await
            .unwrap(),
        Admission::Revoked
    );
}

async fn pages_stay_stable_under_concurrent_settles(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let run = run(1, "turn_1", 1);
    for n in 0..40u64 {
        ledger
            .store
            .admit(&admit_request(n, &run, 10))
            .await
            .unwrap();
    }
    for n in 0..20u64 {
        ledger
            .store
            .settle(&settled_row(n, &run, 5, 10))
            .await
            .unwrap();
    }
    let reader = {
        let store = Arc::clone(&ledger.store);
        tokio::spawn(async move {
            let mut seen = Vec::new();
            let mut cursor = None;
            loop {
                let page = store
                    .rows(&RowQuery {
                        owning_group: None,
                        organization: None,
                        from_ms: 0,
                        to_ms: u64::MAX >> 2,
                        conversation: Some("conv_1".into()),
                        cursor,
                        limit: 3,
                    })
                    .await
                    .unwrap();
                seen.extend(page.rows.into_iter().map(|row| row.request_id));
                match page.next {
                    Some(next) => cursor = Some(next),
                    None => return seen,
                }
            }
        })
    };
    for n in 20..40u64 {
        ledger
            .store
            .settle(&settled_row(n, &run, 5, 10))
            .await
            .unwrap();
    }
    let seen = reader.await.unwrap();
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), seen.len(), "no row twice");
    let first: Vec<_> = (0..20u64).map(request_id).collect();
    assert!(
        first.iter().all(|id| seen.contains(id)),
        "no row settled before the read is skipped"
    );
    assert_eq!(all_rows(&*ledger.store).await.len(), 40);
    counters_match_ledger(&*ledger.store).await;
}

async fn refusal_writes_a_zero_cost_row_and_a_refusal(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    set_limit(
        &*ledger.limits,
        "limit-1",
        limit(BudgetScope::Team("grp_red".into()), LimitPeriod::Day, 10),
    )
    .await;
    let run = run(1, "turn_1", 1);
    let Admission::Refused { period_end_ms, .. } = ledger
        .store
        .admit(&admit_request(1, &run, 100))
        .await
        .unwrap()
    else {
        panic!("a reserve above the limit is refused");
    };
    assert_eq!(period_end_ms, LimitPeriod::Day.key(NOW).end_ms());
    let rows = all_rows(&*ledger.store).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].outcome, LedgerOutcome::RefusedBudget);
    assert_eq!(rows[0].cost, CostMicros::ZERO);
    let refusal = ledger
        .revocations
        .refusal(&run.store, &run.conversation, &run.turn)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(refusal.scope, BudgetScope::Team("grp_red".into()));
    assert!(ledger
        .store
        .accounts()
        .await
        .unwrap()
        .accounts
        .iter()
        .all(|account| account.reserved == CostMicros::ZERO));
}

async fn limit_writes_are_compare_and_set_and_idempotent(ledger: LedgerUnderTest) {
    let ada = LimitActor::direct("user_ada");
    let amount = CostMicros::new(5000).unwrap();
    assert_eq!(
        ledger
            .limits
            .put(
                "a",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                amount,
                &ada
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );
    assert_eq!(
        ledger
            .limits
            .put(
                "a",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                amount,
                &ada
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );
    assert_eq!(
        ledger
            .limits
            .put(
                "b",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                amount,
                &ada
            )
            .await
            .unwrap(),
        LimitApplied::Stale { revision: 1 }
    );
    assert_eq!(
        ledger
            .limits
            .remove("c", 1, &BudgetScope::Organization, LimitPeriod::Month, &ada)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 2 }
    );
    let listed = ledger.limits.list().await.unwrap();
    assert_eq!(listed.revision, 2);
    assert!(listed.limits.is_empty());
}

async fn the_limit_after_the_last_is_full(ledger: LedgerUnderTest) {
    let ada = LimitActor::direct("user_ada");
    let one = CostMicros::new(1).unwrap();
    let mut revision = 0;
    for n in 0..MAX_COST_LIMITS {
        match ledger
            .limits
            .put(
                &format!("fill-{n}"),
                revision,
                &BudgetScope::Person(format!("user_{n}")),
                LimitPeriod::Day,
                one,
                &ada,
            )
            .await
            .unwrap()
        {
            LimitApplied::Applied { revision: next } => revision = next,
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(
        ledger
            .limits
            .put(
                "last",
                revision,
                &BudgetScope::Person("user_last".into()),
                LimitPeriod::Day,
                one,
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Full
    );
    assert!(matches!(
        ledger
            .limits
            .put(
                "change",
                revision,
                &BudgetScope::Person("user_0".into()),
                LimitPeriod::Day,
                CostMicros::new(2).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { .. }
    ));
}

async fn a_limit_carries_the_revision_that_set_it(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let org = limit(BudgetScope::Organization, LimitPeriod::Month, 5000);
    let team = limit(BudgetScope::Team("grp_red".into()), LimitPeriod::Day, 700);
    assert_eq!(set_limit(&*ledger.limits, "a", org.clone()).await, 1);
    assert_eq!(set_limit(&*ledger.limits, "b", team).await, 2);
    let listed = ledger.limits.list().await.unwrap();
    assert_eq!(listed.revision, 2);
    let revisions: Vec<(String, u64, u64)> = listed
        .limits
        .iter()
        .map(|each| (each.scope.kind().to_owned(), each.revision, each.set_at_ms))
        .collect();
    assert_eq!(
        revisions,
        vec![("organization".into(), 1, NOW), ("team".into(), 2, NOW)]
    );
}

async fn spend_reads_only_the_current_periods(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let first = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &first, 100))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(1, &first, 60, 100))
        .await
        .unwrap();
    (ledger.set_clock)(Some(NOW + 40 * DAY));
    let second = run(1, "turn_2", 1);
    ledger
        .store
        .admit(&admit_request(2, &second, 50))
        .await
        .unwrap();
    let spend = ledger.store.spend().await.unwrap();
    assert_eq!(spend.now_ms, NOW + 40 * DAY);
    let current = [
        LimitPeriod::Day.key(NOW + 40 * DAY),
        LimitPeriod::Month.key(NOW + 40 * DAY),
    ];
    assert_eq!(spend.accounts.len(), 6);
    assert!(spend
        .accounts
        .iter()
        .all(|account| current.contains(&account.period)
            && account.settled == CostMicros::ZERO
            && account.reserved.get() == 50));
    assert_eq!(ledger.store.accounts().await.unwrap().accounts.len(), 12);
}

async fn rows_filter_by_owning_group(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let red = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &red, 10))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(1, &red, 5, 10))
        .await
        .unwrap();
    let blue = run(1, "turn_2", 1);
    let mut request = admit_request(2, &blue, 10);
    request.attribution.owning_group = "grp_blue".into();
    ledger.store.admit(&request).await.unwrap();
    let mut row = settled_row(2, &blue, 5, 10);
    row.owning_group = "grp_blue".into();
    ledger.store.settle(&row).await.unwrap();
    let query = |group: Option<&str>| RowQuery {
        from_ms: 0,
        to_ms: u64::MAX >> 2,
        conversation: None,
        owning_group: group.map(str::to_owned),
        organization: None,
        cursor: None,
        limit: 500,
    };
    let only_blue = ledger.store.rows(&query(Some("grp_blue"))).await.unwrap();
    assert_eq!(only_blue.rows.len(), 1);
    assert_eq!(only_blue.rows[0].owning_group, "grp_blue");
    assert_eq!(ledger.store.rows(&query(None)).await.unwrap().rows.len(), 2);
    let mut elsewhere = query(None);
    elsewhere.organization = Some("org_other".into());
    assert!(ledger.store.rows(&elsewhere).await.unwrap().rows.is_empty());
    elsewhere.organization = Some(ORG.into());
    assert_eq!(ledger.store.rows(&elsewhere).await.unwrap().rows.len(), 2);
}

async fn a_request_id_names_one_command(ledger: LedgerUnderTest) {
    let ada = LimitActor::direct("user_ada");
    let bob = LimitActor::direct("user_bob");
    let cost = limit(BudgetScope::Organization, LimitPeriod::Month, 5000);
    let fingerprint = set_fingerprint(&cost.scope, cost.period, cost.limit, &ada);
    assert_eq!(set_limit(&*ledger.limits, "a", cost.clone()).await, 1);
    assert_eq!(
        ledger.limits.replayed("a", &fingerprint).await.unwrap(),
        Some(LimitApplied::Applied { revision: 1 })
    );
    assert_eq!(
        ledger.limits.replayed("b", &fingerprint).await.unwrap(),
        None
    );
    assert_eq!(
        ledger
            .limits
            .put(
                "a",
                1,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                CostMicros::new(9000).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Reused
    );
    assert_eq!(
        ledger
            .limits
            .put(
                "a",
                1,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                cost.limit,
                &bob,
            )
            .await
            .unwrap(),
        LimitApplied::Reused
    );
    assert_eq!(
        ledger
            .limits
            .remove("a", 1, &BudgetScope::Organization, LimitPeriod::Month, &ada)
            .await
            .unwrap(),
        LimitApplied::Reused
    );
    let listed = ledger.limits.list().await.unwrap();
    assert_eq!(listed.revision, 1);
    assert_eq!(listed.limits[0].limit.get(), 5000);
}

async fn removing_no_limit_changes_nothing(ledger: LedgerUnderTest) {
    let ada = LimitActor::direct("user_ada");
    let team = BudgetScope::Team("grp_red".into());
    assert_eq!(
        ledger
            .limits
            .remove("gone", 0, &team, LimitPeriod::Day, &ada)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 0 }
    );
    assert_eq!(ledger.limits.list().await.unwrap().revision, 0);
    assert!(ledger.limits.changes().await.unwrap().is_empty());
    assert_eq!(
        set_limit(
            &*ledger.limits,
            "next",
            limit(team.clone(), LimitPeriod::Day, 10)
        )
        .await,
        1
    );
    assert_eq!(
        ledger
            .limits
            .remove("gone", 1, &team, LimitPeriod::Day, &ada)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 0 },
        "a retry answers its first result"
    );
    assert_eq!(
        ledger
            .limits
            .put(
                "gone",
                1,
                &team,
                LimitPeriod::Day,
                CostMicros::new(5).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Reused
    );
    assert_eq!(ledger.limits.list().await.unwrap().limits.len(), 1);
    assert_eq!(ledger.limits.changes().await.unwrap().len(), 1);
}

async fn cost_limit_changes_keep_who_before_after_and_when(ledger: LedgerUnderTest) {
    let team = BudgetScope::Team("grp_red".into());
    let ada = LimitActor::direct("user_ada");
    let plugin_for_bob = LimitActor::plugin("app:budgeter", "user_bob");
    let plugin_for_carol = LimitActor::plugin("app:budgeter", "user_carol");
    let first_amount = CostMicros::new(5_000).unwrap();
    let second_amount = CostMicros::new(12_000).unwrap();
    let recreated_amount = CostMicros::new(3_000).unwrap();

    (ledger.set_clock)(Some(NOW));
    assert_eq!(
        ledger
            .limits
            .put("req-create", 0, &team, LimitPeriod::Day, first_amount, &ada)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );

    (ledger.set_clock)(Some(NOW + 1_000));
    assert_eq!(
        ledger
            .limits
            .put("req-create", 0, &team, LimitPeriod::Day, first_amount, &ada)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );

    (ledger.set_clock)(Some(NOW + 2_000));
    assert_eq!(
        ledger
            .limits
            .put(
                "req-update",
                1,
                &team,
                LimitPeriod::Day,
                second_amount,
                &plugin_for_bob,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 2 }
    );

    assert_eq!(
        ledger
            .limits
            .put(
                "req-update",
                2,
                &team,
                LimitPeriod::Day,
                second_amount,
                &plugin_for_carol,
            )
            .await
            .unwrap(),
        LimitApplied::Reused
    );

    (ledger.set_clock)(Some(NOW + 3_000));
    assert_eq!(
        ledger
            .limits
            .remove("req-stale", 1, &team, LimitPeriod::Day, &ada)
            .await
            .unwrap(),
        LimitApplied::Stale { revision: 2 }
    );

    (ledger.set_clock)(Some(NOW + 4_000));
    assert_eq!(
        ledger
            .limits
            .remove("req-remove", 2, &team, LimitPeriod::Day, &plugin_for_carol,)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 3 }
    );

    (ledger.set_clock)(Some(NOW + 5_000));
    assert_eq!(
        ledger
            .limits
            .remove("req-remove", 2, &team, LimitPeriod::Day, &plugin_for_carol,)
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 3 }
    );

    (ledger.set_clock)(Some(NOW + 6_000));
    assert_eq!(
        ledger
            .limits
            .put(
                "req-recreate",
                3,
                &team,
                LimitPeriod::Day,
                recreated_amount,
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 4 }
    );

    let changes = ledger.limits.changes().await.unwrap();
    assert_eq!(
        changes,
        vec![
            CostLimitChange {
                revision: 1,
                request_id: "req-create".into(),
                scope: team.clone(),
                period: LimitPeriod::Day,
                before: None,
                after: Some(first_amount),
                actor: ada.clone(),
                changed_at_ms: NOW,
            },
            CostLimitChange {
                revision: 2,
                request_id: "req-update".into(),
                scope: team.clone(),
                period: LimitPeriod::Day,
                before: Some(PriorCostLimit {
                    limit: first_amount,
                    set_by: "user_ada".into(),
                    set_at_ms: NOW,
                    revision: 1,
                }),
                after: Some(second_amount),
                actor: plugin_for_bob,
                changed_at_ms: NOW + 2_000,
            },
            CostLimitChange {
                revision: 3,
                request_id: "req-remove".into(),
                scope: team.clone(),
                period: LimitPeriod::Day,
                before: Some(PriorCostLimit {
                    limit: second_amount,
                    set_by: "app:budgeter".into(),
                    set_at_ms: NOW + 2_000,
                    revision: 2,
                }),
                after: None,
                actor: plugin_for_carol,
                changed_at_ms: NOW + 4_000,
            },
            CostLimitChange {
                revision: 4,
                request_id: "req-recreate".into(),
                scope: team,
                period: LimitPeriod::Day,
                before: None,
                after: Some(recreated_amount),
                actor: ada,
                changed_at_ms: NOW + 6_000,
            },
        ]
    );
}

async fn rows_page_in_admission_order(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let first = run(1, "turn_1", 1);
    let second = run(1, "turn_2", 1);
    ledger
        .store
        .admit(&admit_request(1, &first, 10))
        .await
        .unwrap();
    ledger
        .store
        .admit(&admit_request(2, &second, 10))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(2, &second, 5, 10))
        .await
        .unwrap();
    let page = |cursor: Option<String>| RowQuery {
        from_ms: 0,
        to_ms: u64::MAX >> 2,
        conversation: None,
        owning_group: None,
        organization: None,
        cursor,
        limit: 1,
    };
    let early = ledger.store.rows(&page(None)).await.unwrap();
    assert!(early.rows.is_empty() && early.next.is_none());
    ledger
        .store
        .settle(&settled_row(1, &first, 5, 10))
        .await
        .unwrap();
    let one = ledger.store.rows(&page(None)).await.unwrap();
    assert_eq!(one.rows[0].request_id, request_id(1));
    let two = ledger.store.rows(&page(one.next)).await.unwrap();
    assert_eq!(two.rows[0].request_id, request_id(2));
    assert!(two.next.is_none());
    let third = run(1, "turn_3", 1);
    let fourth = run(1, "turn_4", 1);
    ledger
        .store
        .admit(&admit_request(3, &third, 10))
        .await
        .unwrap();
    ledger
        .store
        .admit(&admit_request(4, &fourth, 10))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(3, &third, 5, 10))
        .await
        .unwrap();
    let mut wide = page(two.next.or(Some("2".into())));
    wide.limit = 10;
    let fifth = run(1, "turn_5", 1);
    ledger
        .store
        .admit(&admit_request(5, &fifth, 10))
        .await
        .unwrap();
    ledger
        .store
        .settle(&settled_row(5, &fifth, 5, 10))
        .await
        .unwrap();
    let cut = ledger.store.rows(&wide).await.unwrap();
    assert_eq!(cut.rows.len(), 1);
    assert_eq!(cut.rows[0].request_id, request_id(3));
    assert!(
        cut.next.is_some(),
        "a page cut short by an open request keeps its place"
    );
}

struct Spend<'a> {
    n: u64,
    conversation: &'a str,
    turn: &'a str,
    group: &'a str,
    person: &'a str,
    cost: i64,
}

async fn spend(ledger: &LedgerUnderTest, organization: &str, each: Spend<'_>) {
    let mut run = run(1, each.turn, 1);
    run.conversation = each.conversation.into();
    let mut request = admit_request(each.n, &run, each.cost * 2);
    request.accounts = TurnAccounts {
        organization: organization.into(),
        team: Some(each.group.into()),
        person: each.person.into(),
    };
    request.attribution.organization = organization.into();
    request.attribution.owning_group = each.group.into();
    request.attribution.initiator = each.person.into();
    ledger.store.admit(&request).await.unwrap();
    let mut row = settled_row(each.n, &run, each.cost, each.cost * 2);
    row.organization = organization.into();
    row.owning_group = each.group.into();
    row.initiator = each.person.into();
    ledger.store.settle(&row).await.unwrap();
}

fn window(from_ms: u64, to_ms: u64) -> UsageWindow {
    UsageWindow {
        organization: ORG.into(),
        from_ms,
        to_ms,
        payers: Vec::new(),
    }
}

fn window_of(from_ms: u64, to_ms: u64, payers: &[&PayerDays]) -> UsageWindow {
    UsageWindow {
        payers: payers.iter().map(|payer| (*payer).clone()).collect(),
        ..window(from_ms, to_ms)
    }
}

fn total(key: &str, cost: i64, requests: u64, turns: u64, conversations: u64) -> UsageTotal {
    UsageTotal {
        key: key.into(),
        cost: CostMicros::new(cost).unwrap(),
        requests,
        turns,
        conversations,
    }
}

async fn usage_sums_by_organization_team_and_person(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    let day = window(NOW - HOUR, NOW + HOUR);
    let empty = ledger
        .usage
        .summary(&day, &UsageGrouping::Team)
        .await
        .unwrap();
    assert!(empty.rows.is_empty());
    assert_eq!(empty.total, total("", 0, 0, 0, 0));
    assert_eq!(empty.as_of_ms, NOW);
    for each in [
        Spend {
            n: 1,
            conversation: "conv_1",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 5,
        },
        Spend {
            n: 2,
            conversation: "conv_1",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 7,
        },
        Spend {
            n: 3,
            conversation: "conv_2",
            turn: "turn_1",
            group: "grp_red",
            person: "user_bob",
            cost: 3,
        },
        Spend {
            n: 4,
            conversation: "conv_3",
            turn: "turn_9",
            group: "grp_blue",
            person: "user_alice",
            cost: 11,
        },
        Spend {
            n: 5,
            conversation: "conv_1",
            turn: "turn_2",
            group: "grp_blue",
            person: "user_bob",
            cost: 13,
        },
    ] {
        spend(&ledger, ORG, each).await;
    }
    let whole = total("", 39, 5, 4, 3);
    let organization = ledger
        .usage
        .summary(&day, &UsageGrouping::Organization)
        .await
        .unwrap();
    assert_eq!(organization.rows, vec![total(ORG, 39, 5, 4, 3)]);
    assert_eq!(organization.total, whole);
    assert_eq!(organization.as_of_ms, NOW);
    let teams = ledger
        .usage
        .summary(&day, &UsageGrouping::Team)
        .await
        .unwrap();
    assert_eq!(
        teams.rows,
        vec![
            total("grp_blue", 24, 2, 2, 2),
            total("grp_red", 15, 3, 2, 2)
        ]
    );
    assert_eq!(teams.total, whole);
    let people = ledger
        .usage
        .summary(&day, &UsageGrouping::Person { team: None })
        .await
        .unwrap();
    assert_eq!(
        people.rows,
        vec![
            total("user_alice", 23, 3, 2, 2),
            total("user_bob", 16, 2, 2, 2)
        ]
    );
    assert_eq!(people.total, whole);
    for team in &teams.rows {
        let within = ledger
            .usage
            .summary(
                &day,
                &UsageGrouping::Person {
                    team: Some(team.key.clone()),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            within.total,
            UsageTotal {
                key: String::new(),
                ..team.clone()
            }
        );
        let paid: i64 = within.rows.iter().map(|row| row.cost.get()).sum();
        assert_eq!(paid, team.cost.get(), "{}", team.key);
    }
    let red = ledger
        .usage
        .summary(
            &day,
            &UsageGrouping::Person {
                team: Some("grp_red".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        red.rows,
        vec![
            total("user_alice", 12, 2, 1, 1),
            total("user_bob", 3, 1, 1, 1)
        ]
    );
}

async fn usage_leaves_out_refusals_other_windows_and_other_organizations(ledger: LedgerUnderTest) {
    (ledger.set_clock)(Some(NOW));
    spend(
        &ledger,
        ORG,
        Spend {
            n: 1,
            conversation: "conv_1",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 5,
        },
    )
    .await;
    spend(
        &ledger,
        "org_other",
        Spend {
            n: 2,
            conversation: "conv_8",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 100,
        },
    )
    .await;
    let revision = set_limit(
        ledger.limits.as_ref(),
        "cap",
        limit(
            BudgetScope::Person("user_carol".into()),
            LimitPeriod::Day,
            1,
        ),
    )
    .await;
    assert!(revision > 0);
    let capped = run(1, "turn_3", 1);
    let mut refused = admit_request(3, &capped, 10);
    refused.accounts = accounts("user_carol", Some("grp_red"));
    refused.attribution.initiator = "user_carol".into();
    assert!(matches!(
        ledger.store.admit(&refused).await.unwrap(),
        Admission::Refused { .. }
    ));
    (ledger.set_clock)(Some(NOW + DAY));
    spend(
        &ledger,
        ORG,
        Spend {
            n: 4,
            conversation: "conv_1",
            turn: "turn_4",
            group: "grp_red",
            person: "user_alice",
            cost: 9,
        },
    )
    .await;
    let first = ledger
        .usage
        .summary(
            &window(NOW - HOUR, NOW + HOUR),
            &UsageGrouping::Person { team: None },
        )
        .await
        .unwrap();
    assert_eq!(first.rows, vec![total("user_alice", 5, 1, 1, 1)]);
    assert_eq!(first.total, total("", 5, 1, 1, 1));
    assert_eq!(first.as_of_ms, NOW + DAY);
    let edge = ledger
        .usage
        .summary(&window(NOW + 1, NOW + DAY), &UsageGrouping::Organization)
        .await
        .unwrap();
    assert!(edge.rows.is_empty());
    let second = ledger
        .usage
        .summary(&window(NOW, NOW + DAY + 1), &UsageGrouping::Organization)
        .await
        .unwrap();
    assert_eq!(second.rows, vec![total(ORG, 14, 2, 2, 1)]);
    assert_eq!(second.as_of_ms, NOW + DAY);
    for (n, outcome) in LedgerOutcome::ALL.into_iter().enumerate() {
        let n = 10 + n as u64;
        let run = run(1, &format!("turn_{n}"), 1);
        ledger
            .store
            .admit(&admit_request(n, &run, 2))
            .await
            .unwrap();
        let mut row = settled_row(n, &run, 1, 2);
        row.outcome = outcome;
        ledger.store.settle(&row).await.unwrap();
    }
    let charged: Vec<_> = LedgerOutcome::ALL
        .into_iter()
        .filter(|outcome| outcome.charged())
        .collect();
    assert_eq!(charged, [LedgerOutcome::Settled, LedgerOutcome::Forfeit]);
    let sent = charged.len() as u64;
    let every = ledger
        .usage
        .summary(&window(NOW + DAY, NOW + DAY + 1), &UsageGrouping::Team)
        .await
        .unwrap();
    assert_eq!(every.total.requests, 1 + sent);
    assert_eq!(every.total.turns, 1 + sent);
}

fn red_days() -> PayerDays {
    PayerDays {
        organization: ORG.into(),
        payer_kind: PayerKind::Team,
        payer_group: "grp_red".into(),
        provider: EgressProvider::Anthropic,
    }
}

async fn organization_settled(ledger: &LedgerUnderTest, period: LimitPeriod, at: u64) -> i64 {
    ledger
        .store
        .accounts()
        .await
        .unwrap()
        .accounts
        .iter()
        .filter(|account| {
            account.scope == BudgetScope::Organization && account.period == period.key(at)
        })
        .map(|account| account.settled.get())
        .sum()
}

pub async fn a_provider_day_is_written_and_charged_once(ledger: LedgerUnderTest) {
    let ledger = held(ledger).await;
    (ledger.set_clock)(Some(NOW));
    let day = UtcDay::containing(NOW);
    spend(
        &ledger,
        ORG,
        Spend {
            n: 1,
            conversation: "conv_1",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 7,
        },
    )
    .await;
    let mut other = admit_request(2, &run(1, "turn_2", 1), 4);
    other.attribution.payer.group = "grp_blue".into();
    ledger.store.admit(&other).await.unwrap();
    let mut row = settled_row(2, &run(1, "turn_2", 1), 2, 4);
    row.payer.group = "grp_blue".into();
    ledger.store.settle(&row).await.unwrap();
    assert_eq!(ledger.days.last_day(&red_days()).await.unwrap(), None);
    let later = NOW + 40 * DAY;
    (ledger.set_clock)(Some(later));
    let provider = CostMicros::new(12).unwrap();
    let writes = (0..8).map(|_| {
        let days = Arc::clone(&ledger.days);
        tokio::spawn(async move { days.record(&red_days(), day, provider).await.unwrap() })
    });
    let mut written = Vec::new();
    for write in writes.collect::<Vec<_>>() {
        match write.await.unwrap() {
            DayRecorded::Written(record) => written.push(record),
            DayRecorded::Already => {}
            DayRecorded::Open | DayRecorded::Ahead => panic!("the day is due"),
        }
    }
    assert_eq!(
        written,
        vec![DayRecord {
            provider,
            ledger: CostMicros::new(7).unwrap(),
            unattributed: CostMicros::new(5).unwrap(),
        }]
    );
    assert_eq!(
        ledger
            .days
            .record(&red_days(), day, CostMicros::new(900).unwrap())
            .await
            .unwrap(),
        DayRecorded::Already
    );
    for period in LimitPeriod::ALL {
        assert_eq!(organization_settled(&ledger, period, later).await, 5);
        assert_eq!(organization_settled(&ledger, period, NOW).await, 9);
    }
    assert_eq!(ledger.days.last_day(&red_days()).await.unwrap(), Some(day));
    let mut blue = red_days();
    blue.payer_group = "grp_blue".into();
    assert_eq!(ledger.days.last_day(&blue).await.unwrap(), None);
    let inside = ledger
        .usage
        .summary(
            &window_of(day.start_ms(), day.end_ms(), &[&red_days()]),
            &UsageGrouping::Organization,
        )
        .await
        .unwrap();
    assert_eq!(inside.reconciled_through, Some(day));
    for payers in [vec![], vec![&red_days(), &blue], vec![&blue, &red_days()]] {
        let unreached = ledger
            .usage
            .summary(
                &window_of(day.start_ms(), day.end_ms(), &payers),
                &UsageGrouping::Organization,
            )
            .await
            .unwrap();
        assert_eq!(unreached.reconciled_through, None);
        assert_eq!(unreached.unattributed, inside.unattributed);
    }
    assert_eq!(inside.unattributed, CostMicros::new(5).unwrap());
    assert_eq!(inside.total.cost, CostMicros::new(9).unwrap());
    let outside = ledger
        .usage
        .summary(
            &window_of(day.end_ms(), day.end_ms() + DAY, &[&red_days()]),
            &UsageGrouping::Organization,
        )
        .await
        .unwrap();
    assert_eq!(outside.reconciled_through, Some(day));
    assert_eq!(outside.unattributed, CostMicros::ZERO);
    assert_eq!(
        ledger
            .days
            .record(&blue, day.earlier(1), CostMicros::new(3).unwrap())
            .await
            .unwrap(),
        DayRecorded::Written(DayRecord {
            provider: CostMicros::new(3).unwrap(),
            ledger: CostMicros::ZERO,
            unattributed: CostMicros::new(3).unwrap(),
        })
    );
    let both = ledger
        .usage
        .summary(
            &window_of(
                day.earlier(1).start_ms(),
                day.end_ms(),
                &[&red_days(), &blue],
            ),
            &UsageGrouping::Organization,
        )
        .await
        .unwrap();
    assert_eq!(both.reconciled_through, Some(day.earlier(1)));
    assert_eq!(both.unattributed, CostMicros::new(8).unwrap());
    let elsewhere = ledger
        .usage
        .summary(
            &UsageWindow {
                organization: "org_other".into(),
                from_ms: day.start_ms(),
                to_ms: day.end_ms(),
                payers: Vec::new(),
            },
            &UsageGrouping::Organization,
        )
        .await
        .unwrap();
    assert_eq!(elsewhere.reconciled_through, None);
    assert_eq!(elsewhere.unattributed, CostMicros::ZERO);
}

pub async fn a_provider_day_waits_for_its_open_requests(ledger: LedgerUnderTest) {
    let ledger = held(ledger).await;
    (ledger.set_clock)(Some(NOW));
    let day = UtcDay::containing(NOW);
    let run = run(1, "turn_1", 1);
    ledger
        .store
        .admit(&admit_request(1, &run, 6))
        .await
        .unwrap();
    (ledger.set_clock)(Some(NOW + 3 * DAY));
    let provider = CostMicros::new(4).unwrap();
    assert_eq!(
        ledger
            .days
            .record(&red_days(), day, provider)
            .await
            .unwrap(),
        DayRecorded::Open
    );
    assert_eq!(ledger.days.last_day(&red_days()).await.unwrap(), None);
    ledger
        .store
        .settle(&settled_row(1, &run, 3, 6))
        .await
        .unwrap();
    assert_eq!(
        ledger
            .days
            .record(&red_days(), day, provider)
            .await
            .unwrap(),
        DayRecorded::Written(DayRecord {
            provider,
            ledger: CostMicros::new(3).unwrap(),
            unattributed: CostMicros::new(1).unwrap(),
        })
    );
    assert_eq!(
        ledger
            .days
            .record(&red_days(), day.next().next(), CostMicros::new(9).unwrap())
            .await
            .unwrap(),
        DayRecorded::Ahead
    );
    assert_eq!(
        ledger
            .days
            .record(
                &red_days(),
                day.next().next().next(),
                CostMicros::new(9).unwrap()
            )
            .await
            .unwrap(),
        DayRecorded::Open
    );
    assert_eq!(ledger.days.last_day(&red_days()).await.unwrap(), Some(day));
    assert_eq!(
        organization_settled(&ledger, LimitPeriod::Day, NOW + 3 * DAY).await,
        1
    );
    assert_eq!(
        organization_settled(&ledger, LimitPeriod::Month, NOW + 3 * DAY).await,
        4
    );
    counters_match_ledger_before(&ledger, NOW + DAY).await;
}

async fn counters_match_ledger_before(ledger: &LedgerUnderTest, before: u64) {
    let rows = all_rows(ledger.store.as_ref()).await;
    let spent: i64 = rows
        .iter()
        .filter(|row| row.admitted_at_ms < before)
        .map(|row| row.cost.get())
        .sum();
    assert_eq!(
        organization_settled(ledger, LimitPeriod::Day, NOW).await,
        spent
    );
}

pub async fn a_provider_day_under_the_ledger_is_carried_to_the_next_day(ledger: LedgerUnderTest) {
    let ledger = held(ledger).await;
    (ledger.set_clock)(Some(NOW));
    let day = UtcDay::containing(NOW);
    spend(
        &ledger,
        ORG,
        Spend {
            n: 1,
            conversation: "conv_1",
            turn: "turn_1",
            group: "grp_red",
            person: "user_alice",
            cost: 7,
        },
    )
    .await;
    let written = |provider: i64, ledger: i64, unattributed: i64| {
        DayRecorded::Written(DayRecord {
            provider: CostMicros::new(provider).unwrap(),
            ledger: CostMicros::new(ledger).unwrap(),
            unattributed: CostMicros::new(unattributed).unwrap(),
        })
    };
    let record = |day: UtcDay, provider: i64| {
        let days = Arc::clone(&ledger.days);
        async move {
            days.record(&red_days(), day, CostMicros::new(provider).unwrap())
                .await
                .unwrap()
        }
    };
    assert_eq!(record(day, 4).await, DayRecorded::Open);
    (ledger.set_clock)(Some(NOW + 9 * DAY));
    assert_eq!(record(day, 4).await, written(4, 7, 0));
    counters_match_ledger(ledger.store.as_ref()).await;
    (ledger.set_clock)(Some(NOW + DAY));
    spend(
        &ledger,
        ORG,
        Spend {
            n: 2,
            conversation: "conv_1",
            turn: "turn_2",
            group: "grp_red",
            person: "user_alice",
            cost: 2,
        },
    )
    .await;
    (ledger.set_clock)(Some(NOW + 9 * DAY));
    assert_eq!(record(day.next(), 4).await, written(4, 2, 0));
    assert_eq!(record(day.next().next(), 3).await, written(3, 0, 2));
    assert_eq!(record(day.next().next().next(), 5).await, written(5, 0, 5));
    assert_eq!(
        organization_settled(&ledger, LimitPeriod::Day, NOW + 9 * DAY).await,
        7
    );
}
