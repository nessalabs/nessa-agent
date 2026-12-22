use super::connection::{Connection, LiveEvent, LiveEvents, Piece};
use super::ports::{
    AccessAsk, DocLogError, DocPorts, LogEntry, MergeRefusal, MergedDoc, NewVersion, NewestVersion,
    OwedRecord, Receipt, SavedChange, VersionRefusal, VersionsLeft,
};
use super::service::{AgentEdit, Outside, OutsidePresence, LOOK_AGAIN};
use crate::domain::{
    Author, AuthorKind, Caller, ConnectionEnd, DocId, DocRefusal, PersonId, RequestId,
    SessionNumber, WriterId,
};
use nessa_docs_core::admission::{
    adds_only_as, copy_is_due, fits, is_outside, splice_growth, state_fits, state_growth,
    MAX_CONNECTIONS, MAX_NEW_OUTSIDE_WRITERS, MAX_OUTSIDE_SHOWN, MAX_PRESENCE_BYTES,
};
use nessa_docs_core::edits::{locate, replacement, Splice};
use nessa_docs_core::saved_log::{
    EndReason, LogWrite, OwedVersion, SavedLog, StepRefusal, VersionBy,
};
use nessa_docs_core::version_timer::VersionTimer;
use nessa_timer::clock::{self, Instant};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

const OUTSIDE_SURFACE: &str = "nessa_page";

#[derive(Clone)]
struct Written {
    seq: u64,
    at_ms: u64,
    author: Option<Author>,
}

#[derive(Clone, Copy)]
struct Sizes {
    text: usize,
    state: usize,
}

struct Owed {
    version: NewVersion,
    written: Vec<Written>,
}

pub(super) struct Session {
    ports: DocPorts,
    doc: DocId,
    number: SessionNumber,
    writer: WriterId,
    log: SavedLog,
    timer: VersionTimer,
    merged: Box<dyn MergedDoc>,
    version: u32,
    owed: Vec<Owed>,
    unversioned: Vec<Written>,
    holders: HashMap<WriterId, PersonId>,
    connections: BTreeMap<WriterId, Connection>,
    text_bytes: usize,
    state_bytes: usize,
    without_room: bool,
    access_asked: Instant,
    log_changes: u64,
    log_bytes: u64,
}

pub(super) struct Joined {
    pub(super) writer: WriterId,
    pub(super) can_write: bool,
    pub(super) head: u64,
    pub(super) change: Vec<u8>,
    pub(super) events: LiveEvents,
}

const EMPTIED: &str = "\n";

fn kept_text(text: &str) -> &str {
    if text.is_empty() {
        EMPTIED
    } else {
        text
    }
}

impl From<StepRefusal> for DocRefusal {
    fn from(refusal: StepRefusal) -> Self {
        match refusal {
            StepRefusal::Ended(_) | StepRefusal::Interrupted => Self::Ended,
            StepRefusal::OwedFull => Self::Unavailable,
            StepRefusal::LogFull => Self::TooLarge,
        }
    }
}

impl From<VersionRefusal> for DocRefusal {
    fn from(refusal: VersionRefusal) -> Self {
        match refusal {
            VersionRefusal::Gone => Self::NotFound,
            VersionRefusal::NotADocument => Self::NotADocument,
            VersionRefusal::Capped => Self::VersionCap,
            VersionRefusal::MovedOn | VersionRefusal::Unavailable => Self::Unavailable,
        }
    }
}

fn presence_fits(data: Option<&[u8]>) -> bool {
    data.is_none_or(|data| data.len() <= MAX_PRESENCE_BYTES)
}

pub(super) async fn may(
    ports: &DocPorts,
    doc: &DocId,
    caller: &Caller,
    ask: AccessAsk,
) -> Result<bool, DocRefusal> {
    let answer = ports.access.may(doc, caller, ask).await;
    answer.ok_or(DocRefusal::Unavailable)
}

