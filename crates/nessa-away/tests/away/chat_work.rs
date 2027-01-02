use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, CopyRecords, HeldWork, NotDone, OwnCopies, Press, StartsFrom, ThreadStands,
        WorkDone, WorkStands,
    },
    domain::{AwayError, StepKind, StepState, WorkStep},
    infrastructure::{FileCopyRecords, GitWorktrees},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub(crate) const ONE: &str = "99999999-2222-4333-8444-555555555555";
pub(crate) const TWO: &str = "88888888-2222-4333-8444-555555555555";

pub(crate) struct Project {
    pub(crate) world: World,
    root: PathBuf,
    pub(crate) notes: Arc<Notes>,
    pub(crate) own: OwnCopies,
    stands: Arc<Standing>,
}

impl Project {
    pub(crate) fn new() -> Self {
        Self::with(GitWorktrees::default())
    }

    pub(crate) fn with(trees: GitWorktrees) -> Self {
        let world = World::new();
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let notes = Arc::new(Notes::default());
        let own = OwnCopies::new(
            root.join("folders"),
            Arc::new(trees),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            notes.clone(),
            sharing_in(&root),
        );
        let stands = Arc::new(Standing(Mutex::new(ThreadStands::Open)));
        own.bind_chats(stands.clone());
        let project = Self {
            world,
            root,
            notes,
            own,
            stands,
        };
        project.commits("lines.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
        git(&project.world.project, &["branch", "later"]);
        project
    }

    pub(crate) fn records(&self) -> FileCopyRecords {
        FileCopyRecords::new(self.root.join("records"))
    }

    pub(crate) fn at(&self, path: &str) -> PathBuf {
        self.world.project.join(path)
    }

    pub(crate) fn reads(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.at(path)).ok()
    }

    pub(crate) fn git(&self, args: &[&str]) -> String {
        git(&self.world.project, args).trim().to_owned()
    }

    pub(crate) fn commits(&self, path: &str, text: &str) -> String {
        std::fs::write(self.at(path), text).unwrap();
        self.git(&["add", path]);
        self.git(&["commit", "-qm", "Somebody's own"]);
        self.git(&["rev-parse", "HEAD"])
    }

    pub(crate) fn tip(&self, branch: &str) -> String {
        self.git(&["rev-parse", &format!("refs/heads/{branch}")])
    }

    pub(crate) async fn chat(&self, chat: &str, from: &str) -> PathBuf {
        let ask = AskForStart {
            chat: chat.into(),
            folder: Some(self.world.project.clone()),
            base: Some(StartsFrom::Branch {
                branch: from.into(),
                own_copy: true,
            }),
            about: None,
            who: "owner".into(),
        };
        self.own.start(ask).await.unwrap();
        self.own.folder(chat).unwrap().unwrap()
    }

    pub(crate) async fn stands(&self, chat: &str) -> (bool, bool) {
        let stands = self.own.work(chat).await.unwrap().unwrap();
        (stands.can_add, stands.can_undo)
    }

    pub(crate) async fn adds(&self, chat: &str) {
        assert_eq!(
            self.own.add_work(chat, &press("owner")).await,
            Ok(WorkDone::Done),
            "{chat}"
        );
    }

    pub(crate) async fn undoes(&self, chat: &str) {
        assert_eq!(self.own.undo_work(chat, "owner").await, Ok(WorkDone::Done));
    }

    pub(crate) fn noted(&self) -> Vec<(String, bool)> {
        let notes = self.notes.0.lock().unwrap();
        notes
            .iter()
            .filter(|event| event.action.starts_with("work_"))
            .map(|event| (event.action.to_string(), event.failure.is_some()))
            .collect()
    }
}

pub(crate) fn write(folder: &Path, path: &str, text: &str) {
    std::fs::write(folder.join(path), text).unwrap();
}

pub(crate) fn press(who: &str) -> Press {
    Press {
        who: who.to_owned(),
        asked_in: ONE.to_owned(),
        over: None,
    }
}

pub(crate) fn files(named: &[&str]) -> Vec<String> {
    named.iter().map(|name| (*name).to_owned()).collect()
}

