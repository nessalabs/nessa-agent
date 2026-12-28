use super::*;
use nessa_changes::application::{
    ChangesService, EntryChange, GuideStore, ListedEntry, ProjectFiles, SearchHit, StoreFuture,
    StoredGuide, MAX_SEARCH_RESULTS,
};
use nessa_changes::plain_guides::PlainGuides;
use std::sync::Arc;
use tempfile::TempDir;

struct NoGuides;

impl GuideStore for NoGuides {
    fn guide<'a>(&'a self, _: &'a Path) -> StoreFuture<'a, Option<StoredGuide>> {
        Box::pin(async { Ok(None) })
    }
    fn put<'a>(&'a self, _: &'a Path, _: StoredGuide) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
    fn forget_written_by<'a>(&'a self, _: &'a str) -> StoreFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn files_with(program: &str) -> ProjectFiles {
    let reader = Arc::new(GitRepositoryReader::new(program));
    let changes = ChangesService::new(reader.clone(), Arc::new(NoGuides), Arc::new(PlainGuides));
    ProjectFiles::new(reader, Arc::new(changes))
}

struct Project {
    folder: TempDir,
    files: ProjectFiles,
}

impl Project {
    fn plain() -> Self {
        Self {
            folder: TempDir::new().unwrap(),
            files: files_with("git"),
        }
    }

