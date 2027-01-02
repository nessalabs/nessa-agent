use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, Cleared, CopyRecords, Filling, HeldWork, NotStarted, OwnCopies, StartsFrom,
        ThreadStands, Worktrees,
    },
    domain::{AwayError, OwnCopy},
    infrastructure::{FileCopyRecords, GitWorktrees},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const CHAT: &str = "99999999-2222-4333-8444-555555555555";
const BRANCH: &str = "nessa/chat-99999999-2222-4333-8444-555555555555";

struct Copies {
    world: World,
    root: PathBuf,
    notes: Arc<Notes>,
    chat: Arc<Standing>,
    own: OwnCopies,
}

impl Copies {
    fn new() -> Self {
        let world = World::new();
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let notes = Arc::new(Notes::default());
        let chat = Arc::new(Standing(Mutex::new(ThreadStands::Open)));
        let own = OwnCopies::new(
            root.join("folders"),
            Arc::new(GitWorktrees::default()),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            notes.clone(),
            sharing_in(&root),
        );
        own.bind_chats(chat.clone());
        git(&world.project, &["branch", "later"]);
        std::fs::write(world.project.join("app/a.txt"), "two\n").unwrap();
        git(&world.project, &["commit", "-qam", "Second"]);
        Self {
            world,
            root,
            notes,
            chat,
            own,
        }
    }

    fn ask(&self, branch: &str, own_copy: bool) -> AskForStart {
        AskForStart {
            chat: CHAT.into(),
            folder: Some(self.world.project.clone()),
            base: Some(StartsFrom::Branch {
                branch: branch.into(),
                own_copy,
            }),
            about: None,
            who: "owner".into(),
        }
    }

    fn records(&self) -> FileCopyRecords {
        FileCopyRecords::new(self.root.join("records"))
    }

    fn actions(&self) -> Vec<(String, String)> {
        let notes = self.notes.0.lock().unwrap();
        let said = notes.iter();
        said.map(|event| (event.action.to_string(), event.initiator.clone()))
            .collect()
    }

    fn branches(&self) -> String {
        git(&self.world.project, &["branch", "--list", "nessa/*"])
    }
}

fn noted(actions: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(action, who): &(&str, &str)| ((*action).to_owned(), (*who).to_owned());
    actions.iter().map(owned).collect()
}

#[tokio::test]
async fn spec_chatbase_001_nothing_is_made_when_refused() {
    let copies = Copies::new();
    let plain = tempfile::tempdir().unwrap();
    for own_copy in [true, false] {
        for (folder, branch, why) in [
            (None, "main", NotStarted::NotARepository),
            (
                Some(plain.path().to_owned()),
                "main",
                NotStarted::NotARepository,
            ),
            (
                Some(copies.world.project.clone()),
                "nowhere",
                NotStarted::BranchNotFound,
            ),
            (
                Some(copies.world.project.clone()),
                "main@{0}",
                NotStarted::BranchNotFound,
            ),
            (
                Some(copies.world.project.clone()),
                "--detach",
                NotStarted::BranchNotFound,
            ),
        ] {
            let mut ask = copies.ask(branch, own_copy);
            ask.folder = folder;
            assert_eq!(copies.own.start(ask).await, Err(why), "{branch}");
        }
    }
    let other = copies.own.start(copies.ask("later", false)).await;
    assert_eq!(other, Err(NotStarted::FolderOnOtherBranch));
    let mut ask = copies.ask("empty", true);
    git(&copies.world.project, &["branch", "empty", "later"]);
    let tree = git(&copies.world.project, &["mktree"]);
    let commit = ["commit-tree", tree.trim(), "-m", "Empty"];
    let commit = git(&copies.world.project, &commit);
    git(
        &copies.world.project,
        &["branch", "-f", "empty", commit.trim()],
    );
    ask.folder = Some(copies.world.project.join("app"));
    assert_eq!(copies.own.start(ask).await, Err(NotStarted::BranchNotFound));
    let mut ask = copies.ask("main", true);
    let odd = copies.world.project.join(":(top)app");
    std::fs::create_dir(&odd).unwrap();
    ask.folder = Some(odd);
    assert_eq!(copies.own.start(ask).await, Err(NotStarted::BranchNotFound));
    git(&copies.world.project, &["checkout", "-q", "--detach"]);
    let detached = copies.own.start(copies.ask("main", false)).await;
    assert_eq!(detached, Err(NotStarted::FolderOnOtherBranch));
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    assert!(!copies.root.exists());
    assert_eq!((copies.branches().as_str(), copies.actions()), ("", vec![]));
}

