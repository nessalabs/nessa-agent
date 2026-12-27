//! Credential-registry refusal evidence and its durable audit boundary.
//!
//! Opening the registry is an infrastructure effect. When its stored
//! representation is unsafe to trust, the application records that refusal
//! without changing the file. The caller supplies why the read happened and
//! who is known to have initiated it; the storage adapter supplies record
//! identity and observation time.

use std::{
    fmt, io,
    path::{Path, PathBuf},
};

/// A safe diagnostic for registry bytes that this build refuses to trust.
///
/// Variants carry structural locations and limits only. They never retain a
/// rejected credential value or a serde diagnostic that could echo one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CredentialRegistryFault {
    /// JSON could not be decoded. Line and column locate the syntax without
    /// copying any rejected value into logs or audit storage.
    MalformedJson {
        /// One-based line reported by the JSON decoder.
        line: usize,
        /// One-based column reported by the JSON decoder.
        column: usize,
        /// Safe decoder category.
        category: JsonFaultCategory,
    },
    /// The file belongs to a registry schema this build does not read.
    UnsupportedSchema {
        /// Schema found in the file.
        found: u64,
        /// Only schema accepted by this build.
        expected: u32,
    },
    /// The representation decoded but violated a named registry invariant.
    InvalidState(RegistryInvariant),
    /// The file exceeded the configured read bound.
    TooLarge {
        /// Observed size when it was available without reading past the bound.
        observed_bytes: u64,
        /// Configured maximum registry size.
        maximum_bytes: u64,
    },
    /// An authoritative registry file failed the private-storage boundary.
    UnsafeStorage(CredentialRegistryStorageRole),
}

/// The authority-bearing file that failed private-storage validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryStorageRole {
    /// The credential state and lifecycle evidence file.
    Registry,
    /// The sibling lifetime lock that establishes one registry owner.
    Lock,
}

impl CredentialRegistryStorageRole {
    /// Return the stable audit representation of the file's authority role.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Registry => "registry",
            Self::Lock => "lock",
        }
    }
}

/// The state transition a refusal audit can truthfully claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalTransition {
    /// The registry was observed but refused and preserved.
    RegistryFilePreserved,
    /// The registry lock was observed but refused and preserved before registry state was read.
    RegistryLockPreserved,
}

impl CredentialRegistryRefusalTransition {
    /// Return the stable audit representation of the state before refusal.
    pub fn before(self) -> &'static str {
        match self {
            Self::RegistryFilePreserved => "registry_present_untrusted",
            Self::RegistryLockPreserved => "registry_lock_present_untrusted",
        }
    }

    /// Return the stable audit representation of the state after refusal.
    pub fn after(self) -> &'static str {
        match self {
            Self::RegistryFilePreserved => "registry_open_refused_file_preserved",
            Self::RegistryLockPreserved => "registry_lock_open_refused_file_preserved",
        }
    }
}

/// Safe categories from `serde_json`; no rejected value is retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonFaultCategory {
    Io,
    Syntax,
    Data,
    Eof,
}

impl JsonFaultCategory {
    /// Return the stable, secret-free audit representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Io => "io",
            Self::Syntax => "syntax",
            Self::Data => "data_shape",
            Self::Eof => "unexpected_end",
        }
    }
}

/// The invariant family rejected by the registry's one validator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryInvariant {
    Capacity,
    GatewayIdentity,
    OwnerMembership,
    DuplicateIdentity,
    /// A principal's id and kind disagree: the gateway id prefix is held by a
    /// principal of another kind, or a gateway lacks it.
    PrincipalKind,
    MembershipBinding,
    CredentialMetadata,
    CredentialBinding,
    CredentialVerifier,
    CommandReceipt,
    TransitionHistory,
    /// An organization's groups break a group rule.
    Groups,
    OrganizationRules,
}

impl RegistryInvariant {
    /// Return the stable audit name of the rejected invariant family.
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

/// Why the process attempted to open the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalCause {
    GatewayStartup,
    AutomaticProvisioning,
    LocalAuthCommand,
}

impl CredentialRegistryRefusalCause {
    /// Return the stable audit representation of the opening lifecycle.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GatewayStartup => "gateway_startup",
            Self::AutomaticProvisioning => "automatic_local_provisioning",
            Self::LocalAuthCommand => "local_auth_command",
        }
    }
}

/// What is honestly known about who initiated the registry read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialRegistryRefusalInitiator {
    /// The gateway or desktop provisioning lifecycle performed the read.
    Automatic,
    /// A local command process performed the read. No human identity is
    /// invented because this boundary has no verified OS principal.
    LocalProcess,
}

impl CredentialRegistryRefusalInitiator {
    /// Return the stable audit representation of the known initiator.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::LocalProcess => "local_process_unattributed",
        }
    }
}

/// Immutable evidence that a registry authority file was refused and left untouched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialRegistryRefusal {
    target: PathBuf,
    fault: CredentialRegistryFault,
    cause: CredentialRegistryRefusalCause,
    initiator: CredentialRegistryRefusalInitiator,
}

impl CredentialRegistryRefusal {
    /// Build refusal evidence from the exact target, safe fault, cause, and
    /// honestly known initiator supplied at the application boundary.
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

    /// Return the registry or lock path that was refused and preserved.
    pub fn target(&self) -> &Path {
        &self.target
    }

    /// Return the safe structural fault reported by the storage adapter.
    pub fn fault(&self) -> &CredentialRegistryFault {
        &self.fault
    }

    /// Return the preserved state transition supported by this fault.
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

    /// Return why this process attempted to open the registry.
    pub fn cause(&self) -> CredentialRegistryRefusalCause {
        self.cause
    }

    /// Return the verified level of initiator attribution.
    pub fn initiator(&self) -> CredentialRegistryRefusalInitiator {
        self.initiator
    }
}

/// Failure to commit refusal evidence. It contains no registry bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialRegistryAuditError(String);

impl CredentialRegistryAuditError {
    /// Report that the sink could not durably commit refusal evidence.
    ///
    /// The detail must describe only the audit sink failure and must not copy
    /// registry contents.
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

/// Durable sink for a refusal before the caller reports startup failure.
pub trait CredentialRegistryRefusalAudit: Send + Sync {
    /// Durably record one refusal before returning success.
    ///
    /// An error means audit durability was not established. The caller keeps
    /// the original registry fault as the primary failure in either case.
    fn record(
        &self,
        refusal: &CredentialRegistryRefusal,
    ) -> Result<(), CredentialRegistryAuditError>;
}

#[derive(Debug)]
pub enum LocalStoreError {
    /// The credential commit succeeded but its attribution effect remains owed.
    PersonLinksUnavailable,
    Locked,
    NotInitialized,
    AlreadyInitialized,
    Corrupt,
    /// Existing registry bytes were refused at open and left unchanged.
    InvalidRegistry {
        /// Absolute registry path that was read.
        path: PathBuf,
        /// Safe structural reason the bytes were refused.
        fault: CredentialRegistryFault,
    },
    Capacity,
    Conflict,
    Deposed,
    NotFound,
    /// A matching webhook receipt retains an older ambiguous issuance origin.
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
    /// Return the refused target and safe fault for application audit.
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
