use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupChangeRequest;
use nessa_auth::domain::{GroupChange, GroupId, GroupName, MembershipId};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::product::generated::{
    GroupChangeResult, GroupCreateParams, GroupDeleteParams, GroupMemberParams, GroupMoveParams,
    GroupRenameParams,
};
use nessa_protocol::product::methods::{
    GroupAddMember, GroupAddMemberError, GroupCreate, GroupCreateError, GroupDelete,
    GroupDeleteError, GroupMove, GroupMoveError, GroupRemoveMember, GroupRemoveMemberError,
    GroupRename, GroupRenameError,
};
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
impl Handle<GroupCreate> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupCreateParams,
    ) -> Result<GroupChangeResult, Refused<GroupCreateError>> {
        let change = GroupChange::Create {
            id: group(format!("group-{}", Uuid::new_v4().simple()))?,
            parent: group(params.parent_id)?,
            name: name(params.name)?,
        };
        self.change(caller, params.revision, change).await
    }
}

#[async_trait]
impl Handle<GroupRename> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupRenameParams,
    ) -> Result<GroupChangeResult, Refused<GroupRenameError>> {
        let change = GroupChange::Rename {
            id: group(params.group_id)?,
            name: name(params.name)?,
        };
        self.change(caller, params.revision, change).await
    }
}

#[async_trait]
impl Handle<GroupMove> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMoveParams,
    ) -> Result<GroupChangeResult, Refused<GroupMoveError>> {
        let change = GroupChange::Move {
            id: group(params.group_id)?,
            parent: group(params.parent_id)?,
        };
        self.change(caller, params.revision, change).await
    }
}

#[async_trait]
impl Handle<GroupDelete> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupDeleteParams,
    ) -> Result<GroupChangeResult, Refused<GroupDeleteError>> {
        let change = GroupChange::Delete {
            id: group(params.group_id)?,
        };
        self.change(caller, params.revision, change).await
    }
}

#[async_trait]
impl Handle<GroupAddMember> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMemberParams,
    ) -> Result<GroupChangeResult, Refused<GroupAddMemberError>> {
        let change = GroupChange::AddMember {
            id: group(params.group_id)?,
            membership: membership(params.membership_id)?,
        };
        self.change(caller, params.revision, change).await
    }
}

#[async_trait]
impl Handle<GroupRemoveMember> for GroupsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GroupMemberParams,
    ) -> Result<GroupChangeResult, Refused<GroupRemoveMemberError>> {
        let change = GroupChange::RemoveMember {
            id: group(params.group_id)?,
            membership: membership(params.membership_id)?,
        };
        self.change(caller, params.revision, change).await
    }
}
