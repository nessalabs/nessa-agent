use crate::world::{agent, all_agree, merges, person, World, CAP};
use nessa_artifacts::application::{
    ArtifactBytes, ArtifactOwner, ArtifactRecords, ArtifactStore, ArtifactWrite, CommentWrite,
    VersionAsk, VersionDraft, WriteTarget,
};
use nessa_artifacts::domain::{
    CommentAuthorKind, CommentChange, CommentId, CommentText, Place, MAX_VERSIONS,
};
use nessa_artifacts::infrastructure::{
    ArtifactFiles, Faults, FaultyBytes, FaultyRecords, Gate, MemoryBytes, MemoryRecords,
    RecordsFault, SqlArtifactRecords, SCHEMA,
};
use nessa_auth::domain::{AppNamespace, OrganizationId, Owner, PrincipalId};
use nessa_docs::application::{DocVersions, LiveDocs, NewVersion, VersionRefusal};
use nessa_docs::domain::{Author, DocId, DocRefusal, NoRoom, ThreadId};
use nessa_docs::infrastructure::ArtifactVersions;
use nessa_docs::stand_ins::MemoryVersions;
use nessa_docs_core::saved_log::VersionBy;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_sdk::domain::common::value_objects::MediaType;
use nessa_sql::{BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlStore};
use std::sync::Arc;

struct Shelf {
    store: ArtifactStore,
    faults: Faults<RecordsFault>,
    _files: Option<tempfile::TempDir>,
}

impl Shelf {
    fn over(
        records: Arc<dyn ArtifactRecords>,
        bytes: Arc<dyn ArtifactBytes>,
        files: Option<tempfile::TempDir>,
    ) -> Self {
        let faults = Faults::default();
        let records = FaultyRecords::new(records, faults.clone());
        let bytes = FaultyBytes::new(bytes, Faults::default());
        Self {
            store: ArtifactStore::new(Arc::new(records), Arc::new(bytes)),
            faults,
            _files: files,
        }
    }

    fn memory() -> Self {
        Self::over(
            Arc::<MemoryRecords>::default(),
            Arc::<MemoryBytes>::default(),
            None,
        )
    }

    fn sql(open: impl FnOnce(&std::path::Path) -> SqlStore) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("private");
        nessa_local_storage::create_directory(&root).unwrap();
        let records = SqlArtifactRecords::new(open(&root.join("artifacts.db")));
        let files = ArtifactFiles::open(root.join("files")).unwrap();
        Self::over(Arc::new(records), Arc::new(files), Some(dir))
    }

    fn sqlite() -> Self {
        Self::sql(|path| SqlStore::sqlite(path, SCHEMA, Epoch::new(1).unwrap()).unwrap())
    }

    async fn publish(&self, media_type: &str, content: &[u8]) -> DocId {
        let id = ArtifactId::from_bytes(*b"a-live-document!");
        let person = PrincipalId::new("ana").unwrap();
        let write = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner: ArtifactOwner {
                    owner: Owner::person(OrganizationId::new("org").unwrap(), person),
                    app: AppNamespace::DEFAULT,
                },
                name: ArtifactName::new("plan.md").unwrap(),
                fresh: id,
                place: Place::Top,
            },
            ask: VersionAsk::Publish,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse(media_type).unwrap(),
                source: ArtifactSource::Person,
                author: ActionContext::new("ana", "desktop", "publish").unwrap(),
                contributors: Vec::new(),
                recorded_at_ms: 1,
            },
        };
        self.store.write(content.into(), write).await.unwrap();
        DocId::new(id.to_string())
    }

    async fn delete(&self, doc: &DocId) {
        let by = ActionContext::new("ana", "desktop", "delete").unwrap();
        let id = ArtifactId::parse(doc.as_str()).unwrap();
        self.store.delete(id, by, 9).await.unwrap();
    }

    async fn authors(&self, doc: &DocId) -> Vec<(u32, String, Vec<String>, bool)> {
        let id = ArtifactId::parse(doc.as_str()).unwrap();
        let versions = self.store.versions(id).await.unwrap();
        let mut told: Vec<_> = versions
            .iter()
            .map(|version| {
                let name = |by: &ActionContext| by.principal_id().to_owned();
                let agents = matches!(version.source, ArtifactSource::Lease { .. });
                let contributors = version.contributors.iter().map(name).collect();
                (version.number, name(&version.author), contributors, agents)
            })
            .collect();
        told.sort();
        told
    }

    async fn world(&self, text: &str) -> World {
        let doc = self.publish("text/markdown", text.as_bytes()).await;
        let [yrs, _] = merges();
        let mut world = World::called(doc, yrs, text);
        world.ports.versions = Arc::new(ArtifactVersions::new(self.store.clone()));
        world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        world
    }
}

