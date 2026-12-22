use super::*;
use crate::infrastructure::LocalConversationStore;
use nessa_local_database::rusqlite::Connection;

const FIRST_CARRIED: i64 = 24;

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
    version(super::super::channels::schema())
}

#[test]
fn an_older_metadata_file_starts_the_whole_folder_again() {
    let (_directory, root) = folder();
    write_at(&root.join(METADATA_FILE), FIRST_CARRIED - 1);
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
    write_at(&root.join(CHANNELS_FILE), channels() - 1);
    assert!(reset_older_stores(&root).unwrap());
    assert!(!root.exists());
}

#[test]
fn a_newer_file_leaves_everything_even_beside_an_older_one() {
    let (_directory, root) = folder();
    write_at(&root.join(METADATA_FILE), metadata() + 1);
    write_at(&root.join(CHANNELS_FILE), channels() - 1);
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
fn a_store_with_a_step_forward_keeps_the_folder() {
    for from in [24, 25] {
        let (_directory, root) = folder();
        write_at(&root.join(METADATA_FILE), from);
        write_at(&root.join(CHANNELS_FILE), channels());
        assert!(!reset_older_stores(&root).unwrap(), "version {from}");
        assert!(root.join(METADATA_FILE).is_file());
        assert!(root.join("sessions").join("records.sqlite3").is_file());
    }
}

#[test]
fn a_store_older_than_every_step_resets_to_the_current_version() {
    let (_directory, root) = folder();
    let path = root.join(METADATA_FILE);
    write_at(&path, FIRST_CARRIED - 1);
    assert!(reset_older_stores(&root).unwrap());
    nessa_local_storage::create_directory(&root).unwrap();
    drop(LocalConversationStore::open(&path).unwrap());
    let version: i64 = Connection::open(path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, metadata());
}
