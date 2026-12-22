use super::connection::{LiveEvents, Piece};
use super::ports::{AccessAsk, DocPorts, LoggedDoc, VersionRefusal};
use super::session::{may, Session};
use crate::domain::{Author, ConnectionEnd, DocId, DocRefusal, PersonId, RequestId, WriterId};
use nessa_docs_core::edits::TextEdit;
use nessa_docs_core::saved_log::EndReason;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::task::JoinHandle;

const RECOVERY_PAGE: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentEdit {
    pub author: Author,
    pub request: RequestId,
    pub edits: Vec<TextEdit>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outside {
    Person(PersonId),
    Several(PersonId),
}

impl Outside {
    pub(super) fn person(&self) -> &PersonId {
        match self {
            Self::Person(person) | Self::Several(person) => person,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutsidePresence {
    pub person: PersonId,
    pub writer: WriterId,
    pub data: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct LiveId {
    pub doc: DocId,
    pub writer: WriterId,
}

pub struct JoinedDoc {
    pub live: LiveId,
    pub can_write: bool,
    pub head: u64,
    pub change: Vec<u8>,
    pub events: LiveEvents,
}

#[derive(Default)]
struct Slot {
    session: tokio::sync::Mutex<Option<Session>>,
    settling: tokio::sync::Mutex<()>,
    tending: tokio::sync::Mutex<()>,
}

pub struct LiveDocs {
    ports: DocPorts,
    slots: Mutex<HashMap<DocId, Arc<Slot>>>,
}

async fn opened<'a>(
    ports: &DocPorts,
    doc: &DocId,
    session: &'a mut Option<Session>,
) -> Result<&'a mut Session, DocRefusal> {
    if session.as_mut().is_some_and(|open| open.ready().is_err()) {
        *session = None;
    }
    match session {
        Some(open) => Ok(open),
        None => Ok(session.insert(Session::open(ports, doc).await?)),
    }
}

fn joined<'a>(
    session: &'a mut Option<Session>,
    live: &LiveId,
) -> Result<&'a mut Session, DocRefusal> {
    let open = session.as_mut().ok_or(DocRefusal::Ended)?;
    open.ready()?;
    if !open.has(live.writer) {
        return Err(DocRefusal::Ended);
    }
    Ok(open)
}

async fn finish(started: Vec<JoinHandle<()>>) {
    for task in started {
        if let Err(error) = task.await {
            tracing::error!(%error, "work on a live document stopped");
        }
    }
}

impl LiveDocs {
    pub fn new(ports: DocPorts) -> Self {
        Self {
            ports,
            slots: Mutex::default(),
        }
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<DocId, Arc<Slot>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn slot(&self, doc: &DocId) -> Arc<Slot> {
        self.slots().entry(doc.clone()).or_default().clone()
    }

    fn slot_of(&self, live: &LiveId) -> Result<Arc<Slot>, DocRefusal> {
        let slot = self.slots().get(&live.doc).cloned();
        slot.ok_or(DocRefusal::Ended)
    }

    fn all(&self) -> Vec<(DocId, Arc<Slot>)> {
        let slots = self.slots();
        let all = slots.iter().map(|(doc, slot)| (doc.clone(), slot.clone()));
        all.collect()
    }

    async fn may(&self, doc: &DocId, by: &Author, ask: AccessAsk) -> Result<bool, DocRefusal> {
        may(&self.ports, doc, &by.person, ask).await
    }

    pub async fn join(
        &self,
        doc: &DocId,
        author: Author,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        self.enter(doc, author, have, true).await
    }

    pub async fn join_unseen(
        &self,
        doc: &DocId,
        author: Author,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        self.enter(doc, author, have, false).await
    }

    async fn enter(
        &self,
        doc: &DocId,
        author: Author,
        have: Option<&[u8]>,
        is_seen: bool,
    ) -> Result<JoinedDoc, DocRefusal> {
        if !self.may(doc, &author, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &mut session).await?;
        let joined = session.join(author, have, is_seen).await?;
        Ok(JoinedDoc {
            live: LiveId {
                doc: doc.clone(),
                writer: joined.writer,
            },
            can_write: joined.can_write,
            head: joined.head,
            change: joined.change,
            events: joined.events,
        })
    }

    pub async fn change(&self, live: &LiveId, piece: Piece<'_>) -> Result<Option<u64>, DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        let session = joined(&mut session, live)?;
        match session.add_piece(live.writer, piece)? {
            Some(change) => session.change(live.writer, &change).await,
            None => Ok(None),
        }
    }

    pub async fn carry(
        &self,
        live: &LiveId,
        outside: &Outside,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        let session = joined(&mut session, live)?;
        session.carry(live.writer, outside, change).await
    }

    pub async fn lacking(&self, live: &LiveId, have: &[u8]) -> Result<Vec<u8>, DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        joined(&mut session, live)?.lacking(have)
    }

    pub async fn show_outside(
        &self,
        live: &LiveId,
        shown: OutsidePresence,
    ) -> Result<(), DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        joined(&mut session, live)?.show_outside(live.writer, shown)
    }

    pub async fn presence(&self, live: &LiveId, data: Option<Vec<u8>>) -> Result<(), DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        joined(&mut session, live)?.presence(live.writer, data)
    }

    pub async fn done(&self, live: &LiveId) -> Result<u32, DocRefusal> {
        let slot = self.slot_of(live)?;
        let head = {
            let mut session = slot.session.lock().await;
            joined(&mut session, live)?.done(live.writer).await?
        };
        self.settle(&live.doc, &slot).await?;
        let mut session = slot.session.lock().await;
        joined(&mut session, live)?.version_of(head)
    }

    pub async fn leave(&self, live: &LiveId) {
        let Ok(slot) = self.slot_of(live) else {
            return;
        };
        if let Some(session) = slot.session.lock().await.as_mut() {
            session.disconnect(live.writer, ConnectionEnd::Left);
        }
        self.tend(&live.doc, &slot).await;
    }

    pub async fn edit(&self, doc: &DocId, edit: &AgentEdit) -> Result<u32, DocRefusal> {
        if !self.may(doc, &edit.author, AccessAsk::Write).await? {
            let reads = self.may(doc, &edit.author, AccessAsk::Read).await?;
            return Err(if reads {
                DocRefusal::ReadOnly
            } else {
                DocRefusal::NotFound
            });
        }
        let slot = self.slot(doc);
        opened(&self.ports, doc, &mut *slot.session.lock().await).await?;
        self.settle(doc, &slot).await?;
        {
            let mut session = slot.session.lock().await;
            let session = opened(&self.ports, doc, &mut session).await?;
            session.edit(edit).await?;
        }
        match self.settle(doc, &slot).await {
            Ok(()) | Err(DocRefusal::VersionCap) => {}
            Err(refusal) => return Err(refusal),
        }
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &mut session).await?;
        match session.receipt(&edit.author, &edit.request).await? {
            Some(receipt) => receipt.version.ok_or(DocRefusal::SavedWithoutVersion),
            None => Ok(session.version()),
        }
    }

    pub async fn text(&self, doc: &DocId) -> Result<String, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        Ok(opened(&self.ports, doc, &mut session).await?.text())
    }

    pub async fn access_changed(&self, doc: Option<&DocId>, person: Option<&PersonId>) {
        let changed = self.all().into_iter();
        let changed = changed.filter(|(open, _)| doc.is_none_or(|doc| doc == open));
        let asked = changed.map(|(_, slot)| {
            let person = person.cloned();
            tokio::spawn(async move {
                if let Some(session) = slot.session.lock().await.as_mut() {
                    session.access_changed(person.as_ref()).await;
                }
            })
        });
        finish(asked.collect()).await;
    }

    pub async fn removed(&self, doc: &DocId) -> Result<(), DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        if let Some(mut open) = session.take() {
            open.end(EndReason::Removed);
        }
        self.forget(doc).await
    }

    async fn forget(&self, doc: &DocId) -> Result<(), DocRefusal> {
        self.ports.log.drop_doc(doc).await.map_err(|error| {
            tracing::warn!(%doc, ?error, "a deleted document's log was not dropped");
            DocRefusal::Unavailable
        })
    }

    pub async fn tick(self: &Arc<Self>) {
        let tended = self.all().into_iter().map(|(doc, slot)| {
            let live = self.clone();
            tokio::spawn(async move { live.tend(&doc, &slot).await })
        });
        finish(tended.collect()).await;
        self.slots().retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot
                    .session
                    .try_lock()
                    .is_ok_and(|session| session.is_some())
        });
    }

    async fn tend(&self, doc: &DocId, slot: &Slot) {
        let Ok(_one_at_a_time) = slot.tending.try_lock() else {
            return;
        };
        {
            let mut session = slot.session.lock().await;
            let Some(open) = session.as_mut() else {
                return;
            };
            open.tend().await;
            if open.is_over() {
                *session = None;
                return;
            }
        }
        if let Err(refusal) = self.settle(doc, slot).await {
            tracing::warn!(%doc, ?refusal, "a version is still owed");
        }
    }

    pub async fn recover(self: &Arc<Self>) -> Result<(), DocRefusal> {
        let mut after = None;
        loop {
            let page = self.ports.log.docs(after.as_ref(), RECOVERY_PAGE).await;
            let page = page.map_err(|error| {
                tracing::warn!(?error, "the live documents could not be listed");
                DocRefusal::Unavailable
            })?;
            let Some(last) = page.last() else {
                return Ok(());
            };
            after = Some(last.doc.clone());
            let recovered = page.into_iter().map(|logged| {
                let live = self.clone();
                tokio::spawn(async move {
                    if let Err(refusal) = live.recover_one(&logged).await {
                        let doc = &logged.doc;
                        tracing::warn!(%doc, ?refusal, "a live document was not recovered");
                    }
                })
            });
            finish(recovered.collect()).await;
        }
    }

    async fn recover_one(&self, logged: &LoggedDoc) -> Result<(), DocRefusal> {
        let LoggedDoc { doc, unsettled } = logged;
        if self.ports.versions.newest(doc).await == Err(VersionRefusal::Gone) {
            return self.forget(doc).await;
        }
        if *unsettled {
            let slot = self.slot(doc);
            opened(&self.ports, doc, &mut *slot.session.lock().await).await?;
            self.tend(doc, &slot).await;
        }
        Ok(())
    }

    async fn settle(&self, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
        let _one_at_a_time = slot.settling.lock().await;
        loop {
            let next = slot
                .session
                .lock()
                .await
                .as_ref()
                .and_then(|session| Some((session.number(), session.next_owed()?)));
            let Some((number, mut next)) = next else {
                return Ok(());
            };
            let seq = next.seq;
            let versions = &self.ports.versions;
            let mut recorded = versions.record(doc, next.clone()).await;
            if recorded == Err(VersionRefusal::MovedOn) {
                next.base = versions.newest(doc).await?.version;
                recorded = versions.record(doc, next).await;
            }
            let version = match recorded {
                Ok(version) => Some(version),
                Err(VersionRefusal::Capped) => None,
                Err(VersionRefusal::Gone) => {
                    self.removed(doc).await?;
                    return Err(DocRefusal::NotFound);
                }
                Err(refusal) => return Err(refusal.into()),
            };
            let mut session = slot.session.lock().await;
            let same = session
                .as_mut()
                .filter(|session| session.number() == number);
            let same = same.ok_or(DocRefusal::Ended)?;
            match version {
                Some(version) => same.made(seq, version).await?,
                None => {
                    same.capped().await?;
                    return Err(DocRefusal::VersionCap);
                }
            }
        }
    }
}
