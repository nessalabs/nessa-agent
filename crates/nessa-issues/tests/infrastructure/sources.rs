use super::*;
use crate::application::Opening;
use crate::domain::{
    Actor, Description, Entry, EntryId, EntryKind, ExternalSource, IssueEvent, IssueId,
    IssueNumber, Labels, Priority, Status, Tally, Title,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};

fn store() -> (tempfile::TempDir, LocalIssueStore) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    (directory, store)
}

fn owner() -> Owner {
    Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("p").unwrap(),
    )
}

fn project() -> ProjectId {
    ProjectId::new("ch_a").unwrap()
}

fn github(id: u64) -> SourceKind {
    SourceKind::Github(GithubSource {
        repo_id: id,
        name: GithubRepo::parse("nessalabs/alpha").unwrap(),
    })
}

fn mirror(number: u64) -> (NewIssue, Seeing) {
    let id = IssueId::mint();
    let issue = Issue {
        id: id.clone(),
        number: IssueNumber::new(1).unwrap(),
        project: project(),
        title: Title::new("Fix export").unwrap(),
        description: Description::default(),
        status: Status::Todo,
        priority: Priority::None,
        labels: Labels::default(),
        parent: None,
        external: Vec::new(),
        mirror_of: Some(
            ExternalIssue::parse("github", &format!("nessalabs/alpha#{number}")).unwrap(),
        ),
        created_by: Actor::Tracker(ExternalSource::Github),
        created_at: 1,
        updated_at: 1,
        version: 0,
        change_seq: 0,
        description_source_bytes: None,
        lead: None,
        helpers: Vec::new(),
        tally: Tally::default(),
    };
    let opened = Entry {
        id: EntryId::mint(),
        issue: id,
        at: 1,
        author: Actor::Tracker(ExternalSource::Github),
        kind: EntryKind::Event(IssueEvent::Opened(Box::new(issue.opened()))),
    };
    (
        NewIssue {
            issue,
            opened,
            only_if: Opening::Mirror,
        },
        Seeing {
            repo_id: 7,
            number,
            seen: Seen::Open,
            updated_at: 10,
            body_hash: String::new(),
        },
    )
}

#[tokio::test]
async fn every_source_change_moves_the_version_and_starts_unread() {
    let (_directory, store) = store();
    let put = |kind, expected| store.put_source(owner(), project(), kind, expected, 5);
    let first = put(github(7), None).await.unwrap().unwrap();
    assert_eq!(first.version, 1);
    store
        .finish(owner(), project(), 1, SyncOutcome::Complete, 9, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        put(github(7), Some(1)).await.unwrap().unwrap().synced_at,
        Some(9)
    );
    assert_eq!(
        put(SourceKind::Nessa, Some(2)).await.unwrap(),
        Err(SourceStale)
    );
    assert_eq!(
        put(SourceKind::Nessa, Some(1))
            .await
            .unwrap()
            .unwrap()
            .version,
        2
    );
    let back = put(github(7), None).await.unwrap().unwrap();
    assert_eq!(
        (back.version, back.synced_at, back.watermark),
        (3, None, None)
    );
}

#[tokio::test]
async fn a_write_at_an_old_source_version_keeps_nothing() {
    let (_directory, store) = store();
    store
        .put_source(owner(), project(), github(7), None, 5)
        .await
        .unwrap()
        .unwrap();
    let (new, seeing) = mirror(1);
    assert_eq!(
        store
            .open_mirror(owner(), project(), 2, new, seeing)
            .await
            .unwrap()
            .err(),
        Some(Fenced::SourceMoved)
    );
    assert_eq!(
        store
            .advance(owner(), project(), 2, Some(10), None, 1)
            .await
            .unwrap(),
        Err(Fenced::SourceMoved)
    );
    let (new, seeing) = mirror(1);
    store
        .open_mirror(owner(), project(), 1, new, seeing.clone())
        .await
        .unwrap()
        .unwrap();
    let (again, _) = mirror(1);
    assert_eq!(
        store
            .open_mirror(owner(), project(), 1, again, seeing)
            .await
            .unwrap()
            .err(),
        Some(Fenced::Taken)
    );
    let unmade = ProjectId::new("ch_b").unwrap();
    let pending = store
        .put_pending(owner(), unmade.clone(), github(8), 5)
        .await
        .unwrap();
    assert_eq!(
        store
            .finish(
                owner(),
                unmade,
                pending.version,
                SyncOutcome::Complete,
                9,
                true
            )
            .await
            .unwrap(),
        Err(Fenced::SourceMoved)
    );
}

