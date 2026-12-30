use super::*;
use nessa_changes::application::{
    ChangesError, ChangesRead, ChangesService, ComparedWith, FileAnswer, FileRequest, FileSide,
    GuideStore, ReadyChange, StoreFuture, StoredGuide,
};
use nessa_changes::domain::{NewSide, Push, PushCommand};
use nessa_changes::plain_guides::PlainGuides;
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
    fn forget_written_by<'a>(&'a self, conversation: &'a str) -> StoreFuture<'a, ()> {
        self.0
            .lock()
            .unwrap()
            .retain(|_, guide| guide.conversation != conversation);
        Box::pin(async { Ok(()) })
    }
}

fn service() -> ChangesService {
    service_with("git".into())
}

fn service_with(program: PathBuf) -> ChangesService {
    ChangesService::new(
        Arc::new(GitRepositoryReader::new(program)),
        Arc::new(Guides::default()),
        Arc::new(PlainGuides),
    )
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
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
    match service.read(dir, None).await.unwrap() {
        ChangesRead::Ready(ready) => ready,
        other => panic!("not ready: {other:?}"),
    }
}

fn row<'a>(ready: &'a ReadyChange, path: &str) -> &'a nessa_changes::domain::ChangedFile {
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

async fn file(service: &ChangesService, dir: &Path, ready: &ReadyChange, path: &str) -> Shown {
    let found = row(ready, path);
    let old_blob = found.old_blob.as_ref().map(|id| id.to_string());
    let new_blob = found.new_blob().map(|id| id.to_string());
    let mut texts = [None, None];
    for (at, side, present) in [
        (0, FileSide::Old, old_blob.is_some()),
        (1, FileSide::New, !matches!(found.new_side, NewSide::Absent)),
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
async fn spec_chatcard_007_a_listing_tells_the_github_repository_of_the_branch() {
    let dir = repository();
    let service = service();
    let github = || async { ready(&service, dir.path()).await.repository.github.clone() };
    assert_eq!(github().await, None);
    let add = |name: &str, url: &str| git(dir.path(), &["remote", "add", name, url]);
    add("backup", "https://gitlab.com/acme/app.git");
    assert_eq!(github().await, None);
    add("fork", "git@github.com:me/app.git");
    assert_eq!(github().await.as_deref(), Some("me/app"));
    add("origin", "https://github.com/acme/app.git");
    assert_eq!(github().await.as_deref(), Some("acme/app"));
    git(dir.path(), &["checkout", "-qb", "work"]);
    git(dir.path(), &["config", "branch.work.remote", "fork"]);
    assert_eq!(github().await.as_deref(), Some("me/app"));
}

#[tokio::test]
async fn spec_chatwork_010_lists_against_the_start_it_is_told() {
    let dir = repository();
    let at = dir.path();
    write(at, "chat.txt", b"work\n");
    git(at, &["add", "."]);
    git(at, &["commit", "-qm", "work"]);
    write(at, "open.txt", b"open\n");
    for (start, listed) in [
        ("HEAD", vec!["open.txt"]),
        ("HEAD~1", vec!["chat.txt", "open.txt"]),
        ("HEAD~1^{tree}", vec!["chat.txt", "open.txt"]),
    ] {
        let told = Command::new("git")
            .current_dir(at)
            .args(["rev-parse", start])
            .output()
            .unwrap();
        let told = String::from_utf8(told.stdout).unwrap();
        let with = ComparedWith {
            branch: "main".into(),
            base: ObjectId::parse(told.trim()).unwrap(),
        };
        let read = service().read(at, Some(&with)).await.unwrap();
        let ChangesRead::Ready(ready) = read else {
            panic!("not ready: {read:?}");
        };
        assert_eq!(ready.repository.base_ref.as_deref(), Some("main"));
        let paths = ready.listing.files().iter().map(|file| file.path.as_str());
        assert_eq!(paths.collect::<Vec<_>>(), listed, "{start}");
    }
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
        Some(&nessa_changes::domain::blob_id(format, b"a.txt"))
    );
    assert_eq!(
        row(&ready, "dangling").new_blob(),
        Some(&nessa_changes::domain::blob_id(format, b"nowhere"))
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
    write(dir.path(), "dir/inner.txt", b"inner\n");
    let outside = TempDir::new().unwrap();
    write(outside.path(), "inner.txt", b"inner\n");
    write(outside.path(), "secret.txt", b"secret\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    std::fs::remove_dir_all(dir.path().join("dir")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("dir")).unwrap();
    assert_eq!(
        file(&service, dir.path(), &ready, "dir/inner.txt").await,
        Shown::Other(FileAnswer::Changed)
    );
    let id = nessa_changes::domain::blob_id(ObjectFormat::Sha1, b"secret\n");
    let unlisted = service
        .file(
            dir.path(),
            FileRequest {
                version: ready.listing.version().to_string(),
                path: "dir/secret.txt".into(),
                side: FileSide::New,
                old_blob: None,
                new_blob: Some(id.to_string()),
                offset: 0,
                max_bytes: 32_768,
            },
        )
        .await;
    assert!(matches!(unlisted, Err(ChangesError::InvalidRequest(_))));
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
async fn no_attributes_source_can_name_a_filter_that_hides_an_edit() {
    let dir = repository();
    write(dir.path(), "b.txt", b"one\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "b"]);
    let marker = dir.path().join("filter-ran");
    let original = dir.path().join("original");
    std::fs::write(&original, b"one\ntwo\n").unwrap();
    let hide = format!("touch {} && cat {}", marker.display(), original.display());
    git(dir.path(), &["config", "filter.hide.clean", &hide]);
    git(dir.path(), &["config", "filter.hide.required", "true"]);
    git(dir.path(), &["config", "filter.dotted.name.process", &hide]);
    write(dir.path(), ".git/info/attributes", b"a.txt filter=hide\n");
    let global = dir.path().join("global-attributes");
    std::fs::write(&global, b"b.txt filter=dotted.name\n").unwrap();
    git(
        dir.path(),
        &["config", "core.attributesFile", &global.to_string_lossy()],
    );
    write(dir.path(), "a.txt", b"edited\n");
    write(dir.path(), "b.txt", b"edited\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert_eq!(row(&ready, "a.txt").status, ChangedStatus::Modified);
    assert_eq!(row(&ready, "b.txt").status, ChangedStatus::Modified);
    assert!(!marker.exists(), "a filter ran");
}

#[test]
fn filter_drivers_are_named_whole_even_with_dots() {
    assert_eq!(
        filter_drivers(b"filter.lfs.clean\nfilter.lfs.smudge\nfilter.a.b.process\n"),
        vec!["a.b".to_owned(), "lfs".to_owned()]
    );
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
        service.read(dir.path(), None).await.unwrap(),
        ChangesRead::NotRepository
    );
    assert_eq!(
        service.read(&dir.path().join("gone"), None).await.unwrap(),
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
async fn an_object_the_repository_does_not_hold_is_missing() {
    let dir = repository();
    let reader = GitRepositoryReader::new("git");
    let Opened::Repository(repository) = reader.open(dir.path()).await.unwrap() else {
        panic!("not a repository");
    };
    let id = ObjectId::parse("0123456789012345678901234567890123456789").unwrap();
    assert_eq!(
        reader.blob(&repository, &id, 1024).await.unwrap(),
        BlobRead::Missing
    );
}

#[tokio::test]
async fn a_missing_git_is_unavailable() {
    let dir = repository();
    let service = ChangesService::new(
        Arc::new(GitRepositoryReader::new("/nonexistent/git")),
        Arc::new(Guides::default()),
        Arc::new(PlainGuides),
    );
    assert_eq!(
        service.read(dir.path(), None).await,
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
    assert!(parse_version("git version 2.43.0").unwrap() < MIN_GIT);
    assert!(parse_version("git version 2.44.0").unwrap() >= MIN_GIT);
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
    let parsed = parse_diff(output.as_bytes()).unwrap();
    assert!(!parsed.left_out);
    let rows = parsed.rows;
    assert_eq!(rows.len(), 3);
    assert!(rows[0].binary);
    assert_eq!(rows[1].status, ChangedStatus::Renamed);
    assert_eq!(rows[1].old_path.as_ref().unwrap().as_str(), "old.txt");
    assert_eq!(rows[2].kind, WorktreeKind::Gitlink);
    assert_eq!(parse_diff(b":garbage\0"), None);
}

#[test]
fn diff_paths_this_cannot_name_are_left_out_and_said_so() {
    let zeros = "0".repeat(40);
    let a = "a".repeat(40);
    let mut output = format!(":100644 100644 {a} {zeros} M\0a\\b.md\0").into_bytes();
    output.extend_from_slice(format!(":100644 100644 {a} {zeros} M\0").as_bytes());
    output.extend_from_slice(b"caf\xe9.txt\0");
    output.extend_from_slice(format!(":100644 100644 {a} {zeros} M\0ok.txt\0").as_bytes());
    output.extend_from_slice(b"1\t1\ta\\b.md\0");
    output.extend_from_slice(b"1\t1\tcaf\xe9.txt\0");
    output.extend_from_slice(b"2\t3\tok.txt\0");
    let parsed = parse_diff(&output).unwrap();
    assert!(parsed.left_out);
    assert_eq!(parsed.rows.len(), 1);
    assert_eq!(parsed.rows[0].path.as_str(), "ok.txt");
    assert_eq!((parsed.rows[0].additions, parsed.rows[0].deletions), (2, 3));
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
        Some(&nessa_changes::domain::blob_id(
            ObjectFormat::Sha1,
            &changed
        ))
    );
    assert_eq!(big.large_stamp(), None);
    assert_eq!(
        file(&service, dir.path(), &ready, "big.txt").await,
        Shown::Other(FileAnswer::TooLarge { limit: 524_288 })
    );
}

#[tokio::test]
async fn a_nested_repository_with_no_commit_is_a_submodule_with_no_sides() {
    let dir = repository();
    std::fs::create_dir(dir.path().join("fresh")).unwrap();
    git(&dir.path().join("fresh"), &["init", "-q"]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let found = row(&ready, "fresh");
    assert_eq!(found.status, ChangedStatus::Submodule);
    assert_eq!((found.old_blob.as_ref(), found.new_blob()), (None, None));
}

#[tokio::test]
async fn a_path_removed_from_the_index_but_on_disk_is_one_modified_row() {
    let dir = repository();
    write(dir.path(), "a.txt", b"one\ntwo\nthree\n");
    git(dir.path(), &["rm", "-q", "--cached", "a.txt"]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    let rows: Vec<_> = ready
        .listing
        .files()
        .iter()
        .filter(|row| row.path.as_str() == "a.txt")
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, ChangedStatus::Modified);
    assert!(rows[0].old_blob.is_some());
    assert_eq!(
        file(&service, dir.path(), &ready, "a.txt").await,
        Shown::Texts {
            old: Some("one\ntwo\n".into()),
            new: Some("one\ntwo\nthree\n".into()),
        }
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_mode_change_is_another_version() {
    use std::os::unix::fs::PermissionsExt;
    let dir = repository();
    write(dir.path(), "a.txt", b"one\ntwo\nmore\n");
    let service = service();
    let before = ready(&service, dir.path()).await;
    let path = dir.path().join("a.txt");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let after = ready(&service, dir.path()).await;
    assert_ne!(before.listing.version(), after.listing.version());
    assert_eq!(row(&after, "a.txt").new_mode, 0o100_755);
}

#[tokio::test]
async fn the_same_change_in_another_repository_is_another_version() {
    let one = repository();
    let two = repository();
    write(one.path(), "new.txt", b"n\n");
    write(two.path(), "new.txt", b"n\n");
    let service = service();
    let first = ready(&service, one.path()).await;
    let second = ready(&service, two.path()).await;
    assert_eq!(first.listing.files(), second.listing.files());
    assert_ne!(first.listing.version(), second.listing.version());
}

#[tokio::test]
async fn a_path_over_1024_bytes_is_left_out_and_truncates() {
    let dir = repository();
    let long = (0..8)
        .map(|_| "d".repeat(150))
        .collect::<Vec<_>>()
        .join("/")
        + "/f.txt";
    assert!(long.len() > 1024);
    write(dir.path(), &long, b"x\n");
    write(dir.path(), "short.txt", b"x\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(ready.listing.truncated());
    assert!(ready.listing.file(&long).is_none());
    assert!(ready.listing.file("short.txt").is_some());
}

#[cfg(unix)]
#[tokio::test]
async fn paths_this_cannot_name_are_left_out_and_truncate() {
    use std::os::unix::ffi::OsStrExt;
    let dir = repository();
    write(dir.path(), "tracked\\name.txt", b"one\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "named"]);
    write(dir.path(), "tracked\\name.txt", b"two\n");
    write(dir.path(), "untracked\\name.txt", b"x\n");
    std::fs::write(
        dir.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9.txt")),
        b"x\n",
    )
    .unwrap();
    write(dir.path(), "plain.txt", b"x\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(ready.listing.truncated());
    assert!(ready.listing.file("plain.txt").is_some());
    assert!(ready.listing.file("tracked\\name.txt").is_none());
    assert!(ready.listing.file("untracked\\name.txt").is_none());
}

#[tokio::test]
async fn a_file_edited_into_binary_after_the_listing_reads_as_changed() {
    let dir = repository();
    write(dir.path(), "a.txt", b"one\ntwo\nthree\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    write(dir.path(), "a.txt", b"\0\0\0");
    let found = row(&ready, "a.txt");
    let answer = service
        .file(
            dir.path(),
            FileRequest {
                version: ready.listing.version().to_string(),
                path: "a.txt".into(),
                side: FileSide::New,
                old_blob: found.old_blob.as_ref().map(ToString::to_string),
                new_blob: found.new_blob().map(ToString::to_string),
                offset: 0,
                max_bytes: 1024,
            },
        )
        .await
        .unwrap();
    assert_eq!(answer, FileAnswer::Changed);
}

#[cfg(unix)]
#[tokio::test]
async fn a_pipe_is_not_listed_and_never_waited_on() {
    let dir = repository();
    let pipe = dir.path().join("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    write(dir.path(), "new.txt", b"n\n");
    let service = service();
    let ready = ready(&service, dir.path()).await;
    assert!(ready.listing.file("pipe").is_none());
    assert!(ready.listing.file("new.txt").is_some());
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_that_cannot_be_read_fails_the_listing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = repository();
    write(dir.path(), "locked.txt", b"secret\n");
    let path = dir.path().join("locked.txt");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        return;
    }
    let answer = service().read(dir.path(), None).await;
    assert!(
        matches!(answer, Err(ChangesError::GitFailed(_))),
        "{answer:?}"
    );
}

#[tokio::test]
async fn every_added_modified_or_renamed_row_has_a_new_side() {
    let dir = repository();
    write(dir.path(), "a.txt", b"one\ntwo\nmore\n");
    write(dir.path(), "new.txt", b"n\n");
    write(dir.path(), "big.txt", &vec![b'a'; 1024 * 1024 + 1]);
    let service = service();
    let ready = ready(&service, dir.path()).await;
    for row in ready.listing.files() {
        if matches!(
            row.status,
            ChangedStatus::Added | ChangedStatus::Modified | ChangedStatus::Renamed
        ) {
            assert!(
                row.new_blob().is_some() || row.large_stamp().is_some(),
                "{row:?}"
            );
        }
    }
}

struct Pushable {
    _remote: TempDir,
    work: TempDir,
}

fn pushable() -> Pushable {
    let remote = TempDir::new().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    let work = repository();
    let address = remote.path().to_str().unwrap();
    git(work.path(), &["remote", "add", "origin", address]);
    git(work.path(), &["push", "-q", "-u", "origin", "main"]);
    Pushable {
        _remote: remote,
        work,
    }
}

fn commit(dir: &Path, title: &str) {
    git(dir, &["commit", "-q", "--allow-empty", "-m", title]);
}

async fn would_push(dir: &Path, line: &str) -> Option<Push> {
    would_push_in(dir, None, line).await
}

async fn would_push_in(dir: &Path, named: Option<&Path>, line: &str) -> Option<Push> {
    let place = TempDir::new().unwrap();
    would_push_with(git_after(place.path(), ""), dir, named, line).await
}

#[cfg(unix)]
fn git_after(place: &Path, first: &str) -> PathBuf {
    let program = place.join("git");
    let run = format!(
        "#!/bin/sh\nexport GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null\n{first}\nexec git \"$@\"\n"
    );
    let written = Command::new("sh")
        .args([
            "-c",
            r#"printf '%s' "$1" > "$2" && chmod +x "$2""#,
            "sh",
            &run,
        ])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    program
}

#[cfg(not(unix))]
fn git_after(_: &Path, _: &str) -> PathBuf {
    "git".into()
}

async fn would_push_with(
    program: PathBuf,
    dir: &Path,
    named: Option<&Path>,
    line: &str,
) -> Option<Push> {
    let argv: Vec<String> = line.split(' ').map(str::to_owned).collect();
    let command = PushCommand::read(&argv).unwrap();
    service_with(program)
        .push(dir, named, &command)
        .await
        .unwrap()
}

fn told(push: Option<Push>) -> Option<(String, Vec<String>, u64)> {
    push.map(|push| {
        (
            format!("{}/{}", push.remote, push.branch),
            push.commits
                .into_iter()
                .map(|commit| commit.title)
                .collect(),
            push.more,
        )
    })
}

fn to(place: &str, titles: &[&str]) -> Option<(String, Vec<String>, u64)> {
    let titles = titles.iter().map(|title| (*title).to_owned()).collect();
    Some((place.to_owned(), titles, 0))
}

#[tokio::test]
async fn spec_pushreview_002_a_known_branch_gets_what_it_lacks() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    commit(dir, "second");
    commit(dir, "third");
    let expected = to("origin/main", &["third", "second"]);
    for line in [
        "git push",
        "git push origin",
        "git push origin main",
        "git push origin HEAD",
        "git push origin HEAD:main",
    ] {
        assert_eq!(told(would_push(dir, line).await), expected, "{line}");
    }
    git(dir, &["push", "-q"]);
    let nothing = told(would_push(dir, "git push").await);
    assert_eq!(nothing, to("origin/main", &[]));
}

#[tokio::test]
async fn spec_pushreview_002_a_new_branch_gets_what_the_remote_lacks() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    git(dir, &["checkout", "-q", "-b", "work"]);
    commit(dir, "mine");
    let pushed = told(would_push(dir, "git push -u origin work").await);
    assert_eq!(pushed, to("origin/work", &["mine"]));
    let line = "git push origin work:refs/heads/theirs";
    assert_eq!(
        told(would_push(dir, line).await),
        to("origin/theirs", &["mine"])
    );
}

#[tokio::test]
async fn spec_pushreview_003_twenty_commits_and_the_number_left_out() {
    let Pushable { work, _remote } = pushable();
    for number in 0..23 {
        commit(work.path(), &format!("{number} {}", "\u{e9}".repeat(300)));
    }
    let push = would_push(work.path(), "git push").await.unwrap();
    assert_eq!((push.commits.len(), push.more), (20, 3));
    assert!(push.commits[0].title.starts_with("22 "));
    assert_eq!(push.commits[0].title.chars().count(), 200);
}

#[tokio::test]
async fn spec_pushreview_004_what_git_would_refuse_or_change_is_not_told() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    commit(dir, "second");
    for line in [
        "git push upstream main",
        "git push https:/example.com/x main",
        "git push origin nowhere",
    ] {
        assert_eq!(would_push(dir, line).await, None, "{line}");
    }
    git(dir, &["tag", "v1"]);
    assert_eq!(would_push(dir, "git push origin v1").await, None);
    git(dir, &["tag", "main"]);
    assert_eq!(would_push(dir, "git push origin main").await, None);
    git(dir, &["tag", "-d", "main"]);
    for (key, value) in [
        ("push.default", "matching"),
        ("push.followTags", "true"),
        ("remote.origin.push", "main"),
        ("remote.origin.pushurl", "/elsewhere"),
        ("url./elsewhere.pushInsteadOf", "/"),
    ] {
        git(dir, &["config", key, value]);
        assert_eq!(would_push(dir, "git push origin main").await, None, "{key}");
        git(dir, &["config", "--unset", key]);
    }
    let twice = ["config", "--add", "remote.origin.url", "/elsewhere"];
    git(dir, &twice);
    assert_eq!(would_push(dir, "git push origin main").await, None);
    git(
        dir,
        &["config", "--unset", "remote.origin.url", "/elsewhere"],
    );
    assert!(would_push(dir, "git push origin main").await.is_some());
    git(dir, &["config", "push.default", "upstream"]);
    assert_eq!(would_push(dir, "git push origin main").await, None);
    git(dir, &["config", "--unset", "push.default"]);
    git(dir, &["checkout", "-q", "-b", "alone"]);
    assert_eq!(would_push(dir, "git push").await, None);
    git(dir, &["checkout", "-q", "--detach"]);
    assert_eq!(would_push(dir, "git push").await, None);
    assert_eq!(would_push(dir, "git push origin HEAD").await, None);
}

#[tokio::test]
async fn spec_pushreview_002_a_replaced_commit_is_told_as_it_is_sent() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    commit(dir, "harmless");
    git(dir, &["branch", "harmless"]);
    git(dir, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(dir, "what is sent");
    git(dir, &["replace", "main", "harmless"]);
    git(dir, &["config", "i18n.logOutputEncoding", "UTF-16"]);
    let push = told(would_push(dir, "git push").await);
    assert_eq!(push, to("origin/main", &["what is sent"]));
}

#[tokio::test]
async fn spec_pushreview_004_a_destination_that_may_be_a_tag() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    git(dir, &["push", "-q", "origin", "main:refs/tags/release"]);
    commit(dir, "second");
    for line in [
        "git push --force origin HEAD:release",
        "git push origin main:release",
    ] {
        assert_eq!(would_push(dir, line).await, None, "{line}");
    }
    let line = "git push origin main:main";
    assert!(would_push(dir, line).await.is_some());
    git(dir, &["tag", "main", "HEAD~1"]);
    assert_eq!(would_push(dir, "git push origin HEAD:main").await, None);
}

#[tokio::test]
async fn spec_pushreview_004_names_git_would_refuse() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    commit(dir, "second");
    for line in [
        "git push origin main:refs/heads/bad.lock",
        "git push origin main~1",
        "git push origin main@{0}",
    ] {
        assert_eq!(would_push(dir, line).await, None, "{line}");
    }
    git(dir, &["tag", "main", "HEAD:a.txt"]);
    for line in ["git push origin main", "git push origin HEAD:main"] {
        assert_eq!(would_push(dir, line).await, None, "a tag of a file: {line}");
    }
    let line = "git push origin HEAD:refs/heads/main";
    assert!(would_push(dir, line).await.is_some());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_pushreview_004_a_remote_seen_anew_while_reading() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    git(dir, &["checkout", "-q", "-b", "work"]);
    commit(dir, "one");
    commit(dir, "two");
    let place = TempDir::new().unwrap();
    let fetched =
        r#"case " $* " in *" log "*) git update-ref refs/remotes/origin/main HEAD~1;; esac"#;
    let program = git_after(place.path(), fetched);
    let line = "git push origin work";
    let push = would_push_with(program.clone(), dir, None, line).await;
    assert_eq!(push, None);
    let push = would_push_with(program, dir, None, line).await;
    assert_eq!(told(push), to("origin/work", &["two"]));
}

#[tokio::test]
async fn spec_pushreview_004_a_remote_kept_under_other_names() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    let other = "+refs/heads/*:refs/remotes/origin/prefix/*";
    git(dir, &["config", "remote.origin.fetch", other]);
    git(dir, &["fetch", "-q"]);
    commit(dir, "second");
    for line in ["git push", "git push origin main"] {
        assert_eq!(would_push(dir, line).await, None, "{line}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_pushreview_004_the_computers_own_settings_count() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    let place = TempDir::new().unwrap();
    git(place.path(), &["init", "-q", "--bare", "other"]);
    let other = place.path().join("other");
    git(dir, &["remote", "add", "other", other.to_str().unwrap()]);
    git(dir, &["push", "-q", "other", "main"]);
    commit(dir, "sent to origin only");
    git(dir, &["push", "-q"]);
    let settings = place.path().join("settings");
    std::fs::write(
        &settings,
        "[remote]\n\tpushDefault = other\n[push]\n\tdefault = current\n",
    )
    .unwrap();
    let first = format!("export GIT_CONFIG_SYSTEM='{}'", settings.display());
    let program = git_after(place.path(), &first);
    let push = would_push_with(program, dir, None, "git push").await;
    assert_eq!(told(push), to("other/main", &["sent to origin only"]));
}

#[tokio::test]
async fn spec_pushreview_004_a_push_that_takes_commits_away() {
    let Pushable { work, _remote } = pushable();
    let dir = work.path();
    commit(dir, "theirs");
    git(dir, &["push", "-q"]);
    git(dir, &["reset", "-q", "--hard", "HEAD~1"]);
    commit(dir, "mine");
    for line in ["git push", "git push --force", "git push origin +main"] {
        assert_eq!(would_push(dir, line).await, None, "{line}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_pushreview_005_a_link_out_of_the_chats_folder_tells_nothing() {
    use std::os::unix::fs::symlink;
    let Pushable { work, _remote } = pushable();
    let chat = TempDir::new().unwrap();
    let place = chat.path();
    std::fs::rename(work.path(), place.join("inner")).unwrap();
    symlink("inner", place.join("in")).unwrap();
    let outside = pushable();
    symlink(outside.work.path(), place.join("out")).unwrap();
    for (named, shown) in [
        ("inner", true),
        ("in", true),
        ("out", false),
        ("gone", false),
    ] {
        let push = would_push_in(place, Some(Path::new(named)), "git push").await;
        assert_eq!(push.is_some(), shown, "{named}");
    }
    let beside = TempDir::new().unwrap();
    let linked = beside.path().join("chat");
    symlink(place, &linked).unwrap();
    let named = linked.join("inner");
    let push = would_push_in(&linked, Some(&named), "git push").await;
    assert!(push.is_some(), "the chat's own folder may be a link");
}

#[tokio::test]
async fn spec_pushreview_004_a_folder_that_is_no_repository_tells_nothing() {
    let dir = TempDir::new().unwrap();
    assert_eq!(would_push(dir.path(), "git push").await, None);
    let gone = dir.path().join("gone");
    assert_eq!(would_push(&gone, "git push").await, None);
}
