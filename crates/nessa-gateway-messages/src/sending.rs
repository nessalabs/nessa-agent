use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use nessa_messages::{NotKept, NotSent, Orders, Outcome, Sender, Standing};
use nessa_timer::clock;

use nessa_conversation::application::ConversationCaller;

use super::{
    cards::{Cards, Pressed},
    refusals::NotAsked,
};

#[derive(Clone)]
pub struct Sending {
    sender: Arc<dyn Sender>,
    orders: Arc<dyn Orders>,
    cards: Arc<dyn Cards>,
}

fn now() -> u64 {
    let since = clock::wall_now().duration_since(UNIX_EPOCH);
    u64::try_from(since.unwrap_or(Duration::ZERO).as_millis()).unwrap_or(u64::MAX)
}

impl From<NotKept> for NotAsked {
    fn from(NotKept(why): NotKept) -> Self {
        Self::Because(NotSent::Failed(why))
    }
}

impl Sending {
    pub fn new(sender: Arc<dyn Sender>, orders: Arc<dyn Orders>, cards: Arc<dyn Cards>) -> Self {
        Self {
            sender,
            orders,
            cards,
        }
    }

    pub(super) async fn finish(
        self,
        pressed: Pressed,
        by: ConversationCaller,
    ) -> Result<(Outcome, String), NotAsked> {
        let words = pressed.words.clone();
        nessa_telemetry::spawn(async move { self.send(pressed, by).await })
            .await
            .unwrap_or(Ok((Outcome::Unknown, words)))
    }

    async fn send(
        &self,
        pressed: Pressed,
        by: ConversationCaller,
    ) -> Result<(Outcome, String), NotAsked> {
        let orders = Arc::clone(&self.orders);
        let (order, standing) = self.cards.begin(pressed, by, orders, now()).await?;
        match standing {
            Standing::Go => {}
            Standing::Sent { words } => return Ok((Outcome::Sent, words)),
            Standing::Unknown => return Ok((Outcome::Unknown, order.text)),
        }
        let (sender, asked) = (Arc::clone(&self.sender), order.clone());
        let outcome = nessa_telemetry::blocking(move || sender.send(&asked.to, &asked.text))
            .await
            .unwrap_or(Outcome::Unknown);
        if let Err(NotKept(why)) = self.orders.ended(&order, &outcome, now()).await {
            tracing::error!(%why, "how a text message ended could not be written down");
            return Ok((Outcome::Unknown, order.text));
        }
        Ok((outcome, order.text))
    }
}
