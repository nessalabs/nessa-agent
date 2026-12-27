//! Durable local credential registry and credential proof verification.
//!
//! The registry stores only SHA-256 verifiers for 256-bit random secrets. SHA-256
//! is appropriate here because secrets are uniformly random, not user passwords;
//! verification uses a constant-time comparison. The registry lock is held for
//! this store's lifetime and every mutation is persisted before publication.
//!
//! Every lifecycle change is committed together with its evidence: the registry
//! file carries an append-only `transitions` list produced by the domain and
//! checked by the same validator on write and on reopen. A failed write is a
//! failed commit, so there is no "committed but unaudited" state to reconcile.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use fs2::FileExt;
use nessa_auth::{
    application::{
        credential_admin::{
            AuthRevisionSource, CredentialAdmin, CredentialAdminError, CredentialIssuePurpose,
            CredentialListing, CredentialTransitionReader, IssueCredentialOutcome,
            IssueCredentialRequest, ListCredentialsRequest, ListTransitionsRequest,
            RevokeCredentialOutcome, RevokeCredentialRequest,
        },
        credential_registry::{
            CredentialRegistryFault, CredentialRegistryStorageRole, JsonFaultCategory,
            LocalStoreError, RegistryInvariant,
        },
        dto::{
            CredentialGrantDto, CredentialMetadataDto, CredentialTransitionDto, InitiatorDto,
            IssuanceCauseDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
            TransitionCauseDto,
        },
        ports::{
            AccessAdmission, AccessError, AccessHold, AccessReader, AccessSnapshot,
            CredentialEvidence, CredentialVerifier, Decision, GrantPolicyEvaluator, IssuePath,
            PortFuture, VerifiedCredential,
        },
        revocation::CredentialRevocation,
    },
    domain::{
        org_statement::ORG_SUBJECT_PREFIX,
        pairing::{validate_pairing_collection, InvitationId, PairingError, PEER_PRINCIPAL_PREFIX},
        AudienceId, Credential, CredentialId, CredentialTransition, DomainError, Grant, Initiator,
        IssuanceCause, Membership, MembershipRole, OrganizationId, Principal, PrincipalId,
        PrincipalKind, Resource, ResourceId, Supersession, TransitionCause,
    },
};
use nessa_deployment::{
    application::{Applied, RegistryError, RegistryScope, RegistryStore, Revision},
    Epoch,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::File,
    io::{self, Read, Write},
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, MutexGuard, RwLock,
    },
};
use subtle::ConstantTimeEq;
use tokio::sync::{OwnedRwLockWriteGuard, RwLock as AdmissionRwLock};

mod app_credentials;
mod external;
mod groups;
mod offers;
mod org_rules;
mod people;
mod windows;
use windows::{
    catalogue_membership, check_window, owner_credential_ids, window_credential_ids, WindowCommit,
};
#[cfg(test)]
use windows::{RESERVED_ROOM, WINDOW_LIMIT};
mod pairing;
pub use app_credentials::AppStore;
use app_credentials::{
    approved_app_binding, check_app_registration, AppIssueCommit, AppProof, StoredAppScope,
};
pub use groups::GroupStore;
pub use org_rules::OrganizationStore;
use pairing::StoredPairing;
pub use pairing::{DeviceCredentialVerifier, DeviceStore, GrantorPeer};
pub use people::PeopleStore;

const ISSUES_CREDENTIALS: &str = "organization.manage";

/// Schema 3 added groups. A schema 2 file is given its root groups when it is
/// opened, since identity and revocations must survive; earlier files are not
/// read.
const SCHEMA_VERSION: u32 = 3;
const GROUPLESS_SCHEMA_VERSION: u32 = 2;
const TOKEN_PREFIX: &str = "nessa_v1";
/// Per-store resource bounds, injected by composition.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct LocalStoreConfig {
    pub max_registry_bytes: u64,
    pub max_credentials: usize,
    pub max_receipts: usize,
}
impl Default for LocalStoreConfig {
    fn default() -> Self {
        Self {
            max_registry_bytes: 8 * 1024 * 1024,
            max_credentials: 1_000,
            max_receipts: 2_000,
        }
    }
}
impl LocalStoreConfig {
    fn validate_pairing_count(&self, count: usize) -> Result<(), PairingError> {
        if count > self.max_receipts {
            Err(PairingError::Capacity)
        } else {
            Ok(())
        }
    }

    pub fn validate(&self) -> Result<(), LocalStoreError> {
        if self.max_registry_bytes == 0
            || self.max_registry_bytes >= usize::MAX as u64
            || self.max_credentials == 0
            || self.max_receipts == 0
        {
            return Err(LocalStoreError::Capacity);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct BootstrapRequest {
    pub gateway_id: String,
    pub organization: OrganizationInputDto,
    pub principal: PrincipalInputDto,
    pub membership: MembershipInputDto,
    pub credential_id: String,
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub grants: Vec<CredentialGrantDto>,
}

pub struct BootstrapOutcome {
    /// The issuance and any supersessions committed with it.
    pub transitions: Vec<CredentialTransitionDto>,
    pub metadata: CredentialMetadataDto,
    pub evidence: CredentialEvidence,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostedBootstrapRequest {
    pub gateway_id: String,
    pub organization: OrganizationInputDto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalIdentity {
    pub gateway_id: String,
    pub organization_ids: Vec<String>,
    pub revision: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StoredCredential {
    metadata: CredentialMetadataDto,
    verifier: StoredProof,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum StoredProof {
    Bearer(String),
    App(AppProof),
    Device(DeviceProofBinding),
    External(external::ExternalProof),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum DeviceProofBinding {
    DevicePairing {
        invitation: [u8; 16],
        generation: u64,
    },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct IssueReceipt {
    issuer_principal_id: String,
    request_id: String,
    fingerprint: String,
    credential_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct RevokeReceipt {
    issuer_principal_id: String,
    request_id: String,
    credential_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Registry {
    schema_version: u32,
    gateway_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner_membership_id: Option<String>,
    revision: u64,
    organizations: Vec<OrganizationInputDto>,
    principals: Vec<PrincipalInputDto>,
    memberships: Vec<MembershipInputDto>,
    credentials: Vec<StoredCredential>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pairings: Vec<StoredPairing>,
    issue_receipts: Vec<IssueReceipt>,
    revoke_receipts: Vec<RevokeReceipt>,
    /// Append-only lifecycle evidence, committed with the state it describes.
    transitions: Vec<CredentialTransitionDto>,
    /// Every organization's groups, deleted ones included, so no id is reused.
    #[serde(default)]
    groups: Vec<groups::StoredGroup>,
    #[serde(default)]
    group_members: Vec<groups::StoredGroupMember>,
    /// The newest group changes, oldest first.
    #[serde(default)]
    group_transitions: Vec<groups::StoredGroupTransition>,
    /// Hosted people and the directory feed's position (hosted gateways).
    #[serde(default, skip_serializing_if = "external::ExternalState::is_empty")]
    external: external::ExternalState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gateway_registrations: Vec<offers::StoredRegistration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    share_offers: Vec<offers::StoredOffer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    offer_transitions: Vec<offers::StoredOfferTransition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    withdrawn_offers: Vec<offers::StoredWithdrawn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    guest_admissions: Vec<offers::StoredGuestAdmission>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    person_renames: Vec<people::StoredPersonRename>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    org_rules: Vec<org_rules::StoredOrgRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    org_rule_transitions: Vec<org_rules::StoredRuleTransition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    enterprise_leave_requests: Vec<org_rules::StoredLeaveRequest>,
}

/// One-process owner of a local registry. Opening never bootstraps credentials.
/// The registry's lifetime lock, given up explicitly.
///
/// An `flock` belongs to the open file description, not to the descriptor. A
/// subprocess forked while this one is open keeps a duplicate of that
/// description until it execs — `O_CLOEXEC` closes the descriptor there, not
/// at the fork — so closing ours alone would leave the registry locked by a
/// child that has no interest in it. Since this lock is what refuses a second
/// gateway for a stage, leaving it held by an exec'ing child refuses one that
/// should have been allowed to start.
struct RegistryLock(Option<File>);
impl Drop for RegistryLock {
    fn drop(&mut self) {
        // Nothing here can be reported: the store is going away. A failed
        // unlock still closes, which releases it once no forked child holds
        // the description either.
        if let Some(file) = &self.0 {
            let _ = file.unlock();
        }
    }
}

struct SharedRegistry {
    store: Arc<dyn RegistryStore>,
    epoch: Epoch,
    scope: RegistryScope,
    revision: Mutex<Option<Revision>>,
}

pub const CREDENTIAL_REGISTRY_SCOPE: &str = "credentials";
/// The id prefix only offline surface provisioning mints, for the principal
/// and the membership alike. A surface is the owner's own window, so this
/// prefix is the registry's binding from a membership to the owner.
pub(crate) const SURFACE_PREFIX: &str = "surface:";
/// The principal the desktop window signs in as: the owner's own surface.
pub(crate) const PANEL_PRINCIPAL: &str = "surface:nessa-panel";

enum IssueAdmission<'a> {
    Plain,
    App(AppIssueCommit<'a>),
    Window(WindowCommit<'a>),
}

pub struct RegistryFile {
    pub(super) config: LocalStoreConfig,
    /// Which grants a credential may carry (`GrantPolicyEvaluator`), asked on
    /// every issue and every read or write of the registry.
    pub(super) grants: Arc<dyn GrantPolicyEvaluator>,
    root: PathBuf,
    path: PathBuf,
    _lock: Arc<RegistryLock>,
    shared: Option<SharedRegistry>,
    registry: Mutex<Option<Registry>>,
    admission: Arc<AdmissionRwLock<()>>,
    published: RwLock<Option<Registry>>,
    subscribers: Mutex<Vec<mpsc::Sender<u64>>>,
    healthy: AtomicBool,
    person_links: RwLock<Option<Arc<dyn nessa_auth::application::pairing::PairingPersonLinks>>>,
    person_standings: RwLock<Option<Arc<dyn nessa_auth::application::ports::PersonStandings>>>,
    pub(super) stage_gates: Mutex<
        HashMap<nessa_auth::domain::pairing::InvitationId, Arc<nessa_auth::for_stores::StageGate>>,
    >,
    #[cfg(test)]
    pub(super) fail_directory_sync: AtomicBool,
    #[cfg(test)]
    pub(super) fail_next_directory_sync: AtomicBool,
    #[cfg(test)]
    pub(super) fail_before_replace: AtomicBool,
}

pub struct SignInStore {
    pub(super) file: Arc<RegistryFile>,
}

const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const WRITE_POLL: std::time::Duration = std::time::Duration::from_millis(1);

struct RegistrySlot<'a> {
    // Release the effect fence before handing the canonical mutex to the next
    // writer. Otherwise it can spuriously observe this completed writer.
    _fence: OwnedRwLockWriteGuard<()>,
    guard: MutexGuard<'a, Option<Registry>>,
}

impl Deref for RegistrySlot<'_> {
    type Target = Option<Registry>;
    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}

impl DerefMut for RegistrySlot<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}

struct PublishedAccessReader<'a>(&'a RegistryFile);

impl AccessReader for PublishedAccessReader<'_> {
    fn read<'a>(&'a self, id: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move { self.0.read_access_snapshot(id) })
    }
}

impl AccessAdmission for SignInStore {
    fn hold<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessHold> {
        Box::pin(async move {
            let fence = self.file.read_fence().await;
            let snapshot = self.read(credential).await?;
            Ok(AccessHold::held(snapshot, fence))
        })
    }
}

impl nessa_auth::application::ports::RegistryFence for SignInStore {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(async move {
            let fence = self.file.read_fence().await;
            Ok(Box::new(fence) as Box<dyn Send>)
        })
    }
}

impl RegistryFile {
    /// Open `path` beneath the already-private trusted `root` and acquire its
    /// sibling lifetime lock. A missing registry is represented as uninitialized.
    /// `grants` decides which grants a credential may carry; composition
    /// supplies the Cedar adapter.
    pub fn open(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        grants: Arc<dyn GrantPolicyEvaluator>,
    ) -> Result<Self, LocalStoreError> {
        Self::open_with_config(root, path, LocalStoreConfig::default(), grants)
    }

    pub fn open_with_config(
        root: impl AsRef<Path>,
        path: impl AsRef<Path>,
        config: LocalStoreConfig,
        grants: Arc<dyn GrantPolicyEvaluator>,
    ) -> Result<Self, LocalStoreError> {
        config.validate()?;
        let root = root.as_ref().to_path_buf();
        let path = path.as_ref().to_path_buf();
        let parent = path.parent().ok_or(LocalStoreError::Corrupt)?;
        set_private_directory(&root)?;
        if !parent.as_os_str().is_empty() {
            create_private_directory(&root, parent)?;
        }
        let lock_path = path.with_extension("lock");
        let lock =
            authoritative_open(&root, &lock_path, true, CredentialRegistryStorageRole::Lock)?;
        lock.try_lock_exclusive().map_err(|error| {
            // Windows reports ERROR_LOCK_VIOLATION rather than WouldBlock.
            // Match the adapter's native contention code without hiding other I/O errors.
            if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() {
                LocalStoreError::Locked
            } else {
                LocalStoreError::Io(error)
            }
        })?;
        let registry = match authoritative_open(
            &root,
            &path,
            false,
            CredentialRegistryStorageRole::Registry,
        ) {
            Ok(file) => {
                let metadata = file.metadata()?;
                if metadata.len() > config.max_registry_bytes {
                    return Err(invalid_registry(
                        &root,
                        &path,
                        CredentialRegistryFault::TooLarge {
                            observed_bytes: metadata.len(),
                            maximum_bytes: config.max_registry_bytes,
                        },
                    ));
                }
                let mut bytes = Vec::new();
                file.take(config.max_registry_bytes + 1)
                    .read_to_end(&mut bytes)?;
                if bytes.len() as u64 > config.max_registry_bytes {
                    return Err(invalid_registry(
                        &root,
                        &path,
                        CredentialRegistryFault::TooLarge {
                            observed_bytes: bytes.len() as u64,
                            maximum_bytes: config.max_registry_bytes,
                        },
                    ));
                }
                Some(decode_registry(
                    &bytes,
                    &config,
                    grants.as_ref(),
                    &root,
                    &path,
                )?)
            }
            Err(LocalStoreError::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        Self::assemble(
            config,
            grants,
            root,
            path,
            RegistryLock(Some(lock)),
            None,
            registry,
        )
    }

    pub fn open_shared(
        root: impl AsRef<Path>,
        store: Arc<dyn RegistryStore>,
        epoch: Epoch,
        config: LocalStoreConfig,
        grants: Arc<dyn GrantPolicyEvaluator>,
    ) -> Result<Self, LocalStoreError> {
        config.validate()?;
        let root = root.as_ref().to_path_buf();
        set_private_directory(&root)?;
        let scope = RegistryScope::new(CREDENTIAL_REGISTRY_SCOPE);
        store.raise(epoch).map_err(shared_error)?;
        let stored = store.load(&scope).map_err(shared_error)?;
        let path = PathBuf::from(format!("shared:{CREDENTIAL_REGISTRY_SCOPE}"));
        let (registry, revision) = match stored {
            Some(document) => {
                if document.body.len() as u64 > config.max_registry_bytes {
                    return Err(invalid_registry(
                        &root,
                        &path,
                        CredentialRegistryFault::TooLarge {
                            observed_bytes: document.body.len() as u64,
                            maximum_bytes: config.max_registry_bytes,
                        },
                    ));
                }
                let decoded =
                    decode_registry(&document.body, &config, grants.as_ref(), &root, &path)?;
                (Some(decoded), Some(document.revision))
            }
            None => (None, None),
        };
        Self::assemble(
            config,
            grants,
            root,
            path,
            RegistryLock(None),
            Some(SharedRegistry {
                store,
                epoch,
                scope,
                revision: Mutex::new(revision),
            }),
            registry,
        )
    }

    fn assemble(
        config: LocalStoreConfig,
        grants: Arc<dyn GrantPolicyEvaluator>,
        root: PathBuf,
        path: PathBuf,
        lock: RegistryLock,
        shared: Option<SharedRegistry>,
        registry: Option<(Registry, bool)>,
    ) -> Result<Self, LocalStoreError> {
        let (registry, converted) = registry.map_or((None, false), |(registry, converted)| {
            (Some(registry), converted)
        });
        let file = Self {
            config,
            grants,
            root,
            path,
            _lock: Arc::new(lock),
            shared,
            registry: Mutex::new(registry.clone()),
            admission: Arc::new(AdmissionRwLock::new(())),
            published: RwLock::new(registry),
            subscribers: Mutex::new(Vec::new()),
            healthy: AtomicBool::new(true),
            person_links: RwLock::new(None),
            person_standings: RwLock::new(None),
            stage_gates: Mutex::new(HashMap::new()),
            #[cfg(test)]
            fail_directory_sync: AtomicBool::new(false),
            #[cfg(test)]
            fail_next_directory_sync: AtomicBool::new(false),
            #[cfg(test)]
            fail_before_replace: AtomicBool::new(false),
        };
        if converted {
            if let Some(registry) = file
                .registry
                .lock()
                .map_err(|_| LocalStoreError::Corrupt)?
                .as_ref()
            {
                file.persist(registry)?;
            }
        }
        Ok(file)
    }

    pub fn is_initialized(&self) -> bool {
        self.registry.lock().map(|r| r.is_some()).unwrap_or(false)
    }

    pub fn set_person_standings(
        &self,
        standings: Arc<dyn nessa_auth::application::ports::PersonStandings>,
    ) {
        if let Ok(mut guard) = self.person_standings.write() {
            *guard = Some(standings);
        }
    }

    pub(crate) fn current_standings(
        &self,
    ) -> Option<Arc<dyn nessa_auth::application::ports::PersonStandings>> {
        self.person_standings
            .read()
            .ok()
            .and_then(|guard| guard.clone())
    }

    async fn read_fence(&self) -> (tokio::sync::OwnedRwLockReadGuard<()>, Arc<RegistryLock>) {
        let fence = Arc::clone(&self.admission).read_owned().await;
        (fence, Arc::clone(&self._lock))
    }

    fn access_reader(&self) -> PublishedAccessReader<'_> {
        PublishedAccessReader(self)
    }

    fn read_access_snapshot(&self, id: &CredentialId) -> Result<AccessSnapshot, AccessError> {
        let standings = self.current_standings();
        self.with_published_registry(|registry| {
            let stored = registry
                .credentials
                .iter()
                .find(|entry| entry.metadata.id == id.as_str())
                .ok_or(AccessError::InvalidCredential)?;
            access_snapshot(registry, stored, standings.as_deref())
        })
    }

    fn subscribe_revisions(&self) -> Result<mpsc::Receiver<u64>, AccessError> {
        let (sender, receiver) = mpsc::channel();
        self.subscribers
            .lock()
            .map_err(|_| AccessError::Unavailable)?
            .push(sender);
        Ok(receiver)
    }
}

impl SignInStore {
    pub fn new(file: Arc<RegistryFile>) -> Self {
        Self { file }
    }

    #[cfg(test)]
    pub(super) fn file(&self) -> &Arc<RegistryFile> {
        &self.file
    }

    pub fn is_initialized(&self) -> bool {
        self.file.is_initialized()
    }

    /// Whether `issuer` already revoked a credential under `request_id`: a
    /// retried revoke command answers from this once nothing is left live.
    pub fn revoked_under(
        &self,
        issuer: &PrincipalId,
        request_id: &str,
    ) -> Result<bool, AccessError> {
        self.with_published_registry(|registry| {
            Ok(registry.revoke_receipts.iter().any(|receipt| {
                receipt.issuer_principal_id == issuer.as_str() && receipt.request_id == request_id
            }))
        })
    }

    pub fn gateway_id(&self) -> Result<String, LocalStoreError> {
        Ok(self
            .registry()?
            .as_ref()
            .ok_or(LocalStoreError::NotInitialized)?
            .gateway_id
            .clone())
    }

    /// The kind stored for `id`. An uninitialized registry and an unknown
    /// principal are `Ok(None)`. A stored principal whose kind does not parse
    /// is `Conflict`.
    pub fn principal_kind(&self, id: &str) -> Result<Option<PrincipalKind>, LocalStoreError> {
        let slot = self.unfenced_slot()?;
        let Some(registry) = slot.as_ref() else {
            return Ok(None);
        };
        let Some(principal) = registry
            .principals
            .iter()
            .find(|principal| principal.id == id)
        else {
            return Ok(None);
        };
        principal_kind(principal).map(Some)
    }

    /// The personal organization and its admin principal. A local gateway has
    /// one of each.
    pub fn personal_owner(&self) -> Result<(String, String), LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let owner_membership_id = registry
            .owner_membership_id
            .as_deref()
            .ok_or(LocalStoreError::NotInitialized)?;
        let membership = registry
            .memberships
            .iter()
            .find(|membership| membership.id == owner_membership_id)
            .ok_or(LocalStoreError::NotInitialized)?;
        Ok((
            membership.organization_id.clone(),
            membership.principal_id.clone(),
        ))
    }

    /// Who the desktop window lists conversations as. That window signs in as
    /// the panel surface, so a restore bound only to the human admin would
    /// never appear there. The human remains the owner when no panel exists.
    pub fn catalogue_owner(&self) -> Result<(String, String), LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let membership = catalogue_membership(registry).map_err(|error| match error {
            LocalStoreError::Corrupt => LocalStoreError::NotInitialized,
            other => other,
        })?;
        Ok((
            membership.organization_id.clone(),
            membership.principal_id.clone(),
        ))
    }

    pub fn identity(&self) -> Result<LocalIdentity, LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        Ok(LocalIdentity {
            gateway_id: registry.gateway_id.clone(),
            organization_ids: registry
                .organizations
                .iter()
                .map(|organization| organization.id.clone())
                .collect(),
            revision: registry.revision,
        })
    }

    pub fn bootstrap_hosted(
        &self,
        request: HostedBootstrapRequest,
    ) -> Result<LocalIdentity, LocalStoreError> {
        let mut slot = self.slot()?;
        if slot.is_some() {
            return Err(LocalStoreError::AlreadyInitialized);
        }
        ResourceId::new(request.gateway_id.clone()).map_err(|_| LocalStoreError::Conflict)?;
        AudienceId::new(request.gateway_id.clone()).map_err(|_| LocalStoreError::Conflict)?;
        OrganizationId::new(request.organization.id.clone())
            .map_err(|_| LocalStoreError::Conflict)?;
        let mut registry = Registry {
            schema_version: SCHEMA_VERSION,
            gateway_id: request.gateway_id.clone(),
            owner_membership_id: None,
            revision: 1,
            organizations: vec![request.organization.clone()],
            principals: vec![],
            memberships: vec![],
            credentials: vec![],
            pairings: vec![],
            issue_receipts: vec![],
            revoke_receipts: vec![],
            transitions: vec![],
            groups: vec![],
            group_members: vec![],
            group_transitions: vec![],
            external: external::ExternalState::default(),
            person_renames: vec![],
            org_rules: vec![],
            org_rule_transitions: vec![],
            enterprise_leave_requests: vec![],
            gateway_registrations: vec![],
            share_offers: vec![],
            offer_transitions: vec![],
            withdrawn_offers: vec![],
            guest_admissions: vec![],
        };
        registry.groups = registry
            .organizations
            .iter()
            .map(|organization| groups::root_group(&organization.id))
            .collect::<Result<_, _>>()?;
        self.persist(&registry)?;
        *slot = Some(registry.clone());
        self.publish_snapshot(registry)?;
        self.publish_revision(1);
        Ok(LocalIdentity {
            gateway_id: request.gateway_id,
            organization_ids: vec![request.organization.id],
            revision: 1,
        })
    }

    /// Create the personal organization, active admin membership, and owner
    /// credential atomically. The secret is returned once and never persisted.
    pub fn bootstrap(
        &self,
        request: BootstrapRequest,
    ) -> Result<BootstrapOutcome, LocalStoreError> {
        let mut slot = self.slot()?;
        if slot.is_some() {
            return Err(LocalStoreError::AlreadyInitialized);
        }
        if request.membership.principal_id != request.principal.id
            || request.membership.organization_id != request.organization.id
            || request.membership.role != MembershipRoleDto::Admin
            || request.membership.state != MembershipStateDto::Active
        {
            return Err(LocalStoreError::Conflict);
        }
        let metadata = CredentialMetadataDto {
            id: request.credential_id,
            principal_id: request.principal.id.clone(),
            organization_id: request.organization.id.clone(),
            audience_id: request.gateway_id.clone(),
            issued_at: request.issued_at,
            expires_at: request.expires_at,
            revoked_at: None,
            grants: request.grants,
        };
        let credential = domain_credential(&metadata)?;
        let kind = principal_kind(&request.principal)?;
        people::check_new(&request.principal)?;
        validate_recipient(
            self.file.grants.as_ref(),
            kind,
            &request.membership,
            &request.gateway_id,
            IssuePath::Bootstrap,
        )?;
        validate_grants(
            self.file.grants.as_ref(),
            &metadata,
            kind,
            &request.gateway_id,
            IssuePath::Bootstrap,
        )?;
        let (evidence, verifier) = issue_secret(&metadata.id)?;
        let mut registry = Registry {
            schema_version: SCHEMA_VERSION,
            gateway_id: request.gateway_id,
            owner_membership_id: Some(request.membership.id.clone()),
            revision: 1,
            organizations: vec![request.organization],
            principals: vec![request.principal],
            memberships: vec![request.membership],
            credentials: vec![StoredCredential {
                metadata: metadata.clone(),
                verifier: StoredProof::Bearer(verifier),
            }],
            pairings: vec![],
            issue_receipts: vec![],
            revoke_receipts: vec![],
            transitions: vec![],
            groups: vec![],
            group_members: vec![],
            group_transitions: vec![],
            external: external::ExternalState::default(),
            person_renames: vec![],
            org_rules: vec![],
            org_rule_transitions: vec![],
            enterprise_leave_requests: vec![],
            gateway_registrations: vec![],
            share_offers: vec![],
            offer_transitions: vec![],
            withdrawn_offers: vec![],
            guest_admissions: vec![],
        };
        registry.groups = registry
            .organizations
            .iter()
            .map(|organization| groups::root_group(&organization.id))
            .collect::<Result<_, _>>()?;
        record_transition(
            &mut registry,
            &credential
                .issued(IssuanceCause::Bootstrap, Initiator::LocalOperator)
                .map_err(|_| LocalStoreError::Corrupt)?,
            None,
        )?;
        let transitions = registry.transitions.clone();
        self.persist(&registry)?;
        *slot = Some(registry.clone());
        self.publish_snapshot(registry)?;
        self.publish_revision(1);
        Ok(BootstrapOutcome {
            transitions,
            metadata,
            evidence,
            revision: 1,
        })
    }

    pub fn issue_sync(
        &self,
        request: IssueCredentialRequest,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let path = match request.purpose {
            CredentialIssuePurpose::Product => IssuePath::ProductIssue,
            CredentialIssuePurpose::Webhook => IssuePath::WebhookIssue,
        };
        self.issue_internal(request, path)
    }

    fn issue_internal(
        &self,
        request: IssueCredentialRequest,
        path: IssuePath,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        self.commit_issue(request, path, IssueAdmission::Plain, self.slot()?)
    }

    fn commit_issue(
        &self,
        request: IssueCredentialRequest,
        path: IssuePath,
        admission: IssueAdmission<'_>,
        slot: RegistrySlot<'_>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        self.file.commit_issue(request, path, admission, slot)
    }
}

impl RegistryFile {
    /// Provisioning rotates; the other issuing paths only add. Cedar is the
    /// grant-policy owner for each path.
    fn commit_issue(
        &self,
        mut request: IssueCredentialRequest,
        path: IssuePath,
        admission: IssueAdmission<'_>,
        mut slot: RegistrySlot<'_>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let (app, window) = match admission {
            IssueAdmission::Plain => (None, None),
            IssueAdmission::App(app) => (Some(app), None),
            IssueAdmission::Window(window) => (None, Some(window)),
        };
        if (path == IssuePath::AppIssue) != app.is_some()
            || (path == IssuePath::Window) != window.is_some()
        {
            return Err(LocalStoreError::Corrupt);
        }
        let provisioning = path == IssuePath::SurfaceProvision;
        let fingerprint = issue_fingerprint(&request, app.as_ref().map(|app| &app.scope))?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        if let Some(window) = &window {
            let now = window.clock.unix_seconds();
            request.issued_at = now;
            request.expires_at = window
                .lifetime_seconds
                .map(|lifetime| now.saturating_add(lifetime));
        }
        if let Some(app) = &app {
            let now = app.clock.unix_seconds();
            if current.revision != app.observed_revision
                || app
                    .approval_deadline
                    .is_some_and(|deadline| now >= deadline)
                || request.expires_at.is_none_or(|deadline| now >= deadline)
            {
                return Err(LocalStoreError::Conflict);
            }
            request.issued_at = now;
            check_app_registration(current, &request, &app.scope)?;
        } else if current.credentials.iter().any(|entry| {
            entry.metadata.principal_id == request.principal.id
                && matches!(entry.verifier, StoredProof::App(_))
        }) {
            return Err(LocalStoreError::Conflict);
        }
        if current.revoke_receipts.iter().any(|receipt| {
            receipt.issuer_principal_id == request.issuer_principal_id
                && receipt.request_id == request.request_id
        }) {
            return Err(LocalStoreError::Conflict);
        }
        if let Some(receipt) = current.issue_receipts.iter().find(|receipt| {
            receipt.issuer_principal_id == request.issuer_principal_id
                && receipt.request_id == request.request_id
        }) {
            if receipt.fingerprint != fingerprint {
                return Err(LocalStoreError::Conflict);
            }
            let metadata = current
                .credentials
                .iter()
                .find(|entry| entry.metadata.id == receipt.credential_id)
                .ok_or(LocalStoreError::Corrupt)?
                .metadata
                .clone();
            if request.purpose == CredentialIssuePurpose::Webhook {
                let credential = domain_credential(&metadata)?;
                let origin = credential_origin(current, &credential)
                    .map_err(|_| LocalStoreError::Corrupt)?;
                if origin.requires_webhook_recovery() {
                    return Err(LocalStoreError::OriginRecoveryRequired);
                }
            }
            let transitions =
                transitions_of_command(current, &request.issuer_principal_id, &request.request_id);
            if transitions.is_empty() {
                return Err(LocalStoreError::Corrupt);
            }
            return Ok(IssueCredentialOutcome::ExistingSecretUnavailable {
                metadata,
                transitions,
            });
        }
        if current.credentials.len() >= self.config.max_credentials
            || current.issue_receipts.len() >= self.config.max_receipts
        {
            return Err(LocalStoreError::Capacity);
        }
        validate_issue(self.grants.as_ref(), current, &request, path)?;
        if let Some(window) = &window {
            check_window(
                current,
                &request,
                window,
                &KnownWords::new(self.grants.as_ref()),
                self.config.max_credentials,
                self.config.max_receipts,
            )?;
        }
        let metadata = CredentialMetadataDto {
            id: request.credential_id.clone(),
            principal_id: request.principal.id.clone(),
            organization_id: request.membership.organization_id.clone(),
            audience_id: request.audience_id,
            issued_at: request.issued_at,
            expires_at: request.expires_at,
            revoked_at: None,
            grants: request.grants,
        };
        let credential = domain_credential(&metadata)?;
        validate_grants(
            self.grants.as_ref(),
            &metadata,
            principal_kind(&request.principal)?,
            &current.gateway_id,
            path,
        )?;
        let initiator = Initiator::Principal(
            PrincipalId::new(request.issuer_principal_id.clone())
                .map_err(|_| LocalStoreError::Conflict)?,
        );
        let (evidence, verifier) = issue_secret(&metadata.id)?;
        let mut next = current.clone();
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(LocalStoreError::Capacity)?;
        let first_transition = next.transitions.len();
        if provisioning {
            // A provisioning is a rotation: it replaces whatever
            // credential this principal already holds in the organization being
            // provisioned, whatever that credential's grants were. Credentials
            // the same principal holds in other organizations are not this
            // rotation's to end. Owner recovery replaces narrower than this —
            // only the owner credential itself — see `recover_owner`.
            let replaces = Replaces {
                principal_id: &request.principal.id,
                organization_id: &request.membership.organization_id,
                administering: None,
            };
            let windows = if request.principal.id == PANEL_PRINCIPAL {
                window_credential_ids(&next)
            } else {
                HashSet::new()
            };
            supersede_matching(
                &mut next,
                |existing| replaces.matches(existing) || windows.contains(&existing.id),
                request.issued_at,
                credential.id(),
                Supersession::Provision,
                &initiator,
                Some(&request.request_id),
            )?;
        }
        if path == IssuePath::AppIssue {
            // An app holds one credential: the new one ends whatever the
            // same app still holds, in this same commit, so a refused or
            // replayed issue never leaves the app without its working one.
            supersede_matching(
                &mut next,
                |existing| {
                    existing.principal_id == request.principal.id
                        && existing.organization_id == request.membership.organization_id
                },
                request.issued_at,
                credential.id(),
                Supersession::AppReissue,
                &initiator,
                Some(&request.request_id),
            )?;
        }
        let cause = match path {
            IssuePath::WebhookIssue => IssuanceCause::WebhookIssue,
            IssuePath::SurfaceProvision => IssuanceCause::SurfaceProvision,
            IssuePath::AppIssue => IssuanceCause::AppIssue,
            IssuePath::ProductIssue => IssuanceCause::AdminIssue,
            IssuePath::Window => IssuanceCause::WindowIssue,
            IssuePath::Bootstrap
            | IssuePath::OwnerRecovery
            | IssuePath::StoredOnLoad
            | IssuePath::ExternalSignIn => {
                return Err(LocalStoreError::Corrupt);
            }
        };
        record_transition(
            &mut next,
            &credential
                .issued(cause, initiator)
                .map_err(|_| LocalStoreError::Corrupt)?,
            Some(&request.request_id),
        )?;
        people::admit_principal(&mut next, request.principal)?;
        if let Some(membership) = next
            .memberships
            .iter_mut()
            .find(|m| m.id == request.membership.id)
        {
            *membership = request.membership;
        } else {
            next.memberships.push(request.membership);
        }
        next.credentials.push(StoredCredential {
            metadata: metadata.clone(),
            verifier: match app {
                Some(app) => StoredProof::App(AppProof::AppBearer {
                    verifier,
                    scope: app.scope,
                }),
                None => StoredProof::Bearer(verifier),
            },
        });
        next.issue_receipts.push(IssueReceipt {
            issuer_principal_id: request.issuer_principal_id,
            request_id: request.request_id,
            fingerprint,
            credential_id: metadata.id.clone(),
        });
        let transitions = next.transitions[first_transition..].to_vec();
        self.persist(&next)?;
        let revision = next.revision;
        *slot = Some(next.clone());
        self.publish_snapshot(next)?;
        self.publish_revision(revision);
        Ok(IssueCredentialOutcome::Issued {
            metadata,
            evidence,
            transitions,
        })
    }
}

impl SignInStore {
    /// Trusted offline provisioning only. The OS owner selects a distinct surface
    /// credential's exact grants; this operation is not exposed through gateway RPCs.
    pub fn provision_surface(
        &self,
        surface_id: &str,
        request_id: String,
        credential_id: String,
        actions: Vec<String>,
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<IssueCredentialOutcome, LocalStoreError> {
        let (mut principal, mut membership, audience_id) = {
            let slot = self.registry()?;
            let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
            let owner_membership_id = current
                .owner_membership_id
                .as_deref()
                .ok_or(LocalStoreError::Conflict)?;
            let membership = current
                .memberships
                .iter()
                .find(|member| member.id == owner_membership_id)
                .ok_or(LocalStoreError::Corrupt)?
                .clone();
            let principal = current
                .principals
                .iter()
                .find(|principal| principal.id == membership.principal_id)
                .ok_or(LocalStoreError::Corrupt)?
                .clone();
            (principal, membership, current.gateway_id.clone())
        };
        if surface_id.is_empty()
            || !surface_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(LocalStoreError::Conflict);
        }
        let issuer_principal_id = principal.id.clone();
        principal.id = format!("{SURFACE_PREFIX}{surface_id}");
        principal.kind = PrincipalKindDto::Integration;
        principal.display_name = None;
        membership.role = if actions
            .iter()
            .any(|action| nessa_types::permissions::MANAGE.contains(&action.as_str()))
        {
            MembershipRoleDto::Admin
        } else {
            MembershipRoleDto::Member
        };
        membership.principal_id = principal.id.clone();
        membership.id = format!("{SURFACE_PREFIX}{surface_id}");
        let grants = actions
            .into_iter()
            .map(|action| CredentialGrantDto {
                action,
                resource: ResourceDto {
                    organization_id: membership.organization_id.clone(),
                    id: audience_id.clone(),
                },
            })
            .collect();
        self.issue_internal(
            IssueCredentialRequest {
                purpose: CredentialIssuePurpose::Product,
                request_id,
                issuer_principal_id,
                credential_id,
                principal,
                membership,
                audience_id,
                issued_at,
                expires_at,
                grants,
            },
            IssuePath::SurfaceProvision,
        )
    }