#[tokio::test]
async fn spec_chatbase_002_the_projects_folder_on_its_branch() {
    let copies = Copies::new();
    std::fs::write(copies.world.project.join("app/a.txt"), "mine\n").unwrap();
    assert_eq!(copies.own.start(copies.ask("main", false)).await, Ok(()));
    git(&copies.world.project, &["tag", "main"]);
    assert_eq!(copies.own.start(copies.ask("main", false)).await, Ok(()));
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    assert_eq!(copies.branches(), "");
}

#[tokio::test]
async fn spec_chatbase_003_a_copy_begins_at_the_branch() {
    let copies = Copies::new();
    let project = &copies.world.project;
    std::fs::write(project.join(".env.local"), "KEY=1\n").unwrap();
    std::fs::write(project.join("app/a.txt"), "not committed\n").unwrap();
    let mut ask = copies.ask("later", true);
    ask.folder = Some(project.join("app"));
    copies.own.start(ask.clone()).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    assert!(folder.ends_with("app"));
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(
        (read("a.txt"), read("../.env.local")),
        ("one\n".into(), "KEY=1\n".into())
    );
    assert_eq!(git(&folder, &["branch", "--show-current"]), BRANCH);
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");
    assert_eq!(git(project, &["branch", "--show-current"]), "main");
    assert_eq!(
        std::fs::read_to_string(project.join("app/a.txt")).unwrap(),
        "not committed\n"
    );
    std::fs::write(folder.join("a.txt"), "work\n").unwrap();
    copies.own.start(ask).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("a.txt")).unwrap(),
        "work\n"
    );
    assert_eq!(copies.actions(), noted(&[("copy_made", "owner")]));
}

#[tokio::test]
async fn spec_chatbase_003_another_branch_for_a_chat_that_was_not_made() {
    let copies = Copies::new();
    *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
    copies.own.start(copies.ask("later", true)).await.unwrap();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    assert_eq!(
        std::fs::read_to_string(folder.join("app/a.txt")).unwrap(),
        "two\n"
    );
    let steps = ["copy_made", "copy_taken_back", "copy_made"].map(|step| (step, "owner"));
    assert_eq!(copies.actions(), noted(&steps));
}

#[tokio::test]
async fn spec_chatbase_003_another_folder_of_the_same_repository() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let whole = copies.own.folder(CHAT).unwrap().unwrap();
    let mut ask = copies.ask("main", true);
    ask.folder = Some(copies.world.project.join("app"));
    copies.own.start(ask).await.unwrap();
    assert_eq!(copies.own.folder(CHAT), Ok(Some(whole.join("app"))));
    let project = &copies.world.project;
    std::fs::create_dir(project.join("new")).unwrap();
    std::fs::write(project.join("new/b.txt"), "one\n").unwrap();
    git(project, &["add", "new"]);
    git(project, &["commit", "-qm", "Third"]);
    let mut ask = copies.ask("main", true);
    ask.folder = Some(project.join("new"));
    let refused = copies.own.start(ask).await;
    assert_eq!(refused, Err(NotStarted::BranchNotFound));
    assert_eq!(copies.own.folder(CHAT), Ok(Some(whole.join("app"))));
}

#[tokio::test]
async fn spec_chatbase_003_two_chats_never_share_a_branch() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let mut other = copies.ask("main", true);
    other.chat = CHAT.replace("2222", "3333");
    copies.own.start(other).await.unwrap();
    assert_eq!(copies.branches().lines().count(), 2);
}

#[tokio::test]
async fn spec_chatbase_004_a_copy_the_next_try_does_not_want() {
    for own_copy in [Some(false), None] {
        let copies = Copies::new();
        let again = || {
            let mut ask = copies.ask("main", false);
            ask.base = ask.base.filter(|_| own_copy.is_some());
            copies.own.start(ask)
        };
        copies.own.start(copies.ask("main", true)).await.unwrap();
        let folder = copies.own.folder(CHAT).unwrap().unwrap();
        assert_eq!(again().await, Err(NotStarted::Failed(AwayError::AtWork)));
        assert!(folder.exists());
        *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
        assert_eq!(again().await, Ok(()));
        assert_eq!(copies.own.folder(CHAT), Ok(None));
        assert!(!folder.exists());
        assert_eq!(copies.branches(), "");
        copies.own.start(copies.ask("main", true)).await.unwrap();
        std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
        *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
        assert_eq!(again().await, Ok(()));
        assert!(folder.exists());
    }
}

