use nessa_cloud_contract::{PageKind, PageReach, PageRole};
use nessa_data::{Epoch, PostgresTarget, SqlStore};
use nessa_publish::{
    application::{Ledger, LedgerUnavailable},
    domain::{
        Access, Asked, Making, Moving, PageRecord, PageSlot, ReleaseNote, RequestRecord, SwitchCall,
    },
    infrastructure::{migrate_legacy_sqlite, SqlLedger, SqliteLedger, SCHEMA},
};

const ACCOUNT_A: &str = "account_a";
const ACCOUNT_B: &str = "account_b";

fn sample_page(artifact: &str, page: &str) -> PageRecord {
    PageRecord {
        page: page.to_owned(),
        artifact: artifact.to_owned(),
        owner: "owner_1".to_owned(),
        kind: PageKind::App,
        reach: PageReach::Public,
        name: Some("trip-planner".to_owned()),
        was_public: true,
        moving: Some(Moving {
            access: Access::Link,
            revision: 4,
        }),
        chosen_by: "req_1".to_owned(),
        role: PageRole::Owner,
    }
}

async fn making_slot_lifecycle_and_idempotency(ledger: &dyn Ledger) {
    assert_eq!(ledger.slot(ACCOUNT_A, "art_1").await, Ok(PageSlot::Empty));
    let first = Making {
        request: "req_1".to_owned(),
        kind: PageKind::App,
        access: Access::Public {
            name: "planner".to_owned(),
        },
    };
    ledger
        .save_making(ACCOUNT_A, "art_1", &first)
        .await
        .unwrap();
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_1").await,
        Ok(PageSlot::Making(first.clone()))
    );
    assert_eq!(ledger.slot(ACCOUNT_B, "art_1").await, Ok(PageSlot::Empty));
    assert_eq!(ledger.pages(ACCOUNT_A).await, Ok(Vec::new()));

    let second = Making {
        request: "req_2".to_owned(),
        kind: PageKind::Doc,
        access: Access::Private,
    };
    ledger
        .save_making(ACCOUNT_A, "art_1", &second)
        .await
        .unwrap();
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_1").await,
        Ok(PageSlot::Making(second.clone()))
    );

    ledger
        .forget_making(ACCOUNT_A, "art_1", "req_1")
        .await
        .unwrap();
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_1").await,
        Ok(PageSlot::Making(second))
    );

    ledger
        .forget_making(ACCOUNT_A, "art_1", "req_2")
        .await
        .unwrap();
    assert_eq!(ledger.slot(ACCOUNT_A, "art_1").await, Ok(PageSlot::Empty));
}

