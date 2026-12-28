use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupChangeRequest;
use nessa_auth::{domain::GroupChange, domain::GroupId, domain::GroupName, domain::MembershipId};
use nessa_contract_people::methods::{
    GroupsAddMember, GroupsAddMemberError, GroupsCreate, GroupsCreateError, GroupsDelete,
    GroupsDeleteError, GroupsMove, GroupsMoveError, GroupsRemoveMember, GroupsRemoveMemberError,
    GroupsRename, GroupsRenameError,
};
use nessa_contract_people::shapes::{
    GroupChangeResult, GroupMemberParams, GroupsCreateParams, GroupsDeleteParams, GroupsMoveParams,
    GroupsRenameParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use uuid::Uuid;

use super::refusals::{unchanged, Unchanged};
use super::GroupsArea;

impl GroupsArea {
    async fn change<E: Unchanged>(
        &self,
        caller: &Caller,
        base_revision: u64,
        change: GroupChange,
    ) -> Result<GroupChangeResult, Refused<E>> {
        let group_id = change.group().as_str().to_owned();
        let request = GroupChangeRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            base_revision,
            change,
            at: self.clock.unix_seconds(),
        };
        let changed = self.groups.change(request, &self.owned_work).await;
        let changed = changed.map_err(unchanged);
        match changed {
            Ok(_) | Err(Refused::Unknown(_) | Refused::UnknownShared(_)) => {
                self.reaches.may_have_changed();
            }
            Err(Refused::Because(_) | Refused::Shared(_)) => {}
        }
        let changed = changed?;
        Ok(GroupChangeResult {
            revision: changed.revision,
            group_id,
        })
    }
}

fn group<E>(id: String) -> Result<GroupId, Refused<E>> {
    GroupId::new(id).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

fn name<E>(name: String) -> Result<GroupName, Refused<E>> {
    GroupName::new(name).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

fn membership<E>(id: String) -> Result<MembershipId, Refused<E>> {
    MembershipId::new(id).map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))
}

#[async_trait]
impl Handle<GroupsCreate> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupsCreateParams,
    ) -> Result<GroupChangeResult, Refused<GroupsCreateError>> {
        let change = GroupChange::Create {
            id: group(format!("group-{}", Uuid::new_v4().simple()))?,
            parent: group(params.parent_id)?,
            name: name(params.name)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}

#[async_trait]
impl Handle<GroupsRename> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupsRenameParams,
    ) -> Result<GroupChangeResult, Refused<GroupsRenameError>> {
        let change = GroupChange::Rename {
            id: group(params.group_id)?,
            name: name(params.name)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}

#[async_trait]
impl Handle<GroupsMove> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupsMoveParams,
    ) -> Result<GroupChangeResult, Refused<GroupsMoveError>> {
        let change = GroupChange::Move {
            id: group(params.group_id)?,
            parent: group(params.parent_id)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}

#[async_trait]
impl Handle<GroupsDelete> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupsDeleteParams,
    ) -> Result<GroupChangeResult, Refused<GroupsDeleteError>> {
        let change = GroupChange::Delete {
            id: group(params.group_id)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}

#[async_trait]
impl Handle<GroupsAddMember> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMemberParams,
    ) -> Result<GroupChangeResult, Refused<GroupsAddMemberError>> {
        let change = GroupChange::AddMember {
            id: group(params.group_id)?,
            membership: membership(params.membership_id)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}

#[async_trait]
impl Handle<GroupsRemoveMember> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMemberParams,
    ) -> Result<GroupChangeResult, Refused<GroupsRemoveMemberError>> {
        let change = GroupChange::RemoveMember {
            id: group(params.group_id)?,
            membership: membership(params.membership_id)?,
        };
        self.change(caller, params.if_revision, change).await
    }
}
