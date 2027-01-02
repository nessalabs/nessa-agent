use super::*;
use nessa_changes::application::{
    ChangesRead, ChangesService, FileAnswer, FileRequest, FileSide, Opened, OtherChange,
    ReadyChange, RepositoryReader, TurnChanges, TurnPlace,
};
use nessa_changes::domain::MAX_KEPT_FILE_BYTES;
use nessa_changes::plain_guides::{NoGuides, PlainGuides};
use std::fs::File;
use std::process::Stdio;
use std::sync::Arc;
use tempfile::TempDir;

#[cfg(unix)]
#[path = "turns/hostile.rs"]
mod hostile;
#[cfg(unix)]
#[path = "turns/storm.rs"]
mod storm;

fn git(dir: &Path, args: &[&str]) -> String {
    let ran = Command::new("git")
        .current_dir(dir)
        .envs([
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ])
        .envs([
            ("GIT_AUTHOR_NAME", "t"),
            ("GIT_AUTHOR_EMAIL", "t@example.com"),
        ])
        .envs([
            ("GIT_COMMITTER_NAME", "t"),
            ("GIT_COMMITTER_EMAIL", "t@example.com"),
        ])
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stderr(Stdio::null())
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}");
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

fn write(dir: &Path, path: &str, bytes: &[u8]) {
    let full = dir.join(path);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, bytes).unwrap();
}

struct Chats {
    dir: TempDir,
    reader: GitRepositoryReader,
    turns: Arc<TurnChanges>,
    changes: ChangesService,
}

fn repository() -> Chats {
    let dir = TempDir::new().unwrap();
    git(dir.path(), &["init", "-q"]);
    write(dir.path(), "a.txt", b"one\ntwo\n");
    write(dir.path(), "b.txt", b"bee\n");
    write(dir.path(), ".gitignore", b"*.log\n");
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "first"]);
    chats_in(dir)
}

fn chats_in(dir: TempDir) -> Chats {
    let reader = GitRepositoryReader::new("git");
    let shared = Arc::new(reader.clone());
    Chats {
        dir,
        turns: TurnChanges::new(shared.clone(), shared.clone()),
        changes: ChangesService::new(shared, Arc::new(NoGuides), Arc::new(PlainGuides)),
        reader,
    }
}

fn name(chat: &str, turn: &str) -> TurnName {
    TurnName::new(chat, turn).unwrap()
}

impl Chats {
    fn path(&self) -> &Path {
        self.dir.path()
    }

    async fn starts(&self, turn: &TurnName, is_own_copy: bool) {
        let folder = self.path().to_path_buf();
        let at = TurnPlace {
            folder,
            is_own_copy,
        };
        let execution = format!("run-{}", turn.turn());
        let at = move || std::future::ready(Ok(Some(at.clone())));
        self.turns.starts(turn.clone(), execution, at).await;
    }

    fn ends(&self, turn: &TurnName, reported: &[&str]) {
        let reported = reported.iter().map(|path| self.path().join(path));
        self.turns
            .ends(turn, std::future::ready(reported.collect()));
    }

    async fn kept(&self, chat: &str) -> Vec<KeptTurn> {
        self.turns.turns(self.path(), chat).await.unwrap().turns
    }

    async fn read(&self, turn: &TurnName) -> ChangesRead {
        let read = self.changes.read_turn(self.path(), &self.turns, turn).await;
        read.unwrap()
    }

    async fn ready(&self, turn: &TurnName) -> Arc<ReadyChange> {
        match self.read(turn).await {
            ChangesRead::Ready(ready) => ready,
            other => panic!("{other:?}"),
        }
    }

    async fn files(&self, turn: &TurnName) -> Vec<String> {
        let ready = self.ready(turn).await;
        let files = ready.listing.files().iter();
        files.map(|file| file.path.as_str().to_owned()).collect()
    }

