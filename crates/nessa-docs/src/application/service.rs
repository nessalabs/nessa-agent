use super::connection::LiveEvents;
use super::ports::{DocPorts, LoggedDoc, VersionRefusal};
use super::session::Session;
use crate::domain::{
    Author, ConnectionEnd, ConnectionId, DocId, DocRefusal, PersonId, RequestId, WriterId,
};
use nessa_docs_core::edits::TextEdit;
use nessa_docs_core::saved_log::EndReason;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const RECOVERY_PAGE: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentEdit {
    pub author: Author,
    pub request: RequestId,
    pub edits: Vec<TextEdit>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct LiveId {
    pub doc: DocId,
    pub connection: ConnectionId,
}

pub struct JoinedDoc {
    pub live: LiveId,
    pub writer: WriterId,
    pub can_write: bool,
    pub head: u64,
    pub change: Vec<u8>,
    pub events: LiveEvents,
}

#[derive(Default)]
struct Slot {
    session: tokio::sync::Mutex<Option<Session>>,
    settling: tokio::sync::Mutex<()>,
}

pub struct LiveDocs {
    ports: DocPorts,
    slots: Mutex<HashMap<DocId, Arc<Slot>>>,
    next_connection: AtomicU64,
}

async fn opened<'a>(
    ports: &DocPorts,
    doc: &DocId,
    session: &'a mut Option<Session>,
) -> Result<&'a mut Session, DocRefusal> {
    if session.as_ref().is_some_and(Session::is_over) {
        *session = None;
    }
    match session {
        Some(open) => Ok(open),
        None => Ok(session.insert(Session::open(ports, doc).await?)),
    }
}

fn joined(
    session: &mut Option<Session>,
    connection: ConnectionId,
) -> Result<&mut Session, DocRefusal> {
    let open = session.as_mut().filter(|session| session.has(connection));
    open.ok_or(DocRefusal::Ended)
}

impl LiveDocs {
    pub fn new(ports: DocPorts) -> Self {
        Self {
            ports,
            slots: Mutex::default(),
            next_connection: AtomicU64::new(1),
        }
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<DocId, Arc<Slot>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn slot(&self, doc: &DocId) -> Arc<Slot> {
        self.slots().entry(doc.clone()).or_default().clone()
    }

    fn slot_of(&self, live: &LiveId) -> Result<Arc<Slot>, DocRefusal> {
        self.slots()
            .get(&live.doc)
            .cloned()
            .ok_or(DocRefusal::Ended)
    }

    fn all(&self) -> Vec<(DocId, Arc<Slot>)> {
        let slots = self.slots();
        slots
            .iter()
            .map(|(doc, slot)| (doc.clone(), slot.clone()))
            .collect()
    }

    pub async fn join(
        &self,
        doc: &DocId,
        author: Author,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &mut session).await?;
        let connection = ConnectionId::new(self.next_connection.fetch_add(1, Ordering::Relaxed));
        let joined = session.join(connection, author, have).await?;
        Ok(JoinedDoc {
            live: LiveId {
                doc: doc.clone(),
                connection,
            },
            writer: joined.writer,
            can_write: joined.can_write,
            head: joined.head,
            change: joined.change,
            events: joined.events,
        })
    }

    pub async fn change(&self, live: &LiveId, piece: &[u8], more: bool) -> Result<u64, DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        let session = joined(&mut session, live.connection)?;
        match session.add_piece(live.connection, piece, more)? {
            Some(change) => session.change(live.connection, &change).await,
            None => Ok(session.head()),
        }
    }

    pub async fn presence(&self, live: &LiveId, data: Option<Vec<u8>>) -> Result<(), DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        joined(&mut session, live.connection)?.presence(live.connection, data)
    }

    pub async fn done(&self, live: &LiveId) -> Result<u32, DocRefusal> {
        let slot = self.slot_of(live)?;
        {
            let mut session = slot.session.lock().await;
            let session = joined(&mut session, live.connection)?;
            session.done(live.connection).await?;
        }
        self.settle(&live.doc, &slot).await?;
        let session = slot.session.lock().await;
        session
            .as_ref()
            .map(Session::version)
            .ok_or(DocRefusal::Ended)
    }

    pub async fn leave(&self, live: &LiveId) {
        let Ok(slot) = self.slot_of(live) else {
            return;
        };
        if let Some(session) = slot.session.lock().await.as_mut() {
            session.disconnect(live.connection, ConnectionEnd::Left);
        }
        self.tend(&live.doc, &slot).await;
    }

    pub async fn edit(&self, doc: &DocId, edit: &AgentEdit) -> Result<u32, DocRefusal> {
        let slot = self.slot(doc);
        opened(&self.ports, doc, &mut *slot.session.lock().await).await?;
        self.settle(doc, &slot).await?;
        {
            let mut session = slot.session.lock().await;
            let session = opened(&self.ports, doc, &mut session).await?;
            session.edit(edit).await?;
        }
        self.settle(doc, &slot).await?;
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &mut session).await?;
        match session.receipt(&edit.author, &edit.request).await? {
            Some(receipt) => receipt.version.ok_or(DocRefusal::Unavailable),
            None => Ok(session.version()),
        }
    }

    pub async fn text(&self, doc: &DocId) -> Result<String, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        Ok(opened(&self.ports, doc, &mut session).await?.text())
    }

    pub async fn access_changed(&self, doc: Option<&DocId>, person: Option<&PersonId>) {
        for (open, slot) in self.all() {
            if doc.is_none_or(|doc| *doc == open) {
                if let Some(session) = slot.session.lock().await.as_mut() {
                    session.access_changed(person).await;
                }
            }
        }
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

    pub async fn tick(&self) {
        for (doc, slot) in self.all() {
            self.tend(&doc, &slot).await;
        }
        self.slots().retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot
                    .session
                    .try_lock()
                    .is_ok_and(|session| session.is_some())
        });
    }

    async fn tend(&self, doc: &DocId, slot: &Slot) {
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

    pub async fn recover(&self) -> Result<(), DocRefusal> {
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
            for logged in page {
                self.recover_one(&logged).await;
            }
        }
    }

    async fn recover_one(&self, logged: &LoggedDoc) {
        let LoggedDoc { doc, unsettled } = logged;
        if *unsettled {
            let slot = self.slot(doc);
            let opened = opened(&self.ports, doc, &mut *slot.session.lock().await)
                .await
                .map(|_| ());
            match opened {
                Ok(()) => self.tend(doc, &slot).await,
                Err(refusal) => tracing::warn!(%doc, ?refusal, "a version is still owed"),
            }
        } else if self.ports.versions.newest(doc).await == Err(VersionRefusal::Gone) {
            let _told_in_the_log = self.forget(doc).await;
        }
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
                Err(VersionRefusal::Gone) => {
                    self.removed(doc).await?;
                    return Err(DocRefusal::NotFound);
                }
                other => other?,
            };
            let mut session = slot.session.lock().await;
            let same = session
                .as_mut()
                .filter(|session| session.number() == number);
            same.ok_or(DocRefusal::Ended)?.made(seq, version).await?;
        }
    }
}
