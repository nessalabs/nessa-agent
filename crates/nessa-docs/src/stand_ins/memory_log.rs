use super::{Fault, Faults};
use crate::application::{
    ClaimedLog, DocLog, DocLogError, LogEntry, LoggedDoc, OwedRecord, Receipt, SavedChange,
};
use crate::domain::{DocId, PersonId, RequestId, SessionNumber, WriterId};
use async_trait::async_trait;
use nessa_docs_core::admission::number_from;
use nessa_docs_core::saved_log::VersionBy;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Default)]
struct Log {
    dropped: bool,
    session: u64,
    head: u64,
    versioned: u64,
    copied: u64,
    version: u32,
    writers: BTreeMap<WriterId, Option<PersonId>>,
    changes: Vec<SavedChange>,
    owed: Vec<OwedRecord>,
    receipts: HashMap<(PersonId, RequestId), Receipt>,
}

#[derive(Clone, Default)]
pub struct MemoryDocLog {
    pub faults: Faults,
    docs: Arc<Mutex<BTreeMap<DocId, Log>>>,
    numbers: Arc<AtomicU32>,
}

impl MemoryDocLog {
    pub fn copy(&self) -> Self {
        Self {
            faults: self.faults.clone(),
            docs: Arc::new(Mutex::new(self.lock().clone())),
            numbers: self.numbers.clone(),
        }
    }

    pub fn goes_back_to(&self, copy: &Self) {
        *self.lock() = copy.lock().clone();
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<DocId, Log>> {
        self.docs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next_number(&self, is_person: bool) -> u32 {
        number_from(self.numbers.fetch_add(1, Ordering::Relaxed) + 1, is_person)
    }

    async fn call<T>(
        &self,
        step: impl FnOnce(&mut BTreeMap<DocId, Log>) -> Result<T, DocLogError>,
    ) -> Result<T, DocLogError> {
        match self.faults.take().await {
            Some(Fault::Offline) => Err(DocLogError::Unavailable("offline".into())),
            Some(Fault::Malformed) => Err(DocLogError::Corrupt("malformed".into())),
            Some(Fault::AnswerLost) => {
                let _landed = step(&mut self.lock());
                Err(DocLogError::Unavailable("answer lost".into()))
            }
            _ => step(&mut self.lock()),
        }
    }
}

impl Log {
    fn give(&mut self, number: u32, holder: Option<PersonId>) -> Result<WriterId, DocLogError> {
        let writer = WriterId::new(number);
        if self.writers.insert(writer, holder).is_some() {
            return Err(DocLogError::Corrupt("writer numbers ran out".into()));
        }
        Ok(writer)
    }
}

fn held<'a>(
    docs: &'a mut BTreeMap<DocId, Log>,
    doc: &DocId,
    session: SessionNumber,
) -> Result<&'a mut Log, DocLogError> {
    match docs.get_mut(doc) {
        Some(log) if log.dropped => Err(DocLogError::Gone),
        Some(log) if log.session == session.get() => Ok(log),
        _ => Err(DocLogError::Superseded),
    }
}

#[async_trait]
impl DocLog for MemoryDocLog {
    async fn claim(&self, doc: &DocId) -> Result<ClaimedLog, DocLogError> {
        let number = self.next_number(false);
        self.call(|docs| {
            let log = docs.entry(doc.clone()).or_default();
            if log.dropped {
                return Err(DocLogError::Gone);
            }
            log.session += 1;
            Ok(ClaimedLog {
                session: SessionNumber::new(log.session),
                writer: log.give(number, None)?,
                head: log.head,
                versioned: log.versioned,
                copied: log.copied,
                version: log.version,
                owed: log.owed.clone(),
                changes: log.changes.clone(),
            })
        })
        .await
    }

    async fn write(
        &self,
        doc: &DocId,
        session: SessionNumber,
        entry: LogEntry,
    ) -> Result<(), DocLogError> {
        self.call(|docs| {
            let log = held(docs, doc, session)?;
            if entry.head != log.head + u64::from(entry.change.is_some()) {
                return Err(DocLogError::Corrupt("the log's head moved".into()));
            }
            log.head = entry.head;
            if let (Some(author), Some(request)) = (&entry.author, entry.request) {
                let key = (author.person.clone(), request.id);
                let receipt = Receipt {
                    ask: request.ask,
                    seq: entry.head,
                    version: entry.answer,
                };
                log.receipts.insert(key, receipt);
            }
            if let Some(change) = entry.change {
                log.changes.push(SavedChange {
                    seq: entry.head,
                    change,
                    author: entry.author,
                    at_ms: entry.at_ms,
                });
            }
            for owed in entry.owes {
                let edits = owed.by != VersionBy::Typing;
                log.owed.push(OwedRecord {
                    owed,
                    thread: entry.thread.clone().filter(|_| edits),
                    after: log.versioned,
                    at_ms: entry.at_ms,
                });
                log.versioned = owed.seq;
            }
            if let Some(version) = entry.version {
                log.version = version;
                log.versioned = entry.head;
            }
            Ok(())
        })
        .await
    }

