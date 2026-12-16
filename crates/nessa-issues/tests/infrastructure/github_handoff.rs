use super::*;
use crate::application::{
    provider::{Address, ContentKind, Descriptor},
    IssueStore,
};
use crate::domain::PersonMove;
use serde_json::{json, Value};
use uuid::Uuid;

fn opening(native: bool) -> NewIssue {
    let (mut new, _) = mirror(7);
    let reference = ExternalIssue::parse("github", "before/demo#7").unwrap();
    new.issue.external = vec![reference.clone()];
    new.issue.mirror_of = (!native).then_some(reference);
    new.issue.title = Title::new(if native { "Native task" } else { "Synthetic" }).unwrap();
    if native {
        new.issue.created_by = Actor::Person(PrincipalId::new("p").unwrap());
        new.only_if = Opening::InNessaProject;
    }
    new.opened.author = new.issue.created_by.clone();
    new.opened.kind = EntryKind::Event(IssueEvent::Opened(Box::new(new.issue.opened())));
    new
}

fn shareable(input: &Value) -> Result<ShareablePage, StoreError> {
    let page = &input["page"];
    let row = &page["changes"][0];
    let handle = "I_synthetic-7";
    if input["classification"] != "shareable"
        || page["more"] != false
        || page["changes"].as_array().map(Vec::len) != Some(1)
        || row["kind"] != "put"
        || row["contentKind"] != "issue"
        || row["handle"] != handle
        || row["address"] != json!({"scope":"repository-42","item":"before/demo#7"})
    {
        return Err(StoreError::Unavailable);
    }
    let version = row["version"].as_str().unwrap().to_owned();
    let cursor = page["cursor"].as_str().unwrap().to_owned();
    let address = Address {
        item: row["address"]["item"].as_str().unwrap().to_owned(),
        version,
    };
    Ok(ShareablePage {
        changes: vec![(handle.into(), Some((ContentKind::Issue, address)))],
        cursor,
        more: false,
        operation: Uuid::new_v4(),
        credential_id: "synthetic".into(),
    })
}

struct Pair {
    binding: Binding,
    legacy: SourceRow,
    mirror: Issue,
    native: Issue,
}

impl Pair {
    async fn seed(store: &LocalIssueStore) -> Self {
        let native = store.create(owner(), opening(true)).await.unwrap().unwrap();
        let source = SourceKind::Github(GithubSource {
            repo_id: 42,
            name: GithubRepo::parse("before/demo").unwrap(),
        });
        let row = store
            .put_source(owner(), project(), source, None, 2)
            .await
            .unwrap()
            .unwrap();
        let (_, mut seeing) = mirror(7);
        seeing.repo_id = 42;
        let mirror = store
            .open_mirror(owner(), project(), row.version, opening(false), seeing)
            .await
            .unwrap()
            .unwrap();
        assert_ne!(native.id, mirror.id);
        assert_eq!(native.external, mirror.external);
        assert_eq!(native.external.len(), 1);
        assert!(!native.is_mirror() && mirror.is_mirror());
        store
            .advance(owner(), project(), row.version, Some(10), None, 1)
            .await
            .unwrap()
            .unwrap();
        store
            .finish(
                owner(),
                project(),
                row.version,
                SyncOutcome::Complete,
                11,
                true,
            )
            .await
            .unwrap()
            .unwrap();
        let legacy = store.source(owner(), project()).await.unwrap().unwrap();
        assert_eq!(legacy.watermark, Some(10));
        let binding = Binding {
            owner: owner(),
            project: project(),
            registration: Uuid::new_v4(),
            version: legacy.version + 1,
        };
        Self {
            binding,
            legacy,
            mirror,
            native,
        }
    }