fn new_version(seq: u64, base: u32, text: &str, by: VersionBy, author: Author) -> NewVersion {
    NewVersion {
        seq,
        base,
        text: text.into(),
        by,
        thread: None,
        contributors: vec![person("ben"), author],
        at_ms: seq,
    }
}

async fn versions_contract(versions: &dyn DocVersions, doc: &DocId, cap: u32) {
    let typed = |seq, base, text: &str| {
        let version = new_version(seq, base, text, VersionBy::Typing, person("ana"));
        versions.record(doc, version)
    };
    let newest = || async {
        let newest = versions.newest(doc).await.unwrap();
        (newest.version, newest.text)
    };
    let left = || async { versions.left(doc).await.unwrap().versions };
    assert_eq!(newest().await, (1, "é one".into()));
    assert_eq!(left().await, cap - 1);
    assert_eq!(typed(3, 1, "two").await, Ok(2));
    assert_eq!(typed(3, 1, "two").await, Ok(2));
    let edited = new_version(4, 2, "three", VersionBy::Edit, agent("ana"));
    assert_eq!(versions.record(doc, edited).await, Ok(3));
    assert_eq!(typed(3, 3, "two").await, Ok(2));
    assert_eq!(typed(5, 2, "late").await, Err(VersionRefusal::MovedOn));
    let edited = new_version(5, 2, "late", VersionBy::Edit, agent("ana"));
    let late = versions.record(doc, edited).await;
    assert_eq!(late, Err(VersionRefusal::MovedOn));
    assert_eq!(typed(6, 3, "three").await, Ok(3));
    assert_eq!(newest().await, (3, "three".into()));
    for made in 4..=cap {
        let text = made.to_string();
        assert_eq!(typed(u64::from(made) + 6, made - 1, &text).await, Ok(made));
    }
    assert_eq!(left().await, 0);
    assert_eq!(
        typed(900, cap, "over").await,
        Err(VersionRefusal::NoRoom(NoRoom::Versions))
    );
    assert_eq!(typed(901, cap, &cap.to_string()).await, Ok(cap));
}

async fn is_gone(versions: &dyn DocVersions, doc: &DocId) {
    let gone = Err(VersionRefusal::Gone);
    assert_eq!(versions.newest(doc).await.map(|_| 0), gone);
    assert_eq!(versions.left(doc).await.map(|_| 0), gone);
    let version = new_version(990, 1, "x", VersionBy::Typing, person("ana"));
    assert_eq!(versions.record(doc, version).await, gone);
}

async fn store_contract(shelf: Shelf) {
    let versions = ArtifactVersions::new(shelf.store.clone());
    let doc = shelf.publish("text/markdown", "é one".as_bytes()).await;
    versions_contract(&versions, &doc, MAX_VERSIONS).await;
    is_gone(&versions, &DocId::new("no-such-id")).await;
    is_gone(&versions, &DocId::new("0".repeat(32))).await;
    let ana_and_ben = vec!["ben".to_owned(), "ana".to_owned()];
    let authors = shelf.authors(&doc).await;
    let told = |number, agents| (number, "ana".to_owned(), ana_and_ben.clone(), agents);
    assert_eq!(authors[1..3], [told(2, false), told(3, true)]);
    shelf.delete(&doc).await;
    is_gone(&versions, &doc).await;
}

