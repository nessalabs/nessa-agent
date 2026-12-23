use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupsView;
use nessa_auth::domain::{GroupId, OrganizationId, PrincipalId};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::{
    GroupListResult, GroupMemberView, GroupMembersParams, GroupMembersResult, GroupView,
};
use nessa_protocol::product::methods::{
    GroupList, GroupListError, GroupMembers, GroupMembersError,
};

use super::refusals::unread;
use super::GroupsArea;

#[async_trait]
impl Handle<GroupList> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GroupListResult, Refused<GroupListError>> {
        let view = self.groups.groups(caller.organization()).await;
        Ok(list(view.map_err(unread)?))
    }
}

#[async_trait]
impl Handle<GroupMembers> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMembersParams,
    ) -> Result<GroupMembersResult, Refused<GroupMembersError>> {
        let group = GroupId::new(params.group_id)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let view = self.groups.groups(caller.organization()).await;
        let found = members(view.map_err(unread)?, &group)
            .ok_or(Refused::Because(GroupMembersError::GroupNotFound))?;
        Ok(self.with_names_now(caller.organization(), found).await)
    }
}

impl GroupsArea {
    async fn with_names_now(
        &self,
        organization: &OrganizationId,
        mut found: GroupMembersResult,
    ) -> GroupMembersResult {
        let person = |member: &GroupMemberView| PrincipalId::new(member.principal_id.clone()).ok();
        let people: Vec<_> = found.members.iter().filter_map(person).collect();
        if people.is_empty() {
            return found;
        }
        let Ok((names, revision)) = self.people.names_with_revision(organization, &people).await
        else {
            return found;
        };
        found.revision = revision.unwrap_or(found.revision);
        for member in &mut found.members {
            if let Some(name) = person(member).and_then(|person| names.get(&person)) {
                member.display_name = Some(name.as_str().to_owned());
            }
        }
        found
    }
}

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

fn members(view: GroupsView, group: &GroupId) -> Option<GroupMembersResult> {
    view.groups.iter().find(|live| &live.id == group)?;
    Some(GroupMembersResult {
        revision: view.revision,
        members: view
            .members
            .into_iter()
            .filter(|member| &member.group == group)
            .map(|member| GroupMemberView {
                membership_id: member.membership.as_str().to_owned(),
                principal_id: member.principal.as_str().to_owned(),
                display_name: member.name.map(|name| name.as_str().to_owned()),
            })
            .collect(),
        group_id: group.as_str().to_owned(),
    })
}
