use super::super::{
    load_conversation, supervised, ConversationCaller, ConversationError, ConversationService,
};
use crate::application::{ConversationCreationDisposition, SettledChoice};
use crate::domain::{ChannelId, Conversation, Creation};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationTitle;

#[derive(Clone, Debug)]
pub struct Arrival {
    pub choice: SettledChoice,
    pub channel: Option<ChannelId>,
}

impl ConversationService {
    pub async fn arrives(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        arrival: Arrival,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        supervised(async move { service.arrives_now(&id, &caller, arrival).await }).await
    }

    pub async fn arrives_titled(
        &self,
        id: &ConversationId,
        title: &str,
    ) -> Result<(), ConversationError> {
        let title = ConversationTitle::new(title).map_err(|_| ConversationError::InvalidInput)?;
        let at_ms = self.inner.clock.unix_milliseconds();
        self.list_fork(id, None, Some(title), false, at_ms).await;
        if self.inner.summaries.load(id).await?.is_none() {
            return Err(ConversationError::Unavailable);
        }
        self.inner.live_changes.publish(id);
        Ok(())
    }

    async fn arrives_now(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        arrival: Arrival,
    ) -> Result<(), ConversationError> {
        let _admission = self.admit().await?;
        let _submissions = self.inner.records.mode_changes().lock(id).await;
        let _creation = self.inner.records.creation().lock(id).await;
        if self.inner.conversations.lock().await.contains_key(id) {
            return Err(ConversationError::TurnRunning);
        }
        let metadata = self.inner.metadata.as_ref();
        if let Some(record) = load_conversation(metadata, id).await? {
            self.access().admit(&record, caller)?;
            if let Some(channel) = &arrival.channel {
                self.follows_its_folder(id, caller, channel).await?;
            }
            metadata.settle_choice(id, arrival.choice).await?;
        } else {
            self.make_arrived(id, caller, arrival).await?;
        }
        self.inner.live_changes.publish(id);
        Ok(())
    }

    async fn follows_its_folder(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        channel: &ChannelId,
    ) -> Result<(), ConversationError> {
        if self.channel_id_of(id).await?.as_ref() == Some(channel) {
            return Ok(());
        }
        let channel = self.channel_for_creation(caller, Some(channel)).await?;
        if let Some(store) = self.channel_store() {
            store.forget(id).await?;
        }
        self.place_in_channel(id, channel.as_ref()).await
    }

    async fn make_arrived(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        arrival: Arrival,
    ) -> Result<(), ConversationError> {
        let channel = self
            .channel_for_creation(caller, arrival.channel.as_ref())
            .await?;
        let creation = |owner| {
            Creation::new(
                owner,
                caller.principal_id.clone(),
                caller.surface_id.clone(),
                caller.action_id.clone(),
                self.inner.clock.unix_milliseconds(),
            )
            .map_err(|_| ConversationError::InvalidInput)
        };
        let proposed = |owner| {
            let SettledChoice {
                agent,
                model,
                approval_mode,
            } = arrival.choice.clone();
            Ok(Conversation::new(
                id.clone(),
                creation(owner)?,
                agent,
                model,
                approval_mode,
            ))
        };
        let steady = self.inner.owner_moves.steady().await;
        let owner = match &channel {
            Some(channel) => self.channel_owner_now(channel, &steady).await?,
            None => self.unplaced_owner(caller, proposed)?,
        };
        let made = proposed(owner)?;
        self.refuse_hosted_person_work(&made, caller)?;
        self.access().admit(&made, caller)?;
        self.place_in_channel(id, channel.as_ref()).await?;
        self.pin_reply_style(id, caller, channel.as_ref(), None, None)
            .await?;
        let saved = self.inner.metadata.create(made).await?;
        drop(steady);
        if saved.disposition != ConversationCreationDisposition::Created {
            return Err(ConversationError::RequestConflict);
        }
        self.reconcile_creation_audit(&saved.conversation).await
    }
}