async fn page_lifecycle_moving_give_and_forget(ledger: &dyn Ledger) {
    let mut changes = ledger.changes();
    let making = Making {
        request: "req_1".to_owned(),
        kind: PageKind::App,
        access: Access::Link,
    };
    ledger
        .save_making(ACCOUNT_A, "art_b", &making)
        .await
        .unwrap();
    assert!(!changes.has_changed().unwrap());

    let page_b = sample_page("art_b", "page_b");
    ledger.save_page(ACCOUNT_A, &page_b).await.unwrap();
    assert!(changes.has_changed().unwrap());
    changes.borrow_and_update();

    let page_a = PageRecord {
        page: "page_a".to_owned(),
        artifact: "art_a".to_owned(),
        owner: "owner_1".to_owned(),
        kind: PageKind::Doc,
        reach: PageReach::Private,
        name: None,
        was_public: false,
        moving: None,
        chosen_by: "req_2".to_owned(),
        role: PageRole::Build,
    };
    ledger.save_page(ACCOUNT_A, &page_a).await.unwrap();
    changes.borrow_and_update();

    ledger
        .save_making(
            ACCOUNT_A,
            "art_b",
            &Making {
                request: "req_overwrite".to_owned(),
                kind: PageKind::Doc,
                access: Access::Private,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_b").await,
        Ok(PageSlot::Page(page_b.clone()))
    );
    assert_eq!(
        ledger.page(ACCOUNT_A, "page_b").await,
        Ok(Some(page_b.clone()))
    );
    assert_eq!(ledger.page(ACCOUNT_B, "page_b").await, Ok(None));
    assert_eq!(
        ledger.pages(ACCOUNT_A).await,
        Ok(vec![page_a, page_b.clone()])
    );

    ledger
        .give_page_to(ACCOUNT_A, "page_b", "art_c")
        .await
        .unwrap();
    assert!(changes.has_changed().unwrap());
    changes.borrow_and_update();
    assert_eq!(ledger.slot(ACCOUNT_A, "art_b").await, Ok(PageSlot::Empty));
    let moved = PageRecord {
        artifact: "art_c".to_owned(),
        ..page_b
    };
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_c").await,
        Ok(PageSlot::Page(moved.clone()))
    );

    let note = ReleaseNote {
        release: "rel_1".to_owned(),
        artifact: "art_c".to_owned(),
        version: 3,
        note: Some("first release".to_owned()),
    };
    ledger
        .save_release(ACCOUNT_A, "page_b", &note)
        .await
        .unwrap();
    ledger
        .save_release(
            ACCOUNT_A,
            "page_b",
            &ReleaseNote {
                version: 99,
                note: None,
                ..note.clone()
            },
        )
        .await
        .unwrap();
    assert_eq!(ledger.releases(ACCOUNT_A, "page_b").await, Ok(vec![note]));

    ledger.forget_page(ACCOUNT_A, "page_b").await.unwrap();
    assert!(changes.has_changed().unwrap());
    assert_eq!(ledger.page(ACCOUNT_A, "page_b").await, Ok(None));
    assert_eq!(ledger.slot(ACCOUNT_A, "art_c").await, Ok(PageSlot::Empty));
    assert_eq!(ledger.releases(ACCOUNT_A, "page_b").await, Ok(Vec::new()));
}

async fn request_claim_and_state_transitions(ledger: &dyn Ledger) {
    assert_eq!(ledger.request("req_1").await, Ok(None));
    let initial = RequestRecord {
        account: ACCOUNT_A.to_owned(),
        input: "hash_1".to_owned(),
        state: Asked::New,
        version: Some(2),
        live_before: Some(10),
        moved: None,
        again: false,
    };
    assert_eq!(ledger.claim("req_1", &initial).await, Ok(true));
    assert_eq!(ledger.claim("req_1", &initial).await, Ok(false));

    let loaded = ledger.request("req_1").await.unwrap().unwrap();
    assert_eq!(
        loaded,
        RequestRecord {
            again: true,
            ..initial.clone()
        }
    );

    let switching = RequestRecord {
        state: Asked::Switching(SwitchCall {
            page: "page_1".to_owned(),
            revision: 7,
            release: "rel_1".to_owned(),
            from_draft: true,
        }),
        moved: Some(11),
        ..loaded.clone()
    };
    ledger.save_request("req_1", &switching).await.unwrap();
    assert_eq!(ledger.request("req_1").await, Ok(Some(switching.clone())));

    let published = RequestRecord {
        state: Asked::Published(SwitchCall {
            page: "page_1".to_owned(),
            revision: 8,
            release: "rel_1".to_owned(),
            from_draft: false,
        }),
        ..switching
    };
    ledger.save_request("req_1", &published).await.unwrap();
    assert_eq!(ledger.request("req_1").await, Ok(Some(published.clone())));

    let wrong_input = RequestRecord {
        input: "other_hash".to_owned(),
        ..published.clone()
    };
    assert_eq!(
        ledger.save_request("req_1", &wrong_input).await,
        Err(LedgerUnavailable)
    );
    assert_eq!(
        ledger.save_request("missing", &published).await,
        Err(LedgerUnavailable)
    );

    let refused_initial = RequestRecord {
        account: ACCOUNT_A.to_owned(),
        input: "hash_2".to_owned(),
        state: Asked::New,
        version: None,
        live_before: None,
        moved: None,
        again: false,
    };
    assert_eq!(ledger.claim("req_2", &refused_initial).await, Ok(true));
    let refused = RequestRecord {
        state: Asked::Refused,
        again: true,
        ..refused_initial
    };
    ledger.save_request("req_2", &refused).await.unwrap();
    assert_eq!(ledger.request("req_2").await, Ok(Some(refused)));
}

