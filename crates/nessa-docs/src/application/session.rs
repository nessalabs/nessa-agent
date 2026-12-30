use super::host::{engine_ports, hex, id, Fact, MarkdownHost, Typed, Versions};
use super::merge::{weighed, HostedDoc, HostedMerge};
use super::ports::{
    compact_and_prune, DocCheckpoints, DocLogError, DocPorts, NewVersion, NewestVersion, Receipt,
    VersionRefusal, VersionsLeft,
};
use super::service::{NewText, Outside, OutsidePresence, Save, LOOK_AGAIN};
use crate::domain::{
    Author, AuthorKind, Caller, CheckpointPolicy, CheckpointRecord, ConnectionEnd, DocId,
    DocRefusal, NoRoom, PersonId, Request, SessionNumber, ThreadId, WriterId,
};
use nessa_docs_core::admission::{
    copy_is_due, fits, is_person_number, CHANGE_PER_DOCUMENT, MAX_CONNECTIONS,
    MAX_NEW_OUTSIDE_WRITERS, MAX_OUTSIDE_SHOWN, MAX_PRESENCE_BYTES, MAX_WAITING_EVENTS,
    STATE_PER_DOCUMENT,
};
use nessa_docs_core::edits::{locate, replacement, LocatedEdits, Splice};
use nessa_docs_core::version_ledger::{OwedFull, OwedVersion, Owes, VersionBy, VersionLedger};
use nessa_docs_core::version_timer::VersionTimer;
use nessa_sync::shared_log::application::{
    Asked, At, Joined, Joiner, LogSession, Merge, MergeProblem, Merged, OpenProblem, Permission,
    ShownOutside, StoreProblem, Written,
};
use nessa_sync::shared_log::domain::{Id, Limits, Piece};
use nessa_timer::clock::{self, Instant};
use std::collections::HashMap;
use std::sync::Arc;

const OUTSIDE_SURFACE: &str = "nessa_page";
const NOBODY: WriterId = WriterId::new(0);
const EMPTIED: &str = "\n";

#[derive(Clone, Copy, Default)]
struct Writers {
    here: bool,
    anywhere: bool,
}

struct Owed {
    version: NewVersion,
    typed: Vec<Typed>,
}

pub(super) struct Session {
    ports: DocPorts,
    doc: DocId,
    log: LogSession<MarkdownHost>,
    ledger: VersionLedger,
    timer: VersionTimer,
    version: u32,
    owed: Vec<Owed>,
    unversioned: Vec<Typed>,
    without_room: Option<NoRoom>,
    had_writers: Writers,
    last_left: bool,
    access_asked: Instant,
    checkpoints: Option<(Arc<dyn DocCheckpoints>, CheckpointPolicy)>,
    edits_since_checkpoint: usize,
}

fn kept_text(text: &str) -> &str {
    if text.is_empty() {
        EMPTIED
    } else {
        text
    }
}

fn limits(document_bytes: usize) -> Limits {
    Limits {
        content_bytes: document_bytes,
        state_bytes: document_bytes.saturating_mul(STATE_PER_DOCUMENT),
        change_bytes: document_bytes.saturating_mul(CHANGE_PER_DOCUMENT),
        connections: MAX_CONNECTIONS,
        waiting_events: MAX_WAITING_EVENTS,
        presence_bytes: MAX_PRESENCE_BYTES,
        new_outside_writers: MAX_NEW_OUTSIDE_WRITERS,
        shown_outside: MAX_OUTSIDE_SHOWN,
    }
}

fn from_outside(person: &PersonId) -> Author {
    Author {
        kind: AuthorKind::Outside,
        person: person.clone(),
        surface: OUTSIDE_SURFACE.into(),
    }
}

impl From<OwedFull> for DocRefusal {
    fn from(OwedFull: OwedFull) -> Self {
        Self::Unavailable
    }
}