#[tokio::test]
async fn spec_chatbase_004_a_copy_that_could_not_be_made_leaves_nothing() {
    let copies = Copies::new();
    git(&copies.world.project, &["branch", BRANCH, "later"]);
    let taken = copies.own.start(copies.ask("main", true)).await;
    assert!(matches!(taken, Err(NotStarted::Failed(_))));
    assert_eq!(copies.branches().trim(), BRANCH);
    git(&copies.world.project, &["branch", "-D", BRANCH]);
    *copies.notes.1.lock().unwrap() = Some("copy_made");
    let unrecorded = copies.own.start(copies.ask("main", true)).await;
    assert!(matches!(unrecorded, Err(NotStarted::Failed(_))));
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    assert_eq!(copies.records().all().unwrap(), (vec![], vec![]));
    assert_eq!(copies.branches(), "");
    assert_eq!(
        std::fs::read_dir(copies.root.join("folders"))
            .unwrap()
            .count(),
        0
    );
    let held = copies.world.project.join(".git/packed-refs.lock");
    std::fs::write(&held, "").unwrap();
    let left = copies.own.start(copies.ask("main", true)).await;
    assert!(matches!(left, Err(NotStarted::LeftBehind(_))));
    let said = copies.notes.0.lock().unwrap().last().unwrap().clone();
    assert!(said.failure.is_some() && said.after.contains("folder=none"));
    assert_eq!(copies.own.keeps(CHAT), Ok(true));
    std::fs::remove_file(&held).unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
    copies.own.look().await;
    assert_eq!(copies.own.keeps(CHAT), Ok(false));
    assert_eq!(copies.branches(), "");
}

#[tokio::test]
async fn spec_chatbase_004_a_copy_no_chat_came_to() {
    let copies = Copies::new();
    *copies.chat.0.lock().unwrap() = ThreadStands::BeingMade;
    copies.own.start(copies.ask("main", true)).await.unwrap();
    copies.own.look().await;
    assert!(copies.own.folder(CHAT).unwrap().is_some());
    *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
    copies.own.look().await;
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    assert_eq!(copies.branches(), "");
    let steps = [("copy_made", "owner"), ("copy_taken_back", "nessa")];
    assert_eq!(copies.actions(), noted(&steps));
}

#[tokio::test]
async fn spec_chatbase_004_a_branch_that_can_not_go_is_tried_again() {
    let copies = Copies::new();
    *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let held = copies.world.project.join(".git/packed-refs.lock");
    std::fs::write(&held, "").unwrap();
    copies.own.look().await;
    copies.own.look().await;
    assert!(copies.branches().contains(BRANCH));
    assert_eq!(copies.actions().len(), 2);
    std::fs::remove_file(&held).unwrap();
    copies.own.look().await;
    assert_eq!(copies.branches(), "");
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    assert_eq!(copies.actions().len(), 3);
    let notes = copies.notes.0.lock().unwrap();
    assert!(notes[1].failure.is_some() && notes[1].after.contains("folder=none"));
    assert_eq!(notes[2].after, "none");
}

#[tokio::test]
async fn spec_chatbase_005_a_deleted_chats_copy() {
    for unsaved in [false, true] {
        let copies = Copies::new();
        copies.own.start(copies.ask("main", true)).await.unwrap();
        let folder = copies.own.folder(CHAT).unwrap().unwrap();
        std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
        for stands in [
            ThreadStands::Open,
            ThreadStands::Closed,
            ThreadStands::Moves,
            ThreadStands::Deleting,
        ] {
            *copies.chat.0.lock().unwrap() = stands;
            copies.own.look().await;
            assert_eq!(copies.own.folder(CHAT), Ok(Some(folder.clone())));
        }
        if !unsaved {
            git(&folder, &["commit", "-qam", "Work"]);
        }
        *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
        copies.own.look().await;
        assert_eq!(folder.exists(), unsaved);
        assert_eq!(copies.own.folder(CHAT), Ok(None));
        assert!(copies.branches().contains(BRANCH));
        let last = copies.notes.0.lock().unwrap().last().unwrap().clone();
        let action = if unsaved {
            "copy_kept"
        } else {
            "copy_forgotten"
        };
        assert_eq!(
            (last.action.as_ref(), last.initiator.as_str()),
            (action, "nessa")
        );
        assert_eq!(last.after.contains("folder=none"), !unsaved);
        assert!(last.after.contains(BRANCH));
    }
}

