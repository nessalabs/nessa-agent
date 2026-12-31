use super::*;
use crate::infrastructure::{LocalChannelStore, LocalConversationStore};
use nessa_data::local::rusqlite::Connection;

fn version(schema: Result<Schema, OpenError>) -> i64 {
    i64::from(schema.unwrap().version())
}

fn write_at(path: &Path, version: i64) {
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(&format!(
            "CREATE TABLE kept (value TEXT); PRAGMA user_version = {version};"
        ))
        .unwrap();
}

fn folder() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("sessions")).unwrap();
    std::fs::write(root.join("sessions").join("records.sqlite3"), b"old").unwrap();
    (directory, root)
}

fn metadata() -> i64 {
    version(super::super::store::schema())
}

fn channels() -> i64 {
    version(super::super::channels_schema::schema())
}

#[test]
fn an_older_metadata_file_starts_the_whole_folder_again() {
    let (_directory, root) = folder();
    write_at(&root.join(METADATA_FILE), 26);
    write_at(&root.join(CHANNELS_FILE), channels());
    assert!(reset_older_stores(&root).unwrap());
    assert!(
        !root.exists(),
        "the folder and its session records are gone"
    );
    assert!(!aside(&root).unwrap().exists());
}

#[test]
fn an_older_channels_file_alone_starts_the_folder_again() {
    let (_directory, root) = folder();
    write_at(&root.join(CHANNELS_FILE), 13);
    assert!(reset_older_stores(&root).unwrap());
    assert!(!root.exists());
}

#[test]
fn a_newer_file_leaves_everything_even_beside_an_older_one() {
    let (_directory, root) = folder();
    write_at(&root.join(METADATA_FILE), metadata() + 1);
    write_at(&root.join(CHANNELS_FILE), 13);
    assert!(!reset_older_stores(&root).unwrap());
    assert!(root.join(METADATA_FILE).is_file());
    assert!(root.join(CHANNELS_FILE).is_file());
    assert!(root.join("sessions").join("records.sqlite3").is_file());
}

#[test]
fn current_or_absent_files_are_kept() {
    let (_directory, root) = folder();
    write_at(&root.join(METADATA_FILE), metadata());
    assert!(!reset_older_stores(&root).unwrap());
    assert!(root.join(METADATA_FILE).is_file());
    assert!(root.join("sessions").join("records.sqlite3").is_file());
    let missing = root.with_file_name("never-made");
    assert!(!reset_older_stores(&missing).unwrap());
}

#[test]
fn spec_saved_004_the_first_kept_versions_are_never_started_again() {
    assert!(!super::super::store::schema().unwrap().starts_again(27));
    assert!(!super::super::channels_schema::schema()
        .unwrap()
        .starts_again(14));
}

#[test]
fn a_folder_left_aside_by_a_stopped_start_is_removed() {
    let (_directory, root) = folder();
    let left = aside(&root).unwrap();
    std::fs::create_dir(&left).unwrap();
    std::fs::write(left.join(METADATA_FILE), b"old").unwrap();
    assert!(!reset_older_stores(&root).unwrap());
    assert!(!left.exists());
    assert!(root.join("sessions").join("records.sqlite3").is_file());
}

#[test]
fn versions_25_and_26_start_again_at_the_current_version() {
    for before in [25, 26] {
        let (_directory, root) = folder();
        let path = root.join(METADATA_FILE);
        write_at(&path, before);
        assert!(reset_older_stores(&root).unwrap());
        nessa_local_storage::create_directory(&root).unwrap();
        drop(LocalConversationStore::open(&path).unwrap());
        let version: i64 = Connection::open(path)
            .unwrap()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, metadata());
    }
}

const RETIRED_DEFAULTS: &str = "\
    CREATE TABLE default_coordinators (coordinator TEXT PRIMARY KEY) STRICT;\
    CREATE TABLE default_coordinator_replacements (retired TEXT PRIMARY KEY) STRICT;";

#[test]
fn a_channels_file_an_upgrade_reaches_keeps_its_folder_and_its_rows() {
    for retired in ["", RETIRED_DEFAULTS] {
        keeps_version_14(retired);
    }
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

fn keeps_version_14(retired: &str) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join(CHANNELS_FILE);
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    Connection::open(&path)
        .unwrap()
        .execute_batch(&format!(
            "{}{retired}INSERT INTO conversation_reply_styles (conversation, role, style, job) \
             VALUES ('chat', 'coordinator', 'plain', 'its job');",
            include_str!("channels_14.sql")
        ))
        .unwrap();
    assert!(!reset_older_stores(&root).unwrap());
    assert!(path.is_file());
    drop(LocalChannelStore::open(&path).unwrap());
    let upgraded = Connection::open(&path).unwrap();
    let kept: (String, Option<String>) = upgraded
        .query_row(
            "SELECT job, steps FROM conversation_reply_styles WHERE conversation = 'chat'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(kept, ("its job".to_owned(), None));
    let fresh = root.join("fresh.sqlite3");
    drop(LocalChannelStore::open(&fresh).unwrap());
    assert_eq!(shape(&upgraded), shape(&Connection::open(fresh).unwrap()));
}

#[test]
fn spec_sidechat_004_version_27_gains_side_chats_and_keeps_its_chats() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join(METADATA_FILE);
    drop(nessa_local_storage::open(&path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    Connection::open(&path)
        .unwrap()
        .execute_batch(&format!(
            "{}INSERT INTO catalogue_owners (organization_id, owner_kind, owner_id, head) \
             VALUES ('org', 'person', 'me', 1); \
             INSERT INTO conversations (id, organization_id, owner_kind, owner_id, creator_surface, \
             creator_id, creation_action, creation_requested_at_ms, agent, model, approval_mode, \
             creation_revision, change_revision, creation_owner_kind, creation_owner_id) \
             VALUES ('kept', 'org', 'person', 'me', 's', 'me', 'a', 1, 'claude', 'm', 'ask', 1, 1, \
             'person', 'me');",
            include_str!("metadata_27.sql")
        ))
        .unwrap();
    assert!(!reset_older_stores(&root).unwrap());
    drop(LocalConversationStore::open(&path).unwrap());
    let upgraded = Connection::open(&path).unwrap();
    let kept: (String, Option<String>) = upgraded
        .query_row("SELECT id, side_of FROM conversations", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(kept, ("kept".to_owned(), None));
    let fresh = root.join("fresh.sqlite3");
    drop(LocalConversationStore::open(&fresh).unwrap());
    assert_eq!(shape(&upgraded), shape(&Connection::open(fresh).unwrap()));
}
