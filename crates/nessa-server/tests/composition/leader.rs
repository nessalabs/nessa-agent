use super::*;
use nessa_sdk::sessions::SessionStorage;

#[tokio::test]
async fn spec_devrun_002_a_job_of_the_leader_has_the_name_it_was_started_with() {
    let (tell, name) = tokio::sync::oneshot::channel();
    let job = Box::pin(async move {
        tell.send(nessa_telemetry::Run::here().started_by().name())
            .unwrap();
    });
    let jobs = NamedJobs(Arc::new(TermTasks::new()));
    jobs.once("parking", job);
    assert_eq!(name.await.unwrap(), "parking");
}

#[tokio::test]
async fn a_restored_record_image_from_a_later_epoch_still_opens() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    nessa_local_storage::create_directory(&namespace).unwrap();
    let restored = RecordStorage::new(local_records(&namespace))
        .unwrap()
        .fenced(5);
    restored.initialize().await.unwrap();
    restored.shutdown().await.unwrap();
    drop(restored);

    let leader = lead_locally(Some(&namespace), None, Duration::from_secs(3600))
        .await
        .unwrap();
    assert_eq!(leader.epoch().get(), 6);
    let records = leader.record_storage(local_records(&namespace)).unwrap();
    records.initialize().await.unwrap();
    records.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_local_leader_starts_above_its_sql_stores_fences_and_opens_them() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&namespace).unwrap();
    nessa_local_storage::create_directory(&auth).unwrap();
    drop(
        nessa_data::SqlStore::sqlite(
            &auth.join(BROWSER_SESSIONS.file),
            BROWSER_SESSIONS.schema,
            Epoch::new(7).unwrap(),
        )
        .unwrap(),
    );
    drop(
        nessa_data::SqlStore::sqlite(
            &auth.join(SANDBOXES.file),
            SANDBOXES.schema,
            Epoch::new(9).unwrap(),
        )
        .unwrap(),
    );
    std::fs::write(auth.join("browser-sessions.jsonl"), b"{}\n").unwrap();
    let leader = lead_locally(Some(&namespace), Some(&auth), Duration::from_secs(3600))
        .await
        .unwrap();
    assert_eq!(leader.epoch().get(), 10);
    assert_eq!(
        leader.sql(&BROWSER_SESSIONS).unwrap().place,
        auth.join(BROWSER_SESSIONS.file)
    );
    assert!(!auth.join("browser-sessions.jsonl").exists());
}

#[tokio::test]
async fn a_fresh_local_leader_creates_its_auth_directory_before_opening_its_sql_stores() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&namespace).unwrap();
    let leader = lead_locally(Some(&namespace), Some(&auth), Duration::from_secs(3600))
        .await
        .unwrap();
    assert_eq!(
        leader.sql(&BROWSER_SESSIONS).unwrap().place,
        auth.join(BROWSER_SESSIONS.file)
    );
    assert!(auth.join(BROWSER_SESSIONS.file).exists());
    assert_eq!(
        leader.sql(&SANDBOXES).unwrap().place,
        auth.join(SANDBOXES.file)
    );
    assert!(auth.join(SANDBOXES.file).exists());
}

#[tokio::test]
async fn a_damaged_sql_store_stops_the_local_leader_for_good() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    let auth = directory.path().join("auth");
    nessa_local_storage::create_directory(&namespace).unwrap();
    nessa_local_storage::create_directory(&auth).unwrap();
    std::fs::write(auth.join(BROWSER_SESSIONS.file), vec![7_u8; 8192]).unwrap();
    let Err(error) = lead_locally(Some(&namespace), Some(&auth), Duration::from_secs(3600)).await
    else {
        panic!("a damaged store opened");
    };
    assert!(matches!(error, RunError::Dataset(_)), "{error}");
}

#[tokio::test]
async fn an_older_store_generation_is_left_untouched_when_the_local_leader_starts() {
    let directory = tempfile::tempdir().unwrap();
    let namespace = directory.path().join("namespace");
    let conversations = super::super::local_auth::conversation_root(&namespace);
    nessa_local_storage::create_directory(&namespace).unwrap();
    nessa_local_storage::create_directory(&conversations).unwrap();
    nessa_local_storage::create_directory(&local_records(&namespace)).unwrap();
    let metadata_path =
        conversations.join(nessa_conversation_stores::infrastructure::METADATA_FILE);
    nessa_data::local::rusqlite::Connection::open(&metadata_path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE kept (value TEXT);
             INSERT INTO kept (value) VALUES ('saved');
             PRAGMA user_version = 1;",
        )
        .unwrap();
    let existing_records = RecordStorage::new(local_records(&namespace))
        .unwrap()
        .fenced(1);
    existing_records.initialize().await.unwrap();
    existing_records.shutdown().await.unwrap();
    drop(existing_records);

    let leader = lead_locally(Some(&namespace), None, Duration::from_secs(3600))
        .await
        .unwrap();
    assert!(local_records(&namespace).join("records.sqlite3").exists());
    let conn = nessa_data::local::rusqlite::Connection::open(&metadata_path).unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version;", [], |row| row.get(0))
        .unwrap();
    let value: String = conn
        .query_row("SELECT value FROM kept;", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert_eq!(value, "saved");
    drop(conn);

    let records = leader.record_storage(local_records(&namespace)).unwrap();
    records.initialize().await.unwrap();
    records.shutdown().await.unwrap();
}
