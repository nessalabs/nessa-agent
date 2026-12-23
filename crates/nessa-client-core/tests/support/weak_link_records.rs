//! The records of one saved session, read from a real store.
use nessa_agent_domain::agent_execution::sessions::{
    ExecutionSessionId, ProviderContext, SessionId,
};
use nessa_agent_engine::agent_execution::{
    providers::ProviderIdentity,
    sessions::{SessionChange, SessionSaveUnit, SessionStorage},
};
use nessa_session_records::{RecordReadStatus, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES};
use nessa_session_store::RecordStorage;
use nessa_sync::replication::{
    domain::{Id, PageRequest, Record, Scope},
    infrastructure::MAX_PAGE_PAYLOAD,
};
use std::path::Path;

const SESSION: &str = "00000000-0000-4000-8000-000000000001";

pub async fn weak_link_records(root: &Path) -> (Scope, Vec<Record>) {
    let storage = RecordStorage::new(root.join("source")).expect("source");
    storage.initialize().await.expect("initialize");
    let session = SessionId::new(SESSION).expect("session");
    let lease = storage.open(session.clone()).await.expect("open");
    let provider = ProviderIdentity::new("provider", "model", "workspace").expect("provider");
    let mut context = ProviderContext::Absent;
    let mut changes = vec![SessionChange::Opened {
        id: session.clone(),
        provider: provider.clone(),
        context: context.clone(),
    }];
    for index in 0..2 {
        let next = ProviderContext::recorded_after(
            ExecutionSessionId::new(format!("{index:04}{}", "x".repeat(240))).expect("context"),
            0,
        );
        changes.push(SessionChange::ProviderContext {
            before: context,
            after: next.clone(),
        });
        context = next;
    }
    lease
        .save_changes(
            lease.load().await.expect("binding").binding().clone(),
            vec![SessionSaveUnit::new(changes).expect("unit")],
        )
        .await
        .expect("save");
    drop(lease);
    let mut source = storage
        .record_source(&session, id("origin"))
        .await
        .expect("source")
        .expect("records");
    let scope = source.scope(id("receiver"), id("epoch"));
    tokio::task::spawn_blocking(move || {
        let target = loop {
            if let RecordReadStatus::Ready(head) = source.bounded_head(&scope).expect("head") {
                break head;
            }
        };
        let mut records = Vec::new();
        let mut after = 0;
        while after < target {
            let request = PageRequest {
                scope: scope.clone(),
                after,
                target,
                max_records: 64,
                max_payload_bytes: MAX_PAGE_PAYLOAD,
                max_record_bytes: MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
            };
            let RecordReadStatus::Ready(page) = source.bounded_page(&request).expect("page") else {
                panic!("the head was ready");
            };
            after = page.records.last().expect("record").position;
            records.extend(page.records);
        }
        (scope, records)
    })
    .await
    .expect("join")
}

fn id(text: &str) -> Id {
    Id::new(text).expect("id")
}
