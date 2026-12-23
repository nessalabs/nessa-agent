//! Fatal process errors — config, bind, and serve failures.
//!
//! Returned from `nessa_server::run` and `nessa_server::composition::CompositionRoot::serve`.
//! [`super::ending`] turns one into how the process ends: a logged sentence, an
//! exit status launchd reads, and — when starting again would not help — a
//! record the desktop host reads instead of that status.
//!
//! Re-exported at `crate::core::RunError`.

use super::ShutdownFailure;
use crate::browser_session::adapters::JournalOpenError;
#[cfg(test)]
use crate::conversation::application::ConversationError;
use crate::env::EnvironmentError;
use nessa_auth::adapters::local::LocalStoreError;
use nessa_auth::application::credential_registry::CredentialRegistryAuditError;
use nessa_auth::application::pairing::PrivateStateError;
use nessa_device_pairing::infrastructure::{GatewayIdentityError, PairingRuntimeError};
use nessa_local_database::{rusqlite, OpenError};
use std::fmt;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// Browser serving failed, and shutdown from the same run did not confirm.
///
/// The browser error and the shutdown evidence are the originals from that
/// run. Neither is rewritten into the other. A confirmed shutdown is
/// [`RunError::Serve`] alone, because there is no shutdown failure to keep.
/// `shutdown` is `None` when cleanup never published a report — the same fact
/// as [`RunError::Shutdown`] with `None`, not a successful stop.
/// [`std::error::Error::source`] on the [`RunError`] that carries this is the
/// browser error; the shutdown evidence stays in `shutdown`.
///
/// The value is boxed where [`RunError`] carries it so the other fatal errors
/// stay small enough to return directly.
#[derive(Debug)]
pub struct ServeAndShutdown {
    serve: io::Error,
    shutdown: Option<ShutdownFailure>,
}

impl ServeAndShutdown {
    /// Both originals from one run. `shutdown` is `None` when cleanup never published.
    pub fn new(serve: io::Error, shutdown: Option<ShutdownFailure>) -> Self {
        Self { serve, shutdown }
    }

    /// The error the browser listener returned.
    pub fn serve(&self) -> &io::Error {
        &self.serve
    }

    /// The shutdown report that did not confirm, or `None` when shutdown
    /// never reported.
    pub fn shutdown(&self) -> Option<&ShutdownFailure> {
        self.shutdown.as_ref()
    }
}

/// Fatal errors that stop the server process.
#[derive(Debug)]
pub enum RunError {
    Environment(EnvironmentError),
    /// The command line itself did not name something this binary can run.
    /// Every command is parsed before it is dispatched, so this is the one
    /// failure any invocation can end in, whatever it was trying to do.
    Usage(String),
    /// The credential registry on disk could not be opened. Kept typed rather
    /// than flattened into `Authentication`, because it is the one setup
    /// failure the desktop host reports in its own words, and it learns which
    /// failure this was from the exit code this variant chooses.
    Registry(RegistryFailure),
    /// A store the gateway cannot serve without holds something this build
    /// cannot read: another version, or a file that is not a database.
    /// Starting again reads the same file
    /// (docs/adr/todo/202-versioned-local-datasets.md).
    Dataset(DatasetRefusal),
    /// Product authentication failed to initialize; contains no credential material.
    Authentication(String),
    /// `config.json` was read and its contents refused (an unknown field, a
    /// malformed native address, an unusable limit). The same file refuses the
    /// same way next time.
    RuntimeConfig(String),
    /// Invalid or unavailable configured agent provider.
    Agent(String),
    /// The prepared runtime this process was handed is missing, unreadable, or
    /// not the one its registration was fingerprinted against. Typed apart from
    /// `Agent` because nothing about starting again changes any of that, and
    /// the host has its own sentence for it.
    Runtime(String),
    Bind {
        addr: String,
        source: io::Error,
    },
    Serve(io::Error),
    /// Browser serving failed, and shutdown from the same run did not confirm.
    /// See [`ServeAndShutdown`].
    ServeAndShutdown(Box<ServeAndShutdown>),
    /// Composed owners did not confirm cleanup on the way down. `Some` is the
    /// shutdown report that did not confirm: every owner's typed outcome, and
    /// the first owner, in cleanup order, whose outcome is still unknown.
    /// The HTTP server itself finished; this is what shutdown could not prove.
    /// `None` means shutdown never reported at all — unknown, which is its own
    /// fact and not the same as a reported failure.
    Shutdown(Option<ShutdownFailure>),
    /// Native device pairing, configured in `config.json`, could not start or
    /// stopped serving (design rows S4, S10, S14 in
    /// `docs/design/auth/device-pairing.md`).
    Native(NativeFailure),
    /// The receiver journal is not on disk, and an enrollment still owes
    /// receiver cleanup. A new empty journal would turn that fence into a
    /// missing receiver, which startup then refuses for good. The file is
    /// left absent (design rows RJ1–RJ2 in `docs/design/auth/device-pairing.md`).
    ReceiverJournal(MissingReceiverJournal),
    /// A backup was pointed at this gateway and is not an accepted authority,
    /// or its restore markers are not ones this process can serve. Nothing
    /// listens.
    Restore(String),
    NamespaceInUse(PathBuf),
    ServiceRefused(String),
    HostRefused(String),
}