    fn apply(
        &self,
        db: &mut Connection,
        input: &Value,
        expected: &Checkpoint,
    ) -> Result<(), StoreError> {
        let page = shareable(input)?;
        let [(handle, Some((_, address)))] = page.changes.as_slice() else {
            return Err(StoreError::Unavailable);
        };
        let tx = begin(db)?;
        let link = mirror_link(&tx, &owner(), &project(), 42, 7)?.ok_or(StoreError::Unavailable)?;
        if link.issue != self.mirror.id {
            return Err(StoreError::Unavailable);
        }
        let source = read_source(&tx, &owner(), &project())?.ok_or(StoreError::Unavailable)?;
        if source == self.legacy {
            write_source(
                &tx,
                &owner(),
                &project(),
                &SourceKind::Provider(self.binding.registration),
                SourceState::Armed,
                source.version,
                12,
            )?;
        }
        let mut checkpoint = checkpoint(&tx, &self.binding)?;
        if checkpoint != *expected {
            return Err(StoreError::Unavailable);
        }
        let current = read_id(&tx, &owner(), &link.issue)?.ok_or(StoreError::Unavailable)?;
        if source == self.legacy {
            if current != self.mirror || input["issue"]["workflow"]["state"] != "todo" {
                return Err(StoreError::Unavailable);
            }
            checkpoint.descriptors.insert(
                handle.clone(),
                Descriptor {
                    kind: ContentKind::Issue,
                    id: link.issue.as_str().into(),
                    active: None,
                },
            );
        } else {
            let saved = checkpoint
                .descriptors
                .get(handle)
                .ok_or(StoreError::Unavailable)?;
            if saved.id != link.issue.as_str() {
                return Err(StoreError::Unavailable);
            }
            if saved
                .active
                .as_ref()
                .is_none_or(|active| active.version == address.version)
                || current != self.mirror
                || input["issue"]["workflow"]["state"] != "done"
            {
                return Err(StoreError::Unavailable);
            }
            let change = current
                .person_move(current.version, PersonMove::Close, 13)
                .unwrap();
            let entries = change
                .events
                .iter()
                .map(|event| Entry {
                    id: EntryId::mint(),
                    issue: current.id.clone(),
                    at: 13,
                    author: current.created_by.clone(),
                    kind: EntryKind::Event(event.clone()),
                })
                .collect();
            commit_in(&tx, &owner(), current.version, change, entries)?
                .map_err(|_| StoreError::Unavailable)?;
        }
        persist_page(&tx, &self.binding, checkpoint, page)?;
        tx.commit().map_err(failed)
    }
}

fn verify(db: &Connection, pair: &Pair, expected: &Issue, receipts: i64) {
    assert_eq!(
        read_id(db, &owner(), &pair.native.id).unwrap().unwrap(),
        pair.native
    );
    assert_eq!(
        read_id(db, &owner(), &pair.mirror.id).unwrap().unwrap(),
        *expected
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM issues", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM provider_receipts", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        receipts
    );
}

