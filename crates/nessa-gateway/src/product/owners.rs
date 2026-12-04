//! `owner.choices` and `owner.people`: who the caller may give work to, and
//! who reaches work an owner owns.
//!
//! ```text
//! owner.choices ──▶ admitted as conversation.write ──▶ GroupAdmin::owners(caller)
//!   ──▶ { revision, owners: the caller, then each group they reach, deepest first }
//! owner.people ──▶ admitted as conversation.write ──▶ Cedar `owner.list` on
//!   the owner's catalogue ── deny ──▶ forbidden
//!   └ allow ──▶ GroupAdmin::owners(caller) ──▶ { people, the caller first, complete }
//! ```
//!
//! Whether the caller may see who reaches an owner is Cedar's `owner.list`,
//! the rule that lets them list that owner's work; the registry's closure is
//! only where the people are read from. `owner.choices` reads the same
//! closure the access policy reads when `channel.create` or `owner.transfer`
//! gives work to a group, so a surface offers what the gateway admits and
//! never decides it itself.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    RequestShape,
};
use nessa_auth::application::group_admin::{OwnerReach, ReachedGroup, ReachingPerson};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{AppNamespace, Owner, OwnerRef};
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
        let Some(owner) = serde_json::from_value::<OwnerPeopleParams>(frame.params)
            .ok()
            .and_then(|params| OwnerRef::parse(&params.owner.kind, &params.owner.id))
        else {
            return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
        };
        if let Err(code) = admit_people(state, session, &owner) {
            return failure(&frame.id, code.as_str());
        }
        Some(owner)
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
    let people = match &owner {
        OwnerRef::Person(person) if person == you => vec![OwnerPerson {
            principal_id: yours.id,
            display_name: reach
                .groups
                .iter()
                .flat_map(|group| &group.people)
                .find(|person| person.you)
                .and_then(|person| person.name.as_ref())
                .map(|name| name.as_str().to_owned()),
            you: true,
        }],
        OwnerRef::Person(_) => return failure(&frame.id, ChannelErrorCode::Forbidden.as_str()),
        OwnerRef::Group(id) => match reach.groups.into_iter().find(|group| &group.id == id) {
            Some(group) => listed(group.people),
            None => return failure(&frame.id, ChannelErrorCode::Forbidden.as_str()),
        },
    };
    let (people, complete) = within_frame(people, MAX_PEOPLE, FRAME_ROOM);
    success(&frame.id, &OwnerPeopleResult { people, complete })
}

pub(super) const FRAME_ROOM: usize = nessa_protocol::protocol::MAX_PAYLOAD_BYTES as usize - 1024;

pub(super) fn within_frame<T: serde::Serialize>(
    listed: Vec<T>,
    most: usize,
    room: usize,
) -> (Vec<T>, bool) {
    let total = listed.len();
    let mut used = 0;
    let kept: Vec<T> = listed
        .into_iter()
        .take(most)
        .take_while(|each| {
            used += serde_json::to_vec(each).map_or(usize::MAX, |bytes| bytes.len() + 1);
            used <= room
        })
        .collect();
    let complete = kept.len() == total;
    (kept, complete)
}

/// Whether Cedar's `owner.list` lets the caller list `owner`'s work, the
/// same rule that decides whether they see it: only then may they see who
/// else reaches it.
fn admit_people(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    owner: &OwnerRef,
) -> Result<(), ChannelErrorCode> {
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or(ChannelErrorCode::TemporarilyUnavailable)?;
    let context = session.context();
    let owner = Owner::new(context.organization_id().clone(), owner.clone());
    let ask = AccessAsk {
        subject: AccessSubject::Person {
            organization: context.organization_id(),
            principal: context.principal_id(),
            app_namespace: context.app_namespace(),
        },
        action: AccessAction::List,
        resource: AccessResource::Catalogue {
            owner: &owner,
            app_namespace: &AppNamespace::DEFAULT,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    };
    match policy.evaluate(&ask) {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => {
            Err(ChannelErrorCode::TemporarilyUnavailable)
        }
        AccessDecision::Deny(_) => Err(ChannelErrorCode::Forbidden),
    }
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
            display_name: person.name.map(|name| name.as_str().to_owned()),
            you: person.you,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/product/owners.rs"]
mod tests;
