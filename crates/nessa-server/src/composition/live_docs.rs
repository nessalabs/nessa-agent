use super::aws;
use super::leader::{Leader, LIVE_DOCS};
use crate::conversation::application::ConversationAccessPolicyEvaluator;
use nessa_artifacts::application::ArtifactStore;
use nessa_artifacts_s3::S3DocCheckpoints;
use nessa_chat_artifacts::MAX_DOCUMENT_BYTES;
use nessa_deployment::application::each_run;
use nessa_docs::{
    application::{keep_cell_leases, keep_tended, CellWorker, DocCheckpoints, DocPorts, LiveDocs},
    domain::WorkerId,
    infrastructure::{
        follow_removals_with_reconcile, ArtifactVersions, OsDraws, SqlDocLog, YrsMerge,
    },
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
    let (sql_log, worker) = match cell_worker {
        Some(settings) => match WorkerId::new(settings.worker_id.clone()) {
            Ok(id) => {
                let guarded_log = Arc::new(
                    SqlDocLog::new(log.store, Arc::new(OsDraws))
                        .with_lease_guard(id.clone(), clock.clone()),
                );
                match CellWorker::new(
                    id,
                    settings.shard_index,
                    settings.shard_count,
                    CELL_LEASE_TTL_MS,
                    guarded_log.clone(),
                    clock.clone(),
                ) {
                    Ok(worker) => {
                        tracing::info!(
                            worker_id = %settings.worker_id,
                            shard = settings.shard_index,
                            shards = settings.shard_count,
                            "live_docs cell worker shard active"
                        );
                        (guarded_log, Some(Arc::new(worker)))
                    }
                    Err(error) => {
                        tracing::warn!(
                            worker_id = %settings.worker_id,
                            shard = settings.shard_index,
                            shards = settings.shard_count,
                            ?error,
                            "ignoring invalid live_docs cell worker settings"
                        );
                        let fallback = leader.sql(&LIVE_DOCS)?;
                        (
                            Arc::new(SqlDocLog::new(fallback.store, Arc::new(OsDraws))),
                            None,
                        )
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
                (Arc::new(SqlDocLog::new(log.store, Arc::new(OsDraws))), None)
            }
        },
        None => (Arc::new(SqlDocLog::new(log.store, Arc::new(OsDraws))), None),
    };
    let checkpoints = match S3DocCheckpoints::from_env_vars(
        |name| std::env::var(name).ok(),
        || aws::credentials().map_err(|none| format!("{}: {}", none.what, none.why)),
    ) {
        Ok(store) => store.map(|store| Arc::new(store) as Arc<dyn DocCheckpoints>),
        Err(reason) => {
            tracing::warn!(%reason, "ignoring live_docs s3 checkpoints");
            None
        }
    };
    let mut docs = LiveDocs::new(DocPorts {
        merge: Arc::new(YrsMerge),
        log: sql_log,
        versions: Arc::new(ArtifactVersions::new(store.clone())),
        access: Arc::new(ArtifactAccess::new(store.clone(), policy)),
        clock,
        document_bytes: MAX_DOCUMENT_BYTES,
    });
    if let Some(worker) = worker.clone() {
        docs = docs.with_cell_worker(worker);
    }
    if let Some(checkpoints) = checkpoints {
        docs = docs.with_checkpoints(checkpoints);
    }
    let docs = Arc::new(docs);
    if let Some(worker) = worker {
        leader.scheduler().keep(
            "live_docs_cell_leases",
            each_run((docs.clone(), worker), |(docs, worker)| {
                keep_cell_leases(docs, worker, CELL_LEASE_RENEW_EVERY)
            }),
        );
    }
    leader
        .scheduler()
        .keep("live_docs", each_run(docs.clone(), keep_tended));
    leader.scheduler().keep(
        "live_docs_removals",
        each_run((docs.clone(), store.clone()), |(docs, store)| {
            follow_removals_with_reconcile(docs, store.removals(), store.reconciliations())
        }),
    );
    Some(docs)
}

#[cfg(test)]
#[path = "../../tests/unit/live_docs.rs"]
mod tests;
