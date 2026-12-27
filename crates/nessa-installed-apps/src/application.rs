//! What each apps method does, in order, against the store and the audit
//! ports. No method here reads a path, a socket or the clock itself.
use std::collections::BTreeMap;
use std::sync::Arc;

use nessa_app_package::{
    admit_inline_package, encode_inline_package, scaffold_inline_package,
    scaffold_inline_page_package, shipped_package, shipped_version, AppCommand,
    AppVersionPolicyEvaluator, AppView, DesktopRequest, InlinePackage, InlineRefusal,
    PackageManifest, ServerRuntime, TeamRules, VerifiedPackage, VersionAction, VersionDecision,
    VersionFacts, MAX_APPROVED_VERSIONS, MAX_PACKAGE_VERSION_BYTES,
};
use nessa_app_package::{
    AppEnding, AppSetup, AppsRequester, DroppedApproval, LoweredTrust, RenamedPermissions,
};
use nessa_apps_core::catalogue::{offered, Candidate, Held};
use nessa_apps_core::generation::Generation;
use nessa_apps_core::setup::{
    admitted, next_effect, recorded_after, SetupEffect, SetupFacts, SetupRefusal, SetupStep,
};
use nessa_apps_core::shipped::{
    MAX_SHIPPED_DESCRIPTION_BYTES, MAX_SHIPPED_NAME_BYTES, MAX_SHIPPED_VERSIONS, SHIPPED,
};
use nessa_apps_core::source::AppSource;
use nessa_apps_core::source_request::{next_step, HeldRequest, RequestStep, SourceAsk};
use nessa_apps_core::update::{
    decide, trust_of, widens, UpdateDecision, UpdateFacts, VersionTrust,
};
use nessa_auth::application::app_credential::{AppCredentials, AppRights};
use nessa_auth::application::ports::PortFuture;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_types::app_identity::{ExtensionAppId, MAX_EXTENSION_APP_ID_BYTES};
use nessa_types::app_rights::PluginRight;
use tokio::sync::watch;
use uuid::Uuid;

use super::records::AppRecords;
use super::store_work::{HeldStore, StoreRunner, StoreWorkLost};

/// Who asked: the owner's session, as the audit names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsCaller {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
    /// The gateway audience the owner signed in at.
    pub audience_id: String,
}

impl AppsCaller {
    fn asking(&self, request_id: &str) -> AppsRequester {
        AppsRequester {
            organization_id: self.organization_id.clone(),
            principal_id: self.principal_id.clone(),
            credential_id: self.credential_id.clone(),
            audience_id: self.audience_id.clone(),
            request_id: request_id.to_owned(),
        }
    }

    fn of(by: &AppsRequester) -> Self {
        Self {
            organization_id: by.organization_id.clone(),
            principal_id: by.principal_id.clone(),
            credential_id: by.credential_id.clone(),
            audience_id: by.audience_id.clone(),
        }
    }
}

/// The owner's session as the audit names it.
pub fn caller_of(session: &AuthenticatedSession) -> AppsCaller {
    let context = session.context();
    AppsCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
        audience_id: context.audience_id().as_str().to_owned(),
    }
}

/// Why an apps method was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsError {
    PackageInvalid,
    PackageTooLarge,
    ReviewStale,
    AlreadyInstalled,
    LimitReached,
    NotInstalled,
    StorageUnavailable,
    AuditUnavailable,
    /// The installed package requests no capability: it has nothing to
    /// sign in for.
    RequestsNothing,
    /// This request already issued a credential, whose secret is never
    /// answered twice.
    CredentialConflict,
    /// The credential store could not issue or revoke.
    CredentialsUnavailable,
    /// The app's conversations could not be counted, stopped or erased.
    ConversationsUnavailable,
    Blocked,
    TeamRulesFull,
    SourceMissing,
    RequestConflict,
    PermissionNotRequested,
}

pub const MAX_INSTALLED_APPS: usize = 256;

pub type ListingFits = fn(&[Installed]) -> bool;

pub const MAX_CATALOGUE_ENTRIES: usize = 264;

const _: () = assert!(MAX_CATALOGUE_ENTRIES == MAX_APPROVED_VERSIONS + MAX_SHIPPED_VERSIONS);

pub type CatalogueFits = fn(&[CatalogueEntry]) -> bool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueEntry {
    pub app_id: String,
    pub name: String,
    pub package_version: String,
    pub digest: String,
    pub description: Option<String>,
    pub trust: VersionTrust,
    pub requested_capabilities: Vec<PluginRight>,
    pub desktop: Vec<DesktopRequest>,
    pub replaces: Option<String>,
}

impl CatalogueEntry {
    fn largest_shipped() -> Self {
        Self {
            app_id: "a".repeat(MAX_EXTENSION_APP_ID_BYTES),
            name: "a".repeat(MAX_SHIPPED_NAME_BYTES),
            package_version: "1".repeat(MAX_PACKAGE_VERSION_BYTES),
            digest: "0".repeat(64),
            description: Some("a".repeat(MAX_SHIPPED_DESCRIPTION_BYTES)),
            trust: VersionTrust::MadeByNessa,
            requested_capabilities: Vec::new(),
            desktop: DesktopRequest::ALL.to_vec(),
            replaces: Some("0".repeat(64)),
        }
    }

    fn of(manifest: &PackageManifest, trust: VersionTrust) -> Self {
        let digest = manifest.digest();
        let shipped = (trust == VersionTrust::MadeByNessa)
            .then(|| shipped_version(manifest.app_id().as_str(), &digest))
            .flatten();
        Self {
            app_id: manifest.app_id().as_str().to_owned(),
            name: shipped.map_or_else(
                || manifest.app_id().as_str().to_owned(),
                |version| version.name.to_owned(),
            ),
            package_version: manifest.package_version().to_owned(),
            digest,
            description: shipped.map(|version| version.description.to_owned()),
            trust,
            requested_capabilities: requested_of(manifest),
            desktop: DesktopRequest::ALL
                .into_iter()
                .filter(|request| manifest.desktop().contains(request))
                .collect(),
            replaces: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalChange {
    Approve(InlinePackage),
    Withdraw,
}

impl From<InlineRefusal> for AppsError {
    fn from(refusal: InlineRefusal) -> Self {
        match refusal {
            InlineRefusal::InlineLimit => Self::PackageTooLarge,
            InlineRefusal::InvalidEncoding
            | InlineRefusal::ManifestInvalid
            | InlineRefusal::AssetInventory
            | InlineRefusal::AssetLength
            | InlineRefusal::AssetDigest => Self::PackageInvalid,
        }
    }
}

/// The verifier's findings, as the owner reviews them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub app_id: String,
    pub package_version: String,
    pub entrypoint: String,
    pub asset_count: usize,
    pub digest: String,
    /// What the app asks to do in Nessa, in a fixed order. Installing it
    /// approves exactly these.
    pub requested_capabilities: Vec<PluginRight>,
    /// A dynamic app's program: its entry, and what runs it. None for a
    /// static app.
    pub server: Option<(String, ServerRuntime)>,
    pub desktop: Vec<DesktopRequest>,
    pub views: Vec<AppView>,
    pub commands: Vec<AppCommand>,
    pub asks_for_sidebar: bool,
    pub trust: VersionTrust,
    pub source: Option<String>,
}

impl Review {
    fn of(package: &VerifiedPackage, trust: VersionTrust) -> Self {
        let manifest = package.manifest();
        Self {
            app_id: manifest.app_id().as_str().to_owned(),
            package_version: manifest.package_version().to_owned(),
            entrypoint: manifest.entrypoint().to_owned(),
            asset_count: package.assets().count(),
            digest: package.digest(),
            requested_capabilities: requested(package),
            server: manifest
                .server()
                .map(|server| (server.entry().to_owned(), server.runtime())),
            desktop: DesktopRequest::ALL
                .into_iter()
                .filter(|request| manifest.desktop().contains(request))
                .collect(),
            views: manifest.views().to_vec(),
            commands: manifest.commands().to_vec(),
            asks_for_sidebar: manifest.asks_for_sidebar(),
            trust,
            source: manifest.source().map(|source| source.as_str().to_owned()),
        }
    }
}

fn requested(package: &VerifiedPackage) -> Vec<PluginRight> {
    requested_of(package.manifest())
}

pub(super) fn requested_of(manifest: &PackageManifest) -> Vec<PluginRight> {
    manifest.requested_capabilities().iter().copied().collect()
}

fn asks_of(package: &VerifiedPackage) -> Vec<&'static str> {
    let desktop = package.manifest().desktop();
    requested(package)
        .into_iter()
        .map(PluginRight::as_str)
        .chain(
            DesktopRequest::ALL
                .into_iter()
                .filter(|request| desktop.contains(request))
                .map(DesktopRequest::as_str),
        )
        .collect()
}

/// One credential issued to an app. `secret` is answered once and kept
/// nowhere in the gateway.
pub struct IssuedAppCredential {
    pub credential_id: String,
    pub secret: String,
    pub expires_at: u64,
    pub rights: Vec<PluginRight>,
}

/// Why the credential store refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialRefusal {
    /// The request already issued, and its secret cannot be answered again.
    Conflict,
    Unavailable,
}

/// The credential store as installed apps use it: the owner issues and
/// revokes an app's credentials, and an app's session is checked against
/// the same store.
pub trait AppCredentialAuthority: Send + Sync {
    fn issue<'a>(
        &'a self,
        owner: &'a AuthenticatedSession,
        request_id: String,
        app: ExtensionAppId,
        rights: AppRights,
    ) -> PortFuture<'a, IssuedAppCredential, CredentialRefusal>;

    fn revoke_all<'a>(
        &'a self,
        organization: String,
        issuer: String,
        request_id: String,
        app: ExtensionAppId,
    ) -> PortFuture<'a, usize, CredentialRefusal>;

    /// App proof and revalidation, for an app's own session.
    fn sessions(&self) -> &dyn AppCredentials;

    /// The principal `app` signs in as under the owner, in the owner's
    /// organization at the audience `owner` signed in at: the owner of
    /// every conversation it starts, whether or not it holds a credential
    /// now.
    fn principal(
        &self,
        owner: &AppsCaller,
        app: &ExtensionAppId,
    ) -> Result<String, CredentialRefusal>;

    fn person(&self) -> Result<String, CredentialRefusal>;
}

/// An app as its own conversations know it: its principal, in the owner's
/// organization, acted for by the owner's credential (`surface_id`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppActor {
    pub organization_id: String,
    pub principal_id: String,
    pub acts_for: String,
    pub surface_id: String,
}

/// What one app's conversations are doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AppActivity {
    /// Every conversation it keeps, archived ones included.
    pub conversations: u64,
    /// How many of them are running a turn now.
    pub running: u64,
}