#[tokio::test]
async fn spec_chatwork_001_adds_to_the_folder() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    let stands = project.own.work(ONE).await.unwrap().unwrap();
    let nothing = WorkStands {
        into: "main".into(),
        can_add: false,
        can_undo: false,
        still_open: None,
    };
    assert_eq!(stands, nothing);
    assert_eq!(
        project.own.add_work(ONE, &press("owner")).await,
        Ok(WorkDone::NothingNew)
    );
    write(&copy, "made.txt", "made\n");
    git(&copy, &["add", "."]);
    git(&copy, &["commit", "-qm", "The agent's own"]);
    let work = git(&copy, &["rev-parse", "HEAD"]).trim().to_owned();
    let theirs = project.commits("other.txt", "other\n");
    assert_eq!(project.stands(ONE).await, (true, false));
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.reads("other.txt").as_deref(), Some("other\n"));
    assert_eq!(project.git(&["status", "--porcelain"]), "");
    let parents = project.git(&["log", "-1", "--format=%P", "main"]);
    assert_eq!(parents, format!("{theirs} {work}"));
    assert_eq!(project.stands(ONE).await, (false, true));
    assert_eq!(
        project.own.add_work(ONE, &press("owner")).await,
        Ok(WorkDone::NothingNew)
    );
}

#[tokio::test]
async fn spec_chatwork_001_adds_to_a_branch_no_folder_has() {
    let project = Project::new();
    let copy = project.chat(ONE, "later").await;
    write(&copy, "made.txt", "made\n");
    let main = project.tip("main");
    project.adds(ONE).await;
    assert_eq!(project.git(&["show", "later:made.txt"]), "made");
    assert_eq!(project.tip("main"), main);
    assert_eq!(project.reads("made.txt"), None);
    project.undoes(ONE).await;
    assert_eq!(project.git(&["ls-tree", "later", "made.txt"]), "");
}

#[tokio::test]
async fn spec_chatwork_001_open_changes_are_saved() {
    let project = Project::new();
    project.commits(".gitignore", "*.log\n");
    for name in ["user.name", "user.email"] {
        project.git(&["config", name, ""]);
        project.git(&["config", "--unset", name]);
    }
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    write(&copy, "noise.log", "noise\n");
    write(&copy, "lines.txt", "changed\n");
    std::fs::remove_file(copy.join("app/a.txt")).unwrap();
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.reads("lines.txt").as_deref(), Some("changed\n"));
    assert_eq!(project.reads("app/a.txt"), None);
    assert_eq!(project.reads("noise.log"), None);
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");
    assert!(copy.join("noise.log").exists());
}

#[tokio::test]
async fn spec_chatwork_002_an_open_edit_in_the_way() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "lines.txt", "the chat's\n");
    write(&project.world.project, "lines.txt", "mine\n");
    let before = project.tip("main");
    for is_staged in [false, true] {
        if is_staged {
            project.git(&["add", "lines.txt"]);
        }
        let refused = project.own.add_work(ONE, &press("owner")).await;
        assert_eq!(refused, Err(NotDone::InTheWay(files(&["lines.txt"]))));
        assert_eq!(project.reads("lines.txt").as_deref(), Some("mine\n"));
        assert_eq!(project.tip("main"), before);
        assert_eq!(project.stands(ONE).await, (true, false));
        assert_eq!(project.records().read(ONE).unwrap().unwrap().steps, []);
    }
    project.git(&["checkout", "-q", "HEAD", "--", "lines.txt"]);
    project.git(&["config", "merge.autoStash", "true"]);
    project.adds(ONE).await;
    write(&project.world.project, "lines.txt", "mine\n");
    let refused = project.own.undo_work(ONE, "owner").await;
    assert_eq!(refused, Err(NotDone::InTheWay(files(&["lines.txt"]))));
    assert_eq!(project.reads("lines.txt").as_deref(), Some("mine\n"));
    assert_eq!(project.stands(ONE).await, (false, true));
}

#[tokio::test]
async fn spec_chatwork_002_an_untracked_file_in_the_way() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "the chat's\n");
    write(&copy, "kept.log", "the chat's\n");
    write(&copy, "with space é.txt", "the chat's\n");
    let before = project.tip("main");
    for (path, exclude) in [
        ("made.txt", ""),
        ("with space é.txt", ""),
        ("kept.log", "kept.log\n"),
    ] {
        write(&project.world.project, path, "mine\n");
        git(&copy, &["add", "--all"]);
        std::fs::create_dir_all(project.at(".git/info")).unwrap();
        std::fs::write(project.at(".git/info/exclude"), exclude).unwrap();
        let refused = project.own.add_work(ONE, &press("owner")).await;
        assert_eq!(refused, Err(NotDone::InTheWay(files(&[path]))));
        assert_eq!(project.reads(path).as_deref(), Some("mine\n"));
        assert_eq!(project.tip("main"), before);
        std::fs::remove_file(project.at(path)).unwrap();
    }
    project.adds(ONE).await;
}

