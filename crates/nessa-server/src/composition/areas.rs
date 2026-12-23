use std::sync::Arc;

use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
use nessa_gateway_people::{GroupsArea, WhoReaches};

pub(super) fn people(product: &ProductRouteState, owned_work: OwnerWorkStores) -> Option<Routes> {
    let area = GroupsArea {
        groups: product.accounts.groups.clone()?,
        owned_work,
        people: product.accounts.people.clone()?,
        clock: product.clock.clone(),
        reaches: Arc::new(LiveDocuments(product.live_docs.clone())),
    };
    Some(area.routes())
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}
