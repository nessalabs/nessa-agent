mod acquisition;
mod agent_switches;
mod cached;
mod creations;
mod decision_helper;
mod export;
mod grant_database;
use crate::application::{SelectionRecord, SettledChoice};
pub use grant_database::access_grants_path;
pub use grant_database::ConversationStoreOpenError;
use nessa_auth_ports::application::owner_moves::OwnerMoving;
use nessa_product_values::shapes::SessionErrorCode;
mod model_changes;
pub(super) use model_changes::cause_name;
mod person_links;
pub use person_links::LocalPersonLinks;
mod org_links;
mod project_rules;
mod resource_shares;
mod share_grants;

pub use export::{
    ExportFacts, ExportFences, ExportSkip, MetadataSnapshot, NamedRecord, RevocationFact,
};

use super::catalogue_changes::CatalogueChanges;

use crate::application::{
    can_show_anyway, AnswerAttempt, DecisionChangeRecord, DecisionLogPage, DecisionsRead,
    DueScreeningAsk, HelperConversationBinding, HelperNoteWrite, HelperSettingsChange,
    HelperTurnKind, OwedHelperTurns, ProjectRuleWrite, ProjectRuleWriteOutcome, ReopenReturnedAsk,
    StoredDecisionLogRow, StoredHelperNote, StoredHelperNotes, StoredHelperQueue,
    StoredHelperSettings, StoredProjectRule, StoredProjectRuleProposal, StoredRuleQuestion,
    SurfaceScreeningUpdate, WaitingAutoPick,
};
use crate::application::{
    Catalogue, CatalogueChangeWatch, CatalogueDescriptor, CatalogueHead, CatalogueKey,
    CataloguePage, CataloguePageRequest, CatalogueValue, ChangeCursor, Changed,
    ChangedConversations, ConversationAccessPolicyEvaluator, ConversationAdmissionSnapshot,
    ConversationAdmissionToken, ConversationAgentSwitch, ConversationAgentSwitchState,
    ConversationCatalogue, ConversationCreation, ConversationCreationDisposition,
    ConversationError, ConversationFuture, ConversationListing, ConversationModeApplication,
    ConversationModeRequest, ConversationModeRequestState, ConversationModelApplication,
    ConversationModelRequest, ConversationModelRequestState, ConversationRepository,
    ConversationSummaries, ListedConversation, ListedConversations, ObservationCursor,
    ObservedConversations, OwnerTransfer, Reader, UnfinishedDeletions, UnfinishedMark,
    UnfinishedTurns, WatchCatalogue,
};
use crate::domain::{
    Conversation, ConversationDeletion, ConversationRole, Creation, DeletionContradiction,
    ProviderSessionErasure, ProviderSessionLink,
};
use cached::CachedSql;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::{
    domain::AppNamespace, domain::OrganizationId, domain::Owner, domain::OwnerRef,
    domain::PrincipalId, domain::MAX_IDENTIFIER_BYTES,
};
use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{
    params, params_from_iter, types::Value as SqlValue, Connection, Error, OptionalExtension, Row,
    TransactionBehavior,
};
use nessa_data::local::{rusqlite, OpenError, Schema};
use nessa_session_view::domain::{
    conversation_catalogue_schema, conversation_catalogue_stream, ConversationApprovalMode,
    ConversationModelId, ConversationPreview, ConversationSummary, ConversationTitle,
    LATEST_TIME_MS,
};
use nessa_session_view::view::{
    OwnerAsk, OwnerDecision, OwnerDecisionOutcome, Settlement, MAX_DECISIONS_LISTED,
};
use nessa_sync::replication::catalogue::{
    validate_manifest_request, CataloguePass, EntryKey, ManifestRequest, MAX_CATALOGUE_ENTRIES,
};
use nessa_sync::replication::domain::{Id, Scope, MAX_ID_BYTES};
use nessa_types::agents::AgentId;
use nessa_types::app_identity::DEFAULT_APP_NAMESPACE;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::path::Path;
#[cfg(any(test, feature = "test-support"))]
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Condvar, MutexGuard, PoisonError,
};
use std::sync::{Arc, Mutex};
#[cfg(any(test, feature = "test-support"))]
use std::time::Duration;

#[cfg(any(test, feature = "test-support"))]
pub struct GrantWritePause {
    entered: Mutex<bool>,
    entered_cv: Condvar,
    release: Mutex<bool>,
    release_cv: Condvar,
}

#[cfg(any(test, feature = "test-support"))]
impl GrantWritePause {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            entered: Mutex::new(false),
            entered_cv: Condvar::new(),
            release: Mutex::new(false),
            release_cv: Condvar::new(),
        })
    }

    fn block_until_released(&self) {
        {
            let mut entered = self.entered.lock().unwrap_or_else(PoisonError::into_inner);
            *entered = true;
            self.entered_cv.notify_all();
        }
        let mut release = self.release.lock().unwrap_or_else(PoisonError::into_inner);
        while !*release {
            release = self
                .release_cv
                .wait(release)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn wait_until_entered(&self) {
        let mut entered = self.entered.lock().unwrap_or_else(PoisonError::into_inner);
        while !*entered {
            entered = self
                .entered_cv
                .wait(entered)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn wait_until_entered_timeout(&self, timeout: Duration) -> bool {
        let entered = self.entered.lock().unwrap_or_else(PoisonError::into_inner);
        let (entered, _) = self
            .entered_cv
            .wait_timeout_while(entered, timeout, |entered| !*entered)
            .unwrap_or_else(PoisonError::into_inner);
        *entered
    }

    pub fn release(&self) {
        let mut release = self.release.lock().unwrap_or_else(PoisonError::into_inner);
        *release = true;
        self.release_cv.notify_all();
    }
}

const DEFINITION: &str = include_str!("schema.sql");

pub(crate) fn schema() -> Result<Schema, OpenError> {
    Schema::new(DEFINITION)?.starting_again_before(27)
}

pub fn list_query() -> String {
    format!(
        "
    SELECT {}, {}, {}
    FROM conversations AS c
    JOIN summaries AS s ON s.conversation_id = c.id
    WHERE c.organization_id = ?1 AND c.owner_kind = ?2 AND c.owner_id = ?3
      AND c.app_namespace = '{DEFAULT_APP_NAMESPACE}' AND c.role = 'standard' AND s.archived = ?4
      AND NOT EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = c.id)
      AND (?6 IS NULL OR {})
    ORDER BY s.updated_at_ms DESC, c.id ASC
    LIMIT ?5",
        acquisition::conversation("c."),
        acquisition::summary("s."),
        share_grants::held_capabilities("c.id", "?6"),
        share_grants::granted("c.id", "?6"),
    )
}

const BULK_READ_CHUNK_SIZE: usize = 256;

pub const UNFINISHED: &str =
    "SELECT conversation_id FROM deletions WHERE erased = 0 ORDER BY conversation_id";

pub struct LocalConversationStore {
    connection: Arc<Mutex<Connection>>,
    changes: CatalogueChanges,
    access: Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
    grant_path: std::path::PathBuf,
    person_links: std::sync::RwLock<Option<Arc<person_links::LocalPersonLinks>>>,
    grant_gates: Arc<share_grants::GrantGates>,
    grant_log: tokio::sync::watch::Sender<u64>,
    #[cfg(any(test, feature = "test-support"))]
    grant_write_pause: Mutex<Option<Arc<GrantWritePause>>>,
    #[cfg(any(test, feature = "test-support"))]
    list_snapshot_pause: Mutex<Option<ListSnapshotPause>>,
    #[cfg(any(test, feature = "test-support"))]
    admission_snapshot_pause: Mutex<Option<AdmissionSnapshotPause>>,
    #[cfg(any(test, feature = "test-support"))]
    listed_queries: Arc<AtomicUsize>,
    #[cfg(any(test, feature = "test-support"))]
    load_many_queries: Arc<AtomicUsize>,
}
#[cfg(any(test, feature = "test-support"))]
type ListSnapshotPause = (Arc<std::sync::Barrier>, Arc<std::sync::Barrier>);
#[cfg(any(test, feature = "test-support"))]
type AdmissionSnapshotPause = (Arc<std::sync::Barrier>, Arc<std::sync::Barrier>);
impl LocalConversationStore {
    pub fn open(path: &Path) -> Result<Self, ConversationStoreOpenError> {
        Self::open_with_grants(path, &grant_database::path(path))
    }

    pub fn open_with_grants(
        path: &Path,
        grants: &Path,
    ) -> Result<Self, ConversationStoreOpenError> {
        let grant_path = grants.to_owned();
        let _grants = grant_database::open(&grant_path).map_err(|cause| {
            ConversationStoreOpenError::Grants {
                path: grant_path.clone(),
                cause,
            }
        })?;
        let connection = nessa_data::local::open(path, &schema()?)?;
        grant_database::attach(&connection, &grant_path).map_err(|cause| {
            ConversationStoreOpenError::Grants {
                path: grant_path.clone(),
                cause: OpenError::Database(cause),
            }
        })?;
        model_changes::validate_shape(&connection)?;
        agent_switches::validate_shape(&connection)?;
        connection
            .prepare(
                "SELECT answer_attempt, call_pause_ended_at_ms, organization_id, project_id, asked_of, shown_at_ms, settled_by_principal, settled_at_ms, reason, explained_at_ms, changes_json, prediction_json, surface_cause, reopened_ask_id, reopened_by, reopened_at_ms, learn_closed_at_ms, reason_closed_at_ms FROM owner_decisions LIMIT 0",
            )
            .map_err(|error| {
                OpenError::Damaged(format!(
                    "conversation metadata lacks decision columns: {error}"
                ))
            })?;
        connection.set_prepared_statement_cache_capacity(cached::STATEMENTS);
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            changes: CatalogueChanges::default(),
            access: None,
            grant_path,
            person_links: std::sync::RwLock::new(None),
            grant_gates: share_grants::GrantGates::new(),
            grant_log: tokio::sync::watch::Sender::new(0),
            #[cfg(any(test, feature = "test-support"))]
            grant_write_pause: Mutex::new(None),
            #[cfg(any(test, feature = "test-support"))]
            list_snapshot_pause: Mutex::new(None),
            #[cfg(any(test, feature = "test-support"))]
            admission_snapshot_pause: Mutex::new(None),
            #[cfg(any(test, feature = "test-support"))]
            listed_queries: Arc::new(AtomicUsize::new(0)),
            #[cfg(any(test, feature = "test-support"))]
            load_many_queries: Arc::new(AtomicUsize::new(0)),
        })
    }
    pub fn with_access_policy(
        mut self,
        policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    ) -> Self {
        self.access = Some(policy);
        self
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn pause_grant_writes(&self, pause: Arc<GrantWritePause>) {
        *self
            .grant_write_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(pause);
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn take_listed_query_count(&self) -> usize {
        self.listed_queries.swap(0, Ordering::Relaxed)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn take_load_many_query_count(&self) -> usize {
        self.load_many_queries.swap(0, Ordering::Relaxed)
    }

    pub fn export_facts(&self) -> ConversationFuture<'_, ExportFacts> {
        self.run(|connection| export::read(connection))
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn hold_mutation(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(feature = "own-tests")]
    #[cfg(test)]
    pub(super) fn pause_list_snapshot(
        &self,
        entered: Arc<std::sync::Barrier>,
        resume: Arc<std::sync::Barrier>,
    ) {
        *self
            .list_snapshot_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((entered, resume));
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn pause_admission_snapshot(
        &self,
        entered: Arc<std::sync::Barrier>,
        resume: Arc<std::sync::Barrier>,
    ) {
        *self
            .admission_snapshot_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((entered, resume));
    }

    pub fn conversation_ids(&self) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare("SELECT id FROM conversations ORDER BY id")
                .map_err(|_| ConversationError::Metadata)?;
            let ids = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|_| ConversationError::Metadata)?
                .map(|id| {
                    id.map_err(|_| ConversationError::Metadata).and_then(|id| {
                        ConversationId::new(&id).map_err(|_| ConversationError::Metadata)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        })
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, ConversationError> + Send + 'static,
    ) -> ConversationFuture<'_, T> {
        let connection = self.connection.clone();
        let links = self
            .person_links
            .read()
            .map(|slot| slot.clone())
            .map_err(|_| ConversationError::Metadata);
        Box::pin(async move {
            let links = links?;
            nessa_telemetry::blocking(move || {
                if let Some(links) = links {
                    if links.with_current(|| Ok(())).is_err() {
                        tracing::warn!("person attribution reconciliation remains owed");
                    }
                }
                let mut connection = connection
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                work(&mut connection)
            })
            .await
            .map_err(|_| ConversationError::Metadata)?
        })
    }
}

impl nessa_auth_ports::application::group_admin::GroupResources for LocalConversationStore {
    fn keeps(
        &self,
        owner: &Owner,
    ) -> Result<
        Option<nessa_auth_ports::domain::GroupRefusal>,
        nessa_auth_ports::application::ports::AccessError,
    > {
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let unavailable = |error: Error| {
            tracing::warn!(%error, "the conversation store did not answer");
            nessa_auth_ports::application::ports::AccessError::Unavailable
        };
        let owns: bool = connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM conversations AS c \
                 WHERE c.organization_id = ?1 AND c.owner_kind = ?2 AND c.owner_id = ?3 \
                 AND NOT EXISTS (SELECT 1 FROM deletions AS d \
                                 WHERE d.conversation_id = c.id AND d.erased = 1))",
                owned_by(owner),
                |row| row.get(0),
            )
            .map_err(unavailable)?;
        if owns {
            return Ok(Some(nessa_auth_ports::domain::GroupRefusal::OwnsResources));
        }
        resource_shares::group_is_shared(&connection, owner)
            .map(|shared| shared.then_some(nessa_auth_ports::domain::GroupRefusal::Shared))
            .map_err(unavailable)
    }
}

fn damaged(error: &Error) -> bool {
    matches!(error, Error::Utf8Error(..) | Error::InvalidColumnType(..))
}

fn cells<T>(stored: rusqlite::Result<T>) -> Result<Option<T>, ConversationError> {
    match stored {
        Ok(stored) => Ok(Some(stored)),
        Err(error) if damaged(&error) => Ok(None),
        Err(error) => Err(failed(error)),
    }
}

fn failed(error: Error) -> ConversationError {
    tracing::error!(%error, "conversation metadata could not be read or written");
    ConversationError::Metadata
}

fn unreadable(table: &'static str, id: &str) -> ConversationError {
    tracing::warn!(
        table,
        row = id,
        "a conversation metadata row could not be read"
    );
    ConversationError::Metadata
}

fn contradicted(contradiction: DeletionContradiction) -> ConversationError {
    tracing::error!(
        ?contradiction,
        "a tombstone contradicts its conversation record"
    );
    ConversationError::Metadata
}

fn time(value: i64) -> Option<u64> {
    u64::try_from(value).ok()
}
fn stored_time(value: u64) -> Result<i64, ConversationError> {
    i64::try_from(value).map_err(|_| ConversationError::Metadata)
}

fn granted_to(reader: &Reader) -> Option<String> {
    match reader {
        Reader::Owner | Reader::OwnerPhone(_) => None,
        Reader::PairedDevice { receiver_id } => Some(receiver_id.clone()),
    }
}

fn admit_catalogue_target(reader: &Reader, owner: &Owner) -> Result<(), ConversationError> {
    if let Reader::OwnerPhone(phone) = reader {
        phone
            .admit_catalogue(owner, crate::application::AccessAction::List)
            .map_err(|_| ConversationError::Metadata)?;
    }
    Ok(())
}

type ChangeRow = (i64, Option<ChangeCursor>, Option<Changed>);

fn departures(
    connection: &Connection,
    (owner, app): (&Owner, Option<&str>),
    reader: &Reader,
    (after_revision, after_id): (i64, &str),
    until: i64,
    limit: i64,
) -> Result<Vec<ChangeRow>, ConversationError> {
    let mut statement = connection
        .prepare_cached(&format!(
            "SELECT t.departure_revision, t.conversation_id FROM owner_transfers AS t
             WHERE t.organization_id = ?1 AND t.from_kind = ?2 AND t.from_id = ?3
               AND (t.departure_revision > ?4
                    OR (t.departure_revision = ?4 AND t.conversation_id > ?5))
               AND t.departure_revision <= ?6
               AND (?9 IS NULL OR EXISTS (
                    SELECT 1 FROM conversations AS c
                    WHERE c.id = t.conversation_id
                      AND (c.made_for = ?9 OR c.creator_id = ?9)))
               AND (?7 IS NULL OR {})
             ORDER BY t.departure_revision LIMIT ?8",
            share_grants::granted("t.conversation_id", "?7"),
        ))
        .map_err(failed)?;
    let [organization_id, owner_kind, owner_id] = owned_by(owner);
    let found = statement
        .query_map(
            params![
                organization_id,
                owner_kind,
                owner_id,
                after_revision,
                after_id,
                until,
                granted_to(reader),
                limit,
                app,
            ],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .map_err(failed)?;
    let until = u64::try_from(until).map_err(|_| ConversationError::Metadata)?;
    found
        .map(|row| {
            let (revision, id) = row.map_err(failed)?;
            let id = ConversationId::new(&id).map_err(|_| unreadable("owner_transfers", &id))?;
            let cursor = ChangeCursor {
                revision: u64::try_from(revision).map_err(|_| ConversationError::Metadata)?,
                id: id.clone(),
                until,
            };
            Ok((revision, Some(cursor), Some(Changed::Removed(id))))
        })
        .collect()
}

fn granted_head(
    connection: &Connection,
    owner: &Owner,
    receiver: &str,
) -> Result<i64, ConversationError> {
    connection
        .cached_row(
            &format!(
                "SELECT MAX(
                     COALESCE((SELECT MAX(c.change_revision) FROM conversations AS c
                               WHERE c.organization_id = ?1 AND c.owner_kind = ?2
                                 AND c.owner_id = ?3 AND {}), 0),
                     COALESCE((SELECT MAX(t.departure_revision) FROM owner_transfers AS t
                               WHERE t.organization_id = ?1 AND t.from_kind = ?2
                                 AND t.from_id = ?3 AND {}), 0),
                     COALESCE((SELECT MAX(j.revision) FROM grants.share_grant_changes AS j
                               JOIN conversations AS c ON c.id = j.resource_id
                               WHERE c.organization_id = ?1 AND c.owner_kind = ?2
                                 AND c.owner_id = ?3
                                 AND j.resource_kind = '{kind}'
                                 AND j.receiver_id = ?4
                                 AND (j.before = 'none') <> (j.after = 'none')), 0),
                     COALESCE((SELECT MAX(later.revision) FROM grants.share_grant_changes AS later
                               JOIN grants.share_grant_changes AS j
                                 ON j.resource_kind = later.resource_kind
                                AND j.resource_id = later.resource_id
                                AND j.principal_id = later.principal_id
                                AND j.receiver_id IS later.receiver_id
                                AND j.sequence = (
                                    SELECT MAX(previous.sequence)
                                    FROM grants.share_grant_changes AS previous
                                    WHERE previous.resource_kind = later.resource_kind
                                      AND previous.resource_id = later.resource_id
                                      AND previous.principal_id = later.principal_id
                                      AND previous.receiver_id IS later.receiver_id
                                      AND previous.sequence < later.sequence)
                                AND j.receiver_id = ?4
                                AND j.after <> 'none'
                                AND (later.receiver_id IS NOT j.receiver_id
                                     OR later.credential_id <> j.credential_id)
                               JOIN conversations AS c ON c.id = later.resource_id
                               WHERE c.organization_id = ?1 AND c.owner_kind = ?2
                                 AND c.owner_id = ?3
                                 AND later.resource_kind = '{kind}'), 0))",
                share_grants::granted("c.id", "?4"),
                share_grants::granted("t.conversation_id", "?4"),
                kind = share_grants::CONVERSATION,
            ),
            params![
                owner.organization().as_str(),
                owner.subject().kind(),
                owner.subject().id(),
                receiver
            ],
            |row| row.get(0),
        )
        .map_err(failed)
}

fn catalogue_head(
    connection: &Connection,
    owner: &Owner,
    reader: &Reader,
) -> Result<CatalogueHead, ConversationError> {
    let incarnation: String = connection
        .cached_row(
            &format!(
                "SELECT {} FROM catalogue_identity WHERE id = 1",
                acquisition::text("incarnation", MAX_ID_BYTES, false)
            ),
            [],
            |row| row.get(0),
        )
        .map_err(failed)?;
    let revision = owner_head(connection, owner)?;
    let revision = match granted_to(reader) {
        None => revision,
        Some(receiver) => granted_head(connection, owner, &receiver)?,
    };
    Ok(CatalogueHead {
        incarnation,
        revision: u64::try_from(revision).map_err(|_| ConversationError::Metadata)?,
    })
}

const OWNER_HEAD_LATEST_SQL: &str = "SELECT MAX(revision) FROM (
     SELECT MAX(change_revision) AS revision FROM conversations
     WHERE organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3
     UNION ALL
     SELECT MAX(departure_revision) AS revision FROM owner_transfers
     WHERE organization_id = ?1 AND from_kind = ?2 AND from_id = ?3)";