#[tokio::test]
async fn spec_provider_017_github_handoff() {
    let pages: Value = serde_json::from_str(include_str!(
        "../../../../protocol/providers/github-handoff.json"
    ))
    .unwrap();
    let (root, store) = store();
    let path = root.path().join("private/issues.sqlite3");
    let pair = Pair::seed(&store).await;
    drop(store);
    let fallback = path.with_file_name("legacy.sqlite3");
    nessa_local_storage::open(&fallback, nessa_local_storage::OpenMode::CreateNew).unwrap();
    let mut db = Connection::open(&path).unwrap();
    db.execute("VACUUM INTO ?1", [fallback.to_str().unwrap()])
        .unwrap();
    let empty = Checkpoint::default();
    for (key, value) in [
        ("/classification", "localOnly"),
        ("/page/changes/0/address/scope", "repository-43"),
        ("/page/changes/0/handle", "different-node"),
    ] {
        let mut invalid = pages[0].clone();
        *invalid.pointer_mut(key).unwrap() = json!(value);
        assert!(pair.apply(&mut db, &invalid, &empty).is_err());
    }
    let interrupt="CREATE TRIGGER interrupt BEFORE INSERT ON provider_receipts BEGIN SELECT RAISE(ABORT,'stop'); END";
    db.execute_batch(interrupt).unwrap();
    assert!(pair.apply(&mut db, &pages[0], &empty).is_err());
    assert_eq!(
        read_source(&db, &owner(), &project()).unwrap().unwrap(),
        pair.legacy
    );
    verify(&db, &pair, &pair.mirror, 0);
    db.execute_batch("DROP TRIGGER interrupt").unwrap();
    pair.apply(&mut db, &pages[0], &empty).unwrap();
    let saved = checkpoint(&db, &pair.binding).unwrap();
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.descriptors.len(), 1);
    assert_eq!(
        saved.descriptors["I_synthetic-7"].id,
        pair.mirror.id.as_str()
    );
    assert_eq!(saved.cursor.as_deref(), pages[0]["page"]["cursor"].as_str());
    drop(db);
    let store = LocalIssueStore::open(&path).unwrap();
    assert!(store.checkpoint(pair.binding.clone()).await.unwrap() == saved);
    assert!(store.armed_github().await.unwrap().is_empty());
    for before in [&empty, &saved] {
        assert!(store
            .apply_page(
                pair.binding.clone(),
                before.clone(),
                shareable(&pages[0]).unwrap()
            )
            .await
            .is_err());
    }
    drop(store);
    let mut db = Connection::open(&path).unwrap();
    assert!(checkpoint(&db, &pair.binding).unwrap() == saved);
    verify(&db, &pair, &pair.mirror, 1);
    assert!(pair.apply(&mut db, &pages[1], &empty).is_err());
    let mut reused_version = pages[1].clone();
    reused_version["page"]["changes"][0]["version"] =
        pages[0]["page"]["changes"][0]["version"].clone();
    assert!(pair.apply(&mut db, &reused_version, &saved).is_err());
    db.execute_batch(interrupt).unwrap();
    assert!(pair.apply(&mut db, &pages[1], &saved).is_err());
    verify(&db, &pair, &pair.mirror, 1);
    assert!(checkpoint(&db, &pair.binding).unwrap() == saved);
    db.execute_batch("DROP TRIGGER interrupt").unwrap();
    pair.apply(&mut db, &pages[1], &saved).unwrap();
    let after = checkpoint(&db, &pair.binding).unwrap();
    assert_eq!(after.revision, 2);
    assert_eq!(after.cursor.as_deref(), pages[1]["page"]["cursor"].as_str());
    assert_eq!(
        after.descriptors["I_synthetic-7"].id,
        pair.mirror.id.as_str()
    );
    let closed = read_id(&db, &owner(), &pair.mirror.id).unwrap().unwrap();
    assert_eq!(closed.status, Status::Done);
    assert_eq!(closed.version, pair.mirror.version + 1);
    drop(db);
    let store = LocalIssueStore::open(&path).unwrap();
    assert!(store
        .apply_page(
            pair.binding.clone(),
            after.clone(),
            shareable(&pages[1]).unwrap()
        )
        .await
        .is_err());
    assert!(store.checkpoint(pair.binding.clone()).await.unwrap() == after);
    drop(store);
    let db = Connection::open(&path).unwrap();
    verify(&db, &pair, &closed, 2);
    drop(db);
    let legacy = LocalIssueStore::open(&fallback).unwrap();
    assert_eq!(
        legacy.source(owner(), project()).await.unwrap().unwrap(),
        pair.legacy
    );
    assert_eq!(
        legacy
            .read(owner(), pair.native.id.clone())
            .await
            .unwrap()
            .unwrap(),
        pair.native
    );
    assert_eq!(
        legacy
            .read(owner(), pair.mirror.id.clone())
            .await
            .unwrap()
            .unwrap(),
        pair.mirror
    );
}
