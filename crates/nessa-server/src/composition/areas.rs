use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_conversation::application::{AccessAction, PermissionRuleCatalog};
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::{ChatAccess, ProductRouteState};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_people::{GroupsArea, OwnersArea, PeopleArea, Roster, WhoReaches};
use nessa_gateway_sessions::{ChatDoor, Opened, SessionsArea, Shut};
use nessa_protocol::conversation::domain::ConversationId;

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

pub(super) fn sessions(product: &ProductRouteState) -> Routes {
    let conversation = &product.conversation;
    SessionsArea {
        door: Arc::new(Door(ChatAccess::over(product.clone()))),
        service: conversation.service.as_deref().cloned(),
        rules: conversation
            .permission_rules
            .clone()
            .map(|rules| rules as Arc<dyn PermissionRuleCatalog>),
        access: product.access.clone(),
        clock: product.clock.clone(),
    }
    .routes()
}

struct Door(ChatAccess);

#[async_trait]
impl ChatDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: ConversationId,
        request_id: String,
        when_deleted: AccessAction,
    ) -> Result<Opened, Shut> {
        match self
            .0
            .open(method, caller, &chat, request_id, when_deleted)
            .await
        {
            Ok(acting) => Ok(Opened { chat, acting }),
            Err(code) => Err(Shut::told(code)),
        }
    }
}