#[tokio::test]
async fn spec_chatbase_005_a_copy_goes_once_that_is_recorded() {
    for (action, stands) in [
        ("copy_forgotten", ThreadStands::Deleted),
        ("copy_taken_back", ThreadStands::NeverMade),
    ] {
        let copies = Copies::new();
        copies.own.start(copies.ask("main", true)).await.unwrap();
        *copies.chat.0.lock().unwrap() = stands;
        *copies.notes.1.lock().unwrap() = Some(action);
        copies.own.look().await;
        assert!(copies.records().read(CHAT).unwrap().is_some(), "{action}");
        *copies.notes.1.lock().unwrap() = None;
        copies.own.look().await;
        assert!(copies.records().read(CHAT).unwrap().is_none(), "{action}");
        assert_eq!(copies.actions().last().unwrap().0, action);
    }
}

#[tokio::test]
async fn spec_chatbase_005_a_folder_that_can_not_go_is_recorded_once() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    std::fs::write(folder.join(".git"), "gitdir: /nowhere\n").unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
    copies.own.look().await;
    copies.own.look().await;
    let notes = copies.notes.0.lock().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[1].before, notes[1].after);
    assert!(notes[1].failure.is_some());
    assert!(folder.exists());
}

#[tokio::test]
async fn spec_chatbase_005_a_copy_of_a_copy_goes_after_the_first() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let first = copies.own.folder(CHAT).unwrap().unwrap();
    let trees = GitWorktrees::default();
    let second = copies.root.join("second");
    trees.make(&first, &second, "nessa/second").await.unwrap();
    assert_eq!(
        trees.remove_when_saved(&first, &first).await,
        Ok(Cleared::Gone),
        "the first goes"
    );
    assert_eq!(
        trees.remove_when_saved(&first, &second).await,
        Ok(Cleared::Gone)
    );
    trees
        .make(&copies.world.project, &second, "nessa/third")
        .await
        .unwrap();
    trees.undo(&first, &second, "nessa/third").await.unwrap();
    assert!(!second.exists() && !copies.branches().contains("nessa/third"));
}

#[tokio::test]
async fn spec_chatbase_008_a_kept_copy_stays_known() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    std::fs::write(folder.join("app/new.txt"), "work\n").unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
    *copies.notes.1.lock().unwrap() = Some("copy_kept");
    copies.own.look().await;
    assert_eq!(copies.own.keeps(CHAT), Ok(true));
    assert_eq!(copies.records().read_kept(CHAT), Ok(None));
    *copies.notes.1.lock().unwrap() = None;
    copies.own.look().await;
    let kept = copies.records().read_kept(CHAT).unwrap().unwrap();
    assert_eq!(
        (kept.folder, kept.branch.as_str()),
        (folder.clone(), BRANCH)
    );
    assert_eq!(copies.own.keeps(CHAT), Ok(false));
    git(&folder, &["add", "--all"]);
    git(&folder, &["commit", "-qm", "Work"]);
    for stands in [
        ThreadStands::Deleted,
        ThreadStands::NeverMade,
        ThreadStands::Open,
    ] {
        *copies.chat.0.lock().unwrap() = stands;
        copies.own.look().await;
        assert!(folder.join("app/new.txt").exists());
        assert!(copies.records().read_kept(CHAT).unwrap().is_some());
    }
    let steps = [("copy_made", "owner"), ("copy_kept", "nessa")];
    assert_eq!(copies.actions(), noted(&steps));
    let again = copies.own.start(copies.ask("main", true)).await;
    assert!(matches!(again, Err(NotStarted::Failed(_))));
    assert!(copies.records().read_kept(CHAT).unwrap().is_some());
}

