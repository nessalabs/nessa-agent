use super::ShutdownFailure;
use crate::env::EnvironmentError;
use nessa_auth::application::credential_registry::{CredentialRegistryAuditError, LocalStoreError};
use nessa_auth_pairing::application::pairing::PrivateStateError;
#[cfg(test)]
use nessa_conversation::application::ConversationError;
use nessa_data::local::{rusqlite, OpenError};
use nessa_device_pairing::infrastructure::{GatewayIdentityError, PairingRuntimeError};
use std::fmt;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ServeAndShutdown {
    serve: io::Error,
    shutdown: Option<ShutdownFailure>,
}

impl ServeAndShutdown {
    pub fn new(serve: io::Error, shutdown: Option<ShutdownFailure>) -> Self {
        Self { serve, shutdown }
    }

    pub fn serve(&self) -> &io::Error {
        &self.serve
    }

    pub fn shutdown(&self) -> Option<&ShutdownFailure> {
        self.shutdown.as_ref()
    }
}

#[derive(Debug)]
pub enum RunError {
    Environment(EnvironmentError),
    Usage(String),
    Registry(RegistryFailure),
    Dataset(DatasetRefusal),
    Authentication(String),
    RuntimeConfig(String),
    Agent(String),
    Runtime(String),
    Bind { addr: String, source: io::Error },
    Serve(io::Error),
    ServeAndShutdown(Box<ServeAndShutdown>),
    Shutdown(Option<ShutdownFailure>),
    Native(NativeFailure),
    ReceiverJournal(MissingReceiverJournal),
    Restore(String),
    NamespaceInUse(PathBuf),
    ServiceRefused(String),
    HostRefused(String),
}

#[derive(Debug)]
pub struct MissingReceiverJournal {
    path: PathBuf,
}

impl MissingReceiverJournal {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[derive(Debug)]
pub enum NativeFailure {
    Directory(io::Error),
    PrivateState(PrivateStateError),
    Identity(GatewayIdentityError),
    Open(PairingRuntimeError),
    Bind {
        address: SocketAddr,
        source: io::Error,
    },
    Listener(ErrorKind),
}

impl From<nessa_gateway::guest_bridge::infrastructure::GuestKeyFailure> for NativeFailure {
    fn from(error: nessa_gateway::guest_bridge::infrastructure::GuestKeyFailure) -> Self {
        match error {
            nessa_gateway::guest_bridge::infrastructure::GuestKeyFailure::PrivateState(error) => {
                Self::PrivateState(error)
            }
            nessa_gateway::guest_bridge::infrastructure::GuestKeyFailure::Identity(error) => {
                Self::Identity(error)
            }
        }
    }
}

impl fmt::Display for NativeFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directory(error) => {
                write!(formatter, "native pairing directory unusable: {error}")
            }
            Self::PrivateState(error) => {
                write!(formatter, "native pairing private state refused: {error:?}")
            }
            Self::Identity(error) => {
                write!(
                    formatter,
                    "native pairing gateway key unavailable: {error:?}"
                )
            }
            Self::Open(error) => {
                write!(
                    formatter,
                    "native pairing enrollments could not be settled: {error:?}"
                )
            }
            Self::Bind { address, source } => {
                write!(
                    formatter,
                    "native pairing could not bind {address}: {source}"
                )
            }
            Self::Listener(kind) => write!(formatter, "native pairing listener failed: {kind}"),
        }
    }
}