/// The conversation service could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConversationsUnavailable;

/// An app's own conversations, as the owner sees and ends them. Only ever
/// the conversations `app`'s principal owns: never the owner's, never
/// another app's. The conversation service decides each answer where the
/// work takes effect; nothing here counts, waits, or remembers.
pub trait AppConversations: Send + Sync {
    /// How many it keeps and how many are running.
    fn activity<'a>(
        &'a self,
        app: &'a AppActor,
    ) -> PortFuture<'a, AppActivity, ConversationsUnavailable>;

    /// Refuse its every create and send from now on, once each already
    /// admitted has landed, so a stop or a delete after this finds all of
    /// it.
    fn fence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable>;

    /// Admit its work again: it was issued a credential anew.
    fn unfence<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, (), ConversationsUnavailable>;

    /// Stop each running one, as when Stop is pressed in it; how many.
    /// Answers once each has settled.
    fn stop_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable>;

    /// Delete every one; how many. `Ok` once none is left to any command.
    fn erase_all<'a>(&'a self, app: &'a AppActor) -> PortFuture<'a, u64, ConversationsUnavailable>;

    fn remove_project<'a>(
        &'a self,
        owner: &'a AppsCaller,
        app: &'a AppActor,
        request_id: String,
        project: String,
    ) -> PortFuture<'a, u64, ConversationsUnavailable>;
}

pub trait AppProjects: Send + Sync {
    fn make_project<'a>(
        &'a self,
        owner: &'a AppsCaller,
        app: &'a AppActor,
        request_id: String,
        name: String,
    ) -> PortFuture<'a, String, ConversationsUnavailable>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupChoice {
    pub turned_off: Option<Vec<PluginRight>>,
    pub sidebar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptChoice {
    pub turned_off: Vec<PluginRight>,
    pub sidebar: bool,
}

/// One installed app, as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub app_id: String,
    pub package_version: String,
    pub digest: String,
    pub source: Option<String>,
    pub views: Vec<AppView>,
    pub commands: Vec<AppCommand>,
    pub keeps_sessions: bool,
    pub mounted_sidebar: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppPermissions {
    pub requested: Vec<PluginRight>,
    pub turned_off: Vec<PluginRight>,
}

impl AppPermissions {
    pub(super) fn chosen(
        &self,
        requested: Vec<PluginRight>,
        turned_off: Option<Vec<PluginRight>>,
    ) -> Self {
        let turned_off = turned_off.unwrap_or_else(|| {
            let still_on: Vec<_> = self
                .on()
                .into_iter()
                .filter(|held| requested.contains(held))
                .collect();
            let newly_wide = requested.iter().copied().filter(|each| {
                each.starts_off() && !still_on.iter().any(|held| held.includes(*each))
            });
            self.turned_off.iter().copied().chain(newly_wide).collect()
        });
        Self::of(requested, &turned_off)
    }

    pub(super) fn stored(requested: Vec<PluginRight>, turned_off: &[String]) -> Self {
        let turned_off: Vec<_> = turned_off
            .iter()
            .filter_map(|name| PluginRight::named(name))
            .collect();
        Self::of(requested, &turned_off)
    }

    pub(super) fn of(requested: Vec<PluginRight>, turned_off: &[PluginRight]) -> Self {
        let turned_off = requested
            .iter()
            .copied()
            .filter(|each| turned_off.iter().any(|off| each.includes(*off)))
            .collect();
        Self {
            requested,
            turned_off,
        }
    }

    pub(super) fn turned(&self, permission: PluginRight, on: bool) -> Self {
        let mut turned_off = self.turned_off.clone();
        if on {
            turned_off.retain(|each| !permission.includes(*each));
        } else {
            turned_off.push(permission);
        }
        Self::of(self.requested.clone(), &turned_off)
    }

    pub fn on(&self) -> Vec<PluginRight> {
        self.requested
            .iter()
            .copied()
            .filter(|each| !self.turned_off.contains(each))
            .collect()
    }
}

/// The store could not do what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreRefusal {
    AlreadyInstalled,
    NotInstalled,
    Full,
    Unavailable,
}

/// The private store of installed packages. Every load verifies the bytes.
pub trait AppStore: AppRecords + Send {
    fn runner(&self) -> StoreRunner;
    fn install(
        &mut self,
        package: &VerifiedPackage,
        trust: VersionTrust,
        install_id: &str,
        choice: &KeptChoice,
    ) -> Result<(), StoreRefusal>;
    fn update(
        &mut self,
        package: &VerifiedPackage,
        install_id: &str,
        turned_off: &[PluginRight],
    ) -> Result<AppSetup, StoreRefusal>;
    fn setup(&mut self, app: &ExtensionAppId) -> Result<Option<AppSetup>, StoreRefusal>;
    fn record_step(
        &mut self,
        app: &ExtensionAppId,
        install_id: &str,
        step: SetupStep,
        made: Option<String>,
    ) -> Result<AppSetup, StoreRefusal>;
    fn bump_generation(&mut self, app: &ExtensionAppId) -> Result<Generation, StoreRefusal>;
    fn set_turned_off(
        &mut self,
        app: &ExtensionAppId,
        turned_off: &[PluginRight],
    ) -> Result<AppSetup, StoreRefusal>;
    fn inventory(&mut self) -> Result<Vec<Installed>, StoreRefusal>;
    fn set_mounted(
        &mut self,
        app: &ExtensionAppId,
        sidebar: bool,
    ) -> Result<Installed, StoreRefusal>;
    fn load(&mut self, app: &ExtensionAppId) -> Result<Option<VerifiedPackage>, StoreRefusal>;
    fn remove(&mut self, app: &ExtensionAppId) -> Result<(), StoreRefusal>;
    fn team_rules(&mut self) -> Result<TeamRules, StoreRefusal>;
    fn approve(&mut self, package: &VerifiedPackage) -> Result<bool, StoreRefusal>;
    fn withdraw(&mut self, app: &ExtensionAppId, digest: &str) -> Result<bool, StoreRefusal>;
    fn approved_manifests(&mut self) -> Result<Vec<PackageManifest>, StoreRefusal>;
    fn load_approved(
        &mut self,
        app: &ExtensionAppId,
        digest: &str,
    ) -> Result<Option<VerifiedPackage>, StoreRefusal>;
    fn dropped_approvals(&mut self) -> Result<Vec<DroppedApproval>, StoreRefusal>;
    fn forget_dropped(&mut self, dropped: &DroppedApproval) -> Result<(), StoreRefusal>;
    fn lowered_trust(&mut self) -> Result<Vec<LoweredTrust>, StoreRefusal>;
    fn forget_lowered(&mut self, lowered: &LoweredTrust) -> Result<(), StoreRefusal>;
    fn renamed_permissions(&mut self) -> Result<Vec<RenamedPermissions>, StoreRefusal>;
    fn forget_renamed(&mut self, renamed: &RenamedPermissions) -> Result<(), StoreRefusal>;
    fn set_blocked(
        &mut self,
        source: &AppSource,
        blocked: bool,
        by: &AppsRequester,
    ) -> Result<bool, StoreRefusal>;
    fn source_request(
        &mut self,
        by: &AppsRequester,
    ) -> Result<Option<HeldRequest<AppSource>>, StoreRefusal>;
    fn finish_source_request(&mut self, by: &AppsRequester) -> Result<(), StoreRefusal>;
    fn block_ended(&mut self, by: &AppsRequester) -> Result<Vec<String>, StoreRefusal>;
    fn manifest(&mut self, app: &ExtensionAppId) -> Result<Option<PackageManifest>, StoreRefusal>;
    fn begin_ending(&mut self, ending: &AppEnding) -> Result<(), StoreRefusal>;
    fn ending(&mut self, app: &ExtensionAppId) -> Result<Option<AppEnding>, StoreRefusal>;
    fn removals_unrecorded(&mut self) -> Result<Vec<AppEnding>, StoreRefusal>;
    fn forget_ending(
        &mut self,
        app: &ExtensionAppId,
        operation_id: &str,
    ) -> Result<(), StoreRefusal>;
}

