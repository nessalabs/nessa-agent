use super::*;
use crate::application::{
    ChangesError, ChangesRead, ChangesService, FileAnswer, FileRequest, FileSide, GuideStore, ReadyChange,
    StoreFuture, StoredGuide,
};
use crate::domain::NewSide;
use crate::infrastructure::SchemaGuideShape;
use std::collections::BTreeMap;
use std::sync::Mutex;
use tempfile::TempDir;

#[derive(Default)]
struct Guides(Mutex<BTreeMap<PathBuf, StoredGuide>>);

impl GuideStore for Guides {
    fn guide<'a>(&'a self, root: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        let found = self.0.lock().unwrap().get(root).cloned();
        Box::pin(async move { Ok(found) })
    }
    fn put<'a>(&'a self, root: &'a Path, guide: StoredGuide) -> StoreFuture<'a, ()> {
        self.0.lock().unwrap().insert(root.to_path_buf(), guide);
        Box::pin(async { Ok(()) })
    }
}

fn service() -> ChangesService {
    ChangesService::new(
        Arc::new(GitRepositoryReader::new("git")),
        Arc::new(Guides::default()),
        Arc::new(SchemaGuideShape::new()),
    )
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(dir: &Path, path: &str, bytes: &[u8]) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, bytes).unwrap();
}