impl RunError {
    pub fn opening(dataset: Dataset, path: &Path, cause: OpenError) -> Self {
        match cause {
            OpenError::Version { .. } | OpenError::Unreadable(_) | OpenError::Damaged(_) => {
                Self::Dataset(DatasetRefusal::new(dataset, path, cause))
            }
            OpenError::Upgrade {
                cause: ref step, ..
            } => match step.sqlite_error_code() {
                Some(
                    rusqlite::ErrorCode::DatabaseBusy
                    | rusqlite::ErrorCode::DatabaseLocked
                    | rusqlite::ErrorCode::DiskFull
                    | rusqlite::ErrorCode::SystemIoFailure
                    | rusqlite::ErrorCode::OutOfMemory
                    | rusqlite::ErrorCode::CannotOpen
                    | rusqlite::ErrorCode::ReadOnly,
                ) => Self::Agent(format!("{dataset} at {}: {cause}", path.display())),
                _ => Self::Dataset(DatasetRefusal::new(dataset, path, cause)),
            },
            OpenError::Directory(_)
            | OpenError::File(_)
            | OpenError::ConfigurationAfterCommit { .. }
            | OpenError::Database(_)
            | OpenError::Refused
            | OpenError::UnversionedSchema => {
                Self::Agent(format!("{dataset} at {}: {cause}", path.display()))
            }
        }
    }

    pub fn dataset_refused(
        dataset: Dataset,
        path: &Path,
        cause: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self::Dataset(DatasetRefusal::new(dataset, path, cause))
    }

    pub fn registry(primary: LocalStoreError, audit: Option<CredentialRegistryAuditError>) -> Self {
        Self::Registry(RegistryFailure::new(primary, audit))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dataset {
    ConversationMetadata,
    AccessGrants,
    ReceiverAccess,
    BrowserSessions,
    BackgroundTasks,
    PermissionRules,
    ThreadReports,
    ProjectNotices,
    ScheduledMessages,
    Channels,
    Sandboxes,
    TeamProfiles,
    ConnectorCredentials,
    Secrets,
    Artifacts,
    CloudCopies,
    LiveDocs,
    PageBuilders,
    MachineKeys,
}

impl fmt::Display for Dataset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ConversationMetadata => "conversation metadata",
            Self::AccessGrants => "access grants",
            Self::ReceiverAccess => "receiver access",
            Self::BrowserSessions => "browser sessions",
            Self::BackgroundTasks => "background tasks",
            Self::PermissionRules => "permission rules",
            Self::ThreadReports => "thread reports",
            Self::ProjectNotices => "project notices",
            Self::ScheduledMessages => "scheduled messages",
            Self::Channels => "channels",
            Self::Sandboxes => "sandboxes",
            Self::TeamProfiles => "team profiles",
            Self::ConnectorCredentials => "connector credentials",
            Self::Secrets => "secrets",
            Self::Artifacts => "artifacts",
            Self::CloudCopies => "cloud copies",
            Self::LiveDocs => "live documents",
            Self::PageBuilders => "apps built together",
            Self::MachineKeys => "machine keys",
        })
    }
}

#[derive(Debug)]
pub struct DatasetRefusal {
    dataset: Dataset,
    path: PathBuf,
    cause: Box<dyn std::error::Error + Send + Sync>,
}

impl DatasetRefusal {
    fn new(
        dataset: Dataset,
        path: &Path,
        cause: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            dataset,
            path: path.to_path_buf(),
            cause: Box::new(cause),
        }
    }

    pub fn dataset(&self) -> Dataset {
        self.dataset
    }
}

impl fmt::Display for DatasetRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at {} cannot be read by this build: {}",
            self.dataset,
            self.path.display(),
            self.cause
        )
    }
}

#[derive(Debug)]
pub struct RegistryFailure {
    primary: LocalStoreError,
    audit: Option<CredentialRegistryAuditError>,
}

impl RegistryFailure {
    pub fn new(primary: LocalStoreError, audit: Option<CredentialRegistryAuditError>) -> Self {
        Self { primary, audit }
    }

    pub fn primary(&self) -> &LocalStoreError {
        &self.primary
    }
}

impl From<LocalStoreError> for RegistryFailure {
    fn from(primary: LocalStoreError) -> Self {
        Self::new(primary, None)
    }
}