#[tokio::test]
async fn spec_chatwork_002_an_open_edit_elsewhere_stays() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    write(&project.world.project, "lines.txt", "mine\n");
    write(&project.world.project, "own.txt", "mine\n");
    let open = project.git(&["status", "--porcelain"]);
    project.adds(ONE).await;
    assert_eq!(project.git(&["status", "--porcelain"]), open);
    assert_eq!(project.reads("lines.txt").as_deref(), Some("mine\n"));
    project.undoes(ONE).await;
    assert_eq!(project.git(&["status", "--porcelain"]), open);
    assert_eq!(project.reads("made.txt"), None);
}

#[tokio::test]
async fn spec_chatwork_003_a_conflict_changes_nothing() {
    let project = Project::new();
    project.git(&["config", "merge.default", "union"]);
    let copy = project.chat(ONE, "main").await;
    write(&copy, "lines.txt", "the chat's\n");
    write(&copy, "app/a.txt", "the chat's\n");
    project.commits("app/a.txt", "somebody's\n");
    let before = project.commits("lines.txt", "somebody's\n");
    let asked = project.own.add_work(ONE, &press("owner")).await;
    let Ok(WorkDone::Combines(asks)) = asked else {
        panic!("{asked:?}");
    };
    assert_eq!(asks.marked, files(&["app/a.txt", "lines.txt"]));
    assert_eq!(project.tip("main"), before);
    assert_eq!(project.git(&["status", "--porcelain"]), "");
    assert_eq!(git(&copy, &["status", "--porcelain"]), "");
    let kept = git(&copy, &["show", "HEAD^1:lines.txt"]);
    assert_eq!(kept.trim(), "the chat's");
}

#[tokio::test]
async fn spec_chatwork_004_undo_keeps_later_commits() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    assert_eq!(
        project.own.undo_work(ONE, "owner").await,
        Err(NotDone::NothingToUndo)
    );
    write(&copy, "made.txt", "made\n");
    write(&copy, "lines.txt", "one\n2\n3\n4\n5\n6\n7\n8\n9\n");
    project.adds(ONE).await;
    project.commits("lines.txt", "one\n2\n3\n4\n5\n6\n7\n8\nnine\n");
    project.undoes(ONE).await;
    assert_eq!(project.reads("made.txt"), None);
    let left = "1\n2\n3\n4\n5\n6\n7\n8\nnine\n";
    assert_eq!(project.reads("lines.txt").as_deref(), Some(left));
    assert_eq!(project.stands(ONE).await, (true, false));
    assert_eq!(
        project.own.undo_work(ONE, "owner").await,
        Err(NotDone::NothingToUndo)
    );
}

#[tokio::test]
async fn spec_chatwork_004_undo_that_can_not_be_done() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "lines.txt", "the chat's\n");
    project.adds(ONE).await;
    let before = project.commits("lines.txt", "the chat's, and more\n");
    let refused = project.own.undo_work(ONE, "owner").await;
    assert_eq!(refused, Err(NotDone::Conflict(files(&["lines.txt"]))));
    assert_eq!(project.tip("main"), before);
    assert_eq!(project.stands(ONE).await, (false, true));
}

#[tokio::test]
async fn spec_chatwork_004_add_again_after_an_undo() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    for round in ["first", "second"] {
        project.undoes(ONE).await;
        assert_eq!(project.reads("made.txt"), None);
        project.commits("other.txt", round);
        write(&copy, "new.txt", round);
        project.adds(ONE).await;
        assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
        assert_eq!(project.reads("new.txt").as_deref(), Some(round));
        assert_eq!(project.reads("other.txt").as_deref(), Some(round));
    }
    project.undoes(ONE).await;
    project.adds(ONE).await;
    assert_eq!(project.reads("new.txt").as_deref(), Some("second"));
}

