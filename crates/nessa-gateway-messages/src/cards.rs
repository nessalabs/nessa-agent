use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewVersion};
use nessa_contract_machines::methods::names;
use nessa_conversation::application::{
    error_code, CardText, CardTexts, ConversationCaller, ConversationError, ConversationFuture,
    ConversationService, TextOnCard,
};
use nessa_gateway_frame::Caller;
use nessa_messages::{NotKept, Order, Orders, Standing, Stood};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

use super::refusals::NotAsked;

pub struct Pressed {
    pub chat: ConversationId,
    pub view: ViewId,
    pub version: ViewVersion,
    pub words: String,
}

#[async_trait]
pub trait CardDoor: Send + Sync {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str>;
}

#[async_trait]
pub trait Cards: Send + Sync {
    async fn begin(
        &self,
        pressed: Pressed,
        by: ConversationCaller,
        orders: Arc<dyn Orders>,
        now: u64,
    ) -> Result<(Order, Standing), NotAsked>;
}

pub struct ServiceCards(pub Option<ConversationService>);

pub(super) fn shut(code: &'static str) -> NotAsked {
    NotAsked::Shared(SharedRefusal::from_code(code).unwrap_or(SharedRefusal::Unavailable))
}

fn not_begun(error: ConversationError) -> NotAsked {
    match error {
        ConversationError::ViewChanged => {
            NotAsked::Shared(SharedRefusal::RevisionMoved { revision: None })
        }
        error => {
            tracing::info!(method = names::MESSAGES_SEND, %error, "a card's text was not begun");
            shut(error_code(&error).as_str())
        }
    }
}

#[async_trait]
impl Cards for ServiceCards {
    async fn begin(
        &self,
        Pressed {
            chat,
            view,
            version,
            words,
        }: Pressed,
        by: ConversationCaller,
        orders: Arc<dyn Orders>,
        now: u64,
    ) -> Result<(Order, Standing), NotAsked> {
        let service = self.0.as_ref();
        let service = service.ok_or(NotAsked::Shared(SharedRefusal::Unavailable))?;
        let who = by.answerer().as_str().to_owned();
        let of = chat.to_string();
        let begin = |text: TextOnCard| async move {
            let order = Order {
                id: text.card,
                chat: of,
                who,
                to: text.address,
                text: text.words,
            };
            let standing = orders.begin(&order, now).await?;
            Ok((order, standing))
        };
        service
            .send_from_card(chat, by, (view, version, words), begin)
            .await
            .map_err(not_begun)?
    }
}

pub struct KeptTexts(pub Arc<dyn Orders>);

impl CardTexts for KeptTexts {
    fn forget<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            let forgotten = self.0.forget(&chat.to_string()).await;
            forgotten.map_err(|NotKept(why)| {
                tracing::error!(%why, "the texts of a deleted chat could not be forgotten");
                ConversationError::Unavailable
            })
        })
    }

    fn stood<'a>(&'a self, text: &'a TextOnCard) -> ConversationFuture<'a, CardText> {
        Box::pin(async move {
            match self.0.stood(&text.card, &text.words).await {
                Ok(Stood::NotOut) => Ok(CardText::NotOut),
                Ok(Stood::Going) => Ok(CardText::Going),
                Ok(Stood::Out { these_words }) => Ok(CardText::Out { these_words }),
                Ok(Stood::Unknown) => Ok(CardText::Unknown),
                Err(NotKept(why)) => {
                    tracing::error!(%why, "how a card's text stands could not be read");
                    Err(ConversationError::Unavailable)
                }
            }
        })
    }
}
