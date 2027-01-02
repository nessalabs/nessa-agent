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
    let sql_log = Arc::new(SqlDocLog::new(log.store, Arc::new(OsDraws)));
    let clock = Arc::new(SystemWallClock);
    let worker = cell_worker.and_then(|s| {
        let ttl = CELL_LEASE_TTL_MS;
        let id = WorkerId::new(s.worker_id.clone()).ok();
        let built = id.and_then(|id| {
            CellWorker::new(id, s.shard_index, s.shard_count, ttl, sql_log.clone(), clock.clone()).ok()
        });
        if built.is_some() {
            tracing::info!(worker_id = %s.worker_id, shard = s.shard_index, shards = s.shard_count, "live_docs cell worker shard active");
        } else {
            tracing::warn!(worker_id = %s.worker_id, shard = s.shard_index, shards = s.shard_count, "ignoring invalid live_docs cell worker settings");
        }
        built.map(Arc::new)
    });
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
mod tests {
    use super::*;
    use crate::composition::{artifacts, leader::lead_locally};
    use crate::core::RunError;
    use nessa_artifacts::application::{
        ArtifactOwner, ArtifactWrite, VersionAsk, VersionDraft, WriteTarget,
    };
    use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
    use nessa_conversation_stores::infrastructure::CedarConversationAccessPolicy;
    use nessa_docs::application::{DocMerge, LiveEvent, Piece};
    use nessa_docs::domain::{
        Author, AuthorKind, Caller, ConnectionEnd, DocId, DocRefusal, PersonId,
    };
    use nessa_docs_core::edits::Splice;
    use nessa_sdk::permissions::ActionContext;
    use nessa_sdk::sessions::{ArtifactId, ArtifactName, ArtifactSource};
    use nessa_sdk::values::MediaType;
    use std::{path::Path, time::Duration};

    async fn gateway(at: &Path) -> (Leader, ArtifactStore, Arc<LiveDocs>) {
        let namespace = at.join("namespace");
        if !namespace.exists() {
            nessa_local_storage::create_directory(&namespace).unwrap();
        }
        let (auth, hour) = (at.join("auth"), Duration::from_secs(3600));
        let leading = async {
            loop {
                match lead_locally(Some(&namespace), Some(&auth), hour).await {
                    Err(RunError::NamespaceInUse(_)) => tokio::task::yield_now().await,
                    leader => return leader.unwrap(),
                }
            }
        };
        let leader = tokio::time::timeout(Duration::from_secs(10), leading);
        let leader = leader.await.unwrap();
        let store = artifacts::open(&leader, &at.join("conversations"), None);
        let store = store.unwrap().unwrap();
        let policy = Arc::new(CedarConversationAccessPolicy::new().unwrap());
        let docs = open(&leader, &store, policy, None).unwrap();
        (leader, store, docs)
    }

    fn caller(person: &str) -> Caller {
        Caller {
            author: Author {
                kind: AuthorKind::Person,
                person: PersonId::new(person),
                surface: "desktop".into(),
            },
            organization: OrganizationId::new("org").unwrap(),
            app: AppNamespace::DEFAULT,
        }
    }

    async fn plan(store: &ArtifactStore) -> ArtifactId {
        let id = ArtifactId::from_bytes(*b"a-live-document!");
        let ana = PrincipalId::new("ana").unwrap();
        let write = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner: ArtifactOwner {
                    owner: Owner::person(OrganizationId::new("org").unwrap(), ana),
                    app: AppNamespace::DEFAULT,
                },
                name: ArtifactName::new("plan.md").unwrap(),
                fresh: id,
                place: nessa_artifacts::domain::Place::Top,
            },
            ask: VersionAsk::Publish,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Person,
                author: ActionContext::new("ana", "desktop", "publish").unwrap(),
                contributors: Vec::new(),
                recorded_at_ms: 1,
            },
        };
        store.write(b"plan".to_vec(), write).await.unwrap();
        id
    }

    #[tokio::test]
    async fn spec_livedoc_016_a_restarted_gateway_makes_the_version_owed() {
        let directory = tempfile::tempdir().unwrap();
        let (leader, store, docs) = gateway(directory.path()).await;
        let id = plan(&store).await;
        let doc = DocId::new(id.to_string());
        let stranger = docs.join(&doc, caller("kai"), None).await;
        assert_eq!(stranger.err(), Some(DocRefusal::NotFound));
        let joined = docs.join(&doc, caller("ana"), None).await.unwrap();
        assert!(joined.can_write);
        let mut copy = YrsMerge.open(joined.live.writer).unwrap();
        copy.merge(&joined.change).unwrap();
        let typed = Splice {
            at: 4,
            delete: 0,
            insert: " A".into(),
        };
        let typed = copy.splice(&[typed]).unwrap().unwrap();
        let typed = Piece {
            at: 0,
            data: &typed,
            more: false,
        };
        assert!(docs.change(&joined.live, typed).await.unwrap().is_some());
        assert_eq!(store.versions(id).await.unwrap().len(), 1);
        drop((joined, docs, store));
        leader.release().await.unwrap();

        let (_leader, store, _docs) = gateway(directory.path()).await;
        let read = tokio::time::timeout(Duration::from_secs(10), async {
            while store.versions(id).await.unwrap().len() < 2 {
                tokio::task::yield_now().await;
            }
            store.read(id, 2, 0, 64).await.unwrap().1
        });
        assert_eq!(read.await.unwrap(), b"plan A");
    }

    #[tokio::test]
    async fn spec_livedoc_011_a_deletion_in_the_store_ends_the_document_at_once() {
        let directory = tempfile::tempdir().unwrap();
        let (_leader, store, docs) = gateway(directory.path()).await;
        let id = plan(&store).await;
        let doc = DocId::new(id.to_string());
        let mut joined = docs.join(&doc, caller("ana"), None).await.unwrap();
        let by = ActionContext::new("ana", "desktop", "delete").unwrap();
        store.delete(id, by, 2).await.unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                if let Some(LiveEvent::Ended(reason)) = joined.events.next().await {
                    return reason;
                }
            }
        });
        assert_eq!(ended.await.unwrap(), ConnectionEnd::Removed);
        let again = docs.join(&doc, caller("ana"), None).await;
        assert_eq!(again.err(), Some(DocRefusal::NotFound));
    }
}
