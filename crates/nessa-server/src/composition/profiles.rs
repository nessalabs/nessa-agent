use crate::core::RunError;
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_auth::{application::group_admin::GroupAdmin, application::group_admin::WorkStore};
use nessa_conversation_stores::infrastructure::agent_profiles::TeamProfileStore;
use nessa_gateway::conversation::application::agent_profiles::{
    OrganizationGroups, OrganizationRoot, TeamProfiles,
};
use nessa_gateway::conversation::application::model_accounts::ModelAccountStore;
use nessa_gateway::conversation::application::{TeamModels, TurnPriceStamp};
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use std::sync::{Arc, Weak};

pub(crate) struct ComposedProfiles {
    pub(crate) team: TeamProfiles,
    pub(crate) accounts: Arc<dyn ModelAccountStore>,
    pub(crate) work: WorkStore,
}

pub(crate) fn compose(
    leader: &super::leader::Leader,
    groups: Weak<dyn GroupAdmin>,
    prices: Arc<dyn TurnPriceStamp>,
    models: Arc<dyn TeamModels>,
) -> Result<ComposedProfiles, RunError> {
    let opened = leader
        .sql(&super::leader::TEAM_PROFILES)
        .ok_or_else(|| RunError::Authentication("set NESSA_DATA_DIR or HOME".into()))?;
    let store = Arc::new(TeamProfileStore::new(opened.store));
    Ok(ComposedProfiles {
        team: TeamProfiles {
            profiles: store.clone(),
            bindings: store.clone(),
            connectors: store.clone(),
            roots: Arc::new(RegistryGroups(groups)),
            accounts: store.clone(),
            prices,
            models,
        },
        accounts: store.clone(),
        work: WorkStore::Open(store),
    })
}

struct RegistryGroups(Weak<dyn GroupAdmin>);

#[async_trait]
impl OrganizationRoot for RegistryGroups {
    async fn groups(
        &self,
        organization: &OrganizationId,
    ) -> Result<OrganizationGroups, TeamStoreError> {
        let registry = self
            .0
            .upgrade()
            .ok_or_else(|| TeamStoreError::Unavailable("registry closed".into()))?;
        let view = registry
            .groups(organization)
            .await
            .map_err(|error| TeamStoreError::Unavailable(format!("{error:?}")))?;
        let root = view
            .groups
            .iter()
            .find(|group| group.parent.is_none())
            .map(|group| group.id.clone())
            .ok_or_else(|| TeamStoreError::Unavailable("organization has no root group".into()))?;
        Ok(OrganizationGroups {
            root,
            live: view.groups.into_iter().map(|group| group.id).collect(),
        })
    }
}
