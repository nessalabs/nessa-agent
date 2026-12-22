use super::connection::{LiveEvents, Piece};
use super::ports::{AccessAsk, DocPorts, LoggedDoc, VersionRefusal};
use super::session::{may, Session};
use crate::domain::{Caller, ConnectionEnd, DocId, DocRefusal, PersonId, RequestId, WriterId};
use nessa_docs_core::edits::TextEdit;
use nessa_docs_core::saved_log::EndReason;
use nessa_timer::clock;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::task::JoinHandle;

const RECOVERY_PAGE: usize = 128;
const PAGE_WAIT: Duration = Duration::from_secs(5);
pub(super) const LOOK_AGAIN_MS: u64 = 60_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentEdit {
    pub caller: Caller,
    pub request: RequestId,
    pub edits: Vec<TextEdit>,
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
    look: Mutex<Option<Look>>,
}

#[derive(Clone, Copy)]
struct Look {
    at_ms: u64,
    unsettled: bool,
}

impl Slot {
    fn look(&self) -> MutexGuard<'_, Option<Look>> {
        self.look.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn look_again(&self, now_ms: u64, unsettled: bool) {
        let at_ms = now_ms.saturating_add(LOOK_AGAIN_MS);
        *self.look() = Some(Look { at_ms, unsettled });
    }

    fn finished(&self) {
        *self.look() = None;
    }
}

pub struct LiveDocs {
    ports: DocPorts,
    slots: Mutex<HashMap<DocId, Arc<Slot>>>,
}

async fn opened<'a>(
    ports: &DocPorts,
    doc: &DocId,
    slot: &Slot,
    session: &'a mut Option<Session>,
) -> Result<&'a mut Session, DocRefusal> {
    if session.as_mut().is_some_and(|open| open.ready().is_err()) {
        *session = None;
    }
    match session {
        Some(open) => Ok(open),
        None => {
            slot.look_again(ports.clock.now_ms(), true);
            let open = Session::open(ports, doc).await;
            if let Err(DocRefusal::NotFound | DocRefusal::NotADocument) = &open {
                slot.finished();
            }
            Ok(session.insert(open?))
        }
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

    async fn may(&self, doc: &DocId, by: &Caller, ask: AccessAsk) -> Result<bool, DocRefusal> {
        may(&self.ports, doc, by, ask).await
    }

    pub async fn join(
        &self,
        doc: &DocId,
        caller: Caller,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        if !self.may(doc, &caller, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &slot, &mut session).await?;
        let joined = session.join(caller, have).await?;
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
        if !self.may(doc, &edit.caller, AccessAsk::Write).await? {
            let reads = self.may(doc, &edit.caller, AccessAsk::Read).await?;
            return Err(if reads {
                DocRefusal::ReadOnly
            } else {
                DocRefusal::NotFound
            });
        }
        let slot = self.slot(doc);
        opened(&self.ports, doc, &slot, &mut *slot.session.lock().await).await?;
        match self.settle(doc, &slot).await {
            Ok(()) | Err(DocRefusal::VersionCap) => {}
            Err(refusal) => return Err(refusal),
        }
        {
            let mut session = slot.session.lock().await;
            let session = opened(&self.ports, doc, &slot, &mut session).await?;
            session.edit(edit).await?;
        }
        match self.settle(doc, &slot).await {
            Ok(()) | Err(DocRefusal::VersionCap) => {}
            Err(refusal) => return Err(refusal),
        }
        let mut session = slot.session.lock().await;
        let session = opened(&self.ports, doc, &slot, &mut session).await?;
        match session.receipt(&edit.caller.author, &edit.request).await? {
            Some(receipt) => receipt.version.ok_or(DocRefusal::SavedWithoutVersion),
            None => Ok(session.version()),
        }
    }

    pub async fn text(&self, doc: &DocId) -> Result<String, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        Ok(opened(&self.ports, doc, &slot, &mut session).await?.text())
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
        self.forget(doc, &slot).await
    }

    async fn forget(&self, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
        if let Err(error) = self.ports.log.drop_doc(doc).await {
            tracing::warn!(%doc, ?error, "a deleted document's log was not dropped");
            slot.look_again(self.ports.clock.now_ms(), false);
            return Err(DocRefusal::Unavailable);
        }
        slot.finished();
        Ok(())
    }

    pub async fn tick(self: &Arc<Self>) {
        finish(self.start_tick()).await;
    }

    pub(super) fn start_tick(self: &Arc<Self>) -> Vec<JoinHandle<()>> {
        self.slots().retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot.look().is_some()
                || slot
                    .session
                    .try_lock()
                    .is_ok_and(|session| session.is_some())
        });
        self.start_tending(self.all())
    }

    fn start_tending(self: &Arc<Self>, slots: Vec<(DocId, Arc<Slot>)>) -> Vec<JoinHandle<()>> {
        let tended = slots.into_iter().map(|(doc, slot)| {
            let live = self.clone();
            tokio::spawn(async move { live.tend(&doc, &slot).await })
        });
        tended.collect()
    }

    async fn tend(&self, doc: &DocId, slot: &Slot) {
        let Ok(_one_at_a_time) = slot.tending.try_lock() else {
            return;
        };
        {
            let mut session = slot.session.lock().await;
            if session.is_none() {
                self.look(doc, slot, &mut session).await;
            }
            let Some(open) = session.as_mut() else {
                return;
            };
            open.tend().await;
            if let Some(reason) = open.ended() {
                *session = None;
                match reason {
                    EndReason::Reload => {}
                    EndReason::Idle => slot.finished(),
                    EndReason::Removed => {
                        let _looked_at_again = self.forget(doc, slot).await;
                    }
                }
                return;
            }
        }
        if let Err(refusal) = self.settle(doc, slot).await {
            tracing::warn!(%doc, ?refusal, "a version is still owed");
        }
    }

    async fn look(&self, doc: &DocId, slot: &Slot, session: &mut Option<Session>) {
        let now = self.ports.clock.now_ms();
        let Some(Look { at_ms, unsettled }) = *slot.look() else {
            return;
        };
        if at_ms > now {
            return;
        }
        let looked = match self.ports.versions.left(doc).await {
            Ok(_) if unsettled => opened(&self.ports, doc, slot, session).await.map(|_| ()),
            Ok(_) => {
                slot.finished();
                Ok(())
            }
            Err(VersionRefusal::Gone) => self.forget(doc, slot).await,
            Err(refusal) => {
                slot.look_again(now, unsettled);
                Err(refusal.into())
            }
        };
        if let Err(refusal) = looked {
            tracing::warn!(%doc, ?refusal, "a live document could not be looked at");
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
            let slots = page.into_iter().map(|LoggedDoc { doc, unsettled }| {
                let slot = self.slot(&doc);
                let mut look = slot.look();
                let known = look.is_some_and(|look| look.unsettled);
                *look = Some(Look {
                    at_ms: 0,
                    unsettled: unsettled || known,
                });
                drop(look);
                (doc, slot)
            });
            let tended = finish(self.start_tending(slots.collect()));
            if clock::timeout(PAGE_WAIT, tended).await.is_err() {
                tracing::warn!("a live document is still being recovered");
            }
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