impl Session {
    pub(super) async fn open(ports: &DocPorts, doc: &DocId) -> Result<Self, DocRefusal> {
        ports.versions.newest(doc).await?;
        let claimed = ports.log.claim(doc).await.map_err(|error| {
            tracing::warn!(%doc, ?error, "a live document could not be opened");
            match error {
                DocLogError::Gone => DocRefusal::NotFound,
                _ => DocRefusal::Unavailable,
            }
        })?;
        let unreadable = |detail: &str| {
            tracing::error!(%doc, detail, "a live document's log cannot be read");
            DocRefusal::Unavailable
        };
        let owed = claimed.owed.iter().map(|record| record.owed);
        let log = SavedLog::opened(
            claimed.head,
            claimed
                .owed
                .first()
                .map_or(claimed.versioned, |one| one.after),
            claimed.versioned,
            claimed.copied,
            owed,
        )
        .ok_or_else(|| unreadable("its numbers do not agree"))?;
        let merged = ports.merge.open(claimed.writer);
        let mut session = Self {
            ports: ports.clone(),
            doc: doc.clone(),
            number: claimed.session,
            writer: claimed.writer,
            log,
            timer: VersionTimer::since(None),
            merged: merged.map_err(|_| unreadable("it cannot be merged"))?,
            version: claimed.version,
            owed: Vec::new(),
            unversioned: Vec::new(),
            holders: HashMap::new(),
            connections: BTreeMap::new(),
            text_bytes: 0,
            state_bytes: 0,
            without_room: false,
            access_asked: clock::now(),
            log_changes: 0,
            log_bytes: 0,
        };
        session
            .replay(claimed.changes, &claimed.owed)
            .map_err(|_| unreadable("a change in it cannot be merged"))?;
        session.follow_newest().await?;
        Ok(session)
    }

    fn replay(
        &mut self,
        changes: Vec<SavedChange>,
        owed: &[OwedRecord],
    ) -> Result<(), MergeRefusal> {
        let mut owed = owed.iter().peekable();
        for saved in changes {
            if !saved.change.is_empty() {
                self.merged.merge(&saved.change)?;
            }
            if saved.seq > self.log.copied() {
                self.count(saved.change.len());
            }
            self.unversioned.push(Written {
                seq: saved.seq,
                at_ms: saved.at_ms,
                author: saved.author,
            });
            while let Some(record) = owed.next_if(|record| record.owed.seq == saved.seq) {
                self.unversioned
                    .retain(|written| written.seq > record.after);
                let text = self.merged.text().into();
                self.owe(record.owed, text, record.at_ms);
            }
        }
        if owed.next().is_some() {
            return Err(MergeRefusal::Broken);
        }
        let versioned = self.log.versioned();
        self.unversioned.retain(|written| written.seq > versioned);
        self.start_timer();
        self.text_bytes = self.merged.text().len();
        self.state_bytes = self.merged.lacking(None)?.len();
        Ok(())
    }

    async fn follow_newest(&mut self) -> Result<(), DocRefusal> {
        if !self.log.is_settled() {
            return Ok(());
        }
        let newest = self.newest().await?;
        self.take_version(newest).await
    }

    async fn newest(&mut self) -> Result<NewestVersion, DocRefusal> {
        let newest = self.ports.versions.newest(&self.doc).await;
        self.unless_gone(newest)
    }

    async fn left(&mut self) -> Result<VersionsLeft, DocRefusal> {
        let left = self.ports.versions.left(&self.doc).await;
        self.unless_gone(left)
    }

    fn unless_gone<T>(&mut self, answer: Result<T, VersionRefusal>) -> Result<T, DocRefusal> {
        if matches!(answer, Err(VersionRefusal::Gone)) {
            self.end(EndReason::Removed);
        }
        Ok(answer?)
    }

    pub(super) fn owes(&self, seq: u64) -> bool {
        self.owed.iter().any(|owed| owed.version.seq >= seq)
    }

    async fn take_version(&mut self, newest: NewestVersion) -> Result<(), DocRefusal> {
        let NewestVersion { version, text } = newest;
        if version <= self.version || !self.log.is_settled() {
            return Ok(());
        }
        if !fits(0, text.len(), self.ports.document_bytes) {
            return Err(DocRefusal::TooLarge);
        }
        let splice = replacement(&self.merged.text(), &text);
        self.make_room_to_splice(splice.as_slice())?;
        let Some(write) = self.log.take_version(splice.is_some())? else {
            return Ok(());
        };
        let change = self.merged.splice(splice.as_slice());
        let change = change.map_err(|refusal| self.refuse(refusal))?;
        self.save(write, change, None, None, Some(version)).await?;
        self.text_bytes = text.len();
        self.version = version;
        if write.adds {
            self.disconnect_all(ConnectionEnd::Reload);
        }
        Ok(())
    }