fn owner_head(connection: &Connection, owner: &Owner) -> Result<i64, ConversationError> {
    let head: Option<i64> = connection
        .cached_row(
            &format!("SELECT head FROM catalogue_owners WHERE {OWNED_BY}"),
            owned_by(owner),
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    let latest: Option<i64> = connection
        .cached_row(OWNER_HEAD_LATEST_SQL, owned_by(owner), |row| row.get(0))
        .map_err(failed)?;
    match (head, latest) {
        (None, None) => Ok(0),
        (Some(head), Some(latest)) if head > 0 && head == latest => Ok(head),
        _ => Err(ConversationError::Metadata),
    }
}

fn next_revision(
    connection: &Connection,
    owner: &Owner,
    creating: bool,
) -> Result<i64, ConversationError> {
    let head = owner_head(connection, owner)?;
    if creating && head == 0 {
        connection
            .cached_execute(
                "INSERT OR IGNORE INTO catalogue_owners (organization_id, owner_kind, owner_id, head)
             VALUES (?1, ?2, ?3, 0)",
                owned_by(owner),
            )
            .map_err(failed)?;
    } else if head == 0 {
        return Err(ConversationError::Metadata);
    }
    let changed = connection
        .cached_execute(
            &format!(
                "UPDATE catalogue_owners SET head = head + 1
         WHERE {OWNED_BY} AND head < 9223372036854775807"
            ),
            owned_by(owner),
        )
        .map_err(failed)?;
    if changed != 1 {
        return Err(ConversationError::Metadata);
    }
    connection
        .cached_row(
            &format!("SELECT head FROM catalogue_owners WHERE {OWNED_BY}"),
            owned_by(owner),
            |row| row.get(0),
        )
        .map_err(failed)
}

const OWNED_BY: &str = "organization_id = ?1 AND owner_kind = ?2 AND owner_id = ?3";

fn owned_by(owner: &Owner) -> [&str; 3] {
    [
        owner.organization().as_str(),
        owner.subject().kind(),
        owner.subject().id(),
    ]
}

fn stored_owner(organization: String, kind: &str, id: &str) -> Option<Owner> {
    Some(Owner::new(
        OrganizationId::new(organization).ok()?,
        OwnerRef::parse(kind, id)?,
    ))
}

pub(super) struct StoredConversation {
    id: String,
    organization: String,
    owner_kind: String,
    owner: String,
    creator_surface: String,
    creation_action: String,
    creation_requested_at_ms: i64,
    agent: Option<String>,
    model: String,
    approval_mode: String,
    app_namespace: String,
    creator: String,
    creation_owner_kind: String,
    creation_owner: String,
    made_for: Option<String>,
    role: String,
}
impl StoredConversation {
    pub(super) const COLUMNS: &'static str =
        "id, organization_id, owner_kind, owner_id, creator_surface, \
                                   creation_action, creation_requested_at_ms, agent, model, \
                                   approval_mode, app_namespace, creator_id, \
                                   creation_owner_kind, creation_owner_id, made_for, role";
    pub(super) const WIDTH: usize = 16;
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            organization: row.get(1)?,
            owner_kind: row.get(2)?,
            owner: row.get(3)?,
            creator_surface: row.get(4)?,
            creation_action: row.get(5)?,
            creation_requested_at_ms: row.get(6)?,
            agent: row.get(7)?,
            model: row.get(8)?,
            approval_mode: row.get(9)?,
            app_namespace: row.get(10)?,
            creator: row.get(11)?,
            creation_owner_kind: row.get(12)?,
            creation_owner: row.get(13)?,
            made_for: row.get(14)?,
            role: row.get(15)?,
        })
    }
    fn read(self) -> Option<Conversation> {
        let app_namespace = AppNamespace::parse(&self.app_namespace).ok()?;
        let role = ConversationRole::parse(&self.role)?;
        let made_for = match self.made_for {
            Some(app) => Some(PrincipalId::new(app).ok()?),
            None => None,
        };
        let creation = Creation::new(
            stored_owner(
                self.organization.clone(),
                &self.creation_owner_kind,
                &self.creation_owner,
            )?,
            PrincipalId::new(self.creator).ok()?,
            self.creator_surface,
            self.creation_action,
            time(self.creation_requested_at_ms)?,
        )
        .ok()?;
        Conversation::restore(
            ConversationId::new(&self.id).ok()?,
            stored_owner(self.organization, &self.owner_kind, &self.owner)?,
            creation,
            self.agent.as_deref().and_then(AgentId::parse),
            ConversationModelId::new(self.model).ok()?,
            ConversationApprovalMode::parse(&self.approval_mode)?,
        )
        .ok()
        .map(|conversation| {
            conversation
                .with_app_namespace(app_namespace)
                .in_project_made_for(made_for)
                .with_role(role)
        })
    }
}

struct StoredSummary {
    title: Option<String>,
    preview: Option<String>,
    updated_at_ms: i64,
    archived: bool,
    ask: Option<String>,
}
impl StoredSummary {
    fn read(self) -> Option<ConversationSummary> {
        let title = self
            .title
            .map(|title| ConversationTitle::new(&title))
            .transpose()
            .ok()?;
        let preview = self
            .preview
            .map(|preview| ConversationPreview::new(&preview))
            .transpose()
            .ok()?;
        let ask = self
            .ask
            .and_then(|ask| match serde_json::from_str::<OwnerAsk>(&ask) {
                Ok(ask) if ask.check().is_ok() => Some(ask),
                _ => {
                    tracing::warn!("a stored ask could not be read; left off its summary");
                    None
                }
            });
        Some(
            ConversationSummary::new(title, preview, time(self.updated_at_ms)?, self.archived)
                .ok()?
                .with_ask(ask),
        )
    }
}

const PROVIDER_SESSION_UNREAD: &str = "unread";
const PROVIDER_SESSION_ABSENT: &str = "absent";
const PROVIDER_SESSION_RECORDED: &str = "recorded";
const PROVIDER_SESSION_UNKNOWN: &str = "unknown";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredProviderErasure {
    NoProviderSession,
    SessionUnknown,
    Deleted,
    Archived,
    Acknowledged,
    NotListed,
    NotSupported,
    NoHandler,
}
impl StoredProviderErasure {
    const ALL: &[Self] = &[
        Self::NoProviderSession,
        Self::SessionUnknown,
        Self::Deleted,
        Self::Archived,
        Self::Acknowledged,
        Self::NotListed,
        Self::NotSupported,
        Self::NoHandler,
    ];
}

fn deletion_columns() -> Result<String, ConversationError> {
    deletion_columns_with("")
}

fn deletion_columns_with(prefix: &str) -> Result<String, ConversationError> {
    let erasure_max = StoredProviderErasure::ALL
        .iter()
        .try_fold(0, |max, variant| match serde_json::to_value(variant) {
            Ok(serde_json::Value::String(name)) => Ok(max.max(name.len())),
            _ => Err(ConversationError::Metadata),
        })?;
    let link_max = [
        PROVIDER_SESSION_UNREAD,
        PROVIDER_SESSION_ABSENT,
        PROVIDER_SESSION_RECORDED,
        PROVIDER_SESSION_UNKNOWN,
    ]
    .iter()
    .map(|name| name.len())
    .max()
    .unwrap_or(0);
    let col = |name: &str| format!("{prefix}{name}");
    Ok([
        acquisition::text(&col("organization"), MAX_IDENTIFIER_BYTES, false),
        acquisition::text(&col("initiator"), MAX_IDENTIFIER_BYTES, false),
        acquisition::text(
            &col("surface"),
            Conversation::MAX_CREATOR_CONTEXT_BYTES,
            false,
        ),
        acquisition::text(
            &col("request"),
            Conversation::MAX_CREATOR_CONTEXT_BYTES,
            false,
        ),
        col("requested_at_ms"),
        acquisition::text(&col("provider_session"), link_max, false),
        acquisition::text(
            &col("provider_session_id"),
            ExecutionSessionId::MAX_BYTES,
            true,
        ),
        acquisition::text(&col("provider_erasure"), erasure_max, true),
        col("erased"),
        col("with_artifacts"),
    ]
    .join(", "))
}

fn erasure_name(erasure: ProviderSessionErasure) -> Result<String, ConversationError> {
    let stored = match erasure {
        ProviderSessionErasure::NoProviderSession => StoredProviderErasure::NoProviderSession,
        ProviderSessionErasure::SessionUnknown => StoredProviderErasure::SessionUnknown,
        ProviderSessionErasure::Deleted => StoredProviderErasure::Deleted,
        ProviderSessionErasure::Archived => StoredProviderErasure::Archived,
        ProviderSessionErasure::Acknowledged => StoredProviderErasure::Acknowledged,
        ProviderSessionErasure::NotListed => StoredProviderErasure::NotListed,
        ProviderSessionErasure::NotSupported => StoredProviderErasure::NotSupported,
        ProviderSessionErasure::NoHandler => StoredProviderErasure::NoHandler,
    };
    match serde_json::to_value(stored) {
        Ok(serde_json::Value::String(name)) => Ok(name),
        _ => Err(ConversationError::Metadata),
    }
}
fn erasure_named(name: String) -> Option<ProviderSessionErasure> {
    let stored: StoredProviderErasure =
        serde_json::from_value(serde_json::Value::String(name)).ok()?;
    Some(match stored {
        StoredProviderErasure::NoProviderSession => ProviderSessionErasure::NoProviderSession,
        StoredProviderErasure::SessionUnknown => ProviderSessionErasure::SessionUnknown,
        StoredProviderErasure::Deleted => ProviderSessionErasure::Deleted,
        StoredProviderErasure::Archived => ProviderSessionErasure::Archived,
        StoredProviderErasure::Acknowledged => ProviderSessionErasure::Acknowledged,
        StoredProviderErasure::NotListed => ProviderSessionErasure::NotListed,
        StoredProviderErasure::NotSupported => ProviderSessionErasure::NotSupported,
        StoredProviderErasure::NoHandler => ProviderSessionErasure::NoHandler,
    })
}

type StoredDeletion = (
    String,
    String,
    String,
    String,
    i64,
    String,
    Option<String>,
    Option<String>,
    bool,
    bool,
);

fn stored_deletion(row: &Row<'_>, offset: usize) -> rusqlite::Result<StoredDeletion> {
    Ok((
        row.get(offset)?,
        row.get(offset + 1)?,
        row.get(offset + 2)?,
        row.get(offset + 3)?,
        row.get(offset + 4)?,
        row.get(offset + 5)?,
        row.get(offset + 6)?,
        row.get(offset + 7)?,
        row.get(offset + 8)?,
        row.get(offset + 9)?,
    ))
}

fn decode_deletion(
    id: &str,
    row: StoredDeletion,
) -> Result<ConversationDeletion, ConversationError> {
    let (
        organization,
        initiator,
        surface,
        request,
        requested_at_ms,
        provider_session,
        provider_session_id,
        provider_erasure,
        erased,
        with_artifacts,
    ) = row;
    let refused = || unreadable("deletions", id);
    let provider_session = match (provider_session.as_str(), provider_session_id) {
        (PROVIDER_SESSION_UNREAD, None) => ProviderSessionLink::Unread,
        (PROVIDER_SESSION_ABSENT, None) => ProviderSessionLink::Absent,
        (PROVIDER_SESSION_UNKNOWN, None) => ProviderSessionLink::Unknown,
        (PROVIDER_SESSION_RECORDED, Some(session)) => {
            ProviderSessionLink::Recorded(ExecutionSessionId::new(session).map_err(|_| refused())?)
        }
        _ => return Err(refused()),
    };
    let provider_erasure = provider_erasure
        .map(|name| erasure_named(name).ok_or_else(refused))
        .transpose()?;
    let decision = ConversationDeletion::new(
        OrganizationId::new(organization).map_err(|_| refused())?,
        PrincipalId::new(initiator).map_err(|_| refused())?,
        surface,
        request,
        time(requested_at_ms).ok_or_else(refused)?,
    )
    .map_err(|_| refused())?
    .with_artifacts(with_artifacts);
    ConversationDeletion::restore(decision, provider_session, provider_erasure, erased)
        .map_err(contradicted)
}

fn unique_ids(ids: &[String]) -> Vec<&str> {
    let mut seen = HashSet::with_capacity(ids.len());
    ids.iter()
        .map(String::as_str)
        .filter(|id| seen.insert(*id))
        .collect()
}

