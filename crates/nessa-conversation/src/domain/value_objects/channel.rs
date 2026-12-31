use super::channel_place::TwinOf;
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId, LATEST_TIME_MS};
use nessa_types::agents::AgentId;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const MAX_CHANNEL_NAME_CHARS: usize = 80;
pub const MAX_CHANNEL_NOTES_BYTES: usize = 8_192;
pub const MAX_CHANNEL_RESOURCES: usize = 32;
pub const MAX_CHANNEL_RESOURCE_BYTES: usize = 16_384;
pub const MAX_CHANNEL_PATH_BYTES: usize = 4096;
pub const MAX_CHANNELS_PER_OWNER: usize = 1000;
pub const MAX_CHANNEL_REQUEST_ID_BYTES: usize = 256;
pub const MAX_CHANNEL_TWINS: usize = 32;
pub const MAX_TWIN_GATEWAY_BYTES: usize = 200;
pub const MAX_COPY_BYTES: usize = 67_108_864;
pub const COPY_CHUNK_BYTES: usize = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelRefusal {
    Id,
    Name,
    Notes,
    Path,
    Resources,
    RequestId,
    Time,
    Place,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelId(String);

impl ChannelId {
    pub const DEFAULT: &'static str = nessa_conversation_core::channel_id::DEFAULT_CHANNEL_ID;

    pub fn new(value: &str) -> Result<Self, ChannelRefusal> {
        if !nessa_conversation_core::channel_id::is_valid_channel_id(value) {
            return Err(ChannelRefusal::Id);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn default_channel() -> Self {
        Self(Self::DEFAULT.to_owned())
    }

    pub fn from_random(bytes: [u8; 10]) -> Self {
        Self(nessa_conversation_core::channel_id::format_channel_id_from_random(bytes))
    }

    pub fn is_default(&self) -> bool {
        self.0 == Self::DEFAULT
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ChannelId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelName(String);

impl ChannelName {
    pub fn new(value: &str) -> Result<Self, ChannelRefusal> {
        let trimmed = value.trim();
        if trimmed.is_empty()
            || trimmed.chars().count() > MAX_CHANNEL_NAME_CHARS
            || trimmed.chars().any(char::is_control)
        {
            return Err(ChannelRefusal::Name);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelNotes(String);

impl ChannelNotes {
    pub fn new(value: &str) -> Result<Self, ChannelRefusal> {
        let trimmed = value.trim();
        if trimmed.len() > MAX_CHANNEL_NOTES_BYTES
            || trimmed
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(ChannelRefusal::Notes);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChannelPath(PathBuf);

impl ChannelPath {
    pub fn new(path: PathBuf) -> Result<Self, ChannelRefusal> {
        let Some(text) = path.to_str() else {
            return Err(ChannelRefusal::Path);
        };
        if !path.is_absolute()
            || text.len() > MAX_CHANNEL_PATH_BYTES
            || text.chars().any(char::is_control)
        {
            return Err(ChannelRefusal::Path);
        }
        Ok(Self(path))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        self.0.to_str().expect("checked as UTF-8 when made")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelResources(Vec<ChannelPath>);

impl ChannelResources {
    pub fn new(paths: Vec<ChannelPath>) -> Result<Self, ChannelRefusal> {
        let bytes: usize = paths.iter().map(|path| path.as_str().len()).sum();
        if paths.len() > MAX_CHANNEL_RESOURCES || bytes > MAX_CHANNEL_RESOURCE_BYTES {
            return Err(ChannelRefusal::Resources);
        }
        for (index, path) in paths.iter().enumerate() {
            if paths[..index].contains(path) {
                return Err(ChannelRefusal::Resources);
            }
        }
        Ok(Self(paths))
    }

    pub fn paths(&self) -> &[ChannelPath] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelFolder {
    pub path: ChannelPath,
    pub made: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelDefaults {
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub mode: ConversationApprovalMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    id: ChannelId,
    coordinator: nessa_conversation_core::ConversationId,
    owner: Owner,
    name: ChannelName,
    folder: ChannelFolder,
    defaults: ChannelDefaults,
    notes: ChannelNotes,
    resources: ChannelResources,
    request_id: String,
    created_at_ms: u64,
    twin_of: Option<TwinOf>,
    coordinator_on: bool,
    own_branches: bool,
    made_for: Option<PrincipalId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelParts {
    pub name: ChannelName,
    pub folder: ChannelFolder,
    pub defaults: ChannelDefaults,
    pub notes: ChannelNotes,
    pub resources: ChannelResources,
}

impl Channel {
    pub fn new(
        id: ChannelId,
        owner: Owner,
        parts: ChannelParts,
        request_id: String,
        created_at_ms: u64,
    ) -> Result<Self, ChannelRefusal> {
        if id.is_default() {
            return Err(ChannelRefusal::Id);
        }
        if request_id.is_empty() || request_id.len() > MAX_CHANNEL_REQUEST_ID_BYTES {
            return Err(ChannelRefusal::RequestId);
        }
        if created_at_ms > LATEST_TIME_MS {
            return Err(ChannelRefusal::Time);
        }
        let ChannelParts {
            name,
            folder,
            defaults,
            notes,
            resources,
        } = parts;
        let coordinator = initial_coordinator(&id);
        Ok(Self {
            id,
            coordinator,
            owner,
            name,
            folder,
            defaults,
            notes,
            resources,
            request_id,
            created_at_ms,
            twin_of: None,
            coordinator_on: true,
            own_branches: true,
            made_for: None,
        })
    }

    pub fn made_for(self, app: Option<PrincipalId>) -> Self {
        Self {
            made_for: app,
            ..self
        }
    }

    pub fn made_for_app(&self) -> Option<&PrincipalId> {
        self.made_for.as_ref()
    }

    pub fn id(&self) -> &ChannelId {
        &self.id
    }
    pub fn organization(&self) -> &OrganizationId {
        self.owner.organization()
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    pub fn name(&self) -> &ChannelName {
        &self.name
    }
    pub fn folder(&self) -> &ChannelFolder {
        &self.folder
    }
    pub fn coordinator_id(&self) -> nessa_conversation_core::ConversationId {
        self.coordinator.clone()
    }
    pub fn with_coordinator(&self, coordinator: nessa_conversation_core::ConversationId) -> Self {
        Self {
            coordinator,
            ..self.clone()
        }
    }
    pub fn lead(&self) -> Option<nessa_conversation_core::ConversationId> {
        self.coordinator_on.then(|| self.coordinator.clone())
    }
    pub fn coordinator_on(&self) -> bool {
        self.coordinator_on
    }
    #[must_use]
    pub fn with_coordinator_on(&self, on: bool) -> Self {
        Self {
            coordinator_on: on,
            ..self.clone()
        }
    }
    pub fn switched(&self, switch: ChannelSwitch) -> bool {
        match switch {
            ChannelSwitch::Coordinator => self.coordinator_on(),
            ChannelSwitch::OwnBranches => self.own_branches(),
        }
    }
    pub fn own_branches(&self) -> bool {
        self.own_branches && !self.id.is_default()
    }
    pub fn may_have_own_branches(&self) -> bool {
        !self.id.is_default() && self.twin_of.is_none()
    }
    #[must_use]
    pub fn with_own_branches(&self, on: bool) -> Self {
        Self {
            own_branches: on,
            ..self.clone()
        }
    }
    #[must_use]
    pub fn with_twin_of(&self, twin_of: Option<TwinOf>) -> Self {
        let coordinator = twin_of
            .as_ref()
            .and_then(TwinOf::coordinator)
            .cloned()
            .unwrap_or_else(|| self.coordinator.clone());
        Self {
            own_branches: self.own_branches && twin_of.is_none(),
            twin_of,
            coordinator,
            ..self.clone()
        }
    }
    pub fn twin_of(&self) -> Option<&TwinOf> {
        self.twin_of.as_ref()
    }
    pub fn defaults(&self) -> &ChannelDefaults {
        &self.defaults
    }
    pub fn notes(&self) -> &ChannelNotes {
        &self.notes
    }
    pub fn resources(&self) -> &ChannelResources {
        &self.resources
    }
    pub fn request_id(&self) -> &str {
        &self.request_id
    }
    pub fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    pub fn made_of(&self, parts: &ChannelRequest) -> bool {
        self.name == parts.name
            && self.defaults == parts.defaults
            && self.notes == parts.notes
            && self.resources == parts.resources
            && self.made_for == parts.made_for
            && match (&self.twin_of, &parts.twin_of) {
                (None, None) => true,
                (Some(made), Some(asked)) => made.same_root(asked),
                _ => false,
            }
            && match &parts.folder {
                None => self.folder.made,
                Some(chosen) => !self.folder.made && &self.folder.path == chosen,
            }
    }

    pub fn instructions(&self) -> String {
        let mut text = format!(
            "This conversation is in the person's channel \"{}\".",
            self.name.as_str()
        );
        text.push_str(" Its folder is ");
        text.push_str(self.folder.path.as_str());
        text.push('.');
        if !self.notes.is_empty() {
            text.push_str("\n\nThe person's notes for every conversation in this channel:\n");
            text.push_str(self.notes.as_str());
        }
        if !self.resources.is_empty() {
            text.push_str(
                "\n\nFiles and folders the person attached to this channel. Read them when they are relevant to the request:",
            );
            for path in self.resources.paths() {
                text.push_str("\n- ");
                text.push_str(path.as_str());
            }
        }
        text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelSwitch {
    Coordinator,
    OwnBranches,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRequest {
    pub name: ChannelName,
    pub folder: Option<ChannelPath>,
    pub defaults: ChannelDefaults,
    pub notes: ChannelNotes,
    pub resources: ChannelResources,
    pub coordinator_on: bool,
    pub twin_of: Option<TwinOf>,
    pub made_for: Option<PrincipalId>,
}

#[cfg(test)]
#[path = "../../../tests/conversation/channel.rs"]
mod tests;

fn initial_coordinator(id: &ChannelId) -> nessa_conversation_core::ConversationId {
    let hash = Sha256::digest(format!("nessa-channel-coordinator:{id}"));
    let mut bytes: [u8; 16] = hash[..16].try_into().expect("digest prefix");
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    nessa_conversation_core::ConversationId::new(&uuid::Uuid::from_bytes(bytes).to_string())
        .expect("canonical coordinator identity")
}