#[tokio::test]
async fn spec_chatwork_005_two_chats_add_at_once() {
    let project = Project::new();
    let one = project.chat(ONE, "main").await;
    let two = project.chat(TWO, "main").await;
    write(&one, "one.txt", "one\n");
    write(&two, "two.txt", "two\n");
    let by = press("owner");
    let (first, second) = tokio::join!(
        project.own.add_work(ONE, &by),
        project.own.add_work(TWO, &by)
    );
    assert_eq!((first, second), (Ok(WorkDone::Done), Ok(WorkDone::Done)));
    assert_eq!(project.reads("one.txt").as_deref(), Some("one\n"));
    assert_eq!(project.reads("two.txt").as_deref(), Some("two\n"));
    project.undoes(ONE).await;
    assert_eq!(project.reads("one.txt"), None);
    assert_eq!(project.reads("two.txt").as_deref(), Some("two\n"));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatwork_005_somebody_commits_meanwhile() {
    let git = "git -c user.name=Other -c user.email=other@example.com";
    let commit = format!("{git} commit -q --allow-empty -m Meanwhile");
    for (from, does, is_done) in [
        (
            "main",
            format!("[ -e \"$0.once\" ] || {{ touch \"$0.once\"; {commit}; }}"),
            true,
        ),
        ("main", commit.clone(), false),
        (
            "later",
            format!("git update-ref refs/heads/later $({git} commit-tree -p later -m Meanwhile 'later^{{tree}}')"),
            false,
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::with(git_that(dir.path(), "merge-tree", &does));
        let copy = project.chat(ONE, from).await;
        write(&copy, "made.txt", "made\n");
        let done = project.own.add_work(ONE, &press("owner")).await;
        let log = project.git(&["log", "--format=%s", from]);
        let made = project.git(&["ls-tree", "--name-only", from, "made.txt"]);
        assert!(log.contains("Meanwhile"));
        if is_done {
            assert_eq!(done, Ok(WorkDone::Done));
            assert_eq!(
                (made.as_str(), project.git(&["status", "-s"])),
                ("made.txt", String::new())
            );
        } else {
            assert_eq!(done, Err(NotDone::TargetMoves));
            assert_eq!(made, "");
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatwork_006_stopped_before_it_landed() {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::with(git_that(dir.path(), "merge", "exit 9"));
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let stopped = project.own.add_work(ONE, &press("owner")).await;
    assert!(
        matches!(stopped, Err(NotDone::Failed(AwayError::Git(_)))),
        "{stopped:?}"
    );
    let steps = project.records().read(ONE).unwrap().unwrap().steps;
    assert_eq!(steps.len(), 1);
    assert_eq!(project.stands(ONE).await, (true, false));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatwork_006_stopped_after_it_landed() {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::with(git_that(dir.path(), "merge", "git \"$@\"; exit 9"));
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.stands(ONE).await, (false, true));
}

#[tokio::test]
async fn spec_chatwork_006_the_target_was_reset() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let before = project.tip("main");
    project.adds(ONE).await;
    project.git(&["reset", "-q", "--hard", &before]);
    assert_eq!(project.stands(ONE).await, (true, false));
    project.adds(ONE).await;
    assert_eq!(project.stands(ONE).await, (false, true));
}

#[tokio::test]
async fn spec_chatwork_006_steps_that_never_landed_push_nothing_out() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let before = project.tip("main");
    project.adds(ONE).await;
    let records = project.records();
    let mut kept = records.read(ONE).unwrap().unwrap();
    assert_eq!(kept.steps.len(), 1);
    for _ in 0..30 {
        kept.writes_down(WorkStep {
            kind: StepKind::Add,
            before: before.clone(),
            after: "0123456789012345678901234567890123456789".into(),
            who: "owner".into(),
            by_itself: false,
            state: StepState::Written,
        });
    }
    assert_eq!(kept.steps.len(), 20);
    records.save(&kept).unwrap();
    assert_eq!(project.stands(ONE).await, (false, true));
    project.undoes(ONE).await;
    assert_eq!(project.reads("made.txt"), None);
}

#[tokio::test]
async fn spec_chatwork_006_a_locked_branch_can_be_tried_again() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let lock = project.at(".git/refs/heads/main.lock");
    std::fs::write(&lock, "").unwrap();
    let before = project.tip("main");
    let failed = project.own.add_work(ONE, &press("owner")).await;
    assert!(matches!(failed, Err(NotDone::Failed(AwayError::Git(_)))));
    assert_eq!(project.tip("main"), before);
    std::fs::remove_file(&lock).unwrap();
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.git(&["status", "--porcelain"]), "");
}

#[tokio::test]
async fn spec_chatwork_001_merge_settings_do_not_change_it() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    for (name, value) in [
        ("branch.main.mergeoptions", "-s ours --no-ff"),
        ("merge.ff", "false"),
        ("pull.twohead", "ours"),
        ("merge.default", "union"),
        ("diff.external", "true"),
        ("commit.gpgSign", "true"),
    ] {
        project.git(&["config", name, value]);
    }
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.git(&["status", "--porcelain"]), "");
    let own = project.git(&["log", "-1", "--format=%s", &format!("nessa/chat-{ONE}")]);
    assert_eq!(own, "Save the work of a Nessa chat");
}

