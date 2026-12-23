use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::mcp_servers::application::{
    Edited, Inspection, McpServerInitiator, McpServerSettings, McpServerSettingsError, ServerList,
};
use nessa_conversation::mcp_servers::domain::ServerEdit;
use nessa_mcp_authorization::application::{
    AuthorizationOwner, AuthorizeAnswer, ListedAuthorization, RevokeAnswer,
};
use uuid::Uuid;

use super::{SignIns, StoredServers};

#[async_trait]
impl StoredServers for McpServerSettings {
    async fn list(&self) -> Result<ServerList, McpServerSettingsError> {
        McpServerSettings::list(self).await
    }

    async fn edit(
        &self,
        by: McpServerInitiator,
        revision: String,
        edit: ServerEdit,
    ) -> Result<Edited, McpServerSettingsError> {
        McpServerSettings::edit(self, by, revision, edit).await
    }

    async fn inspect(
        &self,
        by: McpServerInitiator,
        name: &str,
    ) -> Result<Inspection, McpServerSettingsError> {
        McpServerSettings::inspect(self, by, name).await
    }
}

#[async_trait]
impl SignIns for Arc<AuthorizationOwner> {
    async fn begin(&self, server: Uuid, name: &str, url: &str) -> AuthorizeAnswer {
        self.authorize(server, name, url).await
    }

    async fn end(&self, server: Uuid) -> RevokeAnswer {
        self.revoke(server).await
    }

    async fn stands(&self, server: Uuid) -> Option<ListedAuthorization> {
        self.facts(server).await
    }
}