    /// Replace local owner credentials while holding the offline registry lock.
    /// Existing owner credentials are revoked in the same durable commit.
    ///
    /// The new credential carries exactly `actions` on this gateway, for the
    /// same owner principal, membership and organization. The owner's grant set
    /// is the caller's (composition's) to choose, so recovery also brings an
    /// owner credential issued under an earlier set to the current one.
    pub fn recover_owner(
        &self,
        credential_id: String,
        actions: &[&str],
        issued_at: u64,
        expires_at: Option<u64>,
    ) -> Result<BootstrapOutcome, LocalStoreError> {
        if !actions.contains(&ISSUES_CREDENTIALS) {
            return Err(LocalStoreError::Conflict);
        }
        let mut slot = self.slot()?;
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        if current.credentials.len() >= self.file.config.max_credentials {
            return Err(LocalStoreError::Capacity);
        }
        let owner_membership_id = current
            .owner_membership_id
            .as_deref()
            .ok_or(LocalStoreError::Conflict)?;
        let membership = current
            .memberships
            .iter()
            .find(|membership| membership.id == owner_membership_id)
            .ok_or(LocalStoreError::Corrupt)?;
        let owners = owner_credential_ids(current);
        let replaces = Replaces {
            principal_id: &membership.principal_id,
            organization_id: &membership.organization_id,
            administering: Some(&owners),
        };
        if !current
            .credentials
            .iter()
            .any(|entry| replaces.matches(&entry.metadata))
        {
            return Err(LocalStoreError::Corrupt);
        }
        let grants = actions
            .iter()
            .map(|action| CredentialGrantDto {
                action: (*action).to_owned(),
                resource: ResourceDto {
                    organization_id: membership.organization_id.clone(),
                    id: current.gateway_id.clone(),
                },
            })
            .collect();
        let metadata = CredentialMetadataDto {
            id: credential_id,
            principal_id: membership.principal_id.clone(),
            organization_id: membership.organization_id.clone(),
            audience_id: current.gateway_id.clone(),
            issued_at,
            expires_at,
            revoked_at: None,
            grants,
        };
        let credential = domain_credential(&metadata)?;
        let owner = current
            .principals
            .iter()
            .find(|principal| principal.id == membership.principal_id)
            .ok_or(LocalStoreError::Corrupt)?;
        let kind = principal_kind(owner)?;
        validate_recipient(
            self.file.grants.as_ref(),
            kind,
            membership,
            &current.gateway_id,
            IssuePath::OwnerRecovery,
        )?;
        validate_grants(
            self.file.grants.as_ref(),
            &metadata,
            kind,
            &current.gateway_id,
            IssuePath::OwnerRecovery,
        )?;
        if !credential_identity_available(current, &metadata.id, None)
            .map_err(|_| LocalStoreError::Corrupt)?
        {
            return Err(LocalStoreError::Conflict);
        }
        let (evidence, verifier) = issue_secret(&metadata.id)?;
        let mut next = current.clone();
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(LocalStoreError::Capacity)?;
        let first_transition = next.transitions.len();
        let windows = window_credential_ids(&next);
        supersede_matching(
            &mut next,
            |existing| replaces.matches(existing) || windows.contains(&existing.id),
            issued_at,
            credential.id(),
            Supersession::OwnerRecovery,
            &Initiator::LocalOperator,
            None,
        )?;
        record_transition(
            &mut next,
            &credential
                .issued(IssuanceCause::OwnerRecovery, Initiator::LocalOperator)
                .map_err(|_| LocalStoreError::Corrupt)?,
            None,
        )?;
        next.credentials.push(StoredCredential {
            metadata: metadata.clone(),
            verifier: StoredProof::Bearer(verifier),
        });
        let transitions = next.transitions[first_transition..].to_vec();
        self.persist(&next)?;
        let revision = next.revision;
        *slot = Some(next.clone());
        self.publish_snapshot(next)?;
        self.publish_revision(revision);
        Ok(BootstrapOutcome {
            transitions,
            metadata,
            evidence,
            revision,
        })
    }

    pub fn list_sync(
        &self,
        request: &ListCredentialsRequest,
    ) -> Result<Vec<CredentialMetadataDto>, LocalStoreError> {
        let registry = self.registry()?;
        Ok(registry
            .as_ref()
            .ok_or(LocalStoreError::NotInitialized)?
            .credentials
            .iter()
            .filter(|entry| entry.metadata.organization_id == request.organization_id)
            .map(|entry| entry.metadata.clone())
            .collect())
    }

    pub fn listing_sync(
        &self,
        request: &ListCredentialsRequest,
    ) -> Result<CredentialListing, LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let known = KnownWords::new(self.file.grants.as_ref());
        let mut listing = CredentialListing::default();
        for entry in &registry.credentials {
            if entry.metadata.organization_id != request.organization_id {
                continue;
            }
            if entry.metadata.revoked_at.is_none() && is_outdated(registry, entry, &known) {
                listing.outdated.insert(entry.metadata.id.clone());
            }
            listing.credentials.push(entry.metadata.clone());
        }
        Ok(listing)
    }

    pub fn list_transitions_sync(
        &self,
        request: &ListTransitionsRequest,
    ) -> Result<Vec<CredentialTransitionDto>, LocalStoreError> {
        let registry = self.registry()?;
        let registry = registry.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        let owned: HashSet<&str> = registry
            .credentials
            .iter()
            .filter(|entry| entry.metadata.organization_id == request.organization_id)
            .map(|entry| entry.metadata.id.as_str())
            .collect();
        Ok(registry
            .transitions
            .iter()
            .filter(|transition| owned.contains(transition.credential_id.as_str()))
            .cloned()
            .collect())
    }

    /// Revoke once and return the revocation's evidence. A replayed command or a
    /// repeated revocation of an already-revoked credential returns the record
    /// that was committed the first time; nothing is relabelled.
    pub fn revoke_sync(
        &self,
        request: RevokeCredentialRequest,
    ) -> Result<RevokeCredentialOutcome, LocalStoreError> {
        let mut slot = self.slot()?;
        self.revoke_in_slot(request, &mut slot)
    }

    async fn waited_slot(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        self.file.waited_slot().await
    }

    fn revoke_in_slot(
        &self,
        request: RevokeCredentialRequest,
        slot: &mut RegistrySlot<'_>,
    ) -> Result<RevokeCredentialOutcome, LocalStoreError> {
        let current = slot.as_ref().ok_or(LocalStoreError::NotInitialized)?;
        if request.request_id.trim().is_empty() || request.request_id.len() > 200 {
            return Err(LocalStoreError::Conflict);
        }
        if current.issue_receipts.iter().any(|receipt| {
            receipt.issuer_principal_id == request.issuer_principal_id
                && receipt.request_id == request.request_id
        }) {
            return Err(LocalStoreError::Conflict);
        }
        if let Some(receipt) = current.revoke_receipts.iter().find(|receipt| {
            receipt.issuer_principal_id == request.issuer_principal_id
                && receipt.request_id == request.request_id
        }) {
            return if receipt.credential_id == request.credential_id {
                Ok(RevokeCredentialOutcome {
                    revision: current.revision,
                    revocation: revocation_of(current, &request.credential_id)
                        .ok_or(LocalStoreError::Corrupt)?,
                })
            } else {
                Err(LocalStoreError::Conflict)
            };
        }
        if !current
            .credentials
            .iter()
            .any(|entry| entry.metadata.id == request.credential_id)
        {
            return Err(LocalStoreError::NotFound);
        }
        if current.revoke_receipts.len() >= self.file.config.max_receipts {
            return Err(LocalStoreError::Capacity);
        }
        let initiator = Initiator::Principal(
            PrincipalId::new(request.issuer_principal_id.clone())
                .map_err(|_| LocalStoreError::Conflict)?,
        );
        let mut next = current.clone();
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(LocalStoreError::Capacity)?;
        let entry = next
            .credentials
            .iter_mut()
            .find(|entry| entry.metadata.id == request.credential_id)
            .ok_or(LocalStoreError::NotFound)?;
        let mut credential = domain_credential(&entry.metadata)?;
        let transition = match credential.revoke(request.revoked_at, initiator) {
            Ok(transition) => transition,
            Err(DomainError::RevokedBeforeIssued { .. }) => return Err(LocalStoreError::Conflict),
            Err(_) => return Err(LocalStoreError::Corrupt),
        };
        entry.metadata.revoked_at = credential.revoked_at();
        if let Some(transition) = &transition {
            record_transition(&mut next, transition, Some(&request.request_id))?;
        }
        next.revoke_receipts.push(RevokeReceipt {
            issuer_principal_id: request.issuer_principal_id,
            request_id: request.request_id,
            credential_id: request.credential_id.clone(),
        });
        let revocation =
            revocation_of(&next, &request.credential_id).ok_or(LocalStoreError::Corrupt)?;
        self.persist(&next)?;
        let revision = next.revision;
        **slot = Some(next.clone());
        self.publish_snapshot(next)?;
        self.publish_revision(revision);
        self.file
            .reconcile_person_links(slot.as_ref().ok_or(LocalStoreError::Corrupt)?)?;
        Ok(RevokeCredentialOutcome {
            revision,
            revocation,
        })
    }