fn numbered_placeholders(start: usize, count: usize) -> String {
    (start..start + count)
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn read_deletion(
    connection: &Connection,
    id: &ConversationId,
) -> Result<Option<ConversationDeletion>, ConversationError> {
    let row = connection
        .cached_row(
            &format!(
                "SELECT {} FROM deletions WHERE conversation_id = ?1",
                deletion_columns()?
            ),
            [id.to_string()],
            |row| stored_deletion(row, 0),
        )
        .optional()
        .map_err(failed)?;
    row.map(|row| decode_deletion(&id.to_string(), row))
        .transpose()
}

fn read(
    connection: &Connection,
    id: &ConversationId,
) -> Result<Option<Conversation>, ConversationError> {
    let stored = connection
        .cached_row(
            &format!(
                "SELECT {} FROM conversations WHERE id = ?1",
                acquisition::conversation("")
            ),
            [id.to_string()],
            StoredConversation::from_row,
        )
        .optional()
        .map_err(failed)?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    let conversation = stored
        .read()
        .ok_or_else(|| unreadable("conversations", &id.to_string()))?;
    match read_deletion(connection, id)? {
        Some(deletion) => conversation
            .deleted(deletion)
            .map(Some)
            .map_err(contradicted),
        None => Ok(Some(conversation)),
    }
}

fn read_admission(
    connection: &mut Connection,
    id: &ConversationId,
    #[cfg(any(test, feature = "test-support"))] pause: Option<AdmissionSnapshotPause>,
) -> Result<Option<ConversationAdmissionSnapshot>, ConversationError> {
    let transaction = connection.transaction().map_err(failed)?;
    let Some(conversation) = read(&transaction, id)? else {
        return Ok(None);
    };
    #[cfg(any(test, feature = "test-support"))]
    if let Some((entered, resume)) = pause {
        entered.wait();
        resume.wait();
    }
    let incarnation: String = transaction
        .cached_row(
            &format!(
                "SELECT {} FROM catalogue_identity WHERE id = 1",
                acquisition::text("incarnation", MAX_ID_BYTES, false)
            ),
            [],
            |row| row.get(0),
        )
        .map_err(failed)?;
    let (revision, creation_revision): (i64, i64) = transaction
        .cached_row(
            "SELECT change_revision, creation_revision FROM conversations WHERE id = ?1",
            [id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(failed)?;
    let change_revision =
        u64::try_from(revision).map_err(|_| unreadable("conversations", &id.to_string()))?;
    Ok(Some(ConversationAdmissionSnapshot::new(
        conversation,
        ConversationAdmissionToken::new(incarnation, id.clone(), change_revision),
        u64::try_from(creation_revision)
            .ok()
            .and_then(NonZeroU64::new),
    )))
}

fn catalogue_incarnation(connection: &Connection, expected: &str) -> Result<(), ConversationError> {
    let current: String = connection
        .cached_row(
            &format!(
                "SELECT {} FROM catalogue_identity WHERE id = 1",
                acquisition::text("incarnation", MAX_ID_BYTES, false)
            ),
            [],
            |row| row.get(0),
        )
        .map_err(failed)?;
    if current != expected {
        return Err(ConversationError::CatalogueIdentityChanged);
    }
    Ok(())
}

type StoredDescriptor = (StoredConversation, i64, i64, bool, Option<String>);

fn catalogue_descriptor(row: &Row<'_>) -> rusqlite::Result<StoredDescriptor> {
    Ok((
        StoredConversation::from_row(row)?,
        row.get(StoredConversation::WIDTH)?,
        row.get(StoredConversation::WIDTH + 1)?,
        row.get(StoredConversation::WIDTH + 2)?,
        row.get(StoredConversation::WIDTH + 3)?,
    ))
}

fn checked_descriptor(
    (stored, creation, change, deleted, held): StoredDescriptor,
    owner: &Owner,
) -> Result<CatalogueDescriptor, ConversationError> {
    let id = stored.id.clone();
    let held = share_grants::stored_capabilities(held, &id)?;
    let conversation = stored
        .read()
        .ok_or_else(|| unreadable("conversations", &id))?;
    if !conversation.allows(owner) {
        return Err(unreadable("conversations", &id));
    }
    let creation = u64::try_from(creation).map_err(|_| unreadable("conversations", &id))?;
    let revision = u64::try_from(change).map_err(|_| unreadable("conversations", &id))?;
    if creation == 0 || revision < creation {
        return Err(unreadable("conversations", &id));
    }
    Ok(CatalogueDescriptor {
        key: CatalogueKey {
            creation,
            id: conversation.id().clone(),
        },
        revision,
        deleted,
        app_namespace: conversation.app_namespace().clone(),
        held,
    })
}

fn read_mode_request(
    connection: &Connection,
    id: &ConversationId,
    request_id: Option<&str>,
) -> Result<Option<ConversationModeRequest>, ConversationError> {
    let query = if request_id.is_some() {
        "SELECT m.request_id, m.initiator, m.surface, m.prior_mode, m.requested_mode,
                m.state, m.requested_at_ms, m.application, c.organization_id
         FROM mode_requests AS m JOIN conversations AS c ON c.id = m.conversation_id
         WHERE m.conversation_id = ?1 AND m.request_id = ?2"
    } else {
        "SELECT m.request_id, m.initiator, m.surface, m.prior_mode, m.requested_mode,
                m.state, m.requested_at_ms, m.application, c.organization_id
         FROM mode_requests AS m JOIN conversations AS c ON c.id = m.conversation_id
         WHERE m.conversation_id = ?1 AND m.state = 'pending'"
    };
    let decode = |row: &Row<'_>| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, i64>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, String>(8)?,
        ))
    };
    let row = match request_id {
        Some(request_id) => {
            connection.cached_row(query, params![id.to_string(), request_id], decode)
        }
        None => connection.cached_row(query, [id.to_string()], decode),
    }
    .optional()
    .map_err(failed)?;
    let Some((
        request_id,
        initiator,
        surface,
        prior,
        requested,
        state,
        requested_at_ms,
        application,
        organization,
    )) = row
    else {
        return Ok(None);
    };
    let invalid = || unreadable("mode_requests", &id.to_string());
    let request = ConversationModeRequest {
        conversation_id: id.clone(),
        organization_id: OrganizationId::new(organization).map_err(|_| invalid())?,
        request_id,
        initiator_principal_id: PrincipalId::new(initiator).map_err(|_| invalid())?,
        initiator_surface_id: surface,
        prior: ConversationApprovalMode::parse(&prior).ok_or_else(invalid)?,
        requested: ConversationApprovalMode::parse(&requested).ok_or_else(invalid)?,
        state: match state.as_str() {
            "pending" => ConversationModeRequestState::Pending,
            "applied" => ConversationModeRequestState::Applied,
            "not_applied" => ConversationModeRequestState::NotApplied,
            _ => return Err(invalid()),
        },
        application: application
            .map(|value| match value.as_str() {
                "deferred" => Ok(ConversationModeApplication::Deferred),
                "applied" => Ok(ConversationModeApplication::Applied),
                "refused" => Ok(ConversationModeApplication::Refused),
                "uncertain" => Ok(ConversationModeApplication::Uncertain),
                _ => Err(invalid()),
            })
            .transpose()?,
        requested_at_ms: time(requested_at_ms).ok_or_else(invalid)?,
    };
    if matches!(request.state, ConversationModeRequestState::Applied)
        && !matches!(
            request.application,
            Some(ConversationModeApplication::Applied | ConversationModeApplication::Deferred)
        )
    {
        return Err(invalid());
    }
    if request.state == ConversationModeRequestState::NotApplied && request.application.is_none() {
        return Err(invalid());
    }
    Ok(Some(request))
}

fn mode_request_state(state: ConversationModeRequestState) -> &'static str {
    match state {
        ConversationModeRequestState::Pending => "pending",
        ConversationModeRequestState::Applied => "applied",
        ConversationModeRequestState::NotApplied => "not_applied",
    }
}

fn mode_application(application: ConversationModeApplication) -> &'static str {
    match application {
        ConversationModeApplication::Deferred => "deferred",
        ConversationModeApplication::Applied => "applied",
        ConversationModeApplication::Refused => "refused",
        ConversationModeApplication::Uncertain => "uncertain",
    }
}

fn write_deletion(
    connection: &Connection,
    id: &ConversationId,
    deletion: &ConversationDeletion,
) -> Result<(), ConversationError> {
    let (provider_session, provider_session_id) = match deletion.provider_session() {
        ProviderSessionLink::Unread => (PROVIDER_SESSION_UNREAD, None),
        ProviderSessionLink::Absent => (PROVIDER_SESSION_ABSENT, None),
        ProviderSessionLink::Unknown => (PROVIDER_SESSION_UNKNOWN, None),
        ProviderSessionLink::Recorded(session) => {
            (PROVIDER_SESSION_RECORDED, Some(session.as_str().to_owned()))
        }
    };
    connection
        .cached_execute(
            "INSERT INTO deletions (conversation_id, organization, initiator, surface, request,
                                    requested_at_ms, provider_session, provider_session_id,
                                    provider_erasure, erased, with_artifacts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (conversation_id) DO UPDATE SET
                 organization = excluded.organization,
                 initiator = excluded.initiator,
                 surface = excluded.surface,
                 request = excluded.request,
                 requested_at_ms = excluded.requested_at_ms,
                 provider_session = excluded.provider_session,
                 provider_session_id = excluded.provider_session_id,
                 provider_erasure = excluded.provider_erasure,
                 erased = excluded.erased,
                 with_artifacts = excluded.with_artifacts",
            params![
                id.to_string(),
                deletion.organization().as_str(),
                deletion.initiator().as_str(),
                deletion.surface(),
                deletion.request(),
                stored_time(deletion.requested_at_ms())?,
                provider_session,
                provider_session_id,
                deletion.provider_erasure().map(erasure_name).transpose()?,
                deletion.erased(),
                deletion.takes_artifacts(),
            ],
        )
        .map(drop)
        .map_err(failed)
}

