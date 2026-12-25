use async_trait::async_trait;
use nessa_auth::domain::GroupId;
use nessa_contract_people::methods::{
    AgentProfilesAddConnector, AgentProfilesDelete, AgentProfilesList,
    AgentProfilesRemoveConnector, AgentProfilesSave,
};
use nessa_contract_people::methods::{
    AgentProfilesAddConnectorError, AgentProfilesDeleteError, AgentProfilesListError,
    AgentProfilesRemoveConnectorError, AgentProfilesSaveError,
};
use nessa_contract_people::shapes::{
    AgentProfilesDeleteParams, AgentProfilesListParams, AgentProfilesListResult,
    AgentProfilesSaveParams, ProfileChangeResult, ProfileConnectorParams,
};
use nessa_conversation::application::agent_profiles::{
    profile_id_from_entropy, team_agent, AgentProfile, ProfileChange, ProfileName,
};
use nessa_conversation::application::{ProfileTarget, TeamRegistryError};
use nessa_conversation::domain::{ChannelId, ProfileId};
use nessa_deployment_core::Revision;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_mcp_authorization::application::team_connectors::ConnectorId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;

use super::refusals::FromTeam;
use super::wire::{owner_filter, profile, stored_mode};
use super::{id_entropy, well_formed, TeamArea};

struct Change {
    request: String,
    revision: u64,
    change: ProfileChange,
    creates: bool,
    allowed_now: Result<(), TeamRegistryError>,
}

impl Change {
    fn to_a_kept_profile(request: String, revision: u64, change: ProfileChange) -> Self {
        Self {
            request,
            revision,
            change,
            creates: false,
            allowed_now: Ok(()),
        }
    }
}

impl TeamArea {
    async fn change_profile<E: FromTeam>(
        &self,
        caller: &Caller,
        asked: Change,
    ) -> Result<ProfileChangeResult, Refused<E>> {
        let registry = self.registry()?;
        let _still_a_member = self.membership_held(caller).await?;
        let asking = self.asking(caller).await?;
        let profile_id = asked.change.profile().as_str().to_owned();
        let applied = registry.change_profile(
            asking.who(),
            Revision::new(asked.revision),
            &asked.request,
            asked.change,
            asked.creates,
            asked.allowed_now,
        );
        let applied = applied.await.map_err(E::refused)?;
        Ok(ProfileChangeResult {
            request_id: asked.request,
            applied: applied.applied,
            revision: applied.revision.get(),
            profile_id,
        })
    }

    fn offered(&self, agent: AgentId, model: &str) -> Result<(), TeamRegistryError> {
        match self.models.offers(agent, model) {
            Some(true) => Ok(()),
            Some(false) => Err(TeamRegistryError::ModelUnknown),
            None => Err(TeamRegistryError::Unavailable),
        }
    }
}

enum Target {
    Chat(ConversationId),
    Project(ChannelId),
}

impl Target {
    fn of(
        params: &AgentProfilesListParams,
    ) -> Result<Option<Self>, Refused<AgentProfilesListError>> {
        let target = match (&params.session_id, &params.project_id) {
            (None, None) => return Ok(None),
            (Some(_), Some(_)) => None,
            _ if params.owner_id.is_some() => None,
            (Some(chat), None) => ConversationId::new(chat).ok().map(Self::Chat),
            (None, Some(project)) => ChannelId::new(project).ok().map(Self::Project),
        };
        well_formed(target).map(Some)
    }

    fn named(&self) -> ProfileTarget<'_> {
        match self {
            Self::Chat(chat) => ProfileTarget::Conversation(chat),
            Self::Project(project) => ProfileTarget::Channel(project),
        }
    }
}

#[async_trait]
impl Handle<AgentProfilesList> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentProfilesListParams,
    ) -> Result<AgentProfilesListResult, Refused<AgentProfilesListError>> {
        let target = Target::of(&params)?;
        let owner = owner_filter(params.owner_id)?;
        let registry = self.registry()?;
        let asking = self.asking(caller).await?;
        let refused = AgentProfilesListError::refused;
        if let Some(target) = target {
            let listed = registry.profiles_for(asking.who(), target.named()).await;
            let listed = listed.map_err(refused)?;
            return Ok(AgentProfilesListResult {
                revision: listed.revision.get(),
                items: listed.profiles.into_iter().map(profile).collect(),
                session_profile_id: listed.bound.map(|bound| bound.as_str().to_owned()),
            });
        }
        let listed = registry.profiles(asking.who(), owner.as_ref()).await;
        let (revision, listed) = listed.map_err(refused)?;
        Ok(AgentProfilesListResult {
            revision: revision.get(),
            items: listed.into_iter().map(profile).collect(),
            session_profile_id: None,
        })
    }
}

#[async_trait]
impl Handle<AgentProfilesSave> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentProfilesSaveParams,
    ) -> Result<ProfileChangeResult, Refused<AgentProfilesSaveError>> {
        let agent = well_formed(AgentId::parse(&params.agent))?;
        if !team_agent(agent) {
            return Err(Refused::Because(
                AgentProfilesSaveError::ProfileAgentUnsupported,
            ));
        }
        let allowed_now = self.offered(agent, &params.model);
        let creates = params.profile_id.is_none();
        let id = match params.profile_id {
            Some(id) => well_formed(ProfileId::new(id))?,
            None => profile_id_from_entropy(id_entropy(caller, "profile", &params.request_id)),
        };
        let approval_mode = match params.approval_mode {
            Some(mode) => Some(stored_mode(mode)),
            None => creates.then_some(ConversationApprovalMode::Ask),
        };
        let profile = AgentProfile {
            id,
            owner: well_formed(GroupId::new(params.owner_id).ok())?,
            name: well_formed(ProfileName::new(params.name))?,
            agent,
            model: well_formed(ConversationModelId::new(params.model).ok())?,
            approval_mode: well_formed(approval_mode)?,
            connectors: Default::default(),
        };
        let change = Change {
            request: params.request_id,
            revision: params.if_revision,
            change: ProfileChange::Save(profile),
            creates,
            allowed_now,
        };
        self.change_profile(caller, change).await
    }
}

#[async_trait]
impl Handle<AgentProfilesDelete> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentProfilesDeleteParams,
    ) -> Result<ProfileChangeResult, Refused<AgentProfilesDeleteError>> {
        let change = ProfileChange::Remove(well_formed(ProfileId::new(params.profile_id))?);
        let change = Change::to_a_kept_profile(params.request_id, params.if_revision, change);
        self.change_profile(caller, change).await
    }
}

#[async_trait]
impl Handle<AgentProfilesAddConnector> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProfileConnectorParams,
    ) -> Result<ProfileChangeResult, Refused<AgentProfilesAddConnectorError>> {
        let change = with_connector(params, ProfileChange::Attach)?;
        self.change_profile(caller, change).await
    }
}

#[async_trait]
impl Handle<AgentProfilesRemoveConnector> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProfileConnectorParams,
    ) -> Result<ProfileChangeResult, Refused<AgentProfilesRemoveConnectorError>> {
        let change = with_connector(params, ProfileChange::Detach)?;
        self.change_profile(caller, change).await
    }
}

fn with_connector<E>(
    params: ProfileConnectorParams,
    change: fn(ProfileId, ConnectorId) -> ProfileChange,
) -> Result<Change, Refused<E>> {
    let profile = well_formed(ProfileId::new(params.profile_id))?;
    let connector = well_formed(ConnectorId::new(params.connector_id))?;
    let change = change(profile, connector);
    Ok(Change::to_a_kept_profile(
        params.request_id,
        params.if_revision,
        change,
    ))
}