#[tokio::test]
async fn spec_chatwork_007_no_copy_of_its_own() {
    let project = Project::new();
    assert_eq!(project.own.work(ONE).await, Ok(None));
    for done in [
        project.own.add_work(ONE, &press("owner")).await,
        project.own.undo_work(ONE, "owner").await,
    ] {
        assert_eq!(done, Err(NotDone::NoCopy));
    }
    assert_eq!(project.noted(), []);
}

#[tokio::test]
async fn spec_chatwork_007_a_copy_that_is_not_whole() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    let before = project.tip("main");
    write(&copy, "made.txt", "made\n");
    git(&copy, &["init", "-q", "inside"]);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::OtherRepository)));
    std::fs::remove_dir_all(copy.join("inside")).unwrap();
    git(&copy, &["init", "-q", "deep/inside"]);
    write(&copy, "deep/inside/a.txt", "theirs\n");
    git(&copy.join("deep/inside"), &["add", "."]);
    let commit = [
        "-c",
        "user.name=n",
        "-c",
        "user.email=e",
        "commit",
        "-qm",
        "Theirs",
    ];
    git(&copy.join("deep/inside"), &commit);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::OtherRepository)));
    std::fs::remove_dir_all(copy.join("deep")).unwrap();
    git(&copy, &["init", "-q", "--bare", "deep/bare.git"]);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::OtherRepository)));
    std::fs::remove_dir_all(copy.join("deep")).unwrap();
    git(&copy, &["bisect", "start"]);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::GitAtWork)));
    git(&copy, &["bisect", "reset"]);
    git(&copy, &["update-index", "--skip-worktree", "lines.txt"]);
    write(&copy, "lines.txt", "hidden\n");
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::NoCommit)));
    assert_eq!(project.tip("main"), before);
    assert_eq!(git(&copy, &["status", "--porcelain"]), "?? made.txt");
}

#[tokio::test]
async fn spec_chatwork_007_a_repository_git_ignores_stays_behind() {
    let project = Project::new();
    project.commits(".gitignore", "build/\n");
    let copy = project.chat(ONE, "main").await;
    git(&copy, &["init", "-q", "build/checkout"]);
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert!(!project.at("build").exists());
    assert!(copy.join("build/checkout/.git").exists());
}

#[tokio::test]
async fn spec_chatwork_007_a_conflict_in_the_copy() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "lines.txt", "put away\n");
    git(&copy, &["stash"]);
    write(&copy, "lines.txt", "the chat's\n");
    git(&copy, &["commit", "-qam", "The agent's own"]);
    let pop = std::process::Command::new("git")
        .args(["stash", "pop"])
        .current_dir(&copy)
        .output();
    assert!(pop.is_ok_and(|ran| !ran.status.success()));
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::GitAtWork)));
    write(&copy, "lines.txt", "both\n");
    git(&copy, &["add", "lines.txt"]);
    project.adds(ONE).await;
    assert_eq!(project.reads("lines.txt").as_deref(), Some("both\n"));
}

#[tokio::test]
async fn spec_chatwork_007_undo_is_refused_too() {
    let project = Project::new();
    let copy = project.chat(ONE, "later").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    let before = project.tip("later");
    let other = project.root.join("other");
    project.git(&["worktree", "add", "-q", other.to_str().unwrap(), "later"]);
    let done = project.own.undo_work(ONE, "owner").await;
    assert_eq!(done, Err(NotDone::TargetElsewhere));
    project.git(&["worktree", "remove", other.to_str().unwrap()]);
    project.git(&["bisect", "start"]);
    let done = project.own.undo_work(ONE, "owner").await;
    assert_eq!(done, Err(NotDone::TargetAtWork));
    project.git(&["bisect", "reset"]);
    assert_eq!(project.tip("later"), before);
    project.undoes(ONE).await;
}

#[tokio::test]
async fn spec_chatwork_007_a_copy_on_another_branch() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let before = project.tip("main");
    for args in [
        &["checkout", "-q", "-b", "agents-own"][..],
        &["checkout", "-q", "--detach"],
        &["checkout", "-q", "--ignore-other-worktrees", "main"],
    ] {
        git(&copy, args);
        let done = project.own.add_work(ONE, &press("owner")).await;
        assert_eq!(done, Err(NotDone::OnOtherBranch));
        assert_eq!(project.tip("main"), before);
        assert_eq!(git(&copy, &["status", "--porcelain"]), "?? made.txt");
    }
    git(&copy, &["checkout", "-q", &format!("nessa/chat-{ONE}")]);
    project.adds(ONE).await;
}

