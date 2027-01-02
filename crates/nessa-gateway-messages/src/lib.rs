#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewVersion};
use nessa_contract_machines::methods::{
    MessagesFindPeople, MessagesFindPeopleError, MessagesGetAccess, MessagesGetAccessError,
    MessagesGetPerson, MessagesGetPersonError, MessagesList, MessagesListError, MessagesListTalks,
    MessagesListTalksError, MessagesSend, MessagesSendError,
};
use nessa_contract_machines::shapes::{
    MessageContact, MessageEntries, MessageOutcome, MessagePeople, MessageSent, MessageTalks,
    MessagesAccess, MessagesFindPeopleParams, MessagesGetPersonParams, MessagesListParams,
    MessagesListTalksParams, MessagesSendParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_messages::{Library, Missing, Outcome, Refused as Why, Time, Which};
use nessa_product_values::{Method, NoParams, SharedRefusal};
use nessa_session_view::domain::ConversationId;

mod cards;
mod refusals;
mod sending;
mod told;

pub use cards::{CardDoor, Cards, KeptTexts, Pressed, ServiceCards};
pub use refusals::NotAsked;
pub use sending::Sending;

use refusals::{Failed, Odd};

const USUAL_LISTED: usize = 20;
const USUAL_MESSAGES: usize = 50;
const MOST_LISTED: usize = 200;

pub struct MessagesArea {
    pub library: Arc<dyn Library>,
    pub program: Option<PathBuf>,
    pub sending: Sending,
    pub door: Arc<dyn CardDoor>,
}

impl MessagesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<MessagesGetAccess, _>(&area)
            .on::<MessagesFindPeople, _>(&area)
            .on::<MessagesGetPerson, _>(&area)
            .on::<MessagesListTalks, _>(&area)
            .on::<MessagesList, _>(&area)
            .on::<MessagesSend, _>(&area)
    }

    async fn read<T: Send + 'static>(
        &self,
        what: impl FnOnce(&dyn Library) -> Result<T, Why> + Send + 'static,
    ) -> Result<T, Failed> {
        let library = Arc::clone(&self.library);
        nessa_telemetry::blocking(move || what(library.as_ref()))
            .await
            .unwrap_or_else(|stopped| Err(Why::Failed(stopped.to_string())))
            .map_err(|why| {
                if let Why::Failed(reason) = &why {
                    tracing::warn!(%reason, "the messages on this computer could not be read");
                }
                Failed(why)
            })
    }
}

fn most(limit: Option<u64>, usual: usize) -> Result<usize, Odd> {
    let most = limit.map_or(Some(usual), |limit| usize::try_from(limit).ok());
    most.filter(|most| (1..=MOST_LISTED).contains(most))
        .ok_or(Odd)
}

fn time(told: String) -> Result<Time, Odd> {
    Time::read(&told).ok_or(Odd)
}

fn words(text: String) -> Result<String, Odd> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Odd);
    }
    Ok(text.to_owned())
}

#[async_trait]
impl Handle<MessagesGetAccess> for MessagesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<MessagesAccess, Refused<MessagesGetAccessError>> {
        let missing = self.read(|library| library.missing()).await?;
        let program = self
            .program
            .as_ref()
            .filter(|_| missing == Some(Missing::FullDiskAccess));
        Ok(MessagesAccess {
            missing: missing.map(told::missing),
            program: program.map(|program| program.display().to_string()),
        })
    }
}

#[async_trait]
impl Handle<MessagesFindPeople> for MessagesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MessagesFindPeopleParams,
    ) -> Result<MessagePeople, Refused<MessagesFindPeopleError>> {
        let most = most(params.limit, USUAL_LISTED)?;
        let text = words(params.text)?;
        let found = self
            .read(move |library| library.people(&text, most))
            .await?;
        Ok(told::people(found))
    }
}

#[async_trait]
impl Handle<MessagesGetPerson> for MessagesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MessagesGetPersonParams,
    ) -> Result<MessageContact, Refused<MessagesGetPersonError>> {
        let address = words(params.address)?;
        let behind = self.read(move |library| library.behind(&address)).await?;
        Ok(told::contact(behind))
    }
}

#[async_trait]
impl Handle<MessagesListTalks> for MessagesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MessagesListTalksParams,
    ) -> Result<MessageTalks, Refused<MessagesListTalksError>> {
        let most = most(params.limit, USUAL_LISTED)?;
        let wanted = params.text.map(words).transpose()?;
        let unread = params.unread.unwrap_or_default();
        let chats = self
            .read(move |library| library.chats(wanted.as_deref(), unread, most))
            .await?;
        Ok(told::chats(chats))
    }
}

#[async_trait]
impl Handle<MessagesList> for MessagesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: MessagesListParams,
    ) -> Result<MessageEntries, Refused<MessagesListError>> {
        let which = Which {
            with: params.with.map(words).transpose()?,
            text: params.text.map(words).transpose()?,
            since: params.since.map(time).transpose()?,
            until: params.until.map(time).transpose()?,
            unread: params.unread.unwrap_or_default(),
            before: params.before,
            most: most(params.limit, USUAL_MESSAGES)?,
        };
        let found = self.read(move |library| library.messages(&which)).await?;
        Ok(told::messages(found))
    }
}

#[async_trait]
impl Handle<MessagesSend> for MessagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: MessagesSendParams,
    ) -> Result<MessageSent, Refused<MessagesSendError>> {
        let odd = || Refused::Shared(SharedRefusal::InvalidRequest);
        let pressed = Pressed {
            chat: ConversationId::new(&params.session_id).map_err(|_| odd())?,
            view: ViewId::read(&params.view_id).ok_or_else(odd)?,
            version: ViewVersion::read(&params.version).ok_or_else(odd)?,
            words: params.text,
        };
        let door = self
            .door
            .open(MessagesSend::NAME, caller, &pressed.chat, params.request_id);
        let by = door.await.map_err(cards::shut)?;
        let (ended, text) = self.sending.clone().finish(pressed, by).await?;
        let outcome = match ended {
            Outcome::Sent => MessageOutcome::Sent,
            Outcome::Unknown => MessageOutcome::Unknown,
            Outcome::NotSent(why) => return Err(NotAsked::Because(why).into()),
        };
        Ok(MessageSent { outcome, text })
    }
}
