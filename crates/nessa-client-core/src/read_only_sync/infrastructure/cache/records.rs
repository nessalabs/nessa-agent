use super::{raw_records, reset, rows};
use crate::read_only_sync::{
    application::{
        driver::TranscriptCache, offline::SavedTranscript, CacheError, CachePolicy, CachedProgress,
        ResetReceipt,
    },
    domain::CacheReset,
};
use nessa_auth::application::ports::Clock;
use nessa_local_database::{
    rusqlite::{Connection, TransactionBehavior},
    OpenError, Schema,
};
use nessa_projection::{earlier_turns, retained_activity, retained_view, NoMcpToolUis};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::{ConversationBound, ConversationEarlier};
use nessa_sdk::application::agent_execution::sessions::{CommittedStatus, StorageError};
use nessa_sdk::infrastructure::session_storage::{
    TranscriptError, TranscriptFold, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
};
use nessa_sync::replication::{
    application::{ReplicaStore, StoreError},
    domain::{Checkpoint, CommitPlan, Id, Scope},
    infrastructure::{MAX_PAGE_PAYLOAD, MAX_PAGE_RECORDS},
};
use std::collections::HashSet;
use std::{path::Path, sync::Arc};
use uuid::Uuid;

/// A page of history from a retained fold, or why there is none.
pub(crate) enum EarlierFold {
    /// This cache has no retained transcript for the conversation.
    Absent,
    /// The transcript is retained, and the point is not in it.
    Invalid,
    /// The turns before the point.
    Page(ConversationEarlier),
}

/// The existing cache transaction about to publish durable record progress.
#[cfg(feature = "joined-record-pilot")]
#[doc(hidden)]
pub struct RecordCommitIntent<'a>(&'a CommitPlan);