/// A consequential change, at one of its phases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppsEvent {
    InstallRequested {
        digest: String,
        package_version: String,
        trust: &'static str,
        turned_off: Vec<&'static str>,
        sidebar: bool,
    },
    Installed {
        digest: String,
    },
    InstallFailed {
        reason: &'static str,
    },
    UpdateAsked {
        from_digest: String,
        digest: String,
        package_version: String,
        trust: &'static str,
        installed_trust: &'static str,
        widened: bool,
    },
    UpdateRequested {
        from_digest: String,
        digest: String,
        package_version: String,
        trust: &'static str,
        installed_trust: &'static str,
        widened: bool,
        approved_by: UpdateApprover,
        turned_off: Vec<&'static str>,
    },
    Updated {
        from_digest: String,
        digest: String,
        generation: u64,
    },
    UpdateFailed {
        from_digest: String,
        digest: String,
        reason: &'static str,
    },
    UninstallRequested {
        package_version: String,
    },
    Uninstalled,
    UninstallFailed {
        reason: &'static str,
    },
    PermissionChangeRequested {
        permission: &'static str,
        before: bool,
        on: bool,
        also: Vec<&'static str>,
    },
    PermissionChanged {
        permission: &'static str,
        before: bool,
        on: bool,
        also: Vec<&'static str>,
        generation: u64,
    },
    PermissionChangeFailed {
        permission: &'static str,
        before: bool,
        on: bool,
        also: Vec<&'static str>,
        reason: &'static str,
        stored: bool,
    },
    SetupStepped {
        step: SetupStep,
        made: Option<String>,
    },
    SetupFailed {
        reason: &'static str,
    },
    RecordDeleteRequested {
        key: String,
        revision: u64,
    },
    RecordDeleted {
        key: String,
        revision: Option<u64>,
    },
    RecordDeleteFailed {
        key: String,
        revision: u64,
        reason: &'static str,
    },
    /// A credential was issued to the app, holding these capabilities.
    CredentialIssued {
        credential_id: String,
        capabilities: Vec<&'static str>,
        generation: u64,
    },
    /// The app's live credentials were revoked.
    CredentialsRevoked {
        revoked: usize,
    },
    /// The owner stopped the app's running conversations, or revoking or
    /// uninstalling it did: none of it was left running.
    ConversationsStopped,
    /// Uninstalling deleted the app's conversations: none of it was left.
    ConversationsErased,
    ProjectRemoved {
        project: String,
        chats: u64,
    },
    MountChangeRequested {
        before: bool,
        sidebar: bool,
    },
    MountChanged {
        before: bool,
        sidebar: bool,
    },
    MountChangeFailed {
        before: bool,
        sidebar: bool,
        reason: &'static str,
    },
    ApprovalChangeRequested {
        digest: String,
        before: bool,
        approved: bool,
    },
    ApprovalChanged {
        digest: String,
        before: bool,
        approved: bool,
    },
    ApprovalChangeFailed {
        digest: String,
        before: bool,
        approved: bool,
        reason: &'static str,
    },
    ApprovalDropped {
        digest: String,
    },
    TrustLowered {
        install_id: String,
        package_version: Option<String>,
        before: &'static str,
        after: &'static str,
    },
    PermissionsRenamed {
        install_id: String,
        requested: (Vec<String>, Vec<String>),
        turned_off: (Vec<String>, Vec<String>),
    },
    SourceBlockRequested {
        source: String,
        before: bool,
        blocked: bool,
    },
    SourceBlockChanged {
        source: String,
        before: bool,
        blocked: bool,
        ended: Vec<String>,
    },
    SourceBlockFailed {
        source: String,
        before: bool,
        blocked: bool,
        stored: bool,
        ended: Vec<String>,
        failed: Vec<String>,
        reason: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateApprover {
    SignatureCheck,
    Person,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateApproval {
    pub reviewed_digest: String,
    pub turned_off: Option<Vec<PluginRight>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    Updated {
        app: Installed,
        setup: AppSetup,
        review: Box<Review>,
    },
    Asked {
        review: Review,
        turned_off: Vec<PluginRight>,
        added: Vec<PluginRight>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppsCause {
    CallerRequested,
    SourceBlocked { source: AppSource },
    StoreUpgraded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsRecord {
    pub operation_id: String,
    pub request_id: String,
    pub app_id: String,
    pub caller: AppsCaller,
    pub cause: AppsCause,
    pub event: AppsEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuditUnavailable;

/// Durable evidence of each install and uninstall.
pub trait AppsAudit: Send + Sync {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable>;
}

pub struct InstalledApps {
    /// One change or read at a time: SQLite is synchronous, and each change
    /// must see what the last one left.
    store: HeldStore<Box<dyn AppStore>>,
    audit: Arc<dyn AppsAudit>,
    /// The credential store, when this gateway issues app credentials.
    credentials: Option<Arc<dyn AppCredentialAuthority>>,
    /// One install or uninstall at a time, from its first read to its last
    /// record: what a change read is still there when it changes it.
    changes: tokio::sync::Mutex<()>,
    changed: watch::Sender<u64>,
    /// The room every connection's held transfers share.
    transfer_room: Arc<super::transfer::TransferRoom>,
    versions: Arc<dyn AppVersionPolicyEvaluator>,
    listing_fits: ListingFits,
    catalogue_fits: CatalogueFits,
    pub(super) record_changes: super::record_changes::RecordChanges,
}

/// A package and what the verifier found in it.
pub struct Checked {
    pub package: InlinePackage,
    pub review: Review,
}

struct Changing<'a> {
    _held: tokio::sync::MutexGuard<'a, ()>,
    changed: &'a watch::Sender<u64>,
}

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        self.changed
            .send_modify(|count| *count = count.wrapping_add(1));
    }
}

impl InstalledApps {
    async fn changing(&self) -> Changing<'_> {
        Changing {
            _held: self.changes.lock().await,
            changed: &self.changed,
        }
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    pub fn new(
        store: Box<dyn AppStore>,
        audit: Arc<dyn AppsAudit>,
        versions: Arc<dyn AppVersionPolicyEvaluator>,
        listing_fits: ListingFits,
        catalogue_fits: CatalogueFits,
    ) -> Self {
        let runner = store.runner();
        Self {
            store: HeldStore::new(store, runner),
            audit,
            credentials: None,
            changes: tokio::sync::Mutex::new(()),
            changed: watch::Sender::new(0),
            transfer_room: Arc::default(),
            versions,
            listing_fits,
            catalogue_fits,
            record_changes: Default::default(),
        }
    }

    pub fn settle_unrecorded(&self) -> Result<usize, AppsError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| AppsError::StorageUnavailable)?;
        let mut settled = 0;
        let mut failed = None;
        let mut keep = |outcome: Result<(), AppsError>| match outcome {
            Ok(()) => settled += 1,
            Err(error) => {
                failed.get_or_insert(error);
            }
        };
        match store.dropped_approvals() {
            Ok(dropped) => {
                for drop in &dropped {
                    keep(
                        self.record_drop(drop)
                            .and_then(|()| store.forget_dropped(drop).map_err(store_error)),
                    );
                }
            }
            Err(refusal) => keep(Err(store_error(refusal))),
        }
        match store.lowered_trust() {
            Ok(lowered) => {
                for lower in &lowered {
                    keep(
                        self.record_lowered(lower)
                            .and_then(|()| store.forget_lowered(lower).map_err(store_error)),
                    );
                }
            }
            Err(refusal) => keep(Err(store_error(refusal))),
        }
        match store.renamed_permissions() {
            Ok(renamed) => {
                for rename in &renamed {
                    keep(
                        self.record_renamed(rename)
                            .and_then(|()| store.forget_renamed(rename).map_err(store_error)),
                    );
                }
            }
            Err(refusal) => keep(Err(store_error(refusal))),
        }
        match store.removals_unrecorded() {
            Ok(removed) => {
                for ending in &removed {
                    keep(self.record_removal(ending).and_then(|()| {
                        store
                            .forget_ending(&ending.app, &ending.operation_id)
                            .map_err(store_error)
                    }));
                }
            }
            Err(refusal) => keep(Err(store_error(refusal))),
        }
        failed.map_or(Ok(settled), Err)
    }

    fn record_removal(&self, ending: &AppEnding) -> Result<(), AppsError> {
        self.record_caused(
            &ending.operation_id,
            &ending.by.request_id,
            ending.app.as_str(),
            &AppsCaller::of(&ending.by),
            &cause_of(ending),
            AppsEvent::Uninstalled,
        )
    }

    async fn settle_removal(&self, ending: AppEnding) -> Result<(), AppsError> {
        self.record_removal(&ending)?;
        self.with_store(move |store| store.forget_ending(&ending.app, &ending.operation_id))
            .await?
            .map_err(store_error)
    }

    async fn settle_removals(&self) -> Result<(), AppsError> {
        let removed = self
            .with_store(|store| store.removals_unrecorded())
            .await?
            .map_err(store_error)?;
        for ending in removed {
            self.settle_removal(ending).await?;
        }
        Ok(())
    }

    async fn ending(&self, app: &ExtensionAppId) -> Result<Option<AppEnding>, AppsError> {
        let app = app.clone();
        self.with_store(move |store| store.ending(&app))
            .await?
            .map_err(store_error)
    }

    pub async fn admits(&self, app: &ExtensionAppId) -> Result<(), AppsError> {
        let held = app.clone();
        let (manifest, ending, team) = self
            .with_store(move |store| {
                Ok((
                    store.manifest(&held)?,
                    store.ending(&held)?,
                    store.team_rules()?,
                ))
            })
            .await?
            .map_err(store_error)?;
        let manifest = manifest.ok_or(AppsError::NotInstalled)?;
        admitted(
            !self.allows(&manifest, &team, VersionAction::Install),
            ending.is_some(),
        )
        .map_err(setup_refused)
    }

    fn record_drop(&self, dropped: &DroppedApproval) -> Result<(), AppsError> {
        let operation_id = format!(
            "store-upgrade-{}-{}-{}",
            dropped.store_version,
            dropped.app.as_str(),
            dropped.digest
        );
        self.record_upgrade(
            &operation_id,
            &dropped.app,
            AppsEvent::ApprovalDropped {
                digest: dropped.digest.clone(),
            },
        )
    }

    fn record_lowered(&self, lowered: &LoweredTrust) -> Result<(), AppsError> {
        let operation_id = format!(
            "store-upgrade-{}-trust-{}-{}",
            lowered.store_version,
            lowered.app.as_str(),
            lowered.install_id
        );
        self.record_upgrade(
            &operation_id,
            &lowered.app,
            AppsEvent::TrustLowered {
                install_id: lowered.install_id.clone(),
                package_version: lowered.package_version.clone(),
                before: trust_name(lowered.before),
                after: trust_name(VersionTrust::Local),
            },
        )
    }

    fn record_renamed(&self, renamed: &RenamedPermissions) -> Result<(), AppsError> {
        let operation_id = format!(
            "store-upgrade-{}-permissions-{}-{}",
            renamed.store_version,
            renamed.app.as_str(),
            renamed.install_id
        );
        let named = |names: &[String]| -> Vec<_> {
            names
                .iter()
                .filter_map(|name| PluginRight::named(name))
                .collect()
        };
        let (requested_before, requested) = &renamed.requested;
        let after = AppPermissions::stored(named(requested), &renamed.turned_off.1);
        let spelled =
            |rights: &[PluginRight]| rights.iter().map(|each| each.as_str().to_owned()).collect();
        self.record_upgrade(
            &operation_id,
            &renamed.app,
            AppsEvent::PermissionsRenamed {
                install_id: renamed.install_id.clone(),
                requested: (requested_before.clone(), spelled(&after.requested)),
                turned_off: (renamed.turned_off.0.clone(), spelled(&after.turned_off)),
            },
        )
    }

    fn record_upgrade(
        &self,
        operation_id: &str,
        app: &ExtensionAppId,
        event: AppsEvent,
    ) -> Result<(), AppsError> {
        self.record_caused(
            operation_id,
            operation_id,
            app.as_str(),
            &AppsCaller {
                organization_id: String::new(),
                principal_id: String::new(),
                credential_id: String::new(),
                audience_id: String::new(),
            },
            &AppsCause::StoreUpgraded,
            event,
        )
    }

    async fn settle_upgrade(&self, app: &ExtensionAppId) -> Result<(), AppsError> {
        let lowered = self
            .with_store(|store| store.lowered_trust())
            .await?
            .map_err(store_error)?;
        for lower in lowered {
            if &lower.app != app {
                continue;
            }
            self.record_lowered(&lower)?;
            self.with_store(move |store| store.forget_lowered(&lower))
                .await?
                .map_err(store_error)?;
        }
        let renamed = self
            .with_store(|store| store.renamed_permissions())
            .await?
            .map_err(store_error)?;
        for rename in renamed {
            if &rename.app != app {
                continue;
            }
            self.record_renamed(&rename)?;
            self.with_store(move |store| store.forget_renamed(&rename))
                .await?
                .map_err(store_error)?;
        }
        Ok(())
    }

    async fn settle_drop(&self, app: &ExtensionAppId, digest: &str) -> Result<(), AppsError> {
        let dropped = self
            .with_store(|store| store.dropped_approvals())
            .await?
            .map_err(store_error)?;
        for drop in dropped {
            if &drop.app != app || drop.digest != digest {
                continue;
            }
            self.record_drop(&drop)?;
            self.with_store(move |store| store.forget_dropped(&drop))
                .await?
                .map_err(store_error)?;
        }
        Ok(())
    }

    /// The transfers of one new connection, in the gateway's shared room.
    pub fn connection_transfers(&self) -> super::transfer::Transfers {
        super::transfer::Transfers::new(Arc::clone(&self.transfer_room))
    }

    pub async fn set_up(
        &self,
        caller: &AppsCaller,
        projects: &dyn AppProjects,
        app: &ExtensionAppId,
    ) -> Result<AppSetup, AppsError> {
        self.set_up_install(caller, projects, app, None).await
    }

    pub async fn set_up_install(
        &self,
        caller: &AppsCaller,
        projects: &dyn AppProjects,
        app: &ExtensionAppId,
        expected: Option<&str>,
    ) -> Result<AppSetup, AppsError> {
        let _change = self.changing().await;
        let mut setup = self.read_setup(app).await?;
        if expected.is_some_and(|expected| expected != setup.install_id) {
            return Err(AppsError::NotInstalled);
        }
        let install_id = setup.install_id.clone();
        let blocked = !self.installable(app).await?;
        let ended = self.ending(app).await?.is_some();
        for _ in SetupStep::ALL {
            let facts = SetupFacts {
                recorded: setup.step,
                blocked,
                ended,
            };
            let effect = next_effect(facts).map_err(setup_refused)?;
            let made = match effect {
                SetupEffect::Done => return Ok(setup),
                SetupEffect::GoLive => Ok(None),
                SetupEffect::MakeProject => {
                    let actor = self
                        .actor(caller, app)?
                        .ok_or(AppsError::CredentialsUnavailable)?;
                    projects
                        .make_project(
                            caller,
                            &actor,
                            format!("{install_id}:project"),
                            app.as_str().to_owned(),
                        )
                        .await
                        .map(Some)
                        .map_err(|ConversationsUnavailable| "project_unavailable")
                }
            };
            let made = match made {
                Ok(made) => made,
                Err(failed) => {
                    self.record_or_log(
                        &Uuid::new_v4().to_string(),
                        &install_id,
                        app.as_str(),
                        caller,
                        AppsEvent::SetupFailed { reason: failed },
                    );
                    return Err(AppsError::ConversationsUnavailable);
                }
            };
            let step = recorded_after(effect);
            self.record(
                &install_id,
                &install_id,
                app.as_str(),
                caller,
                AppsEvent::SetupStepped {
                    step,
                    made: made.clone(),
                },
            )?;
            let held = app.clone();
            let id = install_id.clone();
            setup = self
                .with_store(move |store| store.record_step(&held, &id, step, made))
                .await?
                .map_err(store_error)?;
        }
        Ok(setup)
    }

    pub async fn read_setup(&self, app: &ExtensionAppId) -> Result<AppSetup, AppsError> {
        let held = app.clone();
        self.with_store(move |store| store.setup(&held))
            .await?
            .map_err(store_error)?
            .ok_or(AppsError::NotInstalled)
    }

    /// Issue and revoke app credentials through `credentials`. Without it,
    /// an app has nothing to sign in with.
    pub fn with_credentials(mut self, credentials: Arc<dyn AppCredentialAuthority>) -> Self {
        self.credentials = Some(credentials);
        self
    }

    /// The credential store an app's session is checked against.
    pub fn credentials(&self) -> Option<&Arc<dyn AppCredentialAuthority>> {
        self.credentials.as_ref()
    }

    /// Issue `app` a credential holding exactly what its installed package
    /// requests, revoking any it held before. Under the change lock, so an
    /// uninstall cannot pass between the read and the issue.
    pub async fn issue_credential(
        &self,
        owner: &AuthenticatedSession,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        app: ExtensionAppId,
        digest: Option<&str>,
    ) -> Result<IssuedAppCredential, AppsError> {
        let credentials = self
            .credentials
            .as_ref()
            .ok_or(AppsError::CredentialsUnavailable)?;
        let _change = self.changing().await;
        let held = {
            let app = app.clone();
            self.with_store(move |store| store.load(&app)).await?
        };
        let package = match held {
            Ok(Some(package)) => package,
            Ok(None) => return Err(AppsError::NotInstalled),
            Err(_) => return Err(AppsError::StorageUnavailable),
        };
        self.admits(&app).await?;
        let setup = {
            let app = app.clone();
            self.with_store(move |store| store.setup(&app)).await?
        }
        .map_err(store_error)?;
        if !admits_use(setup.as_ref(), conversations.is_some()) {
            return Err(AppsError::NotInstalled);
        }
        if digest.is_some_and(|digest| digest != package.digest()) {
            return Err(AppsError::ReviewStale);
        }
        let generation = setup.as_ref().map_or(0, |setup| setup.generation.get());
        let turned_off = setup.map(|setup| setup.turned_off).unwrap_or_default();
        let accepted = AppPermissions::stored(requested(&package), &turned_off).on();
        let [first, rest @ ..] = accepted.as_slice() else {
            return Err(AppsError::RequestsNothing);
        };
        let rights = AppRights::new(*first, rest);
        let issued = credentials
            .issue(owner, request_id.clone(), app.clone(), rights)
            .await
            .map_err(credential_error)?;
        // A credential with no issued record is not handed out: take it back
        // (the app keeps nothing live) and say the audit is unavailable.
        let recorded = self.record(
            &Uuid::new_v4().to_string(),
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::CredentialIssued {
                credential_id: issued.credential_id.clone(),
                capabilities: issued.rights.iter().map(|right| right.as_str()).collect(),
                generation,
            },
        );
        if let Err(error) = recorded {
            if let Err(refusal) = credentials
                .revoke_all(
                    caller.organization_id.clone(),
                    caller.principal_id.clone(),
                    unrecorded_key(&request_id),
                    app.clone(),
                )
                .await
            {
                tracing::error!(
                    app = app.as_str(),
                    ?refusal,
                    "an app credential with no issued record could not be revoked"
                );
            }
            return Err(error);
        }
        // A fence a revoke left is lifted only once it holds a credential
        // anew; a fence that cannot be lifted leaves the app refused, never
        // admitted beyond what was decided.
        if let (Some(conversations), Some(actor)) = (conversations, self.actor(&caller, &app)?) {
            conversations
                .unfence(&actor)
                .await
                .map_err(|ConversationsUnavailable| AppsError::ConversationsUnavailable)?;
        }
        Ok(issued)
    }

    pub async fn permissions(&self, app: ExtensionAppId) -> Result<AppPermissions, AppsError> {
        self.with_store(move |store| {
            let setup = store.setup(&app)?.ok_or(StoreRefusal::NotInstalled)?;
            let manifest = store.manifest(&app)?.ok_or(StoreRefusal::NotInstalled)?;
            Ok(AppPermissions::stored(
                requested_of(&manifest),
                &setup.turned_off,
            ))
        })
        .await?
        .map_err(store_error)
    }

    pub async fn set_permission(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        app: ExtensionAppId,
        permission: PluginRight,
        on: bool,
    ) -> Result<AppPermissions, AppsError> {
        let _change = self.changing().await;
        let held = self.permissions(app.clone()).await?;
        if !held.requested.contains(&permission) {
            return Err(AppsError::PermissionNotRequested);
        }
        self.settle_upgrade(&app).await?;
        let before = !held.turned_off.contains(&permission);
        let turned = held.turned(permission, on);
        let also: Vec<_> = held
            .requested
            .iter()
            .filter(|each| **each != permission)
            .filter(|each| held.turned_off.contains(each) != turned.turned_off.contains(each))
            .map(|each| each.as_str())
            .collect();
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::PermissionChangeRequested {
                permission: permission.as_str(),
                before,
                on,
                also: also.clone(),
            },
        )?;
        let ended = self
            .revoke_and_end(
                conversations,
                &caller,
                &AppsCause::CallerRequested,
                &request_id,
                &app,
                End::Fence,
            )
            .await;
        let changed = match ended {
            Ok(_) => {
                let app = app.clone();
                let turned_off = turned.turned_off;
                self.with_store(move |store| store.set_turned_off(&app, &turned_off))
                    .await
                    .and_then(|outcome| outcome.map_err(store_error))
            }
            Err(error) => Err(error),
        };
        if let Err(error) = &changed {
            let error = *error;
            self.record_or_log(
                &operation_id,
                &request_id,
                app.as_str(),
                &caller,
                AppsEvent::PermissionChangeFailed {
                    permission: permission.as_str(),
                    before,
                    on,
                    also,
                    reason: reason(error),
                    stored: false,
                },
            );
            return Err(error);
        }
        let setup = changed?;
        self.record(
            &operation_id,
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::PermissionChanged {
                permission: permission.as_str(),
                before,
                on,
                also,
                generation: setup.generation.get(),
            },
        )?;
        Ok(AppPermissions::stored(held.requested, &setup.turned_off))
    }

    pub async fn revoke_credentials(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        app: ExtensionAppId,
    ) -> Result<usize, AppsError> {
        let _change = self.changing().await;
        self.revoke_and_end(
            conversations,
            &caller,
            &AppsCause::CallerRequested,
            &request_id,
            &app,
            End::Fence,
        )
        .await
    }

    /// Revoke every credential `app` holds, fence its conversations, and
    /// stop or erase them: each step is the service's own, and each is
    /// taken whatever a record before it met. A lost record is answered
    /// once the work is done, so audit never keeps its turns going, and a
    /// retry under the same request id writes it.
    async fn revoke_and_end(
        &self,
        conversations: Option<&dyn AppConversations>,
        caller: &AppsCaller,
        cause: &AppsCause,
        request_id: &str,
        app: &ExtensionAppId,
        end: End,
    ) -> Result<usize, AppsError> {
        let revoked = self.revoke(caller, cause, request_id, app).await?;
        if let Some(conversations) = conversations {
            self.end_conversations(conversations, caller, cause, request_id, app, end)
                .await?;
        }
        revoked.recorded.map(|()| revoked.credentials)
    }

    async fn revoke(
        &self,
        caller: &AppsCaller,
        cause: &AppsCause,
        request_id: &str,
        app: &ExtensionAppId,
    ) -> Result<Revoked, AppsError> {
        let Some(credentials) = self.credentials.as_ref() else {
            return Ok(Revoked {
                credentials: 0,
                recorded: Ok(()),
            });
        };
        let revoked = credentials
            .revoke_all(
                caller.organization_id.clone(),
                caller.principal_id.clone(),
                revoke_key(cause, request_id, app),
                app.clone(),
            )
            .await
            .map_err(credential_error)?;
        let recorded = if revoked > 0 {
            self.record_caused(
                &Uuid::new_v4().to_string(),
                request_id,
                app.as_str(),
                caller,
                cause,
                AppsEvent::CredentialsRevoked { revoked },
            )
        } else {
            Ok(())
        };
        Ok(Revoked {
            credentials: revoked,
            recorded,
        })
    }

    /// Fence `actor`'s conversations, then stop or erase them, and record
    /// that it was done; how many.
    async fn end_conversations(
        &self,
        conversations: &dyn AppConversations,
        caller: &AppsCaller,
        cause: &AppsCause,
        request_id: &str,
        app: &ExtensionAppId,
        end: End,
    ) -> Result<u64, AppsError> {
        let Some(actor) = self.actor(caller, app)? else {
            return Ok(0);
        };
        let actor = &actor;
        let unavailable = |ConversationsUnavailable| AppsError::ConversationsUnavailable;
        let (done, event) = match end {
            End::Stop => (
                conversations.stop_all(actor).await.map_err(unavailable)?,
                AppsEvent::ConversationsStopped,
            ),
            End::Fence => {
                conversations.fence(actor).await.map_err(unavailable)?;
                (
                    conversations.stop_all(actor).await.map_err(unavailable)?,
                    AppsEvent::ConversationsStopped,
                )
            }
            End::Erase => {
                conversations.fence(actor).await.map_err(unavailable)?;
                (
                    conversations.erase_all(actor).await.map_err(unavailable)?,
                    AppsEvent::ConversationsErased,
                )
            }
        };
        self.record_caused(
            &Uuid::new_v4().to_string(),
            request_id,
            app.as_str(),
            caller,
            cause,
            event,
        )?;
        Ok(done)
    }

    /// The app as its own conversations know it, acted for by `owner`;
    /// `None` when this gateway issues no app credentials, so no app could
    /// have started any.
    fn actor(
        &self,
        owner: &AppsCaller,
        app: &ExtensionAppId,
    ) -> Result<Option<AppActor>, AppsError> {
        let Some(credentials) = self.credentials.as_ref() else {
            return Ok(None);
        };
        let principal_id = credentials
            .principal(owner, app)
            .map_err(credential_error)?;
        Ok(Some(AppActor {
            organization_id: owner.organization_id.clone(),
            principal_id,
            acts_for: credentials.person().map_err(credential_error)?,
            surface_id: owner.credential_id.clone(),
        }))
    }

    /// What each installed app's conversations are doing, in the order of
    /// `apps`; `None` for one whose conversations could not be counted.
    pub async fn activity(
        &self,
        owner: &AppsCaller,
        conversations: Option<&dyn AppConversations>,
        apps: &[Installed],
    ) -> Vec<Option<AppActivity>> {
        let mut found = Vec::with_capacity(apps.len());
        for installed in apps {
            let counted = async {
                let app = ExtensionAppId::new(installed.app_id.clone()).ok()?;
                let Some(actor) = self.actor(owner, &app).ok()? else {
                    return Some(AppActivity::default());
                };
                match conversations {
                    Some(conversations) => conversations.activity(&actor).await.ok(),
                    None => Some(AppActivity::default()),
                }
            };
            found.push(counted.await);
        }
        found
    }

    /// Stop every running conversation `app` started; how many. The app
    /// keeps its credential and may start more.
    pub async fn stop(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        app: ExtensionAppId,
    ) -> Result<u64, AppsError> {
        let _change = self.changing().await;
        let installed = {
            let app = app.clone();
            self.with_store(move |store| store.load(&app)).await?
        };
        match installed {
            Ok(Some(_)) => {}
            Ok(None) => return Err(AppsError::NotInstalled),
            Err(_) => return Err(AppsError::StorageUnavailable),
        }
        let Some(conversations) = conversations else {
            return Ok(0);
        };
        self.end_conversations(
            conversations,
            &caller,
            &AppsCause::CallerRequested,
            &request_id,
            &app,
            End::Stop,
        )
        .await
    }

    /// The starter package for a new app: static, or with a server that
    /// `server` runs. Nothing is kept.
    pub async fn starter(
        &self,
        app_id: String,
        package_version: String,
        server: Option<ServerRuntime>,
    ) -> Result<Checked, AppsError> {
        let package = scaffold_inline_package(app_id, package_version, server)?;
        let review = self.review(&package).await?;
        Ok(Checked { package, review })
    }

    /// The static starter package opening on `page`, one HTML file made into
    /// an app. Nothing is kept.
    pub async fn page_starter(
        &self,
        app_id: String,
        package_version: String,
        page: &[u8],
    ) -> Result<Checked, AppsError> {
        let package = scaffold_inline_page_package(app_id, package_version, page)?;
        let review = self.review(&package).await?;
        Ok(Checked { package, review })
    }

    /// What the verifier finds in `package`. Nothing is kept.
    pub async fn review(&self, package: &InlinePackage) -> Result<Review, AppsError> {
        let verified = admit_inline_package(package)?;
        let team = self.team_rules().await?;
        Ok(Review::of(&verified, self.trust(&verified, &team)))
    }

    fn trust(&self, package: &VerifiedPackage, team: &TeamRules) -> VersionTrust {
        self.trust_of(package.manifest(), team)
    }

    fn trust_of(&self, manifest: &PackageManifest, team: &TeamRules) -> VersionTrust {
        trust_of(
            self.allows(manifest, team, VersionAction::Install),
            self.allows(manifest, team, VersionAction::MadeByNessa),
            self.allows(manifest, team, VersionAction::InstallOnCheck),
        )
    }

    fn allows(&self, manifest: &PackageManifest, team: &TeamRules, action: VersionAction) -> bool {
        let digest = manifest.digest();
        let facts = VersionFacts {
            app: manifest.app_id(),
            digest: &digest,
            source: manifest.source(),
            team,
        };
        self.versions.decide(&facts, action) == VersionDecision::Allow
    }

    async fn team_rules(&self) -> Result<TeamRules, AppsError> {
        self.with_store(|store| store.team_rules())
            .await?
            .map_err(store_error)
    }

    async fn installable(&self, app: &ExtensionAppId) -> Result<bool, AppsError> {
        let held = app.clone();
        let package = self
            .with_store(move |store| store.load(&held))
            .await?
            .map_err(store_error)?
            .ok_or(AppsError::NotInstalled)?;
        let team = self.team_rules().await?;
        Ok(self.allows(package.manifest(), &team, VersionAction::Install))
    }

    pub(super) async fn with_store<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut dyn AppStore) -> T + Send + 'static,
    ) -> Result<T, AppsError> {
        self.store
            .away(move |store| work(store.as_mut()))
            .await
            .map_err(|StoreWorkLost| AppsError::StorageUnavailable)
    }

    pub(super) fn record(
        &self,
        operation_id: &str,
        request_id: &str,
        app_id: &str,
        caller: &AppsCaller,
        event: AppsEvent,
    ) -> Result<(), AppsError> {
        self.record_caused(
            operation_id,
            request_id,
            app_id,
            caller,
            &AppsCause::CallerRequested,
            event,
        )
    }

    fn record_caused(
        &self,
        operation_id: &str,
        request_id: &str,
        app_id: &str,
        caller: &AppsCaller,
        cause: &AppsCause,
        event: AppsEvent,
    ) -> Result<(), AppsError> {
        self.audit
            .record(&AppsRecord {
                operation_id: operation_id.to_owned(),
                request_id: request_id.to_owned(),
                app_id: app_id.to_owned(),
                caller: caller.clone(),
                cause: cause.clone(),
                event,
            })
            .map_err(|_| AppsError::AuditUnavailable)
    }

    /// A record of a refused change. What the caller hears does not change;
    /// a record that cannot be kept is logged.
    pub(super) fn record_or_log(
        &self,
        operation_id: &str,
        request_id: &str,
        app_id: &str,
        caller: &AppsCaller,
        event: AppsEvent,
    ) {
        self.record_or_log_caused(
            operation_id,
            request_id,
            app_id,
            caller,
            &AppsCause::CallerRequested,
            event,
        );
    }

    fn record_or_log_caused(
        &self,
        operation_id: &str,
        request_id: &str,
        app_id: &str,
        caller: &AppsCaller,
        cause: &AppsCause,
        event: AppsEvent,
    ) {
        if self
            .record_caused(operation_id, request_id, app_id, caller, cause, event)
            .is_err()
        {
            tracing::error!(operation_id, app_id, "an apps record could not be kept");
        }
    }

    /// Install `package`, only if its digest is the one the owner reviewed.
    /// Retrying after it installed answers the same app once the outcome is
    /// recorded: an install whose outcome could not be recorded is recorded
    /// by the retry, and a retry that cannot record it is refused too.
    pub async fn install(
        &self,
        caller: AppsCaller,
        request_id: String,
        package: &InlinePackage,
        reviewed_digest: &str,
        choice: SetupChoice,
    ) -> Result<Installed, AppsError> {
        self.install_new(caller, request_id, package, reviewed_digest, choice)
            .await
            .map(|(installed, _)| installed)
    }

    pub async fn install_new(
        &self,
        caller: AppsCaller,
        request_id: String,
        package: &InlinePackage,
        reviewed_digest: &str,
        choice: SetupChoice,
    ) -> Result<(Installed, Option<String>), AppsError> {
        let verified = admit_inline_package(package)?;
        let _change = self.changing().await;
        let team = self.team_rules().await?;
        let review = Review::of(&verified, self.trust(&verified, &team));
        if review.digest != reviewed_digest {
            return Err(AppsError::ReviewStale);
        }
        if review.trust == VersionTrust::Blocked {
            return Err(AppsError::Blocked);
        }
        let choice = KeptChoice {
            turned_off: AppPermissions::default()
                .chosen(review.requested_capabilities.clone(), choice.turned_off)
                .turned_off,
            sidebar: choice.sidebar && review.asks_for_sidebar,
        };
        let app = verified.manifest().app_id().clone();
        let installed = Installed {
            app_id: review.app_id.clone(),
            package_version: review.package_version.clone(),
            digest: review.digest.clone(),
            source: review.source.clone(),
            views: review.views.clone(),
            commands: review.commands.clone(),
            keeps_sessions: verified.manifest().keeps_sessions(),
            mounted_sidebar: choice.sidebar,
        };
        // The same bytes already installed: a retry, answered as it was.
        let held = {
            let app = app.clone();
            self.with_store(move |store| store.load(&app)).await?
        };
        self.settle_upgrade(&app).await?;
        let ending = self.ending(&app).await?;
        match held {
            Ok(Some(_)) if ending.is_some() => return Err(AppsError::AlreadyInstalled),
            Ok(Some(existing)) if existing.digest() == review.digest => {
                let mounted_sidebar = self
                    .with_store(|store| store.inventory())
                    .await?
                    .map_err(|_| AppsError::StorageUnavailable)?
                    .into_iter()
                    .find(|entry| entry.app_id == review.app_id)
                    .map(|entry| entry.mounted_sidebar)
                    .unwrap_or(false);
                let chosen = {
                    let app = app.clone();
                    self.with_store(move |store| store.setup(&app)).await?
                }
                .map_err(store_error)?;
                let mut asked: Vec<&str> = choice
                    .turned_off
                    .iter()
                    .map(|capability| capability.as_str())
                    .collect();
                asked.sort_unstable();
                asked.dedup();
                let same = chosen.as_ref().is_none_or(|chosen| {
                    chosen
                        .chosen_off
                        .iter()
                        .map(String::as_str)
                        .eq(asked.iter().copied())
                        && chosen.chosen_sidebar == choice.sidebar
                });
                if !same {
                    return Err(AppsError::AlreadyInstalled);
                }
                // The bytes match, but only a record says the operation
                // ended: this retry's own outcome record says so.
                self.record(
                    &Uuid::new_v4().to_string(),
                    &request_id,
                    &review.app_id,
                    &caller,
                    AppsEvent::Installed {
                        digest: review.digest,
                    },
                )?;
                return Ok((
                    Installed {
                        mounted_sidebar,
                        ..installed
                    },
                    chosen.map(|chosen| chosen.install_id),
                ));
            }
            Ok(Some(_)) => return Err(AppsError::AlreadyInstalled),
            Ok(None) => {}
            Err(_) => return Err(AppsError::StorageUnavailable),
        }
        if let Some(removed) = ending {
            self.settle_removal(removed).await?;
        }
        // Counted under the change lock, so two installs cannot both pass.
        let mut listed = self
            .with_store(|store| store.inventory())
            .await?
            .map_err(|_| AppsError::StorageUnavailable)?;
        if listed.len() >= MAX_INSTALLED_APPS {
            return Err(AppsError::LimitReached);
        }
        listed.push(Installed {
            app_id: review.app_id.clone(),
            package_version: review.package_version.clone(),
            digest: review.digest.clone(),
            source: review.source.clone(),
            views: review.views.clone(),
            commands: review.commands.clone(),
            keeps_sessions: verified.manifest().keeps_sessions(),
            mounted_sidebar: true,
        });
        if !(self.listing_fits)(&listed) {
            return Err(AppsError::LimitReached);
        }
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &request_id,
            &review.app_id,
            &caller,
            AppsEvent::InstallRequested {
                digest: review.digest.clone(),
                package_version: review.package_version.clone(),
                trust: trust_name(review.trust),
                turned_off: choice
                    .turned_off
                    .iter()
                    .map(|capability| capability.as_str())
                    .collect(),
                sidebar: choice.sidebar,
            },
        )?;
        let trust = review.trust;
        let outcome = self
            .with_store({
                let install_id = operation_id.clone();
                move |store| store.install(&verified, trust, &install_id, &choice)
            })
            .await
            .and_then(|outcome| {
                outcome.map_err(|refusal| match refusal {
                    StoreRefusal::AlreadyInstalled => AppsError::AlreadyInstalled,
                    StoreRefusal::NotInstalled | StoreRefusal::Full | StoreRefusal::Unavailable => {
                        AppsError::StorageUnavailable
                    }
                })
            });
        if let Err(error) = outcome {
            self.record_or_log(
                &operation_id,
                &request_id,
                &review.app_id,
                &caller,
                AppsEvent::InstallFailed {
                    reason: reason(error),
                },
            );
            return Err(error);
        }
        // Installed but not recorded is never answered as a success.
        self.record(
            &operation_id,
            &request_id,
            &review.app_id,
            &caller,
            AppsEvent::Installed {
                digest: review.digest,
            },
        )?;
        Ok((installed, Some(operation_id)))
    }

    pub async fn update(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        package: &InlinePackage,
        approval: Option<UpdateApproval>,
    ) -> Result<UpdateOutcome, AppsError> {
        let verified = admit_inline_package(package)?;
        let _change = self.changing().await;
        let team = self.team_rules().await?;
        let review = Review::of(&verified, self.trust(&verified, &team));
        if approval
            .as_ref()
            .is_some_and(|approval| approval.reviewed_digest != review.digest)
        {
            return Err(AppsError::ReviewStale);
        }
        if review.trust == VersionTrust::Blocked {
            return Err(AppsError::Blocked);
        }
        let app = verified.manifest().app_id().clone();
        let existing = {
            let app = app.clone();
            self.with_store(move |store| store.load(&app)).await?
        }
        .map_err(store_error)?
        .ok_or(AppsError::NotInstalled)?;
        self.admits(&app).await?;
        self.settle_upgrade(&app).await?;
        let setup = {
            let app = app.clone();
            self.with_store(move |store| store.setup(&app)).await?
        }
        .map_err(store_error)?;
        if !admits_use(setup.as_ref(), conversations.is_some()) {
            return Err(AppsError::NotInstalled);
        }
        let setup = setup.ok_or(AppsError::NotInstalled)?;
        let from_digest = existing.digest();
        if from_digest == review.digest {
            self.record(
                &Uuid::new_v4().to_string(),
                &request_id,
                &review.app_id,
                &caller,
                AppsEvent::Updated {
                    from_digest: from_digest.clone(),
                    digest: review.digest.clone(),
                    generation: setup.generation.get(),
                },
            )?;
            let app = self.listed(&review.app_id).await?;
            return Ok(UpdateOutcome::Updated {
                app,
                setup,
                review: Box::new(review),
            });
        }
        let listed: Vec<Installed> = self
            .with_store(|store| store.inventory())
            .await?
            .map_err(|_| AppsError::StorageUnavailable)?
            .into_iter()
            .map(|entry| {
                if entry.app_id == review.app_id {
                    Installed {
                        package_version: review.package_version.clone(),
                        digest: review.digest.clone(),
                        source: review.source.clone(),
                        views: review.views.clone(),
                        commands: review.commands.clone(),
                        ..entry
                    }
                } else {
                    entry
                }
            })
            .collect();
        if !(self.listing_fits)(&listed) {
            return Err(AppsError::LimitReached);
        }
        let widened = widens(&asks_of(&existing), &asks_of(&verified));
        let permissions = AppPermissions::stored(requested(&existing), &setup.turned_off);
        let still_off = permissions
            .chosen(review.requested_capabilities.clone(), None)
            .turned_off;
        let (approved_by, turned_off) = match approval {
            Some(approval) => (
                UpdateApprover::Person,
                permissions
                    .chosen(review.requested_capabilities.clone(), approval.turned_off)
                    .turned_off,
            ),
            None => match decide(UpdateFacts {
                installed: setup.trust,
                trust: review.trust,
                signature_ok: true,
                widens_permissions: widened,
            }) {
                UpdateDecision::Install => (UpdateApprover::SignatureCheck, still_off),
                UpdateDecision::Refuse => return Err(AppsError::Blocked),
                UpdateDecision::AskPerson => {
                    self.record(
                        &Uuid::new_v4().to_string(),
                        &request_id,
                        &review.app_id,
                        &caller,
                        AppsEvent::UpdateAsked {
                            from_digest,
                            digest: review.digest.clone(),
                            package_version: review.package_version.clone(),
                            trust: trust_name(review.trust),
                            installed_trust: trust_name(setup.trust),
                            widened,
                        },
                    )?;
                    let held = requested(&existing);
                    return Ok(UpdateOutcome::Asked {
                        added: review
                            .requested_capabilities
                            .iter()
                            .copied()
                            .filter(|capability| !held.contains(capability))
                            .collect(),
                        review,
                        turned_off: still_off,
                    });
                }
            },
        };
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &request_id,
            &review.app_id,
            &caller,
            AppsEvent::UpdateRequested {
                from_digest: from_digest.clone(),
                digest: review.digest.clone(),
                package_version: review.package_version.clone(),
                trust: trust_name(review.trust),
                installed_trust: trust_name(setup.trust),
                widened,
                approved_by,
                turned_off: turned_off
                    .iter()
                    .map(|capability| capability.as_str())
                    .collect(),
            },
        )?;
        let ended = self
            .revoke_and_end(
                conversations,
                &caller,
                &AppsCause::CallerRequested,
                &request_id,
                &app,
                End::Fence,
            )
            .await;
        let updated = match ended {
            Ok(_) => {
                let install_id = setup.install_id.clone();
                self.with_store(move |store| store.update(&verified, &install_id, &turned_off))
                    .await
                    .and_then(|outcome| outcome.map_err(store_error))
            }
            Err(error) => Err(error),
        };
        let updated = match updated {
            Ok(updated) => updated,
            Err(error) => {
                self.record_or_log(
                    &operation_id,
                    &request_id,
                    &review.app_id,
                    &caller,
                    AppsEvent::UpdateFailed {
                        from_digest,
                        digest: review.digest.clone(),
                        reason: reason(error),
                    },
                );
                return Err(error);
            }
        };
        self.record(
            &operation_id,
            &request_id,
            &review.app_id,
            &caller,
            AppsEvent::Updated {
                from_digest,
                digest: review.digest.clone(),
                generation: updated.generation.get(),
            },
        )?;
        let app = self.listed(&review.app_id).await?;
        Ok(UpdateOutcome::Updated {
            app,
            setup: updated,
            review: Box::new(review),
        })
    }

    async fn listed(&self, app_id: &str) -> Result<Installed, AppsError> {
        let app_id = app_id.to_owned();
        self.with_store(|store| store.inventory())
            .await?
            .map_err(store_error)?
            .into_iter()
            .find(|entry| entry.app_id == app_id)
            .ok_or(AppsError::NotInstalled)
    }

    /// Every installed app, in identity order.
    pub async fn installed(&self) -> Result<Vec<Installed>, AppsError> {
        self.with_store(|store| store.inventory())
            .await?
            .map_err(|_| AppsError::StorageUnavailable)
    }

    pub async fn set_mounted(
        &self,
        caller: AppsCaller,
        request_id: String,
        app: ExtensionAppId,
        sidebar: bool,
    ) -> Result<Installed, AppsError> {
        let app_id = app.as_str().to_owned();
        let _change = self.changing().await;
        let existing = self
            .with_store(|store| store.inventory())
            .await?
            .map_err(|_| AppsError::StorageUnavailable)?
            .into_iter()
            .find(|entry| entry.app_id == app_id)
            .ok_or(AppsError::NotInstalled)?;
        let before = existing.mounted_sidebar;
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &request_id,
            &app_id,
            &caller,
            AppsEvent::MountChangeRequested { before, sidebar },
        )?;
        let outcome = self
            .with_store(move |store| store.set_mounted(&app, sidebar))
            .await
            .and_then(|result| {
                result.map_err(|refusal| match refusal {
                    StoreRefusal::NotInstalled => AppsError::NotInstalled,
                    StoreRefusal::AlreadyInstalled
                    | StoreRefusal::Full
                    | StoreRefusal::Unavailable => AppsError::StorageUnavailable,
                })
            });
        let updated = match outcome {
            Ok(updated) => updated,
            Err(error) => {
                self.record_or_log(
                    &operation_id,
                    &request_id,
                    &app_id,
                    &caller,
                    AppsEvent::MountChangeFailed {
                        before,
                        sidebar,
                        reason: reason(error),
                    },
                );
                return Err(error);
            }
        };
        self.record(
            &operation_id,
            &request_id,
            &app_id,
            &caller,
            AppsEvent::MountChanged { before, sidebar },
        )?;
        Ok(updated)
    }

    /// One installed app's verified bytes.
    pub async fn read(&self, app: ExtensionAppId) -> Result<Checked, AppsError> {
        let verified = self
            .with_store(move |store| store.load(&app))
            .await?
            .map_err(|_| AppsError::StorageUnavailable)?
            .ok_or(AppsError::NotInstalled)?;
        let package = encode_inline_package(&verified)?;
        let team = self.team_rules().await?;
        Ok(Checked {
            package,
            review: Review::of(&verified, self.trust(&verified, &team)),
        })
    }

    /// Remove one app and everything it holds. Its credentials are revoked
    /// first: an app that could still sign in is never answered as removed.
    pub async fn uninstall(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        app: ExtensionAppId,
    ) -> Result<String, AppsError> {
        let _change = self.changing().await;
        let app_id = app.as_str().to_owned();
        self.tear_down(
            &caller,
            &AppsCause::CallerRequested,
            conversations,
            &request_id,
            app,
            &mut Vec::new(),
        )
        .await
        .map(|()| app_id)
    }

    async fn tear_down(
        &self,
        caller: &AppsCaller,
        cause: &AppsCause,
        conversations: Option<&dyn AppConversations>,
        request_id: &str,
        app: ExtensionAppId,
        removed: &mut Vec<String>,
    ) -> Result<(), AppsError> {
        let app_id = app.as_str().to_owned();
        let lowered = self.settle_upgrade(&app).await;
        if let Some(owed) = self.ending(&app).await?.filter(|ending| ending.removed) {
            let asked = caller.asking(request_id);
            let same = same_request(&owed.by, &asked) && cause_of(&owed) == *cause;
            if same {
                lowered?;
            }
            self.settle_removal(owed).await?;
            if same {
                return Ok(());
            }
        }
        let held = {
            let app = app.clone();
            self.with_store(move |store| store.load(&app)).await?
        };
        let package_version = match held {
            Ok(Some(package)) => package.manifest().package_version().to_owned(),
            Ok(None) => return Err(AppsError::NotInstalled),
            Err(_) => return Err(AppsError::StorageUnavailable),
        };
        let operation_id = Uuid::new_v4().to_string();
        let revoked = self.revoke(caller, cause, request_id, &app).await?;
        let ending = AppEnding {
            app: app.clone(),
            operation_id: operation_id.clone(),
            by: caller.asking(request_id),
            blocked_source: match cause {
                AppsCause::SourceBlocked { source } => Some(source.clone()),
                AppsCause::CallerRequested | AppsCause::StoreUpgraded => None,
            },
            removed: false,
        };
        self.with_store({
            let ending = ending.clone();
            move |store| store.begin_ending(&ending)
        })
        .await?
        .map_err(store_error)?;
        if let Some(conversations) = conversations {
            self.end_conversations(conversations, caller, cause, request_id, &app, End::Erase)
                .await?;
        }
        lowered?;
        revoked.recorded?;
        let project = {
            let app = app.clone();
            self.with_store(move |store| store.setup(&app))
                .await?
                .map_err(store_error)?
        }
        .and_then(|setup| setup.project_id);
        if let (Some(project), Some(conversations), Some(actor)) =
            (project, conversations, self.actor(caller, &app)?)
        {
            let chats = conversations
                .remove_project(caller, &actor, request_id.to_owned(), project.clone())
                .await
                .map_err(|ConversationsUnavailable| AppsError::ConversationsUnavailable)?;
            self.record_caused(
                &Uuid::new_v4().to_string(),
                request_id,
                &app_id,
                caller,
                cause,
                AppsEvent::ProjectRemoved { project, chats },
            )?;
        }
        self.record_caused(
            &operation_id,
            request_id,
            &app_id,
            caller,
            cause,
            AppsEvent::UninstallRequested { package_version },
        )?;
        let outcome = self
            .with_store(move |store| store.remove(&app))
            .await
            .and_then(|outcome| {
                outcome.map_err(|refusal| match refusal {
                    StoreRefusal::NotInstalled => AppsError::NotInstalled,
                    StoreRefusal::AlreadyInstalled
                    | StoreRefusal::Full
                    | StoreRefusal::Unavailable => AppsError::StorageUnavailable,
                })
            });
        if let Err(error) = outcome {
            self.record_or_log_caused(
                &operation_id,
                request_id,
                &app_id,
                caller,
                cause,
                AppsEvent::UninstallFailed {
                    reason: reason(error),
                },
            );
            return Err(error);
        }
        removed.push(app_id);
        self.record_removal(&ending)?;
        self.forget_recorded(ending).await;
        Ok(())
    }

    async fn forget_recorded(&self, ending: AppEnding) {
        let app_id = ending.app.as_str().to_owned();
        let forgotten = self
            .with_store(move |store| store.forget_ending(&ending.app, &ending.operation_id))
            .await
            .and_then(|outcome| outcome.map_err(store_error));
        if let Err(error) = forgotten {
            tracing::error!(
                app = app_id,
                ?error,
                "a recorded removal is still kept as owed; the next start records it again as the same record"
            );
        }
    }

    pub async fn approve_version(
        &self,
        caller: AppsCaller,
        request_id: String,
        app: ExtensionAppId,
        digest: String,
        change: ApprovalChange,
    ) -> Result<bool, AppsError> {
        let package = match &change {
            ApprovalChange::Approve(package) => {
                let verified = admit_inline_package(package)?;
                if *verified.manifest().app_id() != app || verified.digest() != digest {
                    return Err(AppsError::ReviewStale);
                }
                if !self.can_be_vouched_for(&verified) {
                    return Err(AppsError::SourceMissing);
                }
                Some(verified)
            }
            ApprovalChange::Withdraw => None,
        };
        let approved = package.is_some();
        let _change = self.changing().await;
        self.settle_drop(&app, &digest).await?;
        let before = self
            .team_rules()
            .await?
            .approved()
            .any(|(held, held_digest)| *held == app && held_digest == digest);
        let operation_id = Uuid::new_v4().to_string();
        self.record(
            &operation_id,
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::ApprovalChangeRequested {
                digest: digest.clone(),
                before,
                approved,
            },
        )?;
        let stored = match package {
            Some(package) if !before => self.keep_approval(package).await,
            Some(_) => Ok(()),
            None => {
                let app = app.clone();
                let digest = digest.clone();
                self.with_store(move |store| store.withdraw(&app, &digest))
                    .await
                    .and_then(|outcome| outcome.map(|_| ()).map_err(store_error))
            }
        };
        if let Err(error) = stored {
            self.record_or_log(
                &operation_id,
                &request_id,
                app.as_str(),
                &caller,
                AppsEvent::ApprovalChangeFailed {
                    digest,
                    before,
                    approved,
                    reason: reason(error),
                },
            );
            return Err(error);
        }
        self.record(
            &operation_id,
            &request_id,
            app.as_str(),
            &caller,
            AppsEvent::ApprovalChanged {
                digest,
                before,
                approved,
            },
        )?;
        Ok(before != approved)
    }

    fn can_be_vouched_for(&self, package: &VerifiedPackage) -> bool {
        let digest = package.digest();
        let app = package.manifest().app_id();
        self.versions.decide(
            &VersionFacts {
                app,
                digest: &digest,
                source: package.manifest().source(),
                team: &TeamRules::new([(app.clone(), digest.clone())], []),
            },
            VersionAction::InstallOnCheck,
        ) == VersionDecision::Allow
    }

    async fn keep_approval(&self, package: VerifiedPackage) -> Result<(), AppsError> {
        let mut largest = vec![CatalogueEntry::largest_shipped(); MAX_SHIPPED_VERSIONS];
        let manifests = self
            .with_store(|store| store.approved_manifests())
            .await?
            .map_err(store_error)?;
        largest.extend(
            manifests
                .iter()
                .chain(std::iter::once(package.manifest()))
                .map(|manifest| CatalogueEntry::of(manifest, VersionTrust::ApprovedByTeam)),
        );
        if !(self.catalogue_fits)(&largest) {
            return Err(AppsError::TeamRulesFull);
        }
        self.with_store(move |store| store.approve(&package))
            .await?
            .map(|_| ())
            .map_err(store_error)
    }

    pub async fn catalogue(&self) -> Result<Vec<CatalogueEntry>, AppsError> {
        let team = self.team_rules().await?;
        let manifests = self
            .with_store(|store| store.approved_manifests())
            .await?
            .map_err(store_error)?;
        let installed = self
            .with_store(|store| {
                store
                    .inventory()?
                    .into_iter()
                    .map(|entry| {
                        let app = ExtensionAppId::new(entry.app_id.clone())
                            .map_err(|_| StoreRefusal::Unavailable)?;
                        let setup = store.setup(&app)?;
                        Ok(Held {
                            app: entry.app_id,
                            digest: entry.digest,
                            trust: setup
                                .as_ref()
                                .map_or(VersionTrust::Local, |setup| setup.trust),
                            live: admits_use(setup.as_ref(), true) && store.ending(&app)?.is_none(),
                        })
                    })
                    .collect::<Result<Vec<_>, StoreRefusal>>()
            })
            .await?
            .map_err(store_error)?;
        let shipped: Vec<VerifiedPackage> = SHIPPED
            .iter()
            .filter_map(|version| match shipped_package(version) {
                Ok(package) => Some(package),
                Err(refusal) => {
                    tracing::error!(
                        app = version.app,
                        ?refusal,
                        "a shipped app does not verify; it is not offered"
                    );
                    None
                }
            })
            .collect();
        let entries: Vec<CatalogueEntry> = shipped
            .iter()
            .map(VerifiedPackage::manifest)
            .chain(manifests.iter())
            .map(|manifest| CatalogueEntry::of(manifest, self.trust_of(manifest, &team)))
            .collect();
        let candidates = entries
            .into_iter()
            .map(|entry| Candidate {
                app: entry.app_id.clone(),
                digest: entry.digest.clone(),
                trust: entry.trust,
                entry,
            })
            .collect();
        let digests: BTreeMap<String, String> = installed
            .iter()
            .map(|held| (held.app.clone(), held.digest.clone()))
            .collect();
        let mut listed: Vec<CatalogueEntry> = offered(candidates, installed)
            .into_iter()
            .map(|candidate| CatalogueEntry {
                replaces: digests.get(&candidate.app).cloned(),
                ..candidate.entry
            })
            .collect();
        listed.sort_by(|left, right| {
            (
                &left.name,
                &left.package_version,
                &left.app_id,
                &left.digest,
            )
                .cmp(&(
                    &right.name,
                    &right.package_version,
                    &right.app_id,
                    &right.digest,
                ))
        });
        Ok(listed)
    }

    pub async fn catalogue_read(
        &self,
        app: ExtensionAppId,
        digest: String,
    ) -> Result<Checked, AppsError> {
        let entry = self
            .catalogue()
            .await?
            .into_iter()
            .find(|entry| entry.app_id == app.as_str() && entry.digest == digest)
            .ok_or(AppsError::NotInstalled)?;
        let verified = match entry.trust {
            VersionTrust::MadeByNessa => shipped_version(app.as_str(), &digest)
                .and_then(|version| shipped_package(version).ok())
                .ok_or(AppsError::NotInstalled)?,
            VersionTrust::ApprovedByTeam | VersionTrust::Local | VersionTrust::Blocked => self
                .with_store(move |store| store.load_approved(&app, &digest))
                .await?
                .map_err(store_error)?
                .ok_or(AppsError::NotInstalled)?,
        };
        Ok(Checked {
            package: encode_inline_package(&verified)?,
            review: Review::of(&verified, entry.trust),
        })
    }

    pub async fn block_source(
        &self,
        caller: AppsCaller,
        conversations: Option<&dyn AppConversations>,
        request_id: String,
        source: AppSource,
        blocked: bool,
    ) -> Result<Vec<String>, AppsError> {
        let _change = self.changing().await;
        let before = self
            .team_rules()
            .await?
            .blocked()
            .any(|held| *held == source);
        let by = caller.asking(&request_id);
        let held = {
            let by = by.clone();
            self.with_store(move |store| store.source_request(&by))
                .await?
                .map_err(store_error)?
        };
        let ask = SourceAsk {
            source: source.clone(),
            blocked,
        };
        match next_step(held.as_ref(), &ask) {
            RequestStep::Apply | RequestStep::Resume => {}
            RequestStep::Answer => return self.block_ended(&by).await,
            RequestStep::Replaced | RequestStep::Reused => return Err(AppsError::RequestConflict),
        }
        self.settle_removals().await?;
        let operation_id = Uuid::new_v4().to_string();
        let named = source.as_str().to_owned();
        self.record(
            &operation_id,
            &request_id,
            "",
            &caller,
            AppsEvent::SourceBlockRequested {
                source: named.clone(),
                before,
                blocked,
            },
        )?;
        let failed = |stored: bool, swept: &Swept, error: AppsError| AppsEvent::SourceBlockFailed {
            source: named.clone(),
            before,
            blocked,
            stored,
            ended: swept.ended.clone(),
            failed: swept.failed.clone(),
            reason: reason(error),
        };
        let stored = {
            let source = source.clone();
            let by = by.clone();
            self.with_store(move |store| store.set_blocked(&source, blocked, &by))
                .await
                .and_then(|outcome| outcome.map_err(store_error))
        };
        if let Err(error) = stored {
            self.record_or_log(
                &operation_id,
                &request_id,
                "",
                &caller,
                failed(false, &Swept::default(), error),
            );
            return Err(error);
        }
        let mut swept = if blocked {
            self.end_blocked(&caller, &source, conversations, &request_id)
                .await
        } else {
            Swept::default()
        };
        match self.block_ended(&by).await {
            Ok(ended) => swept.ended = ended,
            Err(error) => {
                swept.error.get_or_insert(error);
            }
        }
        if let Some(error) = swept.error {
            self.record_or_log(
                &operation_id,
                &request_id,
                "",
                &caller,
                failed(true, &swept, error),
            );
            return Err(error);
        }
        let ended = swept.ended;
        self.record(
            &operation_id,
            &request_id,
            "",
            &caller,
            AppsEvent::SourceBlockChanged {
                source: named,
                before,
                blocked,
                ended: ended.clone(),
            },
        )?;
        let finished = self
            .with_store(move |store| store.finish_source_request(&by))
            .await
            .and_then(|outcome| outcome.map_err(store_error));
        if let Err(error) = finished {
            tracing::error!(
                operation_id,
                ?error,
                "a finished source rule change could not be marked finished; asked again, it is finished again or refused"
            );
        }
        Ok(ended)
    }

    async fn block_ended(&self, by: &AppsRequester) -> Result<Vec<String>, AppsError> {
        let by = by.clone();
        self.with_store(move |store| store.block_ended(&by))
            .await?
            .map_err(store_error)
    }

    async fn end_blocked(
        &self,
        caller: &AppsCaller,
        source: &AppSource,
        conversations: Option<&dyn AppConversations>,
        request_id: &str,
    ) -> Swept {
        let cause = AppsCause::SourceBlocked {
            source: source.clone(),
        };
        let mut swept = Swept::default();
        let listed = match self.installed().await {
            Ok(listed) => listed,
            Err(error) => {
                swept.error = Some(error);
                return swept;
            }
        };
        for listed in listed {
            let under = listed.source.as_deref().is_some_and(|held| {
                AppSource::new(held)
                    .is_ok_and(|held| held.domains().any(|domain| domain == source.as_str()))
            });
            if !under {
                continue;
            }
            let Ok(app) = ExtensionAppId::new(listed.app_id.clone()) else {
                swept.fail(listed.app_id, AppsError::StorageUnavailable);
                continue;
            };
            let outcome = match self.installable(&app).await {
                Ok(true) => continue,
                Ok(false) => {
                    self.tear_down(
                        caller,
                        &cause,
                        conversations,
                        request_id,
                        app,
                        &mut swept.ended,
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            if let Err(error) = outcome {
                swept.fail(listed.app_id, error);
            }
        }
        swept
    }
}

struct Revoked {
    credentials: usize,
    recorded: Result<(), AppsError>,
}

#[derive(Debug, Default)]
struct Swept {
    ended: Vec<String>,
    failed: Vec<String>,
    error: Option<AppsError>,
}

impl Swept {
    fn fail(&mut self, app_id: String, error: AppsError) {
        self.failed.push(app_id);
        self.error.get_or_insert(error);
    }
}

/// What revoking an app, or the owner, ends of its conversations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// Stop what runs; it may start more.
    Stop,
    /// Fence it, then stop what runs: a revoke.
    Fence,
    /// Fence it, then delete every one: an uninstall.
    Erase,
}

pub fn reason(error: AppsError) -> &'static str {
    match error {
        AppsError::PackageInvalid => "package_invalid",
        AppsError::PackageTooLarge => "package_too_large",
        AppsError::ReviewStale => "review_stale",
        AppsError::AlreadyInstalled => "already_installed",
        AppsError::LimitReached => "limit_reached",
        AppsError::NotInstalled => "not_installed",
        AppsError::StorageUnavailable => "storage_unavailable",
        AppsError::AuditUnavailable => "audit_unavailable",
        AppsError::RequestsNothing => "requests_nothing",
        AppsError::CredentialConflict => "credential_conflict",
        AppsError::CredentialsUnavailable => "credentials_unavailable",
        AppsError::ConversationsUnavailable => "conversations_unavailable",
        AppsError::Blocked => "blocked",
        AppsError::TeamRulesFull => "team_rules_full",
        AppsError::SourceMissing => "source_missing",
        AppsError::RequestConflict => "request_reused",
        AppsError::PermissionNotRequested => "permission_not_requested",
    }
}