impl From<VersionRefusal> for DocRefusal {
    fn from(refusal: VersionRefusal) -> Self {
        match refusal {
            VersionRefusal::Gone => Self::NotFound,
            VersionRefusal::NotADocument => Self::NotADocument,
            VersionRefusal::NoRoom(room) => Self::NoRoom(room),
            VersionRefusal::MovedOn | VersionRefusal::Unavailable => Self::Unavailable,
        }
    }
}

pub(super) async fn receipt(
    ports: &DocPorts,
    doc: &DocId,
    person: &PersonId,
    request: &Request,
) -> Result<Option<Receipt>, DocRefusal> {
    let receipt = ports.log.receipt(doc, person, &request.id).await;
    let receipt = receipt.map_err(|error| {
        tracing::warn!(%doc, ?error, "a save's receipt could not be read");
        DocRefusal::Unavailable
    })?;
    let named = id(request.id.as_str())?;
    let digest = asked_by(person, request, &named).digest();
    match receipt {
        Some(receipt) if receipt.ask != hex(&digest) => Err(DocRefusal::RequestConflict),
        receipt => Ok(receipt),
    }
}

fn asked_by<'a>(person: &'a PersonId, request: &'a Request, named: &'a Id) -> Asked<'a, PersonId> {
    Asked {
        person,
        request: named,
        what: request.ask.as_bytes(),
    }
}

