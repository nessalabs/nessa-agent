use std::sync::Arc;

use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
use nessa_gateway_people::{GroupsArea, OwnersArea, PeopleArea, Roster, WhoReaches};

pub(super) fn people(
    product: &ProductRouteState,
    owned_work: OwnerWorkStores,
    roster: Option<Roster>,
) -> Option<Routes> {
    let groups = product.accounts.groups.clone()?;
    let people = product.accounts.people.clone()?;
    let owners = OwnersArea {
        groups: groups.clone(),
    };
    let groups = GroupsArea {
        groups,
        owned_work,
        people: people.clone(),
        clock: product.clock.clone(),
        reaches: Arc::new(LiveDocuments(product.live_docs.clone())),
    };
    let people = PeopleArea {
        names: people,
        roster,
        clock: product.clock.clone(),
    };
    Some(groups.routes().join(owners.routes()).join(people.routes()))
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}
