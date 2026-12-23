use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::{ProductRouteState, WhoseLibrary};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_people::{GroupsArea, WhoReaches};
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_product_values::SharedRefusal;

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
