use super::*;
use crate::application::MirrorStore;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};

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

#[tokio::test]
async fn every_source_change_moves_the_version_and_starts_unread() {
    let (_directory, store) = store();
    let put = |kind, expected| store.put_source(owner(), project(), kind, expected, 5);
    let first = put(github(7), None).await.unwrap().unwrap();
    assert_eq!(first.version, 1);
    store
        .mirror_synced(
            crate::application::MirrorBinding {
                owner: owner(),
                project: project(),
                registration: crate::application::GITHUB_REGISTRATION.to_owned(),
                version: 1,
            },
            SyncOutcome::Complete,
            9,
        )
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
    assert_eq!((back.version, back.synced_at), (3, None));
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
        Err(nessa_data::local::OpenError::Upgrade { .. })
    ));
    assert_eq!(incarnation(), before);
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        4
    );
    db.execute_batch("DROP TABLE provider_adoptions; DROP TABLE provider_writes; DROP TABLE provider_scan_items; DROP TABLE provider_links; DROP TABLE provider_scopes; DROP TABLE provider_receipts; ALTER TABLE project_sources DROP COLUMN provider_checkpoint; ALTER TABLE project_sources DROP COLUMN provider_registration; ALTER TABLE issues DROP COLUMN asked; ALTER TABLE entries DROP COLUMN asked; ALTER TABLE issues DROP COLUMN created_by_app; ALTER TABLE entries DROP COLUMN author_app;")
        .unwrap();
    assert!(!LocalIssueStore::open_or_reset(&path).unwrap().1);
    assert_eq!(incarnation(), before);
}
