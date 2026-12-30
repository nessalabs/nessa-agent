use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use nessa_local_storage::{create_directory, open, OpenMode};

use async_trait::async_trait;
use serde_json::Value;

#[cfg(test)]
#[path = "../../tests/backup/publication_lock.rs"]
mod publication_lock_tests;

use nessa_backup::application::{
    accepted_tree_matches, capture_export, Authenticator, CopiedStore, DeletionLogStore,
    ExportClock, ExportFailure, ExportRequest, ExportSource, FenceSource, ManifestPublisher,
    MutationAdmission, PinnedStore,
};
use nessa_backup::domain::{
    decode_deferred, CapturedRecord, CredentialKind, DeferredEntry, DeletionFence, Fingerprint,
    GrantRole, Sensitivity, SkipReason, SkippedRecord, SourceCut, StoreKind,
};
use nessa_backup::infrastructure::jsonl_cut;
use nessa_backup::infrastructure::path_sensitivity;
use nessa_backup::infrastructure::snapshot::{
    DatabaseImage, DeferredStream, SnapshotCopy, SqliteSnapshot, PUBLIC_FILE_LIMIT,
    SESSION_EXPORT_LIMIT,
};
use nessa_backup::infrastructure::{read_credentials, CredentialRead, CredentialReadError};
use nessa_conversation_stores::infrastructure::{
    BoatRuntimeConfig, ExportFences, ExportSkip, MetadataSnapshot, NamedRecord, ReceiverSnapshot,
    ReceiverSnapshotError,
};

pub async fn capture_namespace(
    namespace: &Path,
    admission: &dyn MutationAdmission,
    inventory: &dyn DeletionLogStore,
    publisher: &dyn ManifestPublisher,
    clock: &dyn ExportClock,
    authenticator: &dyn Authenticator,
) -> Result<nessa_backup::domain::AuthenticatedManifest, ExportFailure> {
    let facts = Arc::new(FactsCache::new(
        namespace.join("conversations").join("metadata.sqlite3"),
        nessa_conversation_stores::infrastructure::access_grants_path(namespace),
    ));
    let carried = outstanding_deferred(namespace)?;
    let canonical = Arc::new(SessionFiles::new(
        namespace
            .join("conversations")
            .join("sessions")
            .join("records.sqlite3"),
        carried,
    ));
    let credentials = Arc::new(CredentialCache::new(
        namespace.join("auth").join("credentials.v1.json"),
        namespace.join("receiver-access").join("publication.lock"),
        namespace
            .join("receiver-access")
            .join("receiver-access.sqlite3"),
    ));
    let environment_grants = Arc::new(GrantFiles::new(namespace.join("environment")));
    let inventory_cut = InventoryCut { log: inventory };
    let fences = NamespaceFences {
        namespace: namespace.to_path_buf(),
        facts: facts.clone(),
        credentials: credentials.clone(),
    };
    let readers: Vec<Box<dyn ExportSource>> = vec![
        Box::new(CanonicalFile {
            files: canonical.clone(),
        }),
        Box::new(MetadataRows {
            facts: facts.clone(),
        }),
        Box::new(GrantRows {
            facts: facts.clone(),
        }),
        Box::new(DatabaseFile {
            kind: StoreKind::Channels,
            name: "channels.sqlite3",
            path: namespace.join("conversations").join("channels.sqlite3"),
        }),
        Box::new(DatabaseFile {
            kind: StoreKind::Issues,
            name: "issues.sqlite3",
            path: namespace.join("conversations").join("issues.sqlite3"),
        }),
        Box::new(NotesFile {
            files: canonical.clone(),
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::DriveToolAudit,
            roots: vec![plain_root(
                namespace
                    .join("conversations")
                    .join("audit")
                    .join("drive-tools"),
            )],
            extra_files: vec![],
            grants: None,
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::EnvironmentAudit,
            roots: vec![
                labeled_root(namespace.join("boat-workspaces"), "boat-workspaces"),
                labeled_root(namespace.join("boat-runtime-audit"), "boat-runtime"),
                labeled_root(
                    namespace.join("boat-environment-audit"),
                    "boat-environments",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("warm-up"),
                    "warm-up",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("environments"),
                    "environments",
                ),
            ],
            extra_files: vec![],
            grants: Some(environment_grants.clone()),
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::ConversationAudit,
            roots: vec![
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("creation"),
                    "creation",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("deletion"),
                    "deletion",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("approval-mode"),
                    "approval-mode",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("file-links"),
                    "file-links",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("mcp-apps"),
                    "mcp-apps",
                ),
                labeled_root(
                    namespace
                        .join("conversations")
                        .join("audit")
                        .join("execution"),
                    "execution",
                ),
            ],
            extra_files: vec![],
            grants: None,
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::PeerPairings,
            roots: vec![
                labeled_root(namespace.join("peer-gateways"), "peer-gateways"),
                labeled_root(namespace.join("peer-gateways-audit"), "peer-gateways-audit"),
            ],
            extra_files: vec![],
            grants: None,
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::EnvironmentPeerPairings,
            roots: vec![plain_root(namespace.join("environment").join("pairing"))],
            extra_files: vec![namespace.join("environment").join("paired-with")],
            grants: None,
        }),
        Box::new(DirectoryStore {
            kind: StoreKind::WorkerEnrollments,
            roots: vec![
                labeled_root(namespace.join("workers"), "workers"),
                labeled_root(
                    namespace.join("environment").join("workers"),
                    "environment-workers",
                ),
            ],
            extra_files: vec![],
            grants: None,
        }),
        Box::new(EnvironmentGrantFile {
            grants: environment_grants,
        }),
        Box::new(RelayStore {
            namespace: namespace.to_path_buf(),
        }),
        Box::new(RetiredStore(StoreKind::LeaseRecords)),
        Box::new(DirectoryStore {
            kind: StoreKind::ArtifactHolds,
            roots: vec![plain_root(namespace.join("attachments").join("holds"))],
            extra_files: vec![],
            grants: None,
        }),
        Box::new(DatabaseFile {
            kind: StoreKind::Artifacts,
            name: "artifacts.sqlite3",
            path: namespace.join("auth").join("artifacts.sqlite3"),
        }),
        Box::new(CredentialStore {
            kind: StoreKind::DeviceCredentials,
            credentials: credentials.clone(),
            wanted: Some(CredentialKind::Device),
        }),
        Box::new(CredentialStore {
            kind: StoreKind::PeerCredentials,
            credentials: credentials.clone(),
            wanted: Some(CredentialKind::Peer),
        }),
        Box::new(CredentialStore {
            kind: StoreKind::EnvironmentPeerCredentials,
            credentials: credentials.clone(),
            wanted: Some(CredentialKind::EnvironmentPeer),
        }),
        Box::new(CredentialStore {
            kind: StoreKind::WorkerCredentials,
            credentials: credentials.clone(),
            wanted: None,
        }),
        Box::new(Receivers::new(credentials.clone())),
        Box::new(super::outbox::OutboxDirectory::new(
            StoreKind::DeviceOutbox,
            namespace.join("device").join("outbox"),
        )),
        Box::new(super::outbox::OutboxDirectory::new(
            StoreKind::EnvironmentOutbox,
            namespace.join("environment").join("outbox"),
        )),
        Box::new(inventory_cut),
    ];
    let source_refs: Vec<&dyn ExportSource> =
        readers.iter().map(|reader| reader.as_ref()).collect();
    let fence_refs: Vec<&dyn FenceSource> = vec![&fences];
    capture_export(ExportRequest {
        admission,
        sources: &source_refs,
        fences: &fence_refs,
        inventory,
        publisher,
        clock,
        authenticator,
    })
    .await
}

struct FactsCache {
    path: PathBuf,
    grants_path: PathBuf,
    state: Mutex<FactsState>,
}

enum FactsState {
    Cold,
    Absent,
    Open(MetadataSnapshot),
    Ready(nessa_conversation_stores::infrastructure::ExportFacts),
    Failed,
}

impl FactsCache {
    fn new(path: PathBuf, grants_path: PathBuf) -> Self {
        Self {
            path,
            grants_path,
            state: Mutex::new(FactsState::Cold),
        }
    }

