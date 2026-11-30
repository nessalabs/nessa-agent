use super::*;
use crate::application::{ChangesFuture, StoreFuture, TrackedRow, Untracked, UntrackedPath};
use crate::domain::ObjectFormat;
use crate::infrastructure::SchemaGuideShape;
use serde_json::json;
use std::collections::BTreeMap;

type Sides = (Option<Vec<u8>>, Option<Vec<u8>>);

#[derive(Default)]
struct Disk {
    files: Mutex<BTreeMap<String, Sides>>,
    fail: Mutex<Option<SourceError>>,
}

fn root() -> RepositoryRoot {
    RepositoryRoot {
        root: PathBuf::from("/repo"),
        format: ObjectFormat::Sha1,
    }
}

impl Disk {
    fn put(&self, path: &str, old: Option<&str>, new: Option<&str>) {
        self.files.lock().unwrap().insert(
            path.to_owned(),
            (
                old.map(|t| t.as_bytes().to_vec()),
                new.map(|t| t.as_bytes().to_vec()),
            ),
        );
    }
    fn failing(&self) -> Result<(), SourceError> {
        match self.fail.lock().unwrap().clone() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl RepositoryReader for Disk {
    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        let opened = if folder == Path::new("/repo") {
            Opened::Repository(root())
        } else if folder == Path::new("/plain") {
            Opened::NotRepository
        } else {
            Opened::FolderMissing
        };
        Box::pin(async move { Ok(opened) })
    }
    fn base<'a>(&'a self, _: &'a RepositoryRoot) -> ChangesFuture<'a, BaseFacts> {
        let failing = self.failing();
        Box::pin(async move {
            failing?;
            Ok(BaseFacts {
                name: "repo".into(),
                branch: Some("work".into()),
                base_ref: Some("main".into()),
                base_commit: ObjectId::parse(&"c".repeat(40)),
            })
        })
    }
    fn tracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Vec<TrackedRow>> {
        let rows = self
            .files
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(path, (old, new))| {
                let old = old.as_ref()?;
                Some(TrackedRow {
                    path: RepoPath::parse(path).unwrap(),
                    old_path: None,
                    status: if new.is_some() {
                        ChangedStatus::Modified
                    } else {
                        ChangedStatus::Deleted
                    },
                    additions: 1,
                    deletions: 1,
                    binary: false,
                    old_blob: Some(blob_id(repository.format, old)),
                    old_mode: 0o100_644,
                    new_mode: if new.is_some() { 0o100_644 } else { 0 },
                    kind: if new.is_some() {
                        WorktreeKind::File
                    } else {
                        WorktreeKind::Deleted
                    },
                })
            })
            .collect();
        Box::pin(async move { Ok(rows) })
    }
    fn untracked<'a>(&'a self, _: &'a RepositoryRoot, _: usize) -> ChangesFuture<'a, Untracked> {
        let paths = self
            .files
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, (old, _))| old.is_none())
            .map(|(path, _)| UntrackedPath {
                path: RepoPath::parse(path).unwrap(),
                nested_repository: false,
                mode: 0o100_644,
            })
            .collect();
        Box::pin(async move { Ok(Untracked { paths, more: false }) })
    }
    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        path: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        let found = self
            .files
            .lock()
            .unwrap()
            .get(path.as_str())
            .and_then(|(_, new)| new.clone());
        Box::pin(async move { Ok(found.map_or(WorktreeRead::Missing, WorktreeRead::Bytes)) })
    }
    fn hash<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        path: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        let found = self
            .files
            .lock()
            .unwrap()
            .get(path.as_str())
            .and_then(|(_, new)| new.clone());
        Box::pin(async move { Ok(found.map(|bytes| blob_id(repository.format, &bytes))) })
    }
    fn blob<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        id: &'a ObjectId,
        _: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        let found = self
            .files
            .lock()
            .unwrap()
            .values()
            .filter_map(|(old, _)| old.clone())
            .find(|bytes| blob_id(repository.format, bytes) == *id);
        Box::pin(async move { Ok(found.map_or(BlobRead::Missing, BlobRead::Bytes)) })
    }
}

#[derive(Default)]
struct Guides(Mutex<Vec<(PathBuf, StoredGuide)>>);