    fn count(&mut self, bytes: usize) {
        self.log_changes += 1;
        self.log_bytes = self.log_bytes.saturating_add(bytes as u64);
    }

    pub(super) fn has(&self, connection: WriterId) -> bool {
        self.connections.contains_key(&connection)
    }

    pub(super) fn ended(&self) -> Option<EndReason> {
        self.log.ended()
    }

    pub(super) fn text(&self) -> String {
        self.merged.text()
    }

    pub(super) fn number(&self) -> SessionNumber {
        self.number
    }

    pub(super) fn end(&mut self, reason: EndReason) {
        let told = match self.log.end(reason) {
            EndReason::Removed => ConnectionEnd::Removed,
            EndReason::Reload | EndReason::Idle => ConnectionEnd::Reload,
        };
        self.disconnect_all(told);
    }

    fn disconnect_all(&mut self, reason: ConnectionEnd) {
        for connection in std::mem::take(&mut self.connections).into_values() {
            connection.end(reason);
        }
    }

    pub(super) fn ready(&mut self) -> Result<(), DocRefusal> {
        let ready = self.log.ready();
        if ready == Err(StepRefusal::Interrupted) {
            self.end(EndReason::Reload);
        }
        Ok(ready?)
    }

    async fn may(&self, caller: &Caller, ask: AccessAsk) -> Result<bool, DocRefusal> {
        may(&self.ports, &self.doc, caller, ask).await
    }

    fn fail(&mut self, error: &DocLogError) -> DocRefusal {
        tracing::warn!(doc = %self.doc, ?error, "a live document's save was not confirmed");
        match error {
            DocLogError::Gone => {
                self.end(EndReason::Removed);
                DocRefusal::NotFound
            }
            _ => {
                self.end(EndReason::Reload);
                DocRefusal::Ended
            }
        }
    }

