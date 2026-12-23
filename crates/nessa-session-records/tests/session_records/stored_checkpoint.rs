//! A transcript fold whose records come from a real store.

use super::TranscriptFold;
use nessa_agent_engine::agent_execution::sessions::{LeaseRecord, SessionChange, SessionSnapshot};
use nessa_sync::replication::domain::Id;

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

/// As `checkpoint_fixture`, with `leases` saved after the opening and
/// its inputs: every lease record the stream holds, of which the state's
/// lease keeps only the latest lease's.
pub(super) fn checkpoint_fixture_with_leases(
    state: SessionSnapshot,
    leases: Vec<LeaseRecord>,
) -> TranscriptFold {
    std::thread::spawn(move || {
        use crate::MAX_PHYSICAL_RECORD_PAYLOAD_BYTES;
        use nessa_agent_engine::agent_execution::sessions::{SessionSaveUnit, SessionStorage};
        use nessa_session_store::RecordStorage;
        use nessa_sync::replication::{
            application::RecordSource, domain::PageRequest, infrastructure::MAX_PAGE_PAYLOAD,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let directory = tempfile::tempdir().unwrap();
            let storage = RecordStorage::new(directory.path().join("records")).unwrap();
            let session = state.id.clone();
            let lease = storage.open(session.clone()).await.unwrap();
            let opening = SessionChange::Opened {
                id: session.clone(),
                provider: state.provider.clone(),
                context: state.provider_context.clone(),
            };
            let units = std::iter::once(opening)
                .chain(
                    state
                        .invocations
                        .iter()
                        .cloned()
                        .map(|record| SessionChange::InputAccepted(Box::new(record))),
                )
                .chain(leases.into_iter().map(SessionChange::Lease))
                .map(|change| SessionSaveUnit::new(vec![change]).unwrap())
                .collect();
            let binding = lease.load().await.unwrap().binding().clone();
            lease.save_changes(binding, units).await.unwrap();
            let source = storage
                .record_source(&session, id("origin"))
                .await
                .unwrap()
                .unwrap();
            let fold = tokio::task::spawn_blocking(move || {
                let mut source = source;
                let scope = source.scope(id("receiver"), id("access"));
                let head = source.head(&scope).unwrap();
                let mut fold = TranscriptFold::new(scope.clone()).unwrap();
                let mut after = 0;
                while after < head {
                    let page = source
                        .page(&PageRequest {
                            scope: scope.clone(),
                            after,
                            target: head,
                            max_records: 64,
                            max_payload_bytes: MAX_PAGE_PAYLOAD,
                            max_record_bytes: MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
                        })
                        .unwrap();
                    assert!(!page.records.is_empty());
                    after = page.records.last().unwrap().position;
                    fold.apply(&page.records).unwrap();
                }
                drop(source);
                fold
            })
            .await
            .unwrap();
            assert_eq!(fold.snapshot(), Some(&state));
            drop(lease);
            storage.shutdown().await.unwrap();
            fold
        })
    })
    .join()
    .unwrap()
}