impl GuideStore for Guides {
    fn guide<'a>(&'a self, root: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        let found = self
            .0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(at, _)| at == root)
            .map(|(_, guide)| guide.clone());
        Box::pin(async move { Ok(found) })
    }
    fn put<'a>(&'a self, root: &'a Path, guide: StoredGuide) -> StoreFuture<'a, ()> {
        self.0.lock().unwrap().push((root.to_path_buf(), guide));
        Box::pin(async { Ok(()) })
    }
}

fn fixture() -> (Arc<Disk>, Arc<Guides>, ChangesService) {
    let disk = Arc::new(Disk::default());
    disk.put("a.txt", Some("one\ntwo\n"), Some("one\nthree\nfour\n"));
    disk.put("gone.txt", Some("x\ny\nz\n"), None);
    disk.put("new.txt", None, Some("n\n"));
    let guides = Arc::new(Guides::default());
    let service = ChangesService::new(
        disk.clone(),
        guides.clone(),
        Arc::new(SchemaGuideShape::new()),
    );
    (disk, guides, service)
}

fn sequence(actors: &[&str], steps: &[(&str, &str)]) -> Value {
    json!({
        "actors": actors.iter().map(|id| json!({"id": id, "label": id})).collect::<Vec<_>>(),
        "steps": steps.iter().map(|(from, to)| json!({"from": from, "to": to, "label": "calls"})).collect::<Vec<_>>(),
    })
}

fn guide(parts: Vec<Value>) -> Value {
    json!({
        "overview": {
            "title": "Read changes",
            "summary": "What changed.",
            "points": ["one", "two", "three"],
            "flow": {"before": sequence(&["A", "B"], &[("A", "B")]), "after": sequence(&["A", "B"], &[("B", "A")])},
        },
        "parts": parts,
    })
}

fn part(files: Value) -> Value {
    json!({"title": "Part", "body": "Why.", "files": files})
}

fn whole() -> Value {
    guide(vec![part(json!([
        {"path": "a.txt", "lines": {"start": 2, "end": 3}},
        {"path": "gone.txt", "lines": {"start": 1, "end": 3}},
        {"path": "new.txt"},
    ]))])
}

async fn version(service: &ChangesService) -> String {
    match service.read(Path::new("/repo")).await.unwrap() {
        ChangesRead::Ready(ready) => ready.listing.version().to_string(),
        other => panic!("{other:?}"),
    }
}