#[tokio::test]
async fn spec_chatwork_007_the_copys_folder_is_gone() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    std::fs::remove_dir_all(&copy).unwrap();
    assert_eq!(project.stands(ONE).await, (false, true));
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::NotWhole(HeldWork::NotWhole)));
    project.undoes(ONE).await;
    assert_eq!(project.reads("made.txt"), None);
    assert_eq!(project.stands(ONE).await, (false, false));
}

#[tokio::test]
async fn spec_chatwork_007_the_target_is_gone() {
    let project = Project::new();
    let copy = project.chat(ONE, "later").await;
    write(&copy, "made.txt", "made\n");
    project.git(&["branch", "-D", "later"]);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::TargetGone));
    assert_eq!(project.stands(ONE).await, (false, false));
}

#[tokio::test]
async fn spec_chatwork_007_another_folder_has_the_target() {
    let project = Project::new();
    let copy = project.chat(ONE, "later").await;
    write(&copy, "made.txt", "made\n");
    let other = project.root.join("other");
    project.git(&["worktree", "add", "-q", other.to_str().unwrap(), "later"]);
    let before = project.tip("later");
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::TargetElsewhere));
    assert_eq!(project.tip("later"), before);
    assert!(!other.join("made.txt").exists());
    let both = ["checkout", "-q", "--ignore-other-worktrees", "later"];
    project.git(&both);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::TargetElsewhere));
    assert_eq!(project.tip("later"), before);
    assert_eq!(project.reads("made.txt"), None);
}

#[tokio::test]
async fn spec_chatwork_007_git_has_not_finished_in_the_projects_folder() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.git(&["checkout", "-q", "later"]);
    project.commits("lines.txt", "later's\n");
    project.git(&["checkout", "-q", "main"]);
    project.commits("lines.txt", "main's\n");
    let before = project.commits("lines.txt", "main's, again\n");
    let patch = project.root.join("patch");
    let theirs = project.git(&["format-patch", "-1", "--stdout", "later"]);
    std::fs::write(&patch, theirs + "\n").unwrap();
    let patch = patch.to_str().unwrap();
    for (starts, ends) in [
        (&["merge", "later"][..], "merge"),
        (&["rebase", "later"], "rebase"),
        (&["cherry-pick", "later"], "cherry-pick"),
        (&["revert", "HEAD~1"], "revert"),
        (&["am", "-q", patch], "am"),
    ] {
        let ran = std::process::Command::new("git")
            .args(["-c", "user.name=n", "-c", "user.email=e"])
            .args(starts)
            .current_dir(&project.world.project)
            .output();
        assert!(ran.is_ok_and(|ran| !ran.status.success()), "{ends}");
        let done = project.own.add_work(ONE, &press("owner")).await;
        assert_eq!(done, Err(NotDone::TargetAtWork), "{ends}");
        assert_eq!(project.tip("main"), before, "{ends}");
        project.git(&[ends, "--abort"]);
    }
    project.git(&["bisect", "start"]);
    let done = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(done, Err(NotDone::TargetAtWork));
    project.git(&["bisect", "reset"]);
    project.adds(ONE).await;
}

#[tokio::test]
async fn spec_chatwork_008_each_step_is_audited() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "lines.txt", "the chat's\n");
    let before = project.tip("main");
    project.adds(ONE).await;
    let after = project.tip("main");
    project.commits("lines.txt", "somebody's\n");
    let refused = project.own.undo_work(ONE, "other").await;
    assert!(refused.is_err());
    project.git(&["reset", "-q", "--hard", &after]);
    project.undoes(ONE).await;
    let said = |action: &str, failed| (action.to_owned(), failed);
    assert_eq!(
        project.noted(),
        [
            said("work_saved", false),
            said("work_added", false),
            said("work_undone", true),
            said("work_undone", false),
        ]
    );
    let notes = project.notes.0.lock().unwrap();
    let added = notes.iter().find(|event| event.action == "work_added");
    let added = added.unwrap();
    let at = |commit: &str| format!("branch=main; commit={commit}");
    assert_eq!((&added.before, &added.after), (&at(&before), &at(&after)));
    assert_eq!(added.initiator, "owner");
    let refused = notes.iter().find(|event| event.failure.is_some()).unwrap();
    assert_eq!(
        (&refused.before, &refused.after),
        (&refused.after, &refused.before)
    );
    assert_eq!(refused.initiator, "other");
    assert!(refused.failure.as_ref().unwrap().contains("lines.txt"));
}