#[tokio::test]
async fn spec_livedoc_012_versions_contract() {
    let versions = MemoryVersions::new(CAP);
    let doc = DocId::new("doc");
    versions.publish(&doc, "é one");
    versions_contract(&versions, &doc, u32::try_from(CAP).unwrap()).await;
    is_gone(&versions, &DocId::new("no-such-id")).await;
    versions.delete(&doc);
    is_gone(&versions, &doc).await;

    store_contract(Shelf::memory()).await;
    store_contract(Shelf::sqlite()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_livedoc_012_versions_contract_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres contract did not run");
        return;
    };
    let open = move |_: &std::path::Path| {
        let target = PostgresTarget {
            database: BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
            schema: format!("live_doc_versions_{}", std::process::id()),
        };
        SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap()
    };
    let shelf = tokio::task::spawn_blocking(move || Shelf::sql(open));
    store_contract(shelf.await.unwrap()).await;
}

#[tokio::test]
async fn spec_livedoc_012_only_markdown_opens() {
    for (media_type, content) in [
        ("text/html", &b"<p>"[..]),
        ("image/png", b"png"),
        ("text/markdown", b"\xff"),
    ] {
        let shelf = Shelf::memory();
        let doc = shelf.publish(media_type, content).await;
        let versions = ArtifactVersions::new(shelf.store.clone());
        let newest = versions.newest(&doc).await;
        assert_eq!(newest, Err(VersionRefusal::NotADocument), "{media_type}");
    }
}

#[tokio::test]
async fn spec_livedoc_002_two_people_and_an_agent_on_the_artifact_store() {
    let shelf = Shelf::sqlite();
    let mut world = shelf.world("# Plan\n\nship it\n").await;
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let from_ana = ana.writes("# Plan", " 😀");
    let from_ben = ben.writes("ship it", " soon");
    world.send(&ben, &from_ben).await.unwrap();
    world.send(&ana, &from_ana).await.unwrap();
    assert_eq!(world.agent("r1", &[("soon", "today")]).await, Ok(3));
    let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
    assert_eq!(text, "# Plan 😀\n\nship it today\n");

    world.types(&mut ana, "today", "!").await;
    world.clock.advance(VERSION_AFTER_MS);
    world.live.tick().await;
    world.restart().await;
    assert_eq!(world.text().await, "# Plan 😀\n\nship it today!\n");
    let newest = world.ports.versions.newest(&world.doc).await.unwrap();
    assert_eq!((newest.version, newest.text), (4, world.text().await));
    let authors = shelf.authors(&world.doc).await;
    let agents: Vec<_> = authors.iter().map(|version| version.3).collect();
    assert_eq!(agents, [false, false, true, false]);
    assert_eq!(authors[1].2, ["ben", "ana"]);

    shelf.delete(&world.doc).await;
    world.restart().await;
    let gone = world.live.text(&world.doc).await;
    assert_eq!(gone, Err(DocRefusal::NotFound));
}

#[tokio::test]
async fn spec_livedoc_009_any_lost_answer_from_the_artifact_store() {
    let mut lost = 0;
    for before in 0..8 {
        let shelf = Shelf::memory();
        let mut world = shelf.world("one").await;
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        for _ in 0..before {
            let gate = Gate::default();
            gate.open();
            shelf.faults.next(RecordsFault::Slow(gate));
        }
        shelf.faults.next(RecordsFault::OutcomeLost);
        let done = world.live.done(ana.live()).await;
        assert!(matches!(done, Ok(2) | Err(DocRefusal::Unavailable)));
        lost += usize::from(done.is_err());
        let id = ArtifactId::parse(world.doc.as_str()).unwrap();
        for _ in 0..=before {
            let _ = shelf.store.artifact(id).await;
        }
        world.restart().await;
        let edited = world.agent("r1", &[("two", "2")]).await;
        assert_eq!(edited, Ok(3), "after {before} calls");
        assert_eq!(world.text().await, "one 2");
        assert_eq!(shelf.authors(&world.doc).await.len(), 3);
    }
    assert!(lost > 2 && lost < 8, "{lost} answers were lost");
}

