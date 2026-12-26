use super::{ChatRecords, ChatsHere, CopyState, Histories};
use crate::{
    application::{locks::Locks, AwayAudit, AwayEvent},
    domain::{AwayError, ChatCard, ChatRecord, ChatRuns, HistoryMark, HistoryPiece},
};
use nessa_away_core::{ChatCopy, CopyStands};
use std::sync::Arc;

const LARGEST_PIECE: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct TakeCopy {
    pub chat: String,
    pub trip: u32,
    pub project: String,
    pub card: ChatCard,
    pub piece: HistoryPiece,
}

pub struct ChatCopies {
    here: Arc<dyn ChatsHere>,
    histories: Arc<dyn Histories>,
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
        records: Arc<dyn ChatRecords>,
        audit: Arc<dyn AwayAudit>,
    ) -> Self {
        Self {
            here,
            histories,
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

    pub async fn state(&self, chat: &str) -> Result<CopyState, AwayError> {
        let copy = self.record(chat)?.and_then(|(_, copy)| copy);
        Ok(CopyState::new(copy, self.here.agents().await?))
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

    pub async fn take(&self, ask: &TakeCopy, who: &str) -> Result<HistoryMark, AwayError> {
        let _held = self.locks.of(&ask.chat).lock_owned().await;
        let known = self.record(&ask.chat)?;
        let had = known.as_ref().and_then(|(_, copy)| *copy);
        if had.is_some_and(|had| had.stands() == CopyStands::Held && had.trip() == ask.trip) {
            return self.histories.mark(&ask.chat).await;
        }
        let taken = ChatCopy::takes(had, ask.trip).map_err(|_| not_now("taken", had))?;
        let mut record = match known {
            Some((record, _)) => record,
            None => {
                let mut record = ChatRecord::new(&ask.chat, ChatRuns::Visits(None), who);
                self.save(
                    &mut record,
                    None,
                    "copy_arrives",
                    "the chat moves here",
                    who,
                )?;
                record
            }
        };
        let mark = self.histories.mark(&ask.chat).await?;
        if mark != ask.piece.after {
            return Ok(mark);
        }
        let mark = self.histories.add(&ask.chat, &ask.piece).await?;
        if ask.piece.last {
            self.here
                .settle(&ask.chat, &ask.card, Some(&ask.project), who)
                .await?;
            let cause = "its whole history is here";
            self.save(&mut record, Some(taken), "copy_held", cause, who)?;
        }
        Ok(mark)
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
        self.save(&mut record, Some(open), "copy_opened", cause, who)
    }

    pub async fn hold(&self, chat: &str, trip: u32, who: &str) -> Result<(), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let (record, copy) = self.kept(chat)?;
        if !copy.may_run() && copy.trip() == trip {
            return Ok(());
        }
        let held = copy
            .holds(trip, false)
            .map_err(|_| not_now("held", Some(copy)))?;
        let left = self
            .here
            .leave(chat, &|| {
                let mut record = record.clone();
                let cause = "the chat's own computer takes it back";
                self.save(&mut record, Some(held), "copy_held", cause, who)
            })
            .await;
        if let Err(error) = &left {
            let word = Some(error.word());
            let states = (format!("{:?}", record.runs), &record.runs);
            let states = (states.0.as_str(), states.1);
            self.note(chat, states, "copy_held", &error.to_string(), word, who)?;
        }
        left
    }

    pub async fn read(
        &self,
        chat: &str,
        trip: u32,
        after: HistoryMark,
    ) -> Result<(HistoryPiece, ChatCard), AwayError> {
        let _held = self.locks.of(chat).lock_owned().await;
        let (_, copy) = self.kept(chat)?;
        if copy.may_run() || copy.trip() != trip {
            return Err(not_now("read", Some(copy)));
        }
        let piece = self.histories.read(chat, after, LARGEST_PIECE).await?;
        Ok((piece, self.here.card(chat).await?))
    }
}