fn credential_error(refusal: CredentialRefusal) -> AppsError {
    match refusal {
        CredentialRefusal::Conflict => AppsError::CredentialConflict,
        CredentialRefusal::Unavailable => AppsError::CredentialsUnavailable,
    }
}

pub(super) fn store_error(refusal: StoreRefusal) -> AppsError {
    match refusal {
        StoreRefusal::AlreadyInstalled => AppsError::AlreadyInstalled,
        StoreRefusal::NotInstalled => AppsError::NotInstalled,
        StoreRefusal::Full => AppsError::TeamRulesFull,
        StoreRefusal::Unavailable => AppsError::StorageUnavailable,
    }
}

fn setup_refused(refusal: SetupRefusal) -> AppsError {
    match refusal {
        SetupRefusal::Blocked => AppsError::Blocked,
        SetupRefusal::Ended => AppsError::NotInstalled,
    }
}

fn cause_of(ending: &AppEnding) -> AppsCause {
    match &ending.blocked_source {
        Some(source) => AppsCause::SourceBlocked {
            source: source.clone(),
        },
        None => AppsCause::CallerRequested,
    }
}

fn same_request(left: &AppsRequester, right: &AppsRequester) -> bool {
    left.organization_id == right.organization_id
        && left.principal_id == right.principal_id
        && left.request_id == right.request_id
}

