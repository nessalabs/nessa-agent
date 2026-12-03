//! `share.*`: a person shares their chat or project with another person or a
//! team of their organization, and reads what is shared with them.
//!
//! ```text
//! share.grant, share.revoke ──▶ subject is an active person or a live team
//!   (a team checked under the registry hold) ──▶ ConversationService::share_change
//!   ──▶ Cedar share.grant / share.manage on the resource ──▶ one store write
//! share.list ──▶ Cedar share.manage ──▶ the resource's shares
//! share.received ──▶ the shares naming the caller or a team they are in
//! ```
//!
//! A paired device acts for its owner's surface only and is refused: a share
//! is a person's decision, made from their own app.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{
    ConversationError, ReceivedCursor, ResourceShare, ResourceShareTransition, ShareAsk,
    MAX_RECEIVED_PAGE,
};
use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupStatus, Owner, OwnerRef};
use nessa_protocol::product::generated::{
    ShareAccessLevel, ShareChangeResult, ShareErrorCode, ShareGrantParams, ShareListParams,
    ShareListResult, ShareReceivedCursor, ShareReceivedParams, ShareReceivedResult,
    ShareRevokeParams, ShareSubjectRef, ShareView, SharedResourceRef, WorkOwner,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return failure(&frame.id, "forbidden"),
        Err(code) => return failure(&frame.id, code),
    }
    let answer = match frame.method.as_str() {
        "share.grant" => grant(state, session, &frame).await,
        "share.revoke" => revoke(state, session, &frame).await,
        "share.list" => list(state, session, &frame).await,
        "share.received" => received(state, session, &frame).await,
        _ => Err(ShareErrorCode::InvalidRequest),
    };
    match answer {
        Ok(message) => message,
        Err(code) => {
            tracing::info!(code = code.as_str(), "share command refused");
            failure(&frame.id, code.as_str())
        }
    }
}

type Answer = Result<OutgoingMessage, ShareErrorCode>;

async fn grant(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: ShareGrantParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let ask = ShareAsk {
        kind,
        id,
        subject: subject(&params.subject)?,
        transition: ResourceShareTransition::Grant {
            role: role(params.access),
            ends_at_ms: params.ends_at_ms,
        },
        expected_revision: params.expected_revision,
    };
    change(state, session, frame, params.request_id, ask).await
}

async fn revoke(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: ShareRevokeParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let ask = ShareAsk {
        kind,
        id,
        subject: subject(&params.subject)?,
        transition: ResourceShareTransition::Revoke,
        expected_revision: params.expected_revision,
    };
    change(state, session, frame, params.request_id, ask).await
}

async fn change(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
    request_id: String,
    ask: ShareAsk,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let caller = super::conversation::caller(session, request_id.clone());
    let granting = matches!(ask.transition, ResourceShareTransition::Grant { .. });
    let _hold = match &ask.subject {
        OwnerRef::Person(principal) => {
            if granting
                && !service
                    .share_subject_active(&caller.organization_id, principal)
                    .map_err(code)?
            {
                return Err(ShareErrorCode::ShareSubjectNotFound);
            }
            None
        }
        OwnerRef::Group(group) => {
            let owner = Owner::new(caller.organization_id.clone(), ask.subject.clone());
            let hold = state
                .group_hold(session.context().credential_id(), &owner)
                .await
                .map_err(|_| ShareErrorCode::ShareStoreUnavailable)?;
            if granting {
                let groups = state
                    .accounts
                    .groups
                    .as_ref()
                    .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
                let view = groups
                    .groups(&caller.organization_id)
                    .await
                    .map_err(|_| ShareErrorCode::ShareStoreUnavailable)?;
                if !view
                    .groups
                    .iter()
                    .any(|live| &live.id == group && live.status == GroupStatus::Active)
                {
                    return Err(ShareErrorCode::ShareSubjectNotFound);
                }
            }
            hold
        }
    };
    let receipt = service
        .share_change(&caller, ask, state.clock.unix_milliseconds())
        .await
        .map_err(code)?;
    Ok(success(
        &frame.id,
        &ShareChangeResult {
            request_id,
            applied: receipt.applied,
            revision: receipt.revision,
        },
    ))
}