    async fn side(&self, ready: &ReadyChange, path: &str, side: FileSide) -> Vec<u8> {
        let row = ready.listing.file(path).unwrap();
        let asked = FileRequest {
            version: ready.listing.version().to_string(),
            path: path.into(),
            side,
            old_blob: row.old_blob.as_ref().map(ToString::to_string),
            new_blob: row.new_blob().map(ToString::to_string),
            offset: 0,
            max_bytes: 1024,
        };
        match self.changes.file(self.path(), asked).await.unwrap() {
            FileAnswer::Ready { data, .. } => data,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_001_before_and_after() {
    let chats = repository();
    write(chats.path(), "a.txt", b"one\nmine\n");
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"one\nmine\nthree\n");
    write(chats.path(), "new/c.txt", b"sea\n");
    std::fs::remove_file(chats.path().join("b.txt")).unwrap();
    chats.ends(&turn, &[]);
    let kept = chats.kept("chat").await;
    let counts = kept[0].kept.as_ref().unwrap().counts;
    let expected = TurnCounts {
        files: 3,
        additions: 2,
        deletions: 1,
        others: 0,
    };
    assert_eq!(counts, expected);
    assert_eq!(chats.files(&turn).await, ["a.txt", "b.txt", "new/c.txt"]);
    let ready = chats.ready(&turn).await;
    assert_eq!(
        chats.side(&ready, "a.txt", FileSide::Old).await,
        b"one\nmine\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_001_a_turn_that_changed_nothing() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    chats.ends(&turn, &[]);
    let kept = chats.kept("chat").await;
    assert_eq!(kept[0].kept.as_ref().unwrap().counts, TurnCounts::default());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_001_a_resumed_turn_is_one_turn() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"first try\n");
    let after_a_stop = chats_in(chats.dir);
    after_a_stop.starts(&turn, true).await;
    write(after_a_stop.path(), "b.txt", b"second try\n");
    after_a_stop.ends(&turn, &[]);
    assert_eq!(after_a_stop.kept("chat").await.len(), 1);
    assert_eq!(after_a_stop.files(&turn).await, ["a.txt", "b.txt"]);
    after_a_stop.starts(&turn, false).await;
    write(after_a_stop.path(), "c.txt", b"third try\n");
    after_a_stop.ends(&turn, &["c.txt"]);
    assert_eq!(after_a_stop.kept("chat").await.len(), 1);
    assert_eq!(after_a_stop.files(&turn).await, ["a.txt", "b.txt", "c.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_001_ignored_files_stay_out() {
    let chats = repository();
    write(chats.path(), "kept.log", b"1\n");
    git(chats.path(), &["add", "-f", "kept.log"]);
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "other.log", b"1\n");
    write(chats.path(), "kept.log", b"2\n");
    chats.ends(&turn, &[]);
    assert_eq!(chats.files(&turn).await, ["kept.log"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_002_a_start_without_an_end() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    assert_eq!(chats.kept("chat").await, []);
    let after_a_stop = chats_in(chats.dir);
    let kept = after_a_stop.kept("chat").await;
    assert_eq!((kept.len(), kept[0].kept.as_ref()), (1, None));
    assert_eq!(after_a_stop.read(&turn).await, ChangesRead::TurnNotKept);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_002_an_end_does_not_make_up_for_a_start() {
    let chats = repository();
    let turn = name("chat", "one");
    let opened = chats.reader.open(chats.path()).await.unwrap();
    let Opened::Repository(repository) = opened else {
        panic!("{opened:?}");
    };
    let noted = chats
        .reader
        .mark(
            &repository,
            &turn,
            TurnStart {
                execution: "run".into(),
                started: 7,
            },
        )
        .await;
    noted.unwrap();
    chats.starts(&turn, true).await;
    chats.ends(&turn, &[]);
    let kept = chats.kept("chat").await;
    assert_eq!((kept[0].started, kept[0].kept.as_ref()), (7, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_002_no_repository_no_turns() {
    let chats = chats_in(TempDir::new().unwrap());
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"1\n");
    chats.ends(&turn, &[]);
    assert_eq!(chats.kept("chat").await, []);
    assert_eq!(chats.read(&turn).await, ChangesRead::NotRepository);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_nothing_else_moves() {
    let chats = repository();
    write(chats.path(), "a.txt", b"staged\n");
    git(chats.path(), &["add", "a.txt"]);
    write(chats.path(), "a.txt", b"open\n");
    let seen = || {
        [
            git(chats.path(), &["status", "--porcelain=v2", "--branch"]),
            git(
                chats.path(),
                &[
                    "log",
                    "--all",
                    "--oneline",
                    "--exclude=refs/nessa/*",
                    "HEAD",
                ],
            ),
            git(chats.path(), &["stash", "list"]),
            git(chats.path(), &["diff", "--cached"]),
            git(chats.path(), &["for-each-ref", "refs/heads", "refs/tags"]),
        ]
    };
    let before = seen();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    chats.ends(&turn, &[]);
    assert_eq!(chats.kept("chat").await.len(), 1);
    assert_eq!(seen()[0], before[0]);
    assert_eq!(seen()[2..], before[2..]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_bytes_stay_as_they_are() {
    let chats = repository();
    git(chats.path(), &["config", "core.autocrlf", "true"]);
    git(
        chats.path(),
        &["config", "filter.shout.clean", "touch ran; tr a-z A-Z"],
    );
    write(chats.path(), ".gitattributes", b"*.txt filter=shout text\n");
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"one\r\nquiet\n");
    chats.ends(&turn, &[]);
    let ready = chats.ready(&turn).await;
    assert_eq!(chats.files(&turn).await, ["a.txt"]);
    assert_eq!(
        chats.side(&ready, "a.txt", FileSide::New).await,
        b"one\r\nquiet\n"
    );
    assert!(!chats.path().join("ran").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_a_large_file_is_left_out() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    let large = File::create(chats.path().join("large.bin")).unwrap();
    large.set_len(MAX_KEPT_FILE_BYTES + 1).unwrap();
    write(chats.path(), "a.txt", b"1\n");
    chats.ends(&turn, &[]);
    let kept = chats.kept("chat").await;
    assert!(!kept[0].kept.as_ref().unwrap().is_whole);
    assert_eq!(chats.files(&turn).await, ["a.txt"]);
    assert!(chats.ready(&turn).await.listing.truncated());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_unreported_files_are_apart() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, false).await;
    write(chats.path(), "a.txt", b"the agent's\n");
    write(chats.path(), "b.txt", b"somebody's\n");
    std::fs::create_dir(chats.path().join("d")).unwrap();
    write(chats.path(), "d/new.txt", b"the agent's\n");
    chats.ends(&turn, &["a.txt", "d/new.txt", "never-changed.txt"]);
    let kept = chats.kept("chat").await;
    let counts = kept[0].kept.as_ref().unwrap().counts;
    assert_eq!((counts.files, counts.others), (2, 1));
    assert_eq!(chats.files(&turn).await, ["a.txt", "d/new.txt"]);
    let others = chats.ready(&turn).await.turn.clone().unwrap().others;
    let path = RepoPath::parse("b.txt").unwrap();
    assert_eq!(others, [OtherChange { path, chat: None }]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_a_deleted_folder_that_became_a_file_is_the_turns() {
    let chats = repository();
    write(chats.path(), "d/old.txt", b"old\n");
    let turn = name("chat", "one");
    chats.starts(&turn, false).await;
    std::fs::remove_dir_all(chats.path().join("d")).unwrap();
    write(chats.path(), "d", b"a file now\n");
    chats.ends(&turn, &["d", "d/old.txt"]);
    assert_eq!(chats.files(&turn).await, ["d", "d/old.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_two_turns_at_once_in_one_copy() {
    let chats = repository();
    let (one, two) = (name("chat", "one"), name("other", "two"));
    chats.starts(&one, true).await;
    chats.starts(&two, true).await;
    write(chats.path(), "a.txt", b"one's\n");
    write(chats.path(), "b.txt", b"two's\n");
    chats.ends(&one, &["a.txt"]);
    assert_eq!(chats.files(&one).await, ["a.txt"]);
    chats.ends(&two, &["b.txt"]);
    assert_eq!(chats.files(&two).await, ["b.txt"]);
    let others = chats.ready(&one).await.turn.clone().unwrap().others;
    assert_eq!(others[0].chat.as_deref(), Some("other"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_005_a_turn_reads_the_same_later() {
    let chats = repository();
    let (one, two) = (name("chat", "one"), name("chat", "two"));
    chats.starts(&one, true).await;
    write(chats.path(), "a.txt", b"first\n");
    chats.ends(&one, &[]);
    chats.starts(&two, true).await;
    write(chats.path(), "a.txt", b"second\n");
    chats.ends(&two, &[]);
    let kept = chats.kept("chat").await;
    let turns: Vec<&str> = kept.iter().map(|kept| kept.name.turn()).collect();
    assert_eq!(turns, ["one", "two"]);
    git(chats.path(), &["add", "-A"]);
    git(chats.path(), &["commit", "-qm", "second"]);
    std::fs::remove_file(chats.path().join("a.txt")).unwrap();
    git(chats.path(), &["gc", "-q", "--prune=now"]);
    let ready = chats.ready(&one).await;
    assert_eq!(
        chats.side(&ready, "a.txt", FileSide::Old).await,
        b"one\ntwo\n"
    );
    assert_eq!(chats.side(&ready, "a.txt", FileSide::New).await, b"first\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_006_deleting_removes_them() {
    let chats = repository();
    for chat in ["chat", "chat-2"] {
        let turn = name(chat, "one");
        chats.starts(&turn, true).await;
        chats.ends(&turn, &[]);
    }
    assert_eq!(chats.kept("chat").await.len(), 1);
    chats.turns.forget(chats.path(), "chat").await.unwrap();
    assert_eq!(chats.kept("chat").await, []);
    assert_eq!(chats.kept("chat-2").await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_changed_twice_in_one_instant_is_seen() {
    let chats = repository();
    let opened = chats.reader.open(chats.path()).await.unwrap();
    let Opened::Repository(repository) = opened else {
        panic!("{opened:?}");
    };
    let mut trees = BTreeSet::new();
    for round in 0..20 {
        write(chats.path(), "a.txt", format!("{round:02}\n").as_bytes());
        let look = chats.reader.look(&repository, 0).await.unwrap();
        trees.insert(look.tree.to_string());
    }
    assert_eq!(trees.len(), 20);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_a_file_that_was_there_before_is_never_told_as_new() {
    let chats = repository();
    write(chats.path(), ".env", b"SECRET=1\n");
    write(chats.path(), "out/deep/made.js", b"1\n");
    write(chats.path(), ".gitignore", b"*.log\n.env\nout/\n");
    let large = File::create(chats.path().join("large.bin")).unwrap();
    large.set_len(MAX_KEPT_FILE_BYTES + 1).unwrap();
    let turn = name("chat", "one");
    chats.starts(&turn, false).await;
    write(chats.path(), ".gitignore", b"*.log\n");
    write(chats.path(), "new.txt", b"1\n");
    large.set_len(10).unwrap();
    chats.ends(&turn, &[".gitignore", "new.txt"]);
    let kept = chats.kept("chat").await;
    let kept = kept[0].kept.as_ref().unwrap();
    assert_eq!((kept.counts.others, kept.is_whole), (0, false));
    assert_eq!(chats.files(&turn).await, [".gitignore", "new.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_001_keeping_goes_on_after_git_removed_what_nothing_holds() {
    let chats = repository();
    write(chats.path(), "open.txt", b"not committed\n");
    let one = name("chat", "one");
    chats.starts(&one, true).await;
    chats.ends(&one, &[]);
    assert_eq!(chats.kept("chat").await.len(), 1);
    chats.turns.forget(chats.path(), "chat").await.unwrap();
    git(chats.path(), &["gc", "-q", "--prune=now"]);
    let two = name("other", "two");
    chats.starts(&two, true).await;
    write(chats.path(), "a.txt", b"two's\n");
    chats.ends(&two, &[]);
    assert_eq!(chats.files(&two).await, ["a.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_002_a_resumed_turn_that_did_not_end_is_not_kept() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"first try\n");
    chats.ends(&turn, &[]);
    assert!(chats.kept("chat").await[0].kept.is_some());
    chats.starts(&turn, true).await;
    write(chats.path(), "b.txt", b"second try\n");
    let after_a_stop = chats_in(chats.dir);
    assert_eq!(after_a_stop.read(&turn).await, ChangesRead::TurnNotKept);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_a_turn_resumed_after_a_stop_remembers_who_was_beside_it() {
    let chats = repository();
    let (one, two) = (name("chat", "one"), name("other", "two"));
    chats.starts(&one, true).await;
    chats.starts(&two, true).await;
    write(chats.path(), "a.txt", b"one's\n");
    write(chats.path(), "b.txt", b"two's\n");
    let after_a_stop = chats_in(chats.dir);
    after_a_stop.starts(&one, true).await;
    after_a_stop.ends(&one, &["a.txt"]);
    assert_eq!(after_a_stop.files(&one).await, ["a.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_004_a_rename_by_others_counts_the_same_everywhere() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, false).await;
    std::fs::rename(chats.path().join("a.txt"), chats.path().join("c.txt")).unwrap();
    chats.ends(&turn, &[]);
    let counted = chats.kept("chat").await[0]
        .kept
        .as_ref()
        .unwrap()
        .counts
        .others;
    let listed = chats.ready(&turn).await.turn.clone().unwrap().others.len();
    assert_eq!((counted, listed), (2, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_a_large_file_nobody_touched_hides_nothing() {
    let chats = repository();
    let large = File::create(chats.path().join("large.bin")).unwrap();
    large.set_len(MAX_KEPT_FILE_BYTES + 1).unwrap();
    for (turn, grows, is_whole) in [("one", false, true), ("two", true, false)] {
        let turn = name("chat", turn);
        chats.starts(&turn, true).await;
        if grows {
            large.set_len(MAX_KEPT_FILE_BYTES + 2).unwrap();
        }
        chats.ends(&turn, &[]);
        let kept = chats.kept("chat").await.pop().unwrap().kept.unwrap();
        assert_eq!((kept.counts.files, kept.is_whole), (0, is_whole));
    }
}