    async fn pin(&self) -> Result<(), ()> {
        {
            let guard = self.state.lock().map_err(|_| ())?;
            match &*guard {
                FactsState::Cold => {}
                FactsState::Failed => return Err(()),
                _ => return Ok(()),
            }
        }
        if !self.path.is_file() {
            *self.state.lock().map_err(|_| ())? = FactsState::Absent;
            return Ok(());
        }
        let path = self.path.clone();
        let grants = self.grants_path.clone();
        let opened =
            nessa_telemetry::blocking(move || MetadataSnapshot::open_with_grants(&path, &grants))
                .await
                .map_err(|_| ())?;
        let mut guard = self.state.lock().map_err(|_| ())?;
        if !matches!(*guard, FactsState::Cold) {
            return match &*guard {
                FactsState::Failed => Err(()),
                _ => Ok(()),
            };
        }
        match opened {
            Ok(snapshot) => {
                *guard = FactsState::Open(snapshot);
                Ok(())
            }
            Err(_) => {
                *guard = FactsState::Failed;
                Err(())
            }
        }
    }

    async fn fence_facts(&self) -> Result<Option<ExportFences>, ()> {
        let snapshot = {
            let mut guard = self.state.lock().map_err(|_| ())?;
            match std::mem::replace(&mut *guard, FactsState::Cold) {
                FactsState::Absent => {
                    *guard = FactsState::Absent;
                    return Ok(None);
                }
                FactsState::Open(snapshot) => snapshot,
                FactsState::Ready(facts) => {
                    let fences = ExportFences {
                        tombstones: facts.tombstones.clone(),
                        revocations: facts.revocations.clone(),
                    };
                    *guard = FactsState::Ready(facts);
                    return Ok(Some(fences));
                }
                other => {
                    *guard = other;
                    return Err(());
                }
            }
        };
        let (snapshot, fences) = nessa_telemetry::blocking(move || {
            let fences = snapshot.fences();
            (snapshot, fences)
        })
        .await
        .map_err(|_| ())?;
        *self.state.lock().map_err(|_| ())? = FactsState::Open(snapshot);
        match fences {
            Ok(fences) => Ok(Some(fences)),
            Err(_) => Err(()),
        }
    }

    async fn load(
        &self,
    ) -> Result<Option<nessa_conversation_stores::infrastructure::ExportFacts>, ()> {
        let snapshot = {
            let mut guard = self.state.lock().map_err(|_| ())?;
            match std::mem::replace(&mut *guard, FactsState::Cold) {
                FactsState::Absent => {
                    *guard = FactsState::Absent;
                    return Ok(None);
                }
                FactsState::Ready(facts) => {
                    *guard = FactsState::Ready(facts.clone());
                    return Ok(Some(facts));
                }
                FactsState::Open(snapshot) => snapshot,
                other => {
                    *guard = other;
                    return Err(());
                }
            }
        };
        let facts = nessa_telemetry::blocking(move || snapshot.facts())
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        *self.state.lock().map_err(|_| ())? = FactsState::Ready(facts.clone());
        Ok(Some(facts))
    }
}

struct SessionFiles {
    path: PathBuf,
    state: Mutex<SessionState>,
    carried: Vec<DeferredEntry>,
}

enum SessionState {
    Cold,
    Absent,
    Unreadable,
    Deferred(Vec<DeferredStream>),
    Open(SqliteSnapshot),
    Bytes(Arc<Vec<u8>>, Vec<String>),
}

enum SessionView {
    Absent,
    Unreadable,
    Deferred(Vec<DeferredStream>),
    Bytes(Arc<Vec<u8>>, Vec<String>),
}

impl SessionFiles {
    fn new(path: PathBuf, carried: Vec<DeferredEntry>) -> Self {
        Self {
            path,
            state: Mutex::new(SessionState::Cold),
            carried,
        }
    }

    async fn pin(&self) -> Result<(), ()> {
        {
            let guard = self.state.lock().map_err(|_| ())?;
            if !matches!(*guard, SessionState::Cold) {
                return Ok(());
            }
        }
        if !self.path.exists() {
            *self.state.lock().map_err(|_| ())? = SessionState::Absent;
            return Ok(());
        }
        let path = self.path.clone();
        let opened = nessa_telemetry::blocking(move || match SqliteSnapshot::open(&path) {
            Ok(snapshot) => SessionState::Open(snapshot),
            Err(()) => match read_capped(&path, SESSION_EXPORT_LIMIT) {
                CappedFile::Bytes(bytes) => SessionState::Bytes(Arc::new(bytes), Vec::new()),
                CappedFile::Missing | CappedFile::Unreadable | CappedFile::Bounded => {
                    SessionState::Unreadable
                }
            },
        })
        .await
        .map_err(|_| ())?;
        let mut guard = self.state.lock().map_err(|_| ())?;
        if matches!(*guard, SessionState::Cold) {
            *guard = opened;
        }
        Ok(())
    }

    async fn view(&self) -> Result<SessionView, ()> {
        let snapshot = {
            let mut guard = self.state.lock().map_err(|_| ())?;
            match std::mem::replace(&mut *guard, SessionState::Cold) {
                SessionState::Absent => {
                    *guard = SessionState::Absent;
                    return Ok(SessionView::Absent);
                }
                SessionState::Unreadable => {
                    *guard = SessionState::Unreadable;
                    return Ok(SessionView::Unreadable);
                }
                SessionState::Deferred(streams) => {
                    let shared = streams.clone();
                    *guard = SessionState::Deferred(streams);
                    return Ok(SessionView::Deferred(shared));
                }
                SessionState::Bytes(bytes, ids) => {
                    let shared = Arc::clone(&bytes);
                    let names = ids.clone();
                    *guard = SessionState::Bytes(bytes, ids);
                    return Ok(SessionView::Bytes(shared, names));
                }
                SessionState::Open(snapshot) => snapshot,
                SessionState::Cold => return Err(()),
            }
        };
        let ids = snapshot.active_ids();
        let copied = nessa_telemetry::blocking(move || snapshot.backup_bytes())
            .await
            .map_err(|_| ())?;
        match copied {
            Ok(SnapshotCopy::Ready(bytes)) => {
                let bytes = Arc::new(bytes);
                *self.state.lock().map_err(|_| ())? =
                    SessionState::Bytes(Arc::clone(&bytes), ids.clone());
                Ok(SessionView::Bytes(bytes, ids))
            }
            Ok(SnapshotCopy::Deferred(streams)) => {
                *self.state.lock().map_err(|_| ())? = SessionState::Deferred(streams.clone());
                Ok(SessionView::Deferred(streams))
            }
            Err(()) => {
                *self.state.lock().map_err(|_| ())? = SessionState::Unreadable;
                Ok(SessionView::Unreadable)
            }
        }
    }
}

struct CredentialCache {
    path: PathBuf,
    lock_path: PathBuf,
    receiver_path: PathBuf,
    slot: Mutex<Option<CredState>>,
    receivers: Arc<Mutex<ReceiverState>>,
}

#[derive(Clone)]
enum CredState {
    Absent,
    Read(CredentialRead),
    Unreadable,
}

impl CredentialCache {
    fn new(path: PathBuf, lock_path: PathBuf, receiver_path: PathBuf) -> Self {
        Self {
            path,
            lock_path,
            receiver_path,
            slot: Mutex::new(None),
            receivers: Arc::new(Mutex::new(ReceiverState::Cold)),
        }
    }

    fn load(&self) -> CredState {
        if let Some(cached) = self.slot.lock().ok().and_then(|slot| slot.clone()) {
            return cached;
        }
        let path = self.path.clone();
        let lock_path = self.lock_path.clone();
        let receiver_path = self.receiver_path.clone();
        let (credentials, receivers) = snapshot_paired(&lock_path, &path, &receiver_path);
        if let Ok(mut slot) = self.receivers.lock() {
            if matches!(*slot, ReceiverState::Cold) {
                *slot = receivers;
            }
        }
        if let Ok(mut slot) = self.slot.lock() {
            if slot.is_none() {
                *slot = Some(credentials.clone());
            }
            return slot.clone().unwrap_or(credentials);
        }
        credentials
    }
}

fn snapshot_paired(
    lock_path: &Path,
    credentials: &Path,
    receivers: &Path,
) -> (CredState, ReceiverState) {
    let lock = match publication_lock(lock_path) {
        Ok(file) => file,
        Err(()) => return (CredState::Unreadable, ReceiverState::Failed),
    };
    let credentials = read_credential_state(credentials);
    let receivers = open_receiver_state(receivers);
    drop(lock);
    (credentials, receivers)
}

