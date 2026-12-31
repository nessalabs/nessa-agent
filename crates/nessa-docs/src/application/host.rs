use super::merge::HostedMerge;
use super::ports::{
    AccessAsk, ClaimedLog, DocAccess, DocCheckpoints, DocLog, DocLogError, DocPorts, DocVersions,
    LogEntry, OwedRecord, SavedChange, VersionRefusal,
};
use crate::domain::{Author, Caller, DocId, DocRefusal, PersonId, Request, RequestId, ThreadId};
use nessa_docs_core::version_ledger::OwedVersion;
use nessa_sync::shared_log::application::{
    Access, Answer, Ask, Change, Claimed, Copy, Entry, Host, LogStore, Ports, Receipt, Refusal,
    StoreProblem,
};
use nessa_sync::shared_log::domain::{Id, SessionNumber, WriterId};
use std::sync::Arc;

pub struct MarkdownHost;

impl Host for MarkdownHost {
    type Caller = Caller;
    type Person = PersonId;
    type Author = Author;
    type Fact = Fact;
    type State = Versions;
    type Store = HostedLog;
    type Access = HostedAccess;
    type Merge = HostedMerge;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Typed {
    pub seq: u64,
    pub at_ms: u64,
    pub author: Option<Author>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Fact {
    pub at_ms: u64,
    pub owes: Vec<OwedVersion>,
    pub thread: Option<ThreadId>,
    pub took_version: Option<u32>,
    pub answer: Option<u32>,
    pub unversioned: Vec<Typed>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Versions {
    pub head: u64,
    pub versioned: u64,
    pub version: u32,
    pub owed: Vec<OwedRecord>,
    pub typed: Vec<Typed>,
}

pub struct HostedLog {
    log: Arc<dyn DocLog>,
    checkpoints: Option<Arc<dyn DocCheckpoints>>,
}

impl HostedLog {
    pub fn new(log: Arc<dyn DocLog>) -> Self {
        Self {
            log,
            checkpoints: None,
        }
    }

    pub fn with_checkpoints(mut self, checkpoints: Option<Arc<dyn DocCheckpoints>>) -> Self {
        self.checkpoints = checkpoints;
        self
    }
}

pub struct HostedAccess {
    access: Arc<dyn DocAccess>,
    versions: Arc<dyn DocVersions>,
}

pub(super) fn engine_ports(
    ports: &DocPorts,
    checkpoints: Option<Arc<dyn DocCheckpoints>>,
) -> Ports<MarkdownHost> {
    Ports {
        store: Arc::new(HostedLog::new(ports.log.clone()).with_checkpoints(checkpoints)),
        access: Arc::new(HostedAccess {
            access: ports.access.clone(),
            versions: ports.versions.clone(),
        }),
        merge: Arc::new(HostedMerge(ports.merge.clone())),
    }
}

pub(super) fn id(text: &str) -> Result<Id, DocRefusal> {
    Id::new(text).map_err(|_| DocRefusal::InvalidChange)
}

pub(super) fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex(text: &str) -> Option<[u8; 32]> {
    let mut digest = [0; 32];
    if text.len() != 2 * digest.len() {
        return None;
    }
    for (at, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * at..2 * at + 2)?, 16).ok()?;
    }
    Some(digest)
}

impl From<DocLogError> for StoreProblem {
    fn from(error: DocLogError) -> Self {
        match error {
            DocLogError::Gone => Self::Removed,
            DocLogError::Superseded => Self::Superseded,
            DocLogError::Corrupt(_) => Self::Corrupt,
            DocLogError::Unavailable(_) => Self::Unavailable,
        }
    }
}

impl From<Refusal> for DocRefusal {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NoAccess | Refusal::Removed => Self::NotFound,
            Refusal::ReadOnly => Self::ReadOnly,
            Refusal::Invalid => Self::InvalidChange,
            Refusal::MissingChanges => Self::MissingChanges,
            Refusal::TooLarge => Self::TooLarge,
            Refusal::Full => Self::Full,
            Refusal::Ended => Self::Ended,
            Refusal::RequestReused => Self::RequestConflict,
            Refusal::Moved | Refusal::Unavailable => Self::Unavailable,
        }
    }
}

fn read<T>(log: &Id, answer: Result<T, DocLogError>) -> Result<T, StoreProblem> {
    answer.map_err(|error| {
        tracing::warn!(doc = log.as_str(), ?error, "a live document's log failed");
        error.into()
    })
}

fn split(claimed: ClaimedLog) -> Result<Claimed<Author, Versions>, StoreProblem> {
    let ClaimedLog {
        session,
        writer,
        head,
        versioned,
        copied,
        version,
        owed,
        changes: saved,
    } = claimed;
    let mut copy = None;
    let mut changes = Vec::new();
    let mut typed = Vec::new();
    for SavedChange {
        seq,
        change,
        author,
        at_ms,
    } in saved
    {
        typed.push(Typed {
            seq,
            at_ms,
            author: author.clone(),
        });
        if seq > copied {
            changes.push(Change {
                place: seq,
                bytes: change,
                author,
            });
        } else if seq == copied {
            copy = Some(Copy {
                through: seq,
                bytes: change,
            });
        }
    }
    if copy.is_none() && copied > 0 {
        return Err(StoreProblem::Corrupt);
    }
    Ok(Claimed {
        session,
        writer,
        copy,
        changes,
        state: Versions {
            head,
            versioned,
            version,
            owed,
            typed,
        },
    })
}

