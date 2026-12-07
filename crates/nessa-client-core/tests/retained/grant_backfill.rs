use super::*;
use crate::read_only_sync::infrastructure::cache::fixtures::{
    cache_path, plan, source_records, FixedClock,
};
use nessa_sync::replication::application::ReplicaStore;

struct Still;
impl super::super::super::MonotonicClock for Still {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

async fn granted() -> (
    tempfile::TempDir,
    RetainedCache,
    super::super::super::Scope,
    Vec<nessa_sync::replication::domain::Record>,
) {
    let root = tempfile::tempdir().unwrap();
    let (scope, mut records) = source_records(root.path()).await;
    let rest = records.split_off(1);
    let mut cache = RetainedCache::open(
        &cache_path(root.path(), "product-backfill.sqlite3"),
        Arc::new(FixedClock),
        Arc::new(Still),
    )
    .unwrap();
    cache.cache.apply(plan(&scope, 0, records)).unwrap();
    commit_grant(&mut cache, &scope, 1);
    (root, cache, scope, rest)
}

fn commit_grant(cache: &mut RetainedCache, scope: &super::super::super::Scope, revision: i64) {
    cache
        .cache
        .commit_grant_entries(
            scope.receiver().as_str(),
            "grant-log",
            revision as u64,
            &[(
                scope.stream().as_str().to_owned(),
                false,
                Some("{}".to_owned()),
                revision,
            )],
        )
        .unwrap();
}

fn receive(
    cache: &mut RetainedCache,
    pending: PendingPage,
    fetched: Result<Fetched, ReadFailure>,
    lifetime: &ReadStop,
) -> Result<Option<(String, CopyStop)>, ReadFailure> {
    thread::scope(|threads| {
        let (sender, reply) = mpsc::sync_channel(1);
        assert!(sender
            .try_send(WorkerReply::Read(Box::new((pending, fetched))))
            .is_ok());
        ProductBackfill {
            stop: ReadStop::new(),
            worker: threads.spawn(|| {}),
            request: None,
            reply,
            pending: true,
        }
        .receive(cache, lifetime, None)
    })
}

#[tokio::test]
async fn product_page_uses_the_exact_current_grant_and_checkpoint() {
    let (_root, mut cache, scope, records) = granted().await;
    let head = records.last().unwrap().position;
    let original = cache.prepare_grant_page(&scope).unwrap().unwrap();
    let old = Page {
        request: original.request.for_target(head),
        records: records.clone(),
    };

    commit_grant(&mut cache, &scope, 2);
    let lifetime = ReadStop::new();
    assert_eq!(
        receive(&mut cache, original, Ok(Fetched::Page(old)), &lifetime),
        Ok(Some((scope.stream().as_str().to_owned(), CopyStop::More)))
    );
    let current = cache.prepare_grant_page(&scope).unwrap().unwrap();
    assert_eq!(current.request.after, 1);

    let first = records.into_iter().next().unwrap();
    let committed = first.position;
    let page = Page {
        request: current.request.for_target(head),
        records: vec![first],
    };
    let expected = if committed < head {
        CopyStop::More
    } else {
        CopyStop::Held
    };
    assert_eq!(
        receive(&mut cache, current, Ok(Fetched::Page(page)), &lifetime),
        Ok(Some((scope.stream().as_str().to_owned(), expected)))
    );
    assert_eq!(
        cache
            .prepare_grant_page(&scope)
            .unwrap()
            .unwrap()
            .request
            .after,
        committed
    );
}

#[tokio::test]
async fn product_copy_ignores_an_old_error_and_forwards_a_current_reset() {
    let (_root, mut cache, scope, _) = granted().await;
    let old = cache.prepare_grant_page(&scope).unwrap().unwrap();
    commit_grant(&mut cache, &scope, 2);
    let lifetime = ReadStop::new();
    assert_eq!(
        receive(&mut cache, old, Err(ReadFailure::ResetRequired), &lifetime),
        Ok(None)
    );
    let current = cache.prepare_grant_page(&scope).unwrap().unwrap();
    assert_eq!(
        receive(
            &mut cache,
            current,
            Err(ReadFailure::ResetRequired),
            &lifetime
        ),
        Err(ReadFailure::ResetRequired)
    );
}
