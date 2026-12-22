use super::connection::{Connection, LiveEvent, LiveEvents};
use super::ports::{
    AccessAsk, DocLogError, DocPorts, LogEntry, MergeRefusal, MergedDoc, NewVersion, OwedRecord,
    Receipt, SavedChange, VersionRefusal,
};
use super::service::AgentEdit;
use crate::domain::{
    Author, ConnectionEnd, ConnectionId, DocId, DocRefusal, PersonId, RequestId, SessionNumber,
    WriterId,
};
use nessa_docs_core::admission::{
    adds_only_as, copy_is_due, fits, MAX_CONNECTIONS, MAX_PRESENCE_BYTES,
};
use nessa_docs_core::edits::{locate, replacement};
use nessa_docs_core::saved_log::{
    EndReason, LogWrite, OwedVersion, SavedLog, StepRefusal, VersionBy,
};
use nessa_docs_core::version_timer::VersionTimer;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

const CHANGE_PER_DOCUMENT: usize = 2;

struct Written {
    seq: u64,
    author: Option<Author>,
}

pub(super) struct Session {
    ports: DocPorts,
    doc: DocId,
    number: SessionNumber,
    log: SavedLog,
    timer: VersionTimer,
    merged: Box<dyn MergedDoc>,
    version: u32,
    owed: Vec<NewVersion>,
    unversioned: Vec<Written>,
    holders: HashMap<WriterId, Option<PersonId>>,
    connections: BTreeMap<ConnectionId, Connection>,
    text_bytes: usize,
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

impl Session {
    pub(super) async fn open(ports: &DocPorts, doc: &DocId) -> Result<Self, DocRefusal> {
        let newest = match ports.versions.newest(doc).await {
            Err(VersionRefusal::Gone) => {
                if let Err(error) = ports.log.drop_doc(doc).await {
                    tracing::warn!(%doc, ?error, "a deleted document's log was not dropped");
                }
                return Err(DocRefusal::NotFound);
            }
            other => other?,
        };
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
        let log = SavedLog::opened(claimed.head, claimed.versioned, claimed.copied, owed)
            .ok_or_else(|| unreadable("its numbers do not agree"))?;
        let merged = ports.merge.open(claimed.writer);
        let mut session = Self {
            ports: ports.clone(),
            doc: doc.clone(),
            number: claimed.session,
            log,
            timer: VersionTimer::since(None),
            merged: merged.map_err(|_| unreadable("it cannot be merged"))?,
            version: claimed.version,
            owed: Vec::new(),
            unversioned: Vec::new(),
            holders: HashMap::new(),
            connections: BTreeMap::new(),
            text_bytes: 0,
            log_changes: 0,
            log_bytes: 0,
        };
        session
            .replay(claimed.changes, &claimed.owed)
            .map_err(|_| unreadable("a change in it cannot be merged"))?;
        session.adopt(newest.version, &newest.text).await?;
        Ok(session)
    }

