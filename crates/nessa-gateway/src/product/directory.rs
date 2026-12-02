//! `directory.share`, `directory.revoke` and `directory.grants` (#1458):
//! this computer's owner shares one folder with a paired device or peer
//! gateway. Only the owner's own session does; a paired session is refused.
//! The grant's receiver is the paired binding of the named credential, the
//! same receiver a turn it starts here is initiated by.
use super::{
    read_access::paired_binding,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::DirectoryChange;
use crate::conversation::domain::{DirectoryCapability, DirectoryConstraint};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::CredentialId;
use nessa_protocol::product::generated::{
    DirectoryCapability as Wire, DirectoryGrant, DirectoryGrantsResult, DirectoryRevokeParams,
    DirectoryRevokeResult, DirectoryShareParams, DirectoryShareResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = frame.id.clone();
    match answer(state, session, frame).await {
        Ok(answer) => answer,
        Err(code) => failure(&id, &code),
    }
}

async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> Result<OutgoingMessage, String> {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or("directory_unavailable")?;
    match paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return Err("forbidden".into()),
        Err(code) => return Err(code.into()),
    }
    let change = |request: String| DirectoryChange {
        initiator: session.context().principal_id().as_str().to_owned(),
        surface: session.context().credential_id().as_str().to_owned(),
        request,
    };
    match frame.method.as_str() {
        "directory.share" => {
            let params: DirectoryShareParams = params(frame.params)?;
            let receiver = receiver(state, session, &params.credential_id, Pairing::Active).await?;
            let capabilities = params
                .capabilities
                .iter()
                .map(|capability| match capability {
                    Wire::Read => DirectoryCapability::Read,
                    Wire::Write => DirectoryCapability::Write,
                })
                .collect();
            let revision = service
                .share_folder(
                    &receiver,
                    params.path,
                    capabilities,
                    change(params.request_id),
                )
                .await?;
            Ok(success(
                &frame.id,
                &DirectoryShareResult {
                    revision: wire(revision)?,
                },
            ))
        }
        "directory.revoke" => {
            let params: DirectoryRevokeParams = params(frame.params)?;
            let receiver = receiver(state, session, &params.credential_id, Pairing::Any).await?;
            let revision = service
                .revoke_folder(&receiver, change(params.request_id))
                .await?
                .map(wire)
                .transpose()?;
            Ok(success(&frame.id, &DirectoryRevokeResult { revision }))
        }
        _ => {
            let grants = service
                .folder_grants()
                .await?
                .into_iter()
                .map(|(subject, constraint)| {
                    let revision = wire(constraint.revision())?;
                    let (path, capabilities) = match constraint {
                        DirectoryConstraint::Live {
                            resource, grant, ..
                        } => {
                            let bits = grant.capabilities().bits();
                            let capabilities = [(1, Wire::Read), (2, Wire::Write)]
                                .into_iter()
                                .filter(|(bit, _)| bits & bit != 0)
                                .map(|(_, capability)| capability)
                                .collect();
                            (Some(resource.canonical_path().to_owned()), capabilities)
                        }
                        DirectoryConstraint::Revoked { .. } => (None, Vec::new()),
                    };
                    Ok(DirectoryGrant {
                        receiver_id: subject.id().to_owned(),
                        revision,
                        path,
                        capabilities,
                    })
                })
                .collect::<Result<_, String>>()?;
            Ok(success(&frame.id, &DirectoryGrantsResult { grants }))
        }
    }
}

fn params<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|_| "invalid_request".to_owned())
}

fn wire(revision: i64) -> Result<u64, String> {
    u64::try_from(revision).map_err(|_| "directory_unavailable".to_owned())
}

/// The paired receiver of `credential`, an active device or peer of the
/// caller: refused when it is not one.
/// Whether a credential's pairing must still be active: a folder is shared
/// only with a live pairing, and taken back from one that ended too.
enum Pairing {
    Active,
    Any,
}

async fn receiver(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    credential: &str,
    pairing: Pairing,
) -> Result<String, String> {
    let (receivers, _, _) = state
        .reads
        .passive_read
        .as_ref()
        .ok_or("share_target_not_paired")?;
    let credential = CredentialId::new(credential).map_err(|_| "invalid_request")?;
    match receivers.resolve(&credential).await {
        Ok(Some(binding))
            if (binding.active || matches!(pairing, Pairing::Any))
                && &binding.owner_id == session.context().principal_id()
                && &binding.organization_id == session.context().organization_id() =>
        {
            Ok(binding.receiver_id)
        }
        Ok(_) => Err("share_target_not_paired".into()),
        Err(_) => Err("directory_unavailable".into()),
    }
}