impl fmt::Display for RegistryFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.primary)?;
        if let Some(audit) = &self.audit {
            write!(
                formatter,
                "; credential registry refusal audit was not recorded: {audit}"
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for RegistryFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.primary)
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Agent(message) => write!(f, "agent setup failed: {message}"),
            Self::Runtime(message) => write!(f, "prepared runtime unusable: {message}"),
            Self::Usage(message) => write!(f, "{message}"),
            Self::Registry(error) => write!(f, "authentication setup failed: {error}"),
            Self::Dataset(refusal) => write!(f, "stored data refused: {refusal}"),
            Self::Authentication(message) => write!(f, "authentication setup failed: {message}"),
            Self::RuntimeConfig(message) => write!(f, "invalid runtime config: {message}"),
            Self::Environment(error) => write!(f, "invalid configuration: {error}"),
            Self::Bind { addr, source } => match source.kind() {
                ErrorKind::AddrInUse => write!(
                    f,
                    "port already in use at {addr}; stop the other process or set NESSA_PORT"
                ),
                _ => write!(f, "failed to bind {addr}: {source}"),
            },
            Self::Serve(source) => write!(f, "server stopped: {source}"),
            Self::ServeAndShutdown(failure) => match failure.shutdown() {
                Some(error) => write!(
                    f,
                    "server stopped: {}; shutdown did not confirm all cleanup: {error}",
                    failure.serve()
                ),
                None => write!(
                    f,
                    "server stopped: {}; shutdown never reported whether cleanup completed",
                    failure.serve()
                ),
            },
            Self::Shutdown(Some(error)) => {
                write!(f, "shutdown did not confirm all cleanup: {error}")
            }
            Self::Shutdown(None) => {
                write!(f, "shutdown never reported whether cleanup completed")
            }
            Self::Native(failure) => write!(f, "{failure}"),
            Self::ReceiverJournal(missing) => write!(
                f,
                "receiver access journal missing at {}: an enrollment still owes receiver cleanup",
                missing.path.display()
            ),
            Self::Restore(message) => write!(f, "{message}"),
            Self::ServiceRefused(refusal) => write!(f, "nessa service refused: {refusal}"),
            Self::HostRefused(refusal) => write!(f, "nessa host refused: {refusal}"),
            Self::NamespaceInUse(lock) => write!(
                f,
                "namespace_in_use: another gateway or nessa service step holds {}",
                lock.display()
            ),
        }
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Environment(error) => Some(error),
            Self::Registry(error) => Some(error),
            Self::Dataset(refusal) => Some(&*refusal.cause),
            Self::Usage(_)
            | Self::Authentication(_)
            | Self::RuntimeConfig(_)
            | Self::Agent(_)
            | Self::Runtime(_) => None,
            Self::Bind { source, .. } => Some(source),
            Self::Serve(source) => Some(source),
            Self::ServeAndShutdown(failure) => Some(failure.serve()),
            Self::Shutdown(error) => error.as_ref().map(|error| error as _),
            Self::Native(NativeFailure::Directory(source) | NativeFailure::Bind { source, .. }) => {
                Some(source)
            }
            Self::Native(_)
            | Self::ReceiverJournal(_)
            | Self::Restore(_)
            | Self::NamespaceInUse(_)
            | Self::ServiceRefused(_)
            | Self::HostRefused(_) => None,
        }
    }
}

impl From<EnvironmentError> for RunError {
    fn from(value: EnvironmentError) -> Self {
        Self::Environment(value)
    }
}