async fn list(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let params: ShareListParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let shares = service.shares_on(&caller, kind, id).await.map_err(code)?;
    Ok(success(
        &frame.id,
        &ShareListResult {
            shares: views(service, &shares).await?,
        },
    ))
}

async fn received(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let params: ShareReceivedParams = if frame.params.is_null() {
        ShareReceivedParams { cursor: None }
    } else {
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?
    };
    let after = params
        .cursor
        .as_ref()
        .map(|cursor| {
            let (kind, id) = resource(&cursor.resource)?;
            Ok(ReceivedCursor {
                kind,
                id,
                subject: subject(&cursor.subject)?,
            })
        })
        .transpose()?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let shares = service
        .shares_received(&caller, after)
        .await
        .map_err(code)?;
    let next = (shares.len() == MAX_RECEIVED_PAGE)
        .then(|| shares.last())
        .flatten()
        .map(|last| ShareReceivedCursor {
            resource: resource_ref(last.target.kind, &last.target.id),
            subject: subject_ref(&last.subject),
        });
    Ok(success(
        &frame.id,
        &ShareReceivedResult {
            shares: views(service, &shares).await?,
            next,
        },
    ))
}

fn resource(reference: &SharedResourceRef) -> Result<(SharedKind, String), ShareErrorCode> {
    let kind = SharedKind::parse(&reference.kind).ok_or(ShareErrorCode::InvalidRequest)?;
    if reference.id.is_empty() {
        return Err(ShareErrorCode::InvalidRequest);
    }
    Ok((kind, reference.id.clone()))
}

fn subject(reference: &ShareSubjectRef) -> Result<OwnerRef, ShareErrorCode> {
    OwnerRef::parse(&reference.kind, &reference.id).ok_or(ShareErrorCode::InvalidRequest)
}

fn role(access: ShareAccessLevel) -> ShareRole {
    match access {
        ShareAccessLevel::Read => ShareRole::Read,
        ShareAccessLevel::Comment => ShareRole::Comment,
        ShareAccessLevel::Use => ShareRole::Use,
    }
}

fn access(role: ShareRole) -> ShareAccessLevel {
    match role {
        ShareRole::Read => ShareAccessLevel::Read,
        ShareRole::Comment => ShareAccessLevel::Comment,
        ShareRole::Use => ShareAccessLevel::Use,
    }
}

fn resource_ref(kind: SharedKind, id: &str) -> SharedResourceRef {
    SharedResourceRef {
        kind: kind.as_str().to_owned(),
        id: id.to_owned(),
    }
}

fn subject_ref(subject: &OwnerRef) -> ShareSubjectRef {
    ShareSubjectRef {
        kind: subject.kind().to_owned(),
        id: subject.id().to_owned(),
    }
}

async fn views(
    service: &crate::conversation::application::ConversationService,
    shares: &[ResourceShare],
) -> Result<Vec<ShareView>, ShareErrorCode> {
    let mut views = Vec::with_capacity(shares.len());
    for share in shares {
        let owner = service.shared_owner(&share.target).await.map_err(code)?;
        views.push(view(share, owner.as_ref()));
    }
    Ok(views)
}

fn view(share: &ResourceShare, owner: Option<&Owner>) -> ShareView {
    ShareView {
        resource: resource_ref(share.target.kind, &share.target.id),
        owner: owner.map(|owner| WorkOwner {
            kind: owner.subject().kind().to_owned(),
            id: owner.subject().id().to_owned(),
        }),
        subject: subject_ref(&share.subject),
        access: access(share.role),
        ends_at_ms: share.ends_at_ms,
        shared_by: share.shared_by.as_str().to_owned(),
        shared_at_ms: share.shared_at_ms,
        revision: share.revision,
    }
}

fn code(error: ConversationError) -> ShareErrorCode {
    match error {
        ConversationError::InvalidInput => ShareErrorCode::InvalidRequest,
        ConversationError::NotFound
        | ConversationError::Deleted
        | ConversationError::ChannelNotFound => ShareErrorCode::ShareNotFound,
        ConversationError::ShareGrantChanged => ShareErrorCode::ShareChanged,
        ConversationError::Capacity => ShareErrorCode::ShareCapacity,
        _ => ShareErrorCode::ShareStoreUnavailable,
    }
}