    fn replay(
        &mut self,
        changes: Vec<SavedChange>,
        owed: &[OwedRecord],
    ) -> Result<(), MergeRefusal> {
        let mut owed = owed.iter().peekable();
        for saved in changes {
            self.merged.merge(&saved.change)?;
            if saved.seq > self.log.copied() {
                self.count(saved.change.len());
            }
            self.timer.changed(saved.at_ms);
            self.unversioned.push(Written {
                seq: saved.seq,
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
        if !self.log.has_unversioned() {
            self.unversioned.clear();
            self.timer.versioned();
        }
        self.text_bytes = self.merged.text().len();
        Ok(())
    }

    async fn adopt(&mut self, version: u32, text: &str) -> Result<(), DocRefusal> {
        let settled = self.owed.is_empty() && !self.log.has_unversioned();
        if version == self.version || !settled {
            return Ok(());
        }
        let splice = replacement(&self.merged.text(), text);
        let change = self.merged.splice(splice.as_slice());
        let change = change.map_err(|_| DocRefusal::Unavailable)?;
        let head = self.log.head() + u64::from(change.is_some());
        let entry = LogEntry {
            head,
            change,
            author: None,
            request: None,
            at_ms: self.ports.clock.now_ms(),
            owes: Vec::new(),
            version: Some(version),
        };
        let bytes = entry.change.as_ref().map_or(0, Vec::len);
        let written = self.ports.log.write(&self.doc, self.number, entry).await;
        written.map_err(|error| {
            tracing::warn!(doc = %self.doc, ?error, "a live document could not be opened");
            DocRefusal::Unavailable
        })?;
        self.log =
            SavedLog::opened(head, head, self.log.copied(), []).ok_or(DocRefusal::Unavailable)?;
        self.count(bytes);
        self.text_bytes = text.len();
        self.version = version;
        Ok(())
    }

    fn count(&mut self, bytes: usize) {
        self.log_changes += 1;
        self.log_bytes = self.log_bytes.saturating_add(bytes as u64);
    }

    pub(super) fn has(&self, connection: ConnectionId) -> bool {
        self.connections.contains_key(&connection)
    }

    pub(super) fn is_over(&self) -> bool {
        self.log.ended().is_some()
    }

    pub(super) fn head(&self) -> u64 {
        self.log.head()
    }

    pub(super) fn text(&self) -> String {
        self.merged.text()
    }

    pub(super) fn number(&self) -> SessionNumber {
        self.number
    }

    pub(super) fn version(&self) -> u32 {
        self.version
    }

    pub(super) fn end(&mut self, reason: EndReason) {
        let told = match self.log.end(reason) {
            EndReason::Removed => ConnectionEnd::Removed,
            EndReason::Reload | EndReason::Idle => ConnectionEnd::Reload,
        };
        for connection in std::mem::take(&mut self.connections).into_values() {
            connection.end(told);
        }
    }

    fn ready(&mut self) -> Result<(), DocRefusal> {
        let ready = self.log.ready();
        if ready == Err(StepRefusal::Interrupted) {
            self.end(EndReason::Reload);
        }
        Ok(ready?)
    }

    async fn may(&self, person: &PersonId, ask: AccessAsk) -> Result<bool, DocRefusal> {
        let answer = self.ports.access.may(&self.doc, person, ask).await;
        answer.ok_or(DocRefusal::Unavailable)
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
        id: ConnectionId,
        author: Author,
        have: Option<&[u8]>,
    ) -> Result<Joined, DocRefusal> {
        self.ready()?;
        self.sweep();
        if !self.may(&author.person, AccessAsk::Read).await? {
            return Err(DocRefusal::NotFound);
        }
        let can_write = self.may(&author.person, AccessAsk::Write).await?;
        if self.connections.len() >= MAX_CONNECTIONS {
            return Err(DocRefusal::Full);
        }
        let change = self.merged.lacking(have);
        let change = change.map_err(|refusal| self.refuse(refusal))?;
        let log = self.ports.log.clone();
        let writer = log.new_writer(&self.doc, self.number, &author.person).await;
        let writer = writer.map_err(|error| self.fail(&error))?;
        self.holders.insert(writer, Some(author.person.clone()));
        let (connection, events) = Connection::open(author, writer, can_write);
        self.connections.insert(id, connection);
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

    async fn writer(&mut self, id: ConnectionId) -> Result<Author, DocRefusal> {
        self.ready()?;
        let connection = self.connections.get(&id).ok_or(DocRefusal::Ended)?;
        let author = connection.author.clone();
        if !connection.can_write {
            return Err(DocRefusal::ReadOnly);
        }
        if !self.may(&author.person, AccessAsk::Write).await? {
            self.ask_again(id).await;
            return Err(DocRefusal::ReadOnly);
        }
        Ok(author)
    }

    pub(super) fn add_piece(
        &mut self,
        id: ConnectionId,
        piece: &[u8],
        more: bool,
    ) -> Result<Option<Vec<u8>>, DocRefusal> {
        let limit = self
            .ports
            .document_bytes
            .saturating_mul(CHANGE_PER_DOCUMENT);
        let connection = self.connections.get_mut(&id).ok_or(DocRefusal::Ended)?;
        if !connection.can_write {
            return Err(DocRefusal::ReadOnly);
        }
        if !fits(connection.pieces.len(), piece.len(), limit) {
            connection.pieces = Vec::new();
            return Err(DocRefusal::TooLarge);
        }
        connection.pieces.extend_from_slice(piece);
        Ok((!more).then(|| std::mem::take(&mut connection.pieces)))
    }

    pub(super) async fn change(
        &mut self,
        id: ConnectionId,
        change: &[u8],
    ) -> Result<u64, DocRefusal> {
        let author = self.writer(id).await?;
        let inspected = self.merged.inspect(change);
        let inspected = inspected.map_err(|refusal| self.refuse(refusal))?;
        for writer in &inspected.writers {
            if !self.holders.contains_key(writer) {
                let holder = self.ports.log.holder(&self.doc, *writer).await;
                let holder = holder.map_err(|_| DocRefusal::Unavailable)?;
                self.holders.insert(*writer, holder);
            }
        }
        let holder = |writer| self.holders.get(&writer).cloned().flatten();
        if !adds_only_as(&author.person, &inspected.writers, holder) {
            return Err(DocRefusal::InvalidChange);
        }
        self.make_room(inspected.added_bytes)?;
        let delta = self.merged.merge(change);
        let Some(delta) = delta.map_err(|refusal| self.refuse(refusal))? else {
            return Ok(self.log.head());
        };
        self.text_bytes += inspected.added_bytes;
        let write = self.log.change()?;
        let saved = self.save(write, Some(delta.clone()), Some(author.clone()), None);
        let at_ms = saved.await?;
        self.typed(write.head, &author, at_ms);
        self.show(write.head, delta, &author, Some(id));
        Ok(write.head)
    }

    fn make_room(&mut self, added: usize) -> Result<(), DocRefusal> {
        let limit = self.ports.document_bytes;
        if added > 0 && !fits(self.text_bytes, added, limit) {
            self.text_bytes = self.merged.text().len();
            if !fits(self.text_bytes, added, limit) {
                return Err(DocRefusal::TooLarge);
            }
        }
        Ok(())
    }

    async fn save(
        &mut self,
        write: LogWrite,
        change: Option<Vec<u8>>,
        author: Option<Author>,
        request: Option<RequestId>,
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
            version: None,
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
            author: Some(author.clone()),
        });
    }

    fn show(&mut self, seq: u64, change: Vec<u8>, by: &Author, from: Option<ConnectionId>) {
        let change: Arc<[u8]> = change.into();
        let behind: Vec<ConnectionId> = self
            .connections
            .iter()
            .filter(|(id, connection)| {
                Some(**id) != from
                    && !connection.send(LiveEvent::Changed {
                        seq,
                        change: change.clone(),
                        by: by.clone(),
                    })
            })
            .map(|(id, _)| *id)
            .collect();
        for id in behind {
            self.disconnect(id, ConnectionEnd::Behind);
        }
    }

    fn owe(&mut self, owed: OwedVersion, text: Arc<str>, at_ms: u64) {
        let mut contributors: Vec<Author> = Vec::new();
        for written in self.unversioned.iter().filter(|one| one.seq <= owed.seq) {
            if let Some(author) = &written.author {
                if !contributors.contains(author) {
                    contributors.push(author.clone());
                }
            }
        }
        self.unversioned.retain(|written| written.seq > owed.seq);
        self.timer.versioned();
        self.owed.push(NewVersion {
            seq: owed.seq,
            base: self.version,
            text,
            by: owed.by,
            contributors,
            at_ms,
        });
    }

    async fn room_for_versions(&self, more: usize) -> Result<(), DocRefusal> {
        let left = self.ports.versions.left(&self.doc).await?;
        if (left as usize) < self.owed.len() + more {
            return Err(DocRefusal::VersionCap);
        }
        Ok(())
    }

    async fn version_typing(&mut self) -> Result<(), DocRefusal> {
        self.ready()?;
        if !self.log.has_unversioned() {
            return Ok(());
        }
        self.room_for_versions(1).await?;
        let Some(write) = self.log.version()? else {
            return Ok(());
        };
        let at_ms = self.save(write, None, None, None).await?;
        let text: Arc<str> = self.merged.text().into();
        for owed in write.owes.into_iter().flatten() {
            self.owe(owed, text.clone(), at_ms);
        }
        Ok(())
    }

    pub(super) async fn done(&mut self, id: ConnectionId) -> Result<(), DocRefusal> {
        self.writer(id).await?;
        self.version_typing().await
    }

    pub(super) async fn edit(&mut self, edit: &AgentEdit) -> Result<(), DocRefusal> {
        self.ready()?;
        let AgentEdit {
            author,
            request,
            edits,
        } = edit;
        if !self.may(&author.person, AccessAsk::Write).await? {
            let reads = self.may(&author.person, AccessAsk::Read).await?;
            return Err(if reads {
                DocRefusal::ReadOnly
            } else {
                DocRefusal::NotFound
            });
        }
        if self.receipt(author, request).await?.is_some() {
            return Ok(());
        }
        let before = self.merged.text();
        let located = locate(&before, edits).map_err(DocRefusal::Edit)?;
        if located.text == before {
            return self.version_typing().await;
        }
        if !fits(0, located.text.len(), self.ports.document_bytes) {
            return Err(DocRefusal::TooLarge);
        }
        self.room_for_versions(1 + usize::from(self.log.has_unversioned()))
            .await?;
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
        Ok(())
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
            ..owed.clone()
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
        self.owed.retain(|owed| owed.seq != seq);
        Ok(())
    }

    async fn copy_when_due(&mut self) -> Result<(), DocRefusal> {
        if !copy_is_due(self.log_changes, self.log_bytes) || !self.log.can_copy() {
            return Ok(());
        }
        let state = self.merged.lacking(None);
        let state = state.map_err(|refusal| self.refuse(refusal))?;
        let through = self.log.head();
        let log = self.ports.log.clone();
        let copied = log.copy(&self.doc, self.number, through, state).await;
        copied.map_err(|error| self.fail(&error))?;
        self.log.copy();
        self.log_changes = 0;
        self.log_bytes = 0;
        Ok(())
    }

    pub(super) fn presence(
        &mut self,
        id: ConnectionId,
        data: Option<Vec<u8>>,
    ) -> Result<(), DocRefusal> {
        if data
            .as_ref()
            .is_some_and(|data| data.len() > MAX_PRESENCE_BYTES)
        {
            return Err(DocRefusal::TooLarge);
        }
        let connection = self.connections.get_mut(&id).ok_or(DocRefusal::Ended)?;
        connection.shows_presence = data.is_some();
        let event = LiveEvent::Presence {
            writer: connection.writer,
            by: connection.author.clone(),
            data,
        };
        for (other, connection) in &self.connections {
            if *other != id {
                connection.show(event.clone());
            }
        }
        Ok(())
    }

    pub(super) fn disconnect(&mut self, id: ConnectionId, reason: ConnectionEnd) {
        let Some(gone) = self.connections.remove(&id) else {
            return;
        };
        if gone.shows_presence {
            for connection in self.connections.values() {
                connection.show(LiveEvent::Presence {
                    writer: gone.writer,
                    by: gone.author.clone(),
                    data: None,
                });
            }
        }
        gone.end(reason);
    }

    fn sweep(&mut self) {
        let gone = self.connections.iter().filter(|(_, one)| one.is_gone());
        let gone: Vec<ConnectionId> = gone.map(|(id, _)| *id).collect();
        for id in gone {
            self.disconnect(id, ConnectionEnd::Left);
        }
    }

    pub(super) async fn tend(&mut self) {
        if self.ready().is_err() {
            return;
        }
        self.sweep();
        let due = self.timer.is_due(self.ports.clock.now_ms());
        let mut capped = false;
        if due || !self.has_writers() {
            if let Err(refusal) = self.version_typing().await {
                tracing::warn!(doc = %self.doc, ?refusal, "a version was not made");
                capped = refusal == DocRefusal::VersionCap;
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
        let asked: Vec<ConnectionId> = asked.map(|(id, _)| *id).collect();
        for id in asked {
            self.ask_again(id).await;
        }
    }

    async fn ask_again(&mut self, id: ConnectionId) {
        let Some(connection) = self.connections.get(&id) else {
            return;
        };
        let person = connection.person().clone();
        let could_write = connection.can_write;
        let reads = self.may(&person, AccessAsk::Read).await;
        let writes = self.may(&person, AccessAsk::Write).await;
        match (reads, writes) {
            (Ok(false), _) => self.disconnect(id, ConnectionEnd::AccessEnded),
            (Ok(true), Ok(writes)) if writes == could_write => {}
            _ => self.disconnect(id, ConnectionEnd::Reload),
        }
    }
}