#[tokio::test]
async fn setting_a_source_keeps_the_state_stored_when_it_writes() {
    let (_directory, store) = store();
    store
        .put_pending(owner(), project(), github(7), 5)
        .await
        .unwrap();
    store
        .arm(owner(), project(), None, 6)
        .await
        .unwrap()
        .unwrap();
    let row = store
        .put_source(owner(), project(), github(8), None, 7)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((row.kind, row.state), (github(8), SourceState::Armed));
    let unmade = ProjectId::new("ch_b").unwrap();
    store
        .put_pending(owner(), unmade.clone(), github(7), 5)
        .await
        .unwrap();
    let row = store
        .put_source(owner(), unmade, github(8), None, 7)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.state, SourceState::Pending);
}

#[tokio::test]
async fn spec_provider_005_github_migration_restart() {
    let (root, store) = store();
    let path = root.path().join("private/issues.sqlite3");
    let row = store
        .put_source(owner(), project(), github(7), None, 5)
        .await
        .unwrap()
        .unwrap();
    let (new, seeing) = mirror(1);
    let issue = store
        .open_mirror(owner(), project(), row.version, new, seeing)
        .await
        .unwrap()
        .unwrap();
    let scan = Scan {
        since: Some(7),
        began: 9,
        offset: 3,
        last: Some(1),
        floor: Some(8),
    };
    store
        .advance(owner(), project(), row.version, Some(7), Some(scan), 3)
        .await
        .unwrap()
        .unwrap();
    let before = store.source(owner(), project()).await.unwrap().unwrap();
    let pending = ProjectId::new("ch_pending").unwrap();
    let made = store
        .put_pending(owner(), pending.clone(), github(8), 5)
        .await
        .unwrap();
    drop(store);
    let db = Connection::open(&path).unwrap();
    let link = mirror_link(&db, &owner(), &project(), 7, 1)
        .unwrap()
        .unwrap();
    assert_eq!(link.issue, issue.id);
    db.execute_batch(
        "DROP TABLE provider_writes; DROP TABLE provider_scan_items; DROP TABLE provider_links; DROP TABLE provider_scopes; DROP TABLE provider_receipts; ALTER TABLE project_sources DROP COLUMN provider_checkpoint; ALTER TABLE project_sources DROP COLUMN provider_registration; PRAGMA user_version = 4;",
    )
    .unwrap();
    drop(db);

    let provider = ProjectId::new("default").unwrap();
    let registration = SourceKind::Provider(uuid::Uuid::new_v4());
    for version in [0, 1] {
        let (store, reset) = LocalIssueStore::open_or_reset(&path).unwrap();
        assert!(!reset);
        assert_eq!(
            store.source(owner(), project()).await.unwrap().unwrap(),
            before
        );
        assert_eq!(
            store
                .source(owner(), pending.clone())
                .await
                .unwrap()
                .unwrap(),
            made
        );
        let db = Connection::open(&path).unwrap();
        assert_eq!(read_id(&db, &owner(), &issue.id).unwrap().unwrap(), issue);
        assert_eq!(
            mirror_link(&db, &owner(), &project(), 7, 1)
                .unwrap()
                .unwrap(),
            link
        );
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            7
        );
        if version == 1 {
            let saved = store
                .source(owner(), provider.clone())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(saved.kind, registration);
            assert_eq!(saved.version, 1);
            assert!(saved.syncing().is_none());
        }
        let put = |kind, expected| store.put_source(owner(), provider.clone(), kind, expected, 5);
        assert_eq!(
            put(registration.clone(), Some(version))
                .await
                .unwrap()
                .unwrap()
                .version,
            1
        );
        assert_eq!(
            put(SourceKind::Nessa, None).await.unwrap(),
            Err(SourceStale)
        );
        assert_eq!(
            put(SourceKind::Nessa, Some(0)).await.unwrap(),
            Err(SourceStale)
        );
        assert_eq!(
            store.armed_github().await.unwrap(),
            [(owner(), project(), 7)]
        );
    }
}

