//! `owner.choices` and `owner.people`: who the caller may give work to, and
//! who reaches work an owner owns.
//!
//! ```text
//! owner.choices ──▶ admitted as conversation.write ──▶ GroupAdmin::owners(caller)
//!   ──▶ { revision, owners: the caller, then each group they reach, deepest first }
//! owner.people ──▶ admitted as conversation.write ──▶ GroupAdmin::owners(caller)
//!   ──▶ the owner one of those? ── no ──▶ forbidden
//!                                └ yes ──▶ { people, the caller first, complete }
//! ```
//!
//! Both read the registry's closure, the same read the access policy makes
//! when `channel.create` or `owner.transfer` gives work to a group, so a
//! surface offers what the gateway admits and never decides it itself.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::group_admin::{OwnerReach, ReachedGroup, ReachingPerson};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    ChannelErrorCode, OwnerChoice, OwnerChoicesResult, OwnerPeopleParams, OwnerPeopleResult,
    OwnerPerson, ProductMethod, WorkOwner,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde_json::json;

/// The most people one `owner.people` answer lists.
const MAX_PEOPLE: usize = 128;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(groups) = state.accounts.groups.as_ref() else {
        return failure(&frame.id, ChannelErrorCode::TemporarilyUnavailable.as_str());
    };
    let context = session.context();
    let you = context.principal_id();
    let wanted = if method == ProductMethod::OwnerChoices {
        if !(frame.params.is_null() || frame.params == json!({})) {
            return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
        }
        None
    } else {
        match serde_json::from_value::<OwnerPeopleParams>(frame.params) {
            Ok(params) => Some(params.owner),
            Err(_) => return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str()),
        }
    };
    let reach = match groups.owners(context.organization_id(), you).await {
        Ok(reach) => reach,
        Err(AccessError::Denied | AccessError::InactiveMembership) => {
            return failure(&frame.id, ChannelErrorCode::Forbidden.as_str())
        }
        Err(_) => return failure(&frame.id, ChannelErrorCode::TemporarilyUnavailable.as_str()),
    };
    let yours = WorkOwner {
        kind: "person".to_owned(),
        id: you.as_str().to_owned(),
    };
    let Some(owner) = wanted else {
        return success(&frame.id, &choices(yours, reach));
    };
    let people = if owner.kind == yours.kind && owner.id == yours.id {
        vec![OwnerPerson {
            principal_id: yours.id,
            you: true,
        }]
    } else {
        match reach
            .groups
            .into_iter()
            .find(|group| owner.kind == "group" && group.id.as_str() == owner.id)
        {
            Some(group) => listed(group.people),
            None => return failure(&frame.id, ChannelErrorCode::Forbidden.as_str()),
        }
    };
    let complete = people.len() <= MAX_PEOPLE;
    success(
        &frame.id,
        &OwnerPeopleResult {
            people: people.into_iter().take(MAX_PEOPLE).collect(),
            complete,
        },
    )
}

/// The caller, then each group they reach, deepest first, then by name.
fn choices(yours: WorkOwner, reach: OwnerReach) -> OwnerChoicesResult {
    let mut groups: Vec<ReachedGroup> = reach.groups;
    groups.sort_by(|a, b| {
        b.depth
            .cmp(&a.depth)
            .then_with(|| a.name.as_str().cmp(b.name.as_str()))
    });
    let mut owners = vec![OwnerChoice {
        owner: yours,
        name: None,
        people: 1,
    }];
    owners.extend(groups.into_iter().map(|group| OwnerChoice {
        people: u64::try_from(group.people.len()).unwrap_or(u64::MAX),
        name: Some(group.name.as_str().to_owned()),
        owner: WorkOwner {
            kind: "group".to_owned(),
            id: group.id.as_str().to_owned(),
        },
    }));
    OwnerChoicesResult {
        revision: reach.revision,
        owners,
    }
}

/// The people who reach a group, the caller first.
fn listed(mut people: Vec<ReachingPerson>) -> Vec<OwnerPerson> {
    people.sort_by_key(|person| !person.you);
    people
        .into_iter()
        .map(|person| OwnerPerson {
            principal_id: person.principal.as_str().to_owned(),
            you: person.you,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/product/owners.rs"]
mod tests;
