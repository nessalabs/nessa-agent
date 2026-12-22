//! `group.*`: an organization admin lists and changes the organization's
//! groups.
//!
//! ```text
//! group.list, group.members ──▶ admitted as group.manage ──▶ GroupAdmin::groups
//!   ──▶ { revision, groups } or { revision, groupId, members }
//! group.create … group.removeMember ──▶ admitted as group.manage
//!   ──▶ GroupAdmin::change(revision) ──▶ { revision, groupId }
//! ```
//!
//! Cedar has answered who may call these before dispatch: an organization
//! admin may change any membership, their own included. Whether a
//! change keeps the groups valid and whether its revision is still current
//! are the registry's rules: they are not repeated here.
use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use nessa_auth::application::group_admin::{GroupAdminError, GroupChangeRequest, GroupsView};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupChange, GroupId, GroupName, GroupRefusal, MembershipId};
use nessa_protocol::product::generated::{
    GroupChangeResult, GroupCreateParams, GroupDeleteParams, GroupListResult, GroupMemberParams,
    GroupMemberView, GroupMembersParams, GroupMembersResult, GroupMoveParams, GroupRenameParams,
    GroupView, ProductMethod,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;
use serde_json::json;
use uuid::Uuid;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let (Some(groups), Some(resources)) = (
        state.accounts.groups.as_ref(),
        state.accounts.group_resources.as_ref(),
    ) else {
        return failure(&frame.id, "group_store_unavailable");
    };
    let organization = session.context().organization_id().clone();
    if method == ProductMethod::GroupList {
        if !(frame.params.is_null() || frame.params == json!({})) {
            return failure(&frame.id, "invalid_request");
        }
        return match groups.groups(&organization).await {
            Ok(view) => success(&frame.id, &list(view)),
            Err(error) => refusal(&frame.id, error),
        };
    }
    if method == ProductMethod::GroupMembers {
        let Some(group) = serde_json::from_value::<GroupMembersParams>(frame.params)
            .ok()
            .and_then(|params| GroupId::new(params.group_id).ok())
        else {
            return failure(&frame.id, "invalid_request");
        };
        return match groups.groups(&organization).await {
            Ok(view) => match members(view, group) {
                Some(mut result) => {
                    if let Some(people) = state.accounts.people.as_ref() {
                        let principals: Vec<nessa_auth::domain::PrincipalId> = result
                            .members
                            .iter()
                            .filter_map(|member| {
                                nessa_auth::domain::PrincipalId::new(member.principal_id.clone())
                                    .ok()
                            })
                            .collect();
                        if !principals.is_empty() {
                            if let Ok((names, name_revision)) =
                                people.names_with_revision(&organization, &principals).await
                            {
                                if let Some(rev) = name_revision {
                                    result.revision = rev;
                                }
                                for member in &mut result.members {
                                    if let Ok(id) = nessa_auth::domain::PrincipalId::new(
                                        member.principal_id.clone(),
                                    ) {
                                        if let Some(name) = names.get(&id) {
                                            member.display_name = Some(name.as_str().to_owned());
                                        }
                                    }
                                }
                            }
                        }
                    }
                    success(&frame.id, &result)
                }
                None => failure(&frame.id, "group_not_found"),
            },
            Err(error) => refusal(&frame.id, error),
        };
    }
    let Some((revision, change)) = change(method, frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let group_id = change.group().as_str().to_owned();
    let request = GroupChangeRequest {
        organization,
        initiator: session.context().principal_id().clone(),
        base_revision: revision,
        change,
        at: state.clock.unix_seconds(),
    };
    match groups.change(request, resources).await {
        Ok(outcome) => {
            if let Some(docs) = &state.live_docs {
                docs.ask_access_again();
            }
            success(
                &frame.id,
                &GroupChangeResult {
                    revision: outcome.revision,
                    group_id,
                },
            )
        }
        Err(error) => refusal(&frame.id, error),
    }
}

/// The change a mutating method asks for, and the revision it names, or
/// `None` when the frame is not one the method takes.
fn change(method: ProductMethod, params: serde_json::Value) -> Option<(u64, GroupChange)> {
    fn read<T: DeserializeOwned>(params: serde_json::Value) -> Option<T> {
        serde_json::from_value(params).ok()
    }
    let group = |id: String| GroupId::new(id).ok();
    let name = |name: String| GroupName::new(name).ok();
    let member = |params: GroupMemberParams| {
        Some((
            params.revision,
            group(params.group_id)?,
            MembershipId::new(params.membership_id).ok()?,
        ))
    };
    Some(match method {
        ProductMethod::GroupCreate => {
            let params: GroupCreateParams = read(params)?;
            let id = GroupId::new(format!("group-{}", Uuid::new_v4().simple())).ok()?;
            (
                params.revision,
                GroupChange::Create {
                    id,
                    parent: group(params.parent_id)?,
                    name: name(params.name)?,
                },
            )
        }
        ProductMethod::GroupRename => {
            let params: GroupRenameParams = read(params)?;
            (
                params.revision,
                GroupChange::Rename {
                    id: group(params.group_id)?,
                    name: name(params.name)?,
                },
            )
        }
        ProductMethod::GroupMove => {
            let params: GroupMoveParams = read(params)?;
            (
                params.revision,
                GroupChange::Move {
                    id: group(params.group_id)?,
                    parent: group(params.parent_id)?,
                },
            )
        }
        ProductMethod::GroupDelete => {
            let params: GroupDeleteParams = read(params)?;
            (
                params.revision,
                GroupChange::Delete {
                    id: group(params.group_id)?,
                },
            )
        }
        ProductMethod::GroupAddMember => {
            let (revision, id, membership) = member(read(params)?)?;
            (revision, GroupChange::AddMember { id, membership })
        }
        ProductMethod::GroupRemoveMember => {
            let (revision, id, membership) = member(read(params)?)?;
            (revision, GroupChange::RemoveMember { id, membership })
        }
        _ => return None,
    })
}

/// The wire list: live groups, the root first, each with its member count.
fn list(view: GroupsView) -> GroupListResult {
    let mut groups: Vec<GroupView> = view
        .groups
        .into_iter()
        .map(|group| GroupView {
            member_count: view
                .members
                .iter()
                .filter(|member| member.group == group.id)
                .count() as u64,
            id: group.id.as_str().to_owned(),
            parent_id: group.parent.map(|parent| parent.as_str().to_owned()),
            name: group.name.as_str().to_owned(),
        })
        .collect();
    groups.sort_by_key(|group| group.parent_id.is_some());
    GroupListResult {
        revision: view.revision,
        groups,
    }
}

/// One live group's direct members, or `None` when no live group has that id.
fn members(view: GroupsView, group: GroupId) -> Option<GroupMembersResult> {
    view.groups.iter().find(|live| live.id == group)?;
    Some(GroupMembersResult {
        revision: view.revision,
        members: view
            .members
            .into_iter()
            .filter(|member| member.group == group)
            .map(|member| GroupMemberView {
                membership_id: member.membership.as_str().to_owned(),
                principal_id: member.principal.as_str().to_owned(),
                display_name: member.name.map(|name| name.as_str().to_owned()),
            })
            .collect(),
        group_id: group.as_str().to_owned(),
    })
}

fn refusal(request_id: &str, error: GroupAdminError) -> OutgoingMessage {
    let code = match error {
        GroupAdminError::RevisionConflict { revision } => {
            return failure_with_details(
                request_id,
                "revision_conflict",
                json!({ "revision": revision }),
            )
        }
        GroupAdminError::Capacity => "group_capacity",
        GroupAdminError::Unavailable => "group_store_unavailable",
        GroupAdminError::Refused(refusal) => match refusal {
            GroupRefusal::NotFound => "group_not_found",
            GroupRefusal::ParentNotFound => "group_parent_not_found",
            GroupRefusal::RootFixed => "group_root_fixed",
            GroupRefusal::Cycle => "group_cycle",
            GroupRefusal::TooDeep => "group_too_deep",
            GroupRefusal::HasChildren => "group_has_children",
            GroupRefusal::OwnsResources => "group_owns_resources",
            GroupRefusal::Shared => "group_has_shares",
            GroupRefusal::MemberNotFound => "group_member_not_found",
            GroupRefusal::AlreadyMember => "group_already_member",
            GroupRefusal::NotMember => "group_not_member",
            // The gateway mints a fresh id for every create.
            GroupRefusal::IdTaken => "group_store_unavailable",
        },
    };
    failure(request_id, code)
}

#[cfg(test)]
#[path = "../../tests/product/groups.rs"]
pub(super) mod tests;
