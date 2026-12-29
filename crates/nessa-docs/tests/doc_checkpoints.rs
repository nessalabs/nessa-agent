use nessa_docs::{
    application::{compact_and_prune, DocCheckpoints, DocMerge},
    domain::{CheckpointError, CheckpointPolicy, CheckpointRecord, DocId, WriterId},
    infrastructure::{LocalDocCheckpoints, YrsMerge},
    stand_ins::MemoryDocCheckpoints,
};
use nessa_docs_core::edits::Splice;
use tempfile::tempdir;

async fn assert_checkpoint_contract(store: &dyn DocCheckpoints, doc_name: &str) {
    let doc = DocId::new(doc_name);
    assert_eq!(store.latest_checkpoint(&doc).await.unwrap(), None);
    assert_eq!(
        store.list_checkpoints(&doc).await.unwrap(),
        Vec::<u64>::new()
    );

    let invalid = DocId::new("../escape");
    let sample = CheckpointRecord::new(1, vec![1, 2, 3]).unwrap();
    assert_eq!(
        store.write_checkpoint(&invalid, &sample).await,
        Err(CheckpointError::InvalidDocId)
    );
    assert_eq!(
        store.prune_old(&doc, 0).await,
        Err(CheckpointError::InvalidPolicy)
    );

    let policy = CheckpointPolicy::new(25, 5).unwrap();
    let merge = YrsMerge;
    let mut live = merge.open(WriterId::new(1)).unwrap();
    let mut since_checkpoint = 0usize;
    let mut total_pruned = 0usize;

    for edit in 1u64..=260 {
        let line = format!("line-{edit:03}\n");
        let pos = live.text().len();
        live.splice(&[Splice {
            at: pos,
            delete: 0,
            insert: line,
        }])
        .unwrap();
        since_checkpoint += 1;
        if policy.should_checkpoint(since_checkpoint) {
            let snapshot = live.lacking(None).unwrap();
            let record = CheckpointRecord::new(edit, snapshot).unwrap();
            total_pruned += compact_and_prune(store, &doc, &record, policy)
                .await
                .unwrap();
            since_checkpoint = 0;
        }
    }

    let kept = store.list_checkpoints(&doc).await.unwrap();
    assert_eq!(kept, vec![150, 175, 200, 225, 250]);
    assert_eq!(total_pruned, 5);

    let final_snapshot = live.lacking(None).unwrap();
    let final_record = CheckpointRecord::new(260, final_snapshot).unwrap();
    let pruned_last = compact_and_prune(store, &doc, &final_record, policy)
        .await
        .unwrap();
    assert_eq!(pruned_last, 1);
    assert_eq!(
        store.list_checkpoints(&doc).await.unwrap(),
        vec![175, 200, 225, 250, 260]
    );

    let latest = store.latest_checkpoint(&doc).await.unwrap().unwrap();
    assert_eq!(latest.seq(), 260);

    let mut recovered = merge.open(WriterId::new(2)).unwrap();
    recovered.merge(latest.bytes()).unwrap();
    assert_eq!(recovered.text(), live.text());
}

#[test]
fn checkpoint_record_and_policy_validate_bounds() {
    assert_eq!(
        CheckpointRecord::new(0, vec![1]),
        Err(CheckpointError::InvalidSeq)
    );
    assert_eq!(
        CheckpointRecord::new(1, Vec::new()),
        Err(CheckpointError::EmptyPayload)
    );
    assert_eq!(
        CheckpointPolicy::new(0, 5),
        Err(CheckpointError::InvalidPolicy)
    );
    assert_eq!(
        CheckpointPolicy::new(25, 0),
        Err(CheckpointError::InvalidPolicy)
    );
}

#[tokio::test]
async fn memory_checkpoints_compact_and_recover_beyond_250_edits() {
    let store = MemoryDocCheckpoints::default();
    assert_checkpoint_contract(&store, "doc-mem-long").await;
}

#[tokio::test]
async fn local_disk_checkpoints_compact_and_recover_beyond_250_edits() {
    let dir = tempdir().unwrap();
    let store = LocalDocCheckpoints::new(dir.path());
    assert_eq!(
        store
            .write_checkpoint(
                &DocId::new("C:foo"),
                &CheckpointRecord::new(1, vec![1]).unwrap()
            )
            .await,
        Err(CheckpointError::InvalidDocId)
    );
    assert_checkpoint_contract(&store, "doc-local-long").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn local_disk_latest_checkpoint_never_returns_none_during_concurrent_pruning() {
    let dir = tempdir().unwrap();
    let store = std::sync::Arc::new(LocalDocCheckpoints::new(dir.path()));
    let doc = DocId::new("doc-race");
    let policy = CheckpointPolicy::new(1, 1).unwrap();
    store
        .write_checkpoint(&doc, &CheckpointRecord::new(1, vec![1u8; 32]).unwrap())
        .await
        .unwrap();

    let writer_store = store.clone();
    let writer_doc = doc.clone();
    let writer = tokio::spawn(async move {
        for seq in 2u64..=40 {
            let record = CheckpointRecord::new(seq, vec![seq as u8; 32]).unwrap();
            compact_and_prune(writer_store.as_ref(), &writer_doc, &record, policy)
                .await
                .unwrap();
        }
    });

    let reader_store = store.clone();
    let reader_doc = doc.clone();
    let reader = tokio::spawn(async move {
        for _ in 0..80 {
            let found = reader_store.latest_checkpoint(&reader_doc).await.unwrap();
            assert!(
                found.is_some(),
                "latest_checkpoint must not return None while checkpoints remain"
            );
        }
    });

    writer.await.unwrap();
    reader.await.unwrap();
    let latest = store.latest_checkpoint(&doc).await.unwrap().unwrap();
    assert_eq!(latest.seq(), 40);
}
