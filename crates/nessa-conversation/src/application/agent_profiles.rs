use crate::domain::ProfileId;
use async_trait::async_trait;
use nessa_auth::domain::{GroupId, OrganizationId, PrincipalId};
use nessa_deployment::application::Revision;
use nessa_mcp_authorization::application::team_connectors::{ConnectorId, TeamStoreError};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};
use std::collections::{BTreeMap, BTreeSet};

pub use nessa_mcp_authorization::application::team_connectors::base32_letters;

pub const MAX_PROFILES: usize = 256;
pub const MAX_PROFILE_CONNECTORS: usize = 32;
pub const MAX_PROFILE_NAME_CHARS: usize = 80;

pub fn profile_id_from_entropy(bytes: [u8; 10]) -> ProfileId {
    ProfileId::new(format!("pf_{}", base32_letters(bytes))).expect("ten base32 letters")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProfileName(String);

impl ProfileName {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let count = value.chars().count();
        let well_formed = (1..=MAX_PROFILE_NAME_CHARS).contains(&count)
            && value.trim() == value
            && !value.chars().any(char::is_control);
        well_formed.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentProfile {
    pub id: ProfileId,
    pub owner: GroupId,
    pub name: ProfileName,
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub approval_mode: ConversationApprovalMode,
    pub connectors: BTreeSet<ConnectorId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProfileSet {
    pub revision: Revision,
    pub profiles: BTreeMap<ProfileId, AgentProfile>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProfileChange {
    Save(AgentProfile),
    Remove(ProfileId),
    Attach(ProfileId, ConnectorId),
    Detach(ProfileId, ConnectorId),
}

impl ProfileChange {
    pub fn profile(&self) -> &ProfileId {
        match self {
            Self::Save(profile) => &profile.id,
            Self::Remove(id) | Self::Attach(id, _) | Self::Detach(id, _) => id,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileRefusal {
    NotFound,
    AgentUnsupported,
    OwnerFixed,
    InUse,
    Capacity,
    ConnectorNotFound,
}

impl ProfileRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "profile_not_found",
            Self::AgentUnsupported => "profile_agent_unsupported",
            Self::OwnerFixed => "invalid_request",
            Self::InUse => "profile_in_use",
            Self::Capacity => "profile_capacity",
            Self::ConnectorNotFound => "connector_not_found",
        }
    }
}

/// Whether a team chat can run `agent`: one a sandbox runs behind the model
/// egress.
pub fn team_agent(agent: AgentId) -> bool {
    nessa_types::agents::vendors::compiled(agent)
        .is_some_and(|descriptor| descriptor.launch.sandbox_egress.is_some())
}

pub struct ProfileFacts<'a> {
    pub bound: &'a dyn Fn(&ProfileId) -> bool,
    pub connector_exists: &'a dyn Fn(&ConnectorId) -> bool,
}

impl ProfileSet {
    pub fn empty() -> Self {
        Self {
            revision: Revision::new(0),
            profiles: BTreeMap::new(),
        }
    }

    pub fn apply(
        &self,
        change: &ProfileChange,
        facts: &ProfileFacts<'_>,
    ) -> Result<Self, ProfileRefusal> {
        let mut profiles = self.profiles.clone();
        match change {
            ProfileChange::Save(profile) => {
                if !team_agent(profile.agent) {
                    return Err(ProfileRefusal::AgentUnsupported);
                }
                match profiles.get(&profile.id) {
                    Some(kept) if kept.owner != profile.owner => {
                        return Err(ProfileRefusal::OwnerFixed)
                    }
                    Some(kept) => {
                        let saved = AgentProfile {
                            connectors: kept.connectors.clone(),
                            ..profile.clone()
                        };
                        profiles.insert(profile.id.clone(), saved);
                    }
                    None => {
                        if profiles.len() >= MAX_PROFILES {
                            return Err(ProfileRefusal::Capacity);
                        }
                        let saved = AgentProfile {
                            connectors: BTreeSet::new(),
                            ..profile.clone()
                        };
                        profiles.insert(profile.id.clone(), saved);
                    }
                }
            }
            ProfileChange::Remove(id) => {
                if !profiles.contains_key(id) {
                    return Err(ProfileRefusal::NotFound);
                }
                if (facts.bound)(id) {
                    return Err(ProfileRefusal::InUse);
                }
                profiles.remove(id);
            }
            ProfileChange::Attach(id, connector) => {
                let Some(kept) = profiles.get(id) else {
                    return Err(ProfileRefusal::NotFound);
                };
                if !(facts.connector_exists)(connector) {
                    return Err(ProfileRefusal::ConnectorNotFound);
                }
                if !kept.connectors.contains(connector)
                    && kept.connectors.len() >= MAX_PROFILE_CONNECTORS
                {
                    return Err(ProfileRefusal::Capacity);
                }
                let mut connectors = kept.connectors.clone();
                connectors.insert(connector.clone());
                let saved = AgentProfile {
                    connectors,
                    ..kept.clone()
                };
                profiles.insert(id.clone(), saved);
            }
            ProfileChange::Detach(id, connector) => {
                let Some(kept) = profiles.get(id) else {
                    return Err(ProfileRefusal::NotFound);
                };
                let mut connectors = kept.connectors.clone();
                connectors.remove(connector);
                let saved = AgentProfile {
                    connectors,
                    ..kept.clone()
                };
                profiles.insert(id.clone(), saved);
            }
        }
        Ok(Self {
            revision: Revision::new(self.revision.get() + 1),
            profiles,
        })
    }

    pub fn attaching(&self, connector: &ConnectorId) -> impl Iterator<Item = &ProfileId> + '_ {
        let connector = connector.clone();
        self.profiles
            .values()
            .filter(move |profile| profile.connectors.contains(&connector))
            .map(|profile| &profile.id)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProfileApplied {
    Committed(Revision),
    Repeated {
        revision: Revision,
        profile: ProfileId,
    },
    Stale(Revision),
    Reused,
    Refused(ProfileRefusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BindingApplied {
    Committed,
    Unchanged,
    RequestReused,
    ProfileGone,
}

#[async_trait]
pub trait AgentProfiles: Send + Sync {
    async fn read(&self, organization: &OrganizationId) -> Result<ProfileSet, TeamStoreError>;

    async fn bound_counts(
        &self,
        organization: &OrganizationId,
    ) -> Result<BTreeMap<ProfileId, u64>, TeamStoreError>;

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ProfileChange,
    ) -> Result<ProfileApplied, TeamStoreError>;
}

#[derive(Clone)]
pub struct BindingRequest {
    pub principal: PrincipalId,
    pub id: String,
    pub if_unbound: bool,
}

#[async_trait]
pub trait ProfileBindings: Send + Sync {
    async fn bind(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        owner: &GroupId,
        request: Option<&BindingRequest>,
    ) -> Result<BindingApplied, TeamStoreError>;

    async fn binding_reply(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        request: &BindingRequest,
    ) -> Result<Option<BindingApplied>, TeamStoreError>;

    async fn unbind(&self, conversation: &ConversationId) -> Result<(), TeamStoreError>;

    async fn erase(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
    ) -> Result<(), TeamStoreError>;

    async fn bound(
        &self,
        conversation: &ConversationId,
    ) -> Result<Option<ProfileId>, TeamStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrganizationGroups {
    pub root: GroupId,
    pub live: BTreeSet<GroupId>,
}

#[async_trait]
pub trait OrganizationRoot: Send + Sync {
    async fn groups(
        &self,
        organization: &OrganizationId,
    ) -> Result<OrganizationGroups, TeamStoreError>;
}

#[derive(Clone)]
pub struct TeamProfiles {
    pub profiles: std::sync::Arc<dyn AgentProfiles>,
    pub bindings: std::sync::Arc<dyn ProfileBindings>,
    pub connectors:
        std::sync::Arc<dyn nessa_mcp_authorization::application::team_connectors::TeamConnectors>,
    pub roots: std::sync::Arc<dyn OrganizationRoot>,
    pub accounts: std::sync::Arc<dyn crate::application::model_accounts::ModelAccountStore>,
    pub prices: std::sync::Arc<dyn crate::application::TurnPriceStamp>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TurnProfileRefusal {
    Required,
    NotUsable,
}

pub fn usable_by(profile: &AgentProfile, owner: &GroupId, root: &GroupId) -> bool {
    &profile.owner == owner || &profile.owner == root
}

pub fn profile_for_turn<'a>(
    owner: &GroupId,
    bound: Option<&ProfileId>,
    set: &'a ProfileSet,
    root: &GroupId,
) -> Result<&'a AgentProfile, TurnProfileRefusal> {
    let bound = bound.ok_or(TurnProfileRefusal::Required)?;
    let profile = set
        .profiles
        .get(bound)
        .ok_or(TurnProfileRefusal::Required)?;
    if usable_by(profile, owner, root) {
        Ok(profile)
    } else {
        Err(TurnProfileRefusal::NotUsable)
    }
}
