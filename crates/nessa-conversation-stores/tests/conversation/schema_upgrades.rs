use crate::infrastructure::{
    ConversationStoreOpenError, LocalChannelStore, LocalConversationStore, CHANNELS_FILE,
    METADATA_FILE,
};
use nessa_data::local::rusqlite::Connection;
use nessa_data::local::OpenError;
use std::path::Path;

const RETIRED_DEFAULTS: &str = "\
    CREATE TABLE default_coordinators (coordinator TEXT PRIMARY KEY) STRICT;\
    CREATE TABLE default_coordinator_replacements (retired TEXT PRIMARY KEY) STRICT;";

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

fn write_at(path: &Path, version: i64) {
    drop(nessa_local_storage::open(path, nessa_local_storage::OpenMode::OpenOrCreate).unwrap());
    Connection::open(path)
        .unwrap()
        .execute_batch(&format!(
            "CREATE TABLE kept (value TEXT); INSERT INTO kept VALUES ('here'); PRAGMA user_version = {version};"
        ))
        .unwrap();
}

#[test]
fn an_unreached_older_metadata_or_channels_file_is_refused_and_leaves_folder_untouched() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let sessions = root.join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let records = sessions.join("records.sqlite3");
    std::fs::write(&records, b"kept-records").unwrap();

    let metadata = root.join(METADATA_FILE);
    write_at(&metadata, 26);
    let metadata_before = std::fs::read(&metadata).unwrap();
    assert!(matches!(
        LocalConversationStore::open(&metadata),
        Err(ConversationStoreOpenError::Metadata(OpenError::Version {
            found: 26,
            ..
        }))
    ));
    assert_eq!(std::fs::read(&metadata).unwrap(), metadata_before);
    assert_eq!(std::fs::read(&records).unwrap(), b"kept-records");

    let channels = root.join(CHANNELS_FILE);
    write_at(&channels, 13);
    let channels_before = std::fs::read(&channels).unwrap();
    assert!(matches!(
        LocalChannelStore::open(&channels),
        Err(OpenError::Version { found: 13, .. })
    ));
    assert_eq!(std::fs::read(&channels).unwrap(), channels_before);
    assert_eq!(std::fs::read(&records).unwrap(), b"kept-records");
}

#[test]
fn a_channels_file_an_upgrade_reaches_keeps_its_folder_and_its_rows() {
    for retired in ["", RETIRED_DEFAULTS] {
        keeps_version_14(retired);
    }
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