#[tokio::test]
async fn spec_chatbase_008_a_kept_copy_whose_folder_was_removed() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
    copies.own.look().await;
    std::fs::remove_dir_all(&folder).unwrap();
    copies.own.look().await;
    copies.own.look().await;
    assert_eq!(copies.records().all_kept(), Ok((vec![], vec![])));
    assert!(copies.branches().contains(BRANCH));
    let steps = [
        ("copy_made", "owner"),
        ("copy_kept", "nessa"),
        ("copy_gone", "nessa"),
    ];
    assert_eq!(copies.actions(), noted(&steps));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_008_a_kept_copy_that_can_not_be_looked_at() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
    let (folders, aside) = (copies.root.join("folders"), copies.root.join("aside"));
    let hide = || {
        std::fs::rename(&folders, &aside).unwrap();
        std::os::unix::fs::symlink(&folders, &folders).unwrap();
    };
    let show = || {
        std::fs::remove_file(&folders).unwrap();
        std::fs::rename(&aside, &folders).unwrap();
    };
    *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
    hide();
    copies.own.look().await;
    assert!(copies.records().read(CHAT).unwrap().is_some());
    show();
    copies.own.look().await;
    hide();
    copies.own.look().await;
    assert!(copies.records().read_kept(CHAT).unwrap().is_some());
    show();
    copies.own.look().await;
    assert!(copies.records().read_kept(CHAT).unwrap().is_some());
    assert!(folder.join("app/a.txt").exists());
    let steps = [
        ("copy_made", "owner"),
        ("copy_forgotten", "nessa"),
        ("copy_kept", "nessa"),
    ];
    assert_eq!(copies.actions(), noted(&steps));
    let failures = copies.notes.0.lock().unwrap();
    assert!(failures[1].failure.is_some());
}

#[tokio::test]
async fn spec_chatbase_008_work_in_a_copy_whose_chat_is_not_known() {
    for (committed, by_a_new_ask) in [(false, false), (false, true), (true, false)] {
        let copies = Copies::new();
        copies.own.start(copies.ask("main", true)).await.unwrap();
        let folder = copies.own.folder(CHAT).unwrap().unwrap();
        std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
        if committed {
            git(&folder, &["commit", "-qam", "Work"]);
            let branch = format!("refs/heads/{BRANCH}");
            let other_name = ["symbolic-ref", "refs/heads/other-name", &branch];
            git(&copies.world.project, &other_name);
        }
        *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
        if by_a_new_ask {
            let refused = copies.own.start(copies.ask("later", true)).await;
            assert!(matches!(refused, Err(NotStarted::Failed(_))));
        }
        copies.own.look().await;
        let kept = copies.records().read_kept(CHAT).unwrap();
        assert_eq!((kept.is_some(), folder.exists()), (!committed, !committed));
        let work = git(&copies.world.project, &["log", "-1", "--format=%s", BRANCH]);
        assert_eq!(work == "Work", committed);
        assert_eq!(copies.own.keeps(CHAT), Ok(false));
    }
}

