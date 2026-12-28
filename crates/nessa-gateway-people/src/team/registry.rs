use async_trait::async_trait;
use nessa_auth::domain::GroupId;
use nessa_conversation::application::agent_profiles::ProfileChange;
use nessa_conversation::application::{
    ConversationProfiles, ConversationService, ListedConnector, ListedProfile, ProfileTarget,
    RegistryApplied, RegistryCaller, TeamModel, TeamRegistryError,
};
use nessa_deployment_core::Revision;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorChange, ConnectorId, TeamConnector, GITHUB_APP_KIND,
};
use nessa_types::agents::AgentId;

#[async_trait]
pub trait TeamRegistry: Send + Sync {
    async fn profiles(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedProfile>), TeamRegistryError>;

    async fn profiles_for(
        &self,
        who: RegistryCaller<'_>,
        target: ProfileTarget<'_>,
    ) -> Result<ConversationProfiles, TeamRegistryError>;

    async fn models(
        &self,
        who: RegistryCaller<'_>,
        owner: &GroupId,
        agent: Option<AgentId>,
    ) -> Result<Option<Vec<TeamModel>>, TeamRegistryError>;

    async fn change_profile(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ProfileChange,
        creates: bool,
        allowed_now: Result<(), TeamRegistryError>,
    ) -> Result<RegistryApplied, TeamRegistryError>;

    async fn connectors(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedConnector>), TeamRegistryError>;

    async fn change_connector(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<RegistryApplied, TeamRegistryError>;

    async fn connector_made(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
    ) -> Result<Option<TeamConnector>, TeamRegistryError>;

    async fn may_connect_github(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
        owner: &GroupId,
    ) -> Result<(), TeamRegistryError>;

    async fn connector_to_manage(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        id: &ConnectorId,
    ) -> Result<TeamConnector, TeamRegistryError>;

    async fn may_manage_github_app(&self, who: RegistryCaller<'_>)
        -> Result<(), TeamRegistryError>;
}

#[async_trait]
impl TeamRegistry for ConversationService {
    async fn profiles(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedProfile>), TeamRegistryError> {
        self.list_profiles(who, owner).await
    }

    async fn profiles_for(
        &self,
        who: RegistryCaller<'_>,
        target: ProfileTarget<'_>,
    ) -> Result<ConversationProfiles, TeamRegistryError> {
        ConversationService::profiles_for(self, who, target).await
    }

    async fn models(
        &self,
        who: RegistryCaller<'_>,
        owner: &GroupId,
        agent: Option<AgentId>,
    ) -> Result<Option<Vec<TeamModel>>, TeamRegistryError> {
        self.team_models(who, owner, agent).await
    }

    async fn change_profile(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ProfileChange,
        creates: bool,
        allowed_now: Result<(), TeamRegistryError>,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        ConversationService::change_profile(
            self,
            who,
            expected,
            request,
            change,
            creates,
            allowed_now,
        )
        .await
    }

    async fn connectors(
        &self,
        who: RegistryCaller<'_>,
        owner: Option<&GroupId>,
    ) -> Result<(Revision, Vec<ListedConnector>), TeamRegistryError> {
        self.list_connectors(who, owner).await
    }

    async fn change_connector(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<RegistryApplied, TeamRegistryError> {
        ConversationService::change_connector(self, who, expected, request, change).await
    }

    async fn connector_made(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
    ) -> Result<Option<TeamConnector>, TeamRegistryError> {
        ConversationService::connector_made(self, who, id).await
    }

    async fn may_connect_github(
        &self,
        who: RegistryCaller<'_>,
        id: &ConnectorId,
        owner: &GroupId,
    ) -> Result<(), TeamRegistryError> {
        self.may_create_connector(who, id, owner, GITHUB_APP_KIND)
            .await
    }

    async fn connector_to_manage(
        &self,
        who: RegistryCaller<'_>,
        expected: Revision,
        id: &ConnectorId,
    ) -> Result<TeamConnector, TeamRegistryError> {
        ConversationService::connector_to_manage(self, who, expected, id).await
    }

    async fn may_manage_github_app(
        &self,
        who: RegistryCaller<'_>,
    ) -> Result<(), TeamRegistryError> {
        ConversationService::may_manage_github_app(self, who).await
    }
}