/// Where the receiver journal was looked for, and was not.
#[derive(Debug)]
pub struct MissingReceiverJournal {
    path: PathBuf,
}

impl MissingReceiverJournal {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The file that was not there.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Why native pairing stopped this gateway: preparing its private state and
/// key, binding its socket, or its listener failing while serving.
#[derive(Debug)]
pub enum NativeFailure {
    /// The private `native-pairing/` directory could not be created or verified.
    Directory(io::Error),
    /// The private pairing state refused to open, or is held by another process.
    PrivateState(PrivateStateError),
    /// The gateway key could not be restored or first published. A missing key
    /// with enrollment history is refused here rather than regenerated.
    Identity(GatewayIdentityError),
    /// Settling this gateway's unfinished enrollments before serving failed.
    Open(PairingRuntimeError),
    /// The configured native address could not be bound.
    Bind {
        address: SocketAddr,
        source: io::Error,
    },
    /// The listener ended on an accept failure (design row P67).
    Listener(ErrorKind),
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
    /// A gateway-scope store that did not open. What the file holds —
    /// another version, not a database, a damaged page — is a
    /// [`RunError::Dataset`]; anything that can clear — a directory, I/O, a
    /// lock — stays `Agent`, which is retried. Conversations are composed
    /// only on Unix; the receiver journal is also opened for native pairing,
    /// on every OS. It is `receiver-access/receiver-access.sqlite3` under
    /// the namespace, not a file in `conversations/`.
    pub fn opening(dataset: Dataset, path: &Path, cause: OpenError) -> Self {
        match cause {
            OpenError::Version { .. } | OpenError::Unreadable(_) | OpenError::Damaged(_) => {
                Self::Dataset(DatasetRefusal::new(dataset, path, cause))
            }
            // A step the file itself refuses (a table already there, a
            // constraint) refuses it again on every start; one that met a
            // lock, a full disk or an I/O failure was rolled back and can
            // succeed next time.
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
            // Listed, not caught by `_`, so a new way to fail does not
            // compile until someone says whether it can clear.
            OpenError::Directory(_)
            | OpenError::File(_)
            | OpenError::ConfigurationAfterCommit { .. }
            | OpenError::Database(_)
            | OpenError::UnversionedSchema => {
                Self::Agent(format!("{dataset} at {}: {cause}", path.display()))
            }
        }
    }

