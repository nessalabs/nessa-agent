use super::ChatRecords;
use crate::{
    application::AwayAudit,
    domain::{AwayError, AwayEvent, ChatRecord},
};
use std::sync::Arc;

pub(super) struct Ledger {
    records: Arc<dyn ChatRecords>,
    audit: Arc<dyn AwayAudit>,
}

impl Ledger {
    pub(super) fn new(records: Arc<dyn ChatRecords>, audit: Arc<dyn AwayAudit>) -> Self {
        Self { records, audit }
    }

    pub(super) fn list(&self) -> Result<(Vec<ChatRecord>, Vec<String>), AwayError> {
        self.records.list()
    }

    pub(super) fn read(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        self.records.read(chat)
    }

    pub(super) fn save(&self, record: &ChatRecord) -> Result<(), AwayError> {
        self.records.save(record)
    }

    pub(super) fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.records.remove(chat)
    }

    pub(super) fn note(&self, event: &AwayEvent) -> Result<(), AwayError> {
        self.audit.record(event)
    }

    pub(super) fn keep(&self, record: &mut ChatRecord, event: AwayEvent) -> Result<(), AwayError> {
        record.untold.push(event);
        self.records.save(record)?;
        self.tell(record)
    }

    pub(super) fn tell(&self, record: &mut ChatRecord) -> Result<(), AwayError> {
        if record.untold.is_empty() {
            return Ok(());
        }
        let mut told = 0;
        let mut failed = None;
        for event in &record.untold {
            if let Err(error) = self.audit.record(event) {
                failed = Some(error);
                break;
            }
            told += 1;
        }
        let ended = failed.is_none() && record.has_ended();
        record.untold.drain(..told);
        if ended {
            self.records.remove(&record.chat)?;
        } else if told > 0 {
            self.records.save(record)?;
        }
        failed.map_or(Ok(()), Err)
    }

    pub(super) fn told(&self, chat: &str) -> Result<Option<ChatRecord>, AwayError> {
        let Some(mut record) = self.records.read(chat)? else {
            return Ok(None);
        };
        let ended = record.has_ended();
        self.tell(&mut record)?;
        Ok((!ended).then_some(record))
    }

    pub(super) fn end(&self, mut record: ChatRecord, event: AwayEvent) -> Result<(), AwayError> {
        if record.has_ended() {
            return self.tell(&mut record);
        }
        self.keep(&mut record, event)
    }
}