    fn slot(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        self.file.slot()
    }

    fn unfenced_slot(&self) -> Result<MutexGuard<'_, Option<Registry>>, LocalStoreError> {
        self.file.unfenced_slot()
    }

    fn registry(&self) -> Result<MutexGuard<'_, Option<Registry>>, LocalStoreError> {
        self.file.registry()
    }

    fn with_published_registry<T>(
        &self,
        read: impl FnOnce(&Registry) -> Result<T, AccessError>,
    ) -> Result<T, AccessError> {
        self.file.with_published_registry(read)
    }

    fn persist(&self, registry: &Registry) -> Result<(), LocalStoreError> {
        self.file.persist(registry)
    }

    fn publish_revision(&self, revision: u64) {
        self.file.publish_revision(revision)
    }

    fn publish_snapshot(&self, registry: Registry) -> Result<(), LocalStoreError> {
        self.file.publish_snapshot(registry)
    }
}

impl RegistryFile {
    async fn waited_slot(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        let fence = match Arc::clone(&self.admission).try_write_owned() {
            Ok(fence) => fence,
            Err(_) => {
                nessa_timer::clock::timeout(WRITE_WAIT, Arc::clone(&self.admission).write_owned())
                    .await
                    .map_err(|_| LocalStoreError::Locked)?
            }
        };
        self.fenced_slot(fence)
    }

    /// The registry for a writer that already holds the admission write fence.
    fn fenced_slot(
        &self,
        fence: OwnedRwLockWriteGuard<()>,
    ) -> Result<RegistrySlot<'_>, LocalStoreError> {
        Ok(RegistrySlot {
            _fence: fence,
            guard: self.unfenced_slot()?,
        })
    }

    fn slot(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        let started = nessa_timer::clock::os::now();
        let fence = loop {
            match Arc::clone(&self.admission).try_write_owned() {
                Ok(fence) => break fence,
                Err(_) if nessa_timer::clock::os::now() - started >= WRITE_WAIT => {
                    return Err(LocalStoreError::Locked);
                }
                Err(_) => nessa_timer::clock::os::sleep(WRITE_POLL),
            }
        };
        self.fenced_slot(fence)
    }

    fn unfenced_slot(&self) -> Result<MutexGuard<'_, Option<Registry>>, LocalStoreError> {
        if !self.healthy.load(Ordering::Acquire) {
            return Err(LocalStoreError::Corrupt);
        }
        let guard = self.registry.lock().map_err(|_| LocalStoreError::Corrupt)?;
        if !self.healthy.load(Ordering::Acquire) {
            return Err(LocalStoreError::Corrupt);
        }
        Ok(guard)
    }

    fn mutation_registry(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        Self::initialized(self.slot()?)
    }

    async fn waited_mutation_registry(&self) -> Result<RegistrySlot<'_>, LocalStoreError> {
        Self::initialized(self.waited_slot().await?)
    }

    fn initialized(slot: RegistrySlot<'_>) -> Result<RegistrySlot<'_>, LocalStoreError> {
        if slot.is_none() {
            return Err(LocalStoreError::NotInitialized);
        }
        Ok(slot)
    }

    fn registry(&self) -> Result<MutexGuard<'_, Option<Registry>>, LocalStoreError> {
        let guard = self.unfenced_slot()?;
        if guard.is_none() {
            return Err(LocalStoreError::NotInitialized);
        }
        Ok(guard)
    }

    fn with_published_registry<T>(
        &self,
        read: impl FnOnce(&Registry) -> Result<T, AccessError>,
    ) -> Result<T, AccessError> {
        if !self.healthy.load(Ordering::Acquire) {
            return Err(AccessError::Unavailable);
        }
        let published = self
            .published
            .read()
            .map_err(|_| AccessError::Unavailable)?;
        if !self.healthy.load(Ordering::Acquire) {
            return Err(AccessError::Unavailable);
        }
        read(published.as_ref().ok_or(AccessError::Unavailable)?)
    }

    fn persist(&self, registry: &Registry) -> Result<(), LocalStoreError> {
        validate_registry(registry, &self.config, self.grants.as_ref())
            .map_err(|_| LocalStoreError::Corrupt)?;
        if let Some(shared) = &self.shared {
            return self.persist_shared(shared, registry);
        }
        let parent = self.path.parent().ok_or(LocalStoreError::Corrupt)?;
        let mut temporary = nessa_local_storage::PrivateTempFile::new_beneath(&self.root, parent)?;
        let bytes = serde_json::to_vec(registry).map_err(|_| LocalStoreError::Corrupt)?;
        if bytes.len() as u64 > self.config.max_registry_bytes {
            return Err(LocalStoreError::Capacity);
        }
        temporary.as_file_mut().write_all(&bytes)?;
        temporary.as_file_mut().flush()?;
        temporary.as_file().sync_all()?;
        #[cfg(test)]
        if self.fail_before_replace.load(Ordering::Acquire) {
            return Err(LocalStoreError::Io(io::Error::other(
                "injected pre-replace failure",
            )));
        }
        temporary
            .persist_beneath(&self.path)
            .map_err(LocalStoreError::Io)?;
        if self.sync_registry_directory(parent).is_err() {
            // A readable rename is not proof of durability. Reopen once, verify the
            // entire expected state (including receipts), then sync file + directory.
            if let Err(error) = self.reconcile_commit(&bytes, parent) {
                self.healthy.store(false, Ordering::Release);
                return Err(error);
            }
        }
        Ok(())
    }

    fn persist_shared(
        &self,
        shared: &SharedRegistry,
        registry: &Registry,
    ) -> Result<(), LocalStoreError> {
        let bytes = serde_json::to_vec(registry).map_err(|_| LocalStoreError::Corrupt)?;
        if bytes.len() as u64 > self.config.max_registry_bytes {
            return Err(LocalStoreError::Capacity);
        }
        let mut revision = shared
            .revision
            .lock()
            .map_err(|_| LocalStoreError::Corrupt)?;
        match shared
            .store
            .apply(shared.epoch, &shared.scope, *revision, &bytes)
        {
            Ok(Applied::Committed(next)) => {
                *revision = Some(next);
                Ok(())
            }
            Ok(Applied::Conflict | Applied::Deposed) | Err(RegistryError::Deposed) => {
                self.healthy.store(false, Ordering::Release);
                Err(LocalStoreError::Deposed)
            }
            Err(RegistryError::Unavailable(detail)) => {
                self.healthy.store(false, Ordering::Release);
                Err(LocalStoreError::Io(io::Error::other(detail)))
            }
        }
    }

    fn sync_registry_directory(&self, parent: &Path) -> Result<(), LocalStoreError> {
        #[cfg(test)]
        if self.fail_directory_sync.load(Ordering::Acquire)
            || self.fail_next_directory_sync.swap(false, Ordering::AcqRel)
        {
            return Err(LocalStoreError::Io(io::Error::other(
                "injected directory sync failure",
            )));
        }
        sync_directory_beneath(&self.root, parent)
    }

    fn reconcile_commit(&self, expected: &[u8], parent: &Path) -> Result<(), LocalStoreError> {
        let mut file = private_open(&self.root, &self.path, false)?;
        let mut actual = Vec::new();
        (&mut file)
            .take(self.config.max_registry_bytes + 1)
            .read_to_end(&mut actual)?;
        if actual != expected {
            return Err(LocalStoreError::Corrupt);
        }
        let registry: Registry =
            serde_json::from_slice(&actual).map_err(|_| LocalStoreError::Corrupt)?;
        validate_registry(&registry, &self.config, self.grants.as_ref())
            .map_err(|_| LocalStoreError::Corrupt)?;
        file.sync_all()?;
        self.sync_registry_directory(parent)
    }

    fn publish_revision(&self, revision: u64) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|subscriber| subscriber.send(revision).is_ok());
        }
    }

    fn publish_snapshot(&self, registry: Registry) -> Result<(), LocalStoreError> {
        let mut published = self.published.write().map_err(|_| {
            self.healthy.store(false, Ordering::Release);
            LocalStoreError::Corrupt
        })?;
        *published = Some(registry);
        Ok(())
    }
}

impl CredentialVerifier for SignInStore {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async move {
            let (credential_id, secret) = parse_token(evidence.expose_bytes())?;
            self.with_published_registry(|registry| {
                let stored = registry
                    .credentials
                    .iter()
                    .find(|entry| entry.metadata.id == credential_id)
                    .ok_or(AccessError::InvalidCredential)?;
                if stored.metadata.audience_id != audience.as_str()
                    || stored.metadata.revoked_at.is_some()
                {
                    return Err(AccessError::InvalidCredential);
                }
                let StoredProof::Bearer(verifier) = &stored.verifier else {
                    return Err(AccessError::InvalidCredential);
                };
                check_secret(verifier, &secret)?;
                Ok(VerifiedCredential {
                    credential_id: CredentialId::new(credential_id)
                        .map_err(|_| AccessError::Unavailable)?,
                    expires_at: stored.metadata.expires_at,
                })
            })
        })
    }
}

impl SignInStore {
    pub fn set_person_standings(
        &self,
        standings: Arc<dyn nessa_auth::application::ports::PersonStandings>,
    ) {
        self.file.set_person_standings(standings);
    }
}

impl AccessReader for SignInStore {
    fn read<'a>(&'a self, id: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move { self.file.access_reader().read(id).await })
    }
}

fn access_snapshot(
    registry: &Registry,
    stored: &StoredCredential,
    standings: Option<&dyn nessa_auth::application::ports::PersonStandings>,
) -> Result<AccessSnapshot, AccessError> {
    let credential =
        Credential::try_from(stored.metadata.clone()).map_err(|_| AccessError::Unavailable)?;
    let principal = registry
        .principals
        .iter()
        .find(|principal| principal.id == stored.metadata.principal_id)
        .ok_or(AccessError::IdentityMismatch)?;
    let principal_kind = match principal.kind {
        PrincipalKindDto::Human => PrincipalKind::Human,
        PrincipalKindDto::Agent => PrincipalKind::Agent,
        PrincipalKindDto::Integration => PrincipalKind::Integration,
        PrincipalKindDto::Gateway => PrincipalKind::Gateway,
    };
    let mut membership = registry
        .memberships
        .iter()
        .find(|membership| {
            membership.principal_id == stored.metadata.principal_id
                && membership.organization_id == stored.metadata.organization_id
        })
        .cloned()
        .ok_or(AccessError::IdentityMismatch)?;
    let origin = credential_origin(registry, &credential)?;
    let revocation = if credential.revoked_at().is_some() {
        let record = registry
            .transitions
            .iter()
            .rev()
            .find(|record| record.credential_id == credential.id().as_str())
            .ok_or(AccessError::Unavailable)?;
        Some(CredentialRevocation::restore(record.clone(), &credential)?)
    } else {
        None
    };
    let owner_membership = registry
        .owner_membership_id
        .as_deref()
        .and_then(|owner_id| {
            registry
                .memberships
                .iter()
                .find(|member| member.id == owner_id)
        });
    let owner_standing = || {
        if let Some(owner_principal) = owner_membership
            .and_then(|owner_member| PrincipalId::new(owner_member.principal_id.clone()).ok())
        {
            match standings {
                Some(source) => source.standing(&owner_principal),
                None => (nessa_auth::application::ports::PersonStanding::Active, None),
            }
        } else {
            (
                nessa_auth::application::ports::PersonStanding::NotAPerson,
                None,
            )
        }
    };
    let (standing, view_revision) = match principal_kind {
        PrincipalKind::Human => match standings {
            Some(source) => source.standing(credential.principal_id()),
            None => (nessa_auth::application::ports::PersonStanding::Active, None),
        },
        PrincipalKind::Integration => {
            if matches!(
                origin.cause(),
                nessa_auth::domain::IssuanceCause::SurfaceProvision
                    | nessa_auth::domain::IssuanceCause::WindowIssue
                    | nessa_auth::domain::IssuanceCause::AppIssue
            ) {
                if let Some(owner) = owner_membership {
                    if origin.cause() == nessa_auth::domain::IssuanceCause::AppIssue {
                        membership.role = owner.role.clone();
                    } else if owner.role == MembershipRoleDto::Member {
                        membership.role = MembershipRoleDto::Member;
                    }
                }
                owner_standing()
            } else {
                (
                    nessa_auth::application::ports::PersonStanding::NotAPerson,
                    None,
                )
            }
        }
        PrincipalKind::Agent => {
            if let Some(owner) = owner_membership {
                if owner.role == MembershipRoleDto::Member {
                    membership.role = MembershipRoleDto::Member;
                }
                owner_standing()
            } else {
                (nessa_auth::application::ports::PersonStanding::Active, None)
            }
        }
        PrincipalKind::Gateway => (
            nessa_auth::application::ports::PersonStanding::NotAPerson,
            None,
        ),
    };
    let snapshot = AccessSnapshot {
        origin,
        revocation,
        credential,
        membership: Membership::try_from(membership).map_err(|_| AccessError::Unavailable)?,
        principal_kind,
        standing,
        view_revision,
        revision: registry.revision,
    };
    snapshot.revocation_fact()?;
    Ok(snapshot)
}

impl CredentialAdmin for SignInStore {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        Box::pin(async move {
            let path = match request.purpose {
                CredentialIssuePurpose::Product => IssuePath::ProductIssue,
                CredentialIssuePurpose::Webhook => IssuePath::WebhookIssue,
            };
            let slot = self.waited_slot().await?;
            self.commit_issue(request, path, IssueAdmission::Plain, slot)
                .map_err(CredentialAdminError::from)
        })
    }
    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError> {
        Box::pin(async move {
            self.listing_sync(&request)
                .map_err(CredentialAdminError::from)
        })
    }
    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError> {
        Box::pin(async move {
            let mut slot = self.waited_slot().await?;
            self.revoke_in_slot(request, &mut slot)
                .map_err(CredentialAdminError::from)
        })
    }
}

impl CredentialTransitionReader for SignInStore {
    fn list_transitions<'a>(
        &'a self,
        request: ListTransitionsRequest,
    ) -> PortFuture<'a, Vec<CredentialTransitionDto>, CredentialAdminError> {
        Box::pin(async move {
            self.list_transitions_sync(&request)
                .map_err(CredentialAdminError::from)
        })
    }
}

impl AuthRevisionSource for SignInStore {
    fn revision(&self) -> Result<u64, AccessError> {
        self.with_published_registry(|registry| Ok(registry.revision))
    }

    fn subscribe(&self) -> Result<mpsc::Receiver<u64>, AccessError> {
        self.file.subscribe_revisions()
    }
}

/// Restore the authority's original fact from the same locked/published registry
/// as current metadata. Receipt replay and access snapshots share this decoder.
fn credential_origin(
    registry: &Registry,
    credential: &Credential,
) -> Result<nessa_auth::application::origin::CredentialOrigin, AccessError> {
    let original = registry
        .transitions
        .iter()
        .find(|transition| transition.credential_id == credential.id().as_str())
        .ok_or(AccessError::Unavailable)?;
    let origin =
        nessa_auth::application::origin::CredentialOrigin::restore(original.clone(), credential)?;
    if !origin.matches(credential, registry.revision) {
        return Err(AccessError::Unavailable);
    }
    Ok(origin)
}

fn issue_secret(credential_id: &str) -> Result<(CredentialEvidence, String), LocalStoreError> {
    let mut secret = [0_u8; 32];
    getrandom::fill(&mut secret).map_err(|_| LocalStoreError::Corrupt)?;
    let encoded_id = URL_SAFE_NO_PAD.encode(credential_id.as_bytes());
    let token = format!(
        "{TOKEN_PREFIX}.{encoded_id}.{}",
        URL_SAFE_NO_PAD.encode(secret)
    );
    let verifier = URL_SAFE_NO_PAD.encode(Sha256::digest(secret));
    let evidence =
        CredentialEvidence::new(token.into_bytes()).map_err(|_| LocalStoreError::Corrupt)?;
    Ok((evidence, verifier))
}

fn check_secret(verifier: &str, secret: &[u8]) -> Result<(), AccessError> {
    let expected = URL_SAFE_NO_PAD
        .decode(verifier)
        .map_err(|_| AccessError::Unavailable)?;
    let actual = Sha256::digest(secret);
    if expected.len() != actual.len() || !bool::from(expected.ct_eq(actual.as_slice())) {
        return Err(AccessError::InvalidCredential);
    }
    Ok(())
}

fn parse_token(bytes: &[u8]) -> Result<(String, Vec<u8>), AccessError> {
    let token = std::str::from_utf8(bytes).map_err(|_| AccessError::InvalidCredential)?;
    let mut pieces = token.split('.');
    if pieces.next() != Some(TOKEN_PREFIX) {
        return Err(AccessError::InvalidCredential);
    }
    let id = pieces.next().ok_or(AccessError::InvalidCredential)?;
    let secret = pieces.next().ok_or(AccessError::InvalidCredential)?;
    if pieces.next().is_some() {
        return Err(AccessError::InvalidCredential);
    }
    let id = URL_SAFE_NO_PAD
        .decode(id)
        .map_err(|_| AccessError::InvalidCredential)?;
    let id = String::from_utf8(id).map_err(|_| AccessError::InvalidCredential)?;
    let secret = URL_SAFE_NO_PAD
        .decode(secret)
        .map_err(|_| AccessError::InvalidCredential)?;
    if secret.len() != 32 {
        return Err(AccessError::InvalidCredential);
    }
    Ok((id, secret))
}

/// Rebuild the domain credential a stored record describes. A record the
/// domain rejects is a conflict on the way in and corruption on the way out.
fn domain_credential(metadata: &CredentialMetadataDto) -> Result<Credential, LocalStoreError> {
    Credential::try_from(metadata.clone()).map_err(|_| LocalStoreError::Conflict)
}

/// Which existing credentials a new issuance replaces.
///
/// A credential belongs to one (principal, organization) membership, so a
/// replacement is always scoped to both; a principal's credentials in other
struct Replaces<'a> {
    principal_id: &'a str,
    organization_id: &'a str,
    administering: Option<&'a HashSet<String>>,
}

impl Replaces<'_> {
    fn matches(&self, metadata: &CredentialMetadataDto) -> bool {
        metadata.principal_id == self.principal_id
            && metadata.organization_id == self.organization_id
            && self.administering.is_none_or(|owners| {
                owners.contains(&metadata.id)
                    || metadata
                        .grants
                        .iter()
                        .any(|grant| grant.action == ISSUES_CREDENTIALS)
            })
    }
}

fn validate_metadata(metadata: &CredentialMetadataDto) -> Result<(), LocalStoreError> {
    domain_credential(metadata).map(|_| ())
}

/// Append domain evidence under the revision `registry` is about to commit.
/// Callers bump `registry.revision` before recording.
fn record_transition(
    registry: &mut Registry,
    transition: &CredentialTransition,
    correlation: Option<&str>,
) -> Result<(), LocalStoreError> {
    let sequence = registry.transitions.len() as u64 + 1;
    registry.transitions.push(CredentialTransitionDto::record(
        transition,
        sequence,
        registry.revision,
        correlation.map(str::to_owned),
    ));
    if matches!(transition.cause(), TransitionCause::Revoked(_)) {
        for pairing in &mut registry.pairings {
            pairing
                .consume_revocation(transition, &registry.transitions)
                .map_err(|_| LocalStoreError::Corrupt)?;
        }
    }
    Ok(())
}

/// Retire every credential `retire` selects (see [`Replaces`]) in favour of
/// `by`, through the domain's supersession rule, recording one transition per
/// credential that actually changed. Already-revoked credentials keep their
/// original record.
fn supersede_matching(
    registry: &mut Registry,
    retire: impl Fn(&CredentialMetadataDto) -> bool,
    at: u64,
    by: &CredentialId,
    kind: Supersession,
    initiator: &Initiator,
    correlation: Option<&str>,
) -> Result<(), LocalStoreError> {
    let mut transitions = Vec::new();
    for entry in registry
        .credentials
        .iter_mut()
        .filter(|entry| retire(&entry.metadata))
    {
        let mut credential =
            Credential::try_from(entry.metadata.clone()).map_err(|_| LocalStoreError::Corrupt)?;
        if let Some(transition) = credential.supersede(at, by.clone(), kind, initiator.clone()) {
            entry.metadata.revoked_at = credential.revoked_at();
            transitions.push(transition);
        }
    }
    for transition in &transitions {
        record_transition(registry, transition, correlation)?;
    }
    Ok(())
}

/// The record under which `credential_id` stopped being valid.
fn revocation_of(registry: &Registry, credential_id: &str) -> Option<CredentialTransitionDto> {
    registry
        .transitions
        .iter()
        .rev()
        .find(|transition| {
            transition.credential_id == credential_id && transition.after.revoked_at.is_some()
        })
        .cloned()
}

/// Every transition one issue command committed, identified by its initiator
/// and idempotency key.
fn transitions_of_command(
    registry: &Registry,
    issuer_principal_id: &str,
    request_id: &str,
) -> Vec<CredentialTransitionDto> {
    registry
        .transitions
        .iter()
        .filter(|transition| {
            transition.correlation.as_deref() == Some(request_id)
                && matches!(&transition.initiator, InitiatorDto::Principal { id } if id == issuer_principal_id)
        })
        .cloned()
        .collect()
}

#[derive(Deserialize)]
struct SchemaProbe {
    #[serde(rename = "schemaVersion")]
    schema_version: u64,
}

fn unsupported_schema(bytes: &[u8]) -> Option<CredentialRegistryFault> {
    let probe: SchemaProbe = serde_json::from_slice(bytes).ok()?;
    (probe.schema_version != u64::from(SCHEMA_VERSION)
        && probe.schema_version != u64::from(GROUPLESS_SCHEMA_VERSION))
    .then_some(CredentialRegistryFault::UnsupportedSchema {
        found: probe.schema_version,
        expected: SCHEMA_VERSION,
    })
}