#[tokio::test]
async fn spec_chatbase_009_a_folder_with_another_repository_stays() {
    let copies = Copies::new();
    let project = &copies.world.project;
    let library = copies.world.dir.path().join("library");
    std::fs::create_dir(&library).unwrap();
    git(&library, &["init", "-q", "-b", "main"]);
    git(&library, &["commit", "-q", "--allow-empty", "-m", "First"]);
    std::fs::write(library.join("l.txt"), "one\n").unwrap();
    git(&library, &["add", "l.txt"]);
    git(&library, &["commit", "-qm", "Second"]);
    let from = library.to_str().unwrap();
    let local = ["-c", "protocol.file.allow=always"];
    let run = |at: &Path, args: &[&str]| git(at, &[&local[..], args].concat());
    run(project, &["submodule", "--quiet", "add", from, "library"]);
    std::fs::write(project.join(".gitignore"), "trees/\n").unwrap();
    git(project, &["add", ".gitignore"]);
    git(project, &["commit", "-qm", "Add the library"]);
    let trees = GitWorktrees::default();
    let made = |name: &'static str| {
        let folder = copies.root.join(name);
        let branch = format!("nessa/{name}");
        let trees = &trees;
        async move {
            trees
                .make_from(project, &folder, &branch, "main", Filling::default())
                .await
                .unwrap();
            folder
        }
    };
    let stays = Ok(Cleared::Stays(HeldWork::OtherRepository));

    let empty = made("empty").await;
    assert_eq!(
        trees.remove_when_saved(project, &empty).await,
        Ok(Cleared::Gone)
    );

    let sparse = made("sparse").await;
    let only = ["sparse-checkout", "set", "--no-cone", "/.gitmodules"];
    git(&sparse, &only);
    assert!(!sparse.join("library").exists());
    assert_eq!(
        trees.remove_when_saved(project, &sparse).await,
        Ok(Cleared::Gone)
    );

    let written = made("written").await;
    std::fs::write(written.join("library/new.txt"), "work\n").unwrap();
    assert_eq!(git(&written, &["status", "--porcelain"]), "");
    assert_eq!(trees.remove_when_saved(project, &written).await, stays);

    let filled = made("filled").await;
    run(&filled, &["submodule", "--quiet", "update", "--init"]);
    let inner = filled.join("library");
    git(&inner, &["checkout", "-qb", "work"]);
    git(&inner, &["commit", "-q", "--allow-empty", "-m", "Work"]);
    git(&inner, &["checkout", "-q", "--detach", "main"]);
    assert_eq!(git(&filled, &["status", "--porcelain"]), "");
    assert_eq!(trees.remove_when_saved(project, &filled).await, stays);
    assert_eq!(git(&inner, &["log", "-1", "--format=%s", "work"]), "Work");

    for (name, bare) in [("cloned", false), ("bare", true)] {
        let ignored = made(name).await;
        let other = ignored.join("trees/other");
        std::fs::create_dir_all(&other).unwrap();
        let init = ["init", "-q", "--bare"];
        git(&other, &init[..if bare { 3 } else { 2 }]);
        assert_eq!(git(&ignored, &["status", "--porcelain"]), "");
        assert_eq!(trees.remove_when_saved(project, &ignored).await, stays);
    }

    let outer = made("outer").await;
    let inside = outer.join("trees/inside");
    trees
        .make_from(project, &inside, "nessa/inside", "main", Filling::default())
        .await
        .unwrap();
    assert_eq!(git(&outer, &["status", "--porcelain"]), "");
    assert_eq!(trees.remove_when_saved(project, &outer).await, stays);
    assert!(inside.exists());

    let detached = made("detached").await;
    git(&detached, &["checkout", "-q", "--detach"]);
    git(&detached, &["commit", "-q", "--allow-empty", "-m", "Alone"]);
    assert_eq!(
        trees.remove_when_saved(project, &detached).await,
        Ok(Cleared::Stays(HeldWork::NoBranch))
    );
}

