mod authorization;
mod refusals;
mod service;
mod stored;
mod wire;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_conversation::mcp_servers::application::{
    Edited, Inspection, McpServerInitiator, McpServerSettingsError, ServerList,
};
use nessa_conversation::mcp_servers::domain::ServerEdit;
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_mcp_authorization::application::{AuthorizeAnswer, ListedAuthorization, RevokeAnswer};
use nessa_protocol::product::methods::{
    McpServersAuthorize, McpServersInspect, McpServersList, McpServersRemove, McpServersRevoke,
    McpServersSave,
};
use uuid::Uuid;

pub use wire::list_fits;

#[async_trait]
pub trait StoredServers: Send + Sync {
    async fn list(&self) -> Result<ServerList, McpServerSettingsError>;

    async fn edit(
        &self,
        by: McpServerInitiator,
        revision: String,
        edit: ServerEdit,
    ) -> Result<Edited, McpServerSettingsError>;

    async fn inspect(
        &self,
        by: McpServerInitiator,
        name: &str,
    ) -> Result<Inspection, McpServerSettingsError>;
}

#[async_trait]
pub trait SignIns: Send + Sync {
    async fn begin(&self, server: Uuid, name: &str, url: &str) -> AuthorizeAnswer;

    async fn end(&self, server: Uuid) -> RevokeAnswer;

    async fn stands(&self, server: Uuid) -> Option<ListedAuthorization>;
}

pub struct McpServersArea {
    pub servers: Option<Arc<dyn StoredServers>>,
    pub sign_ins: Option<Arc<dyn SignIns>>,
}

impl McpServersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<McpServersList, _>(&area)
            .on::<McpServersSave, _>(&area)
            .on::<McpServersRemove, _>(&area)
            .on::<McpServersInspect, _>(&area)
            .on::<McpServersAuthorize, _>(&area)
            .on::<McpServersRevoke, _>(&area)
    }

    fn servers<E>(&self, none: E) -> Result<&dyn StoredServers, Refused<E>> {
        self.servers.as_deref().ok_or(Refused::Because(none))
    }
}

fn initiator(caller: &Caller) -> McpServerInitiator {
    McpServerInitiator {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}