fn refused(result: Result<(PathBuf, ChangeVersion), ChangesError>) -> &'static str {
    match result {
        Err(ChangesError::Guide(refusal)) => refusal.code(),
        Err(ChangesError::InvalidRequest(_)) => "invalid_request",
        Err(ChangesError::Unavailable) => "changes_unavailable",
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test]
async fn a_whole_guide_for_the_current_version_is_kept_for_the_root() {
    let (_, guides, service) = fixture();
    let current = version(&service).await;
    let (root, kept) = service
        .set_guide(Path::new("/repo"), "chat-1", &current, whole())
        .await
        .unwrap();
    assert_eq!(
        (root.as_path(), kept.as_str()),
        (Path::new("/repo"), current.as_str())
    );
    let (root, stored) = service.guide(Path::new("/repo")).await.unwrap().unwrap();
    assert_eq!(root, PathBuf::from("/repo"));
    let stored = stored.unwrap();
    assert_eq!(
        (stored.conversation.as_str(), stored.guide.clone()),
        ("chat-1", whole())
    );
    assert_eq!(guides.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_guide_written_before_the_last_edit_is_stale_and_names_the_current_version() {
    let (disk, _, service) = fixture();
    let before = version(&service).await;
    disk.put("a.txt", Some("one\ntwo\n"), Some("edited\n"));
    let result = service
        .set_guide(Path::new("/repo"), "chat", &before, whole())
        .await;
    let current = version(&service).await;
    match result {
        Err(ChangesError::Guide(GuideRefusal::Stale { current: named })) => {
            assert_eq!(named.as_str(), current)
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn each_guide_check_refuses_with_its_own_code() {
    let (_, _, service) = fixture();
    let current = version(&service).await;
    let set = |guide: Value| {
        let current = current.clone();
        let service = &service;
        async move {
            refused(
                service
                    .set_guide(Path::new("/repo"), "chat", &current, guide)
                    .await,
            )
        }
    };
    let all = json!([{"path": "a.txt"}, {"path": "gone.txt"}, {"path": "new.txt"}]);
    assert_eq!(set(guide(vec![part(json!([{"path": "a.txt"}, {"path": "gone.txt"}, {"path": "new.txt"}, {"path": "other.txt"}]))])).await, "guide_unknown_path");
    assert_eq!(
        set(guide(vec![part(json!([{"path": "a.txt"}]))])).await,
        "guide_incomplete"
    );
    assert_eq!(set(guide(vec![])).await, "guide_parts_out_of_range");
    assert_eq!(
        set(guide((0..7).map(|_| part(all.clone())).collect())).await,
        "guide_parts_out_of_range"
    );
    assert_eq!(set(guide(vec![part(json!([{"path": "a.txt", "lines": {"start": 3, "end": 4}}, {"path": "gone.txt"}, {"path": "new.txt"}]))])).await, "guide_bad_range");
    assert_eq!(set(guide(vec![part(json!([{"path": "a.txt", "lines": {"start": 3, "end": 2}}, {"path": "gone.txt"}, {"path": "new.txt"}]))])).await, "guide_bad_range");
    assert_eq!(set(guide(vec![part(json!([{"path": "a.txt"}, {"path": "gone.txt", "lines": {"start": 1, "end": 4}}, {"path": "new.txt"}]))])).await, "guide_bad_range");
    let mut bad_flow = guide(vec![part(all.clone())]);
    bad_flow["overview"]["flow"]["after"] = sequence(&["A"], &[("A", "C")]);
    assert_eq!(set(bad_flow).await, "guide_bad_sequence");
    let mut huge = guide(vec![part(all.clone())]);
    huge["parts"][0]["files"] = json!((0..2000)
        .map(|at| json!({"path": format!("{at:0>200}")}))
        .collect::<Vec<_>>());
    assert_eq!(set(huge).await, "guide_too_large");
    let mut long_title = guide(vec![part(all.clone())]);
    long_title["overview"]["title"] = json!("t".repeat(81));
    assert_eq!(set(long_title).await, "invalid_request");
    assert_eq!(set(json!({"overview": 1})).await, "invalid_request");
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/repo"), "chat", "nope", whole())
                .await
        ),
        "invalid_request"
    );
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/plain"), "chat", &current, whole())
                .await
        ),
        "changes_unavailable"
    );
}

#[tokio::test]
async fn smaller_groups_count_toward_coverage() {
    let (_, _, service) = fixture();
    let current = version(&service).await;
    let mut guide = guide(vec![part(json!([{"path": "a.txt"}]))]);
    guide["smaller"] = json!({"summary": "The rest.", "groups": [{"label": "Other", "files": [{"path": "gone.txt"}, {"path": "new.txt"}]}]});
    service
        .set_guide(Path::new("/repo"), "chat", &current, guide)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_git_failure_reaches_every_request_of_the_listing() {
    let (disk, _, service) = fixture();
    *disk.fail.lock().unwrap() = Some(SourceError::GitFailed("fatal: bad".into()));
    assert_eq!(
        service.read(Path::new("/repo")).await,
        Err(ChangesError::GitFailed("fatal: bad".into()))
    );
}

#[tokio::test]
async fn a_folder_with_no_repository_has_no_guide_and_no_file() {
    let (_, _, service) = fixture();
    assert_eq!(service.guide(Path::new("/plain")).await.unwrap(), None);
    assert_eq!(
        service.read(Path::new("/gone")).await.unwrap(),
        ChangesRead::FolderMissing
    );
    assert_eq!(
        service
            .file(
                Path::new("/plain"),
                FileRequest {
                    version: "0".repeat(64),
                    path: "a.txt".into(),
                    side: FileSide::New,
                    old_blob: None,
                    new_blob: Some("0".repeat(40)),
                    offset: 0,
                    max_bytes: 1024,
                }
            )
            .await,
        Err(ChangesError::Unavailable)
    );
    assert!(matches!(
        service
            .file(
                Path::new("/repo"),
                FileRequest {
                    version: "0".repeat(64),
                    path: "../a".into(),
                    side: FileSide::New,
                    old_blob: None,
                    new_blob: Some("0".repeat(40)),
                    offset: 0,
                    max_bytes: 1024,
                }
            )
            .await,
        Err(ChangesError::InvalidRequest(_))
    ));
}