#[tokio::test]
async fn spec_livedoc_012_an_emptied_document() {
    let shelf = Shelf::sqlite();
    let mut world = shelf.world("gone").await;
    let mut ana = world.join("ana").await;
    let clear = ana.splice(0, 4, "").unwrap();
    world.send(&ana, &clear).await.unwrap();
    assert_eq!(world.live.done(ana.live()).await, Ok(2));
    world.restart().await;
    assert_eq!(world.text().await, "");
    let newest = world.ports.versions.newest(&world.doc).await.unwrap();
    assert_eq!((newest.version, newest.text.as_str()), (2, "\n"));
}

#[tokio::test]
async fn spec_livedoc_012_a_persons_version_is_theirs() {
    let shelf = Shelf::memory();
    let doc = shelf.publish("text/markdown", b"one").await;
    let versions = ArtifactVersions::new(shelf.store.clone());
    let mut typed = new_version(2, 1, "two", VersionBy::Typing, person("ana"));
    typed.contributors.push(agent("cy"));
    assert_eq!(versions.record(&doc, typed).await, Ok(2));
    let everyone = vec!["ben".into(), "ana".into(), "cy".into()];
    let made = shelf.authors(&doc).await.pop();
    assert_eq!(made, Some((2, "ana".into(), everyone, false)));
}

#[tokio::test]
async fn spec_livedoc_018_the_artifact_store_says_what_a_version_was_made_for() {
    let shelf = Shelf::memory();
    let doc = shelf.publish("text/markdown", b"one\n\ntwo").await;
    let versions = ArtifactVersions::new(shelf.store.clone());
    let id = ArtifactId::parse(doc.as_str()).unwrap();
    let comment = CommentId::from_bytes([7; 16]);
    let thread = ThreadId::new(comment.to_string());
    for unknown in [&thread, &ThreadId::new("no-such-id")] {
        assert_eq!(versions.has_thread(&doc, unknown).await, Ok(false));
    }
    let write = CommentWrite {
        artifact: id,
        by: ActionContext::new("ana", "desktop", "ask").unwrap(),
        written_by: CommentAuthorKind::Person,
        execution: None,
        at_ms: 1,
        change: CommentChange::Thread {
            id: comment,
            version: 1,
            anchor: None,
            text: CommentText::new("shorter").unwrap(),
        },
    };
    shelf.store.comment(write).await.unwrap();
    assert_eq!(versions.has_thread(&doc, &thread).await, Ok(true));
    let mut edit = new_version(2, 1, "one\n\n2", VersionBy::Edit, agent("ana"));
    edit.thread = Some(thread);
    assert_eq!(versions.record(&doc, edit).await, Ok(2));
    let replaced = new_version(3, 2, "1\n\n2", VersionBy::Replacement, agent("ana"));
    assert_eq!(versions.record(&doc, replaced).await, Ok(3));
    let mut made = shelf.store.versions(id).await.unwrap();
    made.sort_by_key(|version| version.number);
    let overridden = |at: usize| {
        let replaced = made[at].replaced.as_ref();
        replaced.map(|replaced| replaced.overridden().to_vec())
    };
    assert_eq!(made[1].comment, Some(comment.as_artifact_id()));
    assert_eq!(overridden(1), None);
    assert_eq!((made[2].comment, overridden(2)), (None, Some(vec![0])));
}