fn publication_lock(path: &Path) -> Result<File, ()> {
    let Some(parent) = path.parent() else {
        return Err(());
    };
    match fs::symlink_metadata(parent) {
        Ok(meta) if meta.is_dir() => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {
            create_directory(parent).map_err(|_| ())?;
        }
        _ => return Err(()),
    }
    let file = open(path, OpenMode::OpenOrCreate).map_err(|_| ())?;
    file.lock().map_err(|_| ())?;
    Ok(file)
}

fn read_credential_state(path: &Path) -> CredState {
    if !path.exists() {
        return CredState::Absent;
    }
    match fs::read(path) {
        Ok(bytes) => match read_credentials(&bytes) {
            Ok(read) => CredState::Read(read),
            Err(CredentialReadError::NotARegistry | CredentialReadError::Record) => {
                CredState::Unreadable
            }
        },
        Err(_) => CredState::Unreadable,
    }
}

fn open_receiver_state(path: &Path) -> ReceiverState {
    if !path.is_file() {
        return ReceiverState::Absent;
    }
    match ReceiverSnapshot::open(path) {
        Ok(snapshot) => ReceiverState::Open(snapshot),
        Err(ReceiverSnapshotError::Unavailable) => ReceiverState::Failed,
    }
}

struct CanonicalFile {
    files: Arc<SessionFiles>,
}

#[async_trait]
impl ExportSource for CanonicalFile {
    fn kind(&self) -> StoreKind {
        StoreKind::CanonicalRecords
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        self.files.pin().await?;
        Ok(Box::new(CanonicalPin {
            files: self.files.clone(),
        }))
    }
}

struct CanonicalPin {
    files: Arc<SessionFiles>,
}

#[async_trait]
impl PinnedStore for CanonicalPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let carried = self.files.carried.clone();
        match self.files.view().await? {
            SessionView::Absent => {
                attach_carried(absent(StoreKind::CanonicalRecords)?, &carried, &[])
            }
            SessionView::Unreadable => attach_carried(
                skipped_file(StoreKind::CanonicalRecords, "records.sqlite3")?,
                &carried,
                &[],
            ),
            SessionView::Deferred(streams) => {
                let present: Vec<String> = streams
                    .iter()
                    .map(|stream| stream.conversation_id.clone())
                    .collect();
                attach_carried(
                    finish_deferred(StoreKind::CanonicalRecords, &streams)?,
                    &carried,
                    &present,
                )
            }
            SessionView::Bytes(bytes, present) => {
                if content_is_secret(bytes.as_slice()) {
                    let mut records = Vec::new();
                    let mut skipped = Vec::new();
                    withhold(
                        StoreKind::CanonicalRecords,
                        "records.sqlite3",
                        (*bytes).clone(),
                        &mut records,
                        &mut skipped,
                    );
                    attach_carried(
                        finish(StoreKind::CanonicalRecords, "file", records, skipped)?,
                        &carried,
                        &present,
                    )
                } else {
                    let record = public(
                        StoreKind::CanonicalRecords,
                        "records.sqlite3",
                        (*bytes).clone(),
                    )?;
                    attach_carried(
                        finish(StoreKind::CanonicalRecords, "file", vec![record], vec![])?,
                        &carried,
                        &present,
                    )
                }
            }
        }
    }
}

struct DatabaseFile {
    kind: StoreKind,
    name: &'static str,
    path: PathBuf,
}

#[async_trait]
impl ExportSource for DatabaseFile {
    fn kind(&self) -> StoreKind {
        self.kind
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        Ok(Box::new(
            DatabasePin::open(self.kind, self.name, &self.path).await?,
        ))
    }
}

struct DatabasePin {
    kind: StoreKind,
    name: &'static str,
    state: DatabasePinState,
}

enum DatabasePinState {
    Absent,
    Open(SqliteSnapshot),
    Failed,
}

impl DatabasePin {
    async fn open(kind: StoreKind, name: &'static str, path: &Path) -> Result<Self, ()> {
        let state = match fs::symlink_metadata(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => DatabasePinState::Absent,
            Err(_) => DatabasePinState::Failed,
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                DatabasePinState::Failed
            }
            Ok(_) => {
                let path = path.to_path_buf();
                let opened = nessa_telemetry::blocking(move || SqliteSnapshot::open(&path))
                    .await
                    .map_err(|_| ())?;
                match opened {
                    Ok(snapshot) => DatabasePinState::Open(snapshot),
                    Err(()) => DatabasePinState::Failed,
                }
            }
        };
        Ok(Self { kind, name, state })
    }
}

#[async_trait]
impl PinnedStore for DatabasePin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let (kind, name) = (self.kind, self.name);
        let state = std::mem::replace(&mut self.state, DatabasePinState::Failed);
        match state {
            DatabasePinState::Absent => absent(kind),
            DatabasePinState::Failed => skipped_file(kind, name),
            DatabasePinState::Open(snapshot) => {
                let copied = nessa_telemetry::blocking(move || snapshot.database_image())
                    .await
                    .map_err(|_| ())?;
                match copied {
                    Ok(DatabaseImage::Ready(bytes)) => publish_database_image(kind, name, bytes),
                    Ok(DatabaseImage::Bounded) => finish(
                        kind,
                        "bounded",
                        vec![],
                        vec![SkippedRecord::new(kind, name, SkipReason::Bounded).map_err(|_| ())?],
                    ),
                    Err(()) => skipped_file(kind, name),
                }
            }
        }
    }
}

fn publish_database_image(
    kind: StoreKind,
    name: &'static str,
    bytes: Vec<u8>,
) -> Result<SourceCut, ()> {
    let watermark = nessa_backup::domain::Fingerprint::of(&bytes).hex();
    if content_is_secret(&bytes) {
        let mut records = Vec::new();
        let mut skipped = Vec::new();
        withhold(kind, name, bytes, &mut records, &mut skipped);
        return finish(kind, &watermark, records, skipped);
    }
    let record = public(kind, name, bytes)?;
    finish(kind, &watermark, vec![record], vec![])
}

struct NotesFile {
    files: Arc<SessionFiles>,
}

#[async_trait]
impl ExportSource for NotesFile {
    fn kind(&self) -> StoreKind {
        StoreKind::Notes
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        self.files.pin().await?;
        Ok(Box::new(NotesPin {
            files: self.files.clone(),
        }))
    }
}

struct NotesPin {
    files: Arc<SessionFiles>,
}

#[async_trait]
impl PinnedStore for NotesPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        match self.files.view().await? {
            SessionView::Absent => absent(StoreKind::Notes),
            SessionView::Unreadable => skipped_file(StoreKind::Notes, "records.sqlite3"),
            SessionView::Deferred(streams) => finish_deferred(StoreKind::Notes, &streams),
            SessionView::Bytes(bytes, _) => {
                let fingerprint = nessa_backup::domain::Fingerprint::of(bytes.as_slice());
                finish(StoreKind::Notes, &fingerprint.hex(), vec![], vec![])
            }
        }
    }
}

struct MetadataRows {
    facts: Arc<FactsCache>,
}

#[async_trait]
impl ExportSource for MetadataRows {
    fn kind(&self) -> StoreKind {
        StoreKind::ConversationMetadata
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        self.facts.pin().await?;
        Ok(Box::new(MetadataPin {
            facts: self.facts.clone(),
        }))
    }
}

struct MetadataPin {
    facts: Arc<FactsCache>,
}

#[async_trait]
impl PinnedStore for MetadataPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let Some(facts) = self.facts.load().await? else {
            return absent(StoreKind::ConversationMetadata);
        };
        named(
            StoreKind::ConversationMetadata,
            &facts.watermark,
            facts
                .conversations
                .iter()
                .chain(facts.summaries.iter())
                .chain(facts.tombstones.iter()),
            facts
                .skipped
                .iter()
                .filter(|skip| matches!(skip, ExportSkip::Metadata { .. })),
        )
    }
}

struct GrantRows {
    facts: Arc<FactsCache>,
}

#[async_trait]
impl ExportSource for GrantRows {
    fn kind(&self) -> StoreKind {
        StoreKind::ShareGrants
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        self.facts.pin().await?;
        Ok(Box::new(GrantPin {
            facts: self.facts.clone(),
        }))
    }
}

struct GrantPin {
    facts: Arc<FactsCache>,
}

#[async_trait]
impl PinnedStore for GrantPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let Some(facts) = self.facts.load().await? else {
            return absent(StoreKind::ShareGrants);
        };
        named(
            StoreKind::ShareGrants,
            &facts.watermark,
            facts.grants.iter(),
            facts
                .skipped
                .iter()
                .filter(|skip| matches!(skip, ExportSkip::Grant { .. })),
        )
    }
}