fn repository() -> TempDir {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q"]);
    write(dir.path(), "a.txt", b"one\ntwo\n");
    write(dir.path(), "b.txt", b"bee\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "first"]);
    dir
}

fn git_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(at: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            if metadata.is_dir() {
                walk(&path, into);
            } else {
                into.insert(path.clone(), std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(&dir.join(".git"), &mut files);
    files
}

async fn ready(service: &ChangesService, dir: &Path) -> Arc<ReadyChange> {
    match service.read(dir).await.unwrap() {
        ChangesRead::Ready(ready) => ready,
        other => panic!("not ready: {other:?}"),
    }
}

fn row<'a>(ready: &'a ReadyChange, path: &str) -> &'a crate::domain::ChangedFile {
    ready
        .listing
        .file(path)
        .unwrap_or_else(|| panic!("{path} is not listed"))
}

#[derive(Debug, PartialEq, Eq)]
enum Shown {
    Texts {
        old: Option<String>,
        new: Option<String>,
    },
    Other(FileAnswer),
}

/// Both sides of `path`, each read in small ranges and joined.
async fn file(service: &ChangesService, dir: &Path, ready: &ReadyChange, path: &str) -> Shown {
    let found = row(ready, path);
    let old_blob = found.old_blob.as_ref().map(|id| id.to_string());
    let new_blob = found.new_blob().map(|id| id.to_string());
    let mut texts = [None, None];
    for (at, side, present) in [
        (0, FileSide::Old, old_blob.is_some()),
        (1, FileSide::New, new_blob.is_some()),
    ] {
        if !present {
            continue;
        }
        let mut bytes = Vec::new();
        loop {
            let answer = service
                .file(
                    dir,
                    FileRequest {
                        version: ready.listing.version().to_string(),
                        path: path.to_owned(),
                        side,
                        old_blob: old_blob.clone(),
                        new_blob: new_blob.clone(),
                        offset: bytes.len() as u64,
                        max_bytes: 7,
                    },
                )
                .await
                .unwrap();
            match answer {
                FileAnswer::Ready { size, offset, data } => {
                    assert_eq!(offset, bytes.len() as u64);
                    bytes.extend(data);
                    if bytes.len() as u64 >= size {
                        break;
                    }
                }
                other => return Shown::Other(other),
            }
        }
        texts[at] = Some(String::from_utf8(bytes).unwrap());
    }
    let [old, new] = texts;
    Shown::Texts { old, new }
}

#[tokio::test]
async fn a_clean_repository_on_main_has_no_change_and_names_its_base() {
    let dir = repository();
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(ready.listing.files().is_empty());
    assert_eq!(ready.repository.branch.as_deref(), Some("main"));
    assert_eq!(ready.repository.base_ref.as_deref(), Some("main"));
    assert!(ready.repository.base_commit.is_some());
    assert_eq!(ready.root, std::fs::canonicalize(dir.path()).unwrap());
}

#[tokio::test]
async fn edits_renames_deletes_and_untracked_files_are_listed_and_git_is_untouched() {
    let dir = repository();
    git(dir.path(), &["checkout", "-qb", "work"]);
    write(dir.path(), "c.txt", b"committed on the branch\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "branch"]);
    git(dir.path(), &["mv", "b.txt", "renamed.txt"]);
    write(dir.path(), "a.txt", b"one\nthree\nfour\n");
    write(dir.path(), "new.txt", b"x\ny\n");
    write(dir.path(), "dir/inner.txt", b"z");
    let before = git_files(dir.path());
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let paths: Vec<&str> = ready
        .listing
        .files()
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(
        paths,
        ["a.txt", "c.txt", "dir/inner.txt", "new.txt", "renamed.txt"]
    );
    assert_eq!(row(&ready, "a.txt").status, ChangedStatus::Modified);
    assert_eq!(
        (
            row(&ready, "a.txt").additions,
            row(&ready, "a.txt").deletions
        ),
        (2, 1)
    );
    assert_eq!(row(&ready, "c.txt").status, ChangedStatus::Added);
    assert_eq!(row(&ready, "renamed.txt").status, ChangedStatus::Renamed);
    assert_eq!(
        row(&ready, "renamed.txt")
            .old_path
            .as_ref()
            .unwrap()
            .as_str(),
        "b.txt"
    );
    assert_eq!(row(&ready, "new.txt").status, ChangedStatus::Added);
    assert_eq!(row(&ready, "new.txt").additions, 2);
    assert_eq!(row(&ready, "dir/inner.txt").additions, 1);
    assert_eq!(ready.repository.branch.as_deref(), Some("work"));
    let totals = ready.listing.totals();
    assert_eq!(totals.files, 5);
    let answer = file(&service, dir.path(), &ready, "a.txt").await;
    assert_eq!(
        answer,
        Shown::Texts {
            old: Some("one\ntwo\n".into()),
            new: Some("one\nthree\nfour\n".into()),
        }
    );
    assert_eq!(git_files(dir.path()), before, ".git changed");
    let again = self::ready(&service, dir.path()).await;
    assert_eq!(again.listing.version(), ready.listing.version());
}

#[tokio::test]
async fn an_unstaged_move_is_a_delete_and_an_untracked_add() {
    let dir = repository();
    std::fs::rename(dir.path().join("b.txt"), dir.path().join("moved.txt")).unwrap();
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert_eq!(row(&ready, "b.txt").status, ChangedStatus::Deleted);
    assert_eq!(row(&ready, "b.txt").new_side, NewSide::Absent);
    assert_eq!(row(&ready, "moved.txt").status, ChangedStatus::Added);
    assert_eq!(
        file(&service, dir.path(), &ready, "b.txt").await,
        Shown::Texts {
            old: Some("bee\n".into()),
            new: None,
        }
    );
}

#[tokio::test]
async fn a_file_edited_after_the_listing_answers_changed() {
    let dir = repository();
    write(dir.path(), "a.txt", b"edited\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    write(dir.path(), "a.txt", b"edited again\n");
    assert_eq!(
        file(&service, dir.path(), &ready, "a.txt").await,
        Shown::Other(FileAnswer::Changed)
    );
    let again = self::ready(&service, dir.path()).await;
    assert_ne!(again.listing.version(), ready.listing.version());
}

#[tokio::test]
async fn binary_files_are_marked_and_answer_binary() {
    let dir = repository();
    write(dir.path(), "a.txt", b"one\0two");
    write(dir.path(), "blob.bin", b"\0\x01\x02");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(row(&ready, "a.txt").binary);
    assert!(row(&ready, "blob.bin").binary);
    assert_eq!(row(&ready, "blob.bin").additions, 0);
    assert_eq!(
        file(&service, dir.path(), &ready, "a.txt").await,
        Shown::Other(FileAnswer::Binary)
    );
    assert_eq!(
        file(&service, dir.path(), &ready, "blob.bin").await,
        Shown::Other(FileAnswer::Binary)
    );
}

#[tokio::test]
async fn large_untracked_files_are_listed_by_size_and_answer_too_large() {
    let dir = repository();
    write(dir.path(), "big.txt", &vec![b'a'; 1024 * 1024 + 1]);
    write(dir.path(), "half.txt", &vec![b'a'; 600 * 1024]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let big = row(&ready, "big.txt");
    assert!(matches!(big.new_side, NewSide::TooLarge { size, .. } if size == 1024 * 1024 + 1));
    assert_eq!((big.additions, big.new_blob()), (0, None));
    assert_eq!(
        file(&service, dir.path(), &ready, "big.txt").await,
        Shown::Other(FileAnswer::TooLarge { limit: 524_288 })
    );
    assert_eq!(
        file(&service, dir.path(), &ready, "half.txt").await,
        Shown::Other(FileAnswer::TooLarge { limit: 524_288 })
    );
}

#[tokio::test]
async fn more_than_five_hundred_untracked_files_truncate_the_listing() {
    let dir = repository();
    for at in 0..501 {
        write(dir.path(), &format!("many/{at:04}.txt"), b"x\n");
    }
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(ready.listing.truncated());
    assert_eq!(ready.listing.files().len(), 500);
}

#[cfg(unix)]
#[tokio::test]
async fn symlinks_are_their_link_text_even_when_dangling() {
    let dir = repository();
    std::os::unix::fs::symlink("a.txt", dir.path().join("link")).unwrap();
    std::os::unix::fs::symlink("nowhere", dir.path().join("dangling")).unwrap();
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let format = ObjectFormat::Sha1;
    assert_eq!(
        row(&ready, "link").new_blob(),
        Some(&crate::domain::blob_id(format, b"a.txt"))
    );
    assert_eq!(
        row(&ready, "dangling").new_blob(),
        Some(&crate::domain::blob_id(format, b"nowhere"))
    );
    assert_eq!(
        file(&service, dir.path(), &ready, "dangling").await,
        Shown::Texts {
            old: None,
            new: Some("nowhere".into()),
        }
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_path_through_a_symlinked_folder_is_never_read() {
    let dir = repository();
    let outside = TempDir::new().unwrap();
    write(outside.path(), "secret.txt", b"secret\n");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("out")).unwrap();
    let id = crate::domain::blob_id(ObjectFormat::Sha1, b"secret\n");
    let answer = service()
        .file(
            dir.path(),
            FileRequest {
                version: "0".repeat(64),
                path: "out/secret.txt".into(),
                side: FileSide::New,
                old_blob: None,
                new_blob: Some(id.to_string()),
                offset: 0,
                max_bytes: 32_768,
            },
        )
        .await
        .unwrap();
    assert_eq!(answer, FileAnswer::Changed);
}

#[tokio::test]
async fn a_nested_repository_is_a_submodule_by_its_head() {
    let dir = repository();
    let nested = dir.path().join("nested");
    std::fs::create_dir(&nested).unwrap();
    git(&nested, &["init", "-q"]);
    write(&nested, "z.txt", b"z\n");
    git(&nested, &["add", "."]);
    git(&nested, &["commit", "-qm", "nested"]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let found = row(&ready, "nested");
    assert_eq!(found.status, ChangedStatus::Submodule);
    assert!(matches!(found.new_side, NewSide::Commit(Some(_))));
    assert_eq!(
        file(&service, dir.path(), &ready, "nested").await,
        Shown::Other(FileAnswer::Binary)
    );
}

#[tokio::test]
async fn crlf_against_an_lf_base_is_modified_and_a_clean_filter_never_runs() {
    let dir = repository();
    let marker = dir.path().join("filter-ran");
    let command = format!("touch {} && cat", marker.display());
    git(dir.path(), &["config", "filter.mark.clean", &command]);
    git(dir.path(), &["config", "core.autocrlf", "true"]);
    write(
        dir.path(),
        ".gitattributes",
        b"*.txt filter=mark text eol=lf\n",
    );
    write(dir.path(), "a.txt", b"one\r\ntwo\r\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert_eq!(row(&ready, "a.txt").status, ChangedStatus::Modified);
    assert_eq!(
        file(&service, dir.path(), &ready, "a.txt").await,
        Shown::Texts {
            old: Some("one\ntwo\n".into()),
            new: Some("one\r\ntwo\r\n".into()),
        }
    );
    assert!(!marker.exists(), "the clean filter ran");
}

#[tokio::test]
async fn with_no_default_branch_the_base_is_the_empty_tree() {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q", "-b", "trunk"]);
    write(dir.path(), "a.txt", b"a\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "first"]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert_eq!(ready.repository.base_ref, None);
    assert_eq!(ready.repository.base_commit, None);
    assert_eq!(row(&ready, "a.txt").status, ChangedStatus::Added);
}

#[tokio::test]
async fn an_unborn_head_compares_staged_and_untracked_files_with_nothing() {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q"]);
    write(dir.path(), "staged.txt", b"s\n");
    git(dir.path(), &["add", "."]);
    write(dir.path(), "loose.txt", b"l\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert_eq!(ready.repository.base_commit, None);
    assert_eq!(row(&ready, "staged.txt").status, ChangedStatus::Added);
    assert_eq!(row(&ready, "loose.txt").status, ChangedStatus::Added);
}

#[tokio::test]
async fn a_folder_outside_a_repository_and_a_missing_folder_say_so() {
    let dir = TempDir::new().unwrap();
    let service = service();
    assert_eq!(
        service.read(dir.path()).await.unwrap(),
        ChangesRead::NotRepository
    );
    assert_eq!(
        service.read(&dir.path().join("gone")).await.unwrap(),
        ChangesRead::FolderMissing
    );
}

#[tokio::test]
async fn a_subfolder_lists_the_whole_repository_from_its_root() {
    let dir = repository();
    write(dir.path(), "sub/x.txt", b"x\n");
    write(dir.path(), "a.txt", b"changed\n");
    let service = service();
    let ready = ready(&service, &dir.path().join("sub")).await;
    assert_eq!(ready.listing.files().len(), 2);
    assert_eq!(ready.root, std::fs::canonicalize(dir.path()).unwrap());
}

#[tokio::test]
async fn an_old_blob_gone_from_the_repository_answers_missing() {
    let dir = repository();
    let answer = service()
        .file(
            dir.path(),
            FileRequest {
                version: "0".repeat(64),
                path: "a.txt".into(),
                side: FileSide::Old,
                old_blob: Some("0123456789012345678901234567890123456789".into()),
                new_blob: None,
                offset: 0,
                max_bytes: 32_768,
            },
        )
        .await
        .unwrap();
    assert_eq!(answer, FileAnswer::Missing);
}

#[tokio::test]
async fn a_missing_git_is_unavailable() {
    let dir = repository();
    let service = ChangesService::new(
        Arc::new(GitRepositoryReader::new("/nonexistent/git")),
        Arc::new(Guides::default()),
        Arc::new(SchemaGuideShape::new()),
    );
    assert_eq!(
        service.read(dir.path()).await,
        Err(ChangesError::GitUnavailable)
    );
}

#[test]
fn versions_parse_and_old_gits_are_refused() {
    assert_eq!(parse_version("git version 2.43.0\n"), Some((2, 43)));
    assert_eq!(
        parse_version("git version 2.39.5 (Apple Git-154)"),
        Some((2, 39))
    );
    assert!(parse_version("git version 2.39.5").unwrap() < MIN_GIT);
    assert_eq!(parse_version("nonsense"), None);
}

#[test]
fn diff_output_with_a_rename_and_a_binary_parses() {
    let zeros = "0".repeat(40);
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    let output = format!(
        ":100644 100644 {a} {zeros} M\0x.txt\0:100644 100644 {b} {b} R100\0old.txt\0new.txt\0:160000 160000 {a} {zeros} M\0sub\0-\t-\tx.txt\0\x30\t\x30\t\0old.txt\0new.txt\0\x31\t\x31\tsub\0"
    );
    let rows = parse_diff(output.as_bytes()).unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].binary);
    assert_eq!(rows[1].status, ChangedStatus::Renamed);
    assert_eq!(rows[1].old_path.as_ref().unwrap().as_str(), "old.txt");
    assert_eq!(rows[2].kind, WorktreeKind::Gitlink);
    assert_eq!(parse_diff(b":garbage\0"), None);
}

#[tokio::test]
async fn a_large_tracked_file_is_hashed_and_answers_too_large() {
    let dir = repository();
    write(dir.path(), "big.txt", &vec![b'a'; 1024 * 1024 + 7]);
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "big"]);
    let mut changed = vec![b'b'; 1024 * 1024 + 9];
    changed.push(b'\n');
    write(dir.path(), "big.txt", &changed);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let big = row(&ready, "big.txt");
    assert_eq!(big.status, ChangedStatus::Modified);
    assert_eq!(
        big.new_blob(),
        Some(&crate::domain::blob_id(ObjectFormat::Sha1, &changed))
    );
    assert_eq!(big.large_stamp(), None);
    assert_eq!(
        file(&service, dir.path(), &ready, "big.txt").await,
        Shown::Other(FileAnswer::TooLarge { limit: 524_288 })
    );
}