    /// The browser-session journal that did not open. A journal replay
    /// refuses, or one that cannot record its startup sweep, is a
    /// [`RunError::Dataset`]; one that could not be opened,
    /// locked or synced stays `Authentication`, which is retried.
    pub fn opening_browser_sessions(path: &Path, cause: JournalOpenError) -> Self {
        match cause {
            JournalOpenError::Open(error) => Self::opening(Dataset::BrowserSessions, path, error),
            JournalOpenError::Unreadable { .. } | JournalOpenError::SweepRefused { .. } => {
                Self::Dataset(DatasetRefusal::new(Dataset::BrowserSessions, path, cause))
            }
            JournalOpenError::Deposed | JournalOpenError::Unavailable => {
                Self::Authentication(cause.to_string())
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

/// The stores whose refusal refuses the gateway, named for the sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dataset {
    ConversationMetadata,
    AccessGrants,
    ReceiverAccess,
    BrowserSessions,
    PermissionRules,
    ThreadReports,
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
            Self::PermissionRules => "permission rules",
            Self::ThreadReports => "thread reports",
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

/// Which store refused, where it is, and what the opener found.
#[derive(Debug)]
pub struct DatasetRefusal {
    dataset: Dataset,
    path: PathBuf,
    /// The opener's own error, for the sentence and the log; nothing
    /// branches on it.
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

/// A failed registry open and the independent result of auditing its refusal.
///
/// The store failure remains primary. Audit delivery can fail beside it but
/// never replaces what was refused or changes ending policy.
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
            // Said as it is. A usage message already names what was wrong with
            // the command, and the help text is one of the things it can be, so
            // there is no failing subsystem to announce in front of it.
            Self::Usage(message) => write!(f, "{message}"),
            // Same sentence a flattened registry error used to produce: this
            // is still what authentication setup failed on.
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
        // The typed failure is the source, so a caller can match on it.
        assert!(std::error::Error::source(&reported).is_some());

        let silent = RunError::Shutdown(None);
        assert!(silent.to_string().contains("never reported"));
        // Nothing was reported, so there is nothing to be the source.
        assert!(std::error::Error::source(&silent).is_none());
    }

    #[cfg(unix)]
    /// Opens `metadata.sqlite3` in a private directory, after `prepare` has
    /// left something there, and says what composition would end with.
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
        // Refused, and never rewritten: the file is whatever it was.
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
    /// Row G3 of ADR 202: a newer build's file, and a file with tables and
    /// no version, are both another version.
    #[test]
    fn a_metadata_database_at_another_version_refuses_the_gateway_for_good() {
        for definition in [
            "CREATE TABLE later (id TEXT) STRICT;\nPRAGMA user_version = 99;\n",
            "CREATE TABLE unversioned (id TEXT) STRICT;\n",
        ] {
            let error = opening_metadata(|path| {
                // Private first, as the opener would make it, so that it is
                // the version and not the privacy check that refuses it.
                drop(
                    nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew)
                        .unwrap(),
                );
                let connection = nessa_local_database::rusqlite::Connection::open(path).unwrap();
                connection.execute_batch(definition).unwrap();
            });
            assert_refused_for_good(&error);
        }
    }

    #[cfg(unix)]
    /// Row G4 of ADR 202.
    #[test]
    fn a_file_that_is_not_a_database_refuses_the_gateway_for_good() {
        let error = opening_metadata(|path| {
            let mut file =
                nessa_local_storage::open(path, nessa_local_storage::OpenMode::CreateNew).unwrap();
            std::io::Write::write_all(&mut file, &[7; 4096]).unwrap();
        });
        assert_refused_for_good(&error);
        // A current file with a damaged page is the same verdict; the opener's
        // own test builds one (`a_current_file_with_a_damaged_page_is_refused_and_left_as_it_was`).
        assert_refused_for_good(&RunError::opening(
            Dataset::ConversationMetadata,
            Path::new("metadata.sqlite3"),
            OpenError::Damaged("*** in database main ***".into()),
        ));
    }

    #[cfg(unix)]
    /// Row G5 of ADR 202: a directory that is missing, or not private, can
    /// be put right, so it stays a failure launchd retries.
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

    /// Rows G3/G4 of ADR 202 for the browser-session journal: what replay
    /// refuses is the same file next time.
    #[test]
    fn a_browser_session_journal_replay_refuses_stops_the_gateway_for_good() {
        let directory = crate::browser_session::adapters::journal_fixture::private_directory();
        let path = directory.path().join("browser-sessions.sqlite3");
        crate::browser_session::adapters::journal_fixture::write_journal(&path, "not a record\n")
            .unwrap();
        let journal = crate::browser_session::adapters::journal_fixture::journal(&path);
        let Err(cause) = crate::browser_session::adapters::PersistentSessions::open(journal, 100)
        else {
            panic!("the journal opened");
        };
        let error = RunError::opening_browser_sessions(&path, cause);
        assert!(
            matches!(&error, RunError::Dataset(refusal)
                if refusal.dataset() == Dataset::BrowserSessions),
            "{error}"
        );
        assert_eq!(super::super::exit_code::reason(&error), "datasetRefused");
        assert_eq!(
            super::super::restart::restart(&error),
            super::super::restart::Restart::Pointless
        );
        assert!(error.to_string().contains("line 1"), "{error}");
        assert_eq!(
            crate::browser_session::adapters::journal_fixture::journal_text(&path).unwrap(),
            "not a record\n"
        );
    }

    #[test]
    fn a_browser_session_journal_held_by_a_newer_leader_is_still_retried() {
        let directory = crate::browser_session::adapters::journal_fixture::private_directory();
        let path = directory.path().join("browser-sessions.sqlite3");
        drop(crate::browser_session::adapters::journal_fixture::journal(
            &path,
        ));
        let at = |epoch| crate::browser_session::adapters::journal_fixture::opened_at(&path, epoch);
        let _newer = at(2).unwrap();
        let Err(cause) = at(1) else {
            panic!("an older leader raised the fence");
        };
        let error = RunError::opening_browser_sessions(&path, cause);
        assert!(matches!(error, RunError::Authentication(_)), "{error}");
        assert_eq!(
            super::super::restart::restart(&error),
            super::super::restart::Restart::Worthwhile
        );
    }

    #[test]
    fn a_browser_session_journal_at_another_schema_version_stops_the_gateway_for_good() {
        let cause = crate::browser_session::adapters::journal_fixture::schema_mismatch();
        let error = RunError::opening_browser_sessions(Path::new("browser-sessions"), cause);
        assert!(matches!(&error, RunError::Dataset(_)), "{error}");
        assert_eq!(
            super::super::restart::restart(&error),
            super::super::restart::Restart::Pointless
        );
    }

    #[test]
    fn display_environment_error() {
        let error = RunError::Environment(EnvironmentError::Empty { variable: HOST });
        assert!(error.to_string().contains(HOST));
    }
}
