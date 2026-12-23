use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{ChannelError, TransferredWork};
use crate::conversation::domain::{ChannelId, ProfileId};
use nessa_auth::application::ports::AccessHold;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, Owner, OwnerRef, PrincipalId};
use nessa_contract_people::shapes::{OwnerTransferParams, OwnerTransferResult};
use nessa_conversation::refused_channel;
use nessa_product_values::shapes::{ChannelErrorCode, WorkOwner};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(
            &frame.id,
            ChannelErrorCode::ConversationsNotConfigured.as_str(),
        );
    };
    let whose =
        match service.catalogue_owner(&super::conversation::caller(session, frame.id.clone())) {
            Ok(owner) => owner,
            Err(error) => return refused(&frame.id, error.into()),
        };
    let Some((params, work, caller)) = serde_json::from_value::<OwnerTransferParams>(frame.params)
        .ok()
        .and_then(|params| {
            let work = match (&params.channel_id, &params.conversation_id) {
                (Some(channel), None) => TransferredWork::Channel(
                    ChannelId::new(channel).ok().filter(|id| !id.is_default())?,
                ),
                (None, Some(conversation)) => {
                    TransferredWork::Conversation(ConversationId::new(conversation).ok()?)
                }
                _ => return None,
            };
            let caller = super::conversation::caller(session, params.request_id.clone());
            Some((params, work, caller))
        })
    else {
        return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
    };
    let Some(to) = requested_owner(&whose, &params.to) else {
        return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
    };
    let profile = match params.profile_id.as_deref().map(ProfileId::new) {
        None => None,
        Some(Some(profile)) => Some(profile),
        Some(None) => return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str()),
    };
    let _held = match give_hold(state, session, &to).await {
        Ok(held) => held,
        Err(error) => return refused(&frame.id, error),
    };
    match service
        .transfer_owner(&caller, &work, to, profile.as_ref())
        .await
    {
        Ok(moved) => success(
            &frame.id,
            &OwnerTransferResult {
                from: wire_owner(&moved.from),
                to: wire_owner(&moved.to),
                conversations: u64::try_from(moved.conversations).unwrap_or(u64::MAX),
            },
        ),
        Err(error) => refused(&frame.id, error),
    }
}

fn requested_owner(whose: &Owner, wire: &WorkOwner) -> Option<Owner> {
    let subject = match wire.kind.as_str() {
        "person" => OwnerRef::Person(PrincipalId::new(wire.id.clone()).ok()?),
        "group" => OwnerRef::Group(GroupId::new(wire.id.clone()).ok()?),
        _ => return None,
    };
    Some(Owner::new(whose.organization().clone(), subject))
}

fn wire_owner(owner: &Owner) -> WorkOwner {
    WorkOwner {
        kind: owner.subject().kind().to_owned(),
        id: owner.subject().id().to_owned(),
    }
}

/// The registry's admission, held while work is given to a group: a
/// membership change, disable or group delete waits until the owner is
/// written. Work given to a person needs none.
///
/// # Errors
/// `Unavailable` when the registry cannot be held, or this gateway has none.
async fn give_hold(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    owner: &Owner,
) -> Result<Option<AccessHold>, ChannelError> {
    state
        .group_hold(session.context().credential_id(), owner)
        .await
        .map_err(|_| ChannelError::Unavailable)
}

fn refused(request_id: &str, error: ChannelError) -> OutgoingMessage {
    let code = refused_channel::code(error);
    tracing::info!(code = code.as_str(), "owner transfer refused");
    failure(request_id, code.as_str())
}
