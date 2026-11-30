//! The store's own checks on source writes, each in its transaction.
use super::*;
use crate::application::Opening;
use crate::domain::{
    Actor, Description, Entry, EntryId, EntryKind, ExternalSource, IssueEvent, IssueId,
    IssueNumber, Labels, Priority, Status, Tally, Title,
};

fn store() -> (tempfile::TempDir, LocalIssueStore) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    (directory, store)
}

fn owner() -> Owner {
    Owner::new(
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
    // The same setting again changes nothing.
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
    // One mirror per outside issue.
    let (again, _) = mirror(1);
    assert_eq!(
        store
            .open_mirror(owner(), project(), 1, again, seeing)
            .await
            .unwrap()
            .err(),
        Some(Fenced::Taken)
    );
    // A pending source fences too: nothing syncs a project not yet made.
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
    // A setting that saw the source pending lands after the create armed it:
    // the store's own state stands, so the project keeps syncing.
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
    // And one still pending stays pending.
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
