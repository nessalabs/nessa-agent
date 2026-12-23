use nessa_auth::domain::{AppNamespace, OrganizationId};
use nessa_docs::application::{
    AccessAsk, DocLog, DocMerge, DocPorts, Draws, JoinedDoc, LiveDocs, LiveEvent, LiveId,
    MergedDoc, NewText, Piece, Save,
};
use nessa_docs::domain::{
    Author, AuthorKind, Caller, ConnectionEnd, DocId, DocRefusal, PersonId, Request, RequestId,
};
use nessa_docs::infrastructure::{OsDraws, SqlDocLog, YrsMerge, SCHEMA};
use nessa_docs::stand_ins::{
    Fault, Faults, ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions, PlainMerge,
};
use nessa_docs_core::edits::{Splice, TextEdit};
use nessa_sql::{Epoch, SqlStore};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const CAP: usize = 8;
pub const LIMIT: usize = 64 * 1024;

pub fn merges() -> [Arc<dyn DocMerge>; 2] {
    [Arc::new(YrsMerge), Arc::new(PlainMerge)]
}

pub fn fails_after(faults: &Faults, calls: usize) {
    for _ in 0..calls {
        faults.push(Fault::Slow(Arc::new(Semaphore::new(1))));
    }
    faults.push(Fault::Offline);
}

pub fn person(name: &str) -> Author {
    Author {
        kind: AuthorKind::Person,
        person: PersonId::new(name),
        surface: "desktop".into(),
    }
}

pub fn calls(author: Author) -> Caller {
    Caller {
        author,
        organization: OrganizationId::new("org").unwrap(),
        app: AppNamespace::DEFAULT,
    }
}

pub fn agent(person: &str) -> Author {
    Author {
        kind: AuthorKind::Agent {
            lease: "lease-1".into(),
            turn: Some("turn-1".into()),
        },
        person: PersonId::new(person),
        surface: "agent".into(),
    }
}

pub fn sqlite_log() -> (tempfile::TempDir, SqlDocLog) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let log = sqlite_log_in(&dir);
    (dir, log)
}

pub fn sqlite_log_in(dir: &tempfile::TempDir) -> SqlDocLog {
    sqlite_log_with(dir, Arc::new(OsDraws))
}

pub fn sqlite_log_with(dir: &tempfile::TempDir, draws: Arc<dyn Draws>) -> SqlDocLog {
    let file = dir.path().join("private/docs.db");
    let store = SqlStore::sqlite(&file, SCHEMA, Epoch::new(1).unwrap());
    SqlDocLog::new(store.unwrap(), draws)
}

#[derive(Clone)]
pub struct World {
    pub doc: DocId,
    pub log: MemoryDocLog,
    pub versions: MemoryVersions,
    pub access: MemoryAccess,
    pub clock: ManualClock,
    pub ports: DocPorts,
    pub live: Arc<LiveDocs>,
}

impl World {
    pub fn new(merge: Arc<dyn DocMerge>, text: &str) -> Self {
        let log = MemoryDocLog::default();
        Self::on(merge, log.clone(), Arc::new(log), text)
    }

    pub fn sized(merge: Arc<dyn DocMerge>, text: &str, limit: usize) -> Self {
        let mut world = Self::new(merge, text);
        world.ports.document_bytes = limit;
        world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        world
    }

    pub fn on(
        merge: Arc<dyn DocMerge>,
        memory: MemoryDocLog,
        log: Arc<dyn DocLog>,
        text: &str,
    ) -> Self {
        Self::of(DocId::new("doc-1"), merge, memory, log, text)
    }

    pub fn called(doc: DocId, merge: Arc<dyn DocMerge>, text: &str) -> Self {
        let log = MemoryDocLog::default();
        Self::of(doc, merge, log.clone(), Arc::new(log), text)
    }

    fn of(
        doc: DocId,
        merge: Arc<dyn DocMerge>,
        memory: MemoryDocLog,
        log: Arc<dyn DocLog>,
        text: &str,
    ) -> Self {
        let versions = MemoryVersions::new(CAP);
        versions.publish(&doc, text);
        let access = MemoryAccess::default();
        for name in ["ana", "ben"] {
            access.allow(&doc, &PersonId::new(name), Some(AccessAsk::Write));
        }
        access.allow(&doc, &PersonId::new("rae"), Some(AccessAsk::Read));
        let clock = ManualClock::default();
        let ports = DocPorts {
            merge,
            log,
            versions: Arc::new(versions.clone()),
            access: Arc::new(access.clone()),
            clock: Arc::new(clock.clone()),
            document_bytes: LIMIT,
        };
        Self {
            doc,
            log: memory,
            versions,
            access,
            clock,
            live: Arc::new(LiveDocs::new(ports.clone())),
            ports,
        }
    }

