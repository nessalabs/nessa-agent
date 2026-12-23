use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, TerminalOrigin, TerminalPlace,
};
use nessa_conversation::domain::ChannelId;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_desk::terminal::{SystemTerminalClock, TerminalHost, TerminalHub};
use nessa_gateway_desk::{NoPlace, StartsIn, TerminalPlaces, TerminalsArea};
use nessa_gateway_frame::{Caller, Routes};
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

pub(super) fn terminals(
    product: &ProductRouteState,
    host: Arc<dyn TerminalHost>,
) -> Arc<TerminalsArea> {
    let hub = product
        .terminals
        .hub
        .clone()
        .unwrap_or_else(|| TerminalHub::new(None, Arc::new(SystemTerminalClock)));
    let places = ChatFolders(product.conversation.service.clone());
    TerminalsArea::new(hub, host, Arc::new(places))
}

struct ChatFolders(Option<Arc<ConversationService>>);

#[async_trait]
impl TerminalPlaces for ChatFolders {
    async fn folder(
        &self,
        caller: &Caller,
        request_id: &str,
        starts_in: StartsIn,
    ) -> Result<PathBuf, NoPlace> {
        let chats = self.0.as_ref().ok_or(NoPlace::Unavailable)?;
        let origin = match starts_in {
            StartsIn::Channel(None) => TerminalOrigin::Channel(None),
            StartsIn::Channel(Some(channel)) => {
                let channel = ChannelId::new(&channel).map_err(|_| NoPlace::Unreadable)?;
                TerminalOrigin::Channel(Some(channel))
            }
            StartsIn::Conversation(conversation) => TerminalOrigin::Conversation(conversation),
        };
        let asks = ConversationCaller {
            organization_id: caller.organization().clone(),
            principal_id: caller.principal().clone(),
            surface_id: caller.credential().as_str().to_owned(),
            action_id: request_id.to_owned(),
            person: None,
        };
        match chats.terminal_place(&asks, &origin).await {
            Ok(TerminalPlace::Here { folder }) => Ok(folder),
            Err(ConversationError::ChannelNotFound) => Err(NoPlace::ChannelNotFound),
            Err(ConversationError::NotFound) => Err(NoPlace::ConversationNotFound),
            Err(_) => Err(NoPlace::Unavailable),
        }
    }
}
