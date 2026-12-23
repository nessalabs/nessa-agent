use std::sync::Arc;

use nessa_auth::application::group_admin::{GroupAdmin, OwnerWorkStores};
use nessa_auth::application::people_admin::PersonAdmin;
use nessa_auth::application::ports::Clock;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway_frame::Routes;
use nessa_gateway_people::{GroupsArea, WhoReaches};

pub(super) struct People {
    pub(super) groups: Arc<dyn GroupAdmin>,
    pub(super) owned_work: OwnerWorkStores,
    pub(super) people: Arc<dyn PersonAdmin>,
    pub(super) clock: Arc<dyn Clock>,
}

pub(super) fn people(people: People, documents: Option<DocHub>) -> Routes {
    GroupsArea {
        groups: people.groups,
        owned_work: people.owned_work,
        people: people.people,
        clock: people.clock,
        reaches: Arc::new(LiveDocuments(documents)),
    }
    .routes()
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}
