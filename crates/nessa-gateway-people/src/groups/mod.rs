mod changes;
mod reads;
mod refusals;

use std::sync::Arc;

use nessa_auth::application::group_admin::{GroupAdmin, OwnerWorkStores};
use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::application::ports::Clock;
use nessa_gateway_frame::Routes;
use nessa_protocol::product::methods::{
    GroupAddMember, GroupCreate, GroupDelete, GroupList, GroupMembers, GroupMove,
    GroupRemoveMember, GroupRename,
};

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
            .on::<GroupList, _>(&area)
            .on::<GroupMembers, _>(&area)
            .on::<GroupCreate, _>(&area)
            .on::<GroupRename, _>(&area)
            .on::<GroupMove, _>(&area)
            .on::<GroupDelete, _>(&area)
            .on::<GroupAddMember, _>(&area)
            .on::<GroupRemoveMember, _>(&area)
    }
}
