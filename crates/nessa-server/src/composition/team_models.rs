use super::agent::{catalog_provider, AgentsConfig};
use super::egress::upstreams;
use super::local_auth::conversation_root;
use super::model_offer_audit::{record_refusal, PayingKey, Requester, DIRECTORY};
use super::stores::secrets::DeploymentSecrets;
use async_trait::async_trait;
use nessa_agent_launch::protocol::Payer;
use nessa_agent_launch::spec::{EgressProvider, LaunchAgent};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::OrganizationId;
use nessa_catalog::application::{Catalog, CatalogReader, CatalogSnapshot};
use nessa_conversation::application::{PaidModel, TeamModel, TeamModels};
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_model_egress::application::{same_model, KeyModelLists, KeyModels};
use nessa_sdk::permissions::ActionContext;
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct Inputs<'a> {
    pub(super) catalog: Catalog,
    pub(super) secrets: Option<&'a DeploymentSecrets>,
    pub(super) agents: Option<&'a AgentsConfig>,
    pub(super) namespace: &'a Path,
    pub(super) clock: Arc<dyn Clock>,
}

pub(super) struct KeyedTeamModels {
    catalog: Arc<dyn CatalogReader>,
    lists: Option<KeyModelLists>,
    configured: Vec<AgentId>,
    audit: PathBuf,
    clock: Arc<dyn Clock>,
}

impl KeyedTeamModels {
    pub(super) fn compose(inputs: Inputs<'_>) -> Self {
        let Inputs {
            catalog,
            secrets,
            agents,
            namespace,
            clock,
        } = inputs;
        let configured = agents.map(AgentsConfig::agents).unwrap_or_default();
        Self {
            catalog: Arc::new(catalog),
            lists: secrets.map(|secrets| {
                let keys = secrets.model_keys();
                KeyModelLists::new(Arc::new(keys), upstreams())
            }),
            configured: configured.into_iter().map(|(agent, _)| agent).collect(),
            audit: conversation_root(namespace).join("audit").join(DIRECTORY),
            clock,
        }
    }

    async fn of_key(
        &self,
        organization: &OrganizationId,
        payer: &Payer,
        provider: EgressProvider,
    ) -> Arc<KeyModels> {
        match &self.lists {
            Some(lists) => {
                lists
                    .of(organization.as_str(), &payer.group, provider)
                    .await
            }
            None => Arc::new(KeyModels::Unknown),
        }
    }
}

fn provider_of(agent: AgentId) -> Option<EgressProvider> {
    LaunchAgent::named(agent.name()).map(|agent| agent.provider())
}

fn key_offers(snapshot: &CatalogSnapshot, provider: &str, listed: &KeyModels, model: &str) -> bool {
    let KeyModels::Listed(listed) = listed else {
        return true;
    };
    snapshot.in_whole_list(provider, model, |named| {
        listed.iter().any(|each| same_model(each, named))
    })
}

#[async_trait]
impl TeamModels for KeyedTeamModels {
    async fn list(
        &self,
        organization: &OrganizationId,
        agent: AgentId,
        payer: Option<&Payer>,
    ) -> Result<Vec<TeamModel>, TeamStoreError> {
        let Some(egress) = provider_of(agent).filter(|_| self.configured.contains(&agent)) else {
            return Ok(Vec::new());
        };
        let listed = match payer {
            Some(payer) => self.of_key(organization, payer, egress).await,
            None => Arc::new(KeyModels::Unknown),
        };
        let snapshot = self.catalog.current();
        let provider = catalog_provider(agent, &snapshot);
        let prices = snapshot.prices().table();
        snapshot
            .members()
            .configured_models()
            .models()
            .into_iter()
            .filter(|model| {
                model.provider == provider
                    && prices.model(egress, &model.model_id).is_some()
                    && key_offers(&snapshot, provider, &listed, &model.model_id)
            })
            .map(|model| {
                Ok(TeamModel {
                    agent,
                    model: ConversationModelId::new(model.model_id)
                        .map_err(|error| TeamStoreError::Unavailable(error.to_string()))?,
                    display_name: model.display_name,
                })
            })
            .collect()
    }

    async fn offers(&self, paid: PaidModel<'_>) -> bool {
        let Some(egress) = provider_of(paid.agent) else {
            return true;
        };
        let listed = self.of_key(paid.organization, paid.payer, egress).await;
        let snapshot = self.catalog.current();
        let provider = catalog_provider(paid.agent, &snapshot);
        key_offers(&snapshot, provider, &listed, paid.model.as_str())
    }

    async fn record_refusal(
        &self,
        paid: PaidModel<'_>,
        conversation: &ConversationId,
        initiator: &ActionContext,
    ) -> Result<(), TeamStoreError> {
        let requester = Requester {
            initiator: Some(initiator.clone()),
            conversation: Some(conversation.clone()),
            payer: Some(PayingKey {
                organization: paid.organization.as_str().to_owned(),
                group: paid.payer.group.clone(),
            }),
        };
        let (audit, snapshot) = (self.audit.clone(), self.catalog.current());
        let (agent, model) = (paid.agent, paid.model.as_str().to_owned());
        let at = self.clock.unix_milliseconds();
        nessa_telemetry::blocking(move || {
            record_refusal(&audit, &snapshot, agent, &model, &requester, at)
        })
        .await
        .map_err(|error| TeamStoreError::Unavailable(error.to_string()))?
        .map_err(|error| TeamStoreError::Unavailable(error.to_string()))
    }
}

#[cfg(test)]
#[path = "../../tests/composition/team_models.rs"]
mod tests;