fn shared_error(error: RegistryError) -> LocalStoreError {
    match error {
        RegistryError::Deposed => LocalStoreError::Deposed,
        RegistryError::Unavailable(detail) => LocalStoreError::Io(io::Error::other(detail)),
    }
}

fn decode_registry(
    bytes: &[u8],
    config: &LocalStoreConfig,
    grants: &dyn GrantPolicyEvaluator,
    root: &Path,
    path: &Path,
) -> Result<(Registry, bool), LocalStoreError> {
    let mut registry: Registry = serde_json::from_slice(bytes).map_err(|error| {
        let fault =
            unsupported_schema(bytes).unwrap_or_else(|| CredentialRegistryFault::MalformedJson {
                line: error.line(),
                column: error.column(),
                category: match error.classify() {
                    serde_json::error::Category::Io => JsonFaultCategory::Io,
                    serde_json::error::Category::Syntax => JsonFaultCategory::Syntax,
                    serde_json::error::Category::Data => JsonFaultCategory::Data,
                    serde_json::error::Category::Eof => JsonFaultCategory::Eof,
                },
            });
        invalid_registry(root, path, fault)
    })?;
    let converted = registry.schema_version == GROUPLESS_SCHEMA_VERSION;
    if converted {
        registry.schema_version = SCHEMA_VERSION;
        registry.groups = registry
            .organizations
            .iter()
            .map(|organization| groups::root_group(&organization.id))
            .collect::<Result<_, _>>()?;
    }
    validate_registry(&registry, config, grants)
        .map_err(|fault| invalid_registry(root, path, fault))?;
    warn_of_unknown_permissions(&registry, grants);
    Ok((registry, converted))
}

fn invalid_registry(root: &Path, path: &Path, fault: CredentialRegistryFault) -> LocalStoreError {
    LocalStoreError::InvalidRegistry {
        path: root.join(path),
        fault,
    }
}

/// The one rule for recorded evidence, applied before every write and on every
/// reopen: each transition satisfies the domain, chains from the previous state
/// of its credential, and ends at the state the registry actually stores.
fn validate_transitions(
    registry: &Registry,
    config: &LocalStoreConfig,
    principals: &HashSet<&String>,
) -> Result<(), CredentialRegistryFault> {
    let invalid = || CredentialRegistryFault::InvalidState(RegistryInvariant::TransitionHistory);
    if registry.transitions.len() > 2 * config.max_credentials {
        return Err(invalid());
    }
    let mut chains: HashMap<&str, Vec<&CredentialTransitionDto>> = HashMap::new();
    let mut previous_revision = 0;
    for (index, transition) in registry.transitions.iter().enumerate() {
        if transition.sequence != index as u64 + 1
            || transition.revision < previous_revision
            || transition.revision > registry.revision
            || transition
                .correlation
                .as_ref()
                .is_some_and(|value| value.trim().is_empty() || value.len() > 200)
        {
            return Err(invalid());
        }
        previous_revision = transition.revision;
        CredentialTransition::try_from(transition.clone()).map_err(|_| invalid())?;
        if let InitiatorDto::Principal { id } = &transition.initiator {
            if !principals.contains(id) {
                return Err(invalid());
            }
        }
        chains
            .entry(transition.credential_id.as_str())
            .or_default()
            .push(transition);
    }
    let issued_revision = |credential_id: &str| {
        chains
            .get(credential_id)
            .and_then(|chain| chain.first())
            .map(|first| first.revision)
    };
    let mut seen = 0;
    for stored in &registry.credentials {
        let chain = chains
            .get(stored.metadata.id.as_str())
            .ok_or_else(invalid)?;
        seen += chain.len();
        let (first, rest) = chain.split_first().ok_or_else(invalid)?;
        let current = domain_credential(&stored.metadata).map_err(|_| invalid())?;
        let origin =
            nessa_auth::application::origin::CredentialOrigin::restore((*first).clone(), &current)
                .map_err(|_| invalid())?;
        if !origin.matches(&current, registry.revision) {
            return Err(invalid());
        }
        if !matches!(first.cause, TransitionCauseDto::Issued { .. }) || rest.len() > 1 {
            return Err(invalid());
        }
        let mut previous = first;
        for transition in rest {
            let TransitionCauseDto::Revoked { cause } = &transition.cause else {
                return Err(invalid());
            };
            if transition.before != Some(previous.after) {
                return Err(invalid());
            }
            if let nessa_auth::application::dto::RevocationCauseDto::Superseded { by, .. } = cause {
                if issued_revision(by) != Some(transition.revision) {
                    return Err(invalid());
                }
            }
            previous = transition;
        }
        if previous.after.issued_at != stored.metadata.issued_at
            || previous.after.expires_at != stored.metadata.expires_at
            || previous.after.revoked_at != stored.metadata.revoked_at
        {
            return Err(invalid());
        }
    }
    // A transition naming a credential the registry does not hold.
    if seen != registry.transitions.len() {
        return Err(invalid());
    }
    Ok(())
}

fn validate_registry(
    registry: &Registry,
    config: &LocalStoreConfig,
    grants: &dyn GrantPolicyEvaluator,
) -> Result<(), CredentialRegistryFault> {
    let known = KnownWords::new(grants);
    if registry.schema_version != SCHEMA_VERSION {
        return Err(CredentialRegistryFault::UnsupportedSchema {
            found: u64::from(registry.schema_version),
            expected: SCHEMA_VERSION,
        });
    }
    if registry.credentials.len() > config.max_credentials
        || registry.issue_receipts.len() > config.max_receipts
        || registry.revoke_receipts.len() > config.max_receipts
        || config
            .validate_pairing_count(registry.pairings.len())
            .is_err()
        || !offers::within_bounds(registry)
    {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::Capacity,
        ));
    }
    if !offers::history_holds(registry) {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::TransitionHistory,
        ));
    }
    if ResourceId::new(&registry.gateway_id).is_err()
        || AudienceId::new(&registry.gateway_id).is_err()
    {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::GatewayIdentity,
        ));
    }
    if registry
        .organizations
        .iter()
        .any(|organization| OrganizationId::new(&organization.id).is_err())
    {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::MembershipBinding,
        ));
    }
    match &registry.owner_membership_id {
        Some(owner_membership_id) => {
            if !registry.memberships.iter().any(|membership| {
                membership.id == *owner_membership_id
                    && membership.role == MembershipRoleDto::Admin
                    && membership.state == MembershipStateDto::Active
            }) {
                return Err(CredentialRegistryFault::InvalidState(
                    RegistryInvariant::OwnerMembership,
                ));
            }
        }
        None => {
            let has_local_owner_issuance = registry.transitions.iter().any(|transition| {
                matches!(
                    transition.cause,
                    TransitionCauseDto::Issued {
                        cause: IssuanceCauseDto::Bootstrap
                            | IssuanceCauseDto::OwnerRecovery
                            | IssuanceCauseDto::SurfaceProvision
                            | IssuanceCauseDto::WindowIssue
                            | IssuanceCauseDto::AppIssue
                    }
                )
            });
            let has_surface_identity = registry
                .principals
                .iter()
                .any(|principal| principal.id.starts_with(SURFACE_PREFIX))
                || registry
                    .memberships
                    .iter()
                    .any(|membership| membership.id.starts_with(SURFACE_PREFIX));
            if registry.organizations.len() != 1 || has_local_owner_issuance || has_surface_identity
            {
                return Err(CredentialRegistryFault::InvalidState(
                    RegistryInvariant::OwnerMembership,
                ));
            }
        }
    }
    let organizations: HashSet<_> = registry
        .organizations
        .iter()
        .map(|value| &value.id)
        .collect();
    let principals: HashSet<_> = registry.principals.iter().map(|value| &value.id).collect();
    validate_transitions(registry, config, &principals)?;
    groups::validate_groups(registry)?;
    people::validate_people(registry)?;
    org_rules::validate_org_rules(registry)?;
    let original_issuance: HashMap<_, _> = registry
        .transitions
        .iter()
        .filter(|transition| matches!(transition.cause, TransitionCauseDto::Issued { .. }))
        .map(|transition| (transition.credential_id.as_str(), transition))
        .collect();
    let memberships: HashSet<_> = registry.memberships.iter().map(|value| &value.id).collect();
    let membership_bindings: HashSet<_> = registry
        .memberships
        .iter()
        .map(|value| (&value.principal_id, &value.organization_id))
        .collect();
    let credentials: HashSet<_> = registry
        .credentials
        .iter()
        .map(|value| &value.metadata.id)
        .collect();
    if organizations.len() != registry.organizations.len()
        || principals.len() != registry.principals.len()
        || memberships.len() != registry.memberships.len()
        || membership_bindings.len() != registry.memberships.len()
        || credentials.len() != registry.credentials.len()
    {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::DuplicateIdentity,
        ));
    }
    if !registry.principals.iter().all(principal_id_matches_kind) {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::PrincipalKind,
        ));
    }
    for membership in &registry.memberships {
        if !principals.contains(&membership.principal_id)
            || !organizations.contains(&membership.organization_id)
            || Membership::try_from(membership.clone()).is_err()
        {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::MembershipBinding,
            ));
        }
    }
    let pairings = registry
        .pairings
        .iter()
        .map(|pairing| pairing.restore(&registry.transitions))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialBinding))?;
    validate_pairing_collection(&pairings)
        .map_err(|_| CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialBinding))?;
    let mut reserved = HashSet::new();
    let mut original_requests = HashSet::new();
    for (stored, record) in registry.pairings.iter().zip(&pairings) {
        pairing::owner_principal(registry, record.intent())
            .map_err(|_| CredentialRegistryFault::InvalidState(RegistryInvariant::PrincipalKind))?;
        if let Some(request) = stored.owner_phone_request().map_err(|_| {
            CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialBinding)
        })? {
            let source = request.source();
            let namespace = (
                source.resource().organization_id().as_str().to_owned(),
                source.owner().as_str().to_owned(),
                source.membership().as_str().to_owned(),
                source.audience().as_str().to_owned(),
                source.credential().as_str().to_owned(),
                *request.id().bytes(),
            );
            let original_issuer = registry
                .credentials
                .iter()
                .find(|entry| entry.metadata.id == source.credential().as_str());
            if record.owner_phone_approval().is_none()
                || !original_requests.insert(namespace)
                || !original_issuer.is_some_and(|issuer| {
                    issuer.metadata.principal_id == source.owner().as_str()
                        && issuer.metadata.organization_id
                            == source.resource().organization_id().as_str()
                        && issuer.metadata.audience_id == source.audience().as_str()
                })
                || !registry.memberships.iter().any(|membership| {
                    membership.id == source.membership().as_str()
                        && membership.principal_id == source.owner().as_str()
                        && membership.organization_id
                            == source.resource().organization_id().as_str()
                })
            {
                return Err(CredentialRegistryFault::InvalidState(
                    RegistryInvariant::CredentialBinding,
                ));
            }
        }
        if let Some(identity) = record.credential() {
            if !reserved.insert(identity) {
                return Err(CredentialRegistryFault::InvalidState(
                    RegistryInvariant::CredentialBinding,
                ));
            }
            let issued = registry
                .credentials
                .iter()
                .find(|entry| entry.metadata.id == identity.as_str());
            let agreement = if stored.was_activated() {
                issued.is_some_and(|credential| {
                    matches!(&credential.verifier,
                        StoredProof::Device(DeviceProofBinding::DevicePairing { invitation, generation })
                        if invitation == stored.id().bytes()
                            && stored.credential_binding_matches(&credential.metadata, *generation, &registry.transitions))
                })
            } else {
                issued.is_none()
            };
            if !agreement {
                return Err(CredentialRegistryFault::InvalidState(
                    RegistryInvariant::CredentialBinding,
                ));
            }
        }
    }
    let app_subjects: HashSet<_> = registry
        .credentials
        .iter()
        .filter(|record| matches!(record.verifier, StoredProof::App(_)))
        .map(|record| &record.metadata.principal_id)
        .collect();
    for credential in &registry.credentials {
        validate_metadata(&credential.metadata).map_err(|_| {
            CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialMetadata)
        })?;
        if credential.metadata.revoked_at.is_none()
            && matches!(
                original_issuance
                    .get(credential.metadata.id.as_str())
                    .map(|record| &record.cause),
                Some(TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::WindowIssue
                })
            )
            && catalogue_membership(registry).map_or(true, |membership| {
                membership.principal_id != credential.metadata.principal_id
                    || membership.organization_id != credential.metadata.organization_id
            })
        {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialBinding,
            ));
        }
        if credential.metadata.audience_id != registry.gateway_id
            || !principals.contains(&credential.metadata.principal_id)
            || !organizations.contains(&credential.metadata.organization_id)
            || !registry.memberships.iter().any(|membership| {
                membership.principal_id == credential.metadata.principal_id
                    && membership.organization_id == credential.metadata.organization_id
            })
        {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialBinding,
            ));
        }
        // The principal is known to exist here, so a kind that does not
        // parse or a grant it may not hold is the metadata's fault.
        let kind = registry
            .principals
            .iter()
            .find(|principal| principal.id == credential.metadata.principal_id)
            .ok_or(LocalStoreError::Corrupt)
            .and_then(principal_kind);
        kind.and_then(|kind| {
            let path = match original_issuance
                .get(credential.metadata.id.as_str())
                .map(|record| &record.cause)
            {
                Some(TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::WebhookIssue,
                }) => IssuePath::WebhookIssue,
                Some(TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::AppIssue,
                }) => IssuePath::AppIssue,
                Some(TransitionCauseDto::Issued { .. }) => IssuePath::StoredOnLoad,
                _ => return Err(LocalStoreError::Corrupt),
            };
            validate_stored_grants(
                &known,
                &credential.metadata,
                kind,
                &registry.gateway_id,
                path,
            )
        })
        .map_err(|_| {
            CredentialRegistryFault::InvalidState(RegistryInvariant::CredentialMetadata)
        })?;
        let app_origin = original_issuance
            .get(credential.metadata.id.as_str())
            .is_some_and(|record| {
                matches!(
                    record.cause,
                    TransitionCauseDto::Issued {
                        cause: IssuanceCauseDto::AppIssue
                    }
                )
            });
        if app_origin != matches!(credential.verifier, StoredProof::App(_))
            || (!app_origin && app_subjects.contains(&credential.metadata.principal_id))
        {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialBinding,
            ));
        }
        let valid_proof = match &credential.verifier {
            StoredProof::App(AppProof::AppBearer { verifier, .. }) => {
                URL_SAFE_NO_PAD
                    .decode(verifier)
                    .is_ok_and(|bytes| bytes.len() == 32)
                    && access_snapshot(registry, credential, None)
                        .and_then(|snapshot| approved_app_binding(registry, credential, &snapshot))
                        .is_ok()
            }
            StoredProof::Bearer(verifier) => URL_SAFE_NO_PAD
                .decode(verifier)
                .is_ok_and(|bytes| bytes.len() == 32),
            StoredProof::External(proof) => {
                registry.external.binds(proof, &credential.metadata.id)
                    && matches!(
                        original_issuance
                            .get(credential.metadata.id.as_str())
                            .map(|record| &record.cause),
                        Some(TransitionCauseDto::Issued {
                            cause: IssuanceCauseDto::ExternalSignIn
                        })
                    )
            }
            StoredProof::Device(DeviceProofBinding::DevicePairing {
                invitation,
                generation,
            }) => registry
                .pairings
                .iter()
                .find(|entry| entry.id().bytes() == invitation)
                .is_some_and(|entry| {
                    entry.credential_binding_matches(
                        &credential.metadata,
                        *generation,
                        &registry.transitions,
                    )
                }),
        };
        if !valid_proof {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialVerifier,
            ));
        }
        validate_principal_kind(registry, credential)?;
    }
    let issue_commands: HashSet<_> = registry
        .issue_receipts
        .iter()
        .map(|receipt| (&receipt.issuer_principal_id, &receipt.request_id))
        .collect();
    let revoke_commands: HashSet<_> = registry
        .revoke_receipts
        .iter()
        .map(|receipt| (&receipt.issuer_principal_id, &receipt.request_id))
        .collect();
    let mut issue_by_credential: HashMap<&str, (usize, &IssueReceipt)> = HashMap::new();
    for receipt in &registry.issue_receipts {
        issue_by_credential
            .entry(receipt.credential_id.as_str())
            .and_modify(|entry| entry.0 += 1)
            .or_insert((1, receipt));
    }
    // Only the newly distinguished webhook path promises this command shape.
    // Ordinary historical actor/correlation facts retain their existing meaning.
    if original_issuance.values().any(|original| {
        matches!(original.cause, TransitionCauseDto::Issued { cause: IssuanceCauseDto::WebhookIssue })
            && !issue_by_credential.get(original.credential_id.as_str()).is_some_and(|(count, receipt)| *count == 1
                && original.correlation.as_deref() == Some(receipt.request_id.as_str())
                && matches!(&original.initiator, InitiatorDto::Principal { id } if id == &receipt.issuer_principal_id))
    }) {
        return Err(CredentialRegistryFault::InvalidState(RegistryInvariant::CommandReceipt));
    }
    if issue_commands.len() != registry.issue_receipts.len()
        || revoke_commands.len() != registry.revoke_receipts.len()
        || registry.issue_receipts.iter().any(|receipt| {
            !principals.contains(&receipt.issuer_principal_id)
                || !credentials.contains(&receipt.credential_id)
        })
        || registry.revoke_receipts.iter().any(|receipt| {
            !principals.contains(&receipt.issuer_principal_id)
                || !credentials.contains(&receipt.credential_id)
        })
    {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::CommandReceipt,
        ));
    }
    Ok(())
}

/// Whether a principal's id and kind agree: an id with the gateway prefix is
/// a gateway's, and a gateway's id has it. A principal of another kind can
/// then never be mistaken for a peer by its id, or a peer for anything else.
fn principal_id_matches_kind(principal: &PrincipalInputDto) -> bool {
    !principal.id.starts_with(ORG_SUBJECT_PREFIX)
        && principal.id.starts_with(PEER_PRINCIPAL_PREFIX)
            == (principal.kind == PrincipalKindDto::Gateway)
}

fn validate_principal_kind(
    registry: &Registry,
    credential: &StoredCredential,
) -> Result<(), CredentialRegistryFault> {
    let metadata = &credential.metadata;
    let kind = registry
        .principals
        .iter()
        .find(|principal| principal.id == metadata.principal_id)
        .and_then(|principal| Principal::try_from(principal.clone()).ok())
        .map(|principal| principal.kind())
        .ok_or(CredentialRegistryFault::InvalidState(
            RegistryInvariant::CredentialBinding,
        ))?;
    let gateway = kind == PrincipalKind::Gateway;
    if let StoredProof::Device(DeviceProofBinding::DevicePairing { invitation, .. }) =
        &credential.verifier
    {
        let class = registry
            .pairings
            .iter()
            .find(|pairing| pairing.id().bytes() == invitation)
            .map(StoredPairing::class)
            .ok_or(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialBinding,
            ))?;
        if class.is_peer() != gateway {
            return Err(CredentialRegistryFault::InvalidState(
                RegistryInvariant::CredentialBinding,
            ));
        }
    }
    if !gateway {
        return Ok(());
    }
    if !matches!(credential.verifier, StoredProof::Device(_)) {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::CredentialVerifier,
        ));
    }
    if registry.memberships.iter().any(|membership| {
        membership.principal_id == metadata.principal_id
            && membership.role != MembershipRoleDto::Member
    }) {
        return Err(CredentialRegistryFault::InvalidState(
            RegistryInvariant::MembershipBinding,
        ));
    }
    Ok(())
}

/// The retained registry histories own the one credential identity namespace.
/// A terminal Stage keeps its identity until an explicit history-removal contract exists.
fn reserved_credential_id(credential: &str) -> bool {
    credential.starts_with(nessa_auth::application::session::GUEST_CREDENTIAL_PREFIX)
        || credential.starts_with(nessa_auth::application::session::VISITOR_CREDENTIAL_PREFIX)
}

