//! `remote.{list,add,remove,credential}`: the gateways on other machines this
//! gateway keeps in its vault (crate::remote_gateways). The socket has
//! already asked Cedar for the method's grant.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::host_client::domain::GatewayId;
use crate::remote_gateways::application::RemoteCaller;
use crate::remote_gateways::domain::{NewRemote, RemoteGateway as Entry};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    RemoteAddParams, RemoteCredentialResult, RemoteGateway, RemoteIdParams, RemoteListResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_ssh_forward::domain::SshAlias;

fn wire(entry: Entry) -> RemoteGateway {
    RemoteGateway {
        id: entry.id,
        ssh_alias: entry.ssh_alias,
        gateway_id: entry.gateway_id,
        build_version: entry.build_version,
        local_port: u64::from(entry.local_port),
        added_at: entry.added_at,
    }
}

fn caller(session: &AuthenticatedSession) -> RemoteCaller {
    let context = session.context();
    RemoteCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    }
}

fn new_remote(params: RemoteAddParams) -> Option<NewRemote> {
    let fits = SshAlias::parse(&params.ssh_alias).is_ok()
        && GatewayId::parse(&params.gateway_id).is_some()
        && (1..=128).contains(&params.build_version.len())
        && !params.build_version.chars().any(char::is_control)
        && (1..=16384).contains(&params.credential.len())
        && !params.credential.chars().any(char::is_control);
    fits.then_some(NewRemote {
        ssh_alias: params.ssh_alias,
        gateway_id: params.gateway_id,
        build_version: params.build_version,
        credential: params.credential,
    })
}

pub(super) fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(remotes) = state.machines.remote_gateways.as_ref() else {
        return failure(&frame.id, "remote_not_configured");
    };
    let id = frame.id;
    let id_params = |params| serde_json::from_value::<RemoteIdParams>(params).ok();
    match frame.method.as_str() {
        "remote.list" => {
            if !(frame.params.is_null() || frame.params == serde_json::json!({})) {
                return failure(&id, "invalid_request");
            }
            match remotes.list() {
                Ok(entries) => success(
                    &id,
                    &RemoteListResult {
                        items: entries.into_iter().map(wire).collect(),
                    },
                ),
                Err(error) => failure(&id, error.code()),
            }
        }
        "remote.add" => {
            let Some(remote) = serde_json::from_value::<RemoteAddParams>(frame.params)
                .ok()
                .and_then(new_remote)
            else {
                return failure(&id, "invalid_request");
            };
            match remotes.add(remote, caller(session)) {
                Ok(entry) => success(&id, &wire(entry)),
                Err(error) => failure(&id, error.code()),
            }
        }
        "remote.remove" => {
            let Some(params) = id_params(frame.params) else {
                return failure(&id, "invalid_request");
            };
            match remotes.remove(&params.id, caller(session)) {
                Ok(entry) => success(&id, &wire(entry)),
                Err(error) => failure(&id, error.code()),
            }
        }
        "remote.credential" => {
            let Some(params) = id_params(frame.params) else {
                return failure(&id, "invalid_request");
            };
            match remotes.credential(&params.id) {
                Ok(credential) => success(
                    &id,
                    &RemoteCredentialResult {
                        id: params.id,
                        credential,
                    },
                ),
                Err(error) => failure(&id, error.code()),
            }
        }
        _ => failure(&id, "unknown_method"),
    }
}
