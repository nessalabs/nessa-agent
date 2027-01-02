use super::*;
use crate::application::{
    ChangesFuture, StoreFuture, Tracked, TrackedRow, Untracked, UntrackedPath,
};
use crate::domain::{ObjectFormat, ObjectId, PullFile};
use crate::plain_guides::{PlainGuides, REFUSED_TITLE};
use serde_json::json;
use std::collections::BTreeMap;

type Sides = (Option<Vec<u8>>, Option<Vec<u8>>);

#[derive(Default)]
struct Disk {
    files: Mutex<BTreeMap<String, Sides>>,
    fail: Mutex<Option<SourceError>>,
    edit_on_read: Mutex<Option<(String, usize, String)>>,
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
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        Box::pin(async move { Ok(Some(folder.to_path_buf())) })
    }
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
    fn base<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts> {
        let failing = self.failing();
        Box::pin(async move {
            failing?;
            Ok(BaseFacts {
                name: "repo".into(),
                branch: Some("work".into()),
                base_ref: Some("main".into()),
                base_commit: ObjectId::parse(&"c".repeat(40)),
                github: Some("nessalabs/nessa-agent".into()),
            })
        })
    }
    fn push<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        Box::pin(async { Ok(None) })
    }
    fn tracked<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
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
                    new_blob: None,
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
        Box::pin(async move {
            Ok(Tracked {
                rows,
                left_out: false,
            })
        })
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
        Box::pin(async move {
            Ok(Untracked {
                paths,
                more: false,
                left_out: false,
            })
        })
    }
    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        path: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        let mut edit = self.edit_on_read.lock().unwrap();
        if let Some((at, reads, text)) = edit.as_mut() {
            if at == path.as_str() {
                if *reads == 0 {
                    let text = text.clone();
                    let mut files = self.files.lock().unwrap();
                    if let Some(sides) = files.get_mut(path.as_str()) {
                        sides.1 = Some(text.into_bytes());
                    }
                    *edit = None;
                } else {
                    *reads -= 1;
                }
            }
        }
        drop(edit);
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
        most: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        let found = self
            .files
            .lock()
            .unwrap()
            .values()
            .filter_map(|(old, _)| old.clone())
            .find(|bytes| blob_id(repository.format, bytes) == *id);
        Box::pin(async move {
            Ok(match found {
                None => BlobRead::Missing,
                Some(bytes) if bytes.len() as u64 > most => BlobRead::TooLarge,
                Some(bytes) => BlobRead::Bytes(bytes),
            })
        })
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
    fn forget_written_by<'a>(&'a self, conversation: &'a str) -> StoreFuture<'a, ()> {
        self.0
            .lock()
            .unwrap()
            .retain(|(_, guide)| guide.conversation != conversation);
        Box::pin(async { Ok(()) })
    }
}

fn fixture() -> (Arc<Disk>, Arc<Guides>, ChangesService) {
    let disk = Arc::new(Disk::default());
    disk.put("a.txt", Some("one\ntwo\n"), Some("one\nthree\nfour\n"));
    disk.put("gone.txt", Some("x\ny\nz\n"), None);
    disk.put("new.txt", None, Some("n\n"));
    let guides = Arc::new(Guides::default());
    let service = ChangesService::new(disk.clone(), guides.clone(), Arc::new(PlainGuides));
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
    match service.read(Path::new("/repo"), None).await.unwrap() {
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
        .set_guide(Path::new("/repo"), None, "chat-1", &current, whole())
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
        .set_guide(Path::new("/repo"), None, "chat", &before, whole())
        .await;
    let current = version(&service).await;
    match result {
        Err(ChangesError::Guide(GuideRefusal::Stale { current: named })) => {
            assert_eq!(named.as_str(), current)
        }
        other => panic!("{other:?}"),
    }
    let seven = guide((0..7).map(|_| part(json!([{"path": "a.txt"}]))).collect());
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/repo"), None, "chat", &before, seven)
                .await
        ),
        "guide_stale"
    );
}

