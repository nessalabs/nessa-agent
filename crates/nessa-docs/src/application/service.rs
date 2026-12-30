use super::cell_worker::CellWorker;
use super::merge::{HostedDoc, HostedMerge};
use super::ports::{AccessAsk, DocCheckpoints, DocPorts, LiveEvents, LoggedDoc, VersionRefusal};
use super::session::{receipt, Session};
use crate::domain::{
    Author, Caller, CheckpointPolicy, ConnectionEnd, DocId, DocRefusal, PersonId, Request,
    ThreadId, WriterId,
};
use nessa_docs_core::edits::TextEdit;
use nessa_sync::shared_log::application::{Carry, CarryProblem, MergeProblem, Outside as Whose};
use nessa_sync::shared_log::domain::Piece;
use nessa_timer::clock::{self, Instant};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{broadcast, Semaphore};
use tokio::task::JoinHandle;

const RECOVERY_PAGE: usize = 128;
const MADE_WAITING: usize = 256;
const TEND_CONCURRENCY: usize = 32;
const PAGE_WAIT: Duration = Duration::from_secs(5);
pub(super) const LOOK_AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Save {
    pub author: Author,
    pub request: Request,
    pub new: NewText,
    pub thread: Option<ThreadId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NewText {
    Edits(Vec<TextEdit>),
    Whole { base: u32, text: String },
    Replacement { base: u32, text: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outside {
    Person(PersonId),
    Several {
        person: PersonId,
        room: Option<Vec<u8>>,
    },
}

impl Outside {
    pub(super) fn person(&self) -> &PersonId {
        match self {
            Self::Person(person) | Self::Several { person, .. } => person,
        }
    }

    pub(super) fn whose(&self) -> Whose<PersonId> {
        match self {
            Self::Person(person) => Whose::One(person.clone()),
            Self::Several { .. } => Whose::Several,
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

pub const MAX_KEPT_NUMBERS: usize = 8;

pub type RoomCarry = Carry<HostedMerge>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeptDoc {
    pub can_write: bool,
    pub writers: Vec<WriterId>,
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
    at: Instant,
    unsettled: bool,
}

impl Slot {
    fn look(&self) -> MutexGuard<'_, Option<Look>> {
        self.look.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn look_from(&self, at: Instant, unsettled: bool) {
        let mut look = self.look();
        let known = look.is_some_and(|look| look.unsettled);
        *look = Some(Look {
            at,
            unsettled: unsettled || known,
        });
    }

    fn look_again(&self, unsettled: bool) {
        self.look_from(clock::now() + LOOK_AGAIN, unsettled);
    }

    fn finished(&self) {
        *self.look() = None;
    }

    fn needs_tick(&self, now: Instant) -> bool {
        match self.session.try_lock() {
            Ok(session) if session.is_none() => self.look().is_some_and(|look| look.at <= now),
            Ok(_) | Err(_) => true,
        }
    }
}

#[derive(Default)]
struct TickState {
    pending: HashMap<DocId, Arc<Slot>>,
    workers: usize,
}

pub struct LiveDocs {
    ports: DocPorts,
    cell_worker: Option<Arc<CellWorker>>,
    checkpoints: Option<(Arc<dyn DocCheckpoints>, CheckpointPolicy)>,
    slots: Mutex<HashMap<DocId, Arc<Slot>>>,
    made: broadcast::Sender<DocId>,
    tend_permits: Arc<Semaphore>,
    tick_state: Mutex<TickState>,
}

async fn forget(ports: &DocPorts, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
    slot.look_again(false);
    if let Err(error) = ports.log.drop_doc(doc).await {
        tracing::warn!(%doc, ?error, "a deleted document's log was not dropped");
        return Err(DocRefusal::Unavailable);
    }
    slot.finished();
    Ok(())
}

fn joined<'a>(
    session: &'a mut Option<Session>,
    live: &LiveId,
) -> Result<&'a mut Session, DocRefusal> {
    let open = session.as_mut().ok_or(DocRefusal::Ended)?;
    if open.ready().is_err() || !open.has(live.writer) {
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
            cell_worker: None,
            checkpoints: None,
            slots: Mutex::default(),
            made: broadcast::Sender::new(MADE_WAITING),
            tend_permits: Arc::new(Semaphore::new(TEND_CONCURRENCY)),
            tick_state: Mutex::default(),
        }
    }

    pub fn with_cell_worker(mut self, worker: Arc<CellWorker>) -> Self {
        self.cell_worker = Some(worker);
        self
    }

    pub fn with_checkpoints(
        mut self,
        checkpoints: Arc<dyn DocCheckpoints>,
        policy: CheckpointPolicy,
    ) -> Self {
        self.checkpoints = Some((checkpoints, policy));
        self
    }

    async fn opened<'a>(
        &self,
        doc: &DocId,
        slot: &Slot,
        session: &'a mut Option<Session>,
    ) -> Result<&'a mut Session, DocRefusal> {
        if session.as_mut().is_some_and(|open| open.ready().is_err()) {
            self.close(doc, slot, session).await?;
        }
        match session {
            Some(open) => Ok(open),
            None => {
                if let Some(worker) = &self.cell_worker {
                    if let Err(error) = worker.claim_room(doc).await {
                        tracing::warn!(%doc, ?error, "live document room lease not claimed");
                        return Err(DocRefusal::Unavailable);
                    }
                }
                match Session::open(&self.ports, doc, self.checkpoints.clone()).await {
                    Ok(open) => Ok(session.insert(open)),
                    Err(refusal) => {
                        if let Some(worker) = &self.cell_worker {
                            worker.release_room(doc).await;
                        }
                        if refusal == DocRefusal::NotFound {
                            forget(&self.ports, doc, slot).await?;
                        }
                        Err(refusal)
                    }
                }
            }
        }
    }

    async fn close(
        &self,
        doc: &DocId,
        slot: &Slot,
        session: &mut Option<Session>,
    ) -> Result<(), DocRefusal> {
        let ended = session.take().and_then(|open| open.ended());
        match ended {
            None => Ok(()),
            Some(ConnectionEnd::Idle) => {
                if let Some(worker) = &self.cell_worker {
                    worker.release_room(doc).await;
                }
                slot.finished();
                slot.look_again(false);
                Ok(())
            }
            Some(ConnectionEnd::Removed) => {
                if let Some(worker) = &self.cell_worker {
                    worker.release_room(doc).await;
                }
                forget(&self.ports, doc, slot).await?;
                Err(DocRefusal::NotFound)
            }
            Some(_) => {
                slot.look_again(true);
                Ok(())
            }
        }
    }

    pub fn versions_made(&self) -> broadcast::Receiver<DocId> {
        self.made.subscribe()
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
        let answer = self.ports.access.may(doc, by, ask).await;
        answer.ok_or(DocRefusal::Unavailable)
    }

    pub async fn join(
        &self,
        doc: &DocId,
        caller: Caller,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        self.enter(doc, caller, have, true).await
    }

    pub async fn join_unseen(
        &self,
        doc: &DocId,
        caller: Caller,
        have: Option<&[u8]>,
    ) -> Result<JoinedDoc, DocRefusal> {
        self.enter(doc, caller, have, false).await
    }

    async fn enter(
        &self,
        doc: &DocId,
        caller: Caller,
        have: Option<&[u8]>,
        is_seen: bool,
    ) -> Result<JoinedDoc, DocRefusal> {
        if !self.may(doc, &caller, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        let session = self.opened(doc, &slot, &mut session).await?;
        let joined = session.join(caller, have, is_seen).await?;
        Ok(JoinedDoc {
            live: LiveId {
                doc: doc.clone(),
                writer: joined.writer,
            },
            can_write: joined.can_write,
            head: joined.place,
            change: joined.lacking,
            events: joined.events,
        })
    }

    pub async fn keep(
        &self,
        doc: &DocId,
        caller: Caller,
        numbers: usize,
    ) -> Result<KeptDoc, DocRefusal> {
        if !self.may(doc, &caller, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let can_write = self.may(doc, &caller, AccessAsk::Write).await?;
        let mut writers = Vec::new();
        if can_write && numbers > 0 {
            let slot = self.slot(doc);
            {
                let mut session = slot.session.lock().await;
                let session = self.opened(doc, &slot, &mut session).await?;
                for _ in 0..numbers.min(MAX_KEPT_NUMBERS) {
                    writers.push(session.spare_writer(&caller.author.person).await?);
                }
            }
            self.tend(doc, &slot).await;
        }
        Ok(KeptDoc { can_write, writers })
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

    pub fn room_carry(&self) -> Result<RoomCarry, CarryProblem> {
        Carry::new(Arc::new(HostedMerge(self.ports.merge.clone())))
    }

    pub async fn read_with<T>(
        &self,
        live: &LiveId,
        read: impl FnOnce(&HostedDoc) -> Result<T, CarryProblem>,
    ) -> Result<Result<T, CarryProblem>, DocRefusal> {
        let slot = self.slot_of(live)?;
        let mut session = slot.session.lock().await;
        let session = joined(&mut session, live)?;
        let answer = read(session.document()?);
        if matches!(answer, Err(CarryProblem::Merge(MergeProblem::Broken))) {
            session.end(ConnectionEnd::Reload);
        }
        Ok(answer)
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

    pub async fn answered(
        &self,
        doc: &DocId,
        person: &PersonId,
        request: &Request,
    ) -> Result<Option<u32>, DocRefusal> {
        match receipt(&self.ports, doc, person, request).await? {
            Some(receipt) => match receipt.version {
                Some(version) => Ok(Some(version)),
                None => {
                    let version = self.versioned(doc, person, request, receipt.seq);
                    version.await.map(Some)
                }
            },
            None => Ok(None),
        }
    }

    pub async fn save(&self, doc: &DocId, save: &Save) -> Result<u32, DocRefusal> {
        self.make_ready(doc).await?;
        let taken = self.take(doc, save).await;
        self.finish(doc, save, taken).await
    }

    pub async fn make_ready(&self, doc: &DocId) -> Result<(), DocRefusal> {
        let slot = self.slot(doc);
        let has_owed = {
            let mut session = slot.session.lock().await;
            let session = self.opened(doc, &slot, &mut session).await?;
            session.next_owed().is_some()
        };
        if has_owed {
            self.settle_if_room(doc, &slot).await?;
        }
        Ok(())
    }

    pub async fn take(&self, doc: &DocId, save: &Save) -> Result<u64, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        let session = self.opened(doc, &slot, &mut session).await?;
        session.take_save(save).await
    }

    pub async fn finish(
        &self,
        doc: &DocId,
        save: &Save,
        taken: Result<u64, DocRefusal>,
    ) -> Result<u32, DocRefusal> {
        match taken {
            Ok(head) => {
                let person = &save.author.person;
                self.versioned(doc, person, &save.request, head).await
            }
            Err(refusal @ (DocRefusal::Stale | DocRefusal::Edit(_))) => {
                self.settle(doc, &self.slot(doc)).await?;
                Err(refusal)
            }
            Err(refusal) => Err(refusal),
        }
    }

    async fn versioned(
        &self,
        doc: &DocId,
        person: &PersonId,
        request: &Request,
        head: u64,
    ) -> Result<u32, DocRefusal> {
        const MAX_VERSION_ATTEMPTS: usize = 8;
        let slot = self.slot(doc);
        for _ in 0..MAX_VERSION_ATTEMPTS {
            self.settle_if_room(doc, &slot).await?;
            let mut session = slot.session.lock().await;
            let session = self.opened(doc, &slot, &mut session).await?;
            let receipt = receipt(&self.ports, doc, person, request).await?;
            let version = receipt.and_then(|receipt| receipt.version);
            if version.is_some() || !session.owes(head) {
                return version.ok_or(DocRefusal::SavedWithoutVersion);
            }
        }
        Err(DocRefusal::Unavailable)
    }

    async fn settle_if_room(&self, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
        match self.settle(doc, slot).await {
            Err(DocRefusal::NoRoom(_)) => Ok(()),
            settled => settled,
        }
    }

    pub async fn text(&self, doc: &DocId) -> Result<String, DocRefusal> {
        let slot = self.slot(doc);
        let mut session = slot.session.lock().await;
        self.opened(doc, &slot, &mut session).await?.text()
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
            open.end(ConnectionEnd::Removed);
        }
        forget(&self.ports, doc, &slot).await
    }

    pub async fn tick(self: &Arc<Self>) {
        finish(self.start_tending(self.due_slots())).await;
    }

    fn due_slots(&self) -> Vec<(DocId, Arc<Slot>)> {
        let now = clock::now();
        let mut slots = self.slots();
        slots.retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot.look().is_some()
                || slot
                    .session
                    .try_lock()
                    .is_ok_and(|session| session.is_some())
        });
        slots
            .iter()
            .filter(|(_, slot)| slot.needs_tick(now))
            .map(|(doc, slot)| (doc.clone(), slot.clone()))
            .collect()
    }

    pub(super) fn enqueue_tick(self: &Arc<Self>) {
        let due = self.due_slots();
        if due.is_empty() {
            return;
        }
        let to_spawn = {
            let mut state = self
                .tick_state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            for (doc, slot) in due {
                state.pending.insert(doc, slot);
            }
            let target = state.pending.len().min(TEND_CONCURRENCY);
            let spawn = target.saturating_sub(state.workers);
            state.workers += spawn;
            spawn
        };
        for _ in 0..to_spawn {
            let live = self.clone();
            tokio::spawn(async move {
                live.run_tick_worker().await;
            });
        }
    }

    async fn run_tick_worker(self: &Arc<Self>) {
        struct Guard<'a> {
            docs: &'a LiveDocs,
            armed: bool,
        }
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                if self.armed {
                    let mut state = self
                        .docs
                        .tick_state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    state.workers = state.workers.saturating_sub(1);
                }
            }
        }
        let mut guard = Guard {
            docs: self,
            armed: true,
        };
        loop {
            let next = {
                let mut state = self
                    .tick_state
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let popped = state
                    .pending
                    .keys()
                    .next()
                    .cloned()
                    .and_then(|doc| state.pending.remove(&doc).map(|slot| (doc, slot)));
                if popped.is_none() {
                    state.workers = state.workers.saturating_sub(1);
                    guard.armed = false;
                }
                popped
            };
            let Some((doc, slot)) = next else {
                return;
            };
            let Ok(_permit) = self.tend_permits.acquire().await else {
                return;
            };
            self.tend(&doc, &slot).await;
        }
    }

    fn start_tending(self: &Arc<Self>, slots: Vec<(DocId, Arc<Slot>)>) -> Vec<JoinHandle<()>> {
        if slots.is_empty() {
            return Vec::new();
        }
        let workers = slots.len().min(TEND_CONCURRENCY);
        let queue = Arc::new(Mutex::new(slots.into_iter()));
        (0..workers)
            .map(|_| {
                let live = self.clone();
                let queue = Arc::clone(&queue);
                tokio::spawn(async move {
                    loop {
                        let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                        let Some((doc, slot)) = next else {
                            return;
                        };
                        let Ok(_permit) = live.tend_permits.acquire().await else {
                            return;
                        };
                        live.tend(&doc, &slot).await;
                    }
                })
            })
            .collect()
    }

    async fn tend(&self, doc: &DocId, slot: &Slot) {
        {
            let Ok(_one_at_a_time) = slot.tending.try_lock() else {
                return;
            };
            let mut session = slot.session.lock().await;
            if session.is_none() {
                self.look(doc, slot, &mut session).await;
            }
            let Some(open) = session.as_mut() else {
                return;
            };
            open.tend().await;
            if open.ended().is_some() {
                let _looked_at_again = self.close(doc, slot, &mut session).await;
                return;
            }
        }
        let Ok(one_at_a_time) = slot.settling.try_lock() else {
            return;
        };
        if let Err(refusal) = self.settle_held(doc, slot, one_at_a_time).await {
            tracing::warn!(%doc, ?refusal, "a version is still owed");
        }
    }

    async fn look(&self, doc: &DocId, slot: &Slot, session: &mut Option<Session>) {
        let Some(Look { at, unsettled }) = *slot.look() else {
            return;
        };
        if at > clock::now() {
            return;
        }
        slot.look_again(unsettled);
        let looked = match self.ports.versions.left(doc).await {
            Ok(_) if unsettled => self.opened(doc, slot, session).await.map(|_| ()),
            Ok(_) => {
                slot.finished();
                Ok(())
            }
            Err(VersionRefusal::Gone) => forget(&self.ports, doc, slot).await,
            Err(refusal) => Err(refusal.into()),
        };
        if let Err(DocRefusal::NotADocument | DocRefusal::TooLarge) = looked {
            slot.finished();
        }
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
                slot.look_from(clock::now(), unsettled);
                (doc, slot)
            });
            let tended = finish(self.start_tending(slots.collect()));
            if clock::timeout(PAGE_WAIT, tended).await.is_err() {
                tracing::warn!("a live document is still being recovered");
            }
        }
    }

    async fn settle(&self, doc: &DocId, slot: &Slot) -> Result<(), DocRefusal> {
        let one_at_a_time = slot.settling.lock().await;
        self.settle_held(doc, slot, one_at_a_time).await
    }

    async fn settle_held(
        &self,
        doc: &DocId,
        slot: &Slot,
        _one_at_a_time: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<(), DocRefusal> {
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
                Ok(version) => Ok(version),
                Err(VersionRefusal::NoRoom(room)) => Err(room),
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
                Ok(version) => {
                    same.made(seq, version).await?;
                    let _nobody_listens = self.made.send(doc.clone());
                }
                Err(room) => {
                    same.capped(room).await?;
                    return Err(DocRefusal::NoRoom(room));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn idle_slot_with_future_look_is_skipped_by_tick() {
        let now = clock::now();
        let slot = Slot::default();
        assert!(!slot.needs_tick(now));

        slot.look_from(now + Duration::from_secs(30), false);
        assert!(!slot.needs_tick(now));
        assert!(slot.needs_tick(now + Duration::from_secs(30)));

        let _held = slot.session.lock().await;
        assert!(slot.needs_tick(now));
    }
}