#[tokio::test]
async fn spec_chatbase_009_work_that_status_does_not_show() {
    let copies = Copies::new();
    let project = &copies.world.project;
    git(project, &["config", "status.showUntrackedFiles", "no"]);
    let trees = GitWorktrees::default();
    for (name, holds) in [
        ("untracked", Some(HeldWork::NoCommit)),
        ("skip", Some(HeldWork::NoCommit)),
        ("assume", Some(HeldWork::NoCommit)),
        ("rebase", Some(HeldWork::GitAtWork)),
        ("own-ref", Some(HeldWork::GitAtWork)),
        ("not-whole", Some(HeldWork::NotWhole)),
        ("sparse", None),
        ("rebased", None),
        ("kept-turns", None),
    ] {
        let folder = copies.root.join(name);
        let branch = format!("nessa/{name}");
        trees
            .make_from(project, &folder, &branch, "main", Filling::default())
            .await
            .unwrap();
        let file = folder.join("app/a.txt");
        match name {
            "untracked" => std::fs::write(folder.join("new.txt"), "work\n").unwrap(),
            "skip" | "assume" => {
                let flag = match name {
                    "skip" => "--skip-worktree",
                    _ => "--assume-unchanged",
                };
                git(&folder, &["update-index", flag, "app/a.txt"]);
                std::fs::write(&file, "work\n").unwrap();
            }
            "kept-turns" => {
                let state = git(&folder, &["rev-parse", "--absolute-git-dir"]);
                let index = Path::new(state.trim()).join("nessa-turns-index-2941");
                std::fs::write(index, "").unwrap();
            }
            "rebase" => {
                std::fs::write(&file, "work\n").unwrap();
                let stop = ["-c", "sequence.editor=echo break >"];
                let rebase = ["rebase", "-q", "-i", "--autostash", "HEAD~1"];
                git(&folder, &[&stop[..], &rebase].concat());
            }
            "own-ref" => {
                git(&folder, &["update-ref", "refs/worktree/mine", "HEAD"]);
            }
            "not-whole" => std::fs::remove_file(folder.join(".git")).unwrap(),
            "rebased" => {
                git(&folder, &["checkout", "-q", "--detach", "later"]);
                std::fs::write(&file, "three\n").unwrap();
                git(&folder, &["commit", "-qam", "Other"]);
                git(&folder, &["checkout", "-q", "-B", &branch]);
                let onto = ["merge-base", "--is-ancestor", "main", "HEAD"];
                assert!(std::process::Command::new("git")
                    .args(["rebase", "main"])
                    .current_dir(&folder)
                    .output()
                    .is_ok_and(|ran| !ran.status.success()));
                std::fs::write(&file, "four\n").unwrap();
                git(&folder, &["add", "app/a.txt"]);
                git(&folder, &["-c", "core.editor=true", "rebase", "--continue"]);
                git(&folder, &onto);
            }
            _ => {
                git(&folder, &["update-index", "--skip-worktree", "app/a.txt"]);
                std::fs::remove_file(&file).unwrap();
            }
        }
        if name != "not-whole" {
            assert_eq!(git(&folder, &["status", "--porcelain"]), "", "{name}");
        }
        let cleared = holds.map_or(Cleared::Gone, Cleared::Stays);
        assert_eq!(
            trees.remove_when_saved(project, &folder).await,
            Ok(cleared),
            "{name}"
        );
        assert_eq!(folder.exists(), holds.is_some(), "{name}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_009_work_written_while_nessa_looks() {
    use std::os::unix::fs::PermissionsExt;
    let copies = Copies::new();
    let project = &copies.world.project;
    git(project, &["config", "status.showUntrackedFiles", "no"]);
    let program = copies.world.dir.path().join("slow-git");
    let script = "#!/bin/sh\ncase \"$*\" in *\"worktree remove \"*) for last; do :; done; echo work > \"$last/new.txt\";; esac\nexec git \"$@\"\n";
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let trees = GitWorktrees::running(program);
    let head = git(project, &["rev-parse", "HEAD"]);
    let link = format!("160000,{head},library");
    git(project, &["update-index", "--add", "--cacheinfo", &link]);
    git(project, &["commit", "-qm", "Name another repository"]);
    let folder = copies.root.join("written");
    trees
        .make_from(
            project,
            &folder,
            "nessa/written",
            "main",
            Filling::default(),
        )
        .await
        .unwrap();
    assert!(trees.remove_when_saved(project, &folder).await.is_err());
    assert_eq!(
        trees.remove_when_saved(project, &folder).await,
        Ok(Cleared::Stays(HeldWork::NoCommit))
    );
}

#[tokio::test]
async fn spec_chatbase_004_a_folder_someone_removed() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::NeverMade;
    copies.own.look().await;
    assert_eq!(copies.records().all(), Ok((vec![], vec![])));
    assert_eq!(copies.branches(), "");
}

#[tokio::test]
async fn spec_chatbase_008_nessa_stopped_while_it_kept_a_copy() {
    let copies = Copies::new();
    copies.own.start(copies.ask("main", true)).await.unwrap();
    let folder = copies.own.folder(CHAT).unwrap().unwrap();
    let records = copies.records();
    let copy = records.read(CHAT).unwrap().unwrap();
    records.keep(&copy).unwrap();
    records.save(&copy).unwrap();
    let again = copies.own.start(copies.ask("main", true)).await;
    assert!(matches!(again, Err(NotStarted::Failed(_))));
    assert_eq!(copies.own.folder(CHAT), Ok(None));
    records.save(&copy).unwrap();
    *copies.chat.0.lock().unwrap() = ThreadStands::Deleted;
    copies.own.look().await;
    assert!(folder.exists());
    assert_eq!(records.read(CHAT), Ok(None));
    let kept = records.read_kept(CHAT).unwrap().unwrap();
    let quiet_since_ms = kept.quiet_since_ms;
    assert!(quiet_since_ms.is_some());
    assert_eq!(
        kept,
        OwnCopy {
            quiet_since_ms,
            ..copy
        }
    );
}