#[derive(Clone)]
struct LabeledRoot {
    path: PathBuf,
    label: &'static str,
}

fn plain_root(path: PathBuf) -> LabeledRoot {
    LabeledRoot { path, label: "" }
}

fn labeled_root(path: PathBuf, label: &'static str) -> LabeledRoot {
    LabeledRoot { path, label }
}

struct DirectoryStore {
    kind: StoreKind,
    roots: Vec<LabeledRoot>,
    extra_files: Vec<PathBuf>,
    grants: Option<Arc<GrantFiles>>,
}

#[async_trait]
impl ExportSource for DirectoryStore {
    fn kind(&self) -> StoreKind {
        self.kind
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        if let Some(grants) = &self.grants {
            grants.pin().await?;
        }
        let roots = self.roots.clone();
        let extra_files = self.extra_files.clone();
        let frozen = nessa_telemetry::blocking(move || freeze_directory(&roots, &extra_files))
            .await
            .map_err(|_| ())?;
        Ok(Box::new(DirectoryPin {
            kind: self.kind,
            present: frozen.present,
            files: frozen.files,
            grants: self.grants.clone(),
        }))
    }
}

struct DirectoryPin {
    kind: StoreKind,
    present: bool,
    files: Vec<FrozenFile>,
    grants: Option<Arc<GrantFiles>>,
}

#[async_trait]
impl PinnedStore for DirectoryPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let kind = self.kind;
        let present = self.present;
        let files = std::mem::take(&mut self.files);
        let grants = self.grants.clone();
        nessa_telemetry::blocking(move || assemble_directory(kind, present, files, grants))
            .await
            .map_err(|_| ())?
    }
}

fn assemble_directory(
    kind: StoreKind,
    present: bool,
    files: Vec<FrozenFile>,
    grants: Option<Arc<GrantFiles>>,
) -> Result<SourceCut, ()> {
    let mut records = Vec::new();
    let mut skipped = Vec::new();
    materialize(kind, files, &mut records, &mut skipped);
    if let Some(grants) = grants {
        let snapshot = grants.view()?;
        push_capped_jsonl(
            kind,
            "grants-audit.jsonl",
            snapshot.audit,
            &mut records,
            &mut skipped,
        )?;
    }
    if !present && records.is_empty() && skipped.is_empty() {
        return absent(kind);
    }
    finish(
        kind,
        &records.len().saturating_add(skipped.len()).to_string(),
        records,
        skipped,
    )
}

struct GrantFiles {
    directory: PathBuf,
    state: Mutex<Option<GrantSnapshot>>,
}

#[derive(Clone)]
struct GrantSnapshot {
    grants: CappedFile,
    audit: CappedFile,
}

impl GrantFiles {
    fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            state: Mutex::new(None),
        }
    }

    async fn pin(&self) -> Result<(), ()> {
        if self.state.lock().map_err(|_| ())?.is_some() {
            return Ok(());
        }
        let directory = self.directory.clone();
        let snapshot = nessa_telemetry::blocking(move || snapshot_grants(&directory))
            .await
            .map_err(|_| ())?;
        let mut guard = self.state.lock().map_err(|_| ())?;
        if guard.is_none() {
            *guard = Some(snapshot);
        }
        Ok(())
    }

    fn view(&self) -> Result<GrantSnapshot, ()> {
        self.state.lock().map_err(|_| ())?.clone().ok_or(())
    }
}

fn snapshot_grants(directory: &Path) -> GrantSnapshot {
    if !directory.is_dir() {
        return GrantSnapshot {
            grants: CappedFile::Missing,
            audit: CappedFile::Missing,
        };
    }
    let locked = (|| {
        let file = open(&directory.join("grants.lock"), OpenMode::OpenOrCreate)?;
        file.lock()?;
        Ok::<_, std::io::Error>(file)
    })();
    let Ok(lock) = locked else {
        return GrantSnapshot {
            grants: CappedFile::Unreadable,
            audit: CappedFile::Unreadable,
        };
    };
    let grants = read_capped(&directory.join("grants.json"), PUBLIC_FILE_LIMIT);
    let audit = read_capped(&directory.join("grants-audit.jsonl"), PUBLIC_FILE_LIMIT);
    drop(lock);
    GrantSnapshot { grants, audit }
}

struct EnvironmentGrantFile {
    grants: Arc<GrantFiles>,
}

#[async_trait]
impl ExportSource for EnvironmentGrantFile {
    fn kind(&self) -> StoreKind {
        StoreKind::EnvironmentGrants
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        self.grants.pin().await?;
        Ok(Box::new(EnvironmentGrantPin {
            grants: self.grants.clone(),
        }))
    }
}

struct EnvironmentGrantPin {
    grants: Arc<GrantFiles>,
}

#[async_trait]
impl PinnedStore for EnvironmentGrantPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let snapshot = self.grants.view()?;
        if matches!(snapshot.grants, CappedFile::Missing) {
            return absent(StoreKind::EnvironmentGrants);
        }
        let mut records = Vec::new();
        let mut skipped = Vec::new();
        push_capped_record(
            StoreKind::EnvironmentGrants,
            "grants.json",
            snapshot.grants,
            &mut records,
            &mut skipped,
        )?;
        finish(StoreKind::EnvironmentGrants, "file", records, skipped)
    }
}

struct RetiredStore(StoreKind);

struct RetiredPin(StoreKind);

#[async_trait]
impl ExportSource for RetiredStore {
    fn kind(&self) -> StoreKind {
        self.0
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        Ok(Box::new(RetiredPin(self.0)))
    }
}

#[async_trait]
impl PinnedStore for RetiredPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        absent(self.0)
    }
}

struct RelayStore {
    namespace: PathBuf,
}

#[async_trait]
impl ExportSource for RelayStore {
    fn kind(&self) -> StoreKind {
        StoreKind::RelayConfiguration
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        let namespace = self.namespace.clone();
        let pinned = nessa_telemetry::blocking(move || pin_relay(&namespace))
            .await
            .map_err(|_| ())?;
        Ok(Box::new(RelayPin { pinned }))
    }
}

struct RelayPin {
    pinned: PinnedRelay,
}

struct PinnedRelay {
    config: Option<FrozenFile>,
    peers: Vec<FrozenFile>,
    config_exists: bool,
    peers_exist: bool,
    peers_unreadable: bool,
}

#[async_trait]
impl PinnedStore for RelayPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let pinned = std::mem::replace(
            &mut self.pinned,
            PinnedRelay {
                config: None,
                peers: Vec::new(),
                config_exists: false,
                peers_exist: false,
                peers_unreadable: false,
            },
        );
        nessa_telemetry::blocking(move || read_relay(pinned))
            .await
            .map_err(|_| ())?
    }
}

fn pin_relay(namespace: &Path) -> PinnedRelay {
    let config_path = namespace.join("config.json");
    let config_exists = config_path.exists();
    let config = config_exists.then(|| freeze_one("config.json".to_owned(), &config_path, false));
    let peers_path = namespace.join("peer-gateways");
    let peers_exist = peers_path.is_dir();
    let mut peers = Vec::new();
    let mut peers_unreadable = false;
    if peers_exist {
        match fs::read_dir(&peers_path) {
            Ok(entries) => {
                for entry in entries {
                    let Ok(entry) = entry else {
                        peers_unreadable = true;
                        continue;
                    };
                    let path = entry.path();
                    if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                        continue;
                    }
                    let identity = file_identity(&peers_path, &path);
                    peers.push(freeze_one(identity, &path, false));
                }
            }
            Err(_) => peers_unreadable = true,
        }
    }
    PinnedRelay {
        config,
        peers,
        config_exists,
        peers_exist,
        peers_unreadable,
    }
}