impl ConversationRepository for LocalConversationStore {
    fn begin_agent_switch(
        &self,
        request: ConversationAgentSwitch,
    ) -> ConversationFuture<'_, ConversationAgentSwitch> {
        agent_switches::begin(self, request, false)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationAgentSwitch>> {
        let id = id.clone();
        self.run(move |connection| {
            let tx = connection.transaction().map_err(failed)?;
            let Some(switch) = agent_switches::read_switch(&tx, &id, None)? else {
                return Ok(None);
            };
            let model = model_changes::read_request(&tx, &id, Some(&switch.request_id))?;
            Ok(SelectionRecord::resolve(model, Some(switch))?.and_then(SelectionRecord::switch))
        })
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        let id = id.clone();
        let request_id = request_id.to_owned();
        self.run(move |connection| {
            let tx = connection.transaction().map_err(failed)?;
            agent_switches::selection(&tx, &id, &request_id)
        })
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        agent_switches::bind_target(self, bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        agent_switches::note_failure(self, id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: ConversationAgentSwitch,
    ) -> ConversationFuture<'_, ConversationAgentSwitch> {
        agent_switches::begin(self, request, true)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, ConversationAgentSwitch> {
        agent_switches::finish(self, id, request_id, state)
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        model_changes::begin(self, request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        let id = id.clone();
        self.run(move |connection| {
            let tx = connection.transaction().map_err(failed)?;
            let Some(model) = model_changes::read_request(&tx, &id, None)? else {
                return Ok(None);
            };
            let switch = agent_switches::read_switch(&tx, &id, Some(&model.request_id))?;
            Ok(SelectionRecord::resolve(Some(model), switch)?.and_then(SelectionRecord::native))
        })
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        model_changes::observe(self, id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        model_changes::finish(self, id, request_id, state, terminal_failure_code)
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        let id = id.clone();
        self.run(move |connection| read(connection, &id))
    }
    fn load_many(
        &self,
        ids: &[ConversationId],
    ) -> ConversationFuture<'_, Vec<Option<Conversation>>> {
        if ids.is_empty() {
            return Box::pin(async { Ok(Vec::new()) });
        }
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        #[cfg(any(test, feature = "test-support"))]
        let query_count = self.load_many_queries.clone();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let conversation_columns = acquisition::conversation("c.");
            let deletion_columns = deletion_columns_with("d.")?;
            let width = StoredConversation::WIDTH;
            let unique = unique_ids(&ids);
            let mut by_id = HashMap::with_capacity(unique.len());
            for chunk in unique.chunks(BULK_READ_CHUNK_SIZE) {
                #[cfg(any(test, feature = "test-support"))]
                query_count.fetch_add(1, Ordering::Relaxed);
                let sql = format!(
                    "SELECT {conversation_columns}, d.conversation_id, {deletion_columns}
                     FROM conversations AS c
                     LEFT JOIN deletions AS d ON d.conversation_id = c.id
                     WHERE c.id IN ({})",
                    numbered_placeholders(1, chunk.len()),
                );
                let mut statement = transaction.prepare(&sql).map_err(failed)?;
                let mut rows = statement
                    .query(params_from_iter(chunk.iter().copied()))
                    .map_err(failed)?;
                while let Some(row) = rows.next().map_err(failed)? {
                    let stored = StoredConversation::from_row(row).map_err(failed)?;
                    let stored_id = stored.id.clone();
                    let conversation = stored
                        .read()
                        .ok_or_else(|| unreadable("conversations", &stored_id))?;
                    let has_deletion: Option<String> = row.get(width).map_err(failed)?;
                    let conversation = match has_deletion {
                        Some(_) => {
                            let deletion = decode_deletion(
                                &stored_id,
                                stored_deletion(row, width + 1).map_err(failed)?,
                            )?;
                            conversation.deleted(deletion).map_err(contradicted)?
                        }
                        None => conversation,
                    };
                    by_id.insert(stored_id, conversation);
                }
            }
            Ok(ids.iter().map(|id| by_id.get(id).cloned()).collect())
        })
    }
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &OwnerTransfer,
        _moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        let id = id.clone();
        let transfer = transfer.clone();
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let Some(current) = read(&transaction, &id)? else {
                return Ok(false);
            };
            if current.owner() != &transfer.from
                || current.deletion().is_some()
                || transfer.to.organization() != transfer.from.organization()
                || transfer.to == transfer.from
            {
                return Ok(false);
            }
            let departure = next_revision(&transaction, &transfer.from, false)?;
            let arrival = next_revision(&transaction, &transfer.to, true)?;
            transaction
                .cached_execute(
                    "UPDATE conversations SET owner_kind = ?1, owner_id = ?2,
                         creation_revision = ?3, change_revision = ?3
                     WHERE id = ?4",
                    params![
                        transfer.to.subject().kind(),
                        transfer.to.subject().id(),
                        arrival,
                        id.to_string()
                    ],
                )
                .map_err(failed)?;
            transaction
                .cached_execute(
                    "INSERT INTO owner_transfers (conversation_id, organization_id,
                         from_kind, from_id, to_kind, to_id, initiator_id, surface, action,
                         at_ms, departure_revision)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        id.to_string(),
                        transfer.from.organization().as_str(),
                        transfer.from.subject().kind(),
                        transfer.from.subject().id(),
                        transfer.to.subject().kind(),
                        transfer.to.subject().id(),
                        transfer.initiator.as_str(),
                        transfer.surface,
                        transfer.action,
                        stored_time(transfer.at_ms)?,
                        departure,
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            changes.publish(&transfer.from);
            changes.publish(&transfer.to);
            Ok(true)
        })
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationAdmissionSnapshot>> {
        let id = id.clone();
        #[cfg(any(test, feature = "test-support"))]
        let pause = self
            .admission_snapshot_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.run(move |connection| {
            #[cfg(any(test, feature = "test-support"))]
            {
                read_admission(connection, &id, pause)
            }
            #[cfg(not(any(test, feature = "test-support")))]
            {
                read_admission(connection, &id)
            }
        })
    }
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            if let Some(existing) = read(&transaction, conversation.id())? {
                return Ok(ConversationCreation {
                    conversation: existing,
                    disposition: ConversationCreationDisposition::Existing,
                });
            }
            let agent = conversation
                .agent()
                .ok_or(ConversationError::AgentUnsupported)?;
            let revision = next_revision(&transaction, conversation.owner(), true)?;
            transaction
                .cached_execute(
                    &format!(
                        "INSERT INTO conversations ({}, creation_revision, change_revision)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17)",
                        StoredConversation::COLUMNS
                    ),
                    params![
                        conversation.id().to_string(),
                        conversation.organization().as_str(),
                        conversation.owner().subject().kind(),
                        conversation.owner().subject().id(),
                        conversation.creation().surface(),
                        conversation.creation().action(),
                        stored_time(conversation.creation().requested_at_ms())?,
                        agent.name(),
                        conversation.model().as_str(),
                        conversation.approval_mode().as_str(),
                        conversation.app_namespace().as_str(),
                        conversation.creation().creator().as_str(),
                        conversation.creation().owner().subject().kind(),
                        conversation.creation().owner().subject().id(),
                        conversation.made_for().map(PrincipalId::as_str),
                        conversation.role().as_str(),
                        revision,
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            changes.publish(conversation.owner());
            Ok(ConversationCreation {
                conversation,
                disposition: ConversationCreationDisposition::Created,
            })
        })
    }
    fn begin_mode_change(
        &self,
        request: ConversationModeRequest,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let current =
                read(&transaction, &request.conversation_id)?.ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            if let Some(existing) = read_mode_request(
                &transaction,
                &request.conversation_id,
                Some(&request.request_id),
            )? {
                if existing.initiator_principal_id != request.initiator_principal_id
                    || existing.organization_id != request.organization_id
                    || existing.initiator_surface_id != request.initiator_surface_id
                    || existing.requested != request.requested
                {
                    return Err(ConversationError::RequestConflict);
                }
                return Ok(existing);
            }
            if model_changes::read_request(&transaction, &request.conversation_id, None)?.is_some()
            {
                return Err(ConversationError::ModelChangeUncertain);
            }
            if read_mode_request(&transaction, &request.conversation_id, None)?.is_some() {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if agent_switches::read_switch(&transaction, &request.conversation_id, None)?.is_some()
            {
                return Err(ConversationError::RequestConflict);
            }
            if current.approval_mode() != request.prior
                || current.organization() != &request.organization_id
                || request.state != ConversationModeRequestState::Pending
            {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            transaction
                .cached_execute(
                    "INSERT INTO mode_requests
                 (conversation_id, request_id, initiator, surface, prior_mode,
                  requested_mode, state, requested_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7)",
                    params![
                        request.conversation_id.to_string(),
                        request.request_id,
                        request.initiator_principal_id.as_str(),
                        request.initiator_surface_id,
                        request.prior.as_str(),
                        request.requested.as_str(),
                        stored_time(request.requested_at_ms)?,
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(request)
        })
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>> {
        let id = id.clone();
        self.run(move |connection| read_mode_request(connection, &id, None))
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<ConversationModeRequest>> {
        let id = id.clone();
        let request_id = request_id.to_owned();
        self.run(move |connection| read_mode_request(connection, &id, Some(&request_id)))
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        let id = id.clone();
        self.run(move |connection| {
            let found = connection
                .cached_row(
                    "SELECT EXISTS (
                    SELECT 1 FROM mode_requests
                    WHERE conversation_id = ?1 AND state = 'applied'
                      AND application = 'deferred'
                )",
                    [id.to_string()],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(failed)?;
            Ok(found)
        })
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        agent_switches::settle_choice(self, id, choice)
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            connection
                .cached_execute(
                    "INSERT INTO closed_threads (conversation_id) VALUES (?1)
                     ON CONFLICT (conversation_id) DO NOTHING",
                    [id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            connection
                .cached_execute(
                    "DELETE FROM closed_threads WHERE conversation_id = ?1",
                    [id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        let id = id.to_string();
        self.run(move |connection| {
            connection
                .cached_row(
                    "SELECT EXISTS (SELECT 1 FROM closed_threads WHERE conversation_id = ?1)",
                    [id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(failed)
        })
    }
    fn owned(&self, owner: &Owner) -> ConversationFuture<'_, Vec<ConversationId>> {
        let owner = owner.clone();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT id FROM conversations WHERE {OWNED_BY}
                       AND NOT EXISTS (SELECT 1 FROM deletions AS d
                                       WHERE d.conversation_id = conversations.id)
                     ORDER BY id"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(owned_by(&owner), |row| row.get::<_, String>(0))
                .map_err(failed)?;
            rows.map(|id| {
                ConversationId::new(&id.map_err(failed)?).map_err(|_| ConversationError::Metadata)
            })
            .collect()
        })
    }
    fn of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let organization = organization.as_str().to_owned();
        let app = app.as_str().to_owned();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT id FROM conversations
                     WHERE organization_id = ?1 AND (made_for = ?2 OR creator_id = ?2)
                       AND NOT EXISTS (SELECT 1 FROM deletions AS d
                                       WHERE d.conversation_id = conversations.id)
                     ORDER BY id",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([organization, app], |row| row.get::<_, String>(0))
                .map_err(failed)?;
            rows.map(|id| {
                ConversationId::new(&id.map_err(failed)?).map_err(|_| ConversationError::Metadata)
            })
            .collect()
        })
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModeApplication,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        let id = id.clone();
        let request_id = request_id.to_owned();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let request = read_mode_request(&transaction, &id, Some(&request_id))?
                .ok_or(ConversationError::NotFound)?;
            if request.state != ConversationModeRequestState::Pending {
                return Err(ConversationError::RequestConflict);
            }
            if let Some(existing) = request.application {
                if existing == application {return Ok(request);}
                if !(existing == ConversationModeApplication::Uncertain && application == ConversationModeApplication::Applied) {
                    return Err(ConversationError::RequestConflict);
                }
            }
            transaction
                .cached_execute(
                    "UPDATE mode_requests SET application = ?1
                 WHERE conversation_id = ?2 AND request_id = ?3 AND (application IS NULL OR application = 'uncertain')",
                    params![mode_application(application), id.to_string(), request_id],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            Ok(ConversationModeRequest {
                application: Some(application),
                ..request
            })
        })
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModeRequestState,
    ) -> ConversationFuture<'_, ConversationModeRequest> {
        let id = id.clone();
        let request_id = request_id.to_owned();
        let changes = self.changes.clone();
        self.run(move |connection| {
            if state == ConversationModeRequestState::Pending {
                return Err(ConversationError::InvalidInput);
            }
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let request = read_mode_request(&transaction, &id, Some(&request_id))?
                .ok_or(ConversationError::NotFound)?;
            if request.application.is_none()
                || (state == ConversationModeRequestState::Applied
                    && !matches!(
                        request.application,
                        Some(
                            ConversationModeApplication::Applied
                                | ConversationModeApplication::Deferred
                        )
                    ))
            {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if request.state != ConversationModeRequestState::Pending {
                return if request.state == state {
                    Ok(request)
                } else {
                    Err(ConversationError::RequestConflict)
                };
            }
            let current = read(&transaction, &id)?.ok_or(ConversationError::NotFound)?;
            if current.deletion().is_some() {
                return Err(ConversationError::Deleted);
            }
            if current.approval_mode() != request.prior {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if state == ConversationModeRequestState::Applied {
                let revision = next_revision(&transaction, current.owner(), false)?;
                transaction
                    .cached_execute(
                        "UPDATE conversations SET approval_mode = ?1, change_revision = ?4
                     WHERE id = ?2 AND approval_mode = ?3",
                        params![
                            request.requested.as_str(),
                            id.to_string(),
                            request.prior.as_str(),
                            revision
                        ],
                    )
                    .map_err(failed)?;
            }
            transaction
                .cached_execute(
                    "UPDATE mode_requests SET state = ?1
                 WHERE conversation_id = ?2 AND request_id = ?3 AND state = 'pending'",
                    params![mode_request_state(state), id.to_string(), request_id],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
            if state == ConversationModeRequestState::Applied {
                changes.publish(current.owner());
            }
            Ok(ConversationModeRequest { state, ..request })
        })
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        let id = id.clone();
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let conversation = read(&transaction, &id)?.ok_or(ConversationError::NotFound)?;
            let first_deletion = conversation.deletion().is_none();
            let deleted = conversation.deleted(deletion).map_err(contradicted)?;
            let tombstone = deleted.deletion().ok_or(ConversationError::Metadata)?;
            write_deletion(&transaction, &id, tombstone)?;
            if first_deletion {
                let revision = next_revision(&transaction, deleted.owner(), false)?;
                transaction
                    .cached_execute(
                        "UPDATE conversations SET change_revision = ?1 WHERE id = ?2",
                        params![revision, id.to_string()],
                    )
                    .map_err(failed)?;
            }
            transaction.commit().map_err(failed)?;
            if first_deletion {
                changes.publish(deleted.owner());
            }
            Ok(deleted)
        })
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        self.run(|connection| {
            let mut statement = connection.prepare(UNFINISHED).map_err(failed)?;
            let mut rows = statement.query([]).map_err(failed)?;
            let mut found = UnfinishedDeletions::default();
            while let Some(row) = rows.next().map_err(failed)? {
                let name = cells(row.get::<_, String>(0))?.unwrap_or_default();
                match ConversationId::new(&name).ok() {
                    Some(id) => found.conversations.push(id),
                    None => {
                        found.unreadable += 1;
                        unreadable("deletions", &name);
                    }
                }
            }
            Ok(found)
        })
    }
}

impl UnfinishedTurns for LocalConversationStore {
    fn mark(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            connection
                .cached_execute(
                    "INSERT INTO unfinished_turns (conversation_id) VALUES (?1)
                     ON CONFLICT (conversation_id) DO NOTHING",
                    [id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
    fn clear(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            connection
                .cached_execute(
                    "DELETE FROM unfinished_turns WHERE conversation_id = ?1",
                    [id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
    fn defer(
        &self,
        id: &ConversationId,
        failures: u32,
        retry_at_ms: u64,
    ) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        self.run(move |connection| {
            let retry_at_ms =
                i64::try_from(retry_at_ms).map_err(|_| ConversationError::Metadata)?;
            connection
                .cached_execute(
                    "INSERT INTO unfinished_turns (conversation_id, failures, retry_at_ms)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT (conversation_id) DO UPDATE
                     SET failures = excluded.failures, retry_at_ms = excluded.retry_at_ms",
                    rusqlite::params![id, failures, retry_at_ms],
                )
                .map_err(failed)?;
            Ok(())
        })
    }
    fn marked(&self) -> ConversationFuture<'_, Vec<UnfinishedMark>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT conversation_id, failures, retry_at_ms FROM unfinished_turns
                     ORDER BY conversation_id",
                )
                .map_err(failed)?;
            let mut rows = statement.query([]).map_err(failed)?;
            let mut marked = Vec::new();
            while let Some(row) = rows.next().map_err(failed)? {
                let name = cells(row.get::<_, String>(0))?.unwrap_or_default();
                let failures =
                    cells(row.get::<_, i64>(1))?.and_then(|failures| u32::try_from(failures).ok());
                let retry_at_ms = match cells(row.get::<_, Option<i64>>(2))? {
                    Some(None) => Some(None),
                    Some(Some(at)) => u64::try_from(at).ok().map(Some),
                    None => None,
                };
                match (ConversationId::new(&name), failures, retry_at_ms) {
                    (Ok(conversation_id), Some(failures), Some(retry_at_ms)) => {
                        marked.push(UnfinishedMark {
                            conversation_id,
                            failures,
                            retry_at_ms,
                        });
                    }
                    _ => {
                        unreadable("unfinished_turns", &name);
                    }
                }
            }
            Ok(marked)
        })
    }
}

fn to_json(value: &impl serde::Serialize) -> Result<String, ConversationError> {
    serde_json::to_string(value).map_err(|_| ConversationError::InvalidInput)
}

fn decision_asked_of<'a>(conversation: &'a Conversation, ask: &'a OwnerAsk) -> Option<&'a str> {
    if let Some(asked_of) = ask.asked_of.as_deref() {
        return Some(asked_of);
    }
    (conversation.owner().subject().kind() == "person").then(|| conversation.owner().subject().id())
}

fn outcome_at_ms(outcome: &OwnerDecisionOutcome) -> u64 {
    match outcome {
        OwnerDecisionOutcome::Decided { at_ms, .. }
        | OwnerDecisionOutcome::Returned { at_ms, .. }
        | OwnerDecisionOutcome::Replaced { at_ms, .. }
        | OwnerDecisionOutcome::Withdrawn { at_ms } => *at_ms,
    }
}

fn settler_for_outcome<'a>(
    outcome: &OwnerDecisionOutcome,
    settled_by_principal: Option<&'a str>,
) -> Option<&'a str> {
    match outcome {
        OwnerDecisionOutcome::Decided { settled_by, .. }
        | OwnerDecisionOutcome::Returned { settled_by, .. }
            if matches!(
                settled_by,
                nessa_session_view::view::DecisionActor::Chat
                    | nessa_session_view::view::DecisionActor::Pill
                    | nessa_session_view::view::DecisionActor::Voice
            ) =>
        {
            settled_by_principal
        }
        _ => None,
    }
}

fn record_summary_in(
    transaction: &rusqlite::Transaction<'_>,
    id: &ConversationId,
    summary: &ConversationSummary,
    project_id: &str,
    settled_by_principal: Option<&str>,
) -> Result<Conversation, ConversationError> {
    let ask = summary
        .ask()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| ConversationError::InvalidInput)?;
    let conversation = read(transaction, id)?.ok_or(ConversationError::Metadata)?;
    if conversation.deletion().is_some() {
        return Err(ConversationError::Deleted);
    }
    let revision = next_revision(transaction, conversation.owner(), false)?;
    transaction
        .cached_execute(
            "INSERT INTO summaries (conversation_id, title, preview, updated_at_ms, archived, ask)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (conversation_id) DO UPDATE SET
                 title = excluded.title,
                 preview = excluded.preview,
                 updated_at_ms = excluded.updated_at_ms,
                 archived = excluded.archived,
                 ask = excluded.ask",
            params![
                id.to_string(),
                summary.title().map(ConversationTitle::as_str),
                summary.preview().map(ConversationPreview::as_str),
                stored_time(summary.updated_at_ms())?,
                summary.archived(),
                ask,
            ],
        )
        .map_err(failed)?;
    record_decisions(
        transaction,
        &conversation,
        summary,
        project_id,
        settled_by_principal,
    )?;
    transaction
        .cached_execute(
            "UPDATE conversations SET change_revision = ?1 WHERE id = ?2",
            params![revision, id.to_string()],
        )
        .map_err(failed)?;
    Ok(conversation)
}

fn record_decisions(
    transaction: &rusqlite::Transaction<'_>,
    conversation: &Conversation,
    summary: &ConversationSummary,
    project_id: &str,
    settled_by_principal: Option<&str>,
) -> Result<(), ConversationError> {
    let id = conversation.id();
    let organization_id = conversation.organization().as_str();
    if let Some(settled) = summary.settled() {
        let asked_of = decision_asked_of(conversation, &settled.ask);
        let shown_at_ms = settled.ask.shown_at_ms.map(stored_time).transpose()?;
        let settled_at_ms = stored_time(outcome_at_ms(&settled.outcome))?;
        let settler = settler_for_outcome(&settled.outcome, settled_by_principal);
        transaction
            .cached_execute(
                "INSERT INTO owner_decisions
                    (conversation_id, ask_id, organization_id, project_id, asked_of, asked_at_ms, shown_at_ms, ask, outcome, settled_by_principal, settled_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT (conversation_id, ask_id) DO UPDATE SET
                    outcome = excluded.outcome,
                    settled_by_principal = excluded.settled_by_principal,
                    settled_at_ms = excluded.settled_at_ms,
                    answer_attempt = NULL
                 WHERE outcome IS NULL",
                params![
                    id.to_string(),
                    settled.ask.ask_id,
                    organization_id,
                    project_id,
                    asked_of,
                    stored_time(settled.ask.asked_at_ms)?,
                    shown_at_ms,
                    to_json(&settled.ask)?,
                    to_json(&settled.outcome)?,
                    settler,
                    settled_at_ms,
                ],
            )
            .map_err(failed)?;
    }
    if let Some(ask) = summary.ask() {
        let asked_of = decision_asked_of(conversation, ask);
        let shown_at_ms = ask.shown_at_ms.map(stored_time).transpose()?;
        let screening_deadline_ms = ask.screening_deadline_ms.map(stored_time).transpose()?;
        transaction
            .cached_execute(
                "INSERT INTO owner_decisions
                    (conversation_id, ask_id, organization_id, project_id, asked_of, asked_at_ms, shown_at_ms, screening_deadline_ms, ask, outcome)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL)
                 ON CONFLICT (conversation_id, ask_id) DO NOTHING",
                params![
                    id.to_string(),
                    ask.ask_id,
                    organization_id,
                    project_id,
                    asked_of,
                    stored_time(ask.asked_at_ms)?,
                    shown_at_ms,
                    screening_deadline_ms,
                    to_json(ask)?,
                ],
            )
            .map_err(failed)?;
    }
    Ok(())
}