    async fn new_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        person: &PersonId,
    ) -> Result<WriterId, DocLogError> {
        let number = self.next_number(true);
        self.call(|docs| held(docs, doc, session)?.give(number, Some(person.clone())))
            .await
    }

    async fn hold_outside_writer(
        &self,
        doc: &DocId,
        session: SessionNumber,
        writer: WriterId,
        person: &PersonId,
    ) -> Result<PersonId, DocLogError> {
        self.call(|docs| {
            let writers = &mut held(docs, doc, session)?.writers;
            let holder = writers.entry(writer);
            let holder = holder.or_insert_with(|| Some(person.clone()));
            let holder = holder.clone();
            holder.ok_or_else(|| DocLogError::Corrupt("the number is the gateway's".into()))
        })
        .await
    }

    async fn holder(&self, doc: &DocId, writer: WriterId) -> Result<Option<PersonId>, DocLogError> {
        self.call(|docs| {
            let Some(log) = docs.get(doc) else {
                return Ok(None);
            };
            Ok(log.writers.get(&writer).cloned().flatten())
        })
        .await
    }

    async fn receipt(
        &self,
        doc: &DocId,
        person: &PersonId,
        request: &RequestId,
    ) -> Result<Option<Receipt>, DocLogError> {
        self.call(|docs| {
            let key = (person.clone(), request.clone());
            let log = docs.get(doc);
            Ok(log.and_then(|log| log.receipts.get(&key)).cloned())
        })
        .await
    }

    async fn version_made(
        &self,
        doc: &DocId,
        session: SessionNumber,
        seq: u64,
        version: u32,
    ) -> Result<(), DocLogError> {
        self.call(|docs| {
            let log = held(docs, doc, session)?;
            let before = log.owed.len();
            log.owed.retain(|record| record.owed.seq != seq);
            if log.owed.len() < before {
                log.version = version;
                let covered = log
                    .receipts
                    .values_mut()
                    .filter(|receipt| receipt.seq <= seq);
                for receipt in covered {
                    receipt.version.get_or_insert(version);
                }
            }
            Ok(())
        })
        .await
    }

    async fn capped(&self, doc: &DocId, session: SessionNumber) -> Result<(), DocLogError> {
        self.call(|docs| {
            let log = held(docs, doc, session)?;
            let first = log.owed.iter().map(|record| record.after).min();
            log.versioned = first.unwrap_or(log.versioned);
            log.owed.clear();
            Ok(())
        })
        .await
    }

    async fn copy(
        &self,
        doc: &DocId,
        session: SessionNumber,
        through: u64,
        kept: Vec<SavedChange>,
    ) -> Result<(), DocLogError> {
        self.call(|docs| {
            let log = held(docs, doc, session)?;
            if through != log.head || !log.owed.is_empty() {
                return Err(DocLogError::Corrupt("the copy would drop changes".into()));
            }
            log.copied = through;
            log.changes = kept;
            Ok(())
        })
        .await
    }

    async fn drop_doc(&self, doc: &DocId) -> Result<(), DocLogError> {
        self.call(|docs| {
            docs.insert(
                doc.clone(),
                Log {
                    dropped: true,
                    ..Log::default()
                },
            );
            Ok(())
        })
        .await
    }

    async fn docs(
        &self,
        after: Option<&DocId>,
        limit: usize,
    ) -> Result<Vec<LoggedDoc>, DocLogError> {
        self.call(|docs| {
            let live = docs
                .iter()
                .filter(|(doc, log)| !log.dropped && after.is_none_or(|after| *doc > after));
            Ok(live
                .take(limit)
                .map(|(doc, log)| LoggedDoc {
                    doc: doc.clone(),
                    unsettled: !log.owed.is_empty() || log.versioned < log.head,
                })
                .collect())
        })
        .await
    }
}
