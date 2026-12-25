use async_trait::async_trait;
use nessa_contract_work::methods::{McpServersAuthorize, McpServersRevoke};
use nessa_contract_work::methods::{McpServersAuthorizeError, McpServersRevokeError};
use nessa_contract_work::shapes::{
    McpServersAuditUnavailableDetails, McpServersAuthorizeParams, McpServersAuthorizeResult,
    McpServersRevokeParams, McpServersRevokeResult,
};
use nessa_conversation::mcp_servers::application::McpServerSettingsError;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_mcp_authorization::application::AuthorizeAnswer;
use nessa_product_values::SharedRefusal;
use uuid::Uuid;

use super::refusals::{moved, refused};
use super::wire::observed;
use super::{McpServersArea, StoredServers};

struct Remote {
    id: Uuid,
    name: String,
    url: String,
}

enum NoRemote {
    Malformed,
    Unread(McpServerSettingsError),
    Moved(String),
    Unknown,
}

async fn remote(servers: &dyn StoredServers, revision: &str, id: &str) -> Result<Remote, NoRemote> {
    let parsed = Uuid::parse_str(id).map_err(|_| NoRemote::Malformed)?;
    let list = servers.list().await.map_err(NoRemote::Unread)?;
    if list.revision != revision {
        return Err(NoRemote::Moved(list.revision));
    }
    list.servers
        .into_iter()
        .find(|server| server.remote_id.as_deref() == Some(id))
        .and_then(|server| {
            Some(Remote {
                id: parsed,
                name: server.server.name().to_owned(),
                url: server.url?,
            })
        })
        .ok_or(NoRemote::Unknown)
}

macro_rules! no_remote {
    ($($error:ident)*) => {$(
        impl From<NoRemote> for Refused<$error> {
            fn from(why: NoRemote) -> Self {
                match why {
                    NoRemote::Malformed => Self::Shared(SharedRefusal::InvalidRequest),
                    NoRemote::Unread(error) => refused(error),
                    NoRemote::Moved(revision) => {
                        Self::Because($error::McpConfigMoved(moved(revision)))
                    }
                    NoRemote::Unknown => Self::Because($error::McpServerNotFound),
                }
            }
        }
    )*};
}

no_remote! { McpServersAuthorizeError McpServersRevokeError }

fn began(
    answer: AuthorizeAnswer,
) -> Result<McpServersAuthorizeResult, Refused<McpServersAuthorizeError>> {
    use McpServersAuthorizeError as Because;
    let status = |status: &str| McpServersAuthorizeResult {
        status: status.to_owned(),
        attempt_id: None,
        consent_url: None,
        deadline_ms: None,
        generation: None,
    };
    let because = match answer {
        AuthorizeAnswer::NotRequired => return Ok(status("not_required")),
        AuthorizeAnswer::PendingConsent {
            attempt_id,
            consent_url,
            deadline_ms,
        } => {
            return Ok(McpServersAuthorizeResult {
                attempt_id: Some(attempt_id),
                consent_url: Some(consent_url),
                deadline_ms: Some(deadline_ms),
                ..status("pending_consent")
            })
        }
        AuthorizeAnswer::Ready { generation } => {
            return Ok(McpServersAuthorizeResult {
                generation: Some(generation),
                ..status("ready")
            })
        }
        AuthorizeAnswer::StoreUnavailable => {
            return Err(Refused::Shared(SharedRefusal::Unavailable))
        }
        AuthorizeAnswer::AuthorizationIncomplete => Because::McpServerAuthorizationIncomplete,
        AuthorizeAnswer::RegistrationUnsupported => Because::McpServerRegistrationUnsupported,
        AuthorizeAnswer::DiscoveryFailed => Because::McpServerDiscoveryFailed,
        AuthorizeAnswer::AuditUnavailable => {
            Because::AuditUnavailable(McpServersAuditUnavailableDetails {
                applied: false,
                code: None,
            })
        }
        AuthorizeAnswer::Busy => return Err(Refused::UnknownShared(SharedRefusal::Busy)),
    };
    Err(Refused::Unknown(because))
}

#[async_trait]
impl Handle<McpServersAuthorize> for McpServersArea {
    async fn handle(
        &self,
        _: &Caller,
        params: McpServersAuthorizeParams,
    ) -> Result<McpServersAuthorizeResult, Refused<McpServersAuthorizeError>> {
        let servers = self.servers()?;
        let sign_ins = self
            .sign_ins
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let Remote { id, name, url } =
            remote(servers, &params.if_revision, &params.mcp_server_id).await?;
        began(sign_ins.begin(id, &name, &url).await)
    }
}

#[async_trait]
impl Handle<McpServersRevoke> for McpServersArea {
    async fn handle(
        &self,
        _: &Caller,
        params: McpServersRevokeParams,
    ) -> Result<McpServersRevokeResult, Refused<McpServersRevokeError>> {
        let servers = self.servers()?;
        let sign_ins = self
            .sign_ins
            .as_ref()
            .ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let Remote { id, .. } = remote(servers, &params.if_revision, &params.mcp_server_id).await?;
        let ended = sign_ins.end(id).await;
        Ok(McpServersRevokeResult {
            settled: ended.settled,
            local_drained: ended.local_drained,
            secret_deleted: ended.secret_deleted,
            remote_observation: ended.remote.map(observed),
            evidence_acknowledged: ended.evidence_acknowledged,
        })
    }
}