impl ConversationSummaries for LocalConversationStore {
    fn bind_answer(
        &self,
        id: &ConversationId,
        ask_id: &str,
        attempt: AnswerAttempt,
    ) -> ConversationFuture<'_, ()> {
        let id = id.to_string();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            let actor = &attempt.actor;
            let saved = to_json(&(
                attempt.execution.as_str(),
                actor.principal_id(),
                actor.surface_id(),
                actor.request_id(),
                attempt.settlement,
            ))?;
            let changed = connection
                .cached_execute(
                    "UPDATE owner_decisions SET answer_attempt = ?3
                 WHERE conversation_id = ?1 AND ask_id = ?2 AND outcome IS NULL",
                    params![id, ask_id, saved],
                )
                .map_err(failed)?;
            (changed == 1)
                .then_some(())
                .ok_or(ConversationError::AskChanged)
        })
    }

    fn answer_attempt(
        &self,
        id: &ConversationId,
        ask_id: &str,
    ) -> ConversationFuture<'_, Option<AnswerAttempt>> {
        let id = id.to_string();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            let saved: Option<String> = connection
                .cached_row(
                    "SELECT answer_attempt FROM owner_decisions
                 WHERE conversation_id = ?1 AND ask_id = ?2 AND outcome IS NULL",
                    params![id, ask_id],
                    |row| row.get(0),
                )
                .map_err(failed)?;
            saved
                .map(|saved| {
                    let (execution, principal, surface, request, settlement): (
                        String,
                        String,
                        String,
                        String,
                        Settlement,
                    ) = serde_json::from_str(&saved).map_err(|_| ConversationError::Metadata)?;
                    Ok(AnswerAttempt {
                        execution: ExecutionId::new(execution)
                            .map_err(|_| ConversationError::Metadata)?,
                        actor: ActionContext::new(principal, surface, request)
                            .map_err(|_| ConversationError::Metadata)?,
                        settlement,
                    })
                })
                .transpose()
        })
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<ConversationSummary>> {
        let id = id.clone();
        self.run(move |connection| {
            let stored = connection
                .cached_row(
                    &format!(
                        "SELECT {} FROM summaries WHERE conversation_id = ?1",
                        acquisition::summary("")
                    ),
                    [id.to_string()],
                    |row| {
                        Ok(StoredSummary {
                            title: row.get(0)?,
                            preview: row.get(1)?,
                            updated_at_ms: row.get(2)?,
                            archived: row.get(3)?,
                            ask: row.get(4)?,
                        })
                    },
                )
                .optional()
                .map_err(failed)?;
            stored
                .map(|stored| {
                    stored
                        .read()
                        .ok_or_else(|| unreadable("summaries", &id.to_string()))
                })
                .transpose()
        })
    }
    fn record(
        &self,
        id: &ConversationId,
        summary: ConversationSummary,
        project_id: &str,
        settled_by_principal: Option<&str>,
    ) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        let project_id = project_id.to_owned();
        let settled_by_principal = settled_by_principal.map(ToOwned::to_owned);
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let conversation = record_summary_in(
                &transaction,
                &id,
                &summary,
                &project_id,
                settled_by_principal.as_deref(),
            )?;
            transaction.commit().map_err(failed)?;
            changes.publish(conversation.owner());
            Ok(())
        })
    }
    fn decisions(&self, id: &ConversationId) -> ConversationFuture<'_, DecisionsRead> {
        let id = id.clone();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT ask, outcome, auto_pick_paused_at_ms IS NOT NULL, call_pause_ended_at_ms, reopened_ask_id IS NOT NULL
                     FROM owner_decisions WHERE conversation_id = ?1
                     ORDER BY rowid DESC LIMIT ?2",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![id.to_string(), MAX_DECISIONS_LISTED as i64 + 1],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, bool>(2)?,
                            row.get::<_, Option<i64>>(3)?,
                            row.get::<_, bool>(4)?,
                        ))
                    },
                )
                .map_err(failed)?;
            let mut decisions = Vec::new();
            let mut complete = true;
            for (index, row) in rows.enumerate() {
                if index == MAX_DECISIONS_LISTED {
                    complete = false;
                    break;
                }
                let (ask, outcome, paused, call_pause_ended, reopened) = row.map_err(failed)?;
                let Ok(mut ask) = serde_json::from_str::<OwnerAsk>(&ask) else {
                    unreadable("owner_decisions", &id.to_string());
                    continue;
                };
                ask.call_pause_ended_at_ms =
                    nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                        ask.call_pause_ended_at_ms,
                        call_pause_ended.and_then(|value| u64::try_from(value).ok()),
                    );
                if ask.check().is_err() {
                    unreadable("owner_decisions", &id.to_string());
                    continue;
                }
                let outcome = match outcome
                    .map(|outcome| serde_json::from_str::<OwnerDecisionOutcome>(&outcome))
                    .transpose()
                {
                    Ok(outcome) => outcome,
                    Err(_) => {
                        unreadable("owner_decisions", &id.to_string());
                        continue;
                    }
                };
                decisions.push(OwnerDecision {
                    can_show_anyway: can_show_anyway(outcome.as_ref(), reopened),
                    ask,
                    auto_pick_paused: paused && outcome.is_none(),
                    outcome,
                    auto_pick_due_at_ms: None,
                });
            }
            Ok(DecisionsRead {
                decisions,
                complete,
            })
        })
    }
    fn asks_waiting(&self) -> ConversationFuture<'_, Vec<(ConversationId, PrincipalId)>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT d.conversation_id, json_extract(d.ask, '$.askedOf')
                     FROM owner_decisions d
                     LEFT JOIN deletions del ON del.conversation_id = d.conversation_id
                     WHERE d.outcome IS NULL
                       AND del.conversation_id IS NULL
                       AND json_extract(d.ask, '$.askedOf') IS NOT NULL",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(failed)?;
            let mut waiting = Vec::new();
            for row in rows {
                let (conversation, person) = row.map_err(failed)?;
                let (Ok(id), Ok(person)) = (
                    ConversationId::new(&conversation),
                    PrincipalId::new(&person),
                ) else {
                    unreadable("owner_decisions", &conversation);
                    continue;
                };
                waiting.push((id, person));
            }
            Ok(waiting)
        })
    }
    fn auto_picks_waiting(&self) -> ConversationFuture<'_, Vec<WaitingAutoPick>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT w.conversation_id, w.ask, w.organization_id, w.person,
                         w.call_pause_ended_at_ms
                     FROM (SELECT d.conversation_id, d.ask, d.call_pause_ended_at_ms,
                               c.organization_id,
                               json_extract(d.ask, '$.askedOf') AS person
                           FROM owner_decisions d
                           JOIN conversations c ON c.id = d.conversation_id
                           LEFT JOIN deletions del ON del.conversation_id = d.conversation_id
                           WHERE d.outcome IS NULL
                             AND del.conversation_id IS NULL
                             AND d.auto_pick_paused_at_ms IS NULL) w
                     WHERE w.person IS NOT NULL",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                    ))
                })
                .map_err(failed)?;
            let mut waiting = Vec::new();
            for row in rows {
                let (conversation, ask, organization, owner, call_pause_ended) =
                    row.map_err(failed)?;
                let (Ok(conversation), Ok(organization), Ok(owner)) = (
                    ConversationId::new(&conversation),
                    OrganizationId::new(&organization),
                    PrincipalId::new(&owner),
                ) else {
                    unreadable("owner_decisions", &conversation);
                    continue;
                };
                let Ok(mut ask) = serde_json::from_str::<OwnerAsk>(&ask) else {
                    unreadable("owner_decisions", &conversation.to_string());
                    continue;
                };
                ask.call_pause_ended_at_ms =
                    nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                        ask.call_pause_ended_at_ms,
                        call_pause_ended.and_then(|value| u64::try_from(value).ok()),
                    );
                if ask.check().is_err() {
                    unreadable("owner_decisions", &conversation.to_string());
                    continue;
                }
                waiting.push(WaitingAutoPick {
                    conversation,
                    organization,
                    owner,
                    ask,
                });
            }
            Ok(waiting)
        })
    }
    fn pause_auto_pick(
        &self,
        id: &ConversationId,
        ask_id: &str,
        paused_at_ms: Option<u64>,
    ) -> ConversationFuture<'_, bool> {
        let (id, ask_id) = (id.to_string(), ask_id.to_owned());
        self.run(move |connection| {
            let paused_at_ms = paused_at_ms.map(stored_time).transpose()?;
            let changed = connection
                .prepare_cached(
                    "UPDATE owner_decisions SET auto_pick_paused_at_ms = ?3
                     WHERE conversation_id = ?1 AND ask_id = ?2 AND outcome IS NULL",
                )
                .map_err(failed)?
                .execute(params![id, ask_id, paused_at_ms])
                .map_err(failed)?;
            Ok(changed > 0)
        })
    }
    fn stamp_call_pause_ended(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        ended_at_ms: u64,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let (organization, owner) = (organization.as_str().to_owned(), owner.as_str().to_owned());
        self.run(move |connection| {
            let ended = stored_time(ended_at_ms)?;
            let mut select = connection
                .prepare_cached(
                    "SELECT DISTINCT d.conversation_id
                     FROM owner_decisions d
                     JOIN conversations c ON c.id = d.conversation_id
                     LEFT JOIN deletions del ON del.conversation_id = d.conversation_id
                     WHERE d.outcome IS NULL
                       AND del.conversation_id IS NULL
                       AND c.organization_id = ?1
                       AND (json_extract(d.ask, '$.askedOf') = ?2
                            OR (json_extract(d.ask, '$.askedOf') IS NULL
                                AND c.owner_kind = 'person' AND c.owner_id = ?2))",
                )
                .map_err(failed)?;
            let ids = select
                .query_map(params![organization, owner], |row| row.get::<_, String>(0))
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            let mut update = connection
                .prepare_cached(
                    "UPDATE owner_decisions
                     SET call_pause_ended_at_ms = MAX(COALESCE(call_pause_ended_at_ms, 0), ?3)
                     WHERE outcome IS NULL
                       AND NOT EXISTS (
                           SELECT 1 FROM deletions del
                           WHERE del.conversation_id = owner_decisions.conversation_id
                       )
                       AND conversation_id IN (
                           SELECT c.id FROM conversations c
                           WHERE c.organization_id = ?1
                       )
                       AND (json_extract(ask, '$.askedOf') = ?2
                            OR (json_extract(ask, '$.askedOf') IS NULL
                                AND conversation_id IN (
                                    SELECT c.id FROM conversations c
                                    WHERE c.organization_id = ?1
                                      AND c.owner_kind = 'person' AND c.owner_id = ?2
                                )))",
                )
                .map_err(failed)?;
            update
                .execute(params![organization, owner, ended])
                .map_err(failed)?;
            Ok(ids
                .into_iter()
                .filter_map(|id| ConversationId::new(&id).ok())
                .collect())
        })
    }
    fn waiting_asks_for_person(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<crate::application::WaitingPersonAsk>> {
        let (organization, person) = (organization.as_str().to_owned(), person.as_str().to_owned());
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT d.conversation_id, COALESCE(s.title, ''),
                         (ut.conversation_id IS NOT NULL), d.ask, d.call_pause_ended_at_ms,
                         COALESCE(s.updated_at_ms, d.asked_at_ms)
                     FROM owner_decisions d
                     JOIN conversations c ON c.id = d.conversation_id
                     LEFT JOIN deletions del ON del.conversation_id = d.conversation_id
                     LEFT JOIN summaries s ON s.conversation_id = d.conversation_id
                     LEFT JOIN unfinished_turns ut ON ut.conversation_id = d.conversation_id
                     WHERE d.outcome IS NULL
                       AND del.conversation_id IS NULL
                       AND c.organization_id = ?1
                       AND (json_extract(d.ask, '$.askedOf') = ?2
                            OR (json_extract(d.ask, '$.askedOf') IS NULL
                                AND c.owner_kind = 'person' AND c.owner_id = ?2))",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![organization, person], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })
                .map_err(failed)?;
            let mut waiting = Vec::new();
            for row in rows {
                let (conversation, title, running, ask, call_pause_ended, updated_at) =
                    row.map_err(failed)?;
                let Ok(conversation) = ConversationId::new(&conversation) else {
                    unreadable("owner_decisions", &conversation);
                    continue;
                };
                let Ok(mut ask) = serde_json::from_str::<OwnerAsk>(&ask) else {
                    unreadable("owner_decisions", &conversation.to_string());
                    continue;
                };
                ask.call_pause_ended_at_ms =
                    nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                        ask.call_pause_ended_at_ms,
                        call_pause_ended.and_then(|value| u64::try_from(value).ok()),
                    );
                if ask.check().is_err() {
                    unreadable("owner_decisions", &conversation.to_string());
                    continue;
                }
                let updated_at_ms = u64::try_from(updated_at).unwrap_or(ask.asked_at_ms);
                waiting.push(crate::application::WaitingPersonAsk {
                    conversation,
                    title,
                    running,
                    updated_at_ms,
                    ask,
                });
            }
            Ok(waiting)
        })
    }
    fn erase(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let id = id.clone();
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let conversation = read(&transaction, &id)?;
            let removed = transaction
                .cached_execute(
                    "DELETE FROM summaries WHERE conversation_id = ?1",
                    [id.to_string()],
                )
                .map_err(failed)?;
            transaction
                .cached_execute(
                    "DELETE FROM project_rule_questions WHERE conversation_id = ?1",
                    [id.to_string()],
                )
                .map_err(failed)?;
            transaction
                .cached_execute(
                    "DELETE FROM channel_helpers WHERE conversation_id = ?1",
                    [id.to_string()],
                )
                .map_err(failed)?;
            let changed_owner = if let Some(conversation) =
                conversation.filter(|conversation| removed > 0 && conversation.deletion().is_none())
            {
                let revision = next_revision(&transaction, conversation.owner(), false)?;
                transaction
                    .cached_execute(
                        "UPDATE conversations SET change_revision = ?1 WHERE id = ?2",
                        params![revision, id.to_string()],
                    )
                    .map_err(failed)?;
                Some(conversation.owner().clone())
            } else {
                None
            };
            transaction.commit().map_err(failed)?;
            if let Some(owner) = changed_owner {
                changes.publish(&owner);
            }
            Ok(())
        })
    }
    fn decision_by_ask(
        &self,
        conversation_id: Option<&ConversationId>,
        ask_id: &str,
    ) -> ConversationFuture<'_, Option<StoredDecisionLogRow>> {
        let conversation_id = conversation_id.map(ToString::to_string);
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT {DECISION_LOG_COLUMNS}
                     FROM owner_decisions
                     WHERE ask_id = ?1
                       AND (?2 IS NULL OR conversation_id = ?2)
                     ORDER BY rowid DESC
                     LIMIT 1"
                ))
                .map_err(failed)?;
            let mut rows = statement
                .query(params![ask_id, conversation_id])
                .map_err(failed)?;
            let Some(row) = rows.next().map_err(failed)? else {
                return Ok(None);
            };
            decode_decision_log_row(row)
        })
    }
    fn explain_decision(
        &self,
        conversation_id: &ConversationId,
        ask_id: &str,
        reason: &str,
        explained_at_ms: u64,
    ) -> ConversationFuture<'_, bool> {
        let id = conversation_id.clone();
        let ask_id = ask_id.to_owned();
        let reason = reason.to_owned();
        let changes = self.changes.clone();
        self.run(move |connection| {
            let explained_at_ms = stored_time(explained_at_ms)?;
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let changed = transaction
                .cached_execute(
                    "UPDATE owner_decisions
                     SET reason = ?3, explained_at_ms = ?4
                     WHERE conversation_id = ?1 AND ask_id = ?2 AND outcome IS NOT NULL",
                    params![id.to_string(), ask_id, reason, explained_at_ms],
                )
                .map_err(failed)?;
            let changed_owner = if changed > 0 {
                let conversation = read(&transaction, &id)?;
                if let Some(conversation) =
                    conversation.filter(|conversation| conversation.deletion().is_none())
                {
                    let current_updated: Option<i64> = transaction
                        .cached_row(
                            "SELECT updated_at_ms FROM summaries WHERE conversation_id = ?1",
                            [id.to_string()],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(failed)?;
                    if let Some(current_updated) = current_updated {
                        let max_updated = i64::try_from(LATEST_TIME_MS).unwrap_or(i64::MAX);
                        let next_updated = current_updated
                            .max(explained_at_ms)
                            .max(current_updated.saturating_add(1))
                            .min(max_updated);
                        transaction
                            .cached_execute(
                                "UPDATE summaries SET updated_at_ms = ?2 WHERE conversation_id = ?1",
                                params![id.to_string(), next_updated],
                            )
                            .map_err(failed)?;
                    }
                    let revision = next_revision(&transaction, conversation.owner(), false)?;
                    transaction
                        .cached_execute(
                            "UPDATE conversations SET change_revision = ?1 WHERE id = ?2",
                            params![revision, id.to_string()],
                        )
                        .map_err(failed)?;
                    Some(conversation.owner().clone())
                } else {
                    None
                }
            } else {
                None
            };
            transaction.commit().map_err(failed)?;
            if let Some(owner) = changed_owner {
                changes.publish(&owner);
            }
            Ok(changed > 0)
        })
    }
    fn decision_log_page(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        project_id: Option<&str>,
        cursor_rowid: Option<i64>,
        limit: usize,
    ) -> ConversationFuture<'_, DecisionLogPage> {
        let organization = organization.as_str().to_owned();
        let principal = principal.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            let fetch = limit
                .checked_add(1)
                .and_then(|value| i64::try_from(value).ok())
                .ok_or(ConversationError::InvalidInput)?;
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT {DECISION_LOG_COLUMNS}
                     FROM owner_decisions
                     WHERE organization_id = ?1
                       AND asked_of = ?2
                       AND (?3 IS NULL OR project_id = ?3)
                       AND (?4 IS NULL OR rowid < ?4)
                     ORDER BY rowid DESC
                     LIMIT ?5"
                ))
                .map_err(failed)?;
            let mut query_rows = statement
                .query(params![
                    organization,
                    principal,
                    project_id,
                    cursor_rowid,
                    fetch
                ])
                .map_err(failed)?;
            let mut collected = Vec::new();
            let mut raw_seen = 0_usize;
            let mut last_rowid = None;
            let mut has_more = false;
            while let Some(row) = query_rows.next().map_err(failed)? {
                if raw_seen == limit {
                    has_more = true;
                    break;
                }
                raw_seen += 1;
                last_rowid = row.get::<_, i64>(0).ok();
                if let Some(decoded) = decode_decision_log_row(row)? {
                    collected.push(decoded);
                }
            }
            let next_cursor_rowid = has_more.then_some(last_rowid).flatten();
            Ok(DecisionLogPage {
                rows: collected,
                next_cursor_rowid,
            })
        })
    }
    fn decision_log_all(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        project_id: Option<&str>,
    ) -> ConversationFuture<'_, Vec<StoredDecisionLogRow>> {
        let organization = organization.as_str().to_owned();
        let principal = principal.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT {DECISION_LOG_COLUMNS}
                     FROM owner_decisions
                     WHERE organization_id = ?1
                       AND asked_of = ?2
                       AND (?3 IS NULL OR project_id = ?3)
                     ORDER BY rowid DESC"
                ))
                .map_err(failed)?;
            let mut query_rows = statement
                .query(params![organization, principal, project_id])
                .map_err(failed)?;
            let mut rows = Vec::new();
            while let Some(row) = query_rows.next().map_err(failed)? {
                if let Some(decoded) = decode_decision_log_row(row)? {
                    rows.push(decoded);
                }
            }
            Ok(rows)
        })
    }
    fn delete_project_decisions(
        &self,
        organization: &OrganizationId,
        project_id: &str,
    ) -> ConversationFuture<'_, usize> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        self.run(move |connection| {
            let tx = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            project_rules::delete_project_rule_rows(&tx, &organization, &project_id)?;
            let removed = tx
                .prepare_cached(
                    "DELETE FROM owner_decisions
                     WHERE organization_id = ?1 AND project_id = ?2",
                )
                .map_err(failed)?
                .execute(params![organization, project_id])
                .map_err(failed)?;
            tx.commit().map_err(failed)?;
            Ok(removed)
        })
    }
    fn delete_decision(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        ask_id: &str,
    ) -> ConversationFuture<'_, bool> {
        let organization = organization.as_str().to_owned();
        let principal = principal.as_str().to_owned();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            let removed = connection
                .prepare_cached(
                    "DELETE FROM owner_decisions
                     WHERE organization_id = ?1 AND asked_of = ?2 AND ask_id = ?3",
                )
                .map_err(failed)?
                .execute(params![organization, principal, ask_id])
                .map_err(failed)?;
            Ok(removed > 0)
        })
    }
    fn list_project_rules(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        include_inactive: bool,
        include_history: bool,
    ) -> ConversationFuture<'_, Vec<StoredProjectRule>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_scope = owner_scope.to_owned();
        self.run(move |connection| {
            project_rules::list_project_rules(
                connection,
                &organization,
                &project_id,
                &owner_scope,
                include_inactive,
                include_history,
            )
        })
    }
    fn list_org_project_rules(
        &self,
        organization: &OrganizationId,
        owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredProjectRule>> {
        let organization = organization.as_str().to_owned();
        let owner_principal = owner_principal.to_owned();
        self.run(move |connection| {
            project_rules::list_org_project_rules(connection, &organization, &owner_principal)
        })
    }
    fn list_project_rule_proposals(
        &self,
        organization: &OrganizationId,
        project_id: Option<&str>,
        owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredProjectRuleProposal>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        let owner_principal = owner_principal.to_owned();
        self.run(move |connection| {
            project_rules::list_project_rule_proposals(
                connection,
                &organization,
                project_id.as_deref(),
                &owner_principal,
            )
        })
    }
    fn apply_project_rule_write(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        write: ProjectRuleWrite,
    ) -> ConversationFuture<'_, ProjectRuleWriteOutcome> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_scope = owner_scope.to_owned();
        self.run(move |connection| {
            project_rules::apply_project_rule_write(
                connection,
                &organization,
                &project_id,
                &owner_scope,
                write,
            )
        })
    }
    fn record_rule_question(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        row: StoredRuleQuestion,
    ) -> ConversationFuture<'_, ()> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_scope = owner_scope.to_owned();
        self.run(move |connection| {
            project_rules::record_rule_question(
                connection,
                &organization,
                &project_id,
                &owner_scope,
                row,
            )
        })
    }
    fn open_rule_questions(
        &self,
        organization: &OrganizationId,
        project_id: Option<&str>,
        owner_principal: &str,
    ) -> ConversationFuture<'_, Vec<StoredRuleQuestion>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        let owner_principal = owner_principal.to_owned();
        self.run(move |connection| {
            project_rules::open_rule_questions(
                connection,
                &organization,
                project_id.as_deref(),
                &owner_principal,
            )
        })
    }
    fn rule_question_by_ask(
        &self,
        organization: &OrganizationId,
        ask_id: &str,
    ) -> ConversationFuture<'_, Option<StoredRuleQuestion>> {
        let organization = organization.as_str().to_owned();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            project_rules::rule_question_by_ask(connection, &organization, &ask_id)
        })
    }
    fn rule_question_exists_for_source(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        source_ask_id: &str,
    ) -> ConversationFuture<'_, bool> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_scope = owner_scope.to_owned();
        let source_ask_id = source_ask_id.to_owned();
        self.run(move |connection| {
            project_rules::rule_question_exists_for_source(
                connection,
                &organization,
                &project_id,
                &owner_scope,
                &source_ask_id,
            )
        })
    }
    fn resolve_rule_question(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_scope: &str,
        resolution: crate::application::RuleQuestionResolution<'_>,
    ) -> ConversationFuture<'_, bool> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_scope = owner_scope.to_owned();
        let ask_id = resolution.ask_id.to_owned();
        let state = resolution.state.to_owned();
        let rule_id = resolution.rule_id.map(ToOwned::to_owned);
        let at_ms = resolution.at_ms;
        self.run(move |connection| {
            project_rules::resolve_rule_question(
                connection,
                &organization,
                &project_id,
                &owner_scope,
                crate::application::RuleQuestionResolution {
                    ask_id: &ask_id,
                    state: &state,
                    rule_id: rule_id.as_deref(),
                    at_ms,
                },
            )
        })
    }
    fn waiting_ask_conversations_in_project(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner_principal: Option<&str>,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner_principal = owner_principal.map(ToOwned::to_owned);
        self.run(move |connection| {
            project_rules::waiting_ask_conversations_in_project(
                connection,
                &organization,
                &project_id,
                owner_principal.as_deref(),
            )
        })
    }
    fn helper_settings(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        project_id: Option<&str>,
    ) -> ConversationFuture<'_, StoredHelperSettings> {
        let organization = organization.as_str().to_owned();
        let owner = owner.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            project_rules::helper_settings(connection, &organization, &owner, project_id.as_deref())
        })
    }
    fn update_helper_settings(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        project_id: Option<&str>,
        change: HelperSettingsChange,
        base_rev: u64,
    ) -> ConversationFuture<'_, StoredHelperSettings> {
        let organization = organization.as_str().to_owned();
        let owner = owner.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            project_rules::update_helper_settings(
                connection,
                &organization,
                &owner,
                project_id.as_deref(),
                change,
                base_rev,
            )
        })
    }
    fn channel_helper(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &PrincipalId,
    ) -> ConversationFuture<'_, Option<ConversationId>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner = owner.as_str().to_owned();
        self.run(move |connection| {
            decision_helper::channel_helper(connection, &organization, &project_id, &owner)
        })
    }
    fn register_channel_helper(
        &self,
        organization: &OrganizationId,
        project_id: &str,
        owner: &PrincipalId,
        conversation_id: &ConversationId,
        created_at_ms: u64,
    ) -> ConversationFuture<'_, ConversationId> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        let owner = owner.as_str().to_owned();
        let conversation_id = conversation_id.clone();
        self.run(move |connection| {
            decision_helper::register_channel_helper(
                connection,
                &organization,
                &project_id,
                &owner,
                &conversation_id,
                created_at_ms,
            )
        })
    }
    fn channel_helpers_in_project(
        &self,
        organization: &OrganizationId,
        project_id: &str,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        let organization = organization.as_str().to_owned();
        let project_id = project_id.to_owned();
        self.run(move |connection| {
            decision_helper::channel_helpers_in_project(connection, &organization, &project_id)
        })
    }
    fn helper_project_for_conversation(
        &self,
        conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, Option<HelperConversationBinding>> {
        let conversation_id = conversation_id.clone();
        self.run(move |connection| {
            decision_helper::helper_project_for_conversation(connection, &conversation_id)
        })
    }
    fn due_screening_asks(&self) -> ConversationFuture<'_, Vec<DueScreeningAsk>> {
        self.run(move |connection| decision_helper::due_screening_asks(connection))
    }
    fn surface_screening_ask(
        &self,
        update: SurfaceScreeningUpdate,
    ) -> ConversationFuture<'_, Option<OwnerAsk>> {
        let changes = self.changes.clone();
        self.run(move |connection| {
            let surfaced = decision_helper::surface_screening_ask(connection, update)?;
            Ok(surfaced.map(|(ask, owner)| {
                changes.publish(&owner);
                ask
            }))
        })
    }
    fn record_screening_prediction(
        &self,
        conversation_id: &ConversationId,
        ask_id: &str,
        screening_note: Option<&str>,
        prediction_json: Option<&str>,
    ) -> ConversationFuture<'_, bool> {
        let conversation_id = conversation_id.clone();
        let ask_id = ask_id.to_owned();
        let screening_note = screening_note.map(ToOwned::to_owned);
        let prediction_json = prediction_json.map(ToOwned::to_owned);
        self.run(move |connection| {
            decision_helper::record_screening_prediction(
                connection,
                &conversation_id,
                &ask_id,
                screening_note.as_deref(),
                prediction_json.as_deref(),
            )
        })
    }
    fn owed_helper_turns(
        &self,
        kind: HelperTurnKind,
        after: i64,
    ) -> ConversationFuture<'_, OwedHelperTurns> {
        self.run(move |connection| decision_helper::owed_helper_turns(connection, kind, after))
    }
    fn close_helper_turn(
        &self,
        conversation_id: &ConversationId,
        ask_id: &str,
        kind: HelperTurnKind,
        at_ms: u64,
    ) -> ConversationFuture<'_, bool> {
        let conversation_id = conversation_id.clone();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            decision_helper::close_helper_turn(connection, &conversation_id, &ask_id, kind, at_ms)
        })
    }
    fn reopen_returned_ask(&self, reopen: ReopenReturnedAsk) -> ConversationFuture<'_, bool> {
        let changes = self.changes.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            if !decision_helper::claim_reopening(&transaction, &reopen)? {
                return Ok(false);
            }
            let conversation = record_summary_in(
                &transaction,
                &reopen.conversation_id,
                &reopen.summary,
                &reopen.project_id,
                None,
            )?;
            transaction.commit().map_err(failed)?;
            changes.publish(conversation.owner());
            Ok(true)
        })
    }
    fn record_decision_change(
        &self,
        conversation_id: &ConversationId,
        ask_id: &str,
        change: DecisionChangeRecord,
    ) -> ConversationFuture<'_, bool> {
        let conversation_id = conversation_id.clone();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            decision_helper::record_decision_change(connection, &conversation_id, &ask_id, change)
        })
    }
    fn changed_decisions(
        &self,
        conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, HashMap<String, String>> {
        let conversation_id = conversation_id.clone();
        self.run(move |connection| decision_helper::changed_decisions(connection, &conversation_id))
    }
    fn record_follow_up(
        &self,
        conversation_id: &ConversationId,
        execution: &str,
        ask_id: &str,
    ) -> ConversationFuture<'_, ()> {
        let conversation_id = conversation_id.clone();
        let execution = execution.to_owned();
        let ask_id = ask_id.to_owned();
        self.run(move |connection| {
            decision_helper::record_follow_up(connection, &conversation_id, &execution, &ask_id)
        })
    }
    fn follow_ups(
        &self,
        conversation_id: &ConversationId,
    ) -> ConversationFuture<'_, HashMap<String, Vec<String>>> {
        let conversation_id = conversation_id.clone();
        self.run(move |connection| decision_helper::follow_ups(connection, &conversation_id))
    }
    fn withdraw_decision_change(
        &self,
        conversation_id: &ConversationId,
        execution: &str,
    ) -> ConversationFuture<'_, Option<String>> {
        let conversation_id = conversation_id.clone();
        let execution = execution.to_owned();
        self.run(move |connection| {
            decision_helper::withdraw_decision_change(connection, &conversation_id, &execution)
        })
    }
    fn helper_queue(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        project_id: Option<&str>,
        answered_since_ms: u64,
    ) -> ConversationFuture<'_, StoredHelperQueue> {
        let organization = organization.as_str().to_owned();
        let owner = owner.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            decision_helper::helper_queue(
                connection,
                &organization,
                &owner,
                project_id.as_deref(),
                answered_since_ms,
            )
        })
    }
    fn list_helper_notes(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        project_id: Option<&str>,
    ) -> ConversationFuture<'_, StoredHelperNotes> {
        let organization = organization.as_str().to_owned();
        let owner = owner.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        self.run(move |connection| {
            decision_helper::list_helper_notes(
                connection,
                &organization,
                &owner,
                project_id.as_deref(),
            )
        })
    }
    fn upsert_helper_note(
        &self,
        write: HelperNoteWrite,
    ) -> ConversationFuture<'_, StoredHelperNote> {
        self.run(move |connection| decision_helper::upsert_helper_note(connection, write))
    }
    fn delete_helper_note(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        project_id: Option<&str>,
        note_id: &str,
    ) -> ConversationFuture<'_, Option<String>> {
        let organization = organization.as_str().to_owned();
        let owner = owner.as_str().to_owned();
        let project_id = project_id.map(ToOwned::to_owned);
        let note_id = note_id.to_owned();
        self.run(move |connection| {
            decision_helper::delete_helper_note(
                connection,
                &organization,
                &owner,
                project_id.as_deref(),
                &note_id,
            )
        })
    }
    fn convert_notes_to_rule_pointer(
        &self,
        pointer: crate::application::HelperNoteRulePointer,
    ) -> ConversationFuture<'_, u64> {
        self.run(move |connection| {
            decision_helper::convert_notes_to_rule_pointer(connection, &pointer)
        })
    }
}

