use super::{wire, Asker, ChatRecords, ChatStands, ChatsHere, Handed, Histories};
use crate::{
    application::{locks::Locks, AwayAudit, AwayEvent},
    domain::{AwayError, ChatCard, ChatRecord, ChatRuns},
};
use nessa_away_core::{ChatCopy, CopyStands};
use nessa_contract_machines::shapes;
use nessa_timer::clock;
use std::{sync::Arc, time::Duration};

#[derive(Clone, Debug)]
pub struct AddCopy {
    pub chat: String,
    pub trip: u32,
    pub project: String,
    pub card: ChatCard,
}

pub struct ChatCopies {
    here: Arc<dyn ChatsHere>,
    histories: Arc<dyn Histories>,
    handed: Handed,
    records: Arc<dyn ChatRecords>,
    audit: Arc<dyn AwayAudit>,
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
            records,
            audit,
            locks: Locks::default(),
        }
    }

    fn record(&self, chat: &str) -> Result<Option<(ChatRecord, Option<ChatCopy>)>, AwayError> {
        match self.records.read(chat)? {
            None => Ok(None),
            Some(record) => match record.runs {
                ChatRuns::Visits(copy) => Ok(Some((record, copy))),
                ChatRuns::Ours { .. } => {
                    Err(AwayError::Refused("this chat began on this machine".into()))
                }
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
        self.records.save(record)?;
        self.note(
            &record.chat,
            (&before, &record.runs),
            action,
            cause,
            None,
            who,
        )
    }

    fn note(
        &self,
        chat: &str,
        (before, after): (&str, &ChatRuns),
        action: &'static str,
        cause: &str,
        failure: Option<&'static str>,
        who: &str,
    ) -> Result<(), AwayError> {
        self.audit.record(&AwayEvent {
            thread: chat.to_owned(),
            machine: "here".into(),
            action,
            before: before.to_owned(),
            after: format!("{after:?}"),
            cause: cause.to_owned(),
            failure,
            initiator: who.to_owned(),
        })
    }

    pub async fn may_change(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        match self.record(chat)? {
            Some((_, Some(_))) => self.here.may_move(chat, who).await,
            Some((record, None)) => Ok(record.who == who.principal),
            None => Ok(true),
        }
    }

    pub async fn add(&self, ask: &AddCopy, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(&ask.chat).lock_owned().await;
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

    pub async fn forget(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let Some(record) = self.records.read(chat)? else {
            self.handed.clear(chat, None);
            return Ok(());
        };
        if matches!(record.runs, ChatRuns::Ours { .. }) {
            return Ok(());
        }
        if self.here.is_known(chat).await? {
            self.here.delete(chat, who).await?;
        } else if record.who != who {
            return Err(AwayError::NoSession);
        }
        self.histories.erase(chat).await?;
        self.handed.clear(chat, None);
        self.audit.record(&AwayEvent {
            thread: chat.to_owned(),
            machine: "here".into(),
            action: "copy_forgotten",
            before: format!("{:?}", record.runs),
            after: "deleted".into(),
            cause: "the chat was deleted".into(),
            failure: None,
            initiator: who.to_owned(),
        })?;
        self.records.remove(chat)
    }

    pub(super) async fn keep_looking(&self, every: Duration) {
        loop {
            self.forget_deleted().await;
            clock::sleep(every).await;
        }
    }

    pub async fn forget_deleted(&self) {
        let Ok((records, _)) = self.records.list() else {
            return;
        };
        for record in records {
            if !matches!(record.runs, ChatRuns::Visits(_)) {
                continue;
            }
            let forgotten = match self.here.stands(&record.chat).await {
                Ok(ChatStands::Kept) => Ok(()),
                Ok(_) => self.forget(&record.chat, &record.who).await,
                Err(error) => Err(error),
            };
            if let Err(error) = forgotten {
                tracing::warn!(%error, chat = record.chat, "a deleted copy is cleared later");
            }
        }
    }

    pub async fn close(&self, chat: &str, trip: u32, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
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
        if let Err(error) = &left {
            let word = Some(error.word());
            let states = (format!("{:?}", record.runs), &record.runs);
            let states = (states.0.as_str(), states.1);
            self.note(chat, states, "copy_closed", &error.to_string(), word, who)?;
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
