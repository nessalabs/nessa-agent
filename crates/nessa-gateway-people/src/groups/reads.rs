use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupsView;
use nessa_auth::{
    domain::GroupId, domain::MembershipRole as HeldRole, domain::OrganizationId,
    domain::PrincipalId,
};
use nessa_contract_people::methods::{
    GroupsList, GroupsListError, GroupsListMembers, GroupsListMembersError,
};
use nessa_contract_people::shapes::{
    GroupMemberView, GroupView, GroupsListMembersParams, GroupsListMembersResult, GroupsListResult,
    MembershipRole,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::{NoParams, SharedRefusal};

use super::refusals::unread;
use super::GroupsArea;

#[async_trait]
impl Handle<GroupsList> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GroupsListResult, Refused<GroupsListError>> {
        let view = self.groups.groups(caller.organization()).await;
        Ok(list(view.map_err(unread)?))
    }
}

#[async_trait]
impl Handle<GroupsListMembers> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupsListMembersParams,
    ) -> Result<GroupsListMembersResult, Refused<GroupsListMembersError>> {
        let group = GroupId::new(params.group_id)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        let view = self.groups.groups(caller.organization()).await;
        let found = members(view.map_err(unread)?, &group)
            .ok_or(Refused::Because(GroupsListMembersError::GroupNotFound))?;
        Ok(self.with_names_now(caller.organization(), found).await)
    }
}

impl GroupsArea {
    async fn with_names_now(
        &self,
        organization: &OrganizationId,
        mut found: GroupsListMembersResult,
    ) -> GroupsListMembersResult {
        let person = |member: &GroupMemberView| PrincipalId::new(member.principal_id.clone()).ok();
        let people: Vec<_> = found.items.iter().filter_map(person).collect();
        if people.is_empty() {
            return found;
        }
        let Ok((names, revision)) = self.people.names_with_revision(organization, &people).await
        else {
            return found;
        };
        found.revision = revision.unwrap_or(found.revision);
        for member in &mut found.items {
            if let Some(name) = person(member).and_then(|person| names.get(&person)) {
                member.display_name = Some(name.as_str().to_owned());
            }
        }
        found
    }
}

fn list(view: GroupsView) -> GroupsListResult {
    let mut groups: Vec<GroupView> = view
        .groups
        .into_iter()
        .map(|group| GroupView {
            member_count: view
                .members
                .iter()
                .filter(|member| member.group == group.id)
                .count() as u64,
            group_id: group.id.as_str().to_owned(),
            parent_id: group.parent.map(|parent| parent.as_str().to_owned()),
            name: group.name.as_str().to_owned(),
        })
        .collect();
    groups.sort_by_key(|group| group.parent_id.is_some());
    GroupsListResult {
        revision: view.revision,
        items: groups,
    }
}

fn members(view: GroupsView, group: &GroupId) -> Option<GroupsListMembersResult> {
    view.groups.iter().find(|live| &live.id == group)?;
    Some(GroupsListMembersResult {
        revision: view.revision,
        items: view
            .members
            .into_iter()
            .filter(|member| &member.group == group)
            .map(|member| GroupMemberView {
                membership_id: member.membership.as_str().to_owned(),
                principal_id: member.principal.as_str().to_owned(),
                display_name: member.name.map(|name| name.as_str().to_owned()),
                role: match member.role {
                    HeldRole::Admin => MembershipRole::Admin,
                    HeldRole::Member => MembershipRole::Member,
                },
            })
            .collect(),
        group_id: group.as_str().to_owned(),
    })
}
