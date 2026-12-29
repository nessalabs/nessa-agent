use nessa_artifacts_s3::S3DocCheckpoints;
use nessa_aws::{s3::S3Bucket, AwsKeys, SecretValue, StaticKeys};
use nessa_docs::{
    application::{compact_and_prune, DocCheckpoints, DocMerge},
    domain::{CheckpointError, CheckpointPolicy, CheckpointRecord, DocId, WriterId},
    infrastructure::YrsMerge,
};
use nessa_docs_core::edits::Splice;
use std::{sync::Arc, time::Duration};

fn floci_bucket(endpoint: &str, name: &str) -> Arc<S3Bucket> {
    let creds = Arc::new(StaticKeys(AwsKeys {
        access_key: "test".into(),
        secret_key: SecretValue::new("test"),
        session_token: None,
        expires_at_ms: None,
    }));
    Arc::new(
        S3Bucket::new(
            name,
            "us-east-1",
            Some(endpoint),
            creds,
            Duration::from_secs(15),
        )
        .unwrap(),
    )
}

#[test]
fn s3_checkpoint_key_format_and_validation() {
    let bucket = floci_bucket("http://127.0.0.1:4566", "nessa-unit");
    let store = S3DocCheckpoints::with_prefix(bucket, "/checkpoints/");
    let doc = DocId::new("doc-42");
    assert_eq!(
        store.key_for(&doc, 250).unwrap(),
        "checkpoints/doc-42/c00000000000000000250.yrs"
    );
    assert_eq!(
        store.key_for(&DocId::new("../bad"), 1),
        Err(CheckpointError::InvalidDocId)
    );
    assert_eq!(store.key_for(&doc, 0), Err(CheckpointError::InvalidSeq));
}

#[tokio::test(flavor = "multi_thread")]
async fn floci_s3_checkpoints_compact_prune_and_recover_beyond_250_edits() {
    let Ok(endpoint) = std::env::var("NESSA_FLOCI_ENDPOINT") else {
        return;
    };
    let bucket_name = format!("nessa-ckpt-test-{}", std::process::id());
    let bucket = floci_bucket(&endpoint, &bucket_name);
    bucket.create_bucket().await.unwrap();
    let store = S3DocCheckpoints::new(bucket);

    let doc = DocId::new("doc-s3-long");
    let policy = CheckpointPolicy::new(25, 5).unwrap();
    let merge = YrsMerge;
    let mut live = merge.open(WriterId::new(1)).unwrap();
    let mut since = 0usize;

    for edit in 1u64..=260 {
        let line = format!("s3-line-{edit:03}\n");
        let pos = live.text().len();
        live.splice(&[Splice {
            at: pos,
            delete: 0,
            insert: line,
        }])
        .unwrap();
        since += 1;
        if policy.should_checkpoint(since) {
            let record = CheckpointRecord::new(edit, live.lacking(None).unwrap()).unwrap();
            compact_and_prune(&store, &doc, &record, policy)
                .await
                .unwrap();
            since = 0;
        }
    }

    let final_record = CheckpointRecord::new(260, live.lacking(None).unwrap()).unwrap();
    compact_and_prune(&store, &doc, &final_record, policy)
        .await
        .unwrap();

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