fn read_relay(pinned: PinnedRelay) -> Result<SourceCut, ()> {
    if pinned.peers_unreadable {
        return Err(());
    }
    let mut records = Vec::new();
    let mut skipped = Vec::new();
    if let Some(config) = pinned.config {
        match read_frozen(&config)? {
            FrozenRead::Unreadable => {
                skipped.push(skip(StoreKind::RelayConfiguration, "config.json")?);
            }
            FrozenRead::Bounded => skipped.push(
                SkippedRecord::new(
                    StoreKind::RelayConfiguration,
                    "config.json",
                    SkipReason::Bounded,
                )
                .map_err(|_| ())?,
            ),
            FrozenRead::Bytes(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(value) => {
                    if value.get("boat").is_some() {
                        match BoatRuntimeConfig::from_document(&bytes) {
                            Ok(runtime) => records.push(public(
                                StoreKind::RelayConfiguration,
                                "boat-runtime",
                                serde_json::to_vec(&runtime.section()).map_err(|_| ())?,
                            )?),
                            Err(_) => {
                                skipped.push(skip(StoreKind::RelayConfiguration, "boat-runtime")?)
                            }
                        }
                    }
                    if let Some(relay) = value.get("native").and_then(|native| native.get("relay"))
                    {
                        if !relay.is_null() {
                            let encoded = serde_json::to_vec(relay).map_err(|_| ())?;
                            records.push(public(
                                StoreKind::RelayConfiguration,
                                "gateway",
                                encoded,
                            )?);
                        }
                    }
                }
                Err(_) => skipped.push(skip(StoreKind::RelayConfiguration, "config.json")?),
            },
        }
    }
    for peer in pinned.peers {
        let identity = peer.identity.clone();
        match read_frozen(&peer)? {
            FrozenRead::Unreadable => {
                skipped.push(skip(StoreKind::RelayConfiguration, &identity)?);
            }
            FrozenRead::Bounded => skipped.push(
                SkippedRecord::new(
                    StoreKind::RelayConfiguration,
                    &identity,
                    SkipReason::Bounded,
                )
                .map_err(|_| ())?,
            ),
            FrozenRead::Bytes(bytes) => {
                let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
                    skipped.push(skip(StoreKind::RelayConfiguration, &identity)?);
                    continue;
                };
                if let Some(relay) = value.get("relay").filter(|relay| !relay.is_null()) {
                    let encoded = serde_json::to_vec(relay).map_err(|_| ())?;
                    records.push(public(
                        StoreKind::RelayConfiguration,
                        &format!("peer-{identity}"),
                        encoded,
                    )?);
                }
            }
        }
    }
    if records.is_empty() && skipped.is_empty() && !pinned.config_exists && !pinned.peers_exist {
        return absent(StoreKind::RelayConfiguration);
    }
    finish(
        StoreKind::RelayConfiguration,
        &records.len().saturating_add(skipped.len()).to_string(),
        records,
        skipped,
    )
}

struct CredentialStore {
    kind: StoreKind,
    credentials: Arc<CredentialCache>,
    wanted: Option<CredentialKind>,
}

#[async_trait]
impl ExportSource for CredentialStore {
    fn kind(&self) -> StoreKind {
        self.kind
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        let kind = self.kind;
        let credentials = self.credentials.clone();
        let wanted = self.wanted;
        let cut = nessa_telemetry::blocking(move || {
            CredentialStore {
                kind,
                credentials,
                wanted,
            }
            .cut()
        })
        .await
        .map_err(|_| ())?;
        copied(cut)
    }
}

impl CredentialStore {
    fn cut(&self) -> Result<SourceCut, ()> {
        let Some(wanted) = self.wanted else {
            return match self.credentials.load() {
                CredState::Unreadable => Err(()),
                CredState::Absent => absent(self.kind),
                CredState::Read(_) => finish(self.kind, "0", vec![], vec![]),
            };
        };
        match self.credentials.load() {
            CredState::Absent => absent(self.kind),
            CredState::Unreadable => Err(()),
            CredState::Read(read) => {
                let mut records = Vec::new();
                let mut skipped = Vec::new();
                if wanted == CredentialKind::Device {
                    for identity in &read.skipped {
                        skipped.push(skip(self.kind, identity)?);
                    }
                }
                for credential in read
                    .credentials
                    .iter()
                    .filter(|credential| credential.kind == wanted)
                {
                    records.push(public(
                        self.kind,
                        &credential.id,
                        credential.record.clone(),
                    )?);
                }
                finish(self.kind, &records.len().to_string(), records, skipped)
            }
        }
    }
}

struct Receivers {
    state: Arc<Mutex<ReceiverState>>,
    credentials: Arc<CredentialCache>,
}

enum ReceiverState {
    Cold,
    Absent,
    Open(ReceiverSnapshot),
    Failed,
}

impl Receivers {
    fn new(credentials: Arc<CredentialCache>) -> Self {
        Self {
            state: credentials.receivers.clone(),
            credentials,
        }
    }
}

#[async_trait]
impl ExportSource for Receivers {
    fn kind(&self) -> StoreKind {
        StoreKind::ReceiverAccess
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        let credentials = self.credentials.clone();
        nessa_telemetry::blocking(move || {
            let _state = credentials.load();
        })
        .await
        .map_err(|_| ())?;
        Ok(Box::new(ReceiverPin {
            state: self.state.clone(),
        }))
    }
}

struct ReceiverPin {
    state: Arc<Mutex<ReceiverState>>,
}

#[async_trait]
impl PinnedStore for ReceiverPin {
    async fn read(&mut self) -> Result<SourceCut, ()> {
        let snapshot = {
            let mut guard = self.state.lock().map_err(|_| ())?;
            match std::mem::replace(&mut *guard, ReceiverState::Cold) {
                ReceiverState::Absent => {
                    *guard = ReceiverState::Absent;
                    return absent(StoreKind::ReceiverAccess);
                }
                ReceiverState::Failed => {
                    *guard = ReceiverState::Failed;
                    return Err(());
                }
                ReceiverState::Open(snapshot) => snapshot,
                ReceiverState::Cold => return Err(()),
            }
        };
        let read = nessa_telemetry::blocking(move || snapshot.read())
            .await
            .map_err(|_| ())?;
        let (watermark, rows, skipped_ids) = read.map_err(|_| ())?;
        let mut records = Vec::new();
        let mut skipped = Vec::new();
        for row in rows {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "receiverId": row.receiver_id,
                "credentialId": row.credential_id,
                "accessEpoch": row.access_epoch,
                "active": row.active,
            }))
            .map_err(|_| ())?;
            records.push(public(StoreKind::ReceiverAccess, &row.receiver_id, bytes)?);
        }
        for identity in skipped_ids {
            skipped.push(skip(StoreKind::ReceiverAccess, &identity)?);
        }
        finish(StoreKind::ReceiverAccess, &watermark, records, skipped)
    }
}

struct InventoryCut<'a> {
    log: &'a dyn DeletionLogStore,
}

#[async_trait]
impl ExportSource for InventoryCut<'_> {
    fn kind(&self) -> StoreKind {
        StoreKind::DeletionInventory
    }

    async fn pin(&self) -> Result<Box<dyn PinnedStore>, ()> {
        copied(self.cut().await)
    }
}

impl InventoryCut<'_> {
    async fn cut(&self) -> Result<SourceCut, ()> {
        let log = self.log.load().await?;
        let bytes = log.canonical().into_bytes();
        let record = public(StoreKind::DeletionInventory, "log", bytes)?;
        finish(
            StoreKind::DeletionInventory,
            &log.watermark(),
            vec![record],
            vec![],
        )
    }
}

struct NamespaceFences {
    namespace: PathBuf,
    facts: Arc<FactsCache>,
    credentials: Arc<CredentialCache>,
}

pub async fn read_committed_fences(namespace: &Path) -> Result<Vec<DeletionFence>, ()> {
    let facts = FactsCache::new(
        namespace.join("conversations").join("metadata.sqlite3"),
        nessa_conversation_stores::infrastructure::access_grants_path(namespace),
    );
    facts.pin().await?;
    let credentials = CredentialCache::new(
        namespace.join("auth").join("credentials.v1.json"),
        namespace.join("receiver-access").join("publication.lock"),
        namespace
            .join("receiver-access")
            .join("receiver-access.sqlite3"),
    );
    NamespaceFences {
        namespace: namespace.to_path_buf(),
        facts: Arc::new(facts),
        credentials: Arc::new(credentials),
    }
    .fences()
    .await
}

#[async_trait]
impl FenceSource for NamespaceFences {
    async fn fences(&self) -> Result<Vec<DeletionFence>, ()> {
        let mut fences = Vec::new();
        let mut failed = false;
        let workers = match worker_credential_ids(&self.namespace) {
            Ok(ids) => ids,
            Err(()) => {
                failed = true;
                HashSet::new()
            }
        };
        match self.facts.fence_facts().await {
            Ok(Some(facts)) => {
                fences.extend(fences_from_facts(&facts));
            }
            Ok(None) => {}
            Err(()) => failed = true,
        }
        match self.credentials.load() {
            CredState::Read(read) => {
                if !read.skipped.is_empty() {
                    failed = true;
                }
                for credential in read
                    .credentials
                    .iter()
                    .filter(|credential| credential.revoked)
                {
                    let kind = enrolled_kind(credential.kind, &credential.id, &workers);
                    if let Ok(fence) =
                        DeletionFence::credential(kind, &credential.id, credential.fingerprint)
                    {
                        fences.push(fence);
                    }
                }
            }
            CredState::Absent => {}
            CredState::Unreadable => failed = true,
        }
        if failed {
            return Err(());
        }
        Ok(fences)
    }
}