#[test]
fn a_failed_provider_upgrade_preserves_the_existing_file() {
    let (root, store) = store();
    drop(store);
    let path = root.path().join("private/issues.sqlite3");
    let db = Connection::open(&path).unwrap();
    let incarnation = || {
        db.query_row(
            "SELECT value FROM store_meta WHERE key='incarnation'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    let before = incarnation();
    db.execute_batch("PRAGMA user_version = 4;").unwrap();
    assert!(matches!(
        LocalIssueStore::open_or_reset(&path),
        Err(nessa_local_database::OpenError::Upgrade { .. })
    ));
    assert_eq!(incarnation(), before);
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        4
    );
    db.execute_batch("DROP TABLE provider_adoptions; DROP TABLE provider_writes; DROP TABLE provider_scan_items; DROP TABLE provider_links; DROP TABLE provider_scopes; DROP TABLE provider_receipts; ALTER TABLE project_sources DROP COLUMN provider_checkpoint; ALTER TABLE project_sources DROP COLUMN provider_registration;")
        .unwrap();
    assert!(!LocalIssueStore::open_or_reset(&path).unwrap().1);
    assert_eq!(incarnation(), before);
}

#[tokio::test]
async fn spec_provider_013_atomic_resume() {
    use crate::application::provider::Address;
    use uuid::Uuid;
    let (root, store) = store();
    let path = root.path().join("private/issues.sqlite3");
    let binding = Binding {
        owner: owner(),
        project: project(),
        version: 1,
        registration: Uuid::new_v4(),
    };
    store
        .put_source(
            owner(),
            project(),
            SourceKind::Provider(binding.registration),
            Some(0),
            1,
        )
        .await
        .unwrap()
        .unwrap();
    let first = store.checkpoint(binding.clone()).await.unwrap();
    let put = |handle: &str, item: &str| {
        (
            handle.to_owned(),
            Some((
                crate::application::provider::ContentKind::Issue,
                Address {
                    item: item.to_owned(),
                    version: format!("version-{item}"),
                },
            )),
        )
    };
    let page = |more| ShareablePage {
        cursor: if more { "next?opaque=#1" } else { "done-🍁" }.to_owned(),
        more,
        operation: Uuid::new_v4(),
        credential_id: "caller".to_owned(),
        changes: if more {
            vec![put("same", "A-1")]
        } else {
            vec![put("same", "B-2"), put("other", "A-1")]
        },
    };
    store
        .apply_page(binding.clone(), first.clone(), page(true))
        .await
        .unwrap();
    assert!(store
        .apply_page(binding.clone(), first, page(true))
        .await
        .is_err());
    let saved = store.checkpoint(binding.clone()).await.unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE project_sources SET provider_checkpoint=json_remove(provider_checkpoint, '$.descriptors.same.kind')", []).unwrap();
    assert!(store.checkpoint(binding.clone()).await.unwrap() == saved);
    let mut changed = page(false);
    changed.changes[0].1.as_mut().unwrap().0 = crate::application::provider::ContentKind::Review;
    changed.changes.insert(0, ("same".to_owned(), None));
    assert!(store
        .apply_page(binding.clone(), saved.clone(), changed)
        .await
        .is_err());
    assert!(store.checkpoint(binding.clone()).await.unwrap() == saved);
    db.execute_batch("CREATE TRIGGER interrupt BEFORE INSERT ON provider_receipts BEGIN SELECT RAISE(ABORT,'stop'); END").unwrap();
    assert!(store
        .apply_page(binding.clone(), saved.clone(), page(false))
        .await
        .is_err());
    drop(store);
    let store = LocalIssueStore::open(&path).unwrap();
    assert!(store.checkpoint(binding.clone()).await.unwrap() == saved);
    db.execute_batch("DROP TRIGGER interrupt").unwrap();
    store
        .apply_page(binding.clone(), saved.clone(), page(false))
        .await
        .unwrap();
    assert!(store
        .apply_page(binding.clone(), saved.clone(), page(false))
        .await
        .is_err());
    let after = store.checkpoint(binding.clone()).await.unwrap();
    assert_eq!(after.cursor.as_deref(), Some("done-🍁"));
    assert_eq!(after.revision, 2);
    assert_eq!(after.descriptors["same"].id, saved.descriptors["same"].id);
    assert_ne!(after.descriptors["same"].id, after.descriptors["other"].id);
    assert_eq!(
        db.query_row("SELECT count(*) FROM provider_receipts", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        2
    );
    store
        .put_source(owner(), project(), SourceKind::Nessa, Some(1), 2)
        .await
        .unwrap()
        .unwrap();
    assert!(store.apply_page(binding, after, page(true)).await.is_err());
}

#[path = "github_handoff.rs"]
mod github_handoff;
