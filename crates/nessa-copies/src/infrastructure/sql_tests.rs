use super::*;
use nessa_data::{Epoch, SqlStore};

#[tokio::test]
async fn events_excludes_unattributed_rows_by_default_and_enforces_limit() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("copies");
    nessa_local_storage::create_directory(&private).unwrap();
    let store =
        SqlStore::sqlite(&private.join("copies.db"), SCHEMA, Epoch::new(1).unwrap()).unwrap();
    let copies = SqlCopies::new(store.clone());

    store
        .write(|tx| {
            for i in 0..3u64 {
                record(
                    tx,
                    Became {
                        account: Some("acct-a"),
                        artifact: None,
                        asked: Some("on"),
                        was: "off",
                        became: "starting",
                    },
                    Because {
                        by: None,
                        cause: "user",
                        at_ms: 1000 + i,
                    },
                )
                .map_err(|_| SqlError::Unavailable("record".into()))?;
            }
            record(
                tx,
                Became {
                    account: None,
                    artifact: None,
                    asked: Some("on"),
                    was: "off",
                    became: "off",
                },
                Because {
                    by: None,
                    cause: "not_connected",
                    at_ms: 2000,
                },
            )
            .map_err(|_| SqlError::Unavailable("record".into()))?;
            Ok::<(), SqlError>(())
        })
        .unwrap();

    let default_events = copies.events("acct-a").await.unwrap();
    assert_eq!(default_events.len(), 3);
    assert!(default_events
        .iter()
        .all(|e| e.account.as_deref() == Some("acct-a")));

    let limited = copies.events_page("acct-a", 0, 2, false).await.unwrap();
    assert_eq!(limited.len(), 2);

    let admin_events = copies.events_page("acct-a", 0, 10, true).await.unwrap();
    assert_eq!(admin_events.len(), 4);
    assert!(admin_events.iter().any(|e| e.account.is_none()));
}

#[test]
fn schema_has_v2_to_v3_step_for_postgres_events_sequence() {
    let step = SCHEMA
        .steps
        .iter()
        .find(|s| s.from == 2)
        .expect("SCHEMA must include a from: 2 migration step to v3");
    assert!(step.sqlite.contains("PRAGMA user_version = 3"));
    assert!(step
        .postgres
        .contains("CREATE SEQUENCE IF NOT EXISTS events_seq_seq OWNED BY events.seq"));
    assert!(step.postgres.contains("setval('events_seq_seq'"));
    assert!(step
        .postgres
        .contains("ALTER TABLE events ALTER COLUMN seq SET DEFAULT nextval('events_seq_seq')"));
}