fn worker_credential_ids(namespace: &Path) -> Result<HashSet<String>, ()> {
    let mut ids = HashSet::new();
    read_worker_tree(&namespace.join("workers"), &mut ids)?;
    read_worker_tree(&namespace.join("environment").join("workers"), &mut ids)?;
    Ok(ids)
}

fn read_worker_tree(root: &Path, ids: &mut HashSet<String>) -> Result<(), ()> {
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(()),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(());
    }
    walk_worker_dir(root, ids)
}

fn walk_worker_dir(directory: &Path, ids: &mut HashSet<String>) -> Result<(), ()> {
    for entry in fs::read_dir(directory).map_err(|_| ())? {
        let path = entry.map_err(|_| ())?.path();
        let metadata = fs::symlink_metadata(&path).map_err(|_| ())?;
        if metadata.file_type().is_symlink() {
            return Err(());
        }
        if metadata.is_dir() {
            walk_worker_dir(&path, ids)?;
            continue;
        }
        if !metadata.is_file() {
            return Err(());
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            return Err(());
        };
        if !name.ends_with(".json") {
            continue;
        }
        let value: Value =
            serde_json::from_slice(&fs::read(&path).map_err(|_| ())?).map_err(|_| ())?;
        let Some(id) = value.get("credentialId").and_then(Value::as_str) else {
            return Err(());
        };
        if id.is_empty() || id.len() > 512 || id.bytes().any(|byte| byte < 0x20) {
            return Err(());
        }
        ids.insert(id.to_owned());
    }
    Ok(())
}

fn enrolled_kind(kind: CredentialKind, id: &str, workers: &HashSet<String>) -> CredentialKind {
    if kind == CredentialKind::EnvironmentPeer && workers.contains(id) {
        CredentialKind::Worker
    } else {
        kind
    }
}

fn fences_from_facts(facts: &ExportFences) -> Vec<DeletionFence> {
    let mut fences = Vec::new();
    for tombstone in &facts.tombstones {
        let Ok(value) = serde_json::from_slice::<Value>(&tombstone.bytes) else {
            continue;
        };
        let Some(id) = value.get("conversationId").and_then(Value::as_str) else {
            continue;
        };
        let Some(deleted_at_ms) = value.get("deletedAtMs").and_then(Value::as_u64) else {
            continue;
        };
        let with_artifacts = value.get("withArtifacts").and_then(Value::as_bool) == Some(true);
        if let Ok(fence) = DeletionFence::conversation(id, deleted_at_ms, with_artifacts) {
            fences.push(fence);
        }
    }
    for revocation in &facts.revocations {
        let Some(role) = GrantRole::parse(&revocation.capabilities) else {
            continue;
        };
        if let Ok(fence) = DeletionFence::share_grant(
            &revocation.conversation_id,
            &revocation.receiver_id,
            &revocation.credential_id,
            role,
            revocation.sequence,
        ) {
            fences.push(fence);
        }
    }
    fences
}

fn named<'a>(
    kind: StoreKind,
    watermark: &str,
    records: impl Iterator<Item = &'a NamedRecord>,
    skipped: impl Iterator<Item = &'a ExportSkip>,
) -> Result<SourceCut, ()> {
    let mut captured = Vec::new();
    for record in records {
        captured.push(public(kind, &record.identity, record.bytes.clone())?);
    }
    let mut skips = Vec::new();
    for skip_row in skipped {
        let identity = match skip_row {
            ExportSkip::Metadata { identity } | ExportSkip::Grant { identity } => identity,
        };
        skips.push(skip(kind, identity)?);
    }
    finish(kind, watermark, captured, skips)
}

struct FrozenFile {
    identity: String,
    body: FrozenBody,
}

enum FrozenBody {
    Ready {
        file: File,
        len: u64,
        secret_path: bool,
        jsonl: bool,
    },
    Bounded,
    Unreadable,
}

struct FrozenTree {
    present: bool,
    files: Vec<FrozenFile>,
}

enum FrozenRead {
    Bytes(Vec<u8>),
    Bounded,
    Unreadable,
}

fn freeze_directory(roots: &[LabeledRoot], extra_files: &[PathBuf]) -> FrozenTree {
    let mut files = Vec::new();
    let mut present = false;
    for root in roots {
        if !root.path.exists() {
            continue;
        }
        present = true;
        freeze_tree(&root.path, &root.path, root.label, &mut files);
    }
    for path in extra_files {
        if !path.exists() {
            continue;
        }
        present = true;
        files.push(freeze_one(file_name(path), path, true));
    }
    FrozenTree { present, files }
}

fn freeze_tree(root: &Path, directory: &Path, label: &str, files: &mut Vec<FrozenFile>) {
    let Ok(entries) = fs::read_dir(directory) else {
        files.push(FrozenFile {
            identity: named_identity(label, root, directory),
            body: FrozenBody::Unreadable,
        });
        return;
    };
    let mut index = 0u64;
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                index += 1;
                files.push(FrozenFile {
                    identity: format!("entry-{index}"),
                    body: FrozenBody::Unreadable,
                });
                continue;
            }
        };
        let path = entry.path();
        if path
            .file_name()
            .is_some_and(|name| name == "outbox" || name == "inbox")
        {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            files.push(FrozenFile {
                identity: named_identity(label, root, &path),
                body: FrozenBody::Unreadable,
            });
            continue;
        };
        if metadata.file_type().is_symlink() {
            files.push(FrozenFile {
                identity: named_identity(label, root, &path),
                body: FrozenBody::Unreadable,
            });
            continue;
        }
        if metadata.is_dir() {
            freeze_tree(root, &path, label, files);
            continue;
        }
        files.push(freeze_one(named_identity(label, root, &path), &path, true));
    }
}

fn freeze_one(identity: String, path: &Path, allow_jsonl: bool) -> FrozenFile {
    let secret_path = path_sensitivity(path) == Sensitivity::Secret;
    let jsonl = allow_jsonl
        && !secret_path
        && path.extension().and_then(|ext| ext.to_str()) == Some("jsonl");
    let file = match File::open(path) {
        Ok(file) => file,
        Err(_) => {
            return FrozenFile {
                identity,
                body: FrozenBody::Unreadable,
            };
        }
    };
    let len = file
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or(u64::MAX);
    if len > PUBLIC_FILE_LIMIT {
        return FrozenFile {
            identity,
            body: FrozenBody::Bounded,
        };
    }
    FrozenFile {
        identity,
        body: FrozenBody::Ready {
            file,
            len,
            secret_path,
            jsonl,
        },
    }
}

fn read_frozen(frozen: &FrozenFile) -> Result<FrozenRead, ()> {
    match &frozen.body {
        FrozenBody::Bounded => Ok(FrozenRead::Bounded),
        FrozenBody::Unreadable => Ok(FrozenRead::Unreadable),
        FrozenBody::Ready { file, len, .. } => {
            let mut bytes = Vec::new();
            file.try_clone()
                .map_err(|_| ())?
                .take(*len)
                .read_to_end(&mut bytes)
                .map_err(|_| ())?;
            if bytes.len() as u64 != *len {
                return Ok(FrozenRead::Unreadable);
            }
            Ok(FrozenRead::Bytes(bytes))
        }
    }
}

fn materialize(
    kind: StoreKind,
    files: Vec<FrozenFile>,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) {
    for file in files {
        let identity = file.identity.clone();
        let secret_path = matches!(
            file.body,
            FrozenBody::Ready {
                secret_path: true,
                ..
            }
        );
        let jsonl = matches!(file.body, FrozenBody::Ready { jsonl: true, .. });
        match read_frozen(&file) {
            Ok(FrozenRead::Bytes(bytes)) if jsonl => {
                push_jsonl_bytes(kind, &identity, bytes, records, skipped)
            }
            Ok(FrozenRead::Bytes(bytes)) => {
                push_bytes(kind, &identity, bytes, secret_path, records, skipped);
            }
            Ok(FrozenRead::Bounded) => {
                if let Ok(record) = SkippedRecord::new(kind, &identity, SkipReason::Bounded) {
                    skipped.push(record);
                }
            }
            Ok(FrozenRead::Unreadable) | Err(()) => {
                if let Ok(record) = skip(kind, &identity) {
                    skipped.push(record);
                }
            }
        }
    }
}

