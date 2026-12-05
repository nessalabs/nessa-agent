use std::sync::Arc;

use nessa_model_egress::application::contract_tests::{ledger_suite, LedgerUnderTest};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};

pub fn sqlite_ledger(path: &std::path::Path) -> Ledger {
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    Ledger::over(nessa_sql::SqlStore::sqlite(path, SCHEMA, nessa_deployment::Epoch::FIRST).unwrap())
}

fn under_test(ledger: Ledger) -> LedgerUnderTest {
    let clock = ledger.clone();
    let ledger = Arc::new(ledger);
    LedgerUnderTest {
        store: ledger.clone(),
        revocations: ledger.clone(),
        limits: ledger,
        set_clock: Arc::new(move |at| clock.set_store_clock(at)),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sqlite_ledger_holds_the_contract() {
    let directory = tempfile::tempdir().unwrap();
    let counter = std::sync::atomic::AtomicUsize::new(0);
    ledger_suite(|| {
        let n = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        under_test(sqlite_ledger(
            &directory
                .path()
                .join("egress")
                .join(format!("ledger-{n}.sqlite")),
        ))
    })
    .await;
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
        under_test(Ledger::over(
            nessa_sql::SqlStore::postgres(
                &nessa_sql::PostgresTarget {
                    database: database.clone(),
                    schema: format!("{base}_{n}"),
                },
                SCHEMA,
                nessa_deployment::Epoch::FIRST,
            )
            .unwrap(),
        ))
    })
    .await;
}