impl From<io::Error> for RunError {
    fn from(value: io::Error) -> Self {
        Self::Serve(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ShutdownReport;
    use crate::env::{EnvironmentError, HOST};
    #[cfg(unix)]
    use nessa_conversation_stores::infrastructure::LocalConversationStore;

    #[test]
    fn an_unconfirmed_shutdown_says_which_kind_it_was() {
        let mut report = ShutdownReport::default();
        report.observe_conversations(Err(ConversationError::Audit));
        let reported = RunError::Shutdown(report.into_result().err());
        assert!(reported.to_string().contains("did not confirm all cleanup"));
        assert!(std::error::Error::source(&reported).is_some());

        let silent = RunError::Shutdown(None);
        assert!(silent.to_string().contains("never reported"));
        assert!(std::error::Error::source(&silent).is_none());
    }

    #[cfg(unix)]
    fn opening_metadata(prepare: impl FnOnce(&Path)) -> RunError {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("conversations");
        nessa_local_storage::create_directory(&root).unwrap();
        let path = root.join("metadata.sqlite3");
        prepare(&path);
        let before = std::fs::read(&path).ok();
        let Err(cause) = LocalConversationStore::open(&path) else {
            panic!("the store opened");
        };
        assert_eq!(std::fs::read(&path).ok(), before);
        let nessa_conversation_stores::infrastructure::ConversationStoreOpenError::Metadata(cause) =
            cause
        else {
            panic!("expected metadata refusal");
        };
        RunError::opening(Dataset::ConversationMetadata, &path, cause)
    }

    #[cfg(unix)]
    fn assert_refused_for_good(error: &RunError) {
        assert!(
            matches!(error, RunError::Dataset(refusal)
                if refusal.dataset() == Dataset::ConversationMetadata),
            "{error}"
        );
        assert_eq!(super::super::exit_code::reason(error), "datasetRefused");
        assert_eq!(
            super::super::restart::restart(error),
            super::super::restart::Restart::Pointless
        );
        assert!(error.to_string().contains("conversation metadata"));
    }

    #[cfg(unix)]
    #[test]
    fn a_metadata_database_at_another_version_refuses_the_gateway_for_good() {
        for definition in [
            "CREATE TABLE later (id TEXT) STRICT;\nPRAGMA user_version = 99;\n",
            "CREATE TABLE unversioned (id TEXT) STRICT;\n",
        ] {
            let error = opening_metadata(|path| {
                drop(
                    nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew)
                        .unwrap(),
                );
                let connection = nessa_data::local::rusqlite::Connection::open(path).unwrap();
                connection.execute_batch(definition).unwrap();
            });
            assert_refused_for_good(&error);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_not_a_database_refuses_the_gateway_for_good() {
        let error = opening_metadata(|path| {
            let mut file =
                nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew).unwrap();
            std::io::Write::write_all(&mut file, &[7; 4096]).unwrap();
        });
        assert_refused_for_good(&error);
        assert_refused_for_good(&RunError::opening(
            Dataset::ConversationMetadata,
            Path::new("metadata.sqlite3"),
            OpenError::Damaged("*** in database main ***".into()),
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_metadata_directory_that_cannot_be_used_is_still_retried() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("absent").join("metadata.sqlite3");
        let grants = directory.path().join("grants");
        nessa_local_storage::create_directory(&grants).unwrap();
        let Err(cause) =
            LocalConversationStore::open_with_grants(&path, &grants.join("access-grants.sqlite3"))
        else {
            panic!("the store opened");
        };
        let nessa_conversation_stores::infrastructure::ConversationStoreOpenError::Metadata(cause) =
            cause
        else {
            panic!("expected metadata refusal");
        };
        let error = RunError::opening(Dataset::ConversationMetadata, &path, cause);
        assert!(matches!(error, RunError::Agent(_)), "{error}");
        assert_eq!(
            super::super::restart::restart(&error),
            super::super::restart::Restart::Worthwhile
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_access_grant_directory_that_cannot_be_used_is_still_retried_without_metadata_creation() {
        let directory = tempfile::tempdir().unwrap();
        let metadata_root = directory.path().join("metadata");
        nessa_local_storage::create_directory(&metadata_root).unwrap();
        let metadata = metadata_root.join("metadata.sqlite3");
        let grants = directory.path().join("absent/grants.sqlite3");
        let Err(nessa_conversation_stores::infrastructure::ConversationStoreOpenError::Grants {
            path,
            cause,
        }) = LocalConversationStore::open_with_grants(&metadata, &grants)
        else {
            panic!("expected grant directory refusal")
        };
        assert_eq!(path, grants);
        assert!(!metadata.exists());
        let error = RunError::opening(Dataset::AccessGrants, &path, cause);
        assert!(matches!(error, RunError::Agent(_)), "{error}");
        assert_eq!(
            super::super::restart::restart(&error),
            super::super::restart::Restart::Worthwhile
        );
    }

    #[test]
    fn display_environment_error() {
        let error = RunError::Environment(EnvironmentError::Empty { variable: HOST });
        assert!(error.to_string().contains(HOST));
    }
}