#[cfg(test)]
pub fn open_at_cut(path: &Path) -> std::io::Result<File> {
    let frozen = freeze_one("file".to_owned(), path, false);
    match frozen.body {
        FrozenBody::Ready { file, .. } => Ok(file),
        FrozenBody::Bounded => Err(std::io::Error::other("bounded")),
        FrozenBody::Unreadable => Err(std::io::Error::other("unreadable")),
    }
}

fn named_identity(label: &str, root: &Path, path: &Path) -> String {
    let relative = file_identity(root, path);
    if label.is_empty() {
        relative
    } else {
        format!("{label}/{relative}")
    }
}

fn push_jsonl_bytes(
    kind: StoreKind,
    identity: &str,
    bytes: Vec<u8>,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) {
    if content_is_secret(&bytes) {
        withhold(kind, identity, bytes, records, skipped);
        return;
    }
    let Ok(text) = String::from_utf8(bytes) else {
        if let Ok(record) = skip(kind, identity) {
            skipped.push(record);
        }
        return;
    };
    match jsonl_cut(kind, &text) {
        Ok(cut) => {
            records.extend(cut.records().iter().cloned());
            skipped.extend(cut.skipped().iter().cloned());
        }
        Err(_) => {
            if let Ok(record) = skip(kind, identity) {
                skipped.push(record);
            }
        }
    }
}

#[derive(Clone)]
enum CappedFile {
    Missing,
    Unreadable,
    Bounded,
    Bytes(Vec<u8>),
}

fn read_capped(path: &Path, limit: u64) -> CappedFile {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return CappedFile::Missing,
        Err(_) => return CappedFile::Unreadable,
    };
    let length = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    if length > limit {
        return CappedFile::Bounded;
    }
    let mut bytes = Vec::new();
    let mut limited = file.take(limit.saturating_add(1));
    if limited.read_to_end(&mut bytes).is_err() {
        return CappedFile::Unreadable;
    }
    if bytes.len() as u64 > limit {
        return CappedFile::Bounded;
    }
    CappedFile::Bytes(bytes)
}

fn push_capped_record(
    kind: StoreKind,
    identity: &str,
    file: CappedFile,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) -> Result<(), ()> {
    match file {
        CappedFile::Missing => Ok(()),
        CappedFile::Unreadable => {
            skipped.push(skip(kind, identity)?);
            Ok(())
        }
        CappedFile::Bounded => {
            skipped.push(SkippedRecord::new(kind, identity, SkipReason::Bounded).map_err(|_| ())?);
            Ok(())
        }
        CappedFile::Bytes(bytes) => {
            push_bytes(kind, identity, bytes, false, records, skipped);
            Ok(())
        }
    }
}

fn push_capped_jsonl(
    kind: StoreKind,
    identity: &str,
    file: CappedFile,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) -> Result<(), ()> {
    match file {
        CappedFile::Missing => Ok(()),
        CappedFile::Unreadable => {
            skipped.push(skip(kind, identity)?);
            Ok(())
        }
        CappedFile::Bounded => {
            skipped.push(SkippedRecord::new(kind, identity, SkipReason::Bounded).map_err(|_| ())?);
            Ok(())
        }
        CappedFile::Bytes(bytes) => {
            if content_is_secret(&bytes) {
                withhold(kind, identity, bytes, records, skipped);
                return Ok(());
            }
            let Ok(text) = String::from_utf8(bytes) else {
                skipped.push(skip(kind, identity)?);
                return Ok(());
            };
            match jsonl_cut(kind, &text) {
                Ok(cut) => {
                    records.extend(cut.records().iter().cloned());
                    skipped.extend(cut.skipped().iter().cloned());
                    Ok(())
                }
                Err(_) => {
                    skipped.push(skip(kind, identity)?);
                    Ok(())
                }
            }
        }
    }
}

fn push_bytes(
    kind: StoreKind,
    identity: &str,
    bytes: Vec<u8>,
    secret_path: bool,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) {
    let content_secret = content_is_secret(&bytes);
    let secret = secret_path || content_secret;
    if secret && content_secret {
        withhold(kind, identity, bytes, records, skipped);
        return;
    }
    let captured = if secret {
        CapturedRecord::new(kind, identity, Sensitivity::Secret, bytes)
    } else {
        CapturedRecord::new(kind, identity, Sensitivity::Public, bytes)
    };
    match captured {
        Ok(record) => records.push(record),
        Err(_) => {
            if let Ok(record) = skip(kind, "unnameable") {
                skipped.push(record);
            }
        }
    }
}

/// Benign field names that contain generic words like "token" or "key" but never carry secrets.
const SAFE_EXPORT_JSON_KEYS: &[&str] = &[
    "publickey",
    "keyid",
    "idempotencykey",
    "partitionkey",
    "sortkey",
    "cachekey",
    "tokencount",
    "inputtokens",
    "outputtokens",
    "totaltokens",
    "maxtokens",
    "cachedtokens",
    "reasoningtokens",
    "tokenusage",
    "tokenlimit",
    "tokentype",
    "tokenbudget",
];

const SECRET_KEY_SUBSTRINGS: &[&str] = &[
    "secret",
    "password",
    "passwd",
    "passphrase",
    "privatekey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "mackey",
    "apikey",
    "verifier",
    "credential",
    "cookie",
    "authorization",
    "bearer",
    "token",
];

const SECRET_VALUE_PREFIXES: &[&str] = &["ghp_", "gho_", "ghs_", "github_pat_", "sk-", "xoxb-", "xoxp-", "AKIA"];

const PEM_BEGIN: &[u8] = b"-----BEGIN";
const PRIVATE_KEY_LABEL: &[u8] = b"PRIVATE KEY";
const PEM_HEADER_LIMIT: usize = 256;

pub fn content_is_secret(bytes: &[u8]) -> bool {
    bytes_hold_secret(bytes) || json_has_secret(bytes)
}

fn normalize_key(key: &str) -> String {
    key.bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

fn is_secret_key_name(key: &str) -> bool {
    let normalized = normalize_key(key);
    if normalized.is_empty() || SAFE_EXPORT_JSON_KEYS.contains(&normalized.as_str()) {
        return false;
    }
    SECRET_KEY_SUBSTRINGS
        .iter()
        .any(|needle| normalized.contains(needle))
}

fn value_looks_secret(text: &str) -> bool {
    if holds_private_key_header(text.as_bytes()) {
        return true;
    }
    let trimmed = text.trim_start();
    if trimmed.len() > 7 && trimmed.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
        return true;
    }
    SECRET_VALUE_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
}

fn json_has_secret(bytes: &[u8]) -> bool {
    if let Ok(value) = serde_json::from_slice::<Value>(bytes) {
        return secret_key(&value);
    }
    // Also inspect JSONL line-by-line so multi-record logs do not bypass JSON key checks.
    if let Ok(text) = std::str::from_utf8(bytes) {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                    if secret_key(&value) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn bytes_hold_secret(bytes: &[u8]) -> bool {
    if holds_private_key_header(bytes) {
        return true;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        if has_raw_secret_marker(text) {
            return true;
        }
    }
    false
}

fn has_raw_secret_marker(text: &str) -> bool {
    // Check quoted JSON-style keys even in truncated/non-JSON payloads.
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else {
            break;
        };
        let candidate = &after[..end];
        let trailing = after[end + 1..].trim_start();
        if trailing.starts_with(':') && is_secret_key_name(candidate) {
            return true;
        }
        rest = &after[end + 1..];
    }
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((name, _)) = trimmed.split_once(':').or_else(|| trimmed.split_once('=')) {
            let key = name.trim().trim_matches('"');
            if !key.contains(char::is_whitespace) && is_secret_key_name(key) {
                return true;
            }
        }
    }
    false
}

fn holds_private_key_header(bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while let Some(at) = find_bytes(rest, PEM_BEGIN) {
        let after = at + PEM_BEGIN.len();
        let line = &rest[after..];
        let end = line
            .iter()
            .position(|byte| *byte == b'\n' || *byte == b'\r')
            .unwrap_or(line.len())
            .min(PEM_HEADER_LIMIT);
        if find_bytes(&line[..end], PRIVATE_KEY_LABEL).is_some() {
            return true;
        }
        rest = &rest[after..];
    }
    false
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn secret_key(value: &Value) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .any(|(key, child)| is_secret_key_name(key) || secret_key(child)),
        Value::Array(items) => items.iter().any(secret_key),
        Value::String(text) => value_looks_secret(text),
        _ => false,
    }
}

