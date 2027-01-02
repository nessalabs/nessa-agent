use super::*;
use nessa_data::local::rusqlite::Connection;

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

fn shape(connection: &Connection) -> Vec<(String, String, String, i64, i64)> {
    connection
        .prepare(
            "SELECT t.name, c.name, c.type, c.\"notnull\", c.pk FROM sqlite_schema t \
             JOIN pragma_table_info(t.name) c WHERE t.type = 'table' ORDER BY t.name, c.cid",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

#[test]
fn an_older_unreached_store_is_refused_and_left_where_it_is() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    older(&path, 2, "first");

    let refused = LocalIssueStore::open(&path);
    assert!(matches!(
        refused,
        Err(OpenError::Version {
            found: 2,
            expected: 10
        })
    ));
    assert_eq!(kept(&path), "first");
}

#[test]
fn spec_saved_004_version_4_upgrades_to_current_and_matches_fresh_shape() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("issues.sqlite3");
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    Connection::open(&path)
        .unwrap()
        .execute_batch(&format!(
            "{}\
             INSERT INTO issue_meta (organization_id, owner_kind, owner_id, change_seq) \
             VALUES ('org', 'person', 'me', 1); \
             INSERT INTO issues (id, organization_id, owner_kind, owner_id, number, project, \
             title, description, status, priority, labels, external, created_by_kind, created_by, \
             created_at, updated_at, version, change_seq) \
             VALUES ('iss-1', 'org', 'person', 'me', 1, 'proj', 'Kept issue', 'Body', 'todo', \
             'none', '[]', '[]', 'person', 'me', 100, 100, 1, 1);",
            include_str!("issues_4.sql")
        ))
        .unwrap();

    drop(LocalIssueStore::open(&path).unwrap());
    let upgraded = Connection::open(&path).unwrap();
    let version: i64 = upgraded
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 10);
    let title: String = upgraded
        .query_row("SELECT title FROM issues WHERE id = 'iss-1'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(title, "Kept issue");

    let fresh = root.join("fresh.sqlite3");
    drop(LocalIssueStore::open(&fresh).unwrap());
    assert_eq!(shape(&upgraded), shape(&Connection::open(fresh).unwrap()));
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

    let refused = LocalIssueStore::open(&path);
    assert!(matches!(refused, Err(OpenError::Version { found: 99, .. })));
    assert_eq!(kept(&path), "newer");
}