    pub(super) async fn join(
        &mut self,
        caller: Caller,
        have: Option<&[u8]>,
        is_seen: bool,
    ) -> Result<Joined, DocRefusal> {
        self.sweep();
        if !self.may(&caller, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let can_write = self.may(&caller, AccessAsk::Write).await?;
        if self.connections.len() >= MAX_CONNECTIONS {
            return Err(DocRefusal::Full);
        }
        self.follow_newest().await?;
        let change = self.merged.lacking(have);
        let change = change.map_err(|refusal| self.refuse(refusal))?;
        let log = self.ports.log.clone();
        let person = caller.author.person.clone();
        let writer = log.new_writer(&self.doc, self.number, &person).await;
        let writer = writer.map_err(|error| self.fail(&error))?;
        self.holders.insert(writer, person);
        let (mut connection, events) = Connection::open(caller, writer, can_write);
        connection.is_seen = is_seen;
        if is_seen {
            self.tell(&connection.here(), None);
        }
        for other in self.connections.values().filter(|other| other.is_seen) {
            connection.send(other.here());
        }
        self.connections.insert(writer, connection);
        Ok(Joined {
            writer,
            can_write,
            head: self.log.head(),
            change,
            events,
        })
    }

    fn refuse(&mut self, refusal: MergeRefusal) -> DocRefusal {
        match refusal {
            MergeRefusal::Malformed | MergeRefusal::OtherContent => DocRefusal::InvalidChange,
            MergeRefusal::MissingChanges => DocRefusal::MissingChanges,
            MergeRefusal::Broken => {
                tracing::error!(doc = %self.doc, "a change broke the live document");
                self.end(EndReason::Reload);
                DocRefusal::Ended
            }
        }
    }

    async fn writer(&mut self, id: WriterId) -> Result<Author, DocRefusal> {
        self.ready()?;
        let connection = self.connections.get(&id).ok_or(DocRefusal::Ended)?;
        let caller = connection.caller.clone();
        if !connection.can_write {
            return Err(DocRefusal::ReadOnly);
        }
        if !self.may(&caller, AccessAsk::Write).await? {
            self.ask_again(id).await;
            return Err(DocRefusal::ReadOnly);
        }
        Ok(caller.author)
    }

    pub(super) fn add_piece(
        &mut self,
        id: WriterId,
        piece: Piece<'_>,
    ) -> Result<Option<Vec<u8>>, DocRefusal> {
        let connection = self.connections.get_mut(&id).ok_or(DocRefusal::Ended)?;
        if !connection.can_write {
            return Err(DocRefusal::ReadOnly);
        }
        connection.pieces.add(piece, self.ports.document_bytes)
    }

    pub(super) async fn change(
        &mut self,
        id: WriterId,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        let author = self.writer(id).await?;
        let inspected = self.merged.inspect(change);
        let inspected = inspected.map_err(|refusal| self.refuse(refusal))?;
        for writer in &inspected.writers {
            self.may_add_as(&author.person, *writer).await?;
        }
        self.admit(id, change, inspected.added_bytes).await?;
        self.take(id, author, change).await
    }

    async fn admit(
        &mut self,
        id: WriterId,
        change: &[u8],
        added_bytes: usize,
    ) -> Result<(), DocRefusal> {
        self.follow_newest().await?;
        if !self.has(id) {
            return Err(DocRefusal::Ended);
        }
        let growth = state_growth(change.len());
        self.make_room(added_bytes, growth, |trial| trial.merge(change))
    }

    async fn take(
        &mut self,
        id: WriterId,
        author: Author,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        let delta = self.merged.merge(change);
        let Some(delta) = delta.map_err(|refusal| self.refuse(refusal))? else {
            return Ok(None);
        };
        let write = self.log.change()?;
        let saved = self.save(write, Some(delta.clone()), Some(author.clone()), None, None);
        let at_ms = saved.await?;
        self.typed(write.head, &author, at_ms);
        self.show(write.head, delta, &author, Some(id));
        Ok(Some(write.head))
    }

    pub(super) async fn carry(
        &mut self,
        id: WriterId,
        outside: &Outside,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        self.writer(id).await?;
        let inspected = self.merged.inspect(change);
        let inspected = inspected.map_err(|refusal| self.refuse(refusal))?;
        let mut unknown = Vec::new();
        for writer in inspected.writers {
            if !is_outside(writer.get()) {
                return Err(DocRefusal::InvalidChange);
            }
            match (outside, self.holder(writer).await?) {
                (Outside::Several(_), _) => {}
                (Outside::Person(_), None) => unknown.push(writer),
                (Outside::Person(person), Some(holder)) if *person == holder => {}
                (Outside::Person(_), Some(_)) => return Err(DocRefusal::InvalidChange),
            }
        }
        self.admit(id, change, inspected.added_bytes).await?;
        if let Outside::Person(person) = outside {
            self.hold_outside(person, &unknown).await?;
        }
        let author = Author {
            kind: AuthorKind::Outside,
            person: outside.person().clone(),
            surface: OUTSIDE_SURFACE.into(),
        };
        self.take(id, author, change).await
    }

    async fn hold_outside(
        &mut self,
        person: &PersonId,
        writers: &[WriterId],
    ) -> Result<(), DocRefusal> {
        if writers.len() > MAX_NEW_OUTSIDE_WRITERS {
            return Err(DocRefusal::InvalidChange);
        }
        for writer in writers {
            let log = self.ports.log.clone();
            let held = log.hold_outside_writer(&self.doc, self.number, *writer, person);
            let holder = held.await.map_err(|error| self.fail(&error))?;
            let is_theirs = holder == *person;
            self.holders.insert(*writer, holder);
            if !is_theirs {
                return Err(DocRefusal::InvalidChange);
            }
        }
        Ok(())
    }

    pub(super) fn lacking(&mut self, have: &[u8]) -> Result<Vec<u8>, DocRefusal> {
        let lacking = self.merged.lacking(Some(have));
        lacking.map_err(|refusal| self.refuse(refusal))
    }

    async fn holder(&mut self, writer: WriterId) -> Result<Option<PersonId>, DocRefusal> {
        if !self.holders.contains_key(&writer) {
            let holder = self.ports.log.holder(&self.doc, writer).await;
            if let Some(holder) = holder.map_err(|_| DocRefusal::Unavailable)? {
                self.holders.insert(writer, holder);
            }
        }
        Ok(self.holders.get(&writer).cloned())
    }

    async fn may_add_as(&mut self, person: &PersonId, writer: WriterId) -> Result<(), DocRefusal> {
        let holder = self.holder(writer).await?;
        if !adds_only_as(person, &[writer], |_| holder.clone()) {
            return Err(DocRefusal::InvalidChange);
        }
        Ok(())
    }

    fn make_room(
        &mut self,
        added: usize,
        growth: usize,
        step: impl FnOnce(&mut dyn MergedDoc) -> Result<Option<Vec<u8>>, MergeRefusal>,
    ) -> Result<(), DocRefusal> {
        let limit = self.ports.document_bytes;
        let state = self.state_bytes.saturating_add(growth);
        if fits(self.text_bytes, added, limit) && state_fits(state, limit) {
            self.text_bytes += added;
            self.state_bytes = state;
            return Ok(());
        }
        let sizes = self.sizes_after(step);
        let (before, after) = sizes.map_err(|refusal| self.refuse(refusal))?;
        let refused = (after.text > before.text && !fits(0, after.text, limit))
            || !state_fits(after.state, limit);
        let kept = if refused { before } else { after };
        self.text_bytes = kept.text;
        self.state_bytes = kept.state;
        if refused {
            return Err(DocRefusal::TooLarge);
        }
        Ok(())
    }

    fn sizes_after(
        &mut self,
        step: impl FnOnce(&mut dyn MergedDoc) -> Result<Option<Vec<u8>>, MergeRefusal>,
    ) -> Result<(Sizes, Sizes), MergeRefusal> {
        let state = self.merged.lacking(None)?;
        let before = Sizes {
            text: self.merged.text().len(),
            state: state.len(),
        };
        let reopened = || {
            let mut copy = self.ports.merge.open(self.writer)?;
            copy.merge(&state)?;
            Ok(copy)
        };
        let mut trial = reopened()?;
        step(trial.as_mut())?;
        let after = Sizes {
            text: trial.text().len(),
            state: trial.lacking(None)?.len(),
        };
        self.merged = reopened()?;
        Ok((before, after))
    }

    fn make_room_to_splice(&mut self, splices: &[Splice]) -> Result<(), DocRefusal> {
        let added = splices.iter().map(|splice| splice.insert.len()).sum();
        let growth = splice_growth(added, splices.len());
        self.make_room(added, growth, |trial| trial.splice(splices))
    }

    async fn save(
        &mut self,
        write: LogWrite,
        change: Option<Vec<u8>>,
        author: Option<Author>,
        request: Option<RequestId>,
        version: Option<u32>,
    ) -> Result<u64, DocRefusal> {
        let at_ms = self.ports.clock.now_ms();
        let bytes = change.as_ref().map(Vec::len);
        let entry = LogEntry {
            head: write.head,
            change,
            author,
            request,
            at_ms,
            owes: write.owes.iter().flatten().copied().collect(),
            version,
        };
        let log = self.ports.log.clone();
        if let Err(error) = log.write(&self.doc, self.number, entry).await {
            return Err(self.fail(&error));
        }
        self.log.saved().ok_or(DocRefusal::Ended)?;
        if let Some(bytes) = bytes {
            self.count(bytes);
        }
        Ok(at_ms)
    }

    fn typed(&mut self, seq: u64, author: &Author, at_ms: u64) {
        self.timer.changed(at_ms);
        self.unversioned.push(Written {
            seq,
            at_ms,
            author: Some(author.clone()),
        });
    }

    fn show(&mut self, seq: u64, change: Vec<u8>, by: &Author, from: Option<WriterId>) {
        let change: Arc<[u8]> = change.into();
        let event = LiveEvent::Changed {
            seq,
            change,
            by: by.clone(),
        };
        self.tell(&event, from);
    }

    fn tell(&mut self, event: &LiveEvent, from: Option<WriterId>) {
        let others = self.connections.iter().filter(|(id, _)| Some(**id) != from);
        let behind = others.filter(|(_, connection)| !connection.send(event.clone()));
        let behind: Vec<WriterId> = behind.map(|(id, _)| *id).collect();
        for id in behind {
            self.disconnect(id, ConnectionEnd::Behind);
        }
    }

    fn owe(&mut self, owed: OwedVersion, text: Arc<str>, at_ms: u64) {
        let all = std::mem::take(&mut self.unversioned);
        let (written, later) = all.into_iter().partition(|one| one.seq <= owed.seq);
        self.unversioned = later;
        self.timer.versioned();
        let mut contributors: Vec<Author> = Vec::new();
        let written: Vec<Written> = written;
        for author in written.iter().filter_map(|one| one.author.as_ref()) {
            contributors.retain(|earlier| earlier != author);
            contributors.push(author.clone());
        }
        let version = NewVersion {
            seq: owed.seq,
            base: self.version,
            text: kept_text(&text).into(),
            by: owed.by,
            contributors,
            at_ms,
        };
        self.owed.push(Owed { version, written });
    }

    pub(super) async fn capped(&mut self) -> Result<(), DocRefusal> {
        self.ready()?;
        let log = self.ports.log.clone();
        let written = log.capped(&self.doc, self.number).await;
        written.map_err(|error| self.fail(&error))?;
        self.log.capped();
        let owed = std::mem::take(&mut self.owed);
        let owed = owed.into_iter().flat_map(|owed| owed.written);
        let later = std::mem::take(&mut self.unversioned);
        self.unversioned = owed.chain(later).collect();
        self.is_without_room();
        Ok(())
    }

    fn is_without_room(&mut self) {
        self.timer = VersionTimer::since(Some(self.ports.clock.now_ms()));
        self.without_room = true;
    }

    fn start_timer(&mut self) {
        let first = self.unversioned.iter().map(|written| written.at_ms).min();
        self.timer = VersionTimer::since(first);
    }

    async fn room_for_versions(&mut self, texts: &[&str]) -> Result<(), DocRefusal> {
        let left = self.left().await?;
        let owed = self.owed.iter().map(|owed| owed.version.text.clone());
        let owed: Vec<Arc<str>> = owed.collect();
        let owed = owed.iter().map(AsRef::as_ref);
        let texts = owed.chain(texts.iter().copied()).map(kept_text);
        if left.holds(texts.clone()) {
            return Ok(());
        }
        let newest = self.newest().await?.text;
        let mut before = newest.as_str();
        let new = texts.filter(|text| std::mem::replace(&mut before, text) != *text);
        if !left.holds(new) {
            return Err(DocRefusal::VersionCap);
        }
        Ok(())
    }

    async fn version_typing(&mut self) -> Result<(), DocRefusal> {
        self.ready()?;
        if !self.log.has_unversioned() {
            return Ok(());
        }
        let text: Arc<str> = self.merged.text().into();
        let room = self.room_for_versions(&[&text]).await;
        if room == Err(DocRefusal::VersionCap) {
            self.is_without_room();
        }
        room?;
        let Some(write) = self.log.version()? else {
            return Ok(());
        };
        let at_ms = self.save(write, None, None, None, None).await?;
        for owed in write.owes.into_iter().flatten() {
            self.owe(owed, text.clone(), at_ms);
        }
        Ok(())
    }

    pub(super) async fn done(&mut self, id: WriterId) -> Result<u64, DocRefusal> {
        self.writer(id).await?;
        self.follow_newest().await?;
        if !self.has(id) {
            return Err(DocRefusal::Ended);
        }
        self.version_typing().await?;
        Ok(self.log.head())
    }

    pub(super) fn version_of(&self, head: u64) -> Result<u32, DocRefusal> {
        if self.log.in_a_version() < head {
            return Err(DocRefusal::VersionCap);
        }
        Ok(self.version)
    }

    pub(super) async fn edit(&mut self, edit: &AgentEdit) -> Result<u64, DocRefusal> {
        self.ready()?;
        let AgentEdit {
            caller,
            request,
            edits,
        } = edit;
        if !self.may(caller, AccessAsk::Write).await? {
            return Err(DocRefusal::ReadOnly);
        }
        let author = &caller.author;
        if let Some(receipt) = self.receipt(author, request).await? {
            return Ok(receipt.seq);
        }
        self.follow_newest().await?;
        let before = self.merged.text();
        let located = locate(&before, edits).map_err(DocRefusal::Edit)?;
        if located.text == before {
            self.version_typing().await?;
            return Ok(self.log.head());
        }
        if !fits(0, located.text.len(), self.ports.document_bytes) {
            return Err(DocRefusal::TooLarge);
        }
        let texts = [before.as_str(), located.text.as_str()];
        let typed = usize::from(!self.log.has_unversioned());
        self.room_for_versions(&texts[typed..]).await?;
        self.make_room_to_splice(&located.splices)?;
        let write = self.log.agent_edit()?;
        let delta = self.merged.splice(&located.splices);
        let delta = delta.map_err(|refusal| self.refuse(refusal))?;
        let Some(delta) = delta else {
            return Err(self.refuse(MergeRefusal::Broken));
        };
        self.text_bytes = located.text.len();
        let saved = self.save(
            write,
            Some(delta.clone()),
            Some(author.clone()),
            Some(request.clone()),
            None,
        );
        let at_ms = saved.await?;
        let (before, after): (Arc<str>, Arc<str>) = (before.into(), located.text.into());
        for owed in write.owes.into_iter().flatten() {
            match owed.by {
                VersionBy::People => self.owe(owed, before.clone(), at_ms),
                VersionBy::Agent => {
                    self.typed(write.head, author, at_ms);
                    self.owe(owed, after.clone(), at_ms);
                }
            }
        }
        self.show(write.head, delta, author, None);
        Ok(write.head)
    }

    pub(super) async fn receipt(
        &self,
        author: &Author,
        request: &RequestId,
    ) -> Result<Option<Receipt>, DocRefusal> {
        let receipt = self.ports.log.receipt(&self.doc, &author.person, request);
        receipt.await.map_err(|error| {
            tracing::warn!(doc = %self.doc, ?error, "an edit's receipt could not be read");
            DocRefusal::Unavailable
        })
    }

    pub(super) fn next_owed(&self) -> Option<NewVersion> {
        self.owed.first().map(|owed| NewVersion {
            base: self.version,
            ..owed.version.clone()
        })
    }

    pub(super) async fn made(&mut self, seq: u64, version: u32) -> Result<(), DocRefusal> {
        self.ready()?;
        if !self.log.is_owed(seq) {
            return Ok(());
        }
        let log = self.ports.log.clone();
        let written = log.version_made(&self.doc, self.number, seq, version).await;
        written.map_err(|error| self.fail(&error))?;
        self.log.made(seq);
        self.version = version;
        self.owed.retain(|owed| owed.version.seq != seq);
        Ok(())
    }

    async fn copy_when_due(&mut self) -> Result<(), DocRefusal> {
        if !copy_is_due(self.log_changes, self.log_bytes) || !self.log.can_copy() {
            return Ok(());
        }
        let state = self.merged.lacking(None);
        let state = state.map_err(|refusal| self.refuse(refusal))?;
        let through = self.log.head();
        let kept = self.kept(through, state);
        let log = self.ports.log.clone();
        let copied = log.copy(&self.doc, self.number, through, kept).await;
        copied.map_err(|error| self.fail(&error))?;
        self.log.copy();
        self.log_changes = 0;
        self.log_bytes = 0;
        Ok(())
    }

    fn kept(&mut self, through: u64, state: Vec<u8>) -> Vec<SavedChange> {
        let mut by_author: Vec<Written> = Vec::new();
        for written in std::mem::take(&mut self.unversioned) {
            match by_author
                .iter_mut()
                .find(|one| one.author == written.author)
            {
                Some(one) => one.seq = written.seq,
                None => by_author.push(written),
            }
        }
        by_author.sort_by_key(|written| written.seq);
        self.unversioned = by_author;
        let authors = self.unversioned.iter().map(|written| SavedChange {
            seq: written.seq,
            change: Vec::new(),
            author: written.author.clone(),
            at_ms: written.at_ms,
        });
        let mut kept: Vec<SavedChange> = authors.collect();
        match kept.last_mut().filter(|last| last.seq == through) {
            Some(last) => last.change = state,
            None => kept.push(SavedChange {
                seq: through,
                change: state,
                author: None,
                at_ms: 0,
            }),
        }
        kept
    }

    pub(super) fn show_outside(
        &mut self,
        id: WriterId,
        shown: OutsidePresence,
    ) -> Result<(), DocRefusal> {
        let OutsidePresence {
            person,
            writer,
            data,
        } = shown;
        if !presence_fits(data.as_deref()) {
            return Err(DocRefusal::TooLarge);
        }
        let connection = self.connections.get_mut(&id).ok_or(DocRefusal::Ended)?;
        if !is_outside(writer.get()) {
            return Err(DocRefusal::InvalidChange);
        }
        let by = Author {
            kind: AuthorKind::Outside,
            person,
            surface: OUTSIDE_SURFACE.into(),
        };
        if data.is_none() {
            connection.outside.remove(&writer);
        } else if connection.outside.len() < MAX_OUTSIDE_SHOWN
            || connection.outside.contains_key(&writer)
        {
            connection.outside.insert(writer, by.clone());
        } else {
            return Err(DocRefusal::TooLarge);
        }
        let here = data.is_some();
        let event = LiveEvent::Presence {
            writer,
            by,
            here,
            data,
        };
        self.show_presence(id, &event);
        Ok(())
    }

    fn show_presence(&self, from: WriterId, event: &LiveEvent) {
        for (other, connection) in &self.connections {
            if *other != from {
                connection.show(event.clone());
            }
        }
    }

    pub(super) fn presence(
        &mut self,
        id: WriterId,
        data: Option<Vec<u8>>,
    ) -> Result<(), DocRefusal> {
        if !presence_fits(data.as_deref()) {
            return Err(DocRefusal::TooLarge);
        }
        let connection = self.connections.get_mut(&id).ok_or(DocRefusal::Ended)?;
        connection.presence = data;
        let event = connection.here();
        self.show_presence(id, &event);
        Ok(())
    }

    pub(super) fn disconnect(&mut self, id: WriterId, reason: ConnectionEnd) {
        let Some(mut gone) = self.connections.remove(&id) else {
            return;
        };
        for (writer, by) in std::mem::take(&mut gone.outside) {
            let left = LiveEvent::Presence {
                writer,
                by,
                here: false,
                data: None,
            };
            self.show_presence(id, &left);
        }
        let left = LiveEvent::Presence {
            writer: gone.writer,
            by: gone.caller.author.clone(),
            here: false,
            data: None,
        };
        let was_seen = gone.is_seen;
        if gone.can_write && !self.has_writers() {
            self.without_room = false;
        }
        gone.end(reason);
        if was_seen {
            self.tell(&left, None);
        }
    }

    fn sweep(&mut self) {
        let gone = self.connections.iter().filter(|(_, one)| one.is_gone());
        let gone: Vec<WriterId> = gone.map(|(id, _)| *id).collect();
        for id in gone {
            self.disconnect(id, ConnectionEnd::Left);
        }
    }

    pub(super) async fn tend(&mut self) {
        if self.ready().is_err() {
            return;
        }
        self.sweep();
        if clock::now() - self.access_asked >= LOOK_AGAIN {
            self.access_asked = clock::now();
            self.access_changed(None).await;
            if self.ended().is_some() {
                return;
            }
        }
        let due = self.timer.is_due(self.ports.clock.now_ms());
        let mut capped = self.without_room;
        if due || (!self.has_writers() && !self.without_room) {
            if let Err(refusal) = self.version_typing().await {
                tracing::warn!(doc = %self.doc, ?refusal, "a version was not made");
                capped = refusal == DocRefusal::VersionCap;
            }
            if self.ended().is_some() {
                return;
            }
        }
        if let Err(refusal) = self.copy_when_due().await {
            tracing::warn!(doc = %self.doc, ?refusal, "a live document's log was not copied");
        }
        let settled = self.owed.is_empty() && (capped || !self.log.has_unversioned());
        if settled && self.connections.is_empty() {
            self.end(EndReason::Idle);
        }
    }

    fn has_writers(&self) -> bool {
        self.connections.values().any(|one| one.can_write)
    }

    pub(super) async fn access_changed(&mut self, person: Option<&PersonId>) {
        let asked = self.connections.iter();
        let asked = asked.filter(|(_, one)| person.is_none_or(|person| person == one.person()));
        let asked: Vec<WriterId> = asked.map(|(id, _)| *id).collect();
        for id in asked {
            self.ask_again(id).await;
        }
    }

    async fn ask_again(&mut self, id: WriterId) {
        let Some(connection) = self.connections.get(&id) else {
            return;
        };
        let caller = connection.caller.clone();
        let could_write = connection.can_write;
        let reads = self.may(&caller, AccessAsk::Read).await;
        let writes = self.may(&caller, AccessAsk::Write).await;
        match (reads, writes) {
            (Ok(false), _) => {
                let _gone_ends_the_session = self.left().await;
                self.disconnect(id, ConnectionEnd::AccessEnded);
            }
            (Ok(true), Ok(writes)) if writes == could_write => {}
            _ => self.disconnect(id, ConnectionEnd::Reload),
        }
    }
}
