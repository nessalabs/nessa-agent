use super::leader::{Leader, LIVE_DOCS};
use crate::conversation::application::ConversationAccessPolicyEvaluator;
use nessa_artifacts::application::ArtifactStore;
use nessa_chat_artifacts::MAX_DOCUMENT_BYTES;
use nessa_docs::{
    application::{keep_tended, CellWorker, DocPorts, LiveDocs},
    domain::WorkerId,
    infrastructure::{follow_removals, ArtifactVersions, OsDraws, SqlDocLog, YrsMerge},
};
use nessa_gateway_cloud::live_docs::ArtifactAccess;
use nessa_gateway_host::env::CellWorkerSettings;
use nessa_timer::SystemWallClock;
use std::{sync::Arc, time::Duration};

const CELL_LEASE_TTL_MS: u64 = 30_000;
const CELL_LEASE_RENEW_EVERY: Duration = Duration::from_secs(10);

pub(super) fn open(
    leader: &Leader,
    store: &ArtifactStore,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    cell_worker: Option<&CellWorkerSettings>,
) -> Option<Arc<LiveDocs>> {
    let log = leader.sql(&LIVE_DOCS)?;
    let clock = Arc::new(SystemWallClock);
    let mut sql_log = SqlDocLog::new(log.store, Arc::new(OsDraws));
    if let Some(settings) = cell_worker {
        match WorkerId::new(settings.worker_id.clone()) {
            Ok(id) => {
                let guarded_log = Arc::new(sql_log.with_lease_guard(id.clone(), clock.clone()));
                match CellWorker::new(
                    id,
                    settings.shard_index,
                    settings.shard_count,
                    CELL_LEASE_TTL_MS,
                    guarded_log.clone(),
                    clock.clone(),
                ) {
                    Ok(worker) => {
                        let worker = Arc::new(worker);
                        tracing::info!(
                            worker_id = %settings.worker_id,
                            shard = settings.shard_index,
                            shards = settings.shard_count,
                            "live_docs cell worker shard active"
                        );
                        let renewing = worker.clone();
                        leader.scheduler().spawn(
                            "live_docs_cell_leases",
                            Box::pin(async move {
                                loop {
                                    nessa_timer::clock::sleep(CELL_LEASE_RENEW_EVERY).await;
                                    let (renewed, evicted) = renewing.renew_all().await;
                                    if !evicted.is_empty() {
                                        tracing::warn!(
                                            renewed,
                                            evicted = evicted.len(),
                                            "live_docs cell worker lost room leases during renewal"
                                        );
                                    }
                                }
                            }),
                        );
                        let docs = Arc::new(
                            LiveDocs::new(DocPorts {
                                merge: Arc::new(YrsMerge),
                                log: guarded_log,
                                versions: Arc::new(ArtifactVersions::new(store.clone())),
                                access: Arc::new(ArtifactAccess::new(store.clone(), policy)),
                                clock,
                                document_bytes: MAX_DOCUMENT_BYTES,
                            })
                            .with_cell_worker(worker),
                        );
                        let tended = Box::pin(keep_tended(docs.clone()));
                        leader.scheduler().spawn("live_docs", tended);
                        let removals = Box::pin(follow_removals(docs.clone(), store.removals()));
                        leader.scheduler().spawn("live_docs_removals", removals);
                        return Some(docs);
                    }
                    Err(error) => {
                        tracing::warn!(
                            worker_id = %settings.worker_id,
                            shard = settings.shard_index,
                            shards = settings.shard_count,
                            ?error,
                            "ignoring invalid live_docs cell worker settings"
                        );
                        let log = leader.sql(&LIVE_DOCS)?;
                        sql_log = SqlDocLog::new(log.store, Arc::new(OsDraws));
                    }
                }
            }
            Err(error) => {
                tracing::warn!(
                    worker_id = %settings.worker_id,
                    shard = settings.shard_index,
                    shards = settings.shard_count,
                    ?error,
                    "ignoring invalid live_docs cell worker settings"
                );
            }
        }
    }
    let docs = Arc::new(LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: Arc::new(sql_log),
        versions: Arc::new(ArtifactVersions::new(store.clone())),
        access: Arc::new(ArtifactAccess::new(store.clone(), policy)),
        clock,
        document_bytes: MAX_DOCUMENT_BYTES,
    }));
    let tended = Box::pin(keep_tended(docs.clone()));
    leader.scheduler().spawn("live_docs", tended);
    let removals = Box::pin(follow_removals(docs.clone(), store.removals()));
    leader.scheduler().spawn("live_docs_removals", removals);
    Some(docs)
}

#[cfg(test)]
#[path = "../../tests/unit/live_docs.rs"]
mod tests;
