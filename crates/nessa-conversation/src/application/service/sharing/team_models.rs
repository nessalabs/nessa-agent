use super::super::{ConversationError, ConversationService, TeamRegistryError};
use super::team_registry::RegistryCaller;
use crate::application::agent_profiles::{team_agent, AgentProfile, TeamProfiles};
use crate::application::team_models::MAX_TEAM_MODELS;
use crate::application::team_turn::payer_for;
use crate::application::{PaidModel, TeamModel, TeamTurnStart};
use futures_util::future::try_join_all;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::{domain::GroupId, domain::OrganizationId};
use nessa_conversation_core::ConversationId;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::{vendors, AgentId};

#[derive(Clone, Copy, Debug)]
pub(in crate::application::service) struct Running<'a> {
    pub(in crate::application::service) organization: &'a OrganizationId,
    pub(in crate::application::service) agent: AgentId,
    pub(in crate::application::service) model: &'a ConversationModelId,
}

impl<'a> Running<'a> {
    pub(in crate::application::service) fn of(
        profile: &'a AgentProfile,
        organization: &'a OrganizationId,
    ) -> Self {
        Self {
            organization,
            agent: profile.agent,
            model: &profile.model,
        }
    }
}

fn unread(error: TeamStoreError) -> ConversationError {
    tracing::warn!(%error, "the models of a team chat's key could not be read");
    ConversationError::Unavailable
}

fn unbound() -> TeamStoreError {
    TeamStoreError::Unavailable("team profiles are not bound".into())
}

async fn models_of(
    team: &TeamProfiles,
    organization: &OrganizationId,
    owner: &GroupId,
    root: &GroupId,
    agents: &[AgentId],
) -> Result<Vec<TeamModel>, TeamStoreError> {
    let accounts = &team.accounts.read(organization).await?;
    let of_agents = agents.iter().map(|agent| async move {
        let payer = payer_for(owner, root, *agent, accounts).ok();
        let payer = payer.as_ref().map(|(_, payer)| payer);
        team.models.list(organization, *agent, payer).await
    });
    let models = try_join_all(of_agents).await?.concat();
    if models.len() > MAX_TEAM_MODELS {
        return Err(TeamStoreError::Unavailable(format!(
            "a team may use {} models, more than one answer holds",
            models.len()
        )));
    }
    Ok(models)
}

impl ConversationService {
    pub(in crate::application::service) async fn team_offers(
        &self,
        start: &TeamTurnStart,
        running: Running<'_>,
        refused: Option<(&ConversationId, &ActionContext)>,
    ) -> Result<bool, ConversationError> {
        let team = self.team_profiles().ok_or(ConversationError::Unavailable)?;
        let accounts = team.accounts.read(running.organization).await;
        let accounts = accounts.map_err(unread)?;
        let Ok((_, payer)) = payer_for(&start.owner, &start.root, running.agent, &accounts) else {
            return Ok(true);
        };
        let paid = PaidModel {
            organization: running.organization,
            payer: &payer,
            agent: running.agent,
            model: running.model,
        };
        if team.models.offers(paid).await {
            return Ok(true);
        }
        if let Some((conversation, initiator)) = refused {
            let recorded = team.models.record_refusal(paid, conversation, initiator);
            recorded.await.map_err(|error| {
                tracing::warn!(%error, "a refused team model could not be recorded");
                ConversationError::Audit
            })?;
        }
        Ok(false)
    }

    pub(in crate::application::service) async fn admit_team_model(
        &self,
        start: &TeamTurnStart,
        running: Running<'_>,
        conversation: &ConversationId,
        initiator: &ActionContext,
    ) -> Result<(), ConversationError> {
        let asked = Some((conversation, initiator));
        match self.team_offers(start, running, asked).await? {
            true => Ok(()),
            false => Err(ConversationError::ModelNotOfferedByProvider),
        }
    }

    pub(in crate::application::service) async fn ask_team_models(
        &self,
        start: &TeamTurnStart,
        conversation: &ConversationId,
    ) -> Result<(), ConversationError> {
        let record = self.inner.metadata.load(conversation).await?;
        let record = record.ok_or(ConversationError::NotFound)?;
        if let Some(agent) = record.agent() {
            let running = Running {
                organization: record.organization(),
                agent,
                model: record.model(),
            };
            self.team_offers(start, running, None).await?;
        }
        Ok(())
    }

    pub(in crate::application::service) async fn team_has(
        &self,
        organization: &OrganizationId,
        owner: &GroupId,
        agent: AgentId,
        model: &ConversationModelId,
    ) -> Result<bool, TeamStoreError> {
        let team = self.team_profiles().ok_or_else(unbound)?;
        let root = team.roots.groups(organization).await?.root;
        let models = models_of(team, organization, owner, &root, &[agent]).await?;
        Ok(models.iter().any(|each| each.model == *model))
    }

    pub async fn team_models(
        &self,
        who: RegistryCaller<'_>,
        owner: &GroupId,
        agent: Option<AgentId>,
    ) -> Result<Option<Vec<TeamModel>>, TeamRegistryError> {
        let team = self.team()?;
        let groups = self.organization_groups(who.caller).await?;
        if !groups.live.contains(owner) || !self.reads_profiles(who, owner, &groups)? {
            return Ok(None);
        }
        let organization = &who.caller.organization_id;
        let agents: Vec<_> = vendors::ids()
            .filter(|each| team_agent(*each) && agent.is_none_or(|agent| agent == *each))
            .collect();
        models_of(team, organization, owner, &groups.root, &agents)
            .await
            .map(Some)
            .map_err(TeamRegistryError::from)
    }

    pub(in crate::application::service) async fn runnable_by(
        &self,
        organization: &OrganizationId,
        owner: &GroupId,
        root: &GroupId,
        profiles: &[AgentProfile],
    ) -> Result<impl Fn(&AgentProfile) -> bool, TeamRegistryError> {
        let named = |agent| profiles.iter().any(|profile| profile.agent == agent);
        let agents: Vec<_> = vendors::ids().filter(|agent| named(*agent)).collect();
        let models = models_of(self.team()?, organization, owner, root, &agents).await?;
        Ok(move |profile: &AgentProfile| {
            models
                .iter()
                .any(|model| model.agent == profile.agent && model.model == profile.model)
        })
    }
}
