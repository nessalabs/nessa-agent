//! `directory.share`, `directory.revoke` and `directory.grants` (#1458):
//! this computer's owner shares one folder with a paired device or peer
//! gateway. Whether the caller may is the folder policy's to decide, from
//! whether its session is paired and what the named pairing is to it.
//! The grant's receiver is the paired binding of the named credential, the
//! same receiver a turn it starts here is initiated by.
use super::{
    read_access::paired_binding,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{DirectoryChange, DirectoryTarget};
use crate::conversation::domain::{
    DirectoryCapability, DirectoryConstraint, DirectorySubject, DirectorySubjectKind,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::{
    limits::MAX_LISTED_DIRECTORY_GRANTS,
    shapes::{
        DirectoryCapability as Wire, DirectoryGrant, DirectoryGrantsParams, DirectoryGrantsResult,
        DirectoryRevokeParams, DirectoryRevokeResult, DirectoryShareParams, DirectoryShareResult,
    },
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
    let paired = paired_binding(state, session).await?.is_some();
    let change = |request: String| DirectoryChange {
        initiator: session.context().principal_id().as_str().to_owned(),
        surface: session.context().credential_id().as_str().to_owned(),
        request,
    };
    match frame.method.as_str() {
        "directory.share" => {
            let params: DirectoryShareParams = params(frame.params)?;
            let (receiver, target) = receiver(state, session, &params.credential_id).await?;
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
                    paired,
                    target,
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
            let (receiver, target) = receiver(state, session, &params.credential_id).await?;
            let revision = service
                .revoke_folder(&receiver, change(params.request_id), paired, target)
                .await?
                .map(wire)
                .transpose()?;
            Ok(success(&frame.id, &DirectoryRevokeResult { revision }))
        }
        _ => {
            let request: DirectoryGrantsParams = params(frame.params)?;
            if let Some(cursor) = request.after.as_deref() {
                let (kind, id) = cursor.split_once(':').ok_or("invalid_request")?;
                let kind = match kind {
                    "p" => DirectorySubjectKind::Principal,
                    "r" => DirectorySubjectKind::Receiver,
                    _ => return Err("invalid_request".into()),
                };
                DirectorySubject::new(kind, id.to_owned()).map_err(|_| "invalid_request")?;
            }
            let rows = service
                .folder_grants(change(frame.id.to_string()), paired)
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
                    let kind = match subject.kind() {
                        DirectorySubjectKind::Principal => "p",
                        DirectorySubjectKind::Receiver => "r",
                    };
                    let key = format!("{kind}:{}", subject.id());
                    Ok((
                        key,
                        DirectoryGrant {
                            receiver_id: subject.id().to_owned(),
                            revision,
                            path,
                            capabilities,
                        },
                    ))
                })
                .collect::<Result<_, String>>()?;
            let (grants, next) = super::id_page::page(
                &frame.id,
                "grants",
                rows,
                request.after.as_deref(),
                MAX_LISTED_DIRECTORY_GRANTS,
            )?;
            Ok(success(&frame.id, &DirectoryGrantsResult { grants, next }))
        }
    }
}

fn params<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|_| "invalid_request".to_owned())
}

fn wire(revision: i64) -> Result<u64, String> {
    u64::try_from(revision).map_err(|_| "directory_unavailable".to_owned())
}

/// The paired receiver of `credential`, and what its binding is to the
/// caller: whether it is theirs and still active. The folder policy decides
/// on those; a credential with no binding names no receiver.
async fn receiver(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    credential: &str,
) -> Result<(String, DirectoryTarget), String> {
    let (receivers, _, _) = state
        .reads
        .passive_read
        .as_ref()
        .ok_or("share_target_not_paired")?;
    let credential = CredentialId::new(credential).map_err(|_| "invalid_request")?;
    match receivers.resolve(&credential).await {
        Ok(Some(binding)) => {
            let target = DirectoryTarget {
                owned: &binding.owner_id == session.context().principal_id()
                    && &binding.organization_id == session.context().organization_id(),
                active: binding.active,
            };
            Ok((binding.receiver_id, target))
        }
        Ok(None) => Err("share_target_not_paired".into()),
        Err(_) => Err("directory_unavailable".into()),
    }
}
