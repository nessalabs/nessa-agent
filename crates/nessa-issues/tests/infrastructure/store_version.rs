use super::*;
use nessa_data::local::rusqlite::Connection;
use std::fs;

fn older(path: &Path, version: i64, row: &str) {
    drop(nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew).unwrap());
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(&format!(
            "CREATE TABLE kept (id TEXT NOT NULL); INSERT INTO kept VALUES ('{row}'); PRAGMA user_version = {version};"
        ))
        .unwrap();
}

fn kept(path: &Path) -> String {
    Connection::open(path)
        .unwrap()
        .query_row("SELECT id FROM kept", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn spec_saved_004_version_4_is_never_started_again() {
    assert!(!super::schema().unwrap().starts_again(4));
}

#[test]
fn an_older_store_is_started_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    older(&path, 2, "first");

    let (store, reset) = LocalIssueStore::open_or_reset(&path).unwrap();
    assert!(reset);
    drop(store);
    let no_kept = Connection::open(&path)
        .unwrap()
        .query_row("SELECT id FROM kept", [], |row| row.get::<_, String>(0));
    assert!(no_kept.is_err());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let (_reopened, again) = LocalIssueStore::open_or_reset(&path).unwrap();
    assert!(!again);
}

#[test]
fn a_restored_store_gets_a_new_incarnation() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    let read = |path: &Path| -> String {
        Connection::open(path)
            .unwrap()
            .query_row(
                "SELECT value FROM store_meta WHERE key = 'incarnation'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    drop(LocalIssueStore::open(&path).unwrap());
    let before = read(&path);
    LocalIssueStore::renew_incarnation(&path).unwrap();
    let after = read(&path);
    assert_eq!(after.len(), 32);
    assert_ne!(before, after);
}

#[test]
fn a_newer_store_is_refused_and_left_where_it_is() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    older(&path, 99, "newer");

    let refused = LocalIssueStore::open_or_reset(&path);
    assert!(matches!(refused, Err(OpenError::Version { found: 99, .. })));
    assert_eq!(kept(&path), "newer");
}