    pub async fn restart(&mut self) {
        self.live = Arc::new(LiveDocs::new(self.ports.clone()));
        self.live.recover().await.unwrap();
    }

    pub async fn join(&self, name: &str) -> Window {
        self.try_join(name).await.unwrap()
    }

    pub async fn try_join(&self, name: &str) -> Result<Window, DocRefusal> {
        let joined = self.live.join(&self.doc, calls(person(name)), None).await?;
        Ok(self.window(name, joined))
    }

    pub async fn carrier(&self) -> Window {
        let joined = self
            .live
            .join_unseen(&self.doc, calls(person("ana")), None)
            .await;
        self.window("ana", joined.unwrap())
    }

    fn window(&self, name: &str, joined: JoinedDoc) -> Window {
        let mut copy = self.ports.merge.open(joined.live.writer).unwrap();
        copy.merge(&joined.change).unwrap();
        Window {
            name: name.into(),
            copy,
            joined,
        }
    }

    pub async fn rejoin(&self, window: &mut Window) {
        let state = window.copy.state();
        let caller = calls(person(&window.name));
        let joined = self.live.join(&self.doc, caller, Some(&state)).await;
        window.joined = joined.unwrap();
        window.copy.merge(&window.joined.change).unwrap();
        let mine = window.copy.lacking(None).unwrap();
        self.send(window, &mine).await.unwrap();
    }

    pub async fn send(&self, window: &Window, change: &[u8]) -> Result<u64, DocRefusal> {
        let saved = self.live.change(window.live(), whole(change)).await;
        saved.map(Option::unwrap_or_default)
    }

    pub async fn types(&self, window: &mut Window, after: &str, text: &str) -> u64 {
        let change = window.writes(after, text);
        self.send(window, &change).await.unwrap()
    }

    pub async fn agent(&self, request: &str, edits: &[(&str, &str)]) -> Result<u32, DocRefusal> {
        self.live.save(&self.doc, &edit(request, edits)).await
    }

    pub async fn text(&self) -> String {
        self.live.text(&self.doc).await.unwrap()
    }
}

pub fn whole(data: &[u8]) -> Piece<'_> {
    Piece {
        at: 0,
        data,
        more: false,
    }
}

pub fn asks(request: &str) -> Request {
    Request {
        id: RequestId::new(request),
        ask: format!("ask of {request}"),
    }
}

pub fn edit(request: &str, edits: &[(&str, &str)]) -> Save {
    let edits = edits.iter().map(|(old, new)| TextEdit {
        old: old.to_string(),
        new: new.to_string(),
    });
    Save {
        author: agent("ana"),
        request: asks(request),
        new: NewText::Edits(edits.collect()),
        thread: None,
    }
}

pub struct Window {
    pub name: String,
    pub copy: Box<dyn MergedDoc>,
    pub joined: JoinedDoc,
}

impl Window {
    pub fn live(&self) -> &LiveId {
        &self.joined.live
    }

    pub fn text(&self) -> String {
        self.copy.text()
    }

    pub fn writes(&mut self, after: &str, text: &str) -> Vec<u8> {
        let at = self.text().find(after).unwrap() + after.len();
        self.splice(at, 0, text).unwrap()
    }

    pub fn splice(&mut self, at: usize, delete: usize, insert: &str) -> Option<Vec<u8>> {
        let splice = Splice {
            at,
            delete,
            insert: insert.into(),
        };
        self.copy.splice(&[splice]).unwrap()
    }

    pub async fn event(&mut self) -> Option<LiveEvent> {
        tokio::select! {
            biased;
            event = self.joined.events.next() => event,
            () = tokio::task::yield_now() => None,
        }
    }

    pub async fn catch_up(&mut self) -> Option<ConnectionEnd> {
        while let Some(event) = self.event().await {
            match event {
                LiveEvent::Changed { change, .. } => {
                    self.copy.merge(&change).unwrap();
                }
                LiveEvent::Presence { .. } => {}
                LiveEvent::Ended(reason) => return Some(reason),
            }
        }
        None
    }
}

pub async fn all_agree(world: &World, windows: &mut [&mut Window]) -> String {
    let text = world.text().await;
    for window in windows {
        assert_eq!(window.catch_up().await, None);
        assert_eq!(window.text(), text, "{} sees another text", window.name);
    }
    text
}
