//! Channels: named places a person's conversations live in. A channel says
//! which folder its conversations' agents work in, the model a new one starts
//! on, and the notes and files every agent in it is told.
//!
//! ```text
//! channel.create ──▶ channel.create on the caller's catalogue (Cedar) ── Deny ──▶ forbidden
//!   ──▶ same requestId kept? ── same channel ──▶ it ; another ──▶ request conflict
//!   ──▶ folder chosen? ── ChannelFolders::accept_folder (exists, a directory, not refused)
//!                    └─ none ──▶ ChannelFolders::make(id) ──▶ <data>/channels/<id>
//!   ──▶ each resource ──▶ ChannelFolders::accept_resource (exists)
//!   ──▶ ChannelStore::create
//! conversation.create { channelId } ──▶ channel.use (Cedar) ──▶ ChannelStore::place
//! opening ──▶ ChannelStore::channel_of ──▶ AgentPlace { folder, instructions }
//!   ──▶ AgentBrief { place, style, account } ──▶ ConversationAgentSource::resolve_briefed
//! ```
//!
//! The folder is the one path a request may name, and only here: a
//! conversation names its channel, never a folder, so what a request selects
//! stays a choice between places its owner already made. A conversation in
//! no stored channel is in the default one, whose folder is the gateway's
//! configured workspace.
use super::super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationFuture, HomeAt, RequestShape, SettingsAudit, SettingsAuditRecord, SettingsChange,
    SettingsOutcome,
};
use crate::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelParts, ChannelPath, ChannelPlace,
    ChannelRequest, ChannelResources, ChannelTwin, DefaultCoordinator, PlaceBox,
    MAX_CHANNELS_PER_OWNER,
};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::{app_credential::is_app_principal, owner_moves::OwnerMoving};
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

const PROJECT_DELETE_PASSES: usize = 3;