#[tokio::test]
async fn spec_chatwork_008_a_step_that_was_not_audited_is_audited_later() {
    let said = |action: &str, failed| (action.to_owned(), failed);
    for (action, noted_before) in [("work_saved", 0), ("work_added", 1)] {
        let project = Project::new();
        let copy = project.chat(ONE, "main").await;
        write(&copy, "made.txt", "made\n");
        *project.notes.1.lock().unwrap() = Some(action);
        let own = format!("nessa/chat-{ONE}");
        let start = project.tip(&own);
        for _ in 0..2 {
            let done = project.own.add_work(ONE, &press("owner")).await;
            assert!(
                matches!(
                    done,
                    Err(NotDone::Unrecorded(_) | NotDone::Failed(AwayError::Unrecorded(_)))
                ),
                "{done:?}"
            );
            let noted = project.noted();
            let landed = noted.iter().filter(|(_, is_refused)| !is_refused);
            assert_eq!(landed.count(), noted_before);
        }
        assert_ne!(project.tip(&own), start);
        *project.notes.1.lock().unwrap() = None;
        project.own.look().await;
        assert_eq!(project.noted().last(), Some(&said(action, false)));
        let count = project.noted().len();
        project.own.look().await;
        assert_eq!(project.noted().len(), count);
        let notes = project.notes.0.lock().unwrap().clone();
        let saved = notes.iter().find(|event| event.action == "work_saved");
        let saved = saved.unwrap();
        let at = |commit: &str| format!("branch={own}; commit={commit}");
        assert_eq!(saved.before, at(&start));
        assert_eq!(saved.after, at(&project.tip(&own)));
        assert_eq!(saved.initiator, "owner");
    }
}

#[tokio::test]
async fn spec_chatwork_008_a_refusal_that_can_not_be_audited_changes_nothing() {
    let project = Project::new();
    project.chat(ONE, "main").await;
    let before = project.tip("main");
    *project.notes.1.lock().unwrap() = Some("work_undone");
    let done = project.own.undo_work(ONE, "owner").await;
    assert!(matches!(
        done,
        Err(NotDone::Failed(AwayError::Unrecorded(_)))
    ));
    assert_eq!(project.tip("main"), before);
}

#[tokio::test]
async fn spec_chatwork_008_a_step_is_audited_after_its_commit_is_gone() {
    for (action, is_deleted) in [
        ("work_saved", false),
        ("work_added", false),
        ("work_added", true),
        ("work_undone", false),
    ] {
        let project = Project::new();
        let copy = project.chat(ONE, "main").await;
        write(&copy, "made.txt", "made\n");
        let before = project.tip("main");
        if action == "work_undone" {
            project.adds(ONE).await;
        }
        *project.notes.1.lock().unwrap() = Some(action);
        let done = match action {
            "work_undone" => project.own.undo_work(ONE, "owner").await,
            _ => project.own.add_work(ONE, &press("owner")).await,
        };
        assert!(matches!(done, Err(NotDone::Unrecorded(_))), "{done:?}");
        project.git(&["reset", "-q", "--hard", &before]);
        git(&copy, &["reset", "-q", "--hard", &before]);
        if is_deleted {
            *project.stands.0.lock().unwrap() = ThreadStands::Deleted;
        }
        project.own.look().await;
        assert!(project.records().read(ONE).unwrap().is_some());
        *project.notes.1.lock().unwrap() = None;
        project.own.look().await;
        assert!(project.noted().contains(&(action.to_owned(), false)));
        assert_eq!(project.records().read(ONE).unwrap().is_none(), is_deleted);
    }
}

#[tokio::test]
async fn spec_chatwork_008_a_copy_stays_until_its_steps_are_known() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    let records = project.records();
    let mut stopped = records.read(ONE).unwrap().unwrap();
    let after = project.tip("main");
    stopped.marks(&after, StepState::Written);
    records.save(&stopped).unwrap();
    project.notes.0.lock().unwrap().clear();
    let commit = project.at(&format!(".git/objects/{}/{}", &after[..2], &after[2..]));
    let whole = std::fs::read(&commit).unwrap();
    std::fs::remove_file(&commit).unwrap();
    std::fs::write(&commit, "").unwrap();
    *project.stands.0.lock().unwrap() = ThreadStands::Deleted;
    project.own.look().await;
    assert!(records.read(ONE).unwrap().is_some());
    assert!(copy.exists());
    std::fs::write(&commit, whole).unwrap();
    project.own.look().await;
    assert_eq!(project.noted(), [("work_added".to_owned(), false)]);
    assert!(records.read(ONE).unwrap().is_none());
}