#[tokio::test]
async fn a_file_edited_while_its_ranges_are_checked_answers_stale_with_the_new_version() {
    let (disk, _, service) = fixture();
    let before = version(&service).await;
    *disk.edit_on_read.lock().unwrap() = Some(("a.txt".into(), 0, "edited\n".into()));
    let result = service
        .set_guide(Path::new("/repo"), None, "chat", &before, whole())
        .await;
    let now = version(&service).await;
    assert_ne!(now, before);
    match result {
        Err(ChangesError::Guide(GuideRefusal::Stale { current })) => {
            assert_eq!(current.as_str(), now)
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_range_into_a_side_the_app_cannot_read_is_a_bad_range() {
    let (disk, _, service) = fixture();
    let big = "line\n".repeat(120_000);
    assert!(big.len() as u64 > crate::domain::MAX_TEXT_BYTES);
    disk.put("big-old.txt", Some(&big), None);
    disk.put("big-new.txt", None, Some(&big));
    let current = version(&service).await;
    for (path, lines) in [("big-old.txt", 1), ("big-new.txt", 1)] {
        let mut named = whole();
        let files = named["parts"][0]["files"].as_array_mut().unwrap();
        files.push(json!({"path": path, "lines": {"start": lines, "end": lines}}));
        let other = if path == "big-old.txt" {
            "big-new.txt"
        } else {
            "big-old.txt"
        };
        files.push(json!({"path": other}));
        assert_eq!(
            refused(
                service
                    .set_guide(Path::new("/repo"), None, "chat", &current, named)
                    .await
            ),
            "guide_bad_range",
            "{path}"
        );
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
                    .set_guide(Path::new("/repo"), None, "chat", &current, guide)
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
    let mut no_parts = guide(vec![]);
    no_parts["smaller"] =
        json!({"summary": "All.", "groups": [{"label": "All", "files": all.clone()}]});
    assert_eq!(set(no_parts).await, "guide_parts_out_of_range");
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
    let mut refused_shape = guide(vec![part(all.clone())]);
    refused_shape["overview"]["title"] = json!(REFUSED_TITLE);
    assert_eq!(set(refused_shape).await, "invalid_request");
    assert_eq!(set(json!({"overview": 1})).await, "invalid_request");
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/repo"), None, "chat", "nope", whole())
                .await
        ),
        "invalid_request"
    );
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/plain"), None, "chat", &current, whole())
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
        .set_guide(Path::new("/repo"), None, "chat", &current, guide)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_git_failure_reaches_every_request_of_the_listing() {
    let (disk, _, service) = fixture();
    *disk.fail.lock().unwrap() = Some(SourceError::GitFailed("fatal: bad".into()));
    assert_eq!(
        service.read(Path::new("/repo"), None).await,
        Err(ChangesError::GitFailed("fatal: bad".into()))
    );
}

#[tokio::test]
async fn a_folder_with_no_repository_has_no_guide_and_no_file() {
    let (_, _, service) = fixture();
    assert_eq!(service.guide(Path::new("/plain")).await.unwrap(), None);
    assert_eq!(
        service.read(Path::new("/gone"), None).await.unwrap(),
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
    let request = |version: String, path: &str, new_blob: Option<String>| FileRequest {
        version,
        path: path.into(),
        side: FileSide::New,
        old_blob: None,
        new_blob,
        offset: 0,
        max_bytes: 1024,
    };
    assert_eq!(
        service
            .file(Path::new("/repo"), request("0".repeat(64), "new.txt", None))
            .await,
        Ok(FileAnswer::Moved)
    );
    let current = version(&service).await;
    let ChangesRead::Ready(ready) = service.read(Path::new("/repo"), None).await.unwrap() else {
        panic!("not ready");
    };
    let new_blob = ready
        .listing
        .file("new.txt")
        .and_then(|row| row.new_blob())
        .map(ToString::to_string);
    for (path, blob) in [
        ("../a", new_blob.clone()),
        ("new.txt", Some("0".repeat(40))),
        ("unlisted.txt", new_blob.clone()),
    ] {
        assert!(matches!(
            service
                .file(Path::new("/repo"), request(current.clone(), path, blob))
                .await,
            Err(ChangesError::InvalidRequest(_))
        ));
    }
    assert_eq!(
        service
            .file(
                Path::new("/repo"),
                request(current.clone(), "new.txt", new_blob.clone())
            )
            .await,
        Ok(FileAnswer::Ready {
            size: 2,
            offset: 0,
            data: b"n\n".to_vec()
        })
    );
    let past = FileRequest {
        offset: 2,
        ..request(current, "new.txt", new_blob)
    };
    assert!(matches!(
        service.file(Path::new("/repo"), past).await,
        Err(ChangesError::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn the_four_most_recently_used_listings_are_kept() {
    let (disk, _, service) = fixture();
    let first = version(&service).await;
    let mut versions = vec![first.clone()];
    for edit in 0..4 {
        disk.put("new.txt", None, Some(&format!("edit {edit}\n")));
        versions.push(version(&service).await);
        if edit == 1 {
            assert!(matches!(
                service.read_page(Path::new("/repo"), &first).await,
                Ok(ChangesRead::Ready(_))
            ));
        }
    }
    assert!(matches!(
        service.read_page(Path::new("/repo"), &versions[1]).await,
        Ok(ChangesRead::Moved)
    ));
    for kept in [&first, &versions[2], &versions[3], &versions[4]] {
        assert!(matches!(
            service.read_page(Path::new("/repo"), kept).await,
            Ok(ChangesRead::Ready(_))
        ));
    }
}

#[tokio::test]
async fn smaller_rest_covers_a_change_too_large_to_name_and_reads_back_in_one_frame() {
    let (disk, guides, service) = fixture();
    for at in 0..900 {
        disk.put(&format!("generated/file-{at:04}.txt"), None, Some("g\n"));
    }
    let current = version(&service).await;
    let mut guide = whole();
    guide["smaller"] = json!({"summary": "Generated code.", "groups": [{"label": "Other", "files": [{"path": "new.txt"}]}], "rest": {"label": "Generated files"}});
    let mut without = guide.clone();
    without["smaller"].as_object_mut().unwrap().remove("rest");
    assert_eq!(
        refused(
            service
                .set_guide(Path::new("/repo"), None, "chat", &current, without)
                .await
        ),
        "guide_incomplete"
    );
    service
        .set_guide(Path::new("/repo"), None, "chat", &current, guide)
        .await
        .unwrap();
    let stored = guides.0.lock().unwrap().last().cloned().unwrap().1;
    let read_back = json!({"root": "/repo", "guide": stored.guide, "version": current});
    assert!(serde_json::to_vec(&read_back).unwrap().len() <= crate::domain::MAX_GUIDE_BYTES);
}

#[tokio::test]
async fn a_guide_that_would_not_read_back_in_one_frame_is_too_large() {
    let (_, _, service) = fixture();
    let current = version(&service).await;
    let mut guide = whole();
    let body = "\u{1F600}".repeat(4000);
    guide["parts"] = json!((0..6)
        .map(|_| json!({"title": "Part", "body": body.clone(), "files": [{"path": "a.txt"}, {"path": "gone.txt"}, {"path": "new.txt"}]}))
        .collect::<Vec<_>>());
    assert!(matches!(
        service
            .set_guide(Path::new("/repo"), None, "chat", &current, guide)
            .await,
        Err(ChangesError::Guide(GuideRefusal::TooLarge(bytes))) if bytes > crate::domain::MAX_GUIDE_BYTES
    ));
}

#[tokio::test(start_paused = true)]
async fn a_listing_unused_for_ten_minutes_is_dropped() {
    let (_, _, service) = fixture();
    let first = version(&service).await;
    tokio::time::advance(KEPT_LISTING_IDLE - std::time::Duration::from_secs(1)).await;
    assert!(matches!(
        service.read_page(Path::new("/repo"), &first).await,
        Ok(ChangesRead::Ready(_))
    ));
    tokio::time::advance(KEPT_LISTING_IDLE).await;
    assert!(matches!(
        service.read_page(Path::new("/repo"), &first).await,
        Ok(ChangesRead::Moved)
    ));
}

#[test]
fn at_most_sixteen_listings_are_kept_across_roots() {
    let kept = Kept::default();
    let ready = |root: usize| {
        Arc::new(ReadyChange {
            turn: None,
            root: PathBuf::from(format!("/root{root}")),
            repository: BaseFacts {
                name: "r".into(),
                branch: None,
                base_ref: None,
                base_commit: None,
                github: Some("nessalabs/nessa-agent".into()),
            },
            listing: Listing::new(&[Some(&format!("/root{root}"))], None, Vec::new(), false),
        })
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        for root in 0..20 {
            kept.keep(ready(root));
        }
        let first = ready(0);
        let last = ready(19);
        assert!(kept.used(&first.root, first.listing.version()).is_none());
        assert!(kept.used(&last.root, last.listing.version()).is_some());
        assert_eq!(kept.0.lock().unwrap().len(), KEPT_LISTINGS_TOTAL);
    });
}

fn pull(head: &str) -> PullChange {
    let file = |path: &str, status, patch: Option<&str>| PullFile::new(path.into(), status, patch);
    PullChange::new(
        &PullName::new("Nessalabs/nessa", 7),
        head,
        "main",
        vec![
            file(
                "a.txt",
                ChangedStatus::Modified,
                Some("@@ -1,2 +1,3 @@\n one\n-two\n+three\n+four"),
            ),
            file(
                "gone.txt",
                ChangedStatus::Deleted,
                Some("@@ -1,3 +0,0 @@\n-x\n-y\n-z"),
            ),
            file("new.txt", ChangedStatus::Added, None),
        ],
    )
}

#[tokio::test]
async fn spec_ghpage_008_a_guide_for_a_pull_request_is_kept_beside_those_for_folders() {
    let (_, _, service) = fixture();
    let name = PullName::new("nessalabs/nessa", 7);
    let version = name.version("one", "main");
    assert_eq!(service.pull_guide(&name).await.unwrap(), None);
    service
        .set_pull_guide(&name, read("one"), "chat-1", version.as_str(), whole())
        .await
        .unwrap();
    let kept = service.pull_guide(&name).await.unwrap().unwrap();
    assert_eq!((kept.version, kept.guide), (version, whole()));
    let folder = service.guide(Path::new("/repo")).await.unwrap().unwrap();
    assert_eq!(folder.1, None);
    service.forget_guides_of("chat-1").await.unwrap();
    assert_eq!(service.pull_guide(&name).await.unwrap(), None);
}

async fn read(head: &str) -> Result<PullChange, ChangesError> {
    Ok(pull(head))
}

#[tokio::test]
async fn spec_ghpage_008_a_guide_for_older_commits_never_replaces_a_newer_one() {
    let (_, _, service) = fixture();
    let name = PullName::new("nessalabs/nessa", 7);
    let (one, two) = (name.version("one", "main"), name.version("two", "main"));
    let (reading, started) = tokio::sync::oneshot::channel();
    let (answer, answered) = tokio::sync::oneshot::channel::<()>();
    let slow = async {
        reading.send(()).unwrap();
        answered.await.unwrap();
        read("one").await
    };
    let first = service.set_pull_guide(&name, slow, "chat-1", one.as_str(), whole());
    let second = async {
        started.await.unwrap();
        let second = service.set_pull_guide(&name, read("two"), "chat-2", two.as_str(), whole());
        tokio::pin!(second);
        let early = tokio::time::timeout(std::time::Duration::from_millis(20), &mut second);
        assert!(early.await.is_err());
        answer.send(()).unwrap();
        second.await
    };
    let (first, second) = tokio::join!(first, second);
    first.unwrap();
    second.unwrap();
    let kept = service.pull_guide(&name).await.unwrap().unwrap();
    assert_eq!(kept.version, two);
}

#[tokio::test]
async fn spec_ghpage_008_a_guide_that_does_not_fit_the_pull_request_is_refused() {
    let (_, guides, service) = fixture();
    let name = PullName::new("nessalabs/nessa", 7);
    let version = name.version("one", "main").to_string();
    let set = |head: &'static str, guide: Value| {
        let (service, name, version) = (&service, &name, version.as_str());
        async move {
            service
                .set_pull_guide(name, read(head), "chat", version, guide)
                .await
                .map(|()| unreachable!("it is refused"))
        }
    };
    assert_eq!(refused(set("two", whole()).await), "guide_stale");
    let lines = |path: &str, start: u64, end: u64| {
        let mut files = vec![json!({"path": path, "lines": {"start": start, "end": end}})];
        for other in ["a.txt", "gone.txt", "new.txt"] {
            files.push(json!({"path": other}));
        }
        guide(vec![part(Value::Array(files))])
    };
    for (path, start, end) in [
        ("a.txt", 3, 4),
        ("a.txt", 3, 2),
        ("gone.txt", 1, 4),
        ("new.txt", 1, 1),
    ] {
        assert_eq!(
            refused(set("one", lines(path, start, end)).await),
            "guide_bad_range",
            "{path}"
        );
    }
    let missing = guide(vec![part(json!([{"path": "a.txt"}]))]);
    assert_eq!(refused(set("one", missing).await), "guide_incomplete");
    assert!(guides.0.lock().unwrap().is_empty());
}