fn kept(copy: Copy, unversioned: Vec<Typed>) -> Vec<SavedChange> {
    let authors = unversioned.into_iter().map(|typed| SavedChange {
        seq: typed.seq,
        change: Vec::new(),
        author: typed.author,
        at_ms: typed.at_ms,
    });
    let mut kept: Vec<SavedChange> = authors.collect();
    match kept.last_mut().filter(|last| last.seq == copy.through) {
        Some(last) => last.change = copy.bytes,
        None => kept.push(SavedChange {
            seq: copy.through,
            change: copy.bytes,
            author: None,
            at_ms: 0,
        }),
    }
    kept
}

impl LogStore<MarkdownHost> for HostedLog {
    async fn claim(&self, log: &Id) -> Result<Claimed<Author, Versions>, StoreProblem> {
        let doc = DocId::new(log.as_str());
        let mut claimed = split(read(log, self.log.claim(&doc).await)?)?;
        if let Some(checkpoints) = &self.checkpoints {
            match checkpoints.latest_checkpoint(&doc).await {
                Ok(Some(record)) => {
                    let current_copy = claimed.copy.as_ref().map_or(0, |copy| copy.through);
                    let seq = record.seq();
                    let covers_no_owed = claimed.state.owed.iter().all(|one| one.owed.seq > seq);
                    if seq > current_copy && seq <= claimed.state.head && covers_no_owed {
                        claimed.copy = Some(Copy {
                            through: seq,
                            bytes: record.bytes().to_vec(),
                        });
                        claimed.changes.retain(|change| change.place > seq);
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(
                        doc = log.as_str(),
                        ?error,
                        "latest checkpoint could not be read; replaying log"
                    );
                }
            }
        }
        Ok(claimed)
    }

    async fn write(
        &self,
        log: &Id,
        session: SessionNumber,
        entry: Entry<PersonId, Author, Fact>,
    ) -> Result<(), StoreProblem> {
        let Fact {
            at_ms,
            owes,
            thread,
            took_version,
            answer,
            unversioned: _,
        } = entry.fact;
        let request = entry.answers.map(|(person, request, receipt)| {
            let request = Request {
                id: RequestId::new(request.as_str()),
                ask: hex(&receipt.asked),
            };
            (person, request)
        });
        let entry = LogEntry {
            head: entry.place,
            change: entry.change,
            author: entry.author,
            request,
            answer,
            thread,
            at_ms,
            owes,
            version: took_version,
        };
        let doc = DocId::new(log.as_str());
        read(log, self.log.write(&doc, session, entry).await)
    }

    async fn save_copy(
        &self,
        log: &Id,
        session: SessionNumber,
        copy: Copy,
        fact: Fact,
    ) -> Result<(), StoreProblem> {
        let doc = DocId::new(log.as_str());
        let through = copy.through;
        let kept = kept(copy, fact.unversioned);
        read(log, self.log.copy(&doc, session, through, kept).await)
    }

    async fn receipt(
        &self,
        log: &Id,
        person: &PersonId,
        request: &Id,
    ) -> Result<Option<Receipt>, StoreProblem> {
        let (doc, request) = (DocId::new(log.as_str()), RequestId::new(request.as_str()));
        let receipt = read(log, self.log.receipt(&doc, person, &request).await)?;
        let of_engine = |receipt: super::Receipt| {
            Some(Receipt {
                place: receipt.seq,
                asked: from_hex(&receipt.ask)?,
            })
        };
        receipt
            .map(|receipt| of_engine(receipt).ok_or(StoreProblem::Corrupt))
            .transpose()
    }

    async fn new_writer(
        &self,
        log: &Id,
        session: SessionNumber,
        person: &PersonId,
    ) -> Result<WriterId, StoreProblem> {
        let doc = DocId::new(log.as_str());
        read(log, self.log.new_writer(&doc, session, person).await)
    }

    async fn hold_writer(
        &self,
        log: &Id,
        session: SessionNumber,
        writer: WriterId,
        person: &PersonId,
    ) -> Result<PersonId, StoreProblem> {
        let doc = DocId::new(log.as_str());
        let held = self.log.hold_outside_writer(&doc, session, writer, person);
        read(log, held.await)
    }

    async fn holder(&self, log: &Id, writer: WriterId) -> Result<Option<PersonId>, StoreProblem> {
        read(
            log,
            self.log.holder(&DocId::new(log.as_str()), writer).await,
        )
    }

    async fn remove(&self, log: &Id) -> Result<(), StoreProblem> {
        read(log, self.log.drop_doc(&DocId::new(log.as_str())).await)
    }
}

impl Access<MarkdownHost> for HostedAccess {
    async fn may(&self, log: &Id, caller: &Caller, ask: Ask) -> Answer {
        let doc = DocId::new(log.as_str());
        let asked = match ask {
            Ask::Read => AccessAsk::Read,
            Ask::Write => AccessAsk::Write,
        };
        match (self.access.may(&doc, caller, asked).await, ask) {
            (Some(true), _) => Answer::Yes,
            (Some(false), Ask::Read) => match self.versions.left(&doc).await {
                Err(VersionRefusal::Gone) => Answer::Removed,
                _ => Answer::No,
            },
            (Some(false), Ask::Write) => Answer::No,
            (None, _) => Answer::Unknown,
        }
    }
}