/// Where channels and which conversation is in which are kept.
pub trait ChannelStore: Send + Sync {
    /// Keep `channel`. When its owner already made one under its request id,
    /// nothing is written and that one is answered, for the caller to compare.
    fn create(&self, channel: Channel) -> ConversationFuture<'_, Channel>;
    /// The channel `owner` made under `request_id`, if any.
    fn by_request(
        &self,
        owner: &Owner,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<Channel>>;
    /// `owner`'s channels, in the order they were made.
    fn list(&self, owner: &Owner) -> ConversationFuture<'_, Vec<Channel>>;
    /// One channel by its id.
    fn get(&self, id: &ChannelId) -> ConversationFuture<'_, Option<Channel>>;
    /// Put `conversation` in `channel` for its whole life. Repeating the same
    /// placement changes nothing; another channel is `RequestConflict`.
    fn place(
        &self,
        conversation: &ConversationId,
        channel: &ChannelId,
    ) -> ConversationFuture<'_, ()>;
    /// The stored channel `conversation` is in; `None` is the default one.
    fn channel_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<ChannelId>>;
    /// The stored channels these conversations are in; one in the default
    /// channel is left out.
    fn channels_of(
        &self,
        conversations: Vec<ConversationId>,
    ) -> ConversationFuture<'_, HashMap<ConversationId, ChannelId>>;
    /// Let go of a deleted conversation's placement.
    fn forget(&self, conversation: &ConversationId) -> ConversationFuture<'_, ()>;
    fn remove(&self, channel: &ChannelId) -> ConversationFuture<'_, bool>;
    /// Turn `channel`'s coordinator on or off, keeping its main
    /// conversation; `None` when there is no such channel.
    fn set_coordinator_on(
        &self,
        channel: &ChannelId,
        on: bool,
    ) -> ConversationFuture<'_, Option<Channel>>;
    fn set_defaults(
        &self,
        channel: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> ConversationFuture<'_, Option<Channel>>;
    /// `owner`'s coordinator of the default channel, made on the first time
    /// it is asked for, under an id chosen then.
    fn default_coordinator(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
    ) -> ConversationFuture<'_, DefaultCoordinator>;
    /// Turn `owner`'s default-channel coordinator on or off, keeping its
    /// conversation.
    fn set_default_coordinator_on(
        &self,
        organization: &OrganizationId,
        owner: &PrincipalId,
        on: bool,
    ) -> ConversationFuture<'_, DefaultCoordinator>;
    /// Whose default-channel coordinator `conversation` is, if anyone's.
    fn default_coordinator_of(
        &self,
        conversation: &ConversationId,
    ) -> ConversationFuture<'_, Option<(OrganizationId, PrincipalId)>>;
    fn channel_place(
        &self,
        owner: &Owner,
        channel: &ChannelId,
    ) -> ConversationFuture<'_, ChannelPlace>;
    fn channel_places(
        &self,
        owner: &Owner,
    ) -> ConversationFuture<'_, HashMap<ChannelId, ChannelPlace>>;
    fn set_channel_place(
        &self,
        owner: &Owner,
        channel: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> ConversationFuture<'_, PlaceWrite>;
    fn is_home_box(&self, box_id: &PlaceBox) -> ConversationFuture<'_, bool>;
    /// Give `channel`, and where it runs, to `transfer.to`, and record the
    /// move with who asked. `false`, and nothing written, when it is not
    /// `transfer.from`'s now. Only an owner move, holding `moving`, writes
    /// one.
    fn transfer(
        &self,
        channel: &ChannelId,
        transfer: &crate::application::OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool>;
    /// Every conversation placed in `channel`.
    fn conversations_in(&self, channel: &ChannelId) -> ConversationFuture<'_, Vec<ConversationId>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceWrite {
    Written(ChannelPlace),
    Changed(ChannelPlace),
}

pub struct HomeBoxHold {
    _guard: Box<dyn std::any::Any + Send + Sync>,
}

impl HomeBoxHold {
    pub fn new(guard: impl std::any::Any + Send + Sync) -> Self {
        Self {
            _guard: Box::new(guard),
        }
    }
}

pub trait HomeBoxes: Send + Sync {
    fn hold<'a>(&'a self, box_id: &'a PlaceBox) -> ConversationFuture<'a, Option<HomeBoxHold>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlacedChannel {
    Default(DefaultChannel),
    Made(Box<Channel>, ChannelPlace),
}

/// Why a folder or a file is not one a channel takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRefusal {
    NotFound,
    NotADirectory,
    /// One agents must not work in: the root, the home folder itself, a
    /// system folder, or the gateway's own data other than its channels.
    Refused,
    /// The file system did not answer, or a folder could not be made.
    Unavailable,
}

/// The file system, as far as channels need it. Every answer is resolved:
/// a path through a symlink is kept as the place it leads to.
pub trait ChannelFolders: Send + Sync {
    /// `chosen`, resolved, when agents may work in it.
    fn accept_folder(&self, chosen: &ChannelPath) -> Result<ChannelPath, FolderRefusal>;
    /// `path`, resolved, when it is a file or folder that exists.
    fn accept_resource(&self, path: &ChannelPath) -> Result<ChannelPath, FolderRefusal>;
    /// Make the folder of a channel no folder was chosen for, under the
    /// gateway's channels folder, and answer it. Making it again is no error.
    fn make(&self, id: &ChannelId) -> Result<ChannelPath, FolderRefusal>;
    fn let_go(&self, id: &ChannelId) -> Result<(), FolderRefusal>;
    fn pack(&self, _key: &str, _folder: &ChannelPath) -> Result<FolderPack, CopyRefusal> {
        Err(CopyRefusal::Unavailable)
    }
    fn read_pack(&self, _key: &str, _digest: &str, _offset: u64) -> Result<Vec<u8>, CopyRefusal> {
        Err(CopyRefusal::Unavailable)
    }
    fn receive(
        &self,
        _key: &str,
        _folder: &ChannelPath,
        _chunk: &SeedChunk,
    ) -> Result<SeedState, CopyRefusal> {
        Err(CopyRefusal::Unavailable)
    }
    fn icon_candidates(
        &self,
        _index: usize,
        _root: &ChannelPath,
    ) -> Vec<crate::domain::IconCandidate> {
        Vec::new()
    }
    fn read_icon(&self, _root: &ChannelPath, _relative: &str) -> Option<Vec<u8>> {
        None
    }
    fn read_beneath(
        &self,
        _folder: &ChannelPath,
        _relative: &str,
        _most_bytes: usize,
    ) -> Result<Vec<u8>, FolderRefusal> {
        Err(FolderRefusal::Unavailable)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderPack {
    pub size: u64,
    pub digest: String,
    pub history: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeedChunk {
    pub digest: String,
    pub size: u64,
    pub offset: u64,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedState {
    Receiving { received: u64 },
    Seeded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyRefusal {
    TooLarge,
    Gone,
    Mismatch,
    Invalid,
    Unavailable,
}

/// Why a channel command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelError {
    InvalidInput,
    Forbidden,
    NotConfigured,
    Folder(FolderRefusal),
    ResourceNotFound,
    LimitReached,
    RequestConflict,
    Storage,
    Unavailable,
    PlaceChanged,
    BoxNotFound,
    Copy(CopyRefusal),
    /// The channel's project still holds work another store keeps for its
    /// owner (issues), which does not move with it.
    HoldsIssues,
    OwnerRequired,
    ProfileNotUsable,
}

impl From<ConversationError> for ChannelError {
    fn from(error: ConversationError) -> Self {
        match error {
            ConversationError::InvalidInput => Self::InvalidInput,
            ConversationError::RequestConflict => Self::RequestConflict,
            ConversationError::NotFound => Self::Forbidden,
            ConversationError::Metadata => Self::Storage,
            _ => Self::Unavailable,
        }
    }
}

/// Where an agent in a stored channel works, and what it is told about the
/// channel besides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPlace {
    pub folder: PathBuf,
    pub instructions: String,
}

/// Everything an opening tells the agent source beyond the agent, model and
/// preset: where it works (`None`: the gateway's workspace) and how it writes
/// to the person (`None`: Nessa adds nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentBrief {
    pub place: Option<AgentPlace>,
    /// Its role's job (a coordinator's), fixed when it was made.
    pub job: Option<String>,
    pub style: Option<String>,
    /// The account it runs on (`None`: the agent's `default`). Whether the
    /// conversation may run on it is decided before the brief is made.
    pub account: Option<nessa_types::agents::accounts::AgentAccountId>,
    pub initiator: Option<ActionContext>,
    pub conversation: Option<ConversationId>,
    pub is_decision_helper: bool,
}

impl AgentBrief {
    pub fn by(mut self, caller: &ConversationCaller) -> Self {
        self.initiator = caller.actor().ok();
        self
    }
}

impl AgentPlace {
    /// Where an agent of `channel` works.
    pub fn of(channel: &Channel) -> Self {
        Self {
            folder: channel.folder().path.as_path().to_path_buf(),
            instructions: channel.instructions(),
        }
    }
}

/// Where an agent works, by one rule. First the folder its environment
/// reported: a computer away from this gateway always reports its own, and
/// this one reports none. Then, here, the folder its agent was configured
/// with (its channel's, for a conversation in one), its channel's, and last
/// this gateway's workspace.
pub fn working_folder(
    reported: Option<&String>,
    configured: Option<&String>,
    place: Option<&AgentPlace>,
    gateway: Option<&String>,
) -> Option<String> {
    reported
        .or(configured)
        .cloned()
        .or_else(|| place.and_then(|place| place.folder.to_str().map(str::to_owned)))
        .or_else(|| gateway.cloned())
}

/// The caller's channels: the default one, then the stored ones in the order
/// they were made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelListing {
    /// `None` when the gateway has no workspace: the default channel has no
    /// folder to work in, and is not listed.
    pub default: Option<DefaultChannel>,
    pub channels: Vec<Channel>,
    pub places: HashMap<ChannelId, ChannelPlace>,
}

/// The default channel as the caller has it: the gateway's workspace, and
/// their own coordinator there (`None` when no channel store is bound).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultChannel {
    pub folder: String,
    pub coordinator: Option<DefaultCoordinator>,
    pub place: ChannelPlace,
}

/// What a channel's main agent is told, besides its role's job: it is the
/// one that hands work to Nessa threads.
const MAIN_AGENT: &str = "
You are the main agent for this channel. Coordinate the user's work here. Use the nessa-agents MCP server: create_thread creates a separate Nessa thread and hands it its work as message, in one call; send_message gives a thread more work. Use those tools for channel delegation rather than the harness runtime’s built-in subagent or fork tools, which do not allocate Nessa workspaces. Child Nessa threads inherit this channel and run on this computer. Report what Nessa actually returned, naming each thread the way Nessa's own instructions say. You run only when there is work or a report to handle.
";

/// The store and file system channels are kept with, bound once at startup.
#[derive(Default)]
pub struct ChannelBinding {
    store: std::sync::OnceLock<Arc<dyn ChannelStore>>,
    folders: std::sync::OnceLock<Arc<dyn ChannelFolders>>,
    home_boxes: std::sync::OnceLock<Arc<dyn HomeBoxes>>,
}

/// A channel id made from its owner, the owner's kind included, and the
/// request id, so a retried creation names the same channel, and the same
/// folder, every time.
fn channel_id_for(owner: &Owner, request_id: &str) -> ChannelId {
    let mut digest = Sha256::new();
    digest.update(b"nessa.channel.create\0");
    for part in [
        owner.organization().as_str(),
        owner.subject().kind(),
        owner.subject().id(),
        request_id,
    ] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    let hash: [u8; 32] = digest.finalize().into();
    let mut bytes = [0; 10];
    bytes.copy_from_slice(&hash[..10]);
    ChannelId::from_random(bytes)
}

fn request_kept_for(caller: &ConversationCaller, request_id: &str) -> String {
    if !is_app_principal(&caller.principal_id) {
        return request_id.to_owned();
    }
    let mut digest = Sha256::new();
    digest.update(b"nessa.channel.request.app\0");
    for part in [caller.principal_id.as_str(), request_id] {
        digest.update((part.len() as u64).to_be_bytes());
        digest.update(part.as_bytes());
    }
    format!("app-{:x}", digest.finalize())
}

impl ConversationService {
    /// The id `channel.create` gives the channel `caller` asks for under
    /// `request_id`, before it is made: a project's issue source is kept
    /// under it first (nessa-agent#1540).
    pub fn channel_id(caller: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId {
        channel_id_for(owner, &request_kept_for(caller, request_id))
    }

    pub async fn made_channel(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
        request_id: &str,
    ) -> Result<bool, ChannelError> {
        let kept = request_kept_for(caller, request_id);
        Ok(self.channel_by_request(owner, &kept).await?.is_some())
    }

    pub fn offers_agent(&self, agent: nessa_types::agents::AgentId) -> bool {
        self.inner.agents.offers(agent)
    }

    /// The channel made in `owner`'s catalogue under `request_id`, if any.
    ///
    /// # Errors
    /// `NotConfigured` without a channel store; `Storage` when it cannot answer.
    pub async fn channel_by_request(
        &self,
        owner: &Owner,
        request_id: &str,
    ) -> Result<Option<Channel>, ChannelError> {
        let store = self
            .inner
            .moving
            .channels
            .store
            .get()
            .cloned()
            .ok_or(ChannelError::NotConfigured)?;
        Ok(store.by_request(owner, request_id).await?)
    }
}

impl ConversationService {
    /// Keep channels in `store`, and check and make their folders with
    /// `folders`. Unbound, only the default channel exists.
    pub fn bind_channels(&self, store: Arc<dyn ChannelStore>, folders: Arc<dyn ChannelFolders>) {
        let _ = self.inner.moving.channels.store.set(store);
        let _ = self.inner.moving.channels.folders.set(folders);
    }

    /// Where changes made from Settings are recorded before they are reported.
    pub fn bind_settings_audit(&self, audit: Arc<dyn SettingsAudit>) {
        let _ = self.inner.moving.settings_audit.set(audit);
    }

    /// Commit `record`; unbound, nothing is recorded and the change is refused.
    pub(in crate::application::service) async fn record_setting(
        &self,
        record: SettingsAuditRecord,
    ) -> Result<(), ConversationError> {
        let audit = self
            .inner
            .moving
            .settings_audit
            .get()
            .ok_or(ConversationError::Audit)?;
        audit.record(record).await
    }

    pub(in crate::application::service) async fn recorded_for_app<T>(
        &self,
        caller: &ConversationCaller,
        change: SettingsChange,
        work: impl std::future::Future<Output = Result<T, ChannelError>>,
    ) -> Result<T, ChannelError> {
        if !is_app_principal(&caller.principal_id) {
            return work.await;
        }
        let operation_id = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation_id.clone(),
            caller: caller.clone(),
            change: change.clone(),
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        match work.await {
            Ok(done) => {
                let applied = SettingsOutcome::Applied {
                    changed: true,
                    coordinator: None,
                };
                self.record_setting(record(applied))
                    .await
                    .map_err(|_| ChannelError::Unavailable)?;
                Ok(done)
            }
            Err(error) => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!("a plugin's failed project change was not recorded");
                }
                Err(error)
            }
        }
    }

    pub(in crate::application::service) fn channel_store(&self) -> Option<&Arc<dyn ChannelStore>> {
        self.inner.moving.channels.store.get()
    }

    pub(in crate::application::service) fn channel_folders(
        &self,
    ) -> Option<Arc<dyn ChannelFolders>> {
        self.inner.moving.channels.folders.get().cloned()
    }

    /// Whether the policy lets `caller` take `action` on `resource`.
    pub(in crate::application::service) fn admit_channel(
        &self,
        caller: &ConversationCaller,
        action: AccessAction,
        resource: AccessResource<'_>,
    ) -> Result<(), ChannelError> {
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action,
            resource,
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ChannelError::Unavailable),
            AccessDecision::Deny(AccessDenial::Forbidden { policies })
                if crate::application::access_policy::hosted_refusal(&policies) =>
            {
                Err(ChannelError::OwnerRequired)
            }
            AccessDecision::Deny(_) => Err(ChannelError::Forbidden),
        }
    }

    /// Make the channel `request` asks for in `owner`'s catalogue, or answer
    /// the one made there under `request_id` already. `owner` is the caller
    /// or a group they are in: the policy decides on the caller's closure,
    /// read now.
    ///
    /// # Errors
    /// See [`ChannelError`]: nothing is kept on any refusal, though a folder
    /// made for it is left, empty, to be made again by a retry.
    pub async fn create_channel(
        &self,
        caller: ConversationCaller,
        owner: Owner,
        request_id: String,
        request: ChannelRequest,
    ) -> Result<Channel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        caller.actor().map_err(|_| ChannelError::InvalidInput)?;
        let request_id = request_kept_for(&caller, &request_id);
        self.admit_channel(
            &caller,
            AccessAction::ChannelCreate,
            AccessResource::Catalogue {
                owner: &owner,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
        )?;
        let (Some(store), Some(folders)) = (
            self.inner.moving.channels.store.get().cloned(),
            self.inner.moving.channels.folders.get().cloned(),
        ) else {
            return Err(ChannelError::NotConfigured);
        };
        // A retry is answered from what was kept, even when what it named
        // has since changed: a file it attached may be gone, or its agent no
        // longer configured, and the channel was still made.
        let kept = store.by_request(&owner, &request_id).await?;
        if kept.is_none() && !self.inner.agents.offers(request.defaults.agent) {
            return Err(ChannelError::InvalidInput);
        }
        // Resolved before anything is compared or kept, so a retry naming a
        // folder by another spelling of the same place is the same request.
        // For a retry, a path that no longer resolves is compared as named.
        let id = channel_id_for(&owner, &request_id);
        let checking = folders.clone();
        let asked = request.clone();
        let retry = kept.is_some();
        let (folder, resources) = nessa_telemetry::blocking(move || {
            let folder = asked
                .folder
                .as_ref()
                .map(|chosen| match checking.accept_folder(chosen) {
                    Err(_) if retry => Ok(chosen.clone()),
                    accepted => accepted,
                })
                .transpose()
                .map_err(ChannelError::Folder)?;
            let resources = asked
                .resources
                .paths()
                .iter()
                .map(|path| match checking.accept_resource(path) {
                    Err(_) if retry => Ok(path.clone()),
                    Err(FolderRefusal::Unavailable) => Err(ChannelError::Storage),
                    Err(_) => Err(ChannelError::ResourceNotFound),
                    Ok(resolved) => Ok(resolved),
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok::<_, ChannelError>((folder, resources))
        })
        .await
        .map_err(|_| ChannelError::Unavailable)??;
        // Two spellings of one file are one resource.
        let resources = ChannelResources::new(resources).map_err(|_| ChannelError::InvalidInput)?;
        let resolved = ChannelRequest {
            folder,
            resources,
            ..request
        };
        if let Some(kept) = kept {
            return if kept.made_of(&resolved) {
                Ok(kept)
            } else {
                Err(ChannelError::RequestConflict)
            };
        }
        let made = store.list(&owner).await?.len();
        if made >= MAX_CHANNELS_PER_OWNER {
            return Err(ChannelError::LimitReached);
        }
        let folder = match resolved.folder.clone() {
            Some(path) => ChannelFolder { path, made: false },
            None => {
                let making = folders.clone();
                let named = id.clone();
                let path = nessa_telemetry::blocking(move || making.make(&named))
                    .await
                    .map_err(|_| ChannelError::Unavailable)?
                    .map_err(|refusal| match refusal {
                        FolderRefusal::Unavailable => ChannelError::Storage,
                        other => ChannelError::Folder(other),
                    })?;
                ChannelFolder { path, made: true }
            }
        };
        let channel = Channel::new(
            id,
            owner.clone(),
            ChannelParts {
                name: resolved.name.clone(),
                folder,
                defaults: resolved.defaults.clone(),
                notes: resolved.notes.clone(),
                resources: resolved.resources.clone(),
            },
            request_id,
            self.inner.clock.unix_milliseconds(),
        )
        .map_err(|_| ChannelError::InvalidInput)?
        .with_coordinator_on(resolved.coordinator_on)
        .with_twin_of(resolved.twin_of.clone())
        .made_for(resolved.made_for.clone());
        let made = SettingsChange::ChannelMade {
            channel: channel.id().clone(),
            name: channel.name().as_str().to_owned(),
            folder: channel.folder().path.clone(),
        };
        let kept = self
            .recorded_for_app(&caller, made, async {
                Ok(store.create(channel.clone()).await?)
            })
            .await?;
        // A creation that raced this one under the same request id kept its
        // own; this one is the same request only if it asked for the same.
        if kept != channel && !kept.made_of(&resolved) {
            return Err(ChannelError::RequestConflict);
        }
        tracing::info!(channel_id = %kept.id(), "channel made");
        Ok(kept)
    }

    /// `caller`'s channels.
    ///
    /// # Errors
    /// `Forbidden` when the policy refuses the caller their channels.
    pub async fn list_channels(
        &self,
        caller: &ConversationCaller,
    ) -> Result<ChannelListing, ChannelError> {
        let admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        self.list_channels_admitted(caller, &admission).await
    }

    pub(in crate::application::service) async fn list_channels_admitted(
        &self,
        caller: &ConversationCaller,
        _admission: &tokio::sync::RwLockReadGuard<'_, ()>,
    ) -> Result<ChannelListing, ChannelError> {
        let person = self.catalogue_person(caller)?;
        let owner = Owner::person(caller.organization_id.clone(), person.clone());
        match self.admit_channel(
            caller,
            AccessAction::ChannelList,
            AccessResource::Catalogue {
                owner: &owner,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
        ) {
            Err(ChannelError::Forbidden) if person != caller.principal_id => {
                return self.own_project_listing(caller, &owner).await;
            }
            answer => answer?,
        }
        // The caller's own channels, then those of each group they are in
        // now, each group's catalogue asked of the policy on its own.
        let mut owners = self
            .reached_owners(caller, owner)
            .map_err(|_| ChannelError::Unavailable)?;
        owners.dedup();
        let (channels, coordinator, mut places) = match self.channel_store() {
            Some(store) => {
                let mut channels = Vec::new();
                let mut places = HashMap::new();
                for (index, owner) in owners.iter().enumerate() {
                    if index > 0 {
                        match self.admit_channel(
                            caller,
                            AccessAction::ChannelList,
                            AccessResource::Catalogue {
                                owner,
                                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                            },
                        ) {
                            Ok(()) => {}
                            Err(ChannelError::Forbidden) => continue,
                            Err(error) => return Err(error),
                        }
                    }
                    channels.extend(store.list(owner).await?);
                    places.extend(store.channel_places(owner).await?);
                }
                (
                    channels,
                    match &self.inner.workspace {
                        Some(_) => Some(
                            store
                                .default_coordinator(&caller.organization_id, &person)
                                .await?,
                        ),
                        None => None,
                    },
                    places,
                )
            }
            None => (Vec::new(), None, HashMap::new()),
        };
        let default_place = places
            .remove(&ChannelId::default_channel())
            .unwrap_or_default();
        Ok(ChannelListing {
            default: self.inner.workspace.clone().map(|folder| DefaultChannel {
                folder,
                coordinator,
                place: default_place,
            }),
            channels,
            places,
        })
    }

    async fn own_project_listing(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
    ) -> Result<ChannelListing, ChannelError> {
        let mut channels = Vec::new();
        let mut places = HashMap::new();
        if let Some(store) = self.channel_store() {
            for channel in store.list(owner).await? {
                if channel.made_for_app() != Some(&caller.principal_id) {
                    continue;
                }
                match self.admit_channel(
                    caller,
                    AccessAction::ChannelRead,
                    AccessResource::Channel {
                        id: None,
                        owner: channel.owner(),
                        made_for: channel.made_for_app(),
                    },
                ) {
                    Ok(()) => {
                        places.insert(
                            channel.id().clone(),
                            store.channel_place(owner, channel.id()).await?,
                        );
                        channels.push(channel);
                    }
                    Err(ChannelError::Forbidden) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(ChannelListing {
            default: None,
            channels,
            places,
        })
    }

    /// The stored channel a new conversation of `caller`'s goes in, checked:
    /// `None` for the default channel.
    ///
    /// # Errors
    /// `ChannelNotFound` when the caller has no such channel, or the policy
    /// does not let them use it.
    pub(in crate::application::service) async fn channel_for_creation(
        &self,
        caller: &ConversationCaller,
        channel: Option<&ChannelId>,
    ) -> Result<Option<Channel>, ConversationError> {
        let Some(id) = channel.filter(|id| !id.is_default()) else {
            return Ok(None);
        };
        self.channel_for_action(caller, id, AccessAction::ChannelUse)
            .await
            .map(Some)
    }

    /// Whether `caller` may use channel `id` as a project: put work in it,
    /// read and change its issues. The default channel is every caller's
    /// own; a stored one is asked of the policy on current stored owner
    /// facts, as a creation in it is.
    ///
    /// # Errors
    /// `ChannelNotFound` when the caller has no such channel or may not use
    /// it; `Unavailable` when that could not be decided.
    pub async fn admits_channel_use(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<(), ConversationError> {
        if id.is_default() {
            return Ok(());
        }
        self.channel_for_action(caller, id, AccessAction::ChannelUse)
            .await
            .map(|_| ())
    }

    /// Who owns the channel `caller` may use, read now: `None` for the
    /// default channel, which every person has their own of.
    ///
    /// # Errors
    /// As [`Self::admits_channel_use`].
    pub async fn channel_use_owner(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<Option<Owner>, ConversationError> {
        if id.is_default() {
            return Ok(None);
        }
        self.channel_for_action(caller, id, AccessAction::ChannelUse)
            .await
            .map(|channel| Some(channel.owner().clone()))
    }

    /// # Errors
    /// `ChannelNotFound` when there is no such channel; `Unavailable` or
    /// `Storage` when it could not be read.
    pub async fn channel_owner(&self, id: &ChannelId) -> Result<Option<Owner>, ConversationError> {
        if id.is_default() {
            return Ok(None);
        }
        let store = self
            .channel_store()
            .ok_or(ConversationError::ChannelNotFound)?;
        let found = store
            .get(id)
            .await?
            .ok_or(ConversationError::ChannelNotFound)?;
        if found.id() != id {
            return Err(ConversationError::Unavailable);
        }
        Ok(Some(found.owner().clone()))
    }

    /// Authorize a saved channel's runtime settings using current stored
    /// owner facts. The synthetic default channel uses global settings.
    pub async fn authorize_channel_settings(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
    ) -> Result<(), ConversationError> {
        if id.is_default() {
            return Err(ConversationError::ChannelNotFound);
        }
        self.channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
            .map(|_| ())
    }

    /// Turn `id`'s coordinator on or off. Off keeps its main conversation
    /// and its threads: the channel just no longer opens it as its main
    /// chat. On again, the same conversation is its coordinator.
    ///
    /// # Errors
    /// `Forbidden` when the caller has no such channel or may not change its
    /// settings (the default channel's is [`Self::set_default_coordinator`]);
    /// `Storage` or `Unavailable` when it could not be written.
    pub async fn set_channel_coordinator(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        on: bool,
    ) -> Result<Channel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        if id.is_default() {
            return Err(ChannelError::Forbidden);
        }
        let store = self.channel_store().ok_or(ChannelError::Forbidden)?;
        // One switch at a time, so each records what it switched from.
        let _switch = self.inner.moving.channel_switches.lock().await;
        let current = match self
            .channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
            Err(error) => return Err(error.into()),
        };
        if current.coordinator_on() == on {
            return Ok(current);
        }
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::ChannelCoordinator {
                channel: id.clone(),
                before: current.coordinator_on(),
                after: on,
                coordinator: current.coordinator_id(),
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let changed = match store.set_coordinator_on(id, on).await {
            Ok(Some(changed)) => changed,
            failed => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!(channel_id = %id, "a failed coordinator switch was not recorded");
                }
                return Err(failed.map_or_else(ChannelError::from, |_| ChannelError::Forbidden));
            }
        };
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: Some(changed.coordinator_id()),
        }))
        .await
        .map_err(|_| ChannelError::Unavailable)?;
        tracing::info!(channel_id = %id, on, "channel coordinator switched");
        Ok(changed)
    }

    pub async fn set_channel_defaults(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<Channel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        if id.is_default() {
            return Err(ChannelError::Forbidden);
        }
        let store = self.channel_store().ok_or(ChannelError::Forbidden)?;
        let _switch = self.inner.moving.channel_switches.lock().await;
        let current = match self
            .channel_for_action(caller, id, AccessAction::ChannelSettings)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
            Err(error) => return Err(error.into()),
        };
        if !self.inner.agents.offers(agent) {
            return Err(ChannelError::InvalidInput);
        }
        match self
            .inner
            .agents
            .admit_model(agent, model.as_str(), &AgentBrief::default())
            .await
        {
            Ok(()) => {}
            Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
            Err(_) => return Err(ChannelError::InvalidInput),
        }
        let before = current.defaults().clone();
        if before.agent == agent && before.model == model {
            return Ok(current);
        }
        let after = ChannelDefaults {
            agent,
            model: model.clone(),
            mode: before.mode,
        };
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::ChannelDefaults {
                channel: id.clone(),
                before: before.clone(),
                after: after.clone(),
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let changed = match store.set_defaults(id, agent, model).await {
            Ok(Some(changed)) => changed,
            failed => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!(channel_id = %id, "a failed defaults change was not recorded");
                }
                return Err(failed.map_or_else(ChannelError::from, |_| ChannelError::Forbidden));
            }
        };
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: Some(changed.coordinator_id()),
        }))
        .await
        .map_err(|_| ChannelError::Unavailable)?;
        tracing::info!(channel_id = %id, "channel defaults changed");
        Ok(changed)
    }

    /// Turn the caller's default-channel coordinator on or off, as
    /// [`Self::set_channel_coordinator`] does a made channel's: the same
    /// Cedar action on the caller's own default channel, the same audit.
    ///
    /// # Errors
    /// `Forbidden` when the policy refuses it or no channel store is bound;
    /// `NotConfigured` when the gateway has no workspace, so no default
    /// channel; `Storage` or `Unavailable` when it could not be written.
    pub async fn set_default_coordinator(
        &self,
        caller: &ConversationCaller,
        on: bool,
    ) -> Result<DefaultChannel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let person = self.catalogue_person(caller)?;
        let whose = Owner::person(caller.organization_id.clone(), person.clone());
        self.admit_channel(
            caller,
            AccessAction::ChannelSettings,
            AccessResource::Channel {
                id: None,
                owner: &whose,
                made_for: None,
            },
        )?;
        let store = self.channel_store().ok_or(ChannelError::Forbidden)?;
        let folder = self
            .inner
            .workspace
            .clone()
            .ok_or(ChannelError::NotConfigured)?;
        let (organization, owner) = (&caller.organization_id, &person);
        let _switch = self.inner.moving.channel_switches.lock().await;
        let current = store.default_coordinator(organization, owner).await?;
        let place = store
            .channel_place(&whose, &ChannelId::default_channel())
            .await?;
        if current.coordinator_on() == on {
            return Ok(DefaultChannel {
                folder,
                coordinator: Some(current),
                place,
            });
        }
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::ChannelCoordinator {
                channel: ChannelId::default_channel(),
                before: current.coordinator_on(),
                after: on,
                coordinator: current.coordinator_id(),
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let changed = match store
            .set_default_coordinator_on(organization, owner, on)
            .await
        {
            Ok(changed) => changed,
            Err(error) => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!("a failed default coordinator switch was not recorded");
                }
                return Err(error.into());
            }
        };
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: Some(changed.coordinator_id()),
        }))
        .await
        .map_err(|_| ChannelError::Unavailable)?;
        tracing::info!(on, "default channel coordinator switched");
        Ok(DefaultChannel {
            folder,
            coordinator: Some(changed),
            place,
        })
    }

    pub fn bind_home_boxes(&self, boxes: Arc<dyn HomeBoxes>) {
        let _ = self.inner.moving.channels.home_boxes.set(boxes);
    }

    pub async fn channel_place(&self, channel: &Channel) -> Result<ChannelPlace, ChannelError> {
        match self.channel_store() {
            Some(store) => Ok(store.channel_place(channel.owner(), channel.id()).await?),
            None => Ok(ChannelPlace::here()),
        }
    }

    pub async fn is_home_box(&self, box_id: &PlaceBox) -> Result<bool, ConversationError> {
        match self.channel_store() {
            Some(store) => store.is_home_box(box_id).await,
            None => Ok(false),
        }
    }

    pub async fn set_channel_home(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> Result<PlacedChannel, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let found = if id.is_default() {
            self.admit_channel(
                caller,
                AccessAction::ChannelSettings,
                AccessResource::Channel {
                    id: None,
                    owner: &caller.owner(),
                    made_for: None,
                },
            )?;
            None
        } else {
            self.channel_store().ok_or(ChannelError::Forbidden)?;
            match self
                .channel_for_action(caller, id, AccessAction::ChannelSettings)
                .await
            {
                Ok(found) => Some(found),
                Err(ConversationError::Unavailable) => return Err(ChannelError::Unavailable),
                Err(ConversationError::ChannelNotFound) => return Err(ChannelError::Forbidden),
                Err(error) => return Err(error.into()),
            }
        };
        let store = self.channel_store().ok_or(ChannelError::Forbidden)?;
        if found.is_none() && self.inner.workspace.is_none() {
            return Err(ChannelError::NotConfigured);
        }
        let owner = match &found {
            Some(found) => found.owner().clone(),
            None => caller.owner(),
        };
        let _switch = self.inner.moving.channel_switches.lock().await;
        let current = store.channel_place(&owner, id).await?;
        if current.version() != expected_version {
            return Err(ChannelError::PlaceChanged);
        }
        let _hold = match &home {
            Some(twin) => Some(self.hold_home_box(twin.box_id()).await?),
            None => None,
        };
        let operation = uuid::Uuid::new_v4().to_string();
        let record = |outcome| SettingsAuditRecord {
            operation_id: operation.clone(),
            caller: caller.clone(),
            change: SettingsChange::ChannelHome {
                channel: id.clone(),
                before: HomeAt {
                    version: current.version(),
                    home: current.home_twin().cloned(),
                },
                after: HomeAt {
                    version: current.version().saturating_add(1),
                    home: home.clone(),
                },
            },
            outcome,
        };
        self.record_setting(record(SettingsOutcome::Requested))
            .await
            .map_err(|_| ChannelError::Unavailable)?;
        let written = store
            .set_channel_place(&owner, id, expected_version, home.clone())
            .await;
        let place = match written {
            Ok(PlaceWrite::Written(place)) => place,
            failed => {
                if self
                    .record_setting(record(SettingsOutcome::Failed))
                    .await
                    .is_err()
                {
                    tracing::warn!(channel_id = %id, "a failed home switch was not recorded");
                }
                return Err(match failed {
                    Ok(_) => ChannelError::PlaceChanged,
                    Err(error) => error.into(),
                });
            }
        };
        self.record_setting(record(SettingsOutcome::Applied {
            changed: true,
            coordinator: None,
        }))
        .await
        .map_err(|_| ChannelError::Unavailable)?;
        tracing::info!(channel_id = %id, version = place.version(), "channel home switched");
        match found {
            Some(found) => Ok(PlacedChannel::Made(Box::new(found), place)),
            None => Ok(PlacedChannel::Default(DefaultChannel {
                folder: self
                    .inner
                    .workspace
                    .clone()
                    .ok_or(ChannelError::NotConfigured)?,
                coordinator: Some(
                    store
                        .default_coordinator(&caller.organization_id, &caller.principal_id)
                        .await?,
                ),
                place,
            })),
        }
    }

    async fn hold_home_box(&self, box_id: &PlaceBox) -> Result<HomeBoxHold, ChannelError> {
        let boxes = self
            .inner
            .moving
            .channels
            .home_boxes
            .get()
            .ok_or(ChannelError::BoxNotFound)?;
        boxes.hold(box_id).await?.ok_or(ChannelError::BoxNotFound)
    }

    /// Whether `id` is `caller`'s own default-channel coordinator.
    pub(in crate::application::service) async fn is_default_coordinator_of(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let Some(store) = self.channel_store() else {
            return Ok(false);
        };
        Ok(store
            .default_coordinator_of(id)
            .await?
            .is_some_and(|(organization, owner)| {
                organization == caller.organization_id && owner == caller.principal_id
            }))
    }

    pub async fn delete_app_project(
        &self,
        caller: ConversationCaller,
        id: &ChannelId,
        app: &PrincipalId,
    ) -> Result<u64, ConversationError> {
        if id.is_default() {
            return Err(ConversationError::RequestConflict);
        }
        let found = match self
            .channel_for_action(&caller, id, AccessAction::ChannelSettings)
            .await
        {
            Ok(found) => found,
            Err(ConversationError::ChannelNotFound) => {
                let store = self.channel_store().ok_or(ConversationError::Unavailable)?;
                if store.get(id).await?.is_none() {
                    let _ = self
                        .inner
                        .summaries
                        .delete_project_decisions(&caller.organization_id, id.as_str())
                        .await?;
                    self.let_go_made_folder(id)?;
                }
                return Ok(0);
            }
            Err(error) => return Err(error),
        };
        if found.made_for_app() != Some(app) {
            return Err(ConversationError::RequestConflict);
        }
        let store = self.channel_store().ok_or(ConversationError::Unavailable)?;
        let mut deleted = 0;
        for _ in 0..PROJECT_DELETE_PASSES {
            for conversation in store.conversations_in(id).await? {
                match self
                    .delete_with(conversation, caller.clone(), ChatArtifacts::Delete)
                    .await
                {
                    Ok(_) | Err(ConversationError::DeletionIncomplete(_)) => deleted += 1,
                    Err(ConversationError::NotFound | ConversationError::Deleted) => {}
                    Err(error) => return Err(error),
                }
            }
            let helpers = self
                .inner
                .summaries
                .channel_helpers_in_project(found.owner().organization(), id.as_str())
                .await?;
            for helper_conv in helpers.clone() {
                let Some(record) =
                    super::super::load_conversation(self.inner.metadata.as_ref(), &helper_conv)
                        .await?
                else {
                    continue;
                };
                let nessa_auth::domain::OwnerRef::Person(person) = record.owner().subject() else {
                    return Err(ConversationError::Metadata);
                };
                let as_owner = ConversationCaller {
                    organization_id: record.organization().clone(),
                    principal_id: person.clone(),
                    surface_id: super::super::reviewing::decision_helper::HELPER_CLEANUP_SURFACE
                        .to_owned(),
                    action_id: caller.action_id.clone(),
                    person: None,
                };
                match self
                    .delete_with(helper_conv, as_owner, ChatArtifacts::Delete)
                    .await
                {
                    Ok(_) | Err(ConversationError::DeletionIncomplete(_)) => deleted += 1,
                    Err(ConversationError::NotFound | ConversationError::Deleted) => {}
                    Err(error) => return Err(error),
                }
            }
            let creating = self.inner.helper_creation.lock().await;
            let moving = self.inner.owner_moves.moving().await;
            for placed in store.conversations_in(id).await? {
                if super::super::load_conversation(self.inner.metadata.as_ref(), &placed)
                    .await?
                    .is_none()
                {
                    store.forget(&placed).await?;
                }
            }
            let helper_made_since = self
                .inner
                .summaries
                .channel_helpers_in_project(found.owner().organization(), id.as_str())
                .await?
                .iter()
                .any(|helper| !helpers.contains(helper));
            if helper_made_since {
                continue;
            }
            self.empty_project(&caller, id).await?;
            let removed = store.remove(id).await?;
            drop(creating);
            drop(moving);
            if removed {
                let _ = self
                    .inner
                    .summaries
                    .delete_project_decisions(found.owner().organization(), id.as_str())
                    .await?;
                if found.folder().made {
                    self.let_go_made_folder(id)?;
                }
                return Ok(deleted);
            }
        }
        Err(ConversationError::Unavailable)
    }

    fn let_go_made_folder(&self, id: &ChannelId) -> Result<(), ConversationError> {
        self.channel_folders()
            .ok_or(ConversationError::Unavailable)?
            .let_go(id)
            .map_err(|_| ConversationError::Unavailable)
    }

    pub(in crate::application::service) async fn channel_for_action(
        &self,
        caller: &ConversationCaller,
        id: &ChannelId,
        action: AccessAction,
    ) -> Result<Channel, ConversationError> {
        let store = self
            .channel_store()
            .ok_or(ConversationError::ChannelNotFound)?;
        let found = store
            .get(id)
            .await?
            .ok_or(ConversationError::ChannelNotFound)?;
        if found.id() != id {
            return Err(ConversationError::Unavailable);
        }
        match self.admit_channel(
            caller,
            action,
            AccessResource::Channel {
                id: None,
                owner: found.owner(),
                made_for: found.made_for_app(),
            },
        ) {
            Ok(()) => Ok(found),
            Err(ChannelError::Unavailable) => Err(ConversationError::Unavailable),
            Err(_) => Err(ConversationError::ChannelNotFound),
        }
    }

    /// The approval preset a creation starts in when it names none: its
    /// channel's, or Ask outside one. A check of the creation (an owner
    /// phone's) asks this, so it judges the preset the conversation gets.
    /// A channel's defaults never change once made, so the answer holds
    /// until the creation applies it.
    pub async fn creation_default_mode(
        &self,
        caller: &ConversationCaller,
        channel: Option<&ChannelId>,
    ) -> Result<ConversationApprovalMode, ConversationError> {
        Ok(Self::starting_mode(
            None,
            self.channel_for_creation(caller, channel).await?.as_ref(),
        ))
    }

    /// What a creation starts in: the preset it asked for, else its
    /// channel's, else Ask.
    pub(in crate::application::service) fn starting_mode(
        requested: Option<ConversationApprovalMode>,
        channel: Option<&Channel>,
    ) -> ConversationApprovalMode {
        requested
            .or(channel.map(|channel| channel.defaults().mode))
            .unwrap_or_else(Self::default_creation_approval_mode)
    }

    /// Put a conversation being created in `channel`, before its record
    /// exists, so it never exists in the wrong place.
    pub(in crate::application::service) async fn place_in_channel(
        &self,
        id: &ConversationId,
        channel: Option<&Channel>,
    ) -> Result<(), ConversationError> {
        match (channel, self.channel_store()) {
            (None, _) => Ok(()),
            (Some(channel), Some(store)) => store.place(id, channel.id()).await,
            (Some(_), None) => Err(ConversationError::ChannelNotFound),
        }
    }

    /// Where `id`'s agent works, when it is in a stored channel or is the
    /// default channel's coordinator; `None` is any other conversation in the
    /// default channel, which works in the gateway's configured workspace.
    ///
    /// # Errors
    /// `Unavailable` when its placement, or the channel it names, cannot be
    /// read: a conversation is never opened somewhere else than its channel.
    pub(in crate::application::service) async fn agent_place(
        &self,
        id: &ConversationId,
    ) -> Result<Option<AgentPlace>, ConversationError> {
        let Some(store) = self.channel_store() else {
            return Ok(None);
        };
        let Some(channel) = store.channel_of(id).await? else {
            // The default channel's coordinator works in the gateway's
            // workspace, as every conversation there does, and is told it is
            // the main agent as a made channel's is. Which conversation that
            // is was settled once, by its owner, when it was created: its
            // pinned role says so, so the same id created by anyone else is
            // told nothing more.
            let workspace = self.inner.workspace.as_ref();
            return Ok(match workspace {
                Some(folder) if self.started_as_coordinator(id).await? => {
                    Some(AgentPlace {
                        folder: PathBuf::from(folder),
                        instructions: format!(
                            "This conversation is in the person's channel \"Conversations\", their default one. Its folder is {folder}.{MAIN_AGENT}"
                        ),
                    })
                }
                _ => None,
            });
        };
        let found = store
            .get(&channel)
            .await?
            .ok_or(ConversationError::Unavailable)?;
        let mut place = AgentPlace::of(&found);
        if *id == found.coordinator_id() {
            place.instructions.push_str(MAIN_AGENT);
        }
        Ok(Some(place))
    }

    /// Where `id`'s agent works and how it writes, as an opening tells its
    /// agent source.
    ///
    /// # Errors
    /// As [`Self::agent_place`], and `Metadata` when its style cannot be read.
    pub(in crate::application::service) async fn agent_brief(
        &self,
        id: &ConversationId,
    ) -> Result<AgentBrief, ConversationError> {
        let is_decision_helper = super::super::load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .is_some_and(|record| record.is_decision_helper());
        if is_decision_helper {
            let place = self.helper_agent_place(id).await?;
            return Ok(AgentBrief {
                place,
                job: Some(
                    super::super::reviewing::decision_helper::HELPER_SYSTEM_INSTRUCTIONS.to_owned(),
                ),
                style: None,
                account: None,
                initiator: None,
                conversation: Some(id.clone()),
                is_decision_helper: true,
            });
        }
        let (job, style) = self.role_and_style(id).await?;
        Ok(AgentBrief {
            place: self.agent_place(id).await?,
            job,
            style,
            account: None,
            initiator: None,
            conversation: Some(id.clone()),
            is_decision_helper: false,
        })
    }

    async fn helper_agent_place(
        &self,
        id: &ConversationId,
    ) -> Result<Option<AgentPlace>, ConversationError> {
        let Some(binding) = self
            .inner
            .summaries
            .helper_project_for_conversation(id)
            .await?
        else {
            return Ok(None);
        };
        if binding.project_id == ChannelId::DEFAULT {
            return Ok(self.inner.workspace.as_ref().map(|folder| AgentPlace {
                folder: PathBuf::from(folder),
                instructions: format!("Decision helper workspace for default project at {folder}."),
            }));
        }
        let Ok(channel_id) = ChannelId::new(&binding.project_id) else {
            return Ok(None);
        };
        let Some(store) = self.channel_store() else {
            return Ok(None);
        };
        let Some(found) = store.get(&channel_id).await? else {
            return Ok(None);
        };
        Ok(Some(AgentPlace::of(&found)))
    }

    /// The folder of stored channel `id`, `None` when no such channel is
    /// kept. Admits nothing: callers admit first.
    pub(in crate::application::service) async fn channel_folder(
        &self,
        id: &ChannelId,
    ) -> Result<Option<PathBuf>, ConversationError> {
        let Some(store) = self.channel_store() else {
            return Ok(None);
        };
        Ok(store
            .get(id)
            .await?
            .filter(|found| found.id() == id)
            .map(|found| found.folder().path.as_path().to_path_buf()))
    }

    /// The stored channel `id` is in; `None` is the default one.
    pub async fn channel_id_of(
        &self,
        id: &ConversationId,
    ) -> Result<Option<ChannelId>, ConversationError> {
        match self.channel_store() {
            Some(store) => store.channel_of(id).await,
            None => Ok(None),
        }
    }

    /// Where a thread an agent starts from `source` begins: in `source`'s
    /// channel, wherever it runs, and there on the preset
    /// `source` is on now, never the channel's default. A person who turned a
    /// conversation down to Ask has not let its agent start Full threads in
    /// the same folder. Outside a channel the thread starts as any creation
    /// that names no preset does.
    #[cfg_attr(not(unix), allow(dead_code))]
    pub async fn thread_start(
        &self,
        source: &ConversationId,
    ) -> Result<(Option<ChannelId>, Option<ConversationApprovalMode>), ConversationError> {
        let Some(channel) = self.channel_id_of(source).await? else {
            return Ok((None, None));
        };
        let record = super::super::load_conversation(self.inner.metadata.as_ref(), source)
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok((Some(channel), Some(record.approval_mode())))
    }

    /// The stored channels of the listed conversations.
    pub(in crate::application::service) async fn listed_channels(
        &self,
        ids: Vec<ConversationId>,
    ) -> Result<HashMap<ConversationId, ChannelId>, ConversationError> {
        match self.channel_store() {
            Some(store) if !ids.is_empty() => store.channels_of(ids).await,
            _ => Ok(HashMap::new()),
        }
    }

    /// Let go of a deleted conversation's placement.
    pub(in crate::application::service) async fn forget_channel_of(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        if let Some(store) = self.channel_store() {
            store.forget(id).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/channels.rs"]
mod tests;
