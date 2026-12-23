use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway_frame::Caller;
use nessa_gateway_work::folders::{FoldersArea, Library, LibraryDoor, ServiceLibrary};
use nessa_product_values::SharedRefusal;

use super::{shared, WhoseLibrary};
use crate::product::state::ProductRouteState;

struct Door(WhoseLibrary);

#[async_trait]
impl LibraryDoor for Door {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}

pub(crate) fn with_folders_area(state: ProductRouteState) -> ProductRouteState {
    let area = FoldersArea {
        door: Arc::new(Door(WhoseLibrary::new(state.clone()))),
        library: state
            .conversation
            .service
            .clone()
            .map(|service| Arc::new(ServiceLibrary(service)) as Arc<dyn Library>),
    };
    state.with_areas(area.routes())
}

#[test]
fn an_answer_the_door_does_not_know_is_not_a_yes() {
    for (code, refusal) in [
        ("forbidden", SharedRefusal::NotAllowed),
        ("unauthorized", SharedRefusal::NotSignedIn),
        ("temporarily_unavailable", SharedRefusal::Unavailable),
        ("conversation_not_found", SharedRefusal::Unavailable),
    ] {
        assert_eq!(shared(code), refusal, "{code}");
    }
}
