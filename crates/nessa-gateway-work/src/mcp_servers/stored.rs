use async_trait::async_trait;
use nessa_contract_work::methods::{
    McpServersInspect, McpServersList, McpServersRemove, McpServersSave,
};
use nessa_contract_work::methods::{
    McpServersInspectError, McpServersListError, McpServersRemoveError, McpServersSaveError,
};
use nessa_contract_work::shapes::{
    McpServerInput, McpServerKind, McpServersConfigTooLargeDetails, McpServersInspectParams,
    McpServersInspectResult, McpServersListResult, McpServersRemoveParams, McpServersSaveParams,
    McpServersWriteResult,
};
use nessa_conversation::mcp_servers::application::{Edited, LiveSetOutcome};
use nessa_conversation::mcp_servers::domain::{
    RemoteServerSave, ServerEdit, ServerSave, StdioServer,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use uuid::Uuid;

use super::refusals::refused;
use super::wire::{fits, inspected, listed, sign_in};
use super::{initiator, McpServersArea};

fn written(edited: Edited) -> McpServersWriteResult {
    McpServersWriteResult {
        revision: edited.revision,
        live: edited.live_set == LiveSetOutcome::Replaced,
    }
}

fn save(previous_name: Option<String>, input: McpServerInput) -> Option<ServerEdit> {
    match input {
        McpServerInput {
            kind: McpServerKind::Stdio,
            name,
            enabled,
            command: Some(command),
            args: Some(args),
            env: Some(env),
            url: None,
        } => Some(ServerEdit::Save(ServerSave {
            previous_name,
            server: StdioServer::new(name, command, args),
            env: env
                .into_iter()
                .map(|entry| (entry.name, entry.value))
                .collect(),
            enabled,
        })),
        McpServerInput {
            kind: McpServerKind::Remote,
            name,
            enabled,
            command: None,
            args: None,
            env: None,
            url: Some(url),
        } => Some(ServerEdit::SaveRemote(RemoteServerSave {
            previous_name,
            id: Uuid::new_v4(),
            name,
            url,
            enabled,
        })),
        _ => None,
    }
}

#[async_trait]
impl Handle<McpServersList> for McpServersArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<McpServersListResult, Refused<McpServersListError>> {
        let servers = self.servers(McpServersListError::McpServersNotConfigured)?;
        let mut list = listed(servers.list().await.map_err(refused)?);
        if let Some(sign_ins) = &self.sign_ins {
            for entry in &mut list.servers {
                let id = entry.id.as_deref().and_then(|id| Uuid::parse_str(id).ok());
                if let Some(id) = id {
                    entry.authorization = sign_ins.stands(id).await.map(sign_in);
                }
            }
        }
        if fits(&list) {
            return Ok(list);
        }
        let revision = list.revision;
        Err(Refused::Because(
            McpServersListError::McpServersConfigTooLarge(Some(McpServersConfigTooLargeDetails {
                revision,
            })),
        ))
    }
}

#[async_trait]
impl Handle<McpServersSave> for McpServersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpServersSaveParams,
    ) -> Result<McpServersWriteResult, Refused<McpServersSaveError>> {
        let servers = self.servers(McpServersSaveError::McpServersNotConfigured)?;
        let edit = save(params.previous_name, params.server)
            .ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        servers
            .edit(initiator(caller), params.revision, edit)
            .await
            .map(written)
            .map_err(refused)
    }
}

#[async_trait]
impl Handle<McpServersRemove> for McpServersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpServersRemoveParams,
    ) -> Result<McpServersWriteResult, Refused<McpServersRemoveError>> {
        let servers = self.servers(McpServersRemoveError::McpServersNotConfigured)?;
        let edit = ServerEdit::Remove { name: params.name };
        servers
            .edit(initiator(caller), params.revision, edit)
            .await
            .map(written)
            .map_err(refused)
    }
}

#[async_trait]
impl Handle<McpServersInspect> for McpServersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: McpServersInspectParams,
    ) -> Result<McpServersInspectResult, Refused<McpServersInspectError>> {
        let servers = self.servers(McpServersInspectError::McpServersNotConfigured)?;
        servers
            .inspect(initiator(caller), &params.name)
            .await
            .map(inspected)
            .map_err(refused)
    }
}
