use super::*;

async fn save_opening(storage: &RecordStorage, name: &str) -> Result<(), StorageError> {
    let id = SessionId::new(name).unwrap();
    let lease = storage.open(id.clone()).await?;
    let binding = lease.load().await?.binding().clone();
    let unit = SessionSaveUnit::new(vec![opening(&id).0]).unwrap();
    lease.save_changes(binding, vec![unit]).await.map(|_| ())
}

fn damaged(good: &[u8]) -> Vec<u8> {
    const CHANGE_COUNTER: usize = 27;
    const PAGE: usize = 4096;
    let mut bad = good.to_vec();
    bad[CHANGE_COUNTER] = bad[CHANGE_COUNTER].wrapping_add(1);
    bad[PAGE..].fill(0xff);
    bad
}

async fn stop_by_damage(storage: &RecordStorage, file: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    let good = std::fs::read(file).unwrap();
    let bad = damaged(&good);
    std::fs::write(file, &bad).unwrap();
    for name in ["damaged-1", "damaged-2", "damaged-3"] {
        assert!(save_opening(storage, name).await.is_err());
    }
    (good, bad)
}

#[tokio::test]
async fn spec_storerec_004_the_records_work_again_after_a_fault_that_stopped_them() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
    let file = directory.path().join("sessions").join(RECORDS_FILE);
    save_opening(&storage, "saved").await.unwrap();
    let held = SessionId::new("held").unwrap();
    let lease = storage.open(held.clone()).await.unwrap();
    let binding = lease.load().await.unwrap().binding().clone();

    let (good, bad) = stop_by_damage(&storage, &file).await;
    assert_eq!(std::fs::read(&file).unwrap(), bad, "damage is left alone");
    std::fs::write(&file, &good).unwrap();

    let chats = (0..16).map(|chat| {
        let storage = storage.clone();
        tokio::spawn(async move { save_opening(&storage, &format!("new-{chat}")).await })
    });
    for chat in chats.collect::<Vec<_>>() {
        chat.await.unwrap().unwrap();
    }
    let unit = SessionSaveUnit::new(vec![opening(&held).0]).unwrap();
    let receipt = lease.save_changes(binding, vec![unit]).await.unwrap();
    assert_eq!(receipt.units(), 1);
    for name in ["saved", "held", "new-0", "new-15"] {
        let id = SessionId::new(name).unwrap();
        assert!(
            storage.read_committed(id).await.unwrap().is_some(),
            "{name}"
        );
    }
    drop(lease);
    storage.shutdown().await.unwrap();
    assert!(save_opening(&storage, "after-shutdown").await.is_err());
}

#[tokio::test]
async fn spec_storerec_004_a_record_file_that_is_gone_is_not_started_over() {
    for empty in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
        let file = directory.path().join("sessions").join(RECORDS_FILE);
        save_opening(&storage, "saved").await.unwrap();
        let (good, _) = stop_by_damage(&storage, &file).await;
        if empty {
            std::fs::write(&file, b"").unwrap();
        } else {
            std::fs::remove_file(&file).unwrap();
        }
        assert!(matches!(
            save_opening(&storage, "new").await,
            Err(StorageError::Store(_))
        ));
        assert_eq!(
            std::fs::metadata(&file).map(|file| file.len()).ok(),
            empty.then_some(0)
        );
        std::fs::write(&file, &good).unwrap();
        save_opening(&storage, "new").await.unwrap();
        let saved = SessionId::new("saved").unwrap();
        assert!(storage.read_committed(saved).await.unwrap().is_some());
    }
}

#[tokio::test]
async fn spec_storerec_006_each_save_is_asked_through_the_drive_cache() {
    let directory = tempfile::tempdir().unwrap();
    let mut storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    assert!(storage.sqlite_options().flush_drive_cache);
    save_opening(&storage, "saved").await.unwrap();
}
