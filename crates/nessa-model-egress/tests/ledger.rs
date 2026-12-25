use std::sync::Arc;

use nessa_model_egress::application::contract_tests::{
    a_provider_day_is_written_and_charged_once,
    a_provider_day_under_the_ledger_is_carried_to_the_next_day,
    a_provider_day_waits_for_its_open_requests, ledger_suite, LedgerUnderTest,
};
use nessa_model_egress::application::EgressStore;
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