fn withhold(
    kind: StoreKind,
    identity: &str,
    bytes: Vec<u8>,
    records: &mut Vec<CapturedRecord>,
    skipped: &mut Vec<SkippedRecord>,
) {
    match CapturedRecord::new(kind, identity, Sensitivity::Secret, bytes) {
        Ok(record) => records.push(record),
        Err(_) => {
            if let Ok(record) = skip(kind, "unnameable") {
                skipped.push(record);
            }
            return;
        }
    }
    if let Ok(record) = SkippedRecord::new(kind, identity, SkipReason::Secret) {
        skipped.push(record);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file")
        .to_owned()
}

fn file_identity(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn copied(cut: Result<SourceCut, ()>) -> Result<Box<dyn PinnedStore>, ()> {
    Ok(Box::new(CopiedStore::new(cut?)))
}

fn public(kind: StoreKind, identity: &str, bytes: Vec<u8>) -> Result<CapturedRecord, ()> {
    CapturedRecord::new(kind, identity, Sensitivity::Public, bytes).map_err(|_| ())
}

fn skip(kind: StoreKind, identity: &str) -> Result<SkippedRecord, ()> {
    SkippedRecord::new(kind, identity, SkipReason::Unreadable).map_err(|_| ())
}

fn skipped_file(kind: StoreKind, identity: &str) -> Result<SourceCut, ()> {
    finish(kind, "unavailable", vec![], vec![skip(kind, identity)?])
}

fn attach_carried(
    cut: SourceCut,
    carried: &[DeferredEntry],
    present: &[String],
) -> Result<SourceCut, ()> {
    let mut deferred = cut.deferred().to_vec();
    for entry in carried {
        if present.iter().any(|id| id == entry.conversation_id())
            || deferred
                .iter()
                .any(|have| have.conversation_id() == entry.conversation_id())
        {
            continue;
        }
        deferred.push(entry.clone());
    }
    if deferred.len() == cut.deferred().len() {
        return Ok(cut);
    }
    SourceCut::with_deferred(
        cut.store(),
        cut.watermark().clone(),
        cut.records().to_vec(),
        cut.skipped().to_vec(),
        deferred,
    )
    .map_err(|_| ())
}

fn outstanding_deferred(namespace: &Path) -> Result<Vec<DeferredEntry>, ExportFailure> {
    let pointer = namespace.join("backup").join("accepted-restore.txt");
    let text = match fs::read_to_string(&pointer) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return if installed_restore(namespace) {
                Err(ExportFailure::Inventory)
            } else {
                Ok(Vec::new())
            };
        }
        Err(_) => return Err(ExportFailure::Inventory),
    };
    let binding = nessa_backup::application::binding_from_pointer(&text)
        .map_err(|_| ExportFailure::Inventory)?;
    if !binding.audit.join("restore.jsonl").is_file() {
        return Err(ExportFailure::Inventory);
    }
    let audit =
        nessa_backup::infrastructure::FileRestoreAudit::open(&binding.audit, AuditReadClock)
            .map_err(|_| ExportFailure::Inventory)?;
    if nessa_backup::application::confirm_accepted(
        &binding.live,
        &nessa_backup::infrastructure::DirectoryQuarantine,
        &audit,
    )
    .is_err()
        || accepted_tree_matches(
            &binding.live,
            &nessa_backup::infrastructure::DirectoryQuarantine,
        )
        .is_err()
    {
        return Err(ExportFailure::Inventory);
    }
    let text = match fs::read_to_string(binding.live.join("deferred.txt")) {
        Ok(text) => text,
        Err(_) => return Err(ExportFailure::Inventory),
    };
    let lines = decode_deferred(&text).map_err(|_| ExportFailure::Inventory)?;
    let deleted = deleted_conversations(namespace);
    let mut entries = Vec::new();
    for line in lines {
        if line.store != StoreKind::CanonicalRecords || deleted.contains(&line.conversation_id) {
            continue;
        }
        entries.push(
            DeferredEntry::new(
                StoreKind::CanonicalRecords,
                line.conversation_id,
                line.size,
                line.digest,
            )
            .map_err(|_| ExportFailure::Inventory)?,
        );
    }
    Ok(entries)
}

pub fn installed_restore(namespace: &Path) -> bool {
    match fs::metadata(namespace.join("conversations").join("restore-install.txt")) {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(_) => true,
    }
}

struct AuditReadClock;

impl ExportClock for AuditReadClock {
    fn unix_ms(&self) -> u64 {
        0
    }
}

fn deleted_conversations(namespace: &Path) -> HashSet<String> {
    let path = namespace.join("conversations").join("metadata.sqlite3");
    let Ok(connection) = nessa_data::local::rusqlite::Connection::open_with_flags(
        &path,
        nessa_data::local::rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | nessa_data::local::rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return HashSet::new();
    };
    let Ok(mut statement) = connection.prepare("SELECT conversation_id FROM deletions") else {
        return HashSet::new();
    };
    let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else {
        return HashSet::new();
    };
    rows.flatten().collect()
}

fn finish_deferred(kind: StoreKind, streams: &[DeferredStream]) -> Result<SourceCut, ()> {
    let mut deferred = Vec::with_capacity(streams.len());
    for stream in streams {
        deferred.push(
            DeferredEntry::new(
                kind,
                stream.conversation_id.clone(),
                stream.size,
                Fingerprint::from_digest(stream.digest),
            )
            .map_err(|_| ())?,
        );
    }
    let watermark = nessa_backup::domain::Watermark::new("deferred").map_err(|_| ())?;
    SourceCut::with_deferred(kind, watermark, vec![], vec![], deferred).map_err(|_| ())
}

fn absent(kind: StoreKind) -> Result<SourceCut, ()> {
    SourceCut::absent(kind).map_err(|_| ())
}

fn finish(
    kind: StoreKind,
    watermark: &str,
    records: Vec<CapturedRecord>,
    skipped: Vec<SkippedRecord>,
) -> Result<SourceCut, ()> {
    let watermark = nessa_backup::domain::Watermark::new(watermark).map_err(|_| ())?;
    SourceCut::new(kind, watermark, records, skipped).map_err(|_| ())
}

#[cfg(test)]
mod secret_detection_tests {
    use super::content_is_secret;

    #[test]
    fn detects_tokens_keys_cookies_credentials_passwords_and_verifiers() {
        let secrets = [
            br#"{"access_token":"abc"}"#.as_slice(),
            br#"{"refreshToken":"def"}"#,
            br#"{"apiKey":"xyz"}"#,
            br#"{"client_secret":"s3cr3t"}"#,
            br#"{"password":"hunter2"}"#,
            br#"{"cookie":"session=123"}"#,
            br#"{"credentials":{"a":1}}"#,
            br#"{"verifier":"pkce"}"#,
            br#"{"privateKey":"raw"}"#,
            br#"{"header":"Bearer eyJhbGciOi..."}"#,
            br#"{"ok":true}
{"oauth_token":"leaked"}"#,
            b"-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----\n",
        ];
        for sample in secrets {
            assert!(
                content_is_secret(sample),
                "expected secret for {}",
                String::from_utf8_lossy(sample)
            );
        }
    }

    #[test]
    fn allows_benign_public_fields_including_token_counts_and_public_keys() {
        let public = [
            br#"{"id":"conv-1","publicKey":"ed25519:abc","keyId":"k1"}"#.as_slice(),
            br#"{"inputTokens":120,"outputTokens":45,"totalTokens":165,"maxTokens":4096}"#,
            br#"{"idempotencyKey":"req-99","status":"ok"}"#,
        ];
        for sample in public {
            assert!(
                !content_is_secret(sample),
                "unexpected secret classification for {}",
                String::from_utf8_lossy(sample)
            );
        }
    }

    #[test]
    fn unicode_values_do_not_panic_in_secret_detection() {
        assert!(!content_is_secret("{\"msg\":\"hello 😊\"}".as_bytes()));
        assert!(!content_is_secret("{\"msg\":\"🎉🎉🎉\"}".as_bytes()));
        assert!(content_is_secret("{\"auth\":\"Bearer 🎉token\"}".as_bytes()));
    }
}