    fn repository() -> Self {
        let project = Self::plain();
        project.git(&["init", "-q"]);
        project
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn put(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.at(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(self.folder.path())
            .args([
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "kept"]);
    }

    async fn list(&self, path: &str) -> Result<Vec<ListedEntry>, FolderRefusal> {
        self.files.list(self.folder.path(), path, None).await
    }

    async fn paths(&self, path: &str) -> Vec<String> {
        let listed = self.list(path).await.unwrap();
        listed.into_iter().map(|entry| entry.path).collect()
    }

    async fn search(&self, words: &str) -> Found<SearchHit> {
        self.files.search(self.folder.path(), words).await.unwrap()
    }

    async fn read(&self, path: &str, offset: u64, most: u64) -> Option<FilePart> {
        let read = self.files.read(self.folder.path(), path, offset, most);
        read.await.unwrap()
    }
}

#[tokio::test]
async fn spec_sessarea_101_a_folder_is_listed_folders_first_with_sizes() {
    let project = Project::plain();
    project.put("b.txt", "four");
    project.put("A.txt", "");
    project.put("zoo/keeper.txt", "x");
    project.put(".hidden", "x");
    let listed = project.list("").await.unwrap();
    let told: Vec<_> = listed
        .iter()
        .map(|entry| (entry.path.as_str(), entry.kind, entry.size, entry.change))
        .collect();
    assert_eq!(
        told,
        [
            ("zoo", EntryKind::Folder, None, None),
            (".hidden", EntryKind::File, Some(1), None),
            ("A.txt", EntryKind::File, Some(0), None),
            ("b.txt", EntryKind::File, Some(4), None),
        ]
    );
    assert_eq!(project.paths("zoo").await, ["zoo/keeper.txt"]);
}

#[tokio::test]
async fn spec_sessarea_101_what_the_repository_ignores_is_left_out() {
    let project = Project::repository();
    project.put(".gitignore", "build\nkept\n*.log\n");
    project.put("build/out.js", "x");
    project.put("kept/tracked.txt", "x");
    project.put("src/main.rs", "x");
    project.put("src/run.log", "x");
    project.put("tracked.log", "x");
    project.put(":odd.txt", "x");
    project.git(&["add", "-f", "kept/tracked.txt", "tracked.log"]);
    project.commit();
    assert_eq!(
        project.paths("").await,
        ["kept", "src", ".gitignore", ":odd.txt", "tracked.log"]
    );
    assert_eq!(project.paths("src").await, ["src/main.rs"]);
}

#[tokio::test]
async fn spec_sessarea_101_a_change_is_marked_as_the_changes_of_the_folder_tell_it() {
    let project = Project::repository();
    for path in [
        "edited.txt",
        "gone.txt",
        "same.txt",
        "deep/down/edited.txt",
        "old.txt",
    ] {
        project.put(path, format!("a line of {path}\n").repeat(9));
    }
    project.commit();
    project.put("edited.txt", "other");
    project.put("deep/down/edited.txt", "other");
    project.put("new.txt", "new");
    std::fs::remove_file(project.at("gone.txt")).unwrap();
    std::fs::rename(project.at("old.txt"), project.at("moved.txt")).unwrap();
    let marks = |listed: Vec<ListedEntry>| -> Vec<(String, Option<EntryChange>)> {
        let marks = listed.into_iter();
        marks.map(|entry| (entry.path, entry.change)).collect()
    };
    let row = |path: &str, change| (path.to_owned(), change);
    assert_eq!(
        marks(project.list("").await.unwrap()),
        [
            row("deep", Some(EntryChange::Modified)),
            row("edited.txt", Some(EntryChange::Modified)),
            row("gone.txt", Some(EntryChange::Deleted)),
            row("moved.txt", Some(EntryChange::Added)),
            row("new.txt", Some(EntryChange::Added)),
            row("old.txt", Some(EntryChange::Deleted)),
            row("same.txt", None),
        ]
    );
    let within = project.files.list(&project.at("deep"), "down", None).await;
    assert_eq!(
        marks(within.unwrap()),
        [row("down/edited.txt", Some(EntryChange::Modified))]
    );
}

#[tokio::test]
async fn spec_sessarea_101_a_folder_that_was_deleted_is_still_listed() {
    let project = Project::repository();
    project.put("src/old/a.txt", "x");
    project.put("src/kept.txt", "x");
    project.commit();
    std::fs::remove_dir_all(project.at("src/old")).unwrap();
    let listed = project.list("src").await.unwrap();
    assert_eq!(listed[0].path, "src/old");
    assert_eq!(
        (listed[0].kind, listed[0].change),
        (EntryKind::Folder, Some(EntryChange::Deleted))
    );
    let within = project.list("src/old").await.unwrap();
    assert_eq!(
        (within[0].path.as_str(), within[0].change),
        ("src/old/a.txt", Some(EntryChange::Deleted))
    );
}

#[tokio::test]
async fn spec_sessarea_101_a_long_folder_goes_on_after_the_last_entry_told() {
    let project = Project::plain();
    for path in ["a/x", "b/x", "c.txt", "d.txt"] {
        project.put(path, "x");
    }
    let whole = project.list("").await.unwrap();
    for (index, entry) in whole.iter().enumerate() {
        let cursor = entry.cursor();
        let rest = project.files.list(project.folder.path(), "", Some(&cursor));
        assert_eq!(rest.await.unwrap(), whole[index + 1..]);
    }
    let odd = project
        .files
        .list(project.folder.path(), "a", Some("c.txt"));
    assert_eq!(odd.await, Err(FolderRefusal::Invalid));
}

#[tokio::test]
async fn spec_sessarea_100_only_a_folder_of_the_project_is_listed() {
    let project = Project::repository();
    project.put("a.txt", "x");
    for (path, why) in [
        ("a.txt", FolderRefusal::NotAFolder),
        ("missing", FolderRefusal::NotFound),
        ("..", FolderRefusal::NotFound),
        ("/etc", FolderRefusal::NotFound),
        (".git", FolderRefusal::NotFound),
    ] {
        assert_eq!(project.list(path).await, Err(why), "{path}");
    }
    let gone = project.files.list(&project.at("missing"), "", None).await;
    assert_eq!(gone, Err(FolderRefusal::NotFound));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_sessarea_100_a_link_is_followed_only_while_it_stays_inside() {
    use std::os::unix::fs::symlink;
    let outside = TempDir::new().unwrap();
    std::fs::write(outside.path().join("secret.txt"), "needle").unwrap();
    let project = Project::repository();
    project.put("src/a.txt", "inside");
    symlink(outside.path(), project.at("out")).unwrap();
    symlink(outside.path().join("secret.txt"), project.at("secret.txt")).unwrap();
    symlink(project.at("src"), project.at("in")).unwrap();
    symlink(project.at("src/a.txt"), project.at("b.txt")).unwrap();
    symlink(project.at(".git"), project.at("history")).unwrap();
    symlink(project.at("round"), project.at("round")).unwrap();
    assert_eq!(project.paths("").await, ["in", "src", "b.txt"]);
    assert_eq!(project.paths("in").await, ["in/a.txt"]);
    for path in ["out", "history", "round"] {
        assert_eq!(
            project.list(path).await,
            Err(FolderRefusal::NotFound),
            "{path}"
        );
    }
    for path in ["out/secret.txt", "secret.txt", "history/HEAD", "round"] {
        assert_eq!(project.read(path, 0, 100).await, None, "{path}");
    }
    let read = project.read("b.txt", 0, 100).await.unwrap();
    assert_eq!(read.data.as_deref(), Some(&b"inside"[..]));
    assert_eq!(project.search("needle").await.items, []);
    assert_eq!(project.search("secret").await.items, []);
}

#[tokio::test]
async fn spec_sessarea_103_a_file_is_read_in_parts_until_its_size() {
    let project = Project::plain();
    project.put("a.txt", "0123456789");
    let first = project.read("a.txt", 0, 4).await.unwrap();
    assert_eq!(
        (first.size, first.data.as_deref()),
        (10, Some(&b"0123"[..]))
    );
    let last = project.read("a.txt", 8, 4).await.unwrap();
    assert_eq!(last.data.as_deref(), Some(&b"89"[..]));
    assert_eq!(last.version, first.version);
    let past = project.read("a.txt", 50, 4).await.unwrap();
    assert_eq!(past.data.as_deref(), Some(&b""[..]));
    project.put("a.txt", "0123456789a");
    assert_ne!(
        project.read("a.txt", 0, 4).await.unwrap().version,
        first.version
    );
}

#[tokio::test]
async fn spec_sessarea_103_what_is_no_text_file_is_told_without_its_bytes() {
    let project = Project::repository();
    project.put("picture.png", [&b"PNG\0"[..], &[b'a'; 9_000]].concat());
    project.put("folder/a.txt", "x");
    #[cfg(unix)]
    let _socket = std::os::unix::net::UnixListener::bind(project.at("socket")).unwrap();
    for offset in [0, 9_000] {
        let read = project.read("picture.png", offset, 100).await.unwrap();
        assert_eq!((read.size, read.data), (9_004, None));
    }
    for path in [
        "",
        "folder",
        "missing",
        "folder/a.txt/b",
        ".git/HEAD",
        "../a",
        "/etc/passwd",
        &"n".repeat(300),
        "socket",
    ] {
        assert_eq!(project.read(path, 0, 100).await, None, "{path}");
    }
    for most in [0, 32 * 1024 + 1] {
        let read = project
            .files
            .read(project.folder.path(), "folder/a.txt", 0, most);
        assert_eq!(read.await, Err(FolderRefusal::Invalid));
    }
}

fn told(found: &Found<SearchHit>) -> Vec<(&str, Option<u64>, Option<&str>)> {
    let items = found.items.iter();
    items
        .map(|hit| (hit.path.as_str(), hit.line, hit.text.as_deref()))
        .collect()
}

#[tokio::test]
async fn spec_sessarea_102_names_come_before_text_and_ignored_files_not_at_all() {
    for project in [Project::repository(), Project::plain()] {
        project.put(".gitignore", "build\n");
        project.put("src/reader.rs", "nothing here\n");
        project.put("src/other.rs", "one\n  use Reader;\n");
        project.put("reader/deep.rs", "x\n");
        project.put("build.txt", "x\0reader");
        project.put("été.txt", "x\n");
        let found = project.search("reader").await;
        assert_eq!(
            told(&found),
            [
                ("src/reader.rs", None, None),
                ("reader/deep.rs", None, None),
                ("src/other.rs", Some(2), Some("use Reader;")),
            ]
        );
        assert!(!found.more);
        let both = project.search("reader use").await;
        assert_eq!(
            told(&both),
            [("src/other.rs", Some(2), Some("use Reader;"))]
        );
        assert_eq!(
            told(&project.search("ÉTÉ").await),
            [("été.txt", None, None)]
        );
    }
    let project = Project::repository();
    project.put(".gitignore", "build\n");
    project.put("build/reader.rs", "reader");
    project.put("gone_reader.rs", "reader");
    project.commit();
    std::fs::remove_file(project.at("gone_reader.rs")).unwrap();
    assert_eq!(project.search("reader").await.items, []);
}

#[tokio::test]
async fn spec_sessarea_102_a_tracked_file_is_searched_though_ignored() {
    let project = Project::repository();
    project.put(".gitignore", "*.log\n");
    project.put("kept.log", "a needle\n");
    project.put("left.log", "a needle\n");
    project.git(&["add", "-f", "kept.log"]);
    project.commit();
    let found = project.search("needle").await;
    assert_eq!(told(&found), [("kept.log", Some(1), Some("a needle"))]);
    assert!(!found.more);
}

#[tokio::test]
async fn spec_sessarea_102_a_line_is_found_whatever_the_case_of_any_letter() {
    let project = Project::repository();
    project.put("a.txt", "un été chaud\n");
    let found = project.search("ÉTÉ").await;
    assert_eq!(told(&found), [("a.txt", Some(1), Some("un été chaud"))]);
}

#[tokio::test]
async fn spec_sessarea_102_a_folder_without_a_repository_leaves_out_what_its_gitignore_names() {
    let project = Project::plain();
    project.put(".gitignore", "build/\n");
    project.put("build/needle.txt", "needle");
    project.put("src/needle.txt", "needle");
    let found = project.search("needle").await;
    assert_eq!(
        told(&found),
        [
            ("src/needle.txt", None, None),
            ("src/needle.txt", Some(1), Some("needle"))
        ]
    );
    assert_eq!(project.paths("").await, ["src", ".gitignore"]);
    assert!(!project.at(".git").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_sessarea_102_a_line_break_in_a_name_is_part_of_the_name() {
    for project in [Project::repository(), Project::plain()] {
        project.put("alpha\nbeta.txt", "one\nneedle\n");
        project.put("beta.txt", "needle\n");
        let found = project.search("needle").await;
        assert_eq!(
            told(&found),
            [
                ("alpha\nbeta.txt", Some(2), Some("needle")),
                ("beta.txt", Some(1), Some("needle"))
            ]
        );
    }
}

#[tokio::test]
async fn spec_sessarea_102_a_repository_inside_a_plain_folder_keeps_its_own_ignores() {
    let project = Project::plain();
    project.put("app/.gitignore", "node_modules\n");
    project.put("app/needle.txt", "x");
    project.put("app/node_modules/needle.js", "x");
    project.put("needle.md", "x");
    let made = Command::new("git")
        .current_dir(project.at("app"))
        .args(["init", "-q"])
        .status();
    assert!(made.unwrap().success());
    let found = project.search("needle").await;
    let names: Vec<_> = found.items.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(names, ["needle.md", "app/needle.txt"]);
}

#[tokio::test]
async fn spec_sessarea_102_a_search_never_reads_words_as_options_or_patterns() {
    let project = Project::repository();
    project.put("a.txt", "--open-files-in-pager=x\na.c\nabc\n");
    for (words, lines) in [
        ("--open-files-in-pager=x", vec![1]),
        ("a.c", vec![2]),
        ("(", vec![]),
    ] {
        let found = project.search(words).await;
        let told: Vec<u64> = found.items.iter().filter_map(|hit| hit.line).collect();
        assert_eq!(told, lines, "{words}");
    }
}

#[tokio::test]
async fn spec_sessarea_102_a_search_that_finds_too_much_says_so() {
    let project = Project::repository();
    for index in 0..30 {
        project.put(&format!("f{index}.txt"), "needle\n".repeat(20));
    }
    let found = project.search("needle").await;
    assert_eq!((found.items.len(), found.more), (MAX_SEARCH_RESULTS, true));
    let project = Project::repository();
    project.put("one.txt", "needle\n".repeat(21));
    let found = project.search("needle").await;
    assert_eq!((found.items.len(), found.more), (20, true));
    for index in 0..120 {
        project.put(&format!("needle{index}.txt"), "x");
    }
    let found = project.search("needle").await;
    assert_eq!((found.items.len(), found.more), (120, true));
}

#[tokio::test]
async fn spec_sessarea_104_the_branch_and_the_github_repository_of_a_folder() {
    let project = Project::repository();
    project.put("src/a.txt", "x");
    let fresh = project.files.branch(project.folder.path()).await.unwrap();
    assert_eq!(
        (fresh.branch.as_deref(), fresh.repositories),
        (Some("main"), vec![])
    );
    project.commit();
    project.git(&["remote", "add", "backup", "https://gitlab.com/acme/app.git"]);
    project.git(&["remote", "add", "fork", "git@github.com:me/app.git"]);
    project.git(&["remote", "add", "origin", "https://github.com/acme/app.git"]);
    let of = |branch: &str| {
        project.git(&["checkout", "-q", branch]);
        project.files.branch(project.folder.path())
    };
    assert_eq!(
        of("main").await.unwrap().repositories,
        ["acme/app", "me/app"]
    );
    project.git(&["branch", "work/on-it"]);
    project.git(&["config", "branch.work/on-it.remote", "fork"]);
    let mine = of("work/on-it").await.unwrap();
    assert_eq!(mine.branch.as_deref(), Some("work/on-it"));
    assert_eq!(mine.repositories, ["me/app", "acme/app"]);
    project.git(&["tag", "work/on-it"]);
    project.git(&["config", "remote.fork.promisor", "true"]);
    project.git(&["config", "remote.fork.partialclonefilter", "blob:none"]);
    let again = project.files.branch(project.folder.path()).await.unwrap();
    assert_eq!(again, mine);
    project.git(&["checkout", "-q", "--detach"]);
    let detached = project.files.branch(&project.at("src")).await.unwrap();
    assert_eq!(
        (detached.branch, &detached.repositories[0][..]),
        (None, "acme/app")
    );
    let plain = Project::plain();
    let none = plain.files.branch(plain.folder.path()).await.unwrap();
    assert_eq!((none.branch, none.repositories), (None, vec![]));
}

#[tokio::test]
async fn spec_sessarea_105_branches_start_with_the_current_one_then_the_newest() {
    let project = Project::repository();
    let none = project.files.branches(project.folder.path()).await.unwrap();
    assert_eq!((none.names, none.current), (vec![], None));
    for (index, branch) in ["old", "new", "mine"].into_iter().enumerate() {
        project.git(&["checkout", "-q", "-b", branch]);
        project.put("a.txt", branch);
        project.git(&["add", "-A"]);
        let date = format!("200{index}-01-01T00:00:00Z");
        let status = Command::new("git")
            .current_dir(project.folder.path())
            .env("GIT_COMMITTER_DATE", date)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", branch])
            .status();
        assert!(status.unwrap().success());
    }
    project.git(&["checkout", "-q", "old"]);
    let told = project.files.branches(project.folder.path()).await.unwrap();
    assert_eq!(told.names, ["old", "mine", "new"]);
    assert_eq!((told.current.as_deref(), told.more), (Some("old"), false));
    let plain = Project::plain();
    let none = plain.files.branches(plain.folder.path()).await;
    assert_eq!(none, Err(FolderRefusal::NotARepository));
}

#[tokio::test]
async fn spec_sessarea_105_a_repository_with_more_branches_than_are_told_says_so() {
    let project = Project::repository();
    project.put("a.txt", "x");
    project.commit();
    for index in 0..205 {
        project.git(&["branch", &format!("b{index}")]);
    }
    let told = project.files.branches(project.folder.path()).await.unwrap();
    assert_eq!((told.names.len(), told.more), (200, true));
    assert_eq!(told.names[0], "main");
}

#[tokio::test]
async fn spec_sessarea_106_without_git_files_are_still_listed_and_found_by_name() {
    let project = Project::plain();
    project.put("a.txt", "needle");
    let files = files_with("no-such-git");
    let folder = project.folder.path();
    let listed = files.list(folder, "", None).await.unwrap();
    assert_eq!((listed.len(), listed[0].change), (1, None));
    let found = files.search(folder, "a.txt").await.unwrap();
    assert_eq!(
        (told(&found), found.more),
        (vec![("a.txt", None, None)], true)
    );
    assert_eq!(files.branch(folder).await, Err(FolderRefusal::Unavailable));
    assert_eq!(
        files.branches(folder).await,
        Err(FolderRefusal::Unavailable)
    );
}
