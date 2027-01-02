use super::{ledger::Ledger, wire, Asker, ChatRecords, ChatStands, ChatsHere, Handed, Histories};
use crate::{
    application::{aways::now_ms, locks::Locks, AwayAudit},
    domain::{AwayError, AwayEvent, ChatCard, ChatRecord, ChatRuns, ENDED},
};
use nessa_away_core::{ChatCopy, CopyStands};
use nessa_contract_machines::shapes;
use nessa_timer::again::contained;
use nessa_timer::clock;
use std::{sync::Arc, time::Duration};

#[derive(Clone, Debug)]
pub struct AddCopy {
    pub chat: String,
    pub trip: u32,
    pub project: String,
    pub card: ChatCard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admitted {
    Yes,
    No,
    NoCopy,
}

pub struct ChatCopies {
    here: Arc<dyn ChatsHere>,
    histories: Arc<dyn Histories>,
    handed: Handed,
    ledger: Ledger,
    locks: Locks,
}

fn not_now(what: &str, copy: Option<ChatCopy>) -> AwayError {
    AwayError::Refused(format!("a copy can't be {what} now ({copy:?})"))
}

impl ChatCopies {
    pub fn new(
        here: Arc<dyn ChatsHere>,
        histories: Arc<dyn Histories>,
        handed: Handed,
        records: Arc<dyn ChatRecords>,
        audit: Arc<dyn AwayAudit>,
    ) -> Self {
        Self {
            here,
            histories,
            handed,
            ledger: Ledger::new(records, audit),
            locks: Locks::default(),
        }
    }

    fn record(&self, chat: &str) -> Result<Option<(ChatRecord, Option<ChatCopy>)>, AwayError> {
        match self.ledger.read(chat)? {
            None => Ok(None),
            Some(record) => match record.runs {
                ChatRuns::Visits(copy) => Ok(Some((record, copy))),
                ChatRuns::Ours { .. } => {
                    Err(AwayError::Refused("this chat began on this machine".into()))
                }
                ChatRuns::HandedTo(_) | ChatRuns::Received(_) => Err(AwayError::Refused(
                    "this chat is handed between people, not between machines".into(),
                )),
            },
        }
    }

    fn kept(&self, chat: &str) -> Result<(ChatRecord, ChatCopy), AwayError> {
        match self.record(chat)? {
            Some((record, Some(copy))) => Ok((record, copy)),
            _ => Err(AwayError::NoSession),
        }
    }

    pub async fn state(&self, chat: &str) -> Result<shapes::SessionCopy, AwayError> {
        let copy = self.record(chat)?.and_then(|(_, copy)| copy);
        Ok(wire::told(copy, self.agents().await))
    }

    pub async fn is_at_work(&self, chat: &str) -> bool {
        self.here.is_at_work(chat).await.unwrap_or_else(|error| {
            tracing::warn!(%error, chat, "whether a chat is at work can't be read");
            false
        })
    }

    pub async fn none(&self) -> shapes::SessionCopy {
        wire::told(None, self.agents().await)
    }

    async fn agents(&self) -> Option<Vec<String>> {
        self.here.agents().await.unwrap_or_else(|error| {
            tracing::warn!(%error, "which agents are set up here can't be told");
            None
        })
    }

    fn save(
        &self,
        record: &mut ChatRecord,
        copy: Option<ChatCopy>,
        action: &'static str,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        let before = format!("{:?}", record.runs);
        record.runs = ChatRuns::Visits(copy);
        self.note(record, before, action, cause, None, who)
    }

    fn note(
        &self,
        record: &mut ChatRecord,
        before: String,
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
        who: &str,
    ) -> Result<(), AwayError> {
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: record.chat.clone(),
            machine: "here".into(),
            action: action.into(),
            before,
            after: format!("{:?}", record.runs),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: who.to_owned(),
        };
        self.ledger.keep(record, event)
    }

    pub async fn admits(&self, chat: &str, who: &Asker<'_>) -> Result<Admitted, AwayError> {
        let may = match self.record(chat)? {
            Some((_, Some(_))) => self.here.may_move(chat, who).await?,
            Some((record, None)) => self.here.may_move_from(chat, &record.who, who).await?,
            None => return Ok(Admitted::NoCopy),
        };
        Ok(if may { Admitted::Yes } else { Admitted::No })
    }

    pub async fn add(&self, ask: &AddCopy, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(&ask.chat).lock_owned().await;
        self.ledger.told(&ask.chat)?;
        let known = self.record(&ask.chat)?;
        let had = known.as_ref().and_then(|(_, copy)| *copy);
        if had.is_some_and(|had| had.stands() == CopyStands::Held && had.trip() == ask.trip) {
            return Ok(());
        }
        let held = ChatCopy::takes(had, ask.trip).map_err(|_| not_now("added", had))?;
        let mut record = match known {
            Some((record, _)) => record,
            None if self.here.is_known(&ask.chat).await? => {
                return Err(AwayError::Refused(
                    "this chat began on this machine, or was deleted here".into(),
                ));
            }
            None => {
                let mut record = ChatRecord::new(&ask.chat, ChatRuns::Visits(None), who);
                let cause = "the chat moves here";
                self.save(&mut record, None, "copy_arrives", cause, who)?;
                record
            }
        };
        let name = Handed::name(&ask.chat, ask.trip);
        self.histories
            .unpack(&ask.chat, &self.handed.folder(&name))
            .await?;
        self.here
            .settle(&ask.chat, &ask.card, Some(&ask.project), who)
            .await?;
        let ChatCard {
            agent,
            model,
            approval_mode,
        } = &ask.card;
        let cause = format!(
            "its whole history is here, and it goes on with {agent}, {model}, {approval_mode:?}"
        );
        self.save(&mut record, Some(held), "copy_held", &cause, who)
    }