impl Project {
    async fn changed(&self, chat: &str) -> Vec<String> {
        let start = self.own.start_of_work(chat).await.unwrap().unwrap();
        assert_eq!(start.branch, "main");
        let copy = self.own.folder(chat).unwrap().unwrap();
        let mut named = git(&copy, &["diff", "--name-only", &start.base]);
        named.push('\n');
        named += &git(&copy, &["ls-files", "--others", "--exclude-standard"]);
        let mut named: Vec<String> = named
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        named.sort();
        named
    }
}

#[tokio::test]
async fn spec_chatwork_010_counts_from_the_target() {
    let project = Project::new();
    git(
        &project.world.project,
        &["update-ref", "refs/remotes/origin/main", "main~1"],
    );
    let copy = project.chat(ONE, "main").await;
    assert_eq!(project.changed(ONE).await, files(&[]));
    write(&copy, "made.txt", "made\n");
    project.commits("others.txt", "others\n");
    assert_eq!(project.changed(ONE).await, files(&["made.txt"]));
    git(&copy, &["add", "."]);
    git(&copy, &["commit", "-qm", "made"]);
    write(&copy, "lines.txt", "changed\n");
    assert_eq!(
        project.changed(ONE).await,
        files(&["lines.txt", "made.txt"])
    );
}

#[tokio::test]
async fn spec_chatwork_010_counts_the_last_add() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "first.txt", "first\n");
    project.adds(ONE).await;
    assert_eq!(project.changed(ONE).await, files(&["first.txt"]));
    write(&copy, "second.txt", "second\n");
    assert_eq!(project.changed(ONE).await, files(&["second.txt"]));
    project.commits("others.txt", "others\n");
    project.adds(ONE).await;
    assert_eq!(project.changed(ONE).await, files(&["second.txt"]));
    project.commits("more.txt", "more\n");
    git(&copy, &["merge", "-q", "--ff-only", "main"]);
    assert_eq!(project.changed(ONE).await, files(&["second.txt"]));
}

#[tokio::test]
async fn spec_chatwork_010_counts_again_after_an_undo() {
    let project = Project::new();
    assert_eq!(project.own.start_of_work(ONE).await.unwrap(), None);
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    for _ in 0..2 {
        project.adds(ONE).await;
        assert_eq!(project.changed(ONE).await, files(&["made.txt"]));
        project.undoes(ONE).await;
        assert_eq!(project.changed(ONE).await, files(&["made.txt"]));
    }
    write(&copy, "later.txt", "later\n");
    assert_eq!(
        project.changed(ONE).await,
        files(&["later.txt", "made.txt"])
    );
    project.adds(ONE).await;
    assert_eq!(
        project.changed(ONE).await,
        files(&["later.txt", "made.txt"])
    );
}

#[tokio::test]
async fn spec_chatwork_010_the_copy_took_the_undo_in() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    project.undoes(ONE).await;
    git(&copy, &["merge", "-q", "--ff-only", "main"]);
    assert!(!copy.join("made.txt").exists());
    assert_eq!(project.changed(ONE).await, files(&[]));
    assert_eq!(project.stands(ONE).await, (true, false));
    project.adds(ONE).await;
    assert!(project.world.project.join("made.txt").exists());
}

#[tokio::test]
async fn spec_chatwork_010_counts_what_landed() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    let before = project.tip("main");
    project.adds(ONE).await;
    project.git(&["reset", "-q", "--hard", &before]);
    assert_eq!(project.stands(ONE).await, (true, false));
    write(&copy, "later.txt", "later\n");
    assert_eq!(
        project.changed(ONE).await,
        files(&["later.txt", "made.txt"])
    );
}

#[tokio::test]
async fn spec_chatwork_010_the_target_is_gone() {
    let project = Project::new();
    let copy = project.chat(ONE, "later").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    assert!(project.own.start_of_work(ONE).await.unwrap().is_some());
    project.git(&["branch", "-D", "later"]);
    assert_eq!(project.own.start_of_work(ONE).await.unwrap(), None);
}