#[cfg(feature = "joined-record-pilot")]
impl RecordCommitIntent<'_> {
    pub(crate) fn scope(&self) -> &Scope {
        self.0.expected().scope()
    }

    #[cfg(feature = "test-support")]
    pub fn plan(&self) -> &CommitPlan {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckpointAccess {
    Normal,
    #[cfg(feature = "joined-record-pilot")]
    Held,
}

/// Notifies an observer after a retained conversation has committed new facts.
pub type TranscriptAdvanced = Arc<dyn Fn(&ConversationId) + Send + Sync>;

struct LoadedTranscript {
    progress: Option<CachedProgress>,
    fold: TranscriptFold,
}

/// A single selected transcript is retained in memory. Other transcripts remain
/// durable in the same private database and are restored when selected.
pub(crate) struct ReadOnlyCache {
    pub(super) connection: Connection,
    pub(super) policy: CachePolicy,
    pub(super) clock: Arc<dyn Clock>,
    loaded: Option<LoadedTranscript>,
    refusal: Option<CacheError>,
    transcript_advanced: Option<TranscriptAdvanced>,
    #[cfg(test)]
    before_projection_refresh: Option<Box<dyn FnOnce() + Send>>,
}

impl ReadOnlyCache {
    pub(super) fn retained_transcript_view(
        &mut self,
        receiver: &Id,
        origin: &Id,
        conversation: &ConversationId,
        revision: Uuid,
    ) -> Result<SavedTranscript, CacheError> {
        let stream = Id::new(conversation.to_string()).map_err(|_| CacheError::Corrupt)?;
        let result = (|| {
            let Some(loaded) = self.retained_loaded(receiver, origin, &stream)? else {
                return Ok(SavedTranscript::NotLoaded);
            };
            let progress = loaded.progress.clone().ok_or(CacheError::Stale)?;
            let snapshot = loaded.fold.snapshot();
            let (created_at_ms, updated_at_ms) = retained_activity(snapshot);
            let view = retained_view(conversation, snapshot, loaded.fold.status(), revision);
            Ok(SavedTranscript::Retained {
                progress,
                view: Box::new(view),
                created_at_ms,
                updated_at_ms,
            })
        })();
        match result {
            Err(CacheError::Fenced) => Ok(SavedTranscript::Deleted),
            other => other,
        }
    }

    /// The turns before `before` in the retained fold, through the same
    /// projection a gateway uses for `conversation.readEarlier`. Nothing is
    /// live here: the fold is the peer's committed history.
    pub(crate) fn retained_earlier(
        &mut self,
        receiver: &Id,
        origin: &Id,
        conversation: &ConversationId,
        before: &ConversationBound,
        after: Option<&ConversationBound>,
    ) -> Result<EarlierFold, CacheError> {
        let stream = Id::new(conversation.to_string()).map_err(|_| CacheError::Corrupt)?;
        let result = (|| {
            let Some(loaded) = self.retained_loaded(receiver, origin, &stream)? else {
                return Ok(EarlierFold::Absent);
            };
            let Some(snapshot) = loaded.fold.snapshot() else {
                return Ok(EarlierFold::Invalid);
            };
            match earlier_turns(
                &conversation.to_string(),
                snapshot,
                Arc::new(NoMcpToolUis),
                before,
                after,
                &HashSet::new(),
            ) {
                Some(page) => Ok(EarlierFold::Page(page)),
                None => Ok(EarlierFold::Invalid),
            }
        })();
        match result {
            Err(CacheError::Fenced) => Ok(EarlierFold::Absent),
            other => other,
        }
    }

    // Target selection locates a scope; only the refreshed owner supplies output facts.
    fn retained_loaded(
        &mut self,
        receiver: &Id,
        origin: &Id,
        stream: &Id,
    ) -> Result<Option<&LoadedTranscript>, CacheError> {
        let Some(saved) = self.retained_transcript_progress(receiver, origin, stream)? else {
            return Ok(None);
        };
        #[cfg(test)]
        if let Some(proceed) = self.before_projection_refresh.take() {
            proceed();
        }
        self.refresh(&saved.scope)?;
        // Discarding a checkpoint leaves the loaded transcript with no
        // progress. The retained reader treats that as not loaded.
        Ok(self
            .loaded
            .as_ref()
            .filter(|loaded| loaded.progress.is_some()))
    }

    pub(crate) fn retained_transcript_state(
        &mut self,
        receiver: &Id,
        origin: &Id,
        stream: &Id,
    ) -> Result<Option<(CachedProgress, CommittedStatus)>, CacheError> {
        self.retained_loaded(receiver, origin, stream)?
            .map(|loaded| {
                Ok((
                    loaded.progress.clone().ok_or(CacheError::Stale)?,
                    loaded.fold.status(),
                ))
            })
            .transpose()
    }

    #[cfg(test)]
    pub(crate) fn before_projection_refresh(&mut self, proceed: impl FnOnce() + Send + 'static) {
        self.before_projection_refresh = Some(Box::new(proceed));
    }

    pub(crate) fn open(
        path: &Path,
        policy: CachePolicy,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CacheError> {
        Self::open_with(path, policy, clock, nessa_local_database::open)
    }

    #[cfg(feature = "joined-record-pilot")]
    pub(crate) fn open_current(
        path: &Path,
        policy: CachePolicy,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CacheError> {
        Self::open_with(path, policy, clock, nessa_local_database::open_current)
    }

    fn open_with(
        path: &Path,
        policy: CachePolicy,
        clock: Arc<dyn Clock>,
        open: impl FnOnce(&Path, &Schema) -> Result<Connection, OpenError>,
    ) -> Result<Self, CacheError> {
        let limits = policy.suffix_page();
        if limits.max_records() > MAX_PAGE_RECORDS
            || limits.max_payload_bytes() > MAX_PAGE_PAYLOAD
            || limits.max_record_bytes() > MAX_PHYSICAL_RECORD_PAYLOAD_BYTES
        {
            return Err(CacheError::InvalidPolicy);
        }
        let schema = Schema::new(include_str!("schema.sql")).map_err(open_error)?;
        let connection = open(path, &schema).map_err(open_error)?;
        // A poller write and a local open share this file. Wait out a short
        // lock instead of treating the granted chat as missing.
        connection
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(rows::database_error)?;
        Self::from_connection(connection, policy, clock)
    }

    /// A bounded one-shot transcript, with no retained file to clean up.
    pub(crate) fn ephemeral(
        policy: CachePolicy,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CacheError> {
        let connection = Connection::open_in_memory().map_err(rows::database_error)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(rows::database_error)?;
        connection
            .execute_batch(include_str!("schema.sql"))
            .map_err(rows::database_error)?;
        Self::from_connection(connection, policy, clock)
    }

    fn from_connection(
        connection: Connection,
        policy: CachePolicy,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CacheError> {
        let page_size: i64 = connection
            .pragma_query_value(None, "page_size", |row| row.get(0))
            .map_err(rows::database_error)?;
        let page_count: i64 = connection
            .pragma_query_value(None, "page_count", |row| row.get(0))
            .map_err(rows::database_error)?;
        let page_size = u64::try_from(page_size).map_err(|_| CacheError::Corrupt)?;
        let page_count = u64::try_from(page_count).map_err(|_| CacheError::Corrupt)?;
        if page_size == 0 {
            return Err(CacheError::Corrupt);
        }
        let maximum = policy.database_bytes() / page_size;
        if maximum == 0 || page_count > maximum {
            return Err(CacheError::Quota);
        }
        let maximum = i64::try_from(maximum).map_err(|_| CacheError::InvalidPolicy)?;
        let enforced: i64 = connection
            .pragma_update_and_check(None, "max_page_count", maximum, |row| row.get(0))
            .map_err(rows::database_error)?;
        if enforced <= 0 || enforced > maximum {
            return Err(CacheError::Quota);
        }
        Ok(Self {
            connection,
            policy,
            clock,
            loaded: None,
            refusal: None,
            transcript_advanced: None,
            #[cfg(test)]
            before_projection_refresh: None,
        })
    }

    pub(crate) fn reset(&mut self, request: &CacheReset) -> Result<ResetReceipt, CacheError> {
        let result = reset::apply(
            &mut self.connection,
            self.policy,
            self.clock.as_ref(),
            request,
        );
        self.loaded = None;
        result
    }

    pub(super) fn invalidate_loaded(&mut self) {
        self.loaded = None;
    }

    pub(super) fn catalogue_refusal(&mut self, error: CacheError) {
        self.refusal = Some(error);
    }

    pub(crate) fn on_transcript_advanced(&mut self, notify: TranscriptAdvanced) {
        self.transcript_advanced = Some(notify);
    }

    pub(crate) fn take_refusal(&mut self) -> Option<CacheError> {
        self.refusal.take()
    }

    pub(crate) fn cached_progress(
        &mut self,
        scope: &Scope,
    ) -> Result<Option<CachedProgress>, CacheError> {
        self.refresh(scope)?;
        Ok(self
            .loaded
            .as_ref()
            .and_then(|loaded| loaded.progress.clone()))
    }

    #[cfg(test)]
    pub(crate) fn transcript(&mut self, scope: &Scope) -> Result<&TranscriptFold, CacheError> {
        self.refresh(scope)?;
        Ok(&self.loaded.as_ref().expect("refresh supplied a fold").fold)
    }

    pub(crate) fn mark_unknown(&mut self, scope: &Scope) -> Result<(), CacheError> {
        self.refresh(scope)?;
        self.loaded
            .as_mut()
            .expect("refresh supplied a fold")
            .fold
            .mark_unknown();
        Ok(())
    }

    pub(crate) fn observe_head(&mut self, scope: &Scope, head: u64) -> Result<(), CacheError> {
        self.refresh(scope)?;
        self.observe_head_loaded(scope, head)
    }

    fn observe_head_loaded(&mut self, scope: &Scope, head: u64) -> Result<(), CacheError> {
        let loaded = self.loaded.as_mut().expect("refresh supplied a fold");
        let mut candidate = loaded.fold.transaction();
        candidate
            .observe_source_head(scope, head)
            .map_err(transcript_error)?;
        if loaded.progress.is_some() || head != 0 {
            candidate
                .commit()
                .expect("successful head observation leaves the guard active");
            return Ok(());
        }
        let checkpoint = candidate
            .checkpoint_with_limit(self.policy.checkpoint_bytes())
            .map_err(transcript_error)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(rows::database_error)?;
        if rows::fenced(&transaction, scope)? {
            return Err(CacheError::Fenced);
        }
        if rows::progress(&transaction, scope)?.is_some() {
            drop(candidate);
            self.loaded = None;
            return Err(CacheError::Stale);
        }
        let progress = CachedProgress {
            scope: scope.clone(),
            downloaded: 0,
            applied: 0,
            facts: 0,
            generation: 1,
        };
        rows::save_progress(&transaction, &progress)?;
        rows::save_checkpoint(&transaction, scope, &checkpoint, self.policy)?;
        let committed = transaction.commit();
        if committed.is_err() {
            drop(candidate);
            self.loaded = None;
            return Err(CacheError::Uncertain);
        }
        candidate
            .commit()
            .expect("successful staging leaves the guard active");
        loaded.progress = Some(progress);
        Ok(())
    }

    fn refresh(&mut self, scope: &Scope) -> Result<(), CacheError> {
        self.refresh_checkpoint(scope, CheckpointAccess::Normal)
    }

    fn refresh_checkpoint(
        &mut self,
        scope: &Scope,
        access: CheckpointAccess,
    ) -> Result<(), CacheError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(rows::database_error)?;
        if rows::fenced(&transaction, scope)? {
            self.loaded = None;
            return Err(CacheError::Fenced);
        }
        let saved = rows::progress(&transaction, scope)?;
        if saved.is_none() && access != CheckpointAccess::Normal {
            self.loaded = None;
            return Err(CacheError::Stale);
        }

        if let Some(progress) = &saved {
            if progress.scope != *scope {
                return Err(CacheError::Scope {
                    saved: Box::new(progress.scope.clone()),
                    requested: Box::new(scope.clone()),
                });
            }
        }
        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.fold.scope() == scope && loaded.progress == saved)
        {
            transaction.commit().map_err(rows::database_error)?;
            return Ok(());
        }
        self.loaded = None;
        let fold = match &saved {
            None => TranscriptFold::new(scope.clone()).map_err(transcript_error)?,
            Some(progress) => match rows::checkpoint(&transaction, scope, self.policy)? {
                rows::CheckpointBody::Unreadable(error)
                    if access == CheckpointAccess::Normal && disposable_checkpoint(&error) =>
                {
                    drop(transaction);
                    return self.drop_cached_transcript(scope, progress);
                }
                rows::CheckpointBody::Unreadable(error) => return Err(transcript_error(error)),
                rows::CheckpointBody::Read(checkpoint) => {
                    let mut fold =
                        match TranscriptFold::restore(scope.clone(), progress.applied, &checkpoint)
                        {
                            Ok(fold) => fold,
                            Err(error)
                                if access == CheckpointAccess::Normal
                                    && disposable_checkpoint(&error) =>
                            {
                                drop(transaction);
                                return self.drop_cached_transcript(scope, progress);
                            }
                            Err(error) => return Err(transcript_error(error)),
                        };
                    raw_records::restore_suffix(&transaction, progress, &mut fold, self.policy)?;
                    fold
                }
            },
        };
        transaction.commit().map_err(rows::database_error)?;
        self.loaded = Some(LoadedTranscript {
            progress: saved,
            fold,
        });
        Ok(())
    }

    #[cfg(feature = "joined-record-pilot")]
    pub(crate) fn records_with_admission<'a, P: 'a>(
        &'a mut self,
        admit: impl FnOnce(RecordCommitIntent<'_>) -> Result<P, CacheError> + 'a,
    ) -> impl TranscriptCache + 'a {
        self.records_with_admission_mode(CheckpointAccess::Held, admit)
    }

    #[cfg(feature = "joined-record-pilot")]
    pub(crate) fn records_with_admission_mode<'a, P: 'a>(
        &'a mut self,
        access: CheckpointAccess,
        admit: impl FnOnce(RecordCommitIntent<'_>) -> Result<P, CacheError> + 'a,
    ) -> impl TranscriptCache + 'a {
        AdmittedRecords {
            cache: self,
            admit: Some(admit),
            access,
        }
    }

    fn apply_plan(&mut self, plan: CommitPlan) -> Result<(), CacheError> {
        self.apply_plan_admitted(plan, CheckpointAccess::Normal, |_| Ok(()))
    }

    // The cache retains the only transaction. An admission callback can
    // refuse publication or lend a permit, but cannot act on SQLite.
    fn apply_plan_admitted<P>(
        &mut self,
        plan: CommitPlan,
        access: CheckpointAccess,
        admit: impl FnOnce(&CommitPlan) -> Result<P, CacheError>,
    ) -> Result<(), CacheError> {
        let scope = plan.expected().scope();
        // A loaded fold retains the generation admitted before the source read.
        // Refreshing it here would erase that witness before the transaction CAS.
        if self
            .loaded
            .as_ref()
            .is_none_or(|loaded| loaded.fold.scope() != scope)
        {
            self.refresh_checkpoint(scope, access)?;
        }
        let loaded = self.loaded.as_mut().expect("refresh supplied a fold");
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(rows::database_error)?;
        if rows::fenced(&transaction, scope)? {
            return Err(CacheError::Fenced);
        }
        let current = rows::progress(&transaction, scope)?;
        if let Some(saved) = &current {
            if saved.scope != *scope {
                return Err(CacheError::Scope {
                    saved: Box::new(saved.scope.clone()),
                    requested: Box::new(scope.clone()),
                });
            }
        }
        raw_records::check_ids(&transaction, &plan)?;
        let downloaded = current.as_ref().map_or(0, |progress| progress.downloaded);
        if downloaded >= plan.next().position() {
            if raw_records::exact_saved_plan(&transaction, &plan)? {
                if loaded.progress != current {
                    self.loaded = None;
                }
                return Ok(());
            }
            return Err(CacheError::ConflictingRecord);
        }
        if downloaded != plan.expected().position() || loaded.progress != current {
            return Err(CacheError::Stale);
        }
        let mut candidate = loaded.fold.transaction();
        candidate.apply(plan.records()).map_err(transcript_error)?;
        if candidate.downloaded() != plan.next().position() {
            return Err(CacheError::Corrupt);
        }
        let checkpoint = if current.as_ref().is_none_or(|saved| {
            saved.applied != candidate.applied() || saved.facts != candidate.fact_count()
        }) {
            Some(
                candidate
                    .checkpoint_with_limit(self.policy.checkpoint_bytes())
                    .map_err(transcript_error)?,
            )
        } else {
            None
        };
        let progress = CachedProgress {
            scope: scope.clone(),
            downloaded: candidate.downloaded(),
            applied: candidate.applied(),
            facts: candidate.fact_count(),
            generation: current
                .as_ref()
                .map_or(Some(1), |saved| saved.generation.checked_add(1))
                .ok_or(CacheError::Quota)?,
        };
        rows::save_progress(&transaction, &progress)?;
        raw_records::insert_records(&transaction, &plan)?;
        if let Some(checkpoint) = checkpoint {
            rows::save_checkpoint(&transaction, scope, &checkpoint, self.policy)?;
        }
        {
            let _permit = admit(&plan)?;
            transaction.commit().map_err(|_| CacheError::Uncertain)?;
        }
        candidate
            .commit()
            .expect("successful staging leaves the guard active");
        let advanced = progress.facts > current.as_ref().map_or(0, |saved| saved.facts);
        loaded.progress = Some(progress);
        let Some(notify) = self.transcript_advanced.as_ref().filter(|_| advanced) else {
            return Ok(());
        };
        if let Ok(id) = ConversationId::new(scope.stream().as_str()) {
            notify(&id);
        }
        Ok(())
    }

    pub(super) fn remember_refusal(&mut self, error: CacheError) -> StoreError {
        if matches!(
            error,
            CacheError::Stale | CacheError::Uncertain | CacheError::Fenced | CacheError::Corrupt
        ) {
            self.loaded = None;
        }
        let refusal = match &error {
            CacheError::Stale => StoreError::Stale,
            CacheError::Uncertain => StoreError::Uncertain,
            CacheError::ConflictingRecord => StoreError::ConflictingRecord,
            CacheError::Fenced => StoreError::Fenced,
            CacheError::Scope { saved, requested } => StoreError::ScopeMismatch {
                saved: saved.clone(),
                requested: requested.clone(),
            },
            _ => StoreError::Failed,
        };
        self.refusal = Some(error);
        refusal
    }

    /// Delete one conversation's cached transcript and continue with an empty
    /// fold. A checkpoint this build cannot read is not the truth store. A
    /// later head observation writes a new checkpoint.
    ///
    /// `rejected` is the progress that failed to restore. A commit that landed
    /// after that read wins: this clears nothing and returns [`CacheError::Stale`].
    fn drop_cached_transcript(
        &mut self,
        scope: &Scope,
        rejected: &CachedProgress,
    ) -> Result<(), CacheError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(rows::database_error)?;
        if rows::fenced(&transaction, scope)? {
            return Err(CacheError::Fenced);
        }
        if rows::progress(&transaction, scope)?.as_ref() != Some(rejected) {
            self.loaded = None;
            return Err(CacheError::Stale);
        }
        tracing::warn!(
            session = scope.stream().as_str(),
            "dropped a cached checkpoint this build cannot read"
        );
        raw_records::clear_transcript(&transaction, scope)?;
        transaction.commit().map_err(|_| CacheError::Uncertain)?;
        self.loaded = Some(LoadedTranscript {
            progress: None,
            fold: TranscriptFold::new(scope.clone()).map_err(transcript_error)?,
        });
        Ok(())
    }
}

impl ReplicaStore for ReadOnlyCache {
    fn load(&mut self, scope: &Scope) -> Result<Option<Checkpoint>, StoreError> {
        self.refusal = None;
        match self.cached_progress(scope) {
            Ok(progress) => {
                Ok(progress.map(|saved| Checkpoint::new(saved.scope, saved.downloaded)))
            }
            Err(error) => Err(self.remember_refusal(error)),
        }
    }

    fn apply(&mut self, plan: CommitPlan) -> Result<(), StoreError> {
        self.refusal = None;
        match self.apply_plan(plan) {
            Ok(()) => Ok(()),
            Err(error) => Err(self.remember_refusal(error)),
        }
    }
}

#[cfg(feature = "joined-record-pilot")]
struct AdmittedRecords<'a, F> {
    cache: &'a mut ReadOnlyCache,
    admit: Option<F>,
    access: CheckpointAccess,
}

#[cfg(feature = "joined-record-pilot")]
impl<F, P> ReplicaStore for AdmittedRecords<'_, F>
where
    F: FnOnce(RecordCommitIntent<'_>) -> Result<P, CacheError>,
{
    fn load(&mut self, scope: &Scope) -> Result<Option<Checkpoint>, StoreError> {
        self.cache.refusal = None;
        self.cache
            .refresh_checkpoint(scope, self.access)
            .map_err(|error| self.cache.remember_refusal(error))?;
        Ok(self
            .cache
            .loaded
            .as_ref()
            .and_then(|loaded| loaded.progress.as_ref())
            .map(|progress| Checkpoint::new(progress.scope.clone(), progress.downloaded)))
    }

    fn apply(&mut self, plan: CommitPlan) -> Result<(), StoreError> {
        self.cache.refusal = None;
        let admit = self.admit.take().ok_or(StoreError::Failed)?;
        self.cache
            .apply_plan_admitted(plan, self.access, |staged| {
                admit(RecordCommitIntent(staged))
            })
            .map_err(|error| self.cache.remember_refusal(error))
    }
}

#[cfg(feature = "joined-record-pilot")]
impl<F, P> TranscriptCache for AdmittedRecords<'_, F>
where
    F: FnOnce(RecordCommitIntent<'_>) -> Result<P, CacheError>,
{
    fn observe_head(&mut self, scope: &Scope, head: u64) -> Result<(), CacheError> {
        self.cache.refresh_checkpoint(scope, self.access)?;
        self.cache.observe_head_loaded(scope, head)
    }

    fn mark_unknown(&mut self, scope: &Scope) -> Result<(), CacheError> {
        if let Some(loaded) = self
            .cache
            .loaded
            .as_mut()
            .filter(|loaded| loaded.fold.scope() == scope)
        {
            loaded.fold.mark_unknown();
        }
        Ok(())
    }
}

impl TranscriptCache for ReadOnlyCache {
    fn observe_head(&mut self, scope: &Scope, head: u64) -> Result<(), CacheError> {
        ReadOnlyCache::observe_head(self, scope, head)
    }

    fn mark_unknown(&mut self, scope: &Scope) -> Result<(), CacheError> {
        ReadOnlyCache::mark_unknown(self, scope)
    }
}

/// A cached checkpoint this build cannot use is disposable. That is a missing
/// or other `schemaVersion`, a marker that is not an unsigned integer, and a
/// body the fold refuses as [`TranscriptError::Checkpoint`]. Quota, a fenced
/// row, and database failures are not.
fn disposable_checkpoint(error: &TranscriptError) -> bool {
    matches!(
        error,
        TranscriptError::Decision(StorageError::AnotherVersion { .. })
            | TranscriptError::Checkpoint
    )
}

pub(super) fn transcript_error(error: TranscriptError) -> CacheError {
    match error {
        TranscriptError::CheckpointTooLarge => CacheError::Quota,
        TranscriptError::Scope => CacheError::TranscriptScope,
        TranscriptError::Decision(cause) => CacheError::Transcript(cause),
        TranscriptError::Position | TranscriptError::Frame | TranscriptError::Checkpoint => {
            CacheError::Corrupt
        }
    }
}

fn open_error(error: OpenError) -> CacheError {
    match error {
        // A file at an older schema version is refused, not migrated: the
        // version is the one authority for the cache's shape.
        OpenError::Version { found, expected } if found > 0 && found < i64::from(expected) => {
            CacheError::OutdatedSchema
        }
        OpenError::Version { .. } | OpenError::Unreadable(_) | OpenError::Damaged(_) => {
            CacheError::Corrupt
        }
        OpenError::Database(error)
        | OpenError::Upgrade { cause: error, .. }
        | OpenError::ConfigurationAfterCommit { cause: error, .. } => rows::database_error(error),
        OpenError::UnversionedSchema => CacheError::InvalidPolicy,
        OpenError::Directory(_) | OpenError::File(_) => CacheError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::application::ports::Clock;
    use nessa_sdk::application::agent_execution::{
        providers::ProviderIdentity,
        sessions::{SessionChange, SessionSaveUnit, SessionStorage},
    };
    use nessa_sdk::domain::agent_execution::sessions::{
        ExecutionSessionId, ProviderContext, SessionId,
    };
    use nessa_sdk::infrastructure::session_storage::{
        RecordReadStatus, RecordStorage, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
    };
    use nessa_sync::replication::{
        application::ReplicaStore,
        domain::{validate_page, Checkpoint, Id, Limits, Page, PageRequest, Record},
        infrastructure::MAX_PAGE_PAYLOAD,
    };
    use std::path::Path;

    struct FixedClock;
    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            123_000
        }
    }

    fn identifier(text: &str) -> Id {
        Id::new(text).unwrap()
    }

    fn policy() -> CachePolicy {
        CachePolicy::new(
            32 * 1024 * 1024,
            8 * 1024 * 1024,
            Limits::new(16, MAX_PAGE_PAYLOAD, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES).unwrap(),
        )
        .unwrap()
    }

    fn count(cache: &ReadOnlyCache, table: &str) -> i64 {
        cache
            .connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn checkpoint_payload(cache: &ReadOnlyCache) -> Vec<u8> {
        cache
            .connection
            .query_row("SELECT payload FROM transcript_checkpoints", [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    /// One saved open, then one later context, as two committed pages.
    async fn two_pages(root: &Path) -> (Scope, Vec<Record>, Vec<Record>) {
        let storage = RecordStorage::new(root.join("source")).unwrap();
        storage.initialize().await.unwrap();
        let session = SessionId::new("00000000-0000-0000-0000-000000000001").unwrap();
        let lease = storage.open(session.clone()).await.unwrap();
        let provider = ProviderIdentity::new("provider", "model", "workspace").unwrap();
        lease
            .save_changes(
                lease.load().await.unwrap().binding().clone(),
                vec![SessionSaveUnit::new(vec![SessionChange::Opened {
                    id: session.clone(),
                    provider: provider.clone(),
                    context: ProviderContext::Absent,
                }])
                .unwrap()],
            )
            .await
            .unwrap();
        let mut source = storage
            .record_source(&session, identifier("origin"))
            .await
            .unwrap()
            .unwrap();
        let scope = source.scope(identifier("receiver"), identifier("epoch"));
        let first = page_through(&mut source, &scope, 0);
        drop(source);
        let next = ProviderContext::recorded_after(
            ExecutionSessionId::new("provider-session").unwrap(),
            0,
        );
        lease
            .save_changes(
                lease.load().await.unwrap().binding().clone(),
                vec![SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                    before: ProviderContext::Absent,
                    after: next,
                }])
                .unwrap()],
            )
            .await
            .unwrap();
        drop(lease);
        let mut source = storage
            .record_source(&session, identifier("origin"))
            .await
            .unwrap()
            .unwrap();
        let scope = source.scope(identifier("receiver"), identifier("epoch"));
        let second = page_through(&mut source, &scope, first.last().unwrap().position);
        drop(source);
        storage.shutdown().await.unwrap();
        (scope, first, second)
    }

    fn page_through(
        source: &mut nessa_sdk::infrastructure::session_storage::NessaRecordSource,
        scope: &Scope,
        after: u64,
    ) -> Vec<Record> {
        let target = loop {
            if let RecordReadStatus::Ready(head) = source.bounded_head(scope).unwrap() {
                break head;
            }
        };
        let mut records = Vec::new();
        let mut cursor = after;
        while cursor < target {
            let limits = policy().suffix_page();
            let request = PageRequest {
                scope: scope.clone(),
                after: cursor,
                target,
                max_records: limits.max_records(),
                max_payload_bytes: limits.max_payload_bytes(),
                max_record_bytes: limits.max_record_bytes(),
            };
            let RecordReadStatus::Ready(page) = source.bounded_page(&request).unwrap() else {
                panic!("head validated the captured prefix");
            };
            cursor = page.records.last().unwrap().position;
            records.extend(page.records);
        }
        records
    }

    fn plan(scope: &Scope, after: u64, records: Vec<Record>) -> CommitPlan {
        let target = records.last().unwrap().position;
        let limits = policy().suffix_page();
        let request = PageRequest {
            scope: scope.clone(),
            after,
            target,
            max_records: limits.max_records(),
            max_payload_bytes: limits.max_payload_bytes(),
            max_record_bytes: limits.max_record_bytes(),
        };
        validate_page(
            &Checkpoint::new(scope.clone(), after),
            &request,
            Page {
                request: request.clone(),
                records,
            },
            limits,
        )
        .unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn refusing_record_commit_preserves_the_committed_prefix_on_reopen() {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("cache");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("cache.sqlite3");
        let (scope, first_page, second_page) = two_pages(root.path()).await;
        let mut cache = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();
        ReplicaStore::apply(&mut cache, plan(&scope, 0, first_page)).unwrap();
        let before = rows::progress(&cache.connection, &scope).unwrap().unwrap();
        let records = count(&cache, "transcript_records");
        let checkpoint = checkpoint_payload(&cache);
        let second_count = second_page.len() as i64;
        let next = second_page.last().unwrap().position;
        let mut called = false;
        let result = cache.apply_plan_admitted(
            plan(&scope, before.downloaded, second_page.clone()),
            CheckpointAccess::Normal,
            |staged| -> Result<(), CacheError> {
                called = true;
                assert_eq!(staged.expected().position(), before.downloaded);
                assert_eq!(staged.next().position(), next);
                assert_eq!(staged.records(), second_page.as_slice());
                Err(CacheError::Unavailable)
            },
        );
        assert!(called);
        assert_eq!(result, Err(CacheError::Unavailable));
        drop(cache);

        let mut reopened = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();
        assert_eq!(
            rows::progress(&reopened.connection, &scope).unwrap(),
            Some(before.clone())
        );
        assert_eq!(count(&reopened, "transcript_records"), records);
        assert_eq!(checkpoint_payload(&reopened), checkpoint);
        ReplicaStore::apply(&mut reopened, plan(&scope, before.downloaded, second_page)).unwrap();
        drop(reopened);

        let reopened = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();
        let after = rows::progress(&reopened.connection, &scope)
            .unwrap()
            .unwrap();
        assert_eq!(after.downloaded, next);
        assert_eq!(after.generation, before.generation + 1);
        assert_eq!(
            count(&reopened, "transcript_records"),
            records + second_count
        );
    }

    #[cfg(feature = "test-support")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn joined_read_leaves_an_unavailable_held_checkpoint_to_ordinary_recovery() {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("cache");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("cache.sqlite3");
        let (scope, first_page, _) = two_pages(root.path()).await;
        let mut cache = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();

        {
            let mut guarded = cache.records_with_admission(|_| -> Result<(), CacheError> {
                panic!("a missing held checkpoint cannot publish")
            });
            assert_eq!(guarded.observe_head(&scope, 0), Err(CacheError::Stale));
            assert!(guarded.load(&scope).is_err());
            guarded.mark_unknown(&scope).unwrap();
        }
        assert_eq!(count(&cache, "transcript_checkpoints"), 0);
        cache.apply(plan(&scope, 0, first_page)).unwrap();
        let original = rows::progress(&cache.connection, &scope).unwrap();
        let records = count(&cache, "transcript_records");
        cache
            .connection
            .execute(
                "UPDATE transcript_checkpoints SET payload=?1",
                [b"unreadable local checkpoint".as_slice()],
            )
            .unwrap();
        let checkpoint = checkpoint_payload(&cache);
        drop(cache);

        let mut reopened =
            ReadOnlyCache::open_current(&path, policy(), Arc::new(FixedClock)).unwrap();
        {
            let mut guarded = reopened.records_with_admission(|_| -> Result<(), CacheError> {
                panic!("an unreadable held checkpoint cannot publish")
            });
            assert!(guarded.load(&scope).is_err());
            assert!(guarded.observe_head(&scope, 1).is_err());
            guarded.mark_unknown(&scope).unwrap();
        }
        assert_eq!(
            rows::progress(&reopened.connection, &scope).unwrap(),
            original
        );
        assert_eq!(count(&reopened, "transcript_records"), records);
        assert_eq!(checkpoint_payload(&reopened), checkpoint);
        assert_eq!(reopened.cached_progress(&scope).unwrap(), None);
        assert_eq!(count(&reopened, "transcript_records"), 0);
    }

    /// A drop that still names the progress it refused must not erase a commit
    /// that landed after that read.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_newer_commit_survives_a_drop_of_the_progress_it_replaced() {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("cache");
        nessa_local_storage::create_directory(&private).unwrap();
        let path = private.join("cache.sqlite3");
        let (scope, first_page, second_page) = two_pages(root.path()).await;
        assert!(!first_page.is_empty() && !second_page.is_empty());
        let mut older = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();
        ReplicaStore::apply(&mut older, plan(&scope, 0, first_page)).unwrap();
        let rejected = rows::progress(&older.connection, &scope).unwrap().unwrap();
        let mut winner = ReadOnlyCache::open(&path, policy(), Arc::new(FixedClock)).unwrap();
        ReplicaStore::apply(&mut winner, plan(&scope, rejected.downloaded, second_page)).unwrap();
        let kept = rows::progress(&winner.connection, &scope).unwrap().unwrap();
        let records = count(&winner, "transcript_records");
        let checkpoint = checkpoint_payload(&winner);
        assert_ne!(kept, rejected);
        assert!(records > 0);
        assert_eq!(
            older.drop_cached_transcript(&scope, &rejected),
            Err(CacheError::Stale)
        );
        assert!(older.loaded.is_none());
        assert_eq!(
            rows::progress(&older.connection, &scope).unwrap().unwrap(),
            kept
        );
        assert_eq!(count(&older, "transcript_records"), records);
        assert_eq!(checkpoint_payload(&older), checkpoint);
    }
}