const DECISION_LOG_COLUMNS: &str = "rowid, conversation_id, organization_id, project_id, asked_of, ask, outcome, settled_by_principal, settled_at_ms, reason, explained_at_ms, changes_json, asked_at_ms, shown_at_ms, call_pause_ended_at_ms, prediction_json, surface_cause, reopened_ask_id";

fn decode_decision_log_row(
    row: &Row<'_>,
) -> Result<Option<StoredDecisionLogRow>, ConversationError> {
    let rowid: i64 = row.get(0).map_err(failed)?;
    let conversation_str: String = row.get(1).map_err(failed)?;
    let organization_id: String = row.get(2).map_err(failed)?;
    let project_id: String = row.get(3).map_err(failed)?;
    let asked_of: Option<String> = row.get(4).map_err(failed)?;
    let ask_json: String = row.get(5).map_err(failed)?;
    let outcome_json: Option<String> = row.get(6).map_err(failed)?;
    let settled_by_principal: Option<String> = row.get(7).map_err(failed)?;
    let settled_at_ms: Option<i64> = row.get(8).map_err(failed)?;
    let reason: Option<String> = row.get(9).map_err(failed)?;
    let explained_at_ms: Option<i64> = row.get(10).map_err(failed)?;
    let changes_json: String = row.get(11).map_err(failed)?;
    let asked_at_ms: i64 = row.get(12).map_err(failed)?;
    let shown_at_ms: Option<i64> = row.get(13).map_err(failed)?;
    let call_pause_ended_at_ms: Option<i64> = row.get(14).map_err(failed)?;
    let prediction_json: Option<String> = row.get(15).map_err(failed)?;
    let surface_cause: Option<String> = row.get(16).map_err(failed)?;
    let reopened_ask_id: Option<String> = row.get(17).map_err(failed)?;

    let Ok(conversation_id) = ConversationId::new(&conversation_str) else {
        unreadable("owner_decisions", &conversation_str);
        return Ok(None);
    };
    let Ok(mut ask) = serde_json::from_str::<OwnerAsk>(&ask_json) else {
        unreadable("owner_decisions", &conversation_str);
        return Ok(None);
    };
    ask.call_pause_ended_at_ms =
        nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
            ask.call_pause_ended_at_ms,
            call_pause_ended_at_ms.and_then(|value| u64::try_from(value).ok()),
        );
    if ask.check().is_err() {
        unreadable("owner_decisions", &conversation_str);
        return Ok(None);
    }
    let outcome = match outcome_json
        .map(|raw| serde_json::from_str::<OwnerDecisionOutcome>(&raw))
        .transpose()
    {
        Ok(outcome) => outcome,
        Err(_) => {
            unreadable("owner_decisions", &conversation_str);
            return Ok(None);
        }
    };
    let Ok(changes) = serde_json::from_str::<Vec<DecisionChangeRecord>>(&changes_json) else {
        unreadable("owner_decisions", &conversation_str);
        return Ok(None);
    };
    let prediction_choice = decision_helper::parse_prediction_choice(prediction_json.as_deref());
    Ok(Some(StoredDecisionLogRow {
        rowid,
        conversation_id,
        organization_id,
        project_id,
        asked_of,
        ask,
        outcome,
        settled_by_principal,
        settled_at_ms: settled_at_ms.and_then(|value| u64::try_from(value).ok()),
        reason,
        explained_at_ms: explained_at_ms.and_then(|value| u64::try_from(value).ok()),
        changes,
        asked_at_ms: u64::try_from(asked_at_ms).unwrap_or(0),
        shown_at_ms: shown_at_ms.and_then(|value| u64::try_from(value).ok()),
        prediction_choice,
        surface_cause,
        reopened_ask_id,
    }))
}

