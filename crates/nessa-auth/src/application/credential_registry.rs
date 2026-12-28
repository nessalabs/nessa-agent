use std::{
    fmt, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialRegistryFault {
    MalformedJson {
        line: usize,
        column: usize,
        category: JsonFaultCategory,
    },
    UnsupportedSchema {
        found: u64,
        expected: u32,
    },
    InvalidState(RegistryInvariant),
    TooLarge {
        observed_bytes: u64,
        maximum_bytes: u64,
    },
    UnsafeStorage(CredentialRegistryStorageRole),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryStorageRole {
    Registry,
    Lock,
}

impl CredentialRegistryStorageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Registry => "registry",
            Self::Lock => "lock",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalTransition {
    RegistryFilePreserved,
    RegistryLockPreserved,
}

impl CredentialRegistryRefusalTransition {
    pub fn before(self) -> &'static str {
        match self {
            Self::RegistryFilePreserved => "registry_present_untrusted",
            Self::RegistryLockPreserved => "registry_lock_present_untrusted",
        }
    }

    pub fn after(self) -> &'static str {
        match self {
            Self::RegistryFilePreserved => "registry_open_refused_file_preserved",
            Self::RegistryLockPreserved => "registry_lock_open_refused_file_preserved",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonFaultCategory {
    Io,
    Syntax,
    Data,
    Eof,
}

impl JsonFaultCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Io => "io",
            Self::Syntax => "syntax",
            Self::Data => "data_shape",
            Self::Eof => "unexpected_end",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryInvariant {
    Capacity,
    GatewayIdentity,
    OwnerMembership,
    DuplicateIdentity,
    PrincipalKind,
    MembershipBinding,
    CredentialMetadata,
    CredentialBinding,
    CredentialVerifier,
    CommandReceipt,
    TransitionHistory,
    Groups,
    OrganizationRules,
}

impl RegistryInvariant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Capacity => "capacity",
            Self::GatewayIdentity => "gateway_identity",
            Self::OwnerMembership => "owner_membership",
            Self::DuplicateIdentity => "duplicate_identity",
            Self::PrincipalKind => "principal_kind",
            Self::MembershipBinding => "membership_binding",
            Self::CredentialMetadata => "credential_metadata",
            Self::CredentialBinding => "credential_binding",
            Self::CredentialVerifier => "credential_verifier",
            Self::CommandReceipt => "command_receipt",
            Self::TransitionHistory => "transition_history",
            Self::Groups => "groups",
            Self::OrganizationRules => "organization_rules",
        }
    }
}