    pub async fn open(&self, chat: &str, trip: u32, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.ledger.told(chat)?;
        let (mut record, copy) = self.kept(chat)?;
        if copy.may_run() && copy.trip() == trip {
            return Ok(());
        }
        let open = copy
            .opens(trip)
            .map_err(|_| not_now("opened", Some(copy)))?;
        let cause = "the chat's own computer saved that it runs here";
        self.save(&mut record, Some(open), "copy_opened", cause, who)?;
        self.handed.clear(chat, None);
        Ok(())
    }

    pub async fn forget(&self, chat: &str, who: &Asker<'_>) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        if let Some(record) = self.ledger.read(chat)? {
            let is_visit = matches!(record.runs, ChatRuns::Visits(_));
            if is_visit && !self.here.may_move_from(chat, &record.who, who).await? {
                return Err(AwayError::NoSession);
            }
        }
        self.clear(chat, who.principal).await
    }

    async fn clear_deleted(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.clear(chat, who).await
    }

    async fn tells(&self, chat: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.ledger.told(chat).map(drop)
    }

    async fn clear(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let Some(record) = self.ledger.read(chat)? else {
            self.handed.clear(chat, None);
            return Ok(());
        };
        if !matches!(record.runs, ChatRuns::Visits(_)) {
            return Ok(());
        }
        if self.here.is_known(chat).await? {
            self.here.delete(chat, who).await?;
        }
        self.histories.erase(chat).await?;
        self.handed.clear(chat, None);
        let event = AwayEvent {
            at_ms: now_ms(),
            thread: chat.to_owned(),
            machine: "here".into(),
            action: "copy_forgotten".into(),
            before: format!("{:?}", record.runs),
            after: ENDED.into(),
            cause: "the chat was deleted".into(),
            failure: None,
            initiator: who.to_owned(),
        };
        self.ledger.end(record, event)
    }

    pub(super) async fn keep_looking(&self, every: Duration) {
        loop {
            self.forget_deleted().await;
            clock::sleep(every).await;
        }
    }

    pub async fn forget_deleted(&self) {
        let Ok((records, _)) = self.ledger.list() else {
            return;
        };
        for record in records {
            if !matches!(record.runs, ChatRuns::Visits(_)) {
                continue;
            }
            if let Err(crash) = contained(self.forget_if_deleted(&record)).await {
                tracing::error!(%crash, chat = record.chat, "looking at a copy crashed; it is looked at again later");
            }
        }
    }

    async fn forget_if_deleted(&self, record: &ChatRecord) {
        if !record.untold.is_empty() {
            if let Err(error) = self.tells(&record.chat).await {
                tracing::warn!(%error, chat = record.chat, "a step of a copy is noted later");
            }
        }
        let forgotten = match self.here.stands(&record.chat).await {
            Ok(ChatStands::Kept) => Ok(()),
            Ok(_) => self.clear_deleted(&record.chat, &record.who).await,
            Err(error) => Err(error),
        };
        if let Err(error) = forgotten {
            tracing::warn!(%error, chat = record.chat, "a deleted copy is cleared later");
        }
    }

    pub async fn close(&self, chat: &str, trip: u32, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        self.ledger.told(chat)?;
        let (record, copy) = self.kept(chat)?;
        if !copy.may_run() && copy.trip() == trip {
            return Ok(());
        }
        let held = copy
            .holds(trip, false)
            .map_err(|_| not_now("closed", Some(copy)))?;
        let left = self
            .here
            .leave(chat, &|| {
                let mut record = record.clone();
                let cause = "the chat's own computer takes it back";
                self.save(&mut record, Some(held), "copy_closed", cause, who)
            })
            .await;
        let undone = left.as_ref().err();
        if let Some(error) = undone.filter(|error| !matches!(error, AwayError::Unrecorded(_))) {
            let word = Some(error.word());
            let (mut record, _) = self.kept(chat)?;
            let before = format!("{:?}", record.runs);
            let cause = error.to_string();
            self.note(&mut record, before, "copy_closed", &cause, word, who)?;
        }
        left
    }

    pub async fn pack(&self, chat: &str, trip: u32) -> Result<ChatCard, AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let (_, copy) = self.kept(chat)?;
        if copy.may_run() || copy.trip() != trip {
            return Err(not_now("packed", Some(copy)));
        }
        let name = Handed::name(chat, trip);
        self.handed.clear(chat, Some(&name));
        self.histories
            .pack(chat, &self.handed.folder(&name))
            .await?;
        self.here.card(chat).await
    }
}