impl ConversationListing for LocalConversationStore {
    fn listed(
        &self,
        ids: &[ConversationId],
        archived: bool,
        reader: &Reader,
    ) -> ConversationFuture<'_, Vec<ListedConversation>> {
        if ids.is_empty() {
            return Box::pin(async { Ok(Vec::new()) });
        }
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        let reader = reader.clone();
        #[cfg(any(test, feature = "test-support"))]
        let query_count = self.listed_queries.clone();
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let conversation_columns = acquisition::conversation("c.");
            let summary_columns = acquisition::summary("s.");
            let held_capabilities = share_grants::held_capabilities("c.id", "?2");
            let granted = share_grants::granted("c.id", "?2");
            let granted_reader = granted_to(&reader);
            let width = StoredConversation::WIDTH;
            let unique = unique_ids(&ids);
            let mut by_id = HashMap::with_capacity(unique.len());
            for chunk in unique.chunks(BULK_READ_CHUNK_SIZE) {
                #[cfg(any(test, feature = "test-support"))]
                query_count.fetch_add(1, Ordering::Relaxed);
                let sql = format!(
                    "SELECT {conversation_columns}, {summary_columns}, {held_capabilities}
                     FROM conversations AS c
                     JOIN summaries AS s ON s.conversation_id = c.id
                     WHERE c.id IN ({}) AND c.app_namespace = '{DEFAULT_APP_NAMESPACE}'
                       AND c.role = 'standard'
                       AND s.archived = ?1
                       AND NOT EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = c.id)
                       AND (?2 IS NULL OR {granted})",
                    numbered_placeholders(3, chunk.len()),
                );
                let mut params = Vec::with_capacity(chunk.len() + 2);
                params.push(SqlValue::Integer(i64::from(archived)));
                params.push(match &granted_reader {
                    Some(receiver) => SqlValue::Text(receiver.clone()),
                    None => SqlValue::Null,
                });
                params.extend(chunk.iter().map(|id| SqlValue::Text((*id).to_owned())));
                let mut statement = transaction.prepare(&sql).map_err(failed)?;
                let mut found = statement.query(params_from_iter(params)).map_err(failed)?;
                while let Some(row) = found.next().map_err(failed)? {
                    let conversation = cells(StoredConversation::from_row(row))?
                        .and_then(StoredConversation::read);
                    let summary = cells((|| {
                        Ok(StoredSummary {
                            title: row.get(width)?,
                            preview: row.get(width + 1)?,
                            updated_at_ms: row.get(width + 2)?,
                            archived: row.get(width + 3)?,
                            ask: row.get(width + 4)?,
                        })
                    })())?
                    .and_then(StoredSummary::read);
                    if let (Some(conversation), Some(summary)) = (conversation, summary) {
                        let id = conversation.id().to_string();
                        let held = share_grants::stored_capabilities(
                            row.get(width + 5).map_err(failed)?,
                            &id,
                        )?;
                        by_id.insert(
                            id,
                            ListedConversation {
                                held,
                                conversation,
                                summary,
                            },
                        );
                    }
                }
            }
            Ok(ids.iter().filter_map(|id| by_id.get(id).cloned()).collect())
        })
    }

    fn changes(
        &self,
        catalogue: &Catalogue,
        archived: bool,
        since: u64,
        after: Option<ChangeCursor>,
        limit: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ChangedConversations> {
        let Catalogue { owner, only_of_app } = catalogue.clone();
        let reader = reader.clone();
        self.run(move |connection| {
            let app = only_of_app.as_ref().map(PrincipalId::as_str);
            let since = i64::try_from(since).map_err(|_| ConversationError::InvalidInput)?;
            let fetch = limit
                .checked_add(1)
                .and_then(|fetch| i64::try_from(fetch).ok())
                .ok_or(ConversationError::InvalidInput)?;
            let (after_revision, after_id) = match &after {
                Some(cursor) => (
                    i64::try_from(cursor.revision).map_err(|_| ConversationError::InvalidInput)?,
                    cursor.id.to_string(),
                ),
                None => (
                    since
                        .checked_add(1)
                        .ok_or(ConversationError::InvalidInput)?,
                    String::new(),
                ),
            };
            let transaction = connection.transaction().map_err(failed)?;
            admit_catalogue_target(&reader, &owner)?;
            let mut head = catalogue_head(&transaction, &owner, &reader)?;
            if let Some(cursor) = &after {
                head.revision = cursor.until;
            }
            let until = i64::try_from(head.revision).map_err(|_| ConversationError::Metadata)?;
            let [organization_id, owner_kind, owner_id] = owned_by(&owner);
            let mut rows = if since > 0 {
                departures(
                    &transaction,
                    (&owner, app),
                    &reader,
                    (after_revision, &after_id),
                    until,
                    fetch,
                )?
            } else {
                Vec::new()
            };
            let mut statement = transaction
                .prepare_cached(&format!(
                    "SELECT {}, c.change_revision,
                            EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = c.id),
                            s.conversation_id IS NOT NULL, {}, {}, {}
                     FROM conversations AS c
                     LEFT JOIN summaries AS s ON s.conversation_id = c.id
                     WHERE c.organization_id = ?1 AND c.owner_kind = ?2 AND c.owner_id = ?3
                       AND c.app_namespace = '{DEFAULT_APP_NAMESPACE}'
                       AND c.role = 'standard'
                       AND (c.change_revision > ?4 OR (c.change_revision = ?4 AND c.id > ?5))
                       AND c.change_revision <= ?8
                       AND (?9 IS NULL OR c.made_for = ?9 OR c.creator_id = ?9)
                       AND (?7 IS NULL OR {})
                     ORDER BY c.change_revision, c.id LIMIT ?6",
                    acquisition::conversation("c."),
                    acquisition::summary("s."),
                    share_grants::held_capabilities("c.id", "?7"),
                    acquisition::text("c.id", MAX_ID_BYTES, false),
                    share_grants::granted("c.id", "?7"),
                ))
                .map_err(failed)?;
            let mut found = statement
                .query(params![
                    organization_id,
                    owner_kind,
                    owner_id,
                    after_revision,
                    after_id,
                    fetch,
                    granted_to(&reader),
                    until,
                    app,
                ])
                .map_err(failed)?;
            let width = StoredConversation::WIDTH;
            while let Some(row) = found.next().map_err(failed)? {
                let revision: i64 = row.get(width).map_err(failed)?;
                let position = row
                    .get::<_, String>(width + 9)
                    .ok()
                    .and_then(|name| ConversationId::new(&name).ok())
                    .zip(u64::try_from(revision).ok())
                    .map(|(id, revision)| ChangeCursor {
                        revision,
                        id,
                        until: head.revision,
                    });
                let stored = cells(StoredConversation::from_row(row))?;
                let (Some(stored), Some(cursor)) = (stored, position.clone()) else {
                    unreadable("conversations", "unreadable");
                    rows.push((revision, position, None));
                    continue;
                };
                let name = stored.id.clone();
                let deleted: bool = row.get(width + 1).map_err(failed)?;
                let summarized: bool = row.get(width + 2).map_err(failed)?;
                let summary = if summarized {
                    cells((|| {
                        Ok(StoredSummary {
                            title: row.get(width + 3)?,
                            preview: row.get(width + 4)?,
                            updated_at_ms: row.get(width + 5)?,
                            archived: row.get(width + 6)?,
                            ask: row.get(width + 7)?,
                        })
                    })())?
                    .and_then(StoredSummary::read)
                } else {
                    None
                };
                let changed = if deleted || !summarized {
                    Changed::Removed(cursor.id.clone())
                } else {
                    match (stored.read(), summary) {
                        (Some(conversation), Some(summary)) if summary.archived() == archived => {
                            Changed::Listed(Box::new(ListedConversation {
                                held: share_grants::stored_capabilities(
                                    row.get(width + 8).map_err(failed)?,
                                    &name,
                                )?,
                                conversation,
                                summary,
                            }))
                        }
                        (Some(_), Some(_)) => Changed::Removed(cursor.id.clone()),
                        (conversation, _) => {
                            let table = if conversation.is_none() {
                                "conversations"
                            } else {
                                "summaries"
                            };
                            unreadable(table, &name);
                            rows.push((revision, position, None));
                            continue;
                        }
                    }
                };
                rows.push((revision, position, Some(changed)));
            }
            rows.sort_by_key(|(revision, ..)| *revision);
            let more = rows.len() > limit;
            rows.truncate(limit);
            let last = rows.iter().rev().find_map(|(_, cursor, _)| cursor.clone());
            let next = match more {
                true => Some(last.ok_or(ConversationError::Metadata)?),
                false => None,
            };
            let read = rows.len();
            let rows: Vec<_> = rows
                .into_iter()
                .filter_map(|(_, cursor, changed)| cursor.zip(changed))
                .collect();
            Ok(ChangedConversations {
                head,
                unreadable: read - rows.len(),
                rows,
                next,
            })
        })
    }

    fn owners_of_app(
        &self,
        organization: &OrganizationId,
        app: &PrincipalId,
    ) -> ConversationFuture<'_, Vec<Owner>> {
        let organization = organization.as_str().to_owned();
        let app = app.as_str().to_owned();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(
                    "SELECT DISTINCT owner_kind, owner_id FROM conversations
                     WHERE organization_id = ?1 AND (made_for = ?2 OR creator_id = ?2)
                       AND NOT EXISTS (SELECT 1 FROM deletions AS d
                                       WHERE d.conversation_id = conversations.id)
                     ORDER BY owner_kind, owner_id",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([&organization, &app], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(failed)?;
            rows.map(|row| {
                let (kind, id) = row.map_err(failed)?;
                stored_owner(organization.clone(), &kind, &id).ok_or(ConversationError::Metadata)
            })
            .collect()
        })
    }

    fn owners(&self) -> ConversationFuture<'_, Vec<Owner>> {
        self.run(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT organization_id, owner_kind, owner_id FROM catalogue_owners \
                     ORDER BY organization_id, owner_kind, owner_id",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(organization, kind, id)| {
                    stored_owner(organization, &kind, &id).ok_or(ConversationError::Metadata)
                })
                .collect()
        })
    }

    fn list(
        &self,
        owner: &Owner,
        archived: bool,
        limit: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ListedConversations> {
        let owner = owner.clone();
        let reader = reader.clone();
        #[cfg(any(test, feature = "test-support"))]
        let pause = self
            .list_snapshot_pause
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.run(move |connection| {
            let limit = i64::try_from(limit).map_err(|_| ConversationError::InvalidInput)?;
            let transaction = connection.transaction().map_err(failed)?;
            admit_catalogue_target(&reader, &owner)?;
            let head = if granted_to(&reader).is_some() {
                Some(catalogue_head(&transaction, &owner, &reader)?)
            } else {
                None
            };
            #[cfg(any(test, feature = "test-support"))]
            if let Some((entered, resume)) = pause {
                entered.wait();
                resume.wait();
            }
            let mut statement = transaction.prepare(&list_query()).map_err(failed)?;
            let mut rows = statement
                .query(params![
                    owner.organization().as_str(),
                    owner.subject().kind(),
                    owner.subject().id(),
                    archived,
                    limit,
                    granted_to(&reader),
                ])
                .map_err(failed)?;
            let mut listed = ListedConversations {
                head,
                ..ListedConversations::default()
            };
            while let Some(row) = rows.next().map_err(failed)? {
                let conversation = StoredConversation::from_row(row);
                let summary = (|| {
                    Ok(StoredSummary {
                        title: row.get(StoredConversation::WIDTH)?,
                        preview: row.get(StoredConversation::WIDTH + 1)?,
                        updated_at_ms: row.get(StoredConversation::WIDTH + 2)?,
                        archived: row.get(StoredConversation::WIDTH + 3)?,
                        ask: row.get(StoredConversation::WIDTH + 4)?,
                    })
                })();
                let conversation = cells(conversation)?;
                let name = conversation
                    .as_ref()
                    .map(|stored| stored.id.as_str())
                    .unwrap_or("unreadable")
                    .to_owned();
                let conversation = conversation.and_then(StoredConversation::read);
                let summary = cells(summary)?.and_then(StoredSummary::read);
                match (conversation, summary) {
                    (Some(conversation), Some(summary)) => {
                        listed.conversations.push(ListedConversation {
                            held: share_grants::stored_capabilities(
                                row.get(StoredConversation::WIDTH + 5).map_err(failed)?,
                                &conversation.id().to_string(),
                            )?,
                            conversation,
                            summary,
                        });
                    }
                    (conversation, _) => {
                        listed.unreadable += 1;
                        let table = if conversation.is_none() {
                            "conversations"
                        } else {
                            "summaries"
                        };
                        unreadable(table, &name);
                    }
                }
            }
            Ok(listed)
        })
    }

    fn observe(
        &self,
        owner: &Owner,
        archived: bool,
        cursor: Option<ObservationCursor>,
        max_entries: usize,
        reader: &Reader,
    ) -> ConversationFuture<'_, ObservedConversations> {
        let max_entries = max_entries.clamp(1, MAX_CATALOGUE_ENTRIES);
        let owner = owner.clone();
        let reader = reader.clone();
        Box::pin(async move {
            let head = ConversationCatalogue::head(self, &owner, &reader).await?;
            if head.revision == 0 {
                return if cursor.is_some() {
                    Err(ConversationError::CatalogueInvalidRequest)
                } else {
                    Ok(ObservedConversations {
                        conversations: Vec::new(),
                        complete: true,
                        cursor: None,
                    })
                };
            }
            let boundary = cursor
                .as_ref()
                .map(|cursor| cursor.boundary)
                .unwrap_or(head.revision);
            let incarnation =
                Id::new(&head.incarnation).map_err(|_| ConversationError::Metadata)?;
            let scope = Scope::new(
                Id::new("observe-receiver").map_err(|_| ConversationError::Metadata)?,
                Id::new("observe-origin").map_err(|_| ConversationError::Metadata)?,
                conversation_catalogue_stream(&owner),
                incarnation,
                conversation_catalogue_schema(),
                Id::new("observe-epoch").map_err(|_| ConversationError::Metadata)?,
            );
            let pass_cursor = match &cursor {
                Some(cursor) if cursor.incarnation != head.incarnation => {
                    return Err(ConversationError::CatalogueInvalidRequest);
                }
                Some(cursor) => Some(EntryKey {
                    creation: cursor.creation,
                    id: Id::new(cursor.id.to_string())
                        .map_err(|_| ConversationError::CatalogueInvalidRequest)?,
                }),
                None => None,
            };
            let page = match ConversationCatalogue::page(
                self,
                CataloguePageRequest {
                    owner: owner.clone(),
                    reader: reader.clone(),
                    manifest: ManifestRequest {
                        pass: CataloguePass {
                            scope,
                            completed: 0,
                            boundary,
                            cursor: pass_cursor,
                            generation: 1,
                        },
                        max_entries,
                    },
                },
            )
            .await
            {
                Ok(page) => page,
                Err(ConversationError::Metadata) => {
                    return Ok(ObservedConversations {
                        conversations: Vec::new(),
                        complete: false,
                        cursor: None,
                    });
                }
                Err(error) => return Err(error),
            };
            let mut conversations = Vec::new();
            let mut unreadable = false;
            for entry in &page.entries {
                if entry.deleted {
                    continue;
                }
                let value = match ConversationCatalogue::resolve(
                    self,
                    &owner,
                    &reader,
                    head.incarnation.as_str(),
                    &entry.key.id,
                )
                .await
                {
                    Ok(value) => value,
                    Err(ConversationError::Metadata) => {
                        unreadable = true;
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                let Some(value) = value else {
                    continue;
                };
                if value.descriptor.deleted
                    || value.conversation.deletion().is_some()
                    || !value.conversation.allows(&owner)
                {
                    continue;
                }
                let Some(summary) = value.summary else {
                    continue;
                };
                if summary.archived() != archived {
                    continue;
                }
                conversations.push(ListedConversation {
                    held: value.descriptor.held,
                    conversation: value.conversation,
                    summary,
                });
            }
            let next = if unreadable {
                None
            } else {
                page.entries
                    .last()
                    .filter(|_| page.has_more)
                    .map(|last| ObservationCursor {
                        incarnation: head.incarnation.clone(),
                        boundary,
                        creation: last.key.creation,
                        id: last.key.id.clone(),
                    })
            };
            Ok(ObservedConversations {
                conversations,
                complete: !unreadable && !page.has_more && next.is_none(),
                cursor: next,
            })
        })
    }
}

impl ConversationCatalogue for LocalConversationStore {
    fn head(&self, owner: &Owner, reader: &Reader) -> ConversationFuture<'_, CatalogueHead> {
        let owner = owner.clone();
        let reader = reader.clone();
        self.run(move |connection| {
            admit_catalogue_target(&reader, &owner)?;
            let transaction = connection.transaction().map_err(failed)?;
            catalogue_head(&transaction, &owner, &reader)
        })
    }

    fn page(&self, request: CataloguePageRequest) -> ConversationFuture<'_, CataloguePage> {
        let CataloguePageRequest {
            owner,
            reader,
            manifest,
        } = request;
        if validate_manifest_request(&manifest, MAX_CATALOGUE_ENTRIES).is_err() {
            return Box::pin(async { Err(ConversationError::CatalogueInvalidRequest) });
        }
        self.run(move |connection| {
            let pass = &manifest.pass;
            admit_catalogue_target(&reader, &owner)?;
            let incarnation = pass.scope.incarnation().as_str();
            let limit = manifest.max_entries;
            let (completed, boundary, fetch) = (
                i64::try_from(pass.completed).map_err(|_| ConversationError::CatalogueInvalidRequest)?,
                i64::try_from(pass.boundary).map_err(|_| ConversationError::CatalogueInvalidRequest)?,
                limit.checked_add(1).and_then(|fetch| i64::try_from(fetch).ok()).ok_or(ConversationError::CatalogueInvalidRequest)?,
            );
            let cursor = pass.cursor.as_ref().map(|key| i64::try_from(key.creation).map_err(|_| ConversationError::CatalogueInvalidRequest)).transpose()?;
            let cursor_id = pass.cursor.as_ref().map(|key| ConversationId::new(key.id.as_str()).map(|id| id.to_string()).map_err(|_| ConversationError::CatalogueInvalidRequest)).transpose()?.unwrap_or_default();
            let transaction = connection.transaction().map_err(failed)?;
            catalogue_incarnation(&transaction, incarnation)?;
            let head = owner_head(&transaction, &owner)?;
            let head = match granted_to(&reader) {
                None => head,
                Some(receiver) => granted_head(&transaction, &owner, &receiver)?,
            };
            if boundary > head {
                return Err(ConversationError::CatalogueInvalidRequest);
            }
            let mut statement = transaction.prepare(&format!(
                "SELECT {}, creation_revision, change_revision,
                        EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = conversations.id),
                        {}
                 FROM conversations WHERE {OWNED_BY}
                   AND app_namespace = '{DEFAULT_APP_NAMESPACE}'
                   AND role = 'standard'
                   AND creation_revision <= ?4 AND change_revision > ?5
                   AND (creation_revision > ?6 OR (creation_revision = ?6 AND id > ?7))
                   AND (?9 IS NULL OR {})
                 ORDER BY creation_revision, id LIMIT ?8",
                acquisition::conversation(""),
                share_grants::held_capabilities("conversations.id", "?9"),
                share_grants::granted("conversations.id", "?9"),
            )).map_err(failed)?;
            let [organization_id, owner_kind, owner_id] = owned_by(&owner);
            let mut rows = statement.query(params![
                organization_id, owner_kind, owner_id, boundary, completed,
                cursor.unwrap_or(0), cursor_id, fetch, granted_to(&reader),
            ]).map_err(failed)?;
            let mut entries = Vec::with_capacity(limit + 1);
            while let Some(row) = rows.next().map_err(failed)? {
                let stored = cells(catalogue_descriptor(row))?
                    .ok_or_else(|| unreadable("conversations", "unreadable"))?;
                entries.push(checked_descriptor(stored, &owner)?);
            }
            let has_more = entries.len() > limit;
            entries.truncate(limit);
            Ok(CataloguePage { entries, has_more })
        })
    }

    fn resolve(
        &self,
        owner: &Owner,
        reader: &Reader,
        incarnation: &str,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<CatalogueValue>> {
        let incarnation = match Id::new(incarnation) {
            Ok(incarnation) => incarnation,
            Err(_) => return Box::pin(async { Err(ConversationError::CatalogueInvalidRequest) }),
        };
        let (owner, id) = (owner.clone(), id.clone());
        let receiver = granted_to(reader);
        let reader = reader.clone();
        self.run(move |connection| {
            admit_catalogue_target(&reader, &owner)?;
            let transaction = connection.transaction().map_err(failed)?;
            catalogue_incarnation(&transaction, incarnation.as_str())?;
            owner_head(&transaction, &owner)?;
            let row = transaction
                .cached_row(
                    &format!(
                        "SELECT creation_revision, change_revision,
                        EXISTS (SELECT 1 FROM deletions WHERE conversation_id = ?1),
                        {}
                 FROM conversations WHERE id = ?1 AND organization_id = ?2
                   AND owner_kind = ?3 AND owner_id = ?4
                   AND app_namespace = '{DEFAULT_APP_NAMESPACE}'
                   AND role = 'standard'
                   AND (?5 IS NULL OR {})",
                        share_grants::held_capabilities("conversations.id", "?5"),
                        share_grants::granted("conversations.id", "?5")
                    ),
                    params![
                        id.to_string(),
                        owner.organization().as_str(),
                        owner.subject().kind(),
                        owner.subject().id(),
                        receiver
                    ],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, bool>(2)?,
                            row.get::<_, Option<String>>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(failed)?;
            let Some((creation, revision, deleted, held)) = row else {
                return Ok(None);
            };
            let held = share_grants::stored_capabilities(held, &id.to_string())?;
            let conversation = read(&transaction, &id)?
                .ok_or_else(|| unreadable("conversations", &id.to_string()))?;
            if !conversation.allows(&owner) || conversation.deletion().is_some() != deleted {
                return Err(unreadable("conversations", &id.to_string()));
            }

            let descriptor = CatalogueDescriptor {
                key: CatalogueKey {
                    creation: u64::try_from(creation).map_err(|_| ConversationError::Metadata)?,
                    id: id.clone(),
                },
                revision: u64::try_from(revision).map_err(|_| ConversationError::Metadata)?,
                deleted,
                app_namespace: conversation.app_namespace().clone(),
                held,
            };
            if descriptor.key.creation == 0 || descriptor.revision < descriptor.key.creation {
                return Err(unreadable("conversations", &id.to_string()));
            }
            let summary = if deleted {
                None
            } else {
                let stored = transaction
                    .cached_row(
                        &format!(
                            "SELECT {} FROM summaries WHERE conversation_id = ?1",
                            acquisition::summary("")
                        ),
                        [id.to_string()],
                        |row| {
                            Ok(StoredSummary {
                                title: row.get(0)?,
                                preview: row.get(1)?,
                                updated_at_ms: row.get(2)?,
                                archived: row.get(3)?,
                                ask: row.get(4)?,
                            })
                        },
                    )
                    .optional()
                    .map_err(failed)?;
                stored
                    .map(|stored| {
                        stored
                            .read()
                            .ok_or_else(|| unreadable("summaries", &id.to_string()))
                    })
                    .transpose()?
            };
            Ok(Some(CatalogueValue {
                descriptor,
                conversation,
                summary,
            }))
        })
    }
}

impl WatchCatalogue for LocalConversationStore {
    fn watch(&self, owner: &Owner) -> CatalogueChangeWatch {
        self.changes.watch(owner.clone())
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::application::{
        ChangePage, ConversationCaller, ConversationDependencies, ConversationLimits,
        ConversationService, ListChange, ListScope, Reader,
    };
    use crate::conversation_test_support::{
        access_policy, claude_erasers, in_process_environment, only, runtime_message_commit_clock,
        AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit, InMemoryStorage,
        Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock,
        DELETION_BUDGETS,
    };
    use crate::domain::{Conversation, Creation};
    use nessa_auth_ports::application::ports::Clock;
    use nessa_session_view::domain::{
        ConversationApprovalMode, ConversationModelId, ConversationSummary,
    };
    use nessa_session_view::view::{
        AskUndo, DecisionActor, OwnerAsk, OwnerAskChoice, SettleKind, Settlement,
    };
    use nessa_types::agents::AgentId;

    #[tokio::test]
    async fn explain_decision_publishes_catalogue_and_live_change_events() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("conversations");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = Arc::new(
            LocalConversationStore::open(&private.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(access_policy()),
        );
        let provider = Arc::new(ProviderFactory::default());
        let clock = Arc::new(TestClock);
        let now_ms = clock.unix_milliseconds();
        let service = ConversationService::new(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: only(Arc::new(Provider::new(provider))),
                storage: Arc::new(InMemoryStorage::new()),
                metadata: store.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: store.clone(),
                listing: store.clone(),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: runtime_message_commit_clock(),
                clock,
                environment: in_process_environment(),
            },
            ConversationLimits::default(),
            Some("/workspace".into()),
        )
        .unwrap();

        let organization = OrganizationId::new("org").unwrap();
        let principal = PrincipalId::new("owner").unwrap();
        let owner = Owner::person(organization.clone(), principal.clone());
        let conversation_id = ConversationId::new("00000000-0000-4000-8000-000000000011").unwrap();
        let creation = Creation::new(
            owner.clone(),
            principal.clone(),
            "desktop".into(),
            "create-1".into(),
            now_ms.saturating_sub(1_000),
        )
        .unwrap();
        let conversation = Conversation::new(
            conversation_id.clone(),
            creation,
            AgentId::parse("claude").unwrap(),
            ConversationModelId::new("claude-sonnet-4").unwrap(),
            ConversationApprovalMode::Auto,
        );
        ConversationRepository::create(store.as_ref(), conversation)
            .await
            .unwrap();

        let ask_id = "b".repeat(32);
        let ask = OwnerAsk {
            ask_id: ask_id.clone(),
            question: "Pick a plan?".into(),
            summary: None,
            background: None,
            steps: Vec::new(),
            assumptions: Vec::new(),
            choices: vec![
                OwnerAskChoice {
                    label: "Plan A".into(),
                    consequence: "Fast".into(),
                    undo: Some(AskUndo::Easy),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: "Plan B".into(),
                    consequence: "Safe".into(),
                    undo: Some(AskUndo::Costly),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
            ],
            recommended: 0,
            reason: "Recommended".into(),
            auto_pick: None,
            access: None,
            asked_of: Some(principal.as_str().to_owned()),
            asked_at_ms: now_ms.saturating_sub(500),
            shown_at_ms: Some(now_ms.saturating_sub(500)),
            call_pause_ended_at_ms: None,
            kind: nessa_session_view::view::OwnerAskKind::Decision,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
        };
        let asked_summary = ConversationSummary::after_asking(None, ask);
        ConversationSummaries::record(
            store.as_ref(),
            &conversation_id,
            asked_summary.clone(),
            "default",
            None,
        )
        .await
        .unwrap();
        let settled_summary = asked_summary.answering(
            Some(&ask_id),
            "Plan B",
            Settlement {
                by: DecisionActor::Pill,
                kind: SettleKind::Decided,
            },
            now_ms,
        );
        ConversationSummaries::record(
            store.as_ref(),
            &conversation_id,
            settled_summary,
            "default",
            Some(principal.as_str()),
        )
        .await
        .unwrap();

        let caller = ConversationCaller {
            organization_id: organization,
            principal_id: principal.clone(),
            surface_id: "desktop".into(),
            action_id: "explain-notify-test".into(),
            person: None,
        };
        let scope = ListScope {
            reader: &Reader::Owner,
            owner: &principal,
            policy: None,
        };
        let before = service
            .list_changes(
                caller.clone(),
                false,
                &scope,
                &Catalogue::whole(owner.clone()),
                ChangePage {
                    since: 0,
                    after: None,
                    limit: 16,
                },
            )
            .await
            .unwrap();
        let before_updated_at_ms = before
            .rows
            .iter()
            .find_map(|(_, row)| match row {
                ListChange::Listed(entry)
                    if entry.conversation_id == conversation_id.to_string() =>
                {
                    Some(entry.updated_at_ms)
                }
                _ => None,
            })
            .unwrap();

        let mut catalogue_watch = store.watch(&owner);
        let mut live_watch = service.live_changes(&conversation_id);
        let _ = live_watch.borrow_and_update();

        let outcome = service
            .explain_decision(
                caller.clone(),
                Some(conversation_id.clone()),
                ask_id.clone(),
                "Keep Fridays quiet".into(),
            )
            .await
            .unwrap();
        assert_eq!(outcome.reason, "Keep Fridays quiet");

        let watch_state =
            crate::timer::clock::timeout(Duration::from_secs(1), catalogue_watch.changed())
                .await
                .expect("explain_decision must wake catalogue watcher");
        assert_eq!(watch_state, crate::application::CatalogueWatchState::Dirty);
        assert!(live_watch.has_changed().unwrap());

        let after = service
            .list_changes(
                caller,
                false,
                &scope,
                &Catalogue::whole(owner.clone()),
                ChangePage {
                    since: before.head.revision,
                    after: None,
                    limit: 16,
                },
            )
            .await
            .unwrap();
        assert!(after.head.revision > before.head.revision);
        let after_updated_at_ms = after
            .rows
            .iter()
            .find_map(|(_, row)| match row {
                ListChange::Listed(entry)
                    if entry.conversation_id == conversation_id.to_string() =>
                {
                    Some(entry.updated_at_ms)
                }
                _ => None,
            })
            .expect("explained conversation must appear in list_changes");
        assert!(after_updated_at_ms > before_updated_at_ms);
    }

    #[tokio::test]
    async fn explain_decision_clamps_summary_updated_at_to_latest_time_ms() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("conversations");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = Arc::new(
            LocalConversationStore::open(&private.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(access_policy()),
        );

        let organization = OrganizationId::new("org").unwrap();
        let principal = PrincipalId::new("owner").unwrap();
        let owner = Owner::person(organization, principal.clone());
        let conversation_id = ConversationId::new("00000000-0000-4000-8000-000000000012").unwrap();
        let creation = Creation::new(
            owner,
            principal.clone(),
            "desktop".into(),
            "create-boundary".into(),
            LATEST_TIME_MS.saturating_sub(1_000),
        )
        .unwrap();
        let conversation = Conversation::new(
            conversation_id.clone(),
            creation,
            AgentId::parse("claude").unwrap(),
            ConversationModelId::new("claude-sonnet-4").unwrap(),
            ConversationApprovalMode::Auto,
        );
        ConversationRepository::create(store.as_ref(), conversation)
            .await
            .unwrap();

        let ask_id = "c".repeat(32);
        let ask = OwnerAsk {
            ask_id: ask_id.clone(),
            question: "Pick a boundary?".into(),
            summary: None,
            background: None,
            steps: Vec::new(),
            assumptions: Vec::new(),
            choices: vec![
                OwnerAskChoice {
                    label: "Plan A".into(),
                    consequence: "Fast".into(),
                    undo: Some(AskUndo::Easy),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: "Plan B".into(),
                    consequence: "Safe".into(),
                    undo: Some(AskUndo::Costly),
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
            ],
            recommended: 0,
            reason: "Recommended".into(),
            auto_pick: None,
            access: None,
            asked_of: Some(principal.as_str().to_owned()),
            asked_at_ms: LATEST_TIME_MS.saturating_sub(500),
            shown_at_ms: Some(LATEST_TIME_MS.saturating_sub(500)),
            call_pause_ended_at_ms: None,
            kind: nessa_session_view::view::OwnerAskKind::Decision,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
        };
        let asked_summary = ConversationSummary::after_asking(None, ask);
        ConversationSummaries::record(
            store.as_ref(),
            &conversation_id,
            asked_summary.clone(),
            "default",
            None,
        )
        .await
        .unwrap();
        let settled_summary = asked_summary.answering(
            Some(&ask_id),
            "Plan B",
            Settlement {
                by: DecisionActor::Pill,
                kind: SettleKind::Decided,
            },
            LATEST_TIME_MS,
        );
        ConversationSummaries::record(
            store.as_ref(),
            &conversation_id,
            settled_summary,
            "default",
            Some(principal.as_str()),
        )
        .await
        .unwrap();

        let initial = ConversationSummaries::load(store.as_ref(), &conversation_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(initial.updated_at_ms(), LATEST_TIME_MS);

        assert!(ConversationSummaries::explain_decision(
            store.as_ref(),
            &conversation_id,
            &ask_id,
            "At boundary",
            LATEST_TIME_MS,
        )
        .await
        .unwrap());
        let at_boundary = ConversationSummaries::load(store.as_ref(), &conversation_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(at_boundary.updated_at_ms(), LATEST_TIME_MS);

        assert!(ConversationSummaries::explain_decision(
            store.as_ref(),
            &conversation_id,
            &ask_id,
            "Past boundary",
            LATEST_TIME_MS.saturating_add(500),
        )
        .await
        .unwrap());
        let past_boundary = ConversationSummaries::load(store.as_ref(), &conversation_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(past_boundary.updated_at_ms(), LATEST_TIME_MS);
        let row =
            ConversationSummaries::decision_by_ask(store.as_ref(), Some(&conversation_id), &ask_id)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(row.reason.as_deref(), Some("Past boundary"));
    }
}

#[cfg(test)]
mod owner_head_tests {
    use super::*;

    fn test_connection() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(DEFINITION).unwrap();
        connection
    }

    fn person_owner(org: &str, id: &str) -> Owner {
        Owner::person(
            OrganizationId::new(org).unwrap(),
            PrincipalId::new(id).unwrap(),
        )
    }

    fn insert_owner_head(connection: &Connection, owner: &Owner, head: i64) {
        let [org, kind, owner_id] = owned_by(owner);
        connection
            .execute(
                "INSERT INTO catalogue_owners (organization_id, owner_kind, owner_id, head)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (organization_id, owner_kind, owner_id) DO UPDATE SET head = excluded.head",
                params![org, kind, owner_id, head],
            )
            .unwrap();
    }

    fn insert_conversation(connection: &Connection, owner: &Owner, id: &str, revision: i64) {
        let [org, kind, owner_id] = owned_by(owner);
        connection
            .execute(
                "INSERT INTO conversations (
                     id, organization_id, owner_kind, owner_id,
                     creator_surface, creator_id, creation_action, creation_requested_at_ms,
                     agent, model, approval_mode, creation_revision, change_revision,
                     creation_owner_kind, creation_owner_id
                 ) VALUES (?1, ?2, ?3, ?4, 'desktop', 'alice', 'create', 1, 'claude', 'sonnet', 'ask', ?5, ?5, ?3, ?4)",
                params![id, org, kind, owner_id, revision],
            )
            .unwrap();
    }

    fn insert_departure(connection: &Connection, owner: &Owner, id: &str, revision: i64) {
        let [org, kind, owner_id] = owned_by(owner);
        connection
            .execute(
                "INSERT INTO owner_transfers (
                     conversation_id, organization_id, from_kind, from_id,
                     to_kind, to_id, initiator_id, surface, action, at_ms, departure_revision
                 ) VALUES (?1, ?2, ?3, ?4, 'person', 'bob', 'alice', 'desktop', 'transfer', 1, ?5)",
                params![id, org, kind, owner_id, revision],
            )
            .unwrap();
    }

    #[test]
    fn owner_head_matches_across_empty_conversations_departures_and_owners() {
        let connection = test_connection();
        let alice = person_owner("org", "alice");
        let bob = person_owner("org", "bob");

        assert_eq!(owner_head(&connection, &alice).unwrap(), 0);

        insert_owner_head(&connection, &alice, 3);
        insert_conversation(&connection, &alice, "c-1", 1);
        insert_conversation(&connection, &alice, "c-3", 3);
        assert_eq!(owner_head(&connection, &alice).unwrap(), 3);
        assert_eq!(owner_head(&connection, &bob).unwrap(), 0);

        insert_owner_head(&connection, &bob, 9);
        insert_departure(&connection, &bob, "c-dep-9", 9);
        assert_eq!(owner_head(&connection, &bob).unwrap(), 9);
        assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

        insert_departure(&connection, &alice, "c-dep-2", 2);
        assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

        insert_departure(&connection, &alice, "c-dep-3", 3);
        assert_eq!(owner_head(&connection, &alice).unwrap(), 3);

        insert_owner_head(&connection, &alice, 5);
        insert_departure(&connection, &alice, "c-dep-5", 5);
        assert_eq!(owner_head(&connection, &alice).unwrap(), 5);
    }

    #[test]
    fn owner_head_uses_indexed_maxima_within_vm_step_budget() {
        let connection = test_connection();
        let alice = person_owner("org", "alice");
        let total_conversations = 500_i64;
        let total_departures = 50_i64;
        let highest = total_conversations + total_departures;

        insert_owner_head(&connection, &alice, highest);
        for revision in 1..=total_conversations {
            insert_conversation(&connection, &alice, &format!("c-{revision}"), revision);
        }
        for offset in 1..=total_departures {
            let revision = total_conversations + offset;
            insert_departure(&connection, &alice, &format!("d-{revision}"), revision);
        }

        assert_eq!(owner_head(&connection, &alice).unwrap(), highest);

        let mut statement = connection.prepare(OWNER_HEAD_LATEST_SQL).unwrap();
        let latest: Option<i64> = statement
            .query_row(owned_by(&alice), |row| row.get(0))
            .unwrap();
        assert_eq!(latest, Some(highest));

        let vm_steps = statement.get_status(rusqlite::StatementStatus::VmStep);
        assert!(
            vm_steps < 100,
            "expected indexed maxima to stay under 100 VM steps, got {vm_steps}"
        );
    }
}
