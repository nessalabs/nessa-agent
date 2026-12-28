mod changes;
mod reads;
mod refusals;

use std::sync::Arc;

use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::application::ports::Clock;
use nessa_auth::{application::group_admin::GroupAdmin, application::group_admin::OwnerWorkStores};
use nessa_contract_people::methods::{
    GroupsAddMember, GroupsCreate, GroupsDelete, GroupsList, GroupsListMembers, GroupsMove,
    GroupsRemoveMember, GroupsRename,
};
use nessa_gateway_frame::Routes;

pub trait WhoReaches: Send + Sync {
    fn may_have_changed(&self);
}

pub struct GroupsArea {
    pub groups: Arc<dyn GroupAdmin>,
    pub owned_work: OwnerWorkStores,
    pub people: Arc<dyn PersonAdmin>,
    pub clock: Arc<dyn Clock>,
    pub reaches: Arc<dyn WhoReaches>,
}

impl GroupsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<GroupsList, _>(&area)
            .on::<GroupsListMembers, _>(&area)
            .on::<GroupsCreate, _>(&area)
            .on::<GroupsRename, _>(&area)
            .on::<GroupsMove, _>(&area)
            .on::<GroupsDelete, _>(&area)
            .on::<GroupsAddMember, _>(&area)
            .on::<GroupsRemoveMember, _>(&area)
    }
}