impl Session {
    pub(super) async fn open(
        ports: &DocPorts,
        doc: &DocId,
        checkpoints: Option<(Arc<dyn DocCheckpoints>, CheckpointPolicy)>,
    ) -> Result<Self, DocRefusal> {
        ports.versions.newest(doc).await?;
        let mut texts = HashMap::new();
        let see = |at: At<'_, MarkdownHost>| {
            if at.state.owed.iter().any(|one| one.owed.seq == at.place) {
                texts.insert(at.place, at.doc.text());
            }
        };
        let limits = limits(ports.document_bytes);
        let opened = LogSession::open(engine_ports(ports), id(doc.as_str())?, limits, see).await;
        let (log, versions) = opened.map_err(|problem| {
            tracing::warn!(%doc, ?problem, "a live document could not be opened");
            match problem {
                OpenProblem::Store(StoreProblem::Removed) => DocRefusal::NotFound,
                _ => DocRefusal::Unavailable,
            }
        })?;
        let session = Self::with_versions(ports, doc, log, versions, texts, checkpoints);
        let mut session = session.ok_or_else(|| {
            tracing::error!(%doc, "a live document's versions do not agree with its log");
            DocRefusal::Unavailable
        })?;
        session.follow_newest().await?;
        Ok(session)
    }

    fn with_versions(
        ports: &DocPorts,
        doc: &DocId,
        log: LogSession<MarkdownHost>,
        versions: Versions,
        mut texts: HashMap<u64, String>,
        checkpoints: Option<(Arc<dyn DocCheckpoints>, CheckpointPolicy)>,
    ) -> Option<Self> {
        let Versions {
            head,
            versioned,
            version,
            owed,
            typed,
        } = versions;
        if head != log.place() {
            return None;
        }
        let in_a_version = owed.first().map_or(versioned, |one| one.after);
        let ledger = VersionLedger::opened(
            head,
            in_a_version,
            versioned,
            owed.iter().map(|record| record.owed),
        )?;
        let mut session = Self {
            ports: ports.clone(),
            doc: doc.clone(),
            log,
            ledger,
            timer: VersionTimer::since(None),
            version,
            owed: Vec::new(),
            unversioned: typed,
            without_room: None,
            had_writers: Writers::default(),
            last_left: false,
            access_asked: clock::now(),
            checkpoints,
            edits_since_checkpoint: 0,
        };
        for record in owed {
            let text = texts.remove(&record.owed.seq)?;
            session.unversioned.retain(|typed| typed.seq > record.after);
            session.owe(record.owed, text.into(), record.thread, record.at_ms);
        }
        session.unversioned.retain(|typed| typed.seq > versioned);
        let first = session.unversioned.iter().map(|typed| typed.at_ms).min();
        session.timer = VersionTimer::since(first);
        Some(session)
    }

    fn is_settled(&self) -> bool {
        self.ledger.is_settled(self.log.place())
    }

    fn has_unversioned(&self) -> bool {
        self.ledger.has_unversioned(self.log.place())
    }

    async fn follow_newest(&mut self) -> Result<(), DocRefusal> {
        if !self.is_settled() {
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
            self.end(ConnectionEnd::Removed);
        }
        Ok(answer?)
    }

    pub(super) fn owes(&self, seq: u64) -> bool {
        self.owed.iter().any(|owed| owed.version.seq >= seq)
    }

    async fn take_version(&mut self, newest: NewestVersion) -> Result<(), DocRefusal> {
        let NewestVersion { version, text } = newest;
        if version <= self.version {
            return Ok(());
        }
        if !fits(0, text.len(), self.ports.document_bytes) {
            return Err(DocRefusal::TooLarge);
        }
        let splice = replacement(&self.text()?, &text);
        let fact = Fact {
            at_ms: self.ports.clock.now_ms(),
            took_version: Some(version),
            ..Fact::default()
        };
        self.append(None, None, splice.as_slice(), fact).await?;
        self.ledger.took_version(self.log.place());
        self.version = version;
        if splice.is_some() {
            self.log.disconnect_all(ConnectionEnd::Reload);
        }
        Ok(())
    }

    async fn append(
        &mut self,
        request: Option<(&PersonId, &Request)>,
        author: Option<Author>,
        splices: &[Splice],
        fact: Fact,
    ) -> Result<(), DocRefusal> {
        let named = request.map(|(_, request)| id(request.id.as_str()));
        let named = named.transpose()?;
        let asked = request.zip(named.as_ref());
        let asked = asked.map(|((person, request), named)| asked_by(person, request, named));
        let (seen, _) = self.log.read()?;
        let written = Written {
            seen,
            edits: weighed(&*self.ports.merge, splices),
            author,
            fact,
        };
        self.log.append(asked, Permission::Held, written).await?;
        Ok(())
    }

    pub(super) fn has(&self, connection: WriterId) -> bool {
        self.log.members().any(|one| one.writer == connection)
    }

    pub(super) fn ended(&self) -> Option<ConnectionEnd> {
        self.log.ended()
    }

    pub(super) fn text(&mut self) -> Result<String, DocRefusal> {
        Ok(self.document()?.text())
    }

    pub(super) fn document(&mut self) -> Result<&HostedDoc, DocRefusal> {
        Ok(self.log.read()?.1)
    }

    pub(super) fn number(&self) -> SessionNumber {
        self.log.number()
    }

    pub(super) fn end(&mut self, reason: ConnectionEnd) {
        self.log.end(reason);
    }

    pub(super) fn ready(&mut self) -> Result<(), DocRefusal> {
        Ok(self.log.ready()?)
    }

    fn fail(&mut self, error: DocLogError) -> DocRefusal {
        tracing::warn!(doc = %self.doc, ?error, "a live document's save was not confirmed");
        match error {
            DocLogError::Gone => {
                self.end(ConnectionEnd::Removed);
                DocRefusal::NotFound
            }
            _ => {
                self.end(ConnectionEnd::Reload);
                DocRefusal::Ended
            }
        }
    }

    pub(super) async fn join(
        &mut self,
        caller: Caller,
        have: Option<&[u8]>,
        is_shown: bool,
    ) -> Result<Joined<Author>, DocRefusal> {
        self.follow_newest().await?;
        let joiner = Joiner {
            person: caller.author.person.clone(),
            author: caller.author.clone(),
            caller,
            is_shown,
        };
        let joined = self.log.join(joiner, have).await?;
        self.note_writers();
        Ok(joined)
    }

    pub(super) async fn spare_writer(&mut self, person: &PersonId) -> Result<WriterId, DocRefusal> {
        self.ready()?;
        let log = self.ports.log.clone();
        let given = log.new_writer(&self.doc, self.number(), person).await;
        given.map_err(|error| self.fail(error))
    }

    fn author_of(&self, id: WriterId) -> Result<Author, DocRefusal> {
        let mut members = self.log.members();
        let member = members.find(|one| one.writer == id);
        Ok(member.ok_or(DocRefusal::Ended)?.caller.author.clone())
    }

    pub(super) fn add_piece(
        &mut self,
        id: WriterId,
        piece: Piece<'_>,
    ) -> Result<Option<Vec<u8>>, DocRefusal> {
        Ok(self.log.add_piece(id, piece)?)
    }

    pub(super) async fn change(
        &mut self,
        id: WriterId,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        self.follow_newest().await?;
        let author = self.author_of(id)?;
        let fact = self.now();
        let at_ms = fact.at_ms;
        let place = self.log.change(id, change, fact).await?;
        self.typed(place, author, at_ms);
        if place.is_some() {
            self.edits_since_checkpoint = self.edits_since_checkpoint.saturating_add(1);
            self.checkpoint_when_due(false).await;
        }
        Ok(place)
    }

    pub(super) async fn carry(
        &mut self,
        id: WriterId,
        outside: &Outside,
        change: &[u8],
    ) -> Result<Option<u64>, DocRefusal> {
        self.follow_newest().await?;
        if let Outside::Several { room, .. } = outside {
            if self.has_it_twice(room.as_deref(), change)? {
                return Err(DocRefusal::InvalidChange);
            }
        }
        let author = from_outside(outside.person());
        let fact = self.now();
        let at_ms = fact.at_ms;
        let whose = outside.whose();
        let taken = self
            .log
            .change_for(id, &whose, author.clone(), change, fact);
        let place = taken.await?;
        self.typed(place, author, at_ms);
        if place.is_some() {
            self.edits_since_checkpoint = self.edits_since_checkpoint.saturating_add(1);
            self.checkpoint_when_due(false).await;
        }
        Ok(place)
    }

    fn has_it_twice(&mut self, room: Option<&[u8]>, change: &[u8]) -> Result<bool, DocRefusal> {
        let merge = HostedMerge(self.ports.merge.clone());
        let doc = self.document()?;
        let compared = || {
            let brought = doc.inspect(change)?.writers;
            if brought.iter().all(|writer| writer.is_outside()) {
                return Ok(false);
            }
            let mut there = merge.open(NOBODY)?;
            for part in room.into_iter().chain([change]) {
                there.merge(part)?;
            }
            let Some(only_here) = doc.missing_in(&there)? else {
                return Ok(false);
            };
            let only_here = there.inspect(&only_here)?.writers;
            Ok(only_here
                .iter()
                .any(|writer| !is_person_number(writer.get())))
        };
        compared().map_err(|problem: MergeProblem| match problem {
            MergeProblem::MissingChanges => DocRefusal::MissingChanges,
            MergeProblem::Malformed | MergeProblem::OtherContent => DocRefusal::InvalidChange,
            MergeProblem::Broken => DocRefusal::Unavailable,
        })
    }

    fn now(&self) -> Fact {
        Fact {
            at_ms: self.ports.clock.now_ms(),
            ..Fact::default()
        }
    }

    fn typed(&mut self, place: Option<u64>, author: Author, at_ms: u64) {
        let Some(seq) = place else {
            return;
        };
        self.timer.changed(at_ms);
        self.unversioned.push(Typed {
            seq,
            at_ms,
            author: Some(author),
        });
    }

    fn owe(&mut self, owed: OwedVersion, text: Arc<str>, thread: Option<ThreadId>, at_ms: u64) {
        let all = std::mem::take(&mut self.unversioned);
        let (typed, later): (Vec<Typed>, _) = all.into_iter().partition(|one| one.seq <= owed.seq);
        self.unversioned = later;
        self.timer.versioned();
        let mut contributors: Vec<Author> = Vec::new();
        for author in typed.iter().filter_map(|one| one.author.as_ref()) {
            contributors.retain(|earlier| earlier != author);
            contributors.push(author.clone());
        }
        let version = NewVersion {
            seq: owed.seq,
            base: self.version,
            text: kept_text(&text).into(),
            by: owed.by,
            thread,
            contributors,
            at_ms,
        };
        self.owed.push(Owed { version, typed });
    }

    pub(super) async fn capped(&mut self, room: NoRoom) -> Result<(), DocRefusal> {
        self.ready()?;
        let log = self.ports.log.clone();
        let written = log.capped(&self.doc, self.number()).await;
        written.map_err(|error| self.fail(error))?;
        self.ledger.capped();
        let owed = std::mem::take(&mut self.owed);
        let owed = owed.into_iter().flat_map(|owed| owed.typed);
        let later = std::mem::take(&mut self.unversioned);
        self.unversioned = owed.chain(later).collect();
        self.is_without(room);
        Ok(())
    }

    fn is_without(&mut self, room: NoRoom) {
        self.timer = VersionTimer::since(Some(self.ports.clock.now_ms()));
        self.without_room = Some(room);
    }

    async fn room_for_versions(&mut self, texts: &[&str]) -> Result<(), DocRefusal> {
        let left = self.left().await?;
        let owed = self.owed.iter().map(|owed| owed.version.text.clone());
        let owed: Vec<Arc<str>> = owed.collect();
        let owed = owed.iter().map(AsRef::as_ref);
        let texts = owed.chain(texts.iter().copied()).map(kept_text);
        if left.holds(texts.clone()).is_ok() {
            return Ok(());
        }
        let newest = self.newest().await?.text;
        let mut before = newest.as_str();
        let new = texts.filter(|text| std::mem::replace(&mut before, text) != *text);
        left.holds(new).map_err(DocRefusal::NoRoom)
    }

    async fn version_typing(&mut self) -> Result<(), DocRefusal> {
        self.ready()?;
        if !self.has_unversioned() {
            return Ok(());
        }
        self.save_unchanged(None).await
    }

    async fn save_unchanged(&mut self, save: Option<&Save>) -> Result<(), DocRefusal> {
        let text: Arc<str> = self.text()?.into();
        if self.has_unversioned() {
            let room = self.room_for_versions(&[&text]).await;
            if let Err(DocRefusal::NoRoom(room)) = room {
                self.is_without(room);
            }
            room?;
        }
        let owes = self.ledger.for_the_text_at(self.log.place())?;
        let answer = self.is_settled().then_some(self.version);
        let fact = Fact {
            owes: owes.into_iter().flatten().collect(),
            answer: save.and(answer),
            ..self.now()
        };
        let at_ms = fact.at_ms;
        let request = save.map(|save| (&save.author.person, &save.request));
        let author = save.map(|save| save.author.clone());
        self.append(request, author, &[], fact).await?;
        self.ledger.owe(owes);
        for owed in owes.into_iter().flatten() {
            self.owe(owed, text.clone(), None, at_ms);
        }
        Ok(())
    }

    pub(super) async fn done(&mut self, id: WriterId) -> Result<u64, DocRefusal> {
        self.log.check_writer(id).await?;
        self.follow_newest().await?;
        if !self.has(id) {
            return Err(DocRefusal::Ended);
        }
        self.version_typing().await?;
        Ok(self.log.place())
    }

    pub(super) fn version_of(&self, head: u64) -> Result<u32, DocRefusal> {
        if self.ledger.in_a_version() < head {
            let room = self.without_room.unwrap_or(NoRoom::Versions);
            return Err(DocRefusal::NoRoom(room));
        }
        Ok(self.version)
    }

    async fn located(&mut self, save: &Save, before: &str) -> Result<LocatedEdits, DocRefusal> {
        let located = match &save.new {
            NewText::Edits(edits) => locate(before, edits).map_err(DocRefusal::Edit),
            NewText::Whole { base, text } | NewText::Replacement { base, text } => {
                let read = *base == self.version && self.is_settled();
                read.then(|| LocatedEdits {
                    splices: replacement(before, text).into_iter().collect(),
                    text: text.clone(),
                })
                .ok_or(DocRefusal::Stale)
            }
        };
        if located.is_err() {
            self.version_typing().await?;
        }
        let located = located?;
        match (&save.new, &save.author.kind) {
            (NewText::Whole { .. }, AuthorKind::Agent { .. }) => Err(DocRefusal::ReplaceRequired),
            _ => Ok(located),
        }
    }

    pub(super) async fn take_save(&mut self, save: &Save) -> Result<u64, DocRefusal> {
        self.ready()?;
        let person = &save.author.person;
        let named = id(save.request.id.as_str())?;
        let asked = asked_by(person, &save.request, &named);
        if let Some(place) = self.log.answered(Permission::Held, &asked).await? {
            return Ok(place);
        }
        if let Some(thread) = &save.thread {
            let has = self.ports.versions.has_thread(&self.doc, thread).await;
            if !self.unless_gone(has)? {
                return Err(DocRefusal::ThreadGone);
            }
        }
        self.follow_newest().await?;
        let before = self.text()?;
        let located = self.located(save, &before).await?;
        if located.text == before {
            self.save_unchanged(Some(save)).await?;
            return Ok(self.log.place());
        }
        if !fits(0, located.text.len(), self.ports.document_bytes) {
            return Err(DocRefusal::TooLarge);
        }
        let texts = [before.as_str(), located.text.as_str()];
        let typed = usize::from(!self.has_unversioned());
        self.room_for_versions(&texts[typed..]).await?;
        let by = match save.new {
            NewText::Edits(_) | NewText::Whole { .. } => VersionBy::Edit,
            NewText::Replacement { .. } => VersionBy::Replacement,
        };
        let owes = self.ledger.for_an_edit_after(self.log.place(), by)?;
        let fact = Fact {
            owes: owes.into_iter().flatten().collect(),
            thread: save.thread.clone(),
            ..self.now()
        };
        let at_ms = fact.at_ms;
        let author = Some(save.author.clone());
        let request = Some((person, &save.request));
        self.append(request, author, &located.splices, fact).await?;
        self.edited(save, owes, at_ms, [before.into(), located.text.into()]);
        self.edits_since_checkpoint = self.edits_since_checkpoint.saturating_add(1);
        self.checkpoint_when_due(false).await;
        Ok(self.log.place())
    }

    fn edited(&mut self, save: &Save, owes: Owes, at_ms: u64, texts: [Arc<str>; 2]) {
        self.ledger.owe(owes);
        let [before, after] = texts;
        for owed in owes.into_iter().flatten() {
            match owed.by {
                VersionBy::Typing => self.owe(owed, before.clone(), None, at_ms),
                VersionBy::Edit | VersionBy::Replacement => {
                    self.typed(Some(owed.seq), save.author.clone(), at_ms);
                    self.owe(owed, after.clone(), save.thread.clone(), at_ms);
                }
            }
        }
    }

    pub(super) fn next_owed(&self) -> Option<NewVersion> {
        self.owed.first().map(|owed| NewVersion {
            base: self.version,
            ..owed.version.clone()
        })
    }

    pub(super) async fn made(&mut self, seq: u64, version: u32) -> Result<(), DocRefusal> {
        self.ready()?;
        if !self.ledger.is_owed(seq) {
            return Ok(());
        }
        let log = self.ports.log.clone();
        let written = log
            .version_made(&self.doc, self.number(), seq, version)
            .await;
        written.map_err(|error| self.fail(error))?;
        self.ledger.made(seq);
        self.version = version;
        self.without_room = None;
        self.owed.retain(|owed| owed.version.seq != seq);
        Ok(())
    }

    async fn copy_when_due(&mut self) -> Result<(), DocRefusal> {
        let since = self.log.since_copy();
        if !copy_is_due(since.changes, since.bytes) || self.ledger.next_owed().is_some() {
            return Ok(());
        }
        self.keep_last_of_each_author();
        let fact = Fact {
            unversioned: self.unversioned.clone(),
            ..Fact::default()
        };
        self.log.save_copy(fact).await?;
        self.checkpoint_when_due(true).await;
        Ok(())
    }

    async fn checkpoint_when_due(&mut self, force: bool) {
        let Some((checkpoints, policy)) = self.checkpoints.clone() else {
            return;
        };
        if !force && !policy.should_checkpoint(self.edits_since_checkpoint) {
            return;
        }
        let seq = self.log.place();
        if seq == 0 {
            return;
        }
        let Ok(doc) = self.document() else {
            return;
        };
        let state = doc.state();
        match CheckpointRecord::new(seq, state) {
            Ok(record) => {
                match compact_and_prune(checkpoints.as_ref(), &self.doc, &record, policy).await {
                    Ok(_) => {
                        self.edits_since_checkpoint = 0;
                    }
                    Err(error) => {
                        tracing::warn!(
                            doc = %self.doc,
                            seq,
                            ?error,
                            "live document checkpoint compaction failed"
                        );
                    }
                }
            }
            Err(error) => {
                tracing::warn!(
                    doc = %self.doc,
                    seq,
                    ?error,
                    "live document checkpoint could not be built"
                );
            }
        }
    }

    fn keep_last_of_each_author(&mut self) {
        let mut by_author: Vec<Typed> = Vec::new();
        for typed in std::mem::take(&mut self.unversioned) {
            match by_author.iter_mut().find(|one| one.author == typed.author) {
                Some(one) => one.seq = typed.seq,
                None => by_author.push(typed),
            }
        }
        by_author.sort_by_key(|typed| typed.seq);
        self.unversioned = by_author;
    }

    pub(super) fn show_outside(
        &mut self,
        id: WriterId,
        shown: OutsidePresence,
    ) -> Result<(), DocRefusal> {
        let shown = ShownOutside {
            author: from_outside(&shown.person),
            writer: shown.writer,
            data: shown.data,
        };
        Ok(self.log.show_outside(id, shown)?)
    }

    pub(super) fn presence(
        &mut self,
        id: WriterId,
        data: Option<Vec<u8>>,
    ) -> Result<(), DocRefusal> {
        Ok(self.log.show_self(id, data)?)
    }

    pub(super) fn disconnect(&mut self, id: WriterId, reason: ConnectionEnd) {
        self.log.disconnect(id, reason);
        self.note_writers();
    }

    fn note_writers(&mut self) {
        let writers = || self.log.members().filter(|one| one.can_write);
        let now = Writers {
            here: writers().any(|one| one.is_shown),
            anywhere: writers().next().is_some(),
        };
        let before = std::mem::replace(&mut self.had_writers, now);
        let last_left = before.here && !now.here;
        self.last_left = (self.last_left || last_left) && !now.here;
        if last_left || (before.anywhere && !now.anywhere) {
            self.without_room = None;
        }
    }

    pub(super) async fn tend(&mut self) {
        if self.ready().is_err() {
            return;
        }
        self.log.let_go();
        if clock::now() - self.access_asked >= LOOK_AGAIN {
            self.access_asked = clock::now();
            self.access_changed(None).await;
            if self.ended().is_some() {
                return;
            }
        }
        self.note_writers();
        let due = self.timer.is_due(self.ports.clock.now_ms());
        let mut capped = self.without_room.is_some();
        let is_carried_for = self.log.members().any(|one| !one.is_shown);
        let nobody_types = !self.had_writers.here && (self.last_left || !is_carried_for);
        if due || (nobody_types && self.without_room.is_none()) {
            match self.version_typing().await {
                Ok(()) => self.last_left = false,
                Err(refusal) => {
                    tracing::warn!(doc = %self.doc, ?refusal, "a version was not made");
                    capped = matches!(refusal, DocRefusal::NoRoom(_));
                }
            }
            if self.ended().is_some() {
                return;
            }
        }
        if let Err(refusal) = self.copy_when_due().await {
            tracing::warn!(doc = %self.doc, ?refusal, "a live document's log was not copied");
        }
        let settled = self.owed.is_empty() && (capped || !self.has_unversioned());
        if settled && self.log.members().next().is_none() {
            self.end(ConnectionEnd::Idle);
        }
    }

    pub(super) async fn access_changed(&mut self, person: Option<&PersonId>) {
        let is_asked = |one: &PersonId| person.is_none_or(|person| person == one);
        self.log.ask_again(is_asked).await;
    }
}
