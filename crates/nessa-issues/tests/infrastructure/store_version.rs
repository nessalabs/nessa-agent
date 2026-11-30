use super::*;
use nessa_local_database::rusqlite::Connection;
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
fn an_older_store_is_kept_beside_a_new_one_that_opens() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    older(&path, 2, "first");

    let (_store, aside) = LocalIssueStore::open_or_set_aside(&path).unwrap();
    let aside = aside.unwrap();
    assert_eq!(aside, root.join("issues.v2.sqlite3"));
    assert_eq!(kept(&aside), "first");
    drop(_store);
    let (_reopened, again) = LocalIssueStore::open_or_set_aside(&path).unwrap();
    assert_eq!(again, None);
    drop(_reopened);

    fs::remove_file(&path).unwrap();
    older(&path, 2, "second");
    let (_store, aside) = LocalIssueStore::open_or_set_aside(&path).unwrap();
    let aside = aside.unwrap();
    assert_eq!(aside, root.join("issues.v2-1.sqlite3"));
    assert_eq!(kept(&aside), "second");
    assert_eq!(kept(&root.join("issues.v2.sqlite3")), "first");
}

#[test]
fn a_newer_store_is_refused_and_left_where_it_is() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    older(&path, 99, "newer");

    let refused = LocalIssueStore::open_or_set_aside(&path);
    assert!(matches!(refused, Err(OpenError::Version { found: 99, .. })));
    assert_eq!(kept(&path), "newer");
}