impl fmt::Display for CredentialRegistryFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedJson {
                line,
                column,
                category,
            } => write!(
                formatter,
                "JSON {} at line {line}, column {column}",
                category.as_str()
            ),
            Self::UnsupportedSchema { found, expected } => {
                write!(
                    formatter,
                    "schema {found} is unsupported; expected schema {expected}"
                )
            }
            Self::InvalidState(rule) => {
                write!(formatter, "the {} invariant was violated", rule.as_str())
            }
            Self::TooLarge {
                observed_bytes,
                maximum_bytes,
            } => write!(
                formatter,
                "file size {observed_bytes} bytes exceeds the {maximum_bytes}-byte limit"
            ),
            Self::UnsafeStorage(role) => write!(
                formatter,
                "{} file or path is not private, single-linked storage owned by the current OS user",
                role.as_str()
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalCause {
    GatewayStartup,
    AutomaticProvisioning,
    LocalAuthCommand,
}

impl CredentialRegistryRefusalCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GatewayStartup => "gateway_startup",
            Self::AutomaticProvisioning => "automatic_local_provisioning",
            Self::LocalAuthCommand => "local_auth_command",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalInitiator {
    Automatic,
    LocalProcess,
}

impl CredentialRegistryRefusalInitiator {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::LocalProcess => "local_process_unattributed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialRegistryRefusal {
    target: PathBuf,
    fault: CredentialRegistryFault,
    cause: CredentialRegistryRefusalCause,
    initiator: CredentialRegistryRefusalInitiator,
}

impl CredentialRegistryRefusal {
    pub fn new(
        target: PathBuf,
        fault: CredentialRegistryFault,
        cause: CredentialRegistryRefusalCause,
        initiator: CredentialRegistryRefusalInitiator,
    ) -> Self {
        Self {
            target,
            fault,
            cause,
            initiator,
        }
    }

    pub fn target(&self) -> &Path {
        &self.target
    }

    pub fn fault(&self) -> &CredentialRegistryFault {
        &self.fault
    }

    pub fn transition(&self) -> CredentialRegistryRefusalTransition {
        match self.fault {
            CredentialRegistryFault::MalformedJson { .. }
            | CredentialRegistryFault::UnsupportedSchema { .. }
            | CredentialRegistryFault::InvalidState(_)
            | CredentialRegistryFault::TooLarge { .. }
            | CredentialRegistryFault::UnsafeStorage(CredentialRegistryStorageRole::Registry) => {
                CredentialRegistryRefusalTransition::RegistryFilePreserved
            }
            CredentialRegistryFault::UnsafeStorage(CredentialRegistryStorageRole::Lock) => {
                CredentialRegistryRefusalTransition::RegistryLockPreserved
            }
        }
    }

    pub fn cause(&self) -> CredentialRegistryRefusalCause {
        self.cause
    }

    pub fn initiator(&self) -> CredentialRegistryRefusalInitiator {
        self.initiator
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialRegistryAuditError(String);

impl CredentialRegistryAuditError {
    pub fn unavailable(detail: impl Into<String>) -> Self {
        Self(detail.into())
    }
}

impl fmt::Display for CredentialRegistryAuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CredentialRegistryAuditError {}

pub trait CredentialRegistryRefusalAudit: Send + Sync {
    fn record(
        &self,
        refusal: &CredentialRegistryRefusal,
    ) -> Result<(), CredentialRegistryAuditError>;
}

#[derive(Debug)]
pub enum LocalStoreError {
    PersonLinksUnavailable,
    Locked,
    NotInitialized,
    AlreadyInitialized,
    Corrupt,
    InvalidRegistry {
        path: PathBuf,
        fault: CredentialRegistryFault,
    },
    Capacity,
    Conflict,
    Deposed,
    NotFound,
    OriginRecoveryRequired,
    NameRequired,
    Io(io::Error),
}

impl fmt::Display for LocalStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Locked => formatter.write_str("credential registry is locked"),
            Self::NotInitialized => formatter.write_str("credential registry is not initialized"),
            Self::AlreadyInitialized => formatter.write_str("credential registry is initialized"),
            Self::Corrupt => formatter.write_str("credential registry is invalid"),
            Self::InvalidRegistry { path, fault } => {
                let path = path
                    .to_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{path:?}"));
                write!(
                    formatter,
                    "credential registry at {path} was refused: {fault}. The file was left unchanged. "
                )?;
                match fault {
                    CredentialRegistryFault::UnsafeStorage(
                        CredentialRegistryStorageRole::Registry,
                    ) => formatter.write_str(
                        "Preserve the current file and path as evidence. If the registry is verified, restore private current-user ownership, a single regular-file link, and private permissions (0600 for the file and 0700 for its directories on Unix), then retry. Otherwise restore a verified private backup to the same path. ",
                    )?,
                    CredentialRegistryFault::UnsafeStorage(
                        CredentialRegistryStorageRole::Lock,
                    ) => {
                        return formatter.write_str(
                            "Stop every Nessa process using this namespace and preserve the unsafe lock path as evidence. If it is a verified regular lock file, restore private current-user ownership, one link, and private permissions (0600 for the file and 0700 for its directories on Unix), then retry. Otherwise move only the unsafe lock to secure evidence storage and retry; the credential registry is not changed or reinitialized",
                        );
                    }
                    _ => formatter.write_str(
                        "Restore a verified backup to the same path to preserve credential identities and revocations. ",
                    )?,
                }
                formatter.write_str(
                    "As a last resort, move the invalid file to secure evidence storage, then run `nessa auth init --local --owner-token-file <new-absolute-path>`; reinitializing creates new identities, invalidates old tokens, and can orphan access tied to the old organization",
                )
            }
            Self::PersonLinksUnavailable => {
                formatter.write_str("credential commit succeeded; person attribution remains owed")
            }
            Self::Capacity => formatter.write_str("credential registry capacity reached"),
            Self::Deposed => {
                formatter.write_str("a newer leader holds the shared credential registry")
            }
            Self::Conflict => formatter.write_str("credential command conflicts with stored state"),
            Self::NotFound => formatter.write_str("credential was not found"),
            Self::NameRequired => formatter.write_str("a new person needs a display name"),
            Self::OriginRecoveryRequired => formatter
                .write_str("credential origin requires explicit revoke and reissue recovery"),
            Self::Io(error) => write!(formatter, "credential registry I/O failed: {error}"),
        }
    }
}

impl std::error::Error for LocalStoreError {}

impl LocalStoreError {
    pub fn invalid_registry(&self) -> Option<(&Path, &CredentialRegistryFault)> {
        match self {
            Self::InvalidRegistry { path, fault } => Some((path, fault)),
            _ => None,
        }
    }
}

impl From<io::Error> for LocalStoreError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<LocalStoreError> for super::credential_admin::CredentialAdminError {
    fn from(error: LocalStoreError) -> Self {
        match error {
            LocalStoreError::Conflict => Self::Conflict,
            LocalStoreError::Capacity => Self::Capacity,
            LocalStoreError::NotFound => Self::NotFound,
            LocalStoreError::OriginRecoveryRequired => Self::OriginRecoveryRequired,
            LocalStoreError::NameRequired => Self::NameRequired,
            LocalStoreError::PersonLinksUnavailable
            | LocalStoreError::Locked
            | LocalStoreError::Deposed
            | LocalStoreError::NotInitialized
            | LocalStoreError::AlreadyInitialized
            | LocalStoreError::Corrupt
            | LocalStoreError::InvalidRegistry { .. }
            | LocalStoreError::Io(_) => Self::Unavailable,
        }
    }
}