fn credential_identity_available(
    registry: &Registry,
    credential: &str,
    own_pairing: Option<InvitationId>,
) -> Result<bool, PairingError> {
    if reserved_credential_id(credential)
        || registry
            .credentials
            .iter()
            .any(|entry| entry.metadata.id == credential)
    {
        return Ok(false);
    }
    for entry in &registry.pairings {
        if Some(entry.id()) != own_pairing
            && entry
                .restore(&registry.transitions)?
                .credential()
                .is_some_and(|id| id.as_str() == credential)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The record checks of an issue over `path`. Who may be issued a credential
/// on that path is the policy's (`validate_recipient`); a membership being
/// active is the record's own invariant, so a credential is never born
/// unusable.
fn validate_issue(
    grants: &dyn GrantPolicyEvaluator,
    registry: &Registry,
    request: &IssueCredentialRequest,
    path: IssuePath,
) -> Result<(), LocalStoreError> {
    // A peer gateway's id prefix is reserved, whatever kind a request claims:
    // the kind itself is refused by the policy.
    if request.audience_id != registry.gateway_id
        || request.principal.id.starts_with(PEER_PRINCIPAL_PREFIX)
        || request.principal.id.starts_with(ORG_SUBJECT_PREFIX)
        || (!matches!(path, IssuePath::SurfaceProvision | IssuePath::Window)
            && (request.principal.id.starts_with(SURFACE_PREFIX)
                || request.membership.id.starts_with(SURFACE_PREFIX)))
        || request.request_id.trim().is_empty()
        || request.request_id.len() > 200
        || request.issuer_principal_id.trim().is_empty()
        || !registry
            .principals
            .iter()
            .any(|principal| principal.id == request.issuer_principal_id)
        || !registry
            .organizations
            .iter()
            .any(|organization| organization.id == request.membership.organization_id)
        || request.membership.principal_id != request.principal.id
        || request.membership.state != MembershipStateDto::Active
        || request
            .grants
            .iter()
            .any(|grant| grant.resource.organization_id != request.membership.organization_id)
        || !credential_identity_available(registry, &request.credential_id, None)
            .map_err(|_| LocalStoreError::Corrupt)?
    {
        return Err(LocalStoreError::Conflict);
    }
    if let Some(principal) = registry
        .principals
        .iter()
        .find(|p| p.id == request.principal.id)
    {
        if !people::same_principal(principal, &request.principal) {
            return Err(LocalStoreError::Conflict);
        }
    }
    if let Some(membership) = registry
        .memberships
        .iter()
        .find(|m| m.id == request.membership.id)
    {
        if membership != &request.membership
            && !(path == IssuePath::SurfaceProvision
                && registry.owner_membership_id.as_deref() != Some(membership.id.as_str())
                && membership.principal_id == request.membership.principal_id
                && membership.organization_id == request.membership.organization_id)
        {
            return Err(LocalStoreError::Conflict);
        }
    }
    if registry.memberships.iter().any(|membership| {
        membership.principal_id == request.membership.principal_id
            && membership.organization_id == request.membership.organization_id
            && membership.id != request.membership.id
    }) {
        return Err(LocalStoreError::Conflict);
    }
    validate_recipient(
        grants,
        principal_kind(&request.principal)?,
        &request.membership,
        &registry.gateway_id,
        path,
    )
}

/// Whether `grants` lets a credential be issued by `path` to a principal of
/// `kind` with `membership` ([`GrantPolicyEvaluator::may_issue`]). A refusal
/// and an unavailable policy are both `Conflict`: nothing is issued on an
/// answer that is not Allow.
fn validate_recipient(
    grants: &dyn GrantPolicyEvaluator,
    kind: PrincipalKind,
    membership: &MembershipInputDto,
    gateway_id: &str,
    path: IssuePath,
) -> Result<(), LocalStoreError> {
    let role = match membership.role {
        MembershipRoleDto::Admin => MembershipRole::Admin,
        MembershipRoleDto::Member => MembershipRole::Member,
    };
    let gateway = Resource::new(
        OrganizationId::new(membership.organization_id.clone())
            .map_err(|_| LocalStoreError::Conflict)?,
        ResourceId::new(gateway_id.to_owned()).map_err(|_| LocalStoreError::Conflict)?,
    );
    if grants.may_issue(kind, role, &gateway, path) != Ok(Decision::Allow) {
        return Err(LocalStoreError::Conflict);
    }
    Ok(())
}

/// The kind of a principal as the registry stores it; `Conflict` when it
/// does not parse.
fn principal_kind(principal: &PrincipalInputDto) -> Result<PrincipalKind, LocalStoreError> {
    Principal::try_from(principal.clone())
        .map(|principal| principal.kind())
        .map_err(|_| LocalStoreError::Conflict)
}

/// The grants a credential may carry: at least one, each on this gateway, and
/// each one `grants` lets its principal's kind hold when it comes in by
/// `path` ([`GrantPolicyEvaluator::may_hold`]). Every issuing path and the
/// stored registry ask this one check; which actions exist and who may hold
/// them on which path is the policy's, not this function's.
fn validate_grants(
    grants: &dyn GrantPolicyEvaluator,
    metadata: &CredentialMetadataDto,
    kind: PrincipalKind,
    gateway_id: &str,
    path: IssuePath,
) -> Result<(), LocalStoreError> {
    let credential = domain_credential(metadata)?;
    if credential.grants().is_empty() {
        return Err(LocalStoreError::Conflict);
    }
    // A refusal and an unavailable policy are both a grant this credential
    // may not carry: nothing is issued or kept on an answer that is not Allow.
    if credential.grants().iter().any(|grant| {
        grant.resource().id().as_str() != gateway_id
            || grants.may_hold(kind, grant, path) != Ok(Decision::Allow)
    }) {
        return Err(LocalStoreError::Conflict);
    }
    Ok(())
}

struct KnownWords<'a> {
    grants: &'a dyn GrantPolicyEvaluator,
    unknown: RefCell<BTreeMap<String, bool>>,
}

impl<'a> KnownWords<'a> {
    fn new(grants: &'a dyn GrantPolicyEvaluator) -> Self {
        Self {
            grants,
            unknown: RefCell::default(),
        }
    }

    fn lacks(&self, grant: &Grant) -> bool {
        *self
            .unknown
            .borrow_mut()
            .entry(grant.action().as_str().to_owned())
            .or_insert_with(|| self.grants.knows(grant) == Ok(false))
    }

    fn unknown_in(
        &self,
        metadata: &CredentialMetadataDto,
    ) -> Result<BTreeSet<String>, LocalStoreError> {
        Ok(domain_credential(metadata)?
            .grants()
            .iter()
            .filter(|grant| self.lacks(grant))
            .map(|grant| grant.action().as_str().to_owned())
            .collect())
    }
}

fn is_outdated(registry: &Registry, entry: &StoredCredential, known: &KnownWords) -> bool {
    if let StoredProof::Device(DeviceProofBinding::DevicePairing { invitation, .. }) =
        &entry.verifier
    {
        return registry
            .pairings
            .iter()
            .find(|pairing| pairing.id().bytes() == invitation)
            .and_then(|pairing| Some((pairing, pairing.restore(&registry.transitions).ok()?)))
            .is_none_or(|(pairing, record)| {
                !pairing.still_given(record.intent(), &entry.metadata)
            });
    }
    domain_credential(&entry.metadata)
        .is_ok_and(|credential| credential.grants().iter().all(|grant| known.lacks(grant)))
}

fn validate_stored_grants(
    known: &KnownWords,
    metadata: &CredentialMetadataDto,
    kind: PrincipalKind,
    gateway_id: &str,
    path: IssuePath,
) -> Result<(), LocalStoreError> {
    let credential = domain_credential(metadata)?;
    if credential.grants().is_empty() {
        return Err(LocalStoreError::Conflict);
    }
    for grant in credential.grants() {
        let kept = grant.resource().id().as_str() == gateway_id
            && (known.grants.may_hold(kind, grant, path) == Ok(Decision::Allow)
                || known.lacks(grant));
        if !kept {
            return Err(LocalStoreError::Conflict);
        }
    }
    Ok(())
}

fn warn_of_unknown_permissions(registry: &Registry, grants: &dyn GrantPolicyEvaluator) {
    let known = KnownWords::new(grants);
    let holders: BTreeMap<&str, BTreeSet<String>> = registry
        .credentials
        .iter()
        .map(|entry| &entry.metadata)
        .filter(|metadata| metadata.revoked_at.is_none())
        .filter_map(|metadata| Some((metadata.id.as_str(), known.unknown_in(metadata).ok()?)))
        .filter(|(_, unknown)| !unknown.is_empty())
        .collect();
    if !holders.is_empty() {
        tracing::warn!(
            credentials = ?holders,
            "stored credentials hold permissions this gateway does not know; they allow nothing"
        );
    }
}

fn issue_fingerprint(
    request: &IssueCredentialRequest,
    app: Option<&StoredAppScope>,
) -> Result<String, LocalStoreError> {
    let mut value = serde_json::json!({
        "principal": request.principal,
        "membership": request.membership,
        "audienceId": request.audience_id,
        "expiresAt": request.expires_at,
        "grants": request.grants,
    });
    // The issuing use case is part of command identity. Ordinary product
    // issuance has no additional purpose restriction; the webhook use case
    // cannot replay its receipt (or bypass its Cedar path) as product issuance.
    if request.purpose == CredentialIssuePurpose::Webhook {
        value["purpose"] = serde_json::json!("webhook");
    }
    if let Some(app) = app {
        value["approvedApp"] = serde_json::to_value(app).map_err(|_| LocalStoreError::Corrupt)?;
        value["approvedAppCredentialId"] = serde_json::json!(request.credential_id);
    }
    let bytes = serde_json::to_vec(&value).map_err(|_| LocalStoreError::Corrupt)?;
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
}

fn private_open(root: &Path, path: &Path, create: bool) -> Result<File, LocalStoreError> {
    nessa_local_storage::open_beneath(
        root,
        path,
        if create {
            nessa_local_storage::OpenMode::OpenOrCreate
        } else {
            nessa_local_storage::OpenMode::ReadWrite
        },
    )
    .map_err(|error| {
        if unsafe_storage_error(&error) {
            LocalStoreError::Corrupt
        } else {
            LocalStoreError::Io(error)
        }
    })
}

fn authoritative_open(
    root: &Path,
    path: &Path,
    create: bool,
    role: CredentialRegistryStorageRole,
) -> Result<File, LocalStoreError> {
    nessa_local_storage::open_beneath(
        root,
        path,
        if create {
            nessa_local_storage::OpenMode::OpenOrCreate
        } else {
            nessa_local_storage::OpenMode::ReadWrite
        },
    )
    .map_err(|error| {
        if unsafe_storage_error(&error) {
            invalid_registry(root, path, CredentialRegistryFault::UnsafeStorage(role))
        } else {
            LocalStoreError::Io(error)
        }
    })
}

fn unsafe_storage_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::PermissionDenied || nessa_local_storage::is_unsafe_file(error)
}
fn set_private_directory(path: &Path) -> Result<(), LocalStoreError> {
    Ok(nessa_local_storage::verify_directory(path)?)
}
fn create_private_directory(root: &Path, path: &Path) -> Result<(), LocalStoreError> {
    Ok(nessa_local_storage::create_directory_beneath(root, path)?)
}
fn sync_directory_beneath(root: &Path, path: &Path) -> Result<(), LocalStoreError> {
    Ok(nessa_local_storage::sync_directory_beneath(root, path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::application::identity_verifier::{
        Admission, Admitted, ExternalIdentity, ExternalMembers, ExternalProfile, ExternalRole,
        MembershipSource,
    };
    use nessa_deployment::infrastructure::MemoryRegistry;

    #[test]
    fn an_org_qualified_id_is_never_a_registry_principal() {
        for kind in [
            PrincipalKindDto::Human,
            PrincipalKindDto::Integration,
            PrincipalKindDto::Agent,
            PrincipalKindDto::Gateway,
        ] {
            assert!(!principal_id_matches_kind(&PrincipalInputDto {
                id: "org:acme/kai".to_owned(),
                kind,
                display_name: None,
            }));
        }
        assert!(principal_id_matches_kind(&PrincipalInputDto {
            id: "kai".to_owned(),
            kind: PrincipalKindDto::Human,
            display_name: None,
        }));
    }

    #[test]
    fn a_guest_credential_id_is_never_issued() {
        assert!(reserved_credential_id("guest:abcd"));
        assert!(!reserved_credential_id("phone"));
    }
    use crate::cedar::CedarPolicyEvaluator;
    use nessa_auth::{
        application::dto::{
            CredentialGrantDto, CredentialLifecycleDto, IssuanceCauseDto, PrincipalKindDto,
            ResourceDto, RevocationCauseDto, SupersessionDto,
        },
        domain::AudienceId,
    };
    use nessa_auth::{
        application::{
            pairing::{AuthorizePairing, OwnerDecision, PairingStore, PairingStoreError},
            ports::Clock,
            session::AuthenticateSession,
        },
        domain::{
            pairing::{
                ConsentClass, ConsentIntent, ConsentIntentId, InvitationId, PairingPhase,
                PairingPolicy, PairingRecord,
            },
            MembershipId, MembershipRole, OrganizationId, Resource, ResourceId,
        },
    };
    use std::{
        fs,
        future::Future,
        task::{Context, Poll, Waker},
    };

    pub(super) fn ready<T>(future: impl Future<Output = T>) -> T {
        let waker = Waker::noop();
        match std::pin::pin!(future).poll(&mut Context::from_waker(waker)) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("local adapter unexpectedly yielded"),
        }
    }

    #[tokio::test]
    async fn effect_hold_fences_revocation_and_reads_the_committed_replacement() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let id = CredentialId::new("owner-credential").unwrap();
        let hold = ready(store.hold(&id)).unwrap();
        assert_eq!(
            store.principal_kind("owner").unwrap(),
            Some(PrincipalKind::Human)
        );
        assert_eq!(store.identity().unwrap().gateway_id, "gateway-1");
        let request = RevokeCredentialRequest {
            request_id: "revoke-held".into(),
            issuer_principal_id: "owner".into(),
            credential_id: id.as_str().into(),
            revoked_at: 120,
        };
        assert!(matches!(
            store.revoke_sync(request.clone()),
            Err(LocalStoreError::Locked)
        ));
        let mut revoke = store.revoke(request);
        assert!(matches!(
            revoke
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        assert_eq!(
            ready(store.read(&id)).unwrap().credential.revoked_at(),
            None
        );
        drop(hold);
        assert!(matches!(
            revoke
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(Ok(_))
        ));
        assert_eq!(
            ready(store.hold(&id))
                .unwrap()
                .snapshot
                .credential
                .revoked_at(),
            Some(120)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn every_write_waits_for_a_held_registry_instead_of_refusing() {
        let root = tempfile::tempdir().unwrap();
        let store = Arc::new(open_store(root.path().join("auth/credentials.v1.json")).unwrap());
        store.bootstrap(bootstrap()).unwrap();
        let steady = ready(nessa_auth::application::ports::RegistryFence::steady(
            &*store,
        ))
        .unwrap();
        let blocking = {
            let store = Arc::clone(&store);
            std::thread::spawn(move || store.issue_sync(member_issue("issue-held", "held-sync")))
        };
        let waiting = {
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                CredentialAdmin::issue(&*store, member_issue("issue-held-port", "held-port")).await
            })
        };
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!blocking.is_finished(), "a blocking write did not wait");
        assert!(!waiting.is_finished(), "an async write did not wait");
        drop(steady);
        assert!(matches!(
            blocking.join().unwrap(),
            Ok(IssueCredentialOutcome::Issued { .. })
        ));
        assert!(matches!(
            waiting.await.unwrap(),
            Ok(IssueCredentialOutcome::Issued { .. })
        ));
    }

    #[test]
    fn only_the_slot_takes_the_registry_for_writing() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/local");
        let mut files = vec![root.join("registry.rs")];
        let mut directories = vec![root.join("registry")];
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    directories.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    files.push(path);
                }
            }
        }
        let mut takes = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for (number, line) in text.lines().enumerate() {
                if line.contains(concat!(".admission).", "write_owned"))
                    || line.contains(concat!(".admission).", "try_write_owned"))
                    || (line.contains(concat!("fenced", "_slot(")) && !line.contains("unfenced"))
                {
                    takes.push(format!("{}:{}", file.display(), number + 1));
                }
            }
        }
        assert_eq!(
            takes.len(),
            6,
            "the registry is taken for writing at {takes:#?}"
        );
    }

    #[test]
    fn async_ports_take_the_registry_by_waiting() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/local");
        let mut files = vec![root.join("registry.rs")];
        let mut directories = vec![root.join("registry")];
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    directories.push(path);
                } else if path.extension().is_some_and(|extension| extension == "rs") {
                    files.push(path);
                }
            }
        }
        let blocking = [
            ".slot()",
            ".mutation_registry()",
            "issue_sync(",
            "revoke_sync(",
            "issue_internal(",
            "commit_pairing(",
            "commit_authorized_pairing(",
        ];
        let mut blocked = Vec::new();
        for file in files {
            if file.to_string_lossy().ends_with("tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let source = text.split("#[cfg(test)]").next().unwrap();
            let mut depth: Option<i64> = None;
            for (number, line) in source.lines().enumerate() {
                if depth.is_none()
                    && (line.contains("async fn ")
                        || line.contains("async move")
                        || line.contains("async {"))
                {
                    depth = Some(0);
                }
                if let Some(open) = depth.as_mut() {
                    if blocking.iter().any(|call| line.contains(call)) {
                        blocked.push(format!("{}:{}", file.display(), number + 1));
                    }
                    *open += line.matches('{').count() as i64 - line.matches('}').count() as i64;
                    if *open <= 0 && line.contains('}') {
                        depth = None;
                    }
                }
            }
        }
        assert!(
            blocked.is_empty(),
            "an async port blocks on the registry at {blocked:#?}"
        );
    }

    #[test]
    fn effect_hold_retains_the_physical_registry_owner() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let id = CredentialId::new("owner-credential").unwrap();
        let hold = ready(store.hold(&id)).unwrap();
        drop(store);
        assert!(matches!(open_store(&path), Err(LocalStoreError::Locked)));
        drop(hold);
        assert!(open_store(&path).is_ok());
    }

    fn trusted_root(path: &Path) -> (&Path, &Path) {
        let root = path.parent().unwrap();
        if fs::symlink_metadata(root).is_err() {
            nessa_local_storage::create_directory(root).unwrap();
        }
        (root, path.strip_prefix(root).unwrap())
    }

    pub(super) fn open_store(path: impl AsRef<Path>) -> Result<SignInStore, LocalStoreError> {
        let path = path.as_ref();
        let (root, relative) = trusted_root(path);
        RegistryFile::open(
            root,
            relative,
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .map(|file| SignInStore::new(std::sync::Arc::new(file)))
    }

    pub(super) fn open_store_with_config(
        path: impl AsRef<Path>,
        config: LocalStoreConfig,
    ) -> Result<SignInStore, LocalStoreError> {
        let path = path.as_ref();
        let (root, relative) = trusted_root(path);
        RegistryFile::open_with_config(
            root,
            relative,
            config,
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .map(|file| SignInStore::new(std::sync::Arc::new(file)))
    }

    #[cfg(windows)]
    #[test]
    fn inherited_temp_root_is_rejected_while_a_protected_child_is_accepted() {
        let temporary = tempfile::tempdir().unwrap();
        assert!(RegistryFile::open(
            temporary.path(),
            "credentials.v1.json",
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap())
        )
        .is_err());

        let trusted = temporary.path().join("trusted");
        nessa_local_storage::create_directory(&trusted).unwrap();
        assert!(RegistryFile::open(
            &trusted,
            "credentials.v1.json",
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap())
        )
        .is_ok());
    }

    pub(super) fn grant(org: &str, action: &str) -> CredentialGrantDto {
        CredentialGrantDto {
            action: action.into(),
            resource: ResourceDto {
                organization_id: org.into(),
                id: "gateway-1".into(),
            },
        }
    }

    pub(super) fn bootstrap() -> BootstrapRequest {
        BootstrapRequest {
            gateway_id: "gateway-1".into(),
            organization: OrganizationInputDto { id: "org-1".into() },
            principal: PrincipalInputDto {
                id: "owner".into(),
                kind: PrincipalKindDto::Human,
                display_name: Some("Ada".to_owned()),
            },
            membership: MembershipInputDto {
                id: "owner-membership".into(),
                principal_id: "owner".into(),
                organization_id: "org-1".into(),
                role: MembershipRoleDto::Admin,
                state: MembershipStateDto::Active,
            },
            credential_id: "owner-credential".into(),
            issued_at: 100,
            expires_at: Some(200),
            grants: nessa_types::permissions::MANAGE
                .map(|action| grant("org-1", action))
                .to_vec(),
        }
    }

    #[test]
    fn pairing_commit_is_revision_conditional_and_preserves_bearer_identity() {
        struct Time(u64);
        impl Clock for Time {
            fn unix_milliseconds(&self) -> u64 {
                self.0
            }
        }
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("pairing/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let mut request = bootstrap();
        request
            .grants
            .extend(nessa_types::permissions::PAIRED_READER.map(|action| grant("org-1", action)));
        let bootstrap = store.bootstrap(request).unwrap();
        let clock = Time(110_000);
        let audience = AudienceId::new("gateway-1").unwrap();
        let session = ready(
            AuthenticateSession {
                policy: &crate::cedar::CedarPolicyEvaluator::new().unwrap(),
                verifier: &store,
                access: &store,
                clock: &clock,
            }
            .execute(&bootstrap.evidence, &audience),
        )
        .unwrap();
        let gateway = Resource::new(
            OrganizationId::new("org-1").unwrap(),
            ResourceId::new("gateway-1").unwrap(),
        );
        let intent = ConsentIntent::new(
            ConsentIntentId::new([2; 16]),
            1,
            audience.clone(),
            PrincipalId::new("owner").unwrap(),
            MembershipId::new("owner-membership").unwrap(),
            gateway.clone(),
            ConsentClass::DeviceRead,
        )
        .unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let authorize = AuthorizePairing {
            access: &store,
            policy: &policy,
            clock: &clock,
        };
        let admission = ready(authorize.execute(&session, &intent, &gateway)).unwrap();
        let devices = DeviceStore::new(Arc::clone(store.file()));
        let record = PairingRecord::new(
            InvitationId::new([1; 16]),
            intent.clone(),
            110_000,
            PairingPolicy::initial(),
        )
        .unwrap();
        assert_eq!(
            ready(devices.create_pairing(&record, &admission, &clock)).unwrap(),
            record
        );
        assert_eq!(
            ready(devices.decide_pairing(record.id(), OwnerDecision::Cancel, &admission, &clock))
                .unwrap_err(),
            PairingStoreError::StaleRevision
        );
        let admission = ready(authorize.execute(&session, &intent, &gateway)).unwrap();
        let terminal =
            ready(devices.decide_pairing(record.id(), OwnerDecision::Cancel, &admission, &clock))
                .unwrap();
        assert_eq!(terminal.phase(), PairingPhase::Terminal);
        assert!(ready(store.verify(&bootstrap.evidence, &audience)).is_ok());
        drop(devices);
        drop(store);
        let reopened = open_store(&path).unwrap();
        let reopened_devices = DeviceStore::new(Arc::clone(reopened.file()));
        assert_eq!(
            reopened_devices.read_pairing(record.id()).unwrap(),
            terminal
        );
        assert!(ready(reopened.verify(&bootstrap.evidence, &audience)).is_ok());
        let bytes: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(bytes["credentials"][0]["verifier"].is_string());
        assert_eq!(bytes["schemaVersion"], SCHEMA_VERSION);
    }

    #[test]
    fn configured_limits_apply_to_mutations_reopen_and_independent_stores() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("limited/credentials.v1.json");
        let small = LocalStoreConfig {
            max_credentials: 1,
            ..LocalStoreConfig::default()
        };
        let larger = LocalStoreConfig {
            max_credentials: 2,
            ..small
        };
        let store = open_store_with_config(&path, small).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        assert!(matches!(
            store.recover_owner("next".into(), &["organization.manage"], 110, None),
            Err(LocalStoreError::Capacity)
        ));
        drop(store);
        let store = open_store_with_config(&path, larger).unwrap();
        store
            .recover_owner("next".into(), &["organization.manage"], 110, None)
            .unwrap();
        drop(store);
        assert!(open_store_with_config(&path, small).is_err());
        assert!(open_store_with_config(&path, larger).is_ok());
        let independent = open_store(root.path().join("other/credentials.v1.json")).unwrap();
        independent.bootstrap(bootstrap()).unwrap();
        independent
            .recover_owner("next".into(), &["organization.manage"], 110, None)
            .unwrap();
        let tiny = LocalStoreConfig {
            max_registry_bytes: 16,
            ..LocalStoreConfig::default()
        };
        let tiny_store =
            open_store_with_config(root.path().join("tiny/credentials.v1.json"), tiny).unwrap();
        assert!(matches!(
            tiny_store.bootstrap(bootstrap()),
            Err(LocalStoreError::Capacity)
        ));
        assert!(!tiny_store.is_initialized());
    }

    #[test]
    fn bootstrap_is_explicit_private_and_exclusively_locked() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        assert!(!store.is_initialized());
        let outcome = store.bootstrap(bootstrap()).unwrap();
        let error = match open_store(&path) {
            Ok(_) => panic!("a second store acquired the exclusive registry lock"),
            Err(error) => error,
        };
        assert!(
            matches!(error, LocalStoreError::Locked),
            "unexpected lock error: {error:?}"
        );
        let json = fs::read_to_string(&path).unwrap();
        let token = std::str::from_utf8(outcome.evidence.expose_bytes()).unwrap();
        assert!(!json.contains(token));
        assert!(!json.contains("nessa_v1"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    fn open_shared(
        root: &Path,
        store: &std::sync::Arc<nessa_deployment::infrastructure::MemoryRegistry>,
        epoch: u64,
    ) -> Result<SignInStore, LocalStoreError> {
        RegistryFile::open_shared(
            root,
            store.clone(),
            Epoch::new(epoch).unwrap(),
            LocalStoreConfig::default(),
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .map(|file| SignInStore::new(std::sync::Arc::new(file)))
    }

    #[test]
    fn a_shared_registry_is_read_by_the_next_leader_and_closed_to_the_last() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        let marker = namespace.join("registry");
        let (root, _) = trusted_root(&marker);
        let shared = std::sync::Arc::new(nessa_deployment::infrastructure::MemoryRegistry::new());
        let first = open_shared(root, &shared, 1).unwrap();
        assert!(!first.is_initialized());
        let outcome = first.bootstrap(bootstrap()).unwrap();
        let token = outcome.evidence.expose_bytes().to_vec();
        assert!(
            std::fs::read_dir(root).unwrap().next().is_none(),
            "a shared registry writes nothing to disk"
        );

        let next = open_shared(root, &shared, 2).unwrap();
        assert_eq!(next.gateway_id().unwrap(), first.gateway_id().unwrap());
        let audience = AudienceId::new("gateway-1").unwrap();
        assert!(
            ready(next.verify(&CredentialEvidence::new(token.clone()).unwrap(), &audience)).is_ok()
        );

        let late = first.revoke_sync(RevokeCredentialRequest {
            request_id: "revoke-late".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "owner-credential".into(),
            revoked_at: 150,
        });
        assert!(matches!(late, Err(LocalStoreError::Deposed)), "{late:?}");
        assert!(
            ready(next.verify(&CredentialEvidence::new(token).unwrap(), &audience)).is_ok(),
            "the deposed leader's revoke did not land"
        );
        assert!(
            first
                .revoke_sync(RevokeCredentialRequest {
                    request_id: "revoke-again".into(),
                    issuer_principal_id: "owner".into(),
                    credential_id: "owner-credential".into(),
                    revoked_at: 151,
                })
                .is_err(),
            "a deposed store stays closed"
        );
        assert!(matches!(
            open_shared(root, &shared, 1),
            Err(LocalStoreError::Deposed)
        ));
    }

    #[test]
    fn hosted_bootstrap_initializes_without_local_owner_and_persists_across_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        let marker = namespace.join("registry");
        let (root, _) = trusted_root(&marker);
        let shared = Arc::new(MemoryRegistry::new());
        let first = open_shared(root, &shared, 1).unwrap();
        assert!(!first.is_initialized());
        let identity = first
            .bootstrap_hosted(HostedBootstrapRequest {
                gateway_id: "hosted-gw-1".into(),
                organization: OrganizationInputDto {
                    id: "hosted-org-1".into(),
                },
            })
            .unwrap();
        assert_eq!(identity.gateway_id, "hosted-gw-1");
        assert_eq!(identity.organization_ids, vec!["hosted-org-1".to_owned()]);
        assert_eq!(identity.revision, 1);
        assert!(matches!(
            first.bootstrap_hosted(HostedBootstrapRequest {
                gateway_id: "hosted-gw-2".into(),
                organization: OrganizationInputDto {
                    id: "hosted-org-2".into(),
                },
            }),
            Err(LocalStoreError::AlreadyInitialized)
        ));
        assert!(matches!(
            first.personal_owner(),
            Err(LocalStoreError::NotInitialized)
        ));
        assert!(matches!(
            first.catalogue_owner(),
            Err(LocalStoreError::NotInitialized)
        ));
        assert!(matches!(
            first.recover_owner("c".into(), &["organization.manage"], 100, None),
            Err(LocalStoreError::Conflict)
        ));
        assert!(matches!(
            first.provision_surface(
                "nessa-panel",
                "req-1".into(),
                "cred-1".into(),
                vec!["machines.read".into(), "agents.read".into()],
                100,
                None,
            ),
            Err(LocalStoreError::Conflict)
        ));
        assert!(
            fs::read_dir(root).unwrap().next().is_none(),
            "a shared hosted registry writes nothing to disk"
        );

        let next = open_shared(root, &shared, 2).unwrap();
        assert_eq!(next.identity().unwrap(), identity);
        let next_people = PeopleStore::new(Arc::clone(next.file()));
        let admitted = ready(<PeopleStore as ExternalMembers>::admit(
            &next_people,
            &ExternalIdentity {
                issuer: "https://idp.example".into(),
                subject: "alice-sub".into(),
                organization: "hosted-org-1".into(),
                role: ExternalRole::Admin,
                issued_at: 100,
                expires_at: 900,
                profile: ExternalProfile {
                    display_name: Some("Alice".into()),
                    email: Some("alice@example.com".into()),
                },
            },
            &AudienceId::new("hosted-gw-1").unwrap(),
            &Admission {
                source: MembershipSource::Token,
                epoch: 2,
                at: 100,
                enterprise_person: None,
            },
        ))
        .unwrap();
        let Admitted::Credential(credential_id) = admitted else {
            panic!("expected hosted admission credential, got {admitted:?}");
        };
        let snapshot = ready(next.read(&credential_id)).unwrap();
        assert_eq!(
            snapshot.credential.organization_id().as_str(),
            "hosted-org-1"
        );
    }

    #[test]
    fn hosted_bootstrap_rejects_invalid_gateway_or_organization_ids() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let oversized = "x".repeat(257);
        for bad in ["", " padded ", "bad\nid", oversized.as_str()] {
            assert!(matches!(
                store.bootstrap_hosted(HostedBootstrapRequest {
                    gateway_id: bad.into(),
                    organization: OrganizationInputDto {
                        id: "hosted-org-1".into(),
                    },
                }),
                Err(LocalStoreError::Conflict)
            ));
            assert!(matches!(
                store.bootstrap_hosted(HostedBootstrapRequest {
                    gateway_id: "hosted-gw-1".into(),
                    organization: OrganizationInputDto { id: bad.into() },
                }),
                Err(LocalStoreError::Conflict)
            ));
            assert!(!store.is_initialized());
        }
    }

    #[test]
    fn hosted_bootstrap_on_deposed_shared_store_returns_deposed() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        let marker = namespace.join("registry");
        let (root, _) = trusted_root(&marker);
        let shared = Arc::new(MemoryRegistry::new());
        let first = open_shared(root, &shared, 1).unwrap();
        let _second = open_shared(root, &shared, 2).unwrap();
        let outcome = first.bootstrap_hosted(HostedBootstrapRequest {
            gateway_id: "hosted-gw-1".into(),
            organization: OrganizationInputDto {
                id: "hosted-org-1".into(),
            },
        });
        assert!(
            matches!(outcome, Err(LocalStoreError::Deposed)),
            "{outcome:?}"
        );
    }

    #[test]
    fn stripping_or_nulling_owner_membership_from_local_registry_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        drop(store);
        let original: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for mutation in ["remove", "null", "empty"] {
            let mut parsed = original.clone();
            match mutation {
                "remove" => {
                    parsed.as_object_mut().unwrap().remove("ownerMembershipId");
                }
                "null" => {
                    parsed["ownerMembershipId"] = serde_json::Value::Null;
                }
                "empty" => {
                    parsed["ownerMembershipId"] = serde_json::json!("");
                }
                _ => unreachable!(),
            }
            fs::write(&path, serde_json::to_vec(&parsed).unwrap()).unwrap();
            assert!(
                matches!(
                    open_store(&path),
                    Err(LocalStoreError::InvalidRegistry {
                        fault: CredentialRegistryFault::InvalidState(
                            RegistryInvariant::OwnerMembership
                        ),
                        ..
                    })
                ),
                "expected OwnerMembership refusal for {mutation}"
            );
        }
    }

    #[test]
    fn ownerless_registry_tampering_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store
            .bootstrap_hosted(HostedBootstrapRequest {
                gateway_id: "hosted-gw-1".into(),
                organization: OrganizationInputDto {
                    id: "hosted-org-1".into(),
                },
            })
            .unwrap();
        drop(store);
        let original: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

        let mut zero_orgs = original.clone();
        zero_orgs["organizations"] = serde_json::json!([]);
        fs::write(&path, serde_json::to_vec(&zero_orgs).unwrap()).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::InvalidState(RegistryInvariant::OwnerMembership),
                ..
            })
        ));

        let mut two_orgs = original.clone();
        two_orgs["organizations"] = serde_json::json!([
            { "id": "hosted-org-1" },
            { "id": "hosted-org-2" }
        ]);
        fs::write(&path, serde_json::to_vec(&two_orgs).unwrap()).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::InvalidState(RegistryInvariant::OwnerMembership),
                ..
            })
        ));

        let mut empty_owner = original.clone();
        empty_owner["ownerMembershipId"] = serde_json::json!("");
        fs::write(&path, serde_json::to_vec(&empty_owner).unwrap()).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::InvalidState(RegistryInvariant::OwnerMembership),
                ..
            })
        ));

        let mut bad_gateway = original.clone();
        bad_gateway["gatewayId"] = serde_json::json!(" bad\nid ");
        fs::write(&path, serde_json::to_vec(&bad_gateway).unwrap()).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::InvalidState(RegistryInvariant::GatewayIdentity),
                ..
            })
        ));

        let mut surface_principal = original.clone();
        surface_principal["principals"] = serde_json::json!([
            { "id": "surface:nessa-panel", "kind": "integration" }
        ]);
        fs::write(&path, serde_json::to_vec(&surface_principal).unwrap()).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::InvalidState(RegistryInvariant::OwnerMembership),
                ..
            })
        ));
    }

    #[test]
    fn verification_and_revocation_survive_restart() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let outcome = store.bootstrap(bootstrap()).unwrap();
        let token = outcome.evidence.expose_bytes().to_vec();
        let audience = AudienceId::new("gateway-1").unwrap();
        assert!(
            ready(store.verify(&CredentialEvidence::new(token.clone()).unwrap(), &audience))
                .is_ok()
        );
        store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-1".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "owner-credential".into(),
                revoked_at: 150,
            })
            .unwrap();
        drop(store);
        let reopened = open_store(&path).unwrap();
        assert_eq!(
            ready(reopened.verify(&CredentialEvidence::new(token).unwrap(), &audience)),
            Err(AccessError::InvalidCredential)
        );
    }

    #[test]
    fn authentication_reads_prior_snapshot_while_mutation_is_in_progress() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let outcome = store.bootstrap(bootstrap()).unwrap();
        let mutation = store.file.registry.lock().unwrap();

        assert!(
            ready(store.verify(&outcome.evidence, &AudienceId::new("gateway-1").unwrap())).is_ok()
        );
        drop(mutation);
    }

    #[test]
    fn issue_is_idempotent_without_replaying_secret_and_notifies_revision() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let receiver = store.subscribe().unwrap();
        let request = IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: "issue-1".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "reader-credential".into(),
            principal: PrincipalInputDto {
                id: "reader".into(),
                kind: PrincipalKindDto::Agent,
                display_name: None,
            },
            membership: MembershipInputDto {
                id: "reader-membership".into(),
                principal_id: "reader".into(),
                organization_id: "org-1".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway-1".into(),
            issued_at: 110,
            expires_at: Some(190),
            grants: vec![grant("org-1", "machines.read")],
        };
        assert!(matches!(
            store.issue_sync(request.clone()).unwrap(),
            IssueCredentialOutcome::Issued { .. }
        ));
        assert_eq!(receiver.recv().unwrap(), 2);
        assert!(matches!(
            store.issue_sync(request.clone()).unwrap(),
            IssueCredentialOutcome::ExistingSecretUnavailable { .. }
        ));
        let mut changed = request.clone();
        changed.expires_at = changed.expires_at.map(|expiry| expiry + 1);
        assert!(matches!(
            store.issue_sync(changed),
            Err(LocalStoreError::Conflict)
        ));
        assert!(matches!(
            store.revoke_sync(RevokeCredentialRequest {
                request_id: request.request_id,
                issuer_principal_id: request.issuer_principal_id,
                credential_id: request.credential_id,
                revoked_at: 150
            }),
            Err(LocalStoreError::Conflict)
        ));
    }

    #[test]
    fn surface_credentials_are_distinct_nonexpiring_and_reprovisioning_revokes_only_that_surface() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let owner = store.bootstrap(bootstrap()).unwrap();
        let issue = |surface: &str, id: &str, grants: Vec<String>| {
            store
                .provision_surface(
                    surface,
                    format!("request-{id}"),
                    id.into(),
                    grants,
                    150,
                    None,
                )
                .unwrap()
        };
        let IssueCredentialOutcome::Issued {
            metadata,
            evidence: chat,
            ..
        } = issue(
            "nessa-panel",
            "chat-one",
            nessa_types::permissions::work_and(&[
                "machines.read",
                "agents.read",
                "organization.manage",
            ])
            .into_iter()
            .map(Into::into)
            .collect(),
        )
        else {
            panic!("new credential")
        };
        assert_eq!(metadata.expires_at, None);
        assert_eq!(metadata.principal_id, "surface:nessa-panel");
        let IssueCredentialOutcome::Issued {
            evidence: plugin, ..
        } = issue(
            "plugin",
            "plugin-one",
            vec!["machines.read".into(), "agents.read".into()],
        )
        else {
            panic!("new credential")
        };
        let roles = || {
            let slot = store.registry().unwrap();
            let registry = slot.as_ref().unwrap();
            assert!(registry
                .principals
                .iter()
                .filter(|principal| principal.id.starts_with("surface:"))
                .all(|principal| principal.kind == PrincipalKindDto::Integration));
            registry
                .memberships
                .iter()
                .filter(|membership| membership.id.starts_with("surface:"))
                .map(|membership| (membership.id.clone(), membership.role.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            roles(),
            vec![
                ("surface:nessa-panel".into(), MembershipRoleDto::Admin),
                ("surface:plugin".into(), MembershipRoleDto::Member),
            ]
        );
        issue(
            "nessa-panel",
            "chat-two",
            vec!["machines.read".into(), "agents.read".into()],
        );
        assert!(roles()
            .iter()
            .all(|(_, role)| *role == MembershipRoleDto::Member));
        // Role and revocations are published coherently to active readers.
        let snapshot = ready(store.read(&CredentialId::new("chat-two").unwrap())).unwrap();
        assert_eq!(snapshot.membership.role(), MembershipRole::Member);

        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&chat, &audience)),
            Err(AccessError::InvalidCredential)
        );
        assert!(ready(store.verify(&plugin, &audience)).is_ok());
        assert!(ready(store.verify(&owner.evidence, &audience)).is_ok());
    }

    #[test]
    fn owner_recovery_preserves_identity_and_revokes_previous_owner() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let original = store.bootstrap(bootstrap()).unwrap();
        let original_token = original.evidence.expose_bytes().to_vec();
        store
            .provision_surface(
                "panel",
                "panel-issue".into(),
                "panel-token".into(),
                vec!["organization.manage".into()],
                110,
                None,
            )
            .unwrap();
        drop(store);
        let mut registry: Registry = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        registry.memberships.reverse();
        registry.principals.reverse();
        fs::write(&path, serde_json::to_vec(&registry).unwrap()).unwrap();
        let store = open_store(&path).unwrap();

        let identity = store.identity().unwrap();
        let recovered = store
            .recover_owner(
                "replacement-owner".into(),
                &["organization.manage"],
                150,
                Some(250),
            )
            .unwrap();
        assert_eq!(recovered.metadata.principal_id, "owner");
        assert_eq!(store.identity().unwrap().gateway_id, identity.gateway_id);
        assert_eq!(
            store.identity().unwrap().organization_ids,
            identity.organization_ids
        );
        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&CredentialEvidence::new(original_token).unwrap(), &audience)),
            Err(AccessError::InvalidCredential)
        );
        assert!(ready(store.verify(&recovered.evidence, &audience)).is_ok());
    }

    #[test]
    fn spec_authz_009_a_credential_with_an_unknown_word_loads_and_recovers() {
        for unknown in [
            &["sessions.change"][..],
            &["machines.read", "sessions.change", "organization.manage"],
        ] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("owner/credentials.v1.json");
            let store = open_store(&path).unwrap();
            let mut earlier = bootstrap();
            earlier.grants = ["machines.read", "sessions.change", "organization.manage"]
                .map(|action| grant("org-1", action))
                .into();
            earlier.expires_at = None;
            let original = store.bootstrap(earlier).unwrap();
            drop(store);
            let text = std::fs::read_to_string(&path).unwrap();
            let old = unknown
                .iter()
                .enumerate()
                .fold(text.clone(), |text, (at, word)| {
                    text.replace(&format!("\"{word}\""), &format!("\"nobody.used{at}\""))
                });
            assert_ne!(text, old);
            std::fs::write(&path, old).unwrap();
            let store = open_store(&path).unwrap();
            let audience = AudienceId::new("gateway-1").unwrap();
            assert!(ready(store.verify(&original.evidence, &audience)).is_ok());
            let current = nessa_types::permissions::work_and(&[
                "machines.read",
                "agents.read",
                "organization.manage",
            ]);
            let recovered = store
                .recover_owner("owner-current".into(), &current, 150, None)
                .unwrap();
            assert_eq!(recovered.metadata.grants.len(), current.len());
            assert!(ready(store.verify(&original.evidence, &audience)).is_err());
            drop(store);
            let store = open_store(&path).unwrap();
            assert!(ready(store.verify(&recovered.evidence, &audience)).is_ok());
        }
    }

    /// Design row S18: recovery issues exactly the owner grants it is given, for
    /// the same owner, and revokes the earlier owner credential, so an owner
    /// credential from an earlier grant set is brought to the current one.
    #[test]
    fn recovery_issues_the_given_owner_grants_and_revokes_the_old_owner() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("owner/credentials.v1.json")).unwrap();
        let mut earlier = bootstrap();
        earlier.grants = nessa_types::permissions::work_and(&[
            "machines.read",
            "agents.read",
            "organization.manage",
        ])
        .into_iter()
        .map(|action| grant("org-1", action))
        .collect();
        earlier.expires_at = None;
        let original = store.bootstrap(earlier).unwrap();
        let identity = store.identity().unwrap();
        let current = nessa_types::permissions::owner();
        let recovered = store
            .recover_owner("owner-current".into(), &current, 150, None)
            .unwrap();
        assert_eq!(
            recovered
                .metadata
                .grants
                .iter()
                .map(|grant| (
                    grant.action.as_str(),
                    grant.resource.organization_id.as_str(),
                    grant.resource.id.as_str()
                ))
                .collect::<Vec<_>>(),
            current
                .iter()
                .map(|action| (*action, "org-1", "gateway-1"))
                .collect::<Vec<_>>()
        );
        assert_eq!(recovered.metadata.principal_id, "owner");
        assert_eq!(recovered.metadata.organization_id, "org-1");
        assert_eq!(store.identity().unwrap().gateway_id, identity.gateway_id);
        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&original.evidence, &audience)),
            Err(AccessError::InvalidCredential)
        );
        assert!(ready(store.verify(&recovered.evidence, &audience)).is_ok());
        // The earlier owner's revocation is recorded, not erased.
        assert!(recovered
            .transitions
            .iter()
            .any(|transition| transition.credential_id == "owner-credential"
                && transition.after.revoked_at == Some(150)));
    }

    /// Design row S18: an owner set that cannot manage credentials is refused
    /// before anything changes; the original owner still authenticates.
    #[test]
    fn recovery_refuses_an_owner_set_that_cannot_manage_credentials() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("owner/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let mut request = bootstrap();
        request.expires_at = None;
        let original = store.bootstrap(request).unwrap();
        let before = fs::read(&path).unwrap();
        for actions in [&nessa_types::permissions::person_and(&[])[..], &[]] {
            assert!(matches!(
                store.recover_owner("owner-narrow".into(), actions, 150, None),
                Err(LocalStoreError::Conflict)
            ));
            assert_eq!(fs::read(&path).unwrap(), before);
        }
        let audience = AudienceId::new("gateway-1").unwrap();
        assert!(ready(store.verify(&original.evidence, &audience)).is_ok());
    }

    fn seed_credential_in_second_organization(
        store: &SignInStore,
        principal_id: &str,
    ) -> CredentialEvidence {
        let mut slot = store.slot().unwrap();
        let mut next = slot.as_ref().unwrap().clone();
        let organization_id = "org-2".to_string();
        next.organizations.push(OrganizationInputDto {
            id: organization_id.clone(),
        });
        next.groups
            .push(groups::root_group(&organization_id).unwrap());
        next.memberships.push(MembershipInputDto {
            id: format!("{principal_id}@{organization_id}"),
            principal_id: principal_id.into(),
            organization_id: organization_id.clone(),
            role: MembershipRoleDto::Member,
            state: MembershipStateDto::Active,
        });
        let credential_id = format!("{principal_id}-in-{organization_id}");
        let (evidence, verifier) = issue_secret(&credential_id).unwrap();
        let metadata = CredentialMetadataDto {
            id: credential_id,
            principal_id: principal_id.into(),
            organization_id: organization_id.clone(),
            audience_id: next.gateway_id.clone(),
            issued_at: 120,
            expires_at: None,
            revoked_at: None,
            grants: vec![grant(&organization_id, "machines.read")],
        };
        next.revision += 1;
        record_transition(
            &mut next,
            &domain_credential(&metadata)
                .unwrap()
                .issued(IssuanceCause::AdminIssue, Initiator::LocalOperator)
                .unwrap(),
            None,
        )
        .unwrap();
        next.credentials.push(StoredCredential {
            metadata,
            verifier: StoredProof::Bearer(verifier),
        });
        store.persist(&next).unwrap();
        let revision = next.revision;
        *slot = Some(next.clone());
        store.publish_snapshot(next).unwrap();
        store.publish_revision(revision);
        evidence
    }

    #[test]
    fn reprovisioning_leaves_the_same_principals_credential_in_another_organization_alone() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let provision = |request: &str, id: &str, at: u64| {
            let outcome = store
                .provision_surface(
                    "panel",
                    request.into(),
                    id.into(),
                    vec!["machines.read".into(), "agents.read".into()],
                    at,
                    None,
                )
                .unwrap();
            let IssueCredentialOutcome::Issued { evidence, .. } = outcome else {
                panic!("a new surface credential was expected")
            };
            evidence
        };
        let first = provision("panel-1", "panel-token-1", 150);
        let elsewhere = seed_credential_in_second_organization(&store, "surface:panel");

        let replacement = provision("panel-2", "panel-token-2", 300);

        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&first, &audience)),
            Err(AccessError::InvalidCredential),
            "the credential being rotated is ended"
        );
        assert!(
            ready(store.verify(&elsewhere, &audience)).is_ok(),
            "the same principal's credential in another organization is not this rotation's"
        );
        assert!(ready(store.verify(&replacement, &audience)).is_ok());
    }

    #[test]
    fn owner_recovery_leaves_the_owners_credential_in_another_organization_alone() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        let original = store.bootstrap(bootstrap()).unwrap();
        let elsewhere = seed_credential_in_second_organization(&store, "owner");

        let recovered = store
            .recover_owner(
                "replacement-owner".into(),
                &["organization.manage"],
                150,
                Some(250),
            )
            .unwrap();

        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&original.evidence, &audience)),
            Err(AccessError::InvalidCredential)
        );
        assert!(ready(store.verify(&elsewhere, &audience)).is_ok());
        assert!(ready(store.verify(&recovered.evidence, &audience)).is_ok());
    }

    #[test]
    fn reprovisioning_behind_an_existing_issuance_still_revokes_it() {
        // `issued_at` is supplied by the caller, so a replacement can carry a
        // timestamp behind the credential it supersedes. Recording a revocation
        // before its own issuance is what the domain refuses, and this registry
        // validates every stored credential on the way to disk — so the whole
        // reprovisioning used to fail as corrupt instead of revoking anything.
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let first = store
            .provision_surface(
                "panel",
                "panel-1".into(),
                "panel-token-1".into(),
                vec!["machines.read".into(), "agents.read".into()],
                300,
                None,
            )
            .unwrap();
        let IssueCredentialOutcome::Issued { evidence, .. } = first else {
            panic!("a new surface credential was expected")
        };

        let replacement = store
            .provision_surface(
                "panel",
                "panel-2".into(),
                "panel-token-2".into(),
                vec!["machines.read".into(), "agents.read".into()],
                200,
                None,
            )
            .expect("reprovisioning must not fail because of the earlier timestamp");
        let IssueCredentialOutcome::Issued {
            evidence: replacement_evidence,
            ..
        } = replacement
        else {
            panic!("a new surface credential was expected")
        };

        let audience = AudienceId::new("gateway-1").unwrap();
        assert_eq!(
            ready(store.verify(&evidence, &audience)),
            Err(AccessError::InvalidCredential)
        );
        assert!(ready(store.verify(&replacement_evidence, &audience)).is_ok());
        drop(store);

        // The revocation is never recorded before the credential it ends, so the
        // registry it wrote is one that can be read back.
        let registry: Registry = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let superseded = registry
            .credentials
            .iter()
            .find(|entry| entry.metadata.id == "panel-token-1")
            .expect("the superseded credential is retained");
        assert_eq!(superseded.metadata.revoked_at, Some(300));
        assert!(open_store(&path).is_ok());

        // A third provisioning does not move the revocation already recorded:
        // the first one is when the credential stopped being usable.
        let store = open_store(&path).unwrap();
        store
            .provision_surface(
                "panel",
                "panel-3".into(),
                "panel-token-3".into(),
                vec!["machines.read".into(), "agents.read".into()],
                900,
                None,
            )
            .unwrap();
        drop(store);
        let registry: Registry = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let superseded = registry
            .credentials
            .iter()
            .find(|entry| entry.metadata.id == "panel-token-1")
            .expect("the superseded credential is retained");
        assert_eq!(superseded.metadata.revoked_at, Some(300));
    }

    #[test]
    fn empty_grants_and_receipt_capacity_fail_without_changing_durable_state() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store_with_config(
            &path,
            LocalStoreConfig {
                max_receipts: 1,
                ..LocalStoreConfig::default()
            },
        )
        .unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let before = fs::read(&path).unwrap();
        assert!(matches!(
            store.provision_surface("empty", "empty".into(), "empty".into(), vec![], 110, None),
            Err(LocalStoreError::Conflict)
        ));
        assert_eq!(fs::read(&path).unwrap(), before);
        store
            .provision_surface(
                "one",
                "one".into(),
                "one".into(),
                vec!["machines.read".into(), "agents.read".into()],
                110,
                None,
            )
            .unwrap();
        let full = fs::read(&path).unwrap();
        assert!(matches!(
            store.provision_surface(
                "two",
                "two".into(),
                "two".into(),
                vec!["machines.read".into(), "agents.read".into()],
                110,
                None
            ),
            Err(LocalStoreError::Capacity)
        ));
        // An exact retry still resolves its receipt at capacity.
        assert!(matches!(
            store.provision_surface(
                "one",
                "one".into(),
                "one".into(),
                vec!["machines.read".into(), "agents.read".into()],
                110,
                None
            ),
            Ok(IssueCredentialOutcome::ExistingSecretUnavailable { .. })
        ));
        assert_eq!(fs::read(&path).unwrap(), full);
        drop(store);
        assert!(open_store(&path).is_ok());
    }

    #[test]
    fn administration_preserves_rejected_command_errors_through_the_port() {
        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let request = RevokeCredentialRequest {
            request_id: "revoke".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "missing".into(),
            revoked_at: 120,
        };
        assert_eq!(
            ready(store.revoke(request.clone())),
            Err(CredentialAdminError::NotFound)
        );
        let mut request = RevokeCredentialRequest {
            credential_id: "owner-credential".into(),
            ..request
        };
        assert!(ready(store.revoke(request.clone())).is_ok());
        request.credential_id = "different".into();
        assert_eq!(
            ready(store.revoke(request)),
            Err(CredentialAdminError::Conflict)
        );
    }

    #[test]
    fn pre_replace_failure_keeps_prior_auth_and_allows_same_request_retry() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let owner = store.bootstrap(bootstrap()).unwrap();
        let before = fs::read(&path).unwrap();
        let request = RevokeCredentialRequest {
            request_id: "retry-once".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "owner-credential".into(),
            revoked_at: 150,
        };
        store
            .file
            .fail_before_replace
            .store(true, Ordering::Release);
        assert!(store.revoke_sync(request.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(
            ready(store.verify(&owner.evidence, &AudienceId::new("gateway-1").unwrap())).is_ok()
        );
        store
            .file
            .fail_before_replace
            .store(false, Ordering::Release);
        assert_eq!(store.revoke_sync(request.clone()).unwrap().revision, 2);
        assert_eq!(store.revoke_sync(request).unwrap().revision, 2);
    }

    #[test]
    fn one_failed_sync_reconciles_without_reapplying_mutation_and_survives_reopen() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let owner = store.bootstrap(bootstrap()).unwrap();
        let revisions = store.subscribe().unwrap();
        let request = RevokeCredentialRequest {
            request_id: "reconciled".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "owner-credential".into(),
            revoked_at: 150,
        };
        store
            .file
            .fail_next_directory_sync
            .store(true, Ordering::Release);
        assert_eq!(store.revoke_sync(request.clone()).unwrap().revision, 2);
        assert_eq!(revisions.recv().unwrap(), 2);
        assert_eq!(store.revoke_sync(request.clone()).unwrap().revision, 2);
        assert!(revisions.try_recv().is_err());
        assert_eq!(
            ready(store.verify(&owner.evidence, &AudienceId::new("gateway-1").unwrap())),
            Err(AccessError::InvalidCredential)
        );
        drop(store);
        let reopened = open_store(&path).unwrap();
        assert_eq!(reopened.revoke_sync(request).unwrap().revision, 2);
    }

    #[test]
    fn reconciliation_rejects_unexpected_bytes_even_if_they_are_valid_json() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        assert!(matches!(
            store.file.reconcile_commit(b"{}", path.parent().unwrap()),
            Err(LocalStoreError::Corrupt)
        ));
    }

    #[test]
    fn post_replace_sync_uncertainty_latches_store_unavailable() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        let original = store.bootstrap(bootstrap()).unwrap();
        store
            .file
            .fail_directory_sync
            .store(true, Ordering::Release);
        assert!(store
            .revoke_sync(RevokeCredentialRequest {
                request_id: "revoke-uncertain".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "owner-credential".into(),
                revoked_at: 150,
            })
            .is_err());
        assert_eq!(
            ready(store.verify(&original.evidence, &AudienceId::new("gateway-1").unwrap())),
            Err(AccessError::Unavailable)
        );
        drop(store);
        let reopened = open_store(&path).unwrap();
        assert_eq!(
            ready(reopened.verify(&original.evidence, &AudienceId::new("gateway-1").unwrap())),
            Err(AccessError::InvalidCredential)
        );
    }

    #[test]
    fn malformed_registry_fails_instead_of_resetting_identity() {
        let root = tempfile::tempdir().unwrap();
        let auth = root.path().join("auth");
        nessa_local_storage::create_directory(&auth).unwrap();
        nessa_local_storage::open(
            &auth.join("credentials.v1.json"),
            nessa_local_storage::OpenMode::CreateNew,
        )
        .unwrap()
        .write_all(b"{}")
        .unwrap();
        assert!(matches!(
            open_store(auth.join("credentials.v1.json")),
            Err(LocalStoreError::InvalidRegistry { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn dangling_registry_and_directory_symlinks_are_not_adopted() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let auth = root.path().join("auth");
        fs::create_dir(&auth).unwrap();
        fs::set_permissions(&auth, fs::Permissions::from_mode(0o700)).unwrap();
        let registry = auth.join("credentials.v1.json");
        symlink(root.path().join("missing.json"), &registry).unwrap();
        assert!(open_store(&registry).is_err());
        assert!(fs::symlink_metadata(&registry)
            .unwrap()
            .file_type()
            .is_symlink());

        let target = root.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
        let link = root.path().join("linked-auth");
        symlink(&target, &link).unwrap();
        assert!(open_store(link.join("credentials.v1.json")).is_err());
        assert_eq!(
            fs::metadata(target).unwrap().permissions().mode() & 0o777,
            0o755
        );

        let outside = tempfile::tempdir().unwrap();
        let redirected = outside.path().join("redirected");
        fs::create_dir(&redirected).unwrap();
        fs::set_permissions(&redirected, fs::Permissions::from_mode(0o700)).unwrap();
        let intermediate = root.path().join("nested-link");
        symlink(&redirected, &intermediate).unwrap();
        assert!(RegistryFile::open(
            root.path(),
            Path::new("nested-link/credentials.v1.json"),
            std::sync::Arc::new(crate::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .is_err());
        assert!(!redirected.join("credentials.lock").exists());
        assert!(!redirected.join("credentials.v1.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn shared_registry_files_are_rejected_without_chmod() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        drop(store);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::UnsafeStorage(
                    CredentialRegistryStorageRole::Registry
                ),
                ..
            })
        ));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o644
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::hard_link(&path, root.path().join("shared.json")).unwrap();
        assert!(matches!(
            open_store(&path),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::UnsafeStorage(
                    CredentialRegistryStorageRole::Registry
                ),
                ..
            })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn registry_symlink_is_rejected() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let auth = root.path().join("auth");
        nessa_local_storage::create_directory(&auth).unwrap();
        let target = root.path().join("target.json");
        fs::write(&target, b"{}").unwrap();
        let registry = auth.join("credentials.v1.json");
        symlink(target, &registry).unwrap();
        assert!(matches!(
            open_store(registry),
            Err(LocalStoreError::InvalidRegistry {
                fault: CredentialRegistryFault::UnsafeStorage(
                    CredentialRegistryStorageRole::Registry
                ),
                ..
            })
        ));
    }

    // ---- lifecycle transition evidence ----

    fn transitions(store: &SignInStore) -> Vec<CredentialTransitionDto> {
        store
            .list_transitions_sync(&ListTransitionsRequest {
                organization_id: "org-1".into(),
            })
            .unwrap()
    }
    pub(super) fn member_issue(request_id: &str, credential_id: &str) -> IssueCredentialRequest {
        IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: request_id.into(),
            issuer_principal_id: "owner".into(),
            credential_id: credential_id.into(),
            principal: PrincipalInputDto {
                id: "reader".into(),
                kind: PrincipalKindDto::Integration,
                display_name: None,
            },
            membership: MembershipInputDto {
                id: "reader-membership".into(),
                principal_id: "reader".into(),
                organization_id: "org-1".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway-1".into(),
            issued_at: 120,
            expires_at: None,
            grants: vec![grant("org-1", "machines.read")],
        }
    }
    fn revoke(request_id: &str, credential_id: &str, at: u64) -> RevokeCredentialRequest {
        RevokeCredentialRequest {
            request_id: request_id.into(),
            issuer_principal_id: "owner".into(),
            credential_id: credential_id.into(),
            revoked_at: at,
        }
    }
    fn principal(id: &str) -> InitiatorDto {
        InitiatorDto::Principal { id: id.into() }
    }
    fn lifecycle(
        issued_at: u64,
        expires_at: Option<u64>,
        revoked_at: Option<u64>,
    ) -> CredentialLifecycleDto {
        CredentialLifecycleDto {
            issued_at,
            expires_at,
            revoked_at,
        }
    }
    type Edit = Box<dyn FnOnce(&mut serde_json::Value)>;
    fn rewrite(path: &Path, edit: impl FnOnce(&mut serde_json::Value)) {
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        edit(&mut value);
        fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }

    #[test]
    fn every_lifecycle_path_records_target_before_after_cause_and_initiator() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();

        let booted = store.bootstrap(bootstrap()).unwrap();
        assert_eq!(booted.transitions, transitions(&store));
        let issued = store
            .issue_sync(member_issue("issue-reader", "reader-credential"))
            .unwrap();
        let IssueCredentialOutcome::Issued {
            transitions: issued,
            ..
        } = issued
        else {
            panic!("fresh issuance")
        };
        assert_eq!(issued.len(), 1);
        store
            .provision_surface(
                "panel",
                "panel-1".into(),
                "panel-a".into(),
                vec!["machines.read".into(), "agents.read".into()],
                130,
                None,
            )
            .unwrap();
        let reprovisioned = store
            .provision_surface(
                "panel",
                "panel-2".into(),
                "panel-b".into(),
                vec!["machines.read".into(), "agents.read".into()],
                140,
                None,
            )
            .unwrap();
        let IssueCredentialOutcome::Issued {
            transitions: reprovisioned,
            ..
        } = reprovisioned
        else {
            panic!("fresh reprovisioning")
        };
        let revoked = store
            .revoke_sync(revoke("revoke-reader", "reader-credential", 150))
            .unwrap();
        let recovered = store
            .recover_owner("owner-2".into(), &["organization.manage"], 160, None)
            .unwrap();

        let all = transitions(&store);
        assert_eq!(
            all.iter().map(|t| t.sequence).collect::<Vec<_>>(),
            (1..=all.len() as u64).collect::<Vec<_>>()
        );
        let expected = vec![
            CredentialTransitionDto {
                sequence: 1,
                revision: 1,
                correlation: None,
                credential_id: "owner-credential".into(),
                before: None,
                after: lifecycle(100, Some(200), None),
                cause: TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::Bootstrap,
                },
                initiator: InitiatorDto::LocalOperator,
                at: 100,
            },
            CredentialTransitionDto {
                sequence: 2,
                revision: 2,
                correlation: Some("issue-reader".into()),
                credential_id: "reader-credential".into(),
                before: None,
                after: lifecycle(120, None, None),
                cause: TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::AdminIssue,
                },
                initiator: principal("owner"),
                at: 120,
            },
            CredentialTransitionDto {
                sequence: 3,
                revision: 3,
                correlation: Some("panel-1".into()),
                credential_id: "panel-a".into(),
                before: None,
                after: lifecycle(130, None, None),
                cause: TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::SurfaceProvision,
                },
                initiator: principal("owner"),
                at: 130,
            },
            CredentialTransitionDto {
                sequence: 4,
                revision: 4,
                correlation: Some("panel-2".into()),
                credential_id: "panel-a".into(),
                before: Some(lifecycle(130, None, None)),
                after: lifecycle(130, None, Some(140)),
                cause: TransitionCauseDto::Revoked {
                    cause: RevocationCauseDto::Superseded {
                        by: "panel-b".into(),
                        supersession: SupersessionDto::Provision,
                    },
                },
                initiator: principal("owner"),
                at: 140,
            },
            CredentialTransitionDto {
                sequence: 5,
                revision: 4,
                correlation: Some("panel-2".into()),
                credential_id: "panel-b".into(),
                before: None,
                after: lifecycle(140, None, None),
                cause: TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::SurfaceProvision,
                },
                initiator: principal("owner"),
                at: 140,
            },
            CredentialTransitionDto {
                sequence: 6,
                revision: 5,
                correlation: Some("revoke-reader".into()),
                credential_id: "reader-credential".into(),
                before: Some(lifecycle(120, None, None)),
                after: lifecycle(120, None, Some(150)),
                cause: TransitionCauseDto::Revoked {
                    cause: RevocationCauseDto::Explicit,
                },
                initiator: principal("owner"),
                at: 150,
            },
            CredentialTransitionDto {
                sequence: 7,
                revision: 6,
                correlation: None,
                credential_id: "owner-credential".into(),
                before: Some(lifecycle(100, Some(200), None)),
                after: lifecycle(100, Some(200), Some(160)),
                cause: TransitionCauseDto::Revoked {
                    cause: RevocationCauseDto::Superseded {
                        by: "owner-2".into(),
                        supersession: SupersessionDto::OwnerRecovery,
                    },
                },
                initiator: InitiatorDto::LocalOperator,
                at: 160,
            },
            CredentialTransitionDto {
                sequence: 8,
                revision: 6,
                correlation: None,
                credential_id: "owner-2".into(),
                before: None,
                after: lifecycle(160, None, None),
                cause: TransitionCauseDto::Issued {
                    cause: IssuanceCauseDto::OwnerRecovery,
                },
                initiator: InitiatorDto::LocalOperator,
                at: 160,
            },
        ];
        assert_eq!(all, expected);
        assert_eq!(issued, expected[1..2]);
        assert_eq!(reprovisioned, expected[3..5]);
        assert_eq!(revoked.revocation, expected[5]);
        assert_eq!(recovered.transitions, expected[6..8]);
        assert_eq!(
            ready(store.list_transitions(ListTransitionsRequest {
                organization_id: "elsewhere".into()
            }))
            .unwrap(),
            Vec::new()
        );

        drop(store);
        assert_eq!(transitions(&open_store(&path).unwrap()), expected);
    }

    #[test]
    fn a_credential_is_revoked_once_and_keeps_its_first_cause() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        store
            .provision_surface(
                "panel",
                "panel-1".into(),
                "panel-a".into(),
                vec!["machines.read".into(), "agents.read".into()],
                130,
                None,
            )
            .unwrap();
        store
            .provision_surface(
                "panel",
                "panel-2".into(),
                "panel-b".into(),
                vec!["machines.read".into(), "agents.read".into()],
                140,
                None,
            )
            .unwrap();
        let superseded =
            revocation_of(store.registry().unwrap().as_ref().unwrap(), "panel-a").unwrap();

        // An explicit revoke after supersession changes nothing and reports the
        // supersession, not a relabelled explicit revocation.
        let again = store.revoke_sync(revoke("late", "panel-a", 170)).unwrap();
        assert_eq!(again.revocation, superseded);
        let replayed = store.revoke_sync(revoke("late", "panel-a", 999)).unwrap();
        assert_eq!(replayed, again);
        let other_key = store.revoke_sync(revoke("later", "panel-a", 180)).unwrap();
        assert_eq!(other_key.revocation, superseded);
        assert_eq!(
            transitions(&store)
                .iter()
                .filter(|t| t.credential_id == "panel-a" && t.before.is_some())
                .count(),
            1
        );

        // A deliberate time before issuance is the caller's mistake and leaves no trace.
        let before = transitions(&store);
        assert!(matches!(
            store.revoke_sync(revoke("early", "panel-b", 139)),
            Err(LocalStoreError::Conflict)
        ));
        assert_eq!(transitions(&store), before);
    }

    #[test]
    fn idempotent_issue_replay_returns_the_original_transitions() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let first = store
            .issue_sync(member_issue("issue-reader", "reader-credential"))
            .unwrap();
        let IssueCredentialOutcome::Issued {
            transitions: original,
            ..
        } = first
        else {
            panic!("fresh issuance")
        };
        let replay = store
            .issue_sync(member_issue("issue-reader", "reader-credential"))
            .unwrap();
        let IssueCredentialOutcome::ExistingSecretUnavailable {
            transitions: replayed,
            ..
        } = replay
        else {
            panic!("replay returns no secret")
        };
        assert_eq!(replayed, original);
        assert_eq!(transitions(&store).len(), 2);
    }

    #[test]
    fn a_failed_commit_leaves_no_evidence_and_the_retry_records_it_once() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let request = revoke("revoke-owner", "owner-credential", 150);

        store
            .file
            .fail_before_replace
            .store(true, Ordering::Release);
        assert!(store.revoke_sync(request.clone()).is_err());
        store
            .file
            .fail_before_replace
            .store(false, Ordering::Release);
        assert_eq!(transitions(&store).len(), 1);
        drop(store);
        let store = open_store(&path).unwrap();
        assert_eq!(transitions(&store).len(), 1);

        store
            .file
            .fail_directory_sync
            .store(true, Ordering::Release);
        assert!(store.revoke_sync(request.clone()).is_err());
        drop(store);
        let store = open_store(&path).unwrap();
        // The replaced file is either the old or the new state; both are consistent.
        let recorded = transitions(&store);
        assert!(recorded.len() <= 2);
        let outcome = store.revoke_sync(request).unwrap();
        let recorded = transitions(&store);
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[1], outcome.revocation);
        assert_eq!(
            recorded[1].cause,
            TransitionCauseDto::Revoked {
                cause: RevocationCauseDto::Explicit
            }
        );
    }

    #[test]
    fn tampered_or_missing_evidence_is_rejected_by_the_same_rule_on_reopen() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        store
            .issue_sync(member_issue("issue-reader", "reader-credential"))
            .unwrap();
        store
            .revoke_sync(revoke("revoke-reader", "reader-credential", 150))
            .unwrap();
        drop(store);
        let good = fs::read(&path).unwrap();
        assert!(open_store(&path).is_ok());

        let cases: Vec<(&str, Edit)> = vec![
            (
                "revoked credential without its revocation record",
                Box::new(|v| {
                    v["transitions"].as_array_mut().unwrap().pop();
                }),
            ),
            (
                "gap in sequence",
                Box::new(|v| {
                    v["transitions"][2]["sequence"] = serde_json::json!(4);
                }),
            ),
            (
                "before does not chain from the prior state",
                Box::new(|v| {
                    v["transitions"][2]["before"]["expiresAt"] = serde_json::json!(999);
                }),
            ),
            (
                "initiator names no principal",
                Box::new(|v| {
                    v["transitions"][1]["initiator"] =
                        serde_json::json!({"kind": "principal", "id": "ghost"});
                }),
            ),
            (
                "record for a credential the registry does not hold",
                Box::new(|v| {
                    v["transitions"][1]["credentialId"] = serde_json::json!("ghost-credential");
                }),
            ),
            (
                "revocation time disagrees with the credential",
                Box::new(|v| {
                    v["credentials"][1]["metadata"]["revokedAt"] = serde_json::json!(151);
                }),
            ),
            (
                "revision after the registry revision",
                Box::new(|v| {
                    v["transitions"][2]["revision"] = serde_json::json!(99);
                }),
            ),
            (
                "relabelled cause with the wrong shape",
                Box::new(|v| {
                    v["transitions"][2]["cause"] =
                        serde_json::json!({"kind": "issued", "cause": "admin_issue"});
                }),
            ),
        ];
        for (name, edit) in cases {
            fs::write(&path, &good).unwrap();
            rewrite(&path, edit);
            assert!(
                matches!(
                    open_store(&path),
                    Err(LocalStoreError::InvalidRegistry { .. })
                ),
                "accepted: {name}"
            );
        }
    }

    #[test]
    fn unsupported_schema_names_only_safe_structure_and_preserves_bytes() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
        let bytes = br#"{"schemaVersion":1,"credentialSecret":"never-report-this"}"#;
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(bytes)
            .unwrap();

        let error = match open_store(&path) {
            Err(error) => error,
            Ok(_) => panic!("unsupported registry opened"),
        };

        assert!(matches!(
            error.invalid_registry(),
            Some((target, CredentialRegistryFault::UnsupportedSchema { found: 1, expected: 3 }))
                if target == path
        ));
        let message = error.to_string();
        assert!(message.contains("schema 1 is unsupported"), "{message}");
        // Windows may render the same path through its equivalent short-name
        // spelling. The typed target above is the exact lossless assertion;
        // this checks only that the human diagnostic names the affected file.
        assert!(message.contains("credentials.v1.json"), "{message}");
        assert!(!message.contains("never-report-this"), "{message}");
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn malformed_registry_diagnostic_never_echoes_rejected_values() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
        let bytes = br#"{"schemaVersion":2,"credentials":"never-report-this"}"#;
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(bytes)
            .unwrap();

        let error = match open_store(&path) {
            Err(error) => error,
            Ok(_) => panic!("malformed registry opened"),
        };

        assert!(matches!(
            error.invalid_registry(),
            Some((target, CredentialRegistryFault::MalformedJson {
                category: JsonFaultCategory::Data,
                ..
            })) if target == path
        ));
        assert!(!error.to_string().contains("never-report-this"));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    /// Rows of `hold.administration`, `hold.person` and `issue.admin` as the
    /// registry meets them: an issue over the product protocol is refused,
    /// with nothing written, for administration, for serving as an
    /// environment, for an action no policy names, for a grant on another
    /// gateway, and for an admin membership. The same admin membership is
    /// issued by bootstrap and by surface provisioning.
    #[test]
    fn a_product_issue_refuses_what_only_the_local_operator_may_hand_out() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let store = open_store(&path).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let before = fs::read(&path).unwrap();
        let mut refused: Vec<(&str, IssueCredentialRequest)> = Vec::new();
        for action in [
            "organization.manage",
            "environment.serve",
            "anything.else",
            "app.identity",
        ] {
            let mut request = member_issue(action, &format!("credential-{action}"));
            request.grants = vec![grant("org-1", action)];
            refused.push((action, request));
        }
        let mut foreign = member_issue("foreign", "credential-foreign");
        foreign.grants[0].resource.id = "another-gateway".into();
        refused.push(("foreign resource", foreign));
        let mut admin = member_issue("admin", "credential-admin");
        admin.membership.role = MembershipRoleDto::Admin;
        refused.push(("admin membership", admin));
        for (case, request) in refused {
            assert!(
                matches!(store.issue_sync(request), Err(LocalStoreError::Conflict)),
                "{case}"
            );
            assert_eq!(fs::read(&path).unwrap(), before, "{case}");
        }
        // The ordinary request those were made from is issued.
        assert!(matches!(
            store.issue_sync(member_issue("member", "credential-member")),
            Ok(IssueCredentialOutcome::Issued { .. })
        ));
        // Provisioning hands out administration, with an admin membership.
        assert!(matches!(
            store.provision_surface(
                "panel",
                "panel".into(),
                "panel".into(),
                vec!["organization.manage".into()],
                130,
                None
            ),
            Ok(IssueCredentialOutcome::Issued { .. })
        ));
        let slot = store.registry().unwrap();
        assert!(slot
            .as_ref()
            .unwrap()
            .memberships
            .iter()
            .any(|membership| membership.id == "surface:panel"
                && membership.role == MembershipRoleDto::Admin));
    }

    /// A `GrantPolicyEvaluator` that answers like the Cedar bundle until it
    /// is told to give one fixed answer instead.
    struct Overridden {
        cedar: CedarPolicyEvaluator,
        answer: Mutex<Option<Result<Decision, AccessError>>>,
    }
    impl Overridden {
        fn new() -> std::sync::Arc<Self> {
            std::sync::Arc::new(Self {
                cedar: CedarPolicyEvaluator::new().unwrap(),
                answer: Mutex::new(None),
            })
        }
        fn answer(&self, answer: Result<Decision, AccessError>) {
            *self.answer.lock().unwrap() = Some(answer);
        }
    }
    impl GrantPolicyEvaluator for Overridden {
        fn may_hold(
            &self,
            kind: PrincipalKind,
            grant: &nessa_auth::domain::Grant,
            path: IssuePath,
        ) -> Result<Decision, AccessError> {
            (*self.answer.lock().unwrap()).unwrap_or_else(|| self.cedar.may_hold(kind, grant, path))
        }
        fn may_issue(
            &self,
            kind: PrincipalKind,
            role: MembershipRole,
            gateway: &Resource,
            path: IssuePath,
        ) -> Result<Decision, AccessError> {
            (*self.answer.lock().unwrap())
                .unwrap_or_else(|| self.cedar.may_issue(kind, role, gateway, path))
        }
    }

    #[test]
    fn a_refusing_or_unavailable_grant_policy_lets_no_credential_in() {
        for answer in [Ok(Decision::Deny), Err(AccessError::Unavailable)] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("auth/credentials.v1.json");
            let (trusted, relative) = trusted_root(&path);
            let policy = Overridden::new();
            let store = SignInStore::new(Arc::new(
                RegistryFile::open(trusted, relative, policy.clone()).unwrap(),
            ));
            store.bootstrap(bootstrap()).unwrap();
            let before = fs::read(&path).unwrap();
            policy.answer(answer);
            assert!(
                matches!(
                    store.issue_sync(member_issue("member", "credential-member")),
                    Err(LocalStoreError::Conflict)
                ),
                "{answer:?}"
            );
            assert!(
                matches!(
                    store.provision_surface(
                        "panel",
                        "panel".into(),
                        "panel".into(),
                        vec!["machines.read".into(), "agents.read".into()],
                        130,
                        None
                    ),
                    Err(LocalStoreError::Conflict)
                ),
                "{answer:?}"
            );
            assert_eq!(fs::read(&path).unwrap(), before, "{answer:?}");
            drop(store);
            assert_eq!(
                RegistryFile::open(trusted, relative, policy.clone()).is_ok(),
                answer.is_ok(),
                "{answer:?}"
            );
            // A fresh registry cannot be bootstrapped under it either.
            let fresh = root.path().join("fresh/credentials.v1.json");
            let (trusted, relative) = trusted_root(&fresh);
            let store = SignInStore::new(Arc::new(
                RegistryFile::open(trusted, relative, policy.clone()).unwrap(),
            ));
            assert!(
                matches!(store.bootstrap(bootstrap()), Err(LocalStoreError::Conflict)),
                "{answer:?}"
            );
            assert!(!store.is_initialized(), "{answer:?}");
        }
    }

    #[test]
    fn opening_a_schema_3_registry_file_does_not_rewrite_it() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let (trusted, relative) = trusted_root(&path);
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let file = Arc::new(RegistryFile::open(trusted, relative, policy.clone()).unwrap());
        let sign_in = SignInStore::new(Arc::clone(&file));
        sign_in.bootstrap(bootstrap()).unwrap();
        drop(sign_in);
        drop(file);

        let before_bytes = fs::read(&path).unwrap();
        let before_meta = fs::metadata(&path).unwrap();
        let before_mtime = before_meta.modified().unwrap();
        #[cfg(unix)]
        let before_ino = {
            use std::os::unix::fs::MetadataExt;
            before_meta.ino()
        };

        let reopened = RegistryFile::open(trusted, relative, policy).unwrap();
        assert!(reopened.is_initialized());

        let after_bytes = fs::read(&path).unwrap();
        let after_meta = fs::metadata(&path).unwrap();
        assert_eq!(after_bytes, before_bytes);
        assert_eq!(after_meta.modified().unwrap(), before_mtime);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(after_meta.ino(), before_ino);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_writes_across_distinct_stores_sharing_one_registry_file_keep_monotonic_revisions(
    ) {
        use nessa_auth::application::group_admin::{
            GroupAdmin, GroupChangeRequest, OwnerWorkStores, WorkStore,
        };
        use nessa_auth::domain::{GroupChange, GroupId, GroupName};

        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let (trusted, relative) = trusted_root(&path);
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let file = Arc::new(RegistryFile::open(trusted, relative, policy).unwrap());
        let sign_in = Arc::new(SignInStore::new(Arc::clone(&file)));
        let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
        sign_in.bootstrap(bootstrap()).unwrap();
        let revisions = sign_in.subscribe().unwrap();

        let org = OrganizationId::new("org-1").unwrap();
        let root_group = groups.groups_sync(&org).unwrap().groups[0].id.clone();

        let sign_in_writer = Arc::clone(&sign_in);
        let issue_task = tokio::spawn(async move {
            for index in 0..8 {
                let mut request = member_issue(
                    &format!("concurrent-req-{index}"),
                    &format!("concurrent-cred-{index}"),
                );
                request.principal.id = format!("concurrent-member-{index}");
                request.membership.id = format!("concurrent-membership-{index}");
                request.membership.principal_id = format!("concurrent-member-{index}");
                sign_in_writer.issue(request).await.unwrap();
            }
        });

        let groups_writer = Arc::clone(&groups);
        let group_task = tokio::spawn(async move {
            let empty_work = OwnerWorkStores {
                conversations: WorkStore::NotOpened,
                channels: WorkStore::NotOpened,
                issues: WorkStore::NotOpened,
                profiles: WorkStore::NotOpened,
                artifacts: WorkStore::NotOpened,
            };
            for index in 0..8 {
                loop {
                    let base_revision = groups_writer.groups_sync(&org).unwrap().revision;
                    let request = GroupChangeRequest {
                        organization: org.clone(),
                        initiator: PrincipalId::new("owner").unwrap(),
                        base_revision,
                        change: GroupChange::Create {
                            id: GroupId::new(format!("team-{index}")).unwrap(),
                            parent: root_group.clone(),
                            name: GroupName::new(format!("Team {index}")).unwrap(),
                        },
                        at: 200 + index as u64,
                    };
                    match groups_writer.change(request, &empty_work).await {
                        Ok(_) => break,
                        Err(nessa_auth::application::group_admin::GroupAdminError::RevisionConflict { .. }) => continue,
                        Err(other) => panic!("unexpected group change error: {other:?}"),
                    }
                }
            }
        });

        issue_task.await.unwrap();
        group_task.await.unwrap();

        let mut seen = Vec::new();
        while let Ok(rev) = revisions.try_recv() {
            seen.push(rev);
        }
        assert_eq!(seen.len(), 16);
        for pair in seen.windows(2) {
            assert_eq!(pair[1], pair[0] + 1);
        }
        assert_eq!(sign_in.revision().unwrap(), 17);
        assert_eq!(
            groups
                .groups_sync(&OrganizationId::new("org-1").unwrap())
                .unwrap()
                .groups
                .len(),
            9
        );
        assert_eq!(
            sign_in
                .list_sync(&ListCredentialsRequest {
                    organization_id: "org-1".into(),
                })
                .unwrap()
                .len(),
            9
        );
    }

    #[test]
    fn unhealthy_latch_from_one_store_fails_closed_across_all_sibling_stores() {
        use nessa_auth::application::app_credential::AppReaches;
        use nessa_auth::application::group_admin::{GroupAdmin, GroupClosureReader};
        use nessa_auth::application::org_publication::OrganizationRegistry;
        use nessa_auth::application::pairing::CredentialDeviceSource;
        use nessa_auth::application::people_admin::PersonAdmin;

        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("auth/credentials.v1.json");
        let (trusted, relative) = trusted_root(&path);
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let file = Arc::new(RegistryFile::open(trusted, relative, policy).unwrap());
        let sign_in = SignInStore::new(Arc::clone(&file));
        let groups = GroupStore::new(Arc::clone(&file));
        let orgs = OrganizationStore::new(Arc::clone(&file));
        let people = PeopleStore::new(Arc::clone(&file));
        let apps = AppStore::new(Arc::clone(&file));
        let devices = DeviceStore::new(Arc::clone(&file));
        sign_in.bootstrap(bootstrap()).unwrap();

        let org = OrganizationId::new("org-1").unwrap();
        let owner = PrincipalId::new("owner").unwrap();
        let cred = CredentialId::new("owner-credential").unwrap();

        file.fail_directory_sync.store(true, Ordering::Release);
        assert!(sign_in
            .revoke_sync(RevokeCredentialRequest {
                request_id: "trip-unhealthy".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "owner-credential".into(),
                revoked_at: 150,
            })
            .is_err());

        assert_eq!(sign_in.revision(), Err(AccessError::Unavailable));
        assert!(groups.groups_sync(&org).is_err());
        assert_eq!(groups.closure(&org, &owner), Err(AccessError::Unavailable));
        assert_eq!(ready(orgs.snapshot(&org)), Err(AccessError::Unavailable));
        assert!(ready(people.names(&org, std::slice::from_ref(&owner))).is_err());
        assert_eq!(apps.reach(&org, &owner, 150), Err(AccessError::Unavailable));
        assert_eq!(
            ready(devices.credential_device(&cred)),
            Err(AccessError::Unavailable)
        );
        assert!(ready(groups.owners(&org, &owner)).is_err());

        let shared_root = tempfile::tempdir().unwrap();
        let shared_marker = shared_root.path().join("namespace/registry");
        let (shared_trusted, _) = trusted_root(&shared_marker);
        let shared = Arc::new(nessa_deployment::infrastructure::MemoryRegistry::new());
        let old_sign_in = open_shared(shared_trusted, &shared, 1).unwrap();
        let old_groups = GroupStore::new(Arc::clone(old_sign_in.file()));
        let old_orgs = OrganizationStore::new(Arc::clone(old_sign_in.file()));
        old_sign_in.bootstrap(bootstrap()).unwrap();
        let _new_leader = open_shared(shared_trusted, &shared, 2).unwrap();

        assert!(matches!(
            old_sign_in.revoke_sync(RevokeCredentialRequest {
                request_id: "deposed-revoke".into(),
                issuer_principal_id: "owner".into(),
                credential_id: "owner-credential".into(),
                revoked_at: 150,
            }),
            Err(LocalStoreError::Deposed)
        ));
        assert_eq!(old_sign_in.revision(), Err(AccessError::Unavailable));
        assert!(old_groups.groups_sync(&org).is_err());
        assert_eq!(
            ready(old_orgs.snapshot(&org)),
            Err(AccessError::Unavailable)
        );
    }

    #[test]
    fn owner_windows_follow_owner_role_and_standing() {
        use nessa_auth::application::ports::PolicyEvaluator;
        struct FixedClock(u64);
        impl nessa_auth::application::ports::Clock for FixedClock {
            fn unix_seconds(&self) -> u64 {
                self.0
            }
            fn unix_milliseconds(&self) -> u64 {
                self.0 * 1_000
            }
        }
        struct StandingSwitch(
            Mutex<nessa_auth::application::ports::PersonStanding>,
            PrincipalId,
        );
        impl nessa_auth::application::ports::PersonStandings for StandingSwitch {
            fn standing(
                &self,
                principal: &PrincipalId,
            ) -> (nessa_auth::application::ports::PersonStanding, Option<u64>) {
                if principal == &self.1 {
                    (*self.0.lock().unwrap(), Some(1))
                } else {
                    (nessa_auth::application::ports::PersonStanding::Active, None)
                }
            }
        }

        let root = tempfile::tempdir().unwrap();
        let store = open_store(root.path().join("auth/credentials.v1.json")).unwrap();
        store.bootstrap(bootstrap()).unwrap();
        let policy = CedarPolicyEvaluator::new().unwrap();
        let audience = AudienceId::new("gateway-1").unwrap();
        let clock = FixedClock(110);

        let IssueCredentialOutcome::Issued {
            evidence: panel_evidence,
            metadata: panel_meta,
            ..
        } = store
            .provision_surface(
                "nessa-panel",
                "req-panel".into(),
                "cred-panel".into(),
                vec!["usage.manage".into(), "sessions.read".into()],
                105,
                None,
            )
            .unwrap()
        else {
            panic!("panel credential issued");
        };
        let IssueCredentialOutcome::Issued {
            evidence: window_evidence,
            metadata: window_meta,
            ..
        } = store
            .issue_window("cred-window".into(), &panel_meta.id, &clock, Some(300))
            .unwrap()
        else {
            panic!("window credential issued");
        };
        let IssueCredentialOutcome::Issued {
            metadata: reader_meta,
            ..
        } = store
            .provision_surface(
                "reader",
                "req-reader".into(),
                "cred-reader".into(),
                vec!["sessions.read".into()],
                106,
                None,
            )
            .unwrap()
        else {
            panic!("reader surface issued");
        };

        let authenticate = |evidence: &CredentialEvidence| {
            ready(
                nessa_auth::application::session::AuthenticateSession {
                    policy: &policy,
                    verifier: &store,
                    access: &store,
                    clock: &clock,
                }
                .execute(evidence, &audience),
            )
            .unwrap()
        };
        let panel_session = authenticate(&panel_evidence);
        let window_session = authenticate(&window_evidence);
        let panel_id = CredentialId::new(&panel_meta.id).unwrap();
        let window_id = CredentialId::new(&window_meta.id).unwrap();
        let reader_id = CredentialId::new(&reader_meta.id).unwrap();
        let gateway = Resource::new(
            OrganizationId::new("org-1").unwrap(),
            ResourceId::new("gateway-1").unwrap(),
        );
        let check = |session: &nessa_auth::application::session::AuthenticatedSession,
                     cred_id: &CredentialId,
                     action: &str| {
            let snapshot = ready(store.read(cred_id)).unwrap();
            let action = nessa_auth::domain::Action::new(action).unwrap();
            policy
                .evaluate(session.context(), &action, &gateway, &snapshot)
                .unwrap()
        };
        let set_owner_role = |role: MembershipRoleDto| {
            let mut slot = store.file.slot().unwrap();
            let current = slot.as_mut().unwrap();
            let owner_id = current.owner_membership_id.clone().unwrap();
            current
                .memberships
                .iter_mut()
                .find(|member| member.id == owner_id)
                .unwrap()
                .role = role;
            current.revision += 1;
            store.file.publish_snapshot(current.clone()).unwrap();
        };

        assert_eq!(
            ready(store.read(&panel_id)).unwrap().membership.role(),
            MembershipRole::Admin
        );
        assert_eq!(
            ready(store.read(&window_id)).unwrap().membership.role(),
            MembershipRole::Admin
        );
        assert_eq!(
            ready(store.read(&reader_id)).unwrap().membership.role(),
            MembershipRole::Member
        );
        assert_eq!(
            check(&panel_session, &panel_id, "usage.manage"),
            Decision::Allow
        );
        assert_eq!(
            check(&window_session, &window_id, "usage.manage"),
            Decision::Allow
        );

        set_owner_role(MembershipRoleDto::Member);
        assert_eq!(
            ready(store.read(&panel_id)).unwrap().membership.role(),
            MembershipRole::Member
        );
        assert_eq!(
            ready(store.read(&window_id)).unwrap().membership.role(),
            MembershipRole::Member
        );
        assert_eq!(
            ready(store.read(&reader_id)).unwrap().membership.role(),
            MembershipRole::Member
        );
        assert_eq!(
            check(&panel_session, &panel_id, "usage.manage"),
            Decision::Deny
        );
        assert_eq!(
            check(&window_session, &window_id, "usage.manage"),
            Decision::Deny
        );
        assert_eq!(
            check(&panel_session, &panel_id, "sessions.read"),
            Decision::Allow
        );
        assert_eq!(
            check(&window_session, &window_id, "sessions.read"),
            Decision::Allow
        );

        set_owner_role(MembershipRoleDto::Admin);
        assert_eq!(
            ready(store.read(&panel_id)).unwrap().membership.role(),
            MembershipRole::Admin
        );
        assert_eq!(
            ready(store.read(&window_id)).unwrap().membership.role(),
            MembershipRole::Admin
        );
        assert_eq!(
            ready(store.read(&reader_id)).unwrap().membership.role(),
            MembershipRole::Member
        );
        assert_eq!(
            check(&panel_session, &panel_id, "usage.manage"),
            Decision::Allow
        );
        assert_eq!(
            check(&window_session, &window_id, "usage.manage"),
            Decision::Allow
        );

        let standings = Arc::new(StandingSwitch(
            Mutex::new(nessa_auth::application::ports::PersonStanding::Suspended),
            PrincipalId::new("owner").unwrap(),
        ));
        store.set_person_standings(standings);
        assert_eq!(
            ready(store.read(&panel_id)).unwrap().standing,
            nessa_auth::application::ports::PersonStanding::Suspended
        );
        assert_eq!(
            ready(store.read(&window_id)).unwrap().standing,
            nessa_auth::application::ports::PersonStanding::Suspended
        );
        assert_eq!(
            check(&panel_session, &panel_id, "sessions.read"),
            Decision::Deny
        );
        assert_eq!(
            check(&window_session, &window_id, "sessions.read"),
            Decision::Deny
        );
    }
}

#[cfg(test)]
#[path = "../../tests/adapters/local/webhook_issue.rs"]
mod webhook_issue_tests;
#[cfg(test)]
#[path = "../../tests/adapters/local/window_issue.rs"]
mod window_issue_tests;