pub fn admits_use(setup: Option<&AppSetup>, setup_runs: bool) -> bool {
    !setup_runs || setup.is_some_and(|setup| setup.step == SetupStep::Live)
}

pub fn trust_name(trust: VersionTrust) -> &'static str {
    match trust {
        VersionTrust::MadeByNessa => "nessa",
        VersionTrust::ApprovedByTeam => "team",
        VersionTrust::Local => "local",
        VersionTrust::Blocked => "blocked",
    }
}

pub fn step_name(step: SetupStep) -> &'static str {
    match step {
        SetupStep::Row => "row",
        SetupStep::Project => "project",
        SetupStep::Live => "live",
    }
}

/// The key the gateway revokes a credential under when its issued record was
/// lost: a digest of the issue's request id, so no request id a client sends
/// can equal it.
fn revoke_key(cause: &AppsCause, request_id: &str, app: &ExtensionAppId) -> String {
    use sha2::{Digest, Sha256};
    match cause {
        AppsCause::CallerRequested | AppsCause::StoreUpgraded => request_id.to_owned(),
        AppsCause::SourceBlocked { .. } => format!(
            "nessa-app-swept-{}",
            hex::encode(Sha256::digest(format!("{}\0{request_id}", app.as_str())))
        ),
    }
}

fn unrecorded_key(request_id: &str) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "nessa-app-unrecorded-{}",
        hex::encode(Sha256::digest(request_id.as_bytes()))
    )
}