async fn next_seen_is_monotonic_per_account(ledger: &dyn Ledger) {
    assert_eq!(ledger.next_seen(ACCOUNT_A).await, Ok(1));
    assert_eq!(ledger.next_seen(ACCOUNT_A).await, Ok(2));
    assert_eq!(ledger.next_seen(ACCOUNT_B).await, Ok(1));
    assert_eq!(ledger.next_seen(ACCOUNT_A).await, Ok(3));
    assert_eq!(ledger.next_seen(ACCOUNT_B).await, Ok(2));
}

async fn deposed_epoch_blocks_writes(store: SqlStore) {
    let ledger = SqlLedger::new(store.clone());
    let changes = ledger.changes();
    store.raise(Epoch::new(2).unwrap()).unwrap();
    let page = sample_page("art_1", "page_1");
    assert_eq!(
        ledger.save_page(ACCOUNT_A, &page).await,
        Err(LedgerUnavailable)
    );
    assert!(!changes.has_changed().unwrap());
    assert_eq!(ledger.next_seen(ACCOUNT_A).await, Err(LedgerUnavailable));
}

async fn import_legacy_sqlite_preserves_all_tables_and_is_idempotent(store: SqlStore) {
    let dir = tempfile::tempdir().unwrap();
    let legacy_dir = dir.path().join("legacy");
    nessa_local_storage::create_directory(&legacy_dir).unwrap();
    let target_place = dir.path().join("auth").join("pages.sqlite3");
    let missing = legacy_dir.join("missing.sqlite3");
    assert!(!migrate_legacy_sqlite(&store, &missing, &target_place).unwrap());

    let legacy_path = legacy_dir.join("pages.sqlite3");
    let legacy = SqliteLedger::open(&legacy_path).unwrap();
    let making = Making {
        request: "req_making".to_owned(),
        kind: PageKind::Doc,
        access: Access::Private,
    };
    legacy
        .save_making(ACCOUNT_A, "art_making", &making)
        .await
        .unwrap();
    let page = sample_page("art_live", "page_live");
    legacy.save_page(ACCOUNT_A, &page).await.unwrap();
    let release = ReleaseNote {
        release: "rel_1".to_owned(),
        artifact: "art_live".to_owned(),
        version: 2,
        note: Some("legacy note".to_owned()),
    };
    legacy
        .save_release(ACCOUNT_A, "page_live", &release)
        .await
        .unwrap();
    let req = RequestRecord {
        account: ACCOUNT_A.to_owned(),
        input: "hash_legacy".to_owned(),
        state: Asked::New,
        version: Some(2),
        live_before: Some(1),
        moved: Some(2),
        again: false,
    };
    assert!(legacy.claim("req_legacy", &req).await.unwrap());
    let published = RequestRecord {
        state: Asked::Published(SwitchCall {
            page: "page_live".to_owned(),
            revision: 5,
            release: "rel_1".to_owned(),
            from_draft: true,
        }),
        again: true,
        ..req
    };
    legacy.save_request("req_legacy", &published).await.unwrap();
    assert_eq!(legacy.next_seen(ACCOUNT_A).await.unwrap(), 1);
    assert_eq!(legacy.next_seen(ACCOUNT_A).await.unwrap(), 2);
    drop(legacy);

    assert!(!migrate_legacy_sqlite(&store, &legacy_path, &legacy_path).unwrap());
    assert!(legacy_path.exists());

    assert!(migrate_legacy_sqlite(&store, &legacy_path, &target_place).unwrap());
    let archived = legacy_dir.join("pages.sqlite3.migrated");
    assert!(!legacy_path.exists());
    assert!(archived.exists());

    let ledger = SqlLedger::new(store.clone());
    assert_eq!(
        ledger.slot(ACCOUNT_A, "art_making").await.unwrap(),
        PageSlot::Making(making)
    );
    assert_eq!(
        ledger.page(ACCOUNT_A, "page_live").await.unwrap(),
        Some(page.clone())
    );
    assert_eq!(
        ledger.releases(ACCOUNT_A, "page_live").await.unwrap(),
        vec![release]
    );
    assert_eq!(ledger.request("req_legacy").await.unwrap(), Some(published));
    assert_eq!(ledger.next_seen(ACCOUNT_A).await.unwrap(), 3);

    std::fs::copy(&archived, &legacy_path).unwrap();
    assert!(migrate_legacy_sqlite(&store, &legacy_path, &target_place).unwrap());
    assert_eq!(ledger.next_seen(ACCOUNT_A).await.unwrap(), 4);
    assert_eq!(
        ledger.page(ACCOUNT_A, "page_live").await.unwrap(),
        Some(page)
    );

    let corrupt = legacy_dir.join("corrupt.sqlite3");
    std::fs::write(&corrupt, vec![9_u8; 4096]).unwrap();
    assert!(migrate_legacy_sqlite(&store, &corrupt, &target_place).is_err());
    assert!(corrupt.exists());
}

