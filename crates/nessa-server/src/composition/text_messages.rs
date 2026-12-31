use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_trait::async_trait;
use nessa_auth::application::ports::PolicyEvaluator;
use nessa_auth_adapters::local::SignInStore;
use nessa_conversation::application::{CardTexts, ConversationCaller};
use nessa_gateway::product::{ChatAccess, ProductRouteState};
use nessa_gateway_frame::Caller;
use nessa_gateway_messages::{CardDoor, KeptTexts, MessagesArea, Sending, ServiceCards};
use nessa_messages::{NothingKept, Orders};
use nessa_messages_helper::{helper_of_the_app, reached_from, Reached};
use nessa_messages_store::SentMessages;
use nessa_session_view::domain::ConversationId;

use crate::core::RunError;

struct Door(ChatAccess);

#[async_trait]
impl CardDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        self.0.open(method, caller, chat, request_id).await
    }
}

pub(super) fn of_the_person(
    product: ProductRouteState,
    hosted: bool,
    sent: Option<Arc<SentMessages>>,
) -> ProductRouteState {
    let read = if hosted {
        Reached::nobodys()
    } else {
        reached()
    };
    let service = product.conversation.service.as_deref().cloned();
    let area = MessagesArea {
        sending: Sending::new(read.sender, orders(sent), Arc::new(ServiceCards(service))),
        library: read.library,
        program: read.program,
        door: Arc::new(Door(ChatAccess::over(product.clone()))),
    };
    product.with_areas(area.routes())
}

fn reached() -> Reached {
    let elsewhere = std::env::var_os("NESSA_MESSAGES_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let server = std::env::current_exe().ok();
    let helper = server.as_deref().and_then(helper_of_the_app);
    reached_from(elsewhere, home, server, helper)
}

fn orders(sent: Option<Arc<SentMessages>>) -> Arc<dyn Orders> {
    match sent {
        Some(sent) => sent,
        None => Arc::new(NothingKept),
    }
}

pub(super) fn sent(namespace: &Path) -> Option<Arc<SentMessages>> {
    match SentMessages::open(&namespace.join("sent-messages.sqlite3")) {
        Ok(kept) => Some(Arc::new(kept)),
        Err(error) => {
            tracing::error!(
                ?error,
                "no text is sent this run: its record can't be opened"
            );
            None
        }
    }
}

pub(super) fn on_cards(sent: Option<Arc<SentMessages>>) -> Arc<dyn CardTexts> {
    Arc::new(KeptTexts(orders(sent)))
}

pub(super) fn asking_whose(
    store: &SignInStore,
    policy: Arc<dyn PolicyEvaluator>,
) -> Result<Arc<dyn PolicyEvaluator>, RunError> {
    store.asking_whose(policy).map_err(|error| {
        RunError::Authentication(format!("whose server this is could not be read: {error}"))
    })
}
