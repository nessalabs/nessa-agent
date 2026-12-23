use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::{ProductRouteState, WhoseLibrary};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_people::{GroupsArea, OwnersArea, PeopleArea, Roster, WhoReaches};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_product_values::SharedRefusal;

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

pub(super) fn work(product: &ProductRouteState) -> Routes {
    let area = FoldersArea {
        door: Arc::new(OwnLibrary(WhoseLibrary::new(product.clone()))),
        library: product
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceLibrary(service)) as Arc<dyn Library>),
    };
    area.routes()
}

struct OwnLibrary(WhoseLibrary);

#[async_trait]
impl LibraryDoor for OwnLibrary {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}
