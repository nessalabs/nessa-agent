use std::sync::Arc;

use nessa_model_egress::application::contract_tests::{
    a_provider_day_is_written_and_charged_once,
    a_provider_day_under_the_ledger_is_carried_to_the_next_day,
    a_provider_day_waits_for_its_open_requests, ledger_suite, LedgerUnderTest,
};
use nessa_model_egress::application::{
    CostLimitStore, EgressStore, EgressStoreError, LimitApplied,
};
use nessa_model_egress::domain::{
    BudgetScope, CostLimitChange, CostMicros, LimitActor, LimitPeriod, PriorCostLimit,
};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};

pub fn sqlite_ledger(path: &std::path::Path) -> Ledger {
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    Ledger::over(
        nessa_data::SqlStore::sqlite(path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap(),
    )
}

fn under_test(open: Arc<dyn Fn() -> Ledger + Send + Sync>) -> LedgerUnderTest {
    let ledger = open();
    let clock = ledger.clone();
    let ledger = Arc::new(ledger);
    LedgerUnderTest {
        store: ledger.clone(),
        revocations: ledger.clone(),
        usage: ledger.clone(),
        days: ledger.clone(),
        limits: ledger,
        set_clock: Arc::new(move |at| clock.set_store_clock(at)),
        restarted: Arc::new(move || Arc::new(open()) as Arc<dyn EgressStore>),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sqlite_ledger_holds_the_contract() {
    let directory = Arc::new(tempfile::tempdir().unwrap());
    let counter = std::sync::atomic::AtomicUsize::new(0);
    ledger_suite(|| {
        let n = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = directory
            .path()
            .join("egress")
            .join(format!("ledger-{n}.sqlite"));
        under_test(Arc::new(move || sqlite_ledger(&path)))
    })
    .await;
}

fn one_sqlite_ledger(directory: &tempfile::TempDir) -> LedgerUnderTest {
    let path = directory.path().join("egress").join("ledger.sqlite");
    under_test(Arc::new(move || sqlite_ledger(&path)))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_recon_001_written_and_charged_once() {
    let directory = tempfile::tempdir().unwrap();
    a_provider_day_is_written_and_charged_once(one_sqlite_ledger(&directory)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_recon_001_waits_for_its_open_requests() {
    let directory = tempfile::tempdir().unwrap();
    a_provider_day_waits_for_its_open_requests(one_sqlite_ledger(&directory)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_recon_001_under_the_ledger_is_carried_to_the_next_day() {
    let directory = tempfile::tempdir().unwrap();
    a_provider_day_under_the_ledger_is_carried_to_the_next_day(one_sqlite_ledger(&directory)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ledger_made_before_cost_limit_changes_upgrades_and_audits_prior_limits() {
    const V1: nessa_data::SqlSchema = nessa_data::SqlSchema {
        name: SCHEMA.name,
        sqlite: concat!(
            "PRAGMA user_version = 1;\n",
            include_str!("../src/infrastructure/ledger.sql"),
            include_str!("../src/infrastructure/provider_days.sql")
        ),
        postgres: "",
        steps: &[],
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let old = nessa_data::SqlStore::sqlite(&path, V1, nessa_deployment_core::Epoch::FIRST).unwrap();
    old.write(|tx| {
        tx.execute(
            "INSERT INTO cost_limits(scope_kind, scope_id, period_kind, limit_micros, set_by, set_at_ms, revision)
             VALUES ('organization', '', 'month', 5000, 'user_ada', 1000, 1)",
            nessa_data::params![],
        )?;
        tx.execute(
            "UPDATE limits_revision SET revision = 1 WHERE singleton",
            nessa_data::params![],
        )?;
        Ok::<_, nessa_data::SqlError>(())
    })
    .unwrap();
    drop(old);

    let upgraded = sqlite_ledger(&path);
    upgraded.set_store_clock(Some(2_000));
    let plugin = LimitActor::plugin("app:budgeter", "user_bob");
    assert_eq!(
        upgraded
            .put(
                "upgrade-update",
                1,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                CostMicros::new(9_000).unwrap(),
                &plugin,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 2 }
    );
    upgraded.set_store_clock(Some(3_000));
    let ada = LimitActor::direct("user_ada");
    assert_eq!(
        upgraded
            .remove(
                "upgrade-remove",
                2,
                &BudgetScope::Organization,
                LimitPeriod::Month,
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 3 }
    );
    assert_eq!(
        upgraded.changes().await.unwrap(),
        vec![
            CostLimitChange {
                revision: 2,
                request_id: "upgrade-update".into(),
                scope: BudgetScope::Organization,
                period: LimitPeriod::Month,
                before: Some(PriorCostLimit {
                    limit: CostMicros::new(5_000).unwrap(),
                    set_by: "user_ada".into(),
                    set_at_ms: 1_000,
                    revision: 1,
                }),
                after: Some(CostMicros::new(9_000).unwrap()),
                actor: plugin,
                changed_at_ms: 2_000,
            },
            CostLimitChange {
                revision: 3,
                request_id: "upgrade-remove".into(),
                scope: BudgetScope::Organization,
                period: LimitPeriod::Month,
                before: Some(PriorCostLimit {
                    limit: CostMicros::new(9_000).unwrap(),
                    set_by: "app:budgeter".into(),
                    set_at_ms: 2_000,
                    revision: 2,
                }),
                after: None,
                actor: ada,
                changed_at_ms: 3_000,
            },
        ]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_audit_write_failure_rolls_back_the_limit_mutation() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    let ledger = sqlite_ledger(&path);
    let ada = LimitActor::direct("user_ada");
    ledger.set_store_clock(Some(1_000));
    assert_eq!(
        ledger
            .put(
                "init",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(5_000).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );

    let raw =
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap();
    raw.write(|tx| {
        tx.execute_batch(
            "CREATE TRIGGER block_limit_audit BEFORE INSERT ON cost_limit_changes
             BEGIN
               SELECT RAISE(ABORT, 'audit sink unavailable');
             END;",
        )
    })
    .unwrap();

    ledger.set_store_clock(Some(2_000));
    assert!(ledger
        .put(
            "blocked-update",
            1,
            &BudgetScope::Organization,
            LimitPeriod::Day,
            CostMicros::new(1_000).unwrap(),
            &ada,
        )
        .await
        .is_err());
    assert!(ledger
        .remove(
            "blocked-remove",
            1,
            &BudgetScope::Organization,
            LimitPeriod::Day,
            &ada,
        )
        .await
        .is_err());

    raw.write(|tx| tx.execute_batch("DROP TRIGGER block_limit_audit;"))
        .unwrap();

    let listed = ledger.list().await.unwrap();
    assert_eq!(listed.revision, 1);
    assert_eq!(listed.limits.len(), 1);
    assert_eq!(listed.limits[0].limit.get(), 5_000);
    assert_eq!(ledger.changes().await.unwrap().len(), 1);
    assert_eq!(
        ledger.replayed("blocked-update", "any").await.unwrap(),
        None
    );
    assert_eq!(
        ledger.replayed("blocked-remove", "any").await.unwrap(),
        None
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_corrupt_audit_history_is_rejected_without_repairing_or_erasing() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    let ledger = sqlite_ledger(&path);
    let ada = LimitActor::direct("user_ada");
    ledger.set_store_clock(Some(1_000));
    assert_eq!(
        ledger
            .put(
                "init",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(5_000).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );

    let raw =
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap();
    raw.write(|tx| {
        tx.execute(
            "INSERT INTO cost_limit_changes(
               revision, request_id, scope_kind, scope_id, period_kind,
               before_limit_micros, before_set_by, before_set_at_ms, before_revision,
               after_limit_micros, changed_by, acting_for, changed_at_ms
             ) VALUES (2, 'tampered', 'organization', '', 'day', 99999, 'user_ada', 1000, 1, 2000, 'user_bob', NULL, 2000)",
            nessa_data::params![],
        )?;
        Ok::<_, nessa_data::SqlError>(())
    })
    .unwrap();

    assert!(matches!(
        ledger.changes().await,
        Err(EgressStoreError::Corrupt(_))
    ));
    let count: i64 = raw
        .read(|tx| {
            tx.query_one(
                "SELECT count(*) FROM cost_limit_changes",
                nessa_data::params![],
            )?
            .get(0)
        })
        .unwrap();
    assert_eq!(count, 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nul_prefixed_request_ids_are_accepted_by_cost_limit_changes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    let ledger = sqlite_ledger(&path);
    let ada = LimitActor::direct("user_ada");
    ledger.set_store_clock(Some(1_000));
    assert_eq!(
        ledger
            .put(
                "\0set-req",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(5_000).unwrap(),
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );
    ledger.set_store_clock(Some(2_000));
    assert_eq!(
        ledger
            .remove(
                "\0rm-req",
                1,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                &ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 2 }
    );
    assert_eq!(ledger.changes().await.unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn upgraded_v1_app_receipts_replay_while_v2_receipts_distinguish_acting_for() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    let ledger = sqlite_ledger(&path);
    let raw =
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap();
    let set_legacy = "set\norganization\n\nday\n5000\napp:budgeter";
    let remove_legacy = "remove\norganization\n\nday\napp:budgeter";
    raw.write(|tx| {
        tx.execute(
            "INSERT INTO limit_requests (request_id, revision, command) VALUES (?1, ?2, ?3)",
            nessa_data::params!["v1-set", 1_i64, set_legacy],
        )?;
        tx.execute(
            "INSERT INTO limit_requests (request_id, revision, command) VALUES (?1, ?2, ?3)",
            nessa_data::params!["v1-remove", 2_i64, remove_legacy],
        )?;
        tx.execute(
            "UPDATE limits_revision SET revision = 2 WHERE singleton = 1",
            nessa_data::params![],
        )?;
        Ok::<_, nessa_data::SqlError>(())
    })
    .unwrap();

    let plugin_ada = LimitActor::plugin("app:budgeter", "user_ada");
    let plugin_bob = LimitActor::plugin("app:budgeter", "user_bob");
    let set_fp = nessa_model_egress::domain::set_fingerprint(
        &BudgetScope::Organization,
        LimitPeriod::Day,
        CostMicros::new(5_000).unwrap(),
        &plugin_ada,
    );
    assert_eq!(
        ledger.replayed("v1-set", &set_fp).await.unwrap(),
        Some(LimitApplied::Applied { revision: 1 })
    );
    assert_eq!(
        ledger
            .put(
                "v1-set",
                0,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(5_000).unwrap(),
                &plugin_ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 1 }
    );
    assert_eq!(
        ledger
            .remove(
                "v1-remove",
                1,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                &plugin_ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 2 }
    );

    ledger.set_store_clock(Some(3_000));
    assert_eq!(
        ledger
            .put(
                "v2-set",
                2,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(7_000).unwrap(),
                &plugin_ada,
            )
            .await
            .unwrap(),
        LimitApplied::Applied { revision: 3 }
    );
    assert_eq!(
        ledger
            .put(
                "v2-set",
                2,
                &BudgetScope::Organization,
                LimitPeriod::Day,
                CostMicros::new(7_000).unwrap(),
                &plugin_bob,
            )
            .await
            .unwrap(),
        LimitApplied::Reused
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn postgres_ledger_holds_the_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres ledger suite did not run");
        return;
    };
    let database =
        nessa_postgres::BlockingDatabase::open(&url, nessa_postgres::PoolOptions::default())
            .unwrap();
    let base = format!("u_test_{}", std::process::id());
    let counter = std::sync::atomic::AtomicUsize::new(0);
    ledger_suite(|| {
        let n = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let database = database.clone();
        let schema = format!("{base}_{n}");
        under_test(Arc::new(move || {
            Ledger::over(
                nessa_data::SqlStore::postgres(
                    &nessa_data::PostgresTarget {
                        database: database.clone(),
                        schema: schema.clone(),
                    },
                    SCHEMA,
                    nessa_deployment_core::Epoch::FIRST,
                )
                .unwrap(),
            )
        }))
    })
    .await;
}