fn sqlite() -> (tempfile::TempDir, SqlStore) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = SqlStore::sqlite(
        &private.join("pages.sqlite3"),
        SCHEMA,
        Epoch::new(1).unwrap(),
    )
    .unwrap();
    (dir, store)
}

fn postgres() -> Option<nessa_postgres::BlockingDatabase> {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres pages ledger suite did not run");
        return None;
    };
    Some(
        nessa_postgres::BlockingDatabase::open(&url, nessa_postgres::PoolOptions::default())
            .unwrap(),
    )
}

fn on_postgres(database: &nessa_postgres::BlockingDatabase, rule: &str) -> SqlStore {
    let target = PostgresTarget {
        database: database.clone(),
        schema: format!("pages_ledger_{}_{}", std::process::id(), rule),
    };
    SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap()
}

macro_rules! rules {
    ($($rule:ident),*) => {
        mod on_sqlite {
            use super::*;

            $(#[tokio::test]
            async fn $rule() {
                let (_dir, store) = sqlite();
                super::$rule(&SqlLedger::new(store)).await;
            })*

            #[tokio::test]
            async fn deposed_epoch_blocks_writes() {
                let (_dir, store) = sqlite();
                super::deposed_epoch_blocks_writes(store).await;
            }

            #[tokio::test]
            async fn import_legacy_sqlite_preserves_all_tables_and_is_idempotent() {
                let (_dir, store) = sqlite();
                super::import_legacy_sqlite_preserves_all_tables_and_is_idempotent(store).await;
            }
        }

        #[tokio::test]
        async fn the_same_rules_hold_on_postgres() {
            let Some(database) = postgres() else { return };
            $($rule(&SqlLedger::new(on_postgres(&database, stringify!($rule)))).await;)*
            deposed_epoch_blocks_writes(on_postgres(&database, "deposed_epoch_blocks_writes")).await;
            import_legacy_sqlite_preserves_all_tables_and_is_idempotent(on_postgres(
                &database,
                "import_legacy_sqlite",
            ))
            .await;
        }
    };
}

rules!(
    making_slot_lifecycle_and_idempotency,
    page_lifecycle_moving_give_and_forget,
    request_claim_and_state_transitions,
    next_seen_is_monotonic_per_account
);
