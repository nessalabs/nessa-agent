use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, CopyRecords, CopyStands, HeldWork, KeepsRemoved, NotBroughtBack, NotCleared,
        NotStarted, OwnCopies, StartsFrom, ThreadStands,
    },
    domain::{AwayError, AwayEvent, OwnCopy, RemovedCopy, RemovedStep},
    infrastructure::{FileCopyRecords, GitWorktrees},
    presentation::WorktreeListArea,
};
use nessa_contract_machines::methods::{
    WorktreesGetContents, WorktreesList, WorktreesRemove, WorktreesRestore,
};
use nessa_gateway_frame::testing::{ask, owner, person};
use serde_json::json;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub const CHAT: &str = "99999999-2222-4333-8444-555555555555";
const BRANCH: &str = "nessa/chat-99999999-2222-4333-8444-555555555555";
const REF: &str = "refs/nessa/removed/99999999-2222-4333-8444-555555555555";

const KEPT: CopyStands = CopyStands::Kept { goes_at_ms: None };

pub struct Kept {
    pub world: World,
    pub root: PathBuf,
    pub folder: PathBuf,
    pub notes: Arc<Notes>,
    chat: Arc<Standing>,
    pub own: Arc<OwnCopies>,
}

impl Kept {
    pub async fn with(work: impl Fn(&Path)) -> Self {
        let world = World::new();
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let notes = Arc::new(Notes::default());
        let chat = Arc::new(Standing(Mutex::new(ThreadStands::Open)));
        let own = Arc::new(OwnCopies::new(
            root.join("folders"),
            Arc::new(GitWorktrees::default()),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            notes.clone(),
            sharing_in(&root),
        ));
        own.bind_chats(chat.clone());
        std::fs::write(world.project.join(".gitignore"), "built\n.env.local\n").unwrap();
        git(&world.project, &["add", ".gitignore"]);
        git(&world.project, &["commit", "-qm", "Ignore"]);
        own.start(asks_for(&world.project)).await.unwrap();
        let folder = root.join("folders").join(CHAT);
        assert_eq!(own.list().await.unwrap()[0].stands, CopyStands::Used);
        work(&folder);
        *chat.0.lock().unwrap() = ThreadStands::Deleted;
        own.look().await;
        assert_eq!(own.list().await.unwrap()[0].stands, KEPT);
        Self {
            world,
            root,
            folder,
            notes,
            chat,
            own,
        }
    }

    pub fn records(&self) -> FileCopyRecords {
        FileCopyRecords::new(self.root.join("records"))
    }

    pub async fn stands(&self) -> Vec<CopyStands> {
        let listed = self.own.list().await.unwrap();
        listed.into_iter().map(|one| one.stands).collect()
    }

    pub async fn is_removed(&self) -> bool {
        matches!(self.stands().await[..], [CopyStands::Removed { .. }]) && !self.folder.exists()
    }

    pub fn aside(&self) -> PathBuf {
        self.root.join("moving").join(CHAT)
    }

    async fn moves(&self, from: &Path, to: &Path) {
        let trees = GitWorktrees::default();
        let moved = trees.move_folder(from, to);
        moved.await.unwrap();
    }

    pub fn last_note(&self) -> AwayEvent {
        self.notes.0.lock().unwrap().last().unwrap().clone()
    }

    pub fn reads(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.join(name)).unwrap()
    }

    fn removed(&self) -> RemovedCopy {
        self.records().read_removed(CHAT).unwrap().unwrap()
    }
}

pub fn asks_for(project: &Path) -> AskForStart {
    AskForStart {
        chat: CHAT.into(),
        folder: Some(project.to_owned()),
        base: Some(StartsFrom::Branch {
            branch: "main".into(),
            own_copy: true,
        }),
        about: None,
        who: "owner".into(),
    }
}

fn edits(folder: &Path) {
    std::fs::write(folder.join("app/a.txt"), "work\n").unwrap();
    std::fs::write(folder.join("new.txt"), "new\n").unwrap();
    std::fs::write(folder.join("run.sh"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(folder.join("run.sh"), PermissionsExt::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("app/a.txt", folder.join("link")).unwrap();
    std::fs::create_dir(folder.join("built")).unwrap();
    std::fs::write(folder.join("built/out"), vec![1; 100_000]).unwrap();
}

fn status(folder: &Path) -> String {
    let status = ["status", "--porcelain", "--untracked-files=all"];
    git(folder, &status)
}

#[tokio::test]
async fn spec_wtlist_002_what_was_there_comes_back() {
    let kept = Kept::with(|folder| {
        std::fs::write(folder.join("done.txt"), "done\n").unwrap();
        git(folder, &["add", "done.txt"]);
        git(folder, &["commit", "-qm", "Done"]);
        edits(folder);
        git(folder, &["add", "new.txt"]);
    })
    .await;
    let head = git(&kept.folder, &["rev-parse", "HEAD"]);
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(kept.is_removed().await);
    assert!(!git(&kept.world.project, &["worktree", "list"]).contains(CHAT));
    kept.own.look().await;
    assert!(kept.is_removed().await);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(kept.stands().await, [KEPT]);
    let folder = &kept.folder;
    assert_eq!(git(folder, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(folder, &["branch", "--show-current"]), BRANCH);
    assert_eq!(
        status(folder),
        " M app/a.txt\nA  new.txt\n?? link\n?? run.sh"
    );
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(
        (read("app/a.txt"), read("link")),
        ("work\n".into(), "work\n".into())
    );
    let mode = std::fs::metadata(folder.join("run.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111);
    assert!(!folder.join("built").exists());
    let refs = ["for-each-ref", "refs/nessa"];
    assert_eq!(git(&kept.world.project, &refs), "");
    let notes = kept.notes.0.lock().unwrap();
    let [.., gone, back] = &notes[..] else {
        panic!("two notes")
    };
    assert_eq!(
        (gone.action.as_ref(), back.action.as_ref()),
        ("copy_removed", "copy_brought_back")
    );
    assert_eq!((&gone.before, &gone.after), (&back.after, &back.before));
    assert_eq!(
        (gone.initiator.as_str(), back.initiator.as_str()),
        ("ada", "ada")
    );
    assert!(gone.after.contains("saved="));
}

#[tokio::test]
async fn spec_wtlist_002_work_no_branch_has() {
    let kept = Kept::with(|folder| {
        git(folder, &["checkout", "-q", "--detach"]);
        std::fs::write(folder.join("app/a.txt"), "loose\n").unwrap();
        git(folder, &["commit", "-qam", "Loose"]);
    })
    .await;
    let head = git(&kept.folder, &["rev-parse", "HEAD"]);
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let project = &kept.world.project;
    git(project, &["reflog", "expire", "--expire=now", "--all"]);
    git(project, &["gc", "-q", "--prune=now"]);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(git(&kept.folder, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&kept.folder, &["branch", "--show-current"]), "");
    assert_eq!(status(&kept.folder), "");
}

#[tokio::test]
async fn spec_wtlist_002_a_branch_that_went_on() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let project = &kept.world.project;
    git(project, &["checkout", "-q", BRANCH]);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(git(&kept.folder, &["branch", "--show-current"]), "");
    assert_eq!(git(project, &["branch", "--show-current"]), BRANCH);
    assert!(status(&kept.folder).contains("app/a.txt"));
}

#[tokio::test]
async fn spec_wtlist_002_the_branch_it_was_on() {
    type Work = fn(&Path);
    let another: Work = |folder| {
        git(folder, &["checkout", "-q", "-b", "feature"]);
    };
    let went_on: Work = |folder| {
        git(folder, &["checkout", "-q", "-b", "feature"]);
        git(folder, &["commit", "-qam", "Later", "--allow-empty"]);
    };
    let none: Work = |folder| {
        git(folder, &["checkout", "-q", "--detach"]);
    };
    for (work, branch) in [(another, "feature"), (went_on, "feature"), (none, "")] {
        let kept = Kept::with(|folder| {
            work(folder);
            edits(folder);
        })
        .await;
        kept.own.clear_kept(CHAT, "ada").await.unwrap();
        kept.own.bring_back(CHAT, "ada").await.unwrap();
        assert_eq!(git(&kept.folder, &["branch", "--show-current"]), branch);
    }
}

#[tokio::test]
async fn spec_wtlist_002_folders_no_one_may_write_in() {
    let kept = Kept::with(|folder| {
        edits(folder);
        let cache = folder.join("built/cache");
        std::fs::create_dir(&cache).unwrap();
        std::fs::write(cache.join("one"), "one\n").unwrap();
        std::fs::set_permissions(&cache, PermissionsExt::from_mode(0o555)).unwrap();
    })
    .await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(!kept.aside().exists());
    assert_eq!(kept.removed().step, RemovedStep::IsClear);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtlist_004_another_worktree_is_broken() {
    let kept = Kept::with(edits).await;
    let project = &kept.world.project;
    let other = kept.root.join("other");
    let adds = ["worktree", "add", "-q", "--detach", other.to_str().unwrap()];
    git(project, &adds);
    std::fs::remove_dir_all(&other).unwrap();
    std::fs::write(&other, "a file\n").unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(kept.is_removed().await);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(kept.stands().await, [KEPT]);
    git(project, &["worktree", "prune", "--expire=now"]);
    assert!(status(&kept.folder).contains("new.txt"));
}

#[tokio::test]
async fn spec_wtlist_004_git_did_not_know_yet_where_it_is() {
    let kept = Kept::with(edits).await;
    kept.moves(&kept.folder, &kept.aside()).await;
    kept.own.look().await;
    let known = git(&kept.world.project, &["worktree", "list"]);
    assert!(known.contains("/folders/"), "{known}");
    kept.moves(&kept.folder, &kept.aside()).await;
    let trees = GitWorktrees::default();
    let aside = kept.aside();
    let known = trees.takes_up(&kept.world.project, &aside);
    known.await.unwrap();
    kept.moves(&kept.aside(), &kept.folder).await;
    kept.own.look().await;
    git(&kept.world.project, &["worktree", "prune", "--expire=now"]);
    assert!(status(&kept.folder).contains("new.txt"));
}

#[tokio::test]
async fn spec_wtlist_003_what_can_not_be_saved_whole_stays() {
    type Work = fn(&Path);
    let another: Work = |folder| {
        std::fs::create_dir_all(folder.join("built/library")).unwrap();
        git(&folder.join("built/library"), &["init", "-q"]);
    };
    let unfinished: Work = |folder| {
        let state = git(folder, &["rev-parse", "--absolute-git-dir"]);
        let head = git(folder, &["rev-parse", "HEAD"]);
        std::fs::write(Path::new(&state).join("MERGE_HEAD"), head).unwrap();
    };
    let hidden: Work = |folder| {
        std::fs::write(folder.join("app/a.txt"), "hidden\n").unwrap();
        git(folder, &["update-index", "--assume-unchanged", "app/a.txt"]);
    };
    let filtered: Work = |folder| {
        git(folder, &["config", "filter.strip.clean", "grep -v secret"]);
        std::fs::write(folder.join(".gitattributes"), "*.nb filter=strip\n").unwrap();
        std::fs::write(folder.join("one.nb"), "kept\nsecret\n").unwrap();
    };
    let line_ends: Work = |folder| {
        std::fs::write(folder.join(".gitattributes"), "* text=auto\n").unwrap();
        std::fs::write(folder.join("dos.txt"), "one\r\ntwo\r\n").unwrap();
    };
    let promised: Work = |folder| {
        std::fs::write(folder.join(".gitattributes"), "").unwrap();
        git(folder, &["add", "--intent-to-add", ".gitattributes"]);
    };
    for work in [filtered, line_ends, promised] {
        let kept = Kept::with(work).await;
        let refused = kept.own.clear_kept(CHAT, "ada").await;
        assert_eq!(refused, Err(NotCleared::Held(HeldWork::NotWhole)));
        assert_eq!(kept.stands().await, [KEPT]);
        assert!(!kept.aside().exists() && !kept.root.join("trying").join(CHAT).exists());
        assert!(status(&kept.folder).contains(".gitattributes"));
        let project = &kept.world.project;
        assert_eq!(git(project, &["for-each-ref", "refs/nessa"]), "");
        assert_eq!(git(project, &["worktree", "list"]).lines().count(), 2);
        let notes = kept.notes.0.lock().unwrap();
        let last = notes.last().unwrap();
        assert_eq!((&*last.action, &last.before), ("copy_removed", &last.after));
        assert!(last.failure.is_some());
    }
    for (work, held) in [
        (another, HeldWork::OtherRepository),
        (unfinished, HeldWork::GitAtWork),
        (hidden, HeldWork::NoCommit),
    ] {
        let kept = Kept::with(work).await;
        let look = kept.own.look_into(CHAT).await.unwrap().unwrap();
        assert_eq!(look.held_by, Some(held));
        let refused = kept.own.clear_kept(CHAT, "ada").await;
        assert_eq!(refused, Err(NotCleared::Held(held)));
        assert_eq!(kept.stands().await, [KEPT]);
        assert!(kept.folder.exists());
        assert_eq!(kept.records().read_removed(CHAT), Ok(None));
    }
}

#[tokio::test]
async fn spec_wtlist_003_a_chats_own_and_one_that_is_gone() {
    let kept = Kept::with(edits).await;
    std::fs::remove_dir_all(&kept.folder).unwrap();
    let refused = kept.own.clear_kept(CHAT, "ada").await;
    assert_eq!(refused, Err(NotCleared::NotKept));
    assert_eq!(kept.stands().await, []);
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::NotRemoved));
    git(&kept.world.project, &["worktree", "prune"]);
    git(&kept.world.project, &["branch", "-q", "-D", BRANCH]);
    kept.own.start(asks_for(&kept.world.project)).await.unwrap();
    let refused = kept.own.clear_kept(CHAT, "ada").await;
    assert_eq!(refused, Err(NotCleared::NotKept));
    assert_eq!(kept.stands().await, [CopyStands::Used]);
    let last = kept.last_note();
    assert_eq!((&*last.action, &*last.initiator), ("copy_removed", "ada"));
    assert!(last.failure.is_some());
}

#[tokio::test]
async fn spec_wtlist_002_what_was_staged() {
    let kept = Kept::with(|folder| {
        std::fs::write(folder.join("app/a.txt"), "staged\n").unwrap();
        std::fs::write(folder.join("gone.txt"), "only staged\n").unwrap();
        std::fs::write(folder.join(".env.local"), "forced\n").unwrap();
        git(folder, &["add", "app/a.txt", "gone.txt"]);
        git(folder, &["add", "--force", ".env.local"]);
        std::fs::write(folder.join("app/a.txt"), "later\n").unwrap();
        std::fs::remove_file(folder.join("gone.txt")).unwrap();
    })
    .await;
    let before = status(&kept.folder);
    assert_eq!(before, "A  .env.local\nMM app/a.txt\nAD gone.txt");
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(status(&kept.folder), before);
    assert_eq!(kept.reads("app/a.txt"), "later\n");
    let staged = |name: &str| git(&kept.folder, &["show", &format!(":{name}")]);
    assert_eq!(
        (staged("app/a.txt"), staged("gone.txt")),
        ("staged".into(), "only staged".into())
    );
}

#[tokio::test]
async fn spec_wtlist_002_a_change_git_has_not_noticed() {
    let kept = Kept::with(|folder| {
        std::fs::write(folder.join("app/a.txt"), "aaaa\n").unwrap();
        git(folder, &["commit", "-qam", "Four"]);
        let file = std::fs::File::options()
            .write(true)
            .open(folder.join("app/a.txt"))
            .unwrap();
        let at = file.metadata().unwrap().modified().unwrap();
        std::fs::write(folder.join("app/a.txt"), "bbbb\n").unwrap();
        let index = git(
            folder,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        );
        file.set_modified(at).unwrap();
        let index = std::fs::File::options().write(true).open(index).unwrap();
        index.set_modified(at).unwrap();
    })
    .await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(kept.reads("app/a.txt"), "bbbb\n");
}

#[tokio::test]
async fn spec_wtlist_004_nessa_stopped_before_the_folder_went() {
    let kept = Kept::with(edits).await;
    kept.moves(&kept.folder, &kept.aside()).await;
    kept.own.look().await;
    assert_eq!(kept.stands().await, [KEPT]);
    assert_eq!(kept.reads("app/a.txt"), "work\n");
    assert!(status(&kept.folder).contains("new.txt"));

    let copy = kept.records().read_kept(CHAT).unwrap().unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    git(
        &kept.world.project,
        &["update-ref", REF, &removed.saved.commit],
    );
    removed.step = RemovedStep::Clears;
    kept.records().save_removed(&removed).unwrap();
    std::fs::write(kept.folder.join("app/a.txt"), "later\n").unwrap();
    kept.moves(&kept.folder, &kept.aside()).await;
    kept.own.look().await;
    assert_eq!(kept.stands().await, [KEPT]);
    assert_eq!(kept.reads("app/a.txt"), "later\n");
    assert!(!kept.aside().exists());
    assert_eq!(kept.records().read_removed(CHAT), Ok(None));
    let back = kept.records().read_kept(CHAT).unwrap().unwrap();
    assert!(back.quiet_since_ms > copy.quiet_since_ms);
    let quiet_since_ms = back.quiet_since_ms;
    assert_eq!(
        back,
        OwnCopy {
            quiet_since_ms,
            ..copy
        }
    );
    assert_eq!(
        git(&kept.world.project, &["for-each-ref", "refs/nessa"]),
        ""
    );
    let notes = kept.notes.0.lock().unwrap();
    let last = notes.last().unwrap();
    assert_eq!(
        (&*last.action, last.initiator.as_str()),
        ("copy_brought_back", "nessa")
    );
}

#[tokio::test]
async fn spec_wtlist_004_nessa_stopped_while_the_folder_went_or_came() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    removed.step = RemovedStep::ComesBack;
    kept.records().save_removed(&removed).unwrap();
    let trees = GitWorktrees::default();
    let project = &kept.world.project;
    let aside = kept.aside();
    let made = trees.make_saved(project, &aside, &removed.copy.folder, &removed.saved);
    made.await.unwrap();
    std::fs::remove_file(kept.aside().join("new.txt")).unwrap();
    std::fs::remove_file(kept.aside().join(".git")).unwrap();
    kept.own.look().await;
    assert!(kept.is_removed().await && kept.removed().step == RemovedStep::IsClear);
    let last = kept.last_note();
    assert_eq!((&*last.action, &*last.initiator), ("copy_removed", "nessa"));
    let notes = kept.notes.0.lock().unwrap().len();
    removed.step = RemovedStep::Builds;
    kept.records().save_removed(&removed).unwrap();
    kept.own.look().await;
    assert_eq!(kept.notes.0.lock().unwrap().len(), notes);
    assert_eq!(kept.removed().step, RemovedStep::IsClear);
    assert!(!kept.aside().exists());
    assert_eq!(git(project, &["worktree", "list"]).lines().count(), 1);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtlist_004_what_was_made_to_compare_goes_before_it_is_home() {
    let kept = Kept::with(edits).await;
    let (project, aside) = (&kept.world.project, kept.aside());
    let tried = kept.root.join("trying").join(CHAT);
    let notes = kept.notes.0.lock().unwrap().len();
    kept.moves(&kept.folder, &aside).await;
    git(project, &["update-ref", REF, "HEAD"]);
    std::fs::create_dir_all(tried.join("half")).unwrap();
    let in_the_way = project.join(".git").join(format!("{REF}.lock"));
    std::fs::write(&in_the_way, "").unwrap();
    for _ in 0..2 {
        kept.own.look().await;
        assert!(aside.exists() && !kept.folder.exists() && !tried.exists());
        assert_eq!(kept.stands().await, [KEPT]);
    }
    std::fs::remove_file(&in_the_way).unwrap();
    kept.own.look().await;
    assert!(!aside.exists() && kept.folder.exists());
    assert_eq!(git(project, &["for-each-ref", "refs/nessa"]), "");
    assert_eq!(kept.notes.0.lock().unwrap().len(), notes);
}

#[tokio::test]
async fn spec_wtlist_004_someone_elses_folder_in_its_place() {
    let kept = Kept::with(edits).await;
    kept.moves(&kept.folder, &kept.aside()).await;
    std::fs::create_dir(&kept.folder).unwrap();
    std::fs::write(kept.folder.join("mine.txt"), "mine\n").unwrap();
    kept.own.look().await;
    assert_eq!(kept.own.list().await.unwrap()[0].copy.folder, kept.aside());
    let look = kept.own.look_into(CHAT).await.unwrap().unwrap();
    assert!(look.frees_bytes > 100_000);
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(!kept.aside().exists());
    assert_eq!(kept.reads("mine.txt"), "mine\n");
    let theirs = kept.root.join("theirs");
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::FolderTaken));
    let last = kept.last_note();
    assert_eq!(last.action, "copy_brought_back");
    assert!(last.failure.is_some() && last.before == last.after);
    kept.own.look().await;
    assert_eq!(kept.reads("mine.txt"), "mine\n");
    assert!(matches!(
        kept.stands().await[..],
        [CopyStands::Removed { .. }]
    ));
    std::fs::rename(&kept.folder, &theirs).unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtlist_004_both_are_known_and_the_folder_is_gone() {
    let kept = Kept::with(edits).await;
    let copy = kept.records().read_kept(CHAT).unwrap().unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    kept.records().keep(&copy).unwrap();
    kept.own.look().await;
    assert!(kept.is_removed().await);
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtlist_004_what_can_not_be_written_down_is_not_done() {
    let kept = Kept::with(edits).await;
    *kept.notes.1.lock().unwrap() = Some("copy_removed");
    let refused = kept.own.clear_kept(CHAT, "ada").await;
    assert!(matches!(
        refused,
        Err(NotCleared::Failed(AwayError::Unrecorded(_)))
    ));
    assert!(kept.folder.join("new.txt").exists());
    assert_eq!(kept.stands().await, [KEPT]);
    *kept.notes.1.lock().unwrap() = Some("copy_brought_back");
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert!(matches!(
        refused,
        Err(NotBroughtBack::Failed(AwayError::Unrecorded(_)))
    ));
    assert!(kept.is_removed().await);
    *kept.notes.1.lock().unwrap() = None;
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_wtlist_004_one_that_did_not_come_back_is_written_down() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let folders = kept.root.join("folders");
    let ours = kept.root.join("folders-before");
    std::fs::rename(&folders, &ours).unwrap();
    std::os::unix::fs::symlink(kept.root.join("nowhere/at-all"), &folders).unwrap();
    let last_three = || {
        let notes = kept.notes.0.lock().unwrap();
        let last = notes[notes.len() - 3..].iter();
        last.map(|note| (note.action.to_string(), note.initiator.clone()))
            .collect::<Vec<_>>()
    };
    let by = |action: &str, who: &str| (action.to_owned(), who.to_owned());
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert!(matches!(refused, Err(NotBroughtBack::Failed(_))));
    assert_eq!(
        last_three(),
        [
            by("copy_brought_back", "ada"),
            by("copy_removed", "ada"),
            by("copy_brought_back", "ada"),
        ]
    );
    assert!(kept.last_note().failure.is_some());
    assert_eq!(kept.removed().step, RemovedStep::IsClear);
    *kept.notes.1.lock().unwrap() = Some("copy_removed");
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert!(matches!(
        refused,
        Err(NotBroughtBack::Failed(AwayError::Unrecorded(_)))
    ));
    assert_eq!(kept.removed().step, RemovedStep::ComesBack);
    *kept.notes.1.lock().unwrap() = None;
    kept.own.look().await;
    let last = kept.last_note();
    assert_eq!((&*last.action, &*last.initiator), ("copy_removed", "nessa"));
    assert_eq!(kept.removed().step, RemovedStep::IsClear);
    std::fs::remove_file(&folders).unwrap();
    std::fs::rename(&ours, &folders).unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

struct NeverClear(FileCopyRecords);

impl CopyRecords for NeverClear {
    fn all(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.0.all()
    }
    fn read(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        self.0.read(chat)
    }
    fn save(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.0.save(copy)
    }
    fn remove(&self, chat: &str) -> Result<(), AwayError> {
        self.0.remove(chat)
    }
    fn keep(&self, copy: &OwnCopy) -> Result<(), AwayError> {
        self.0.keep(copy)
    }
    fn all_kept(&self) -> Result<(Vec<OwnCopy>, Vec<String>), AwayError> {
        self.0.all_kept()
    }
    fn read_kept(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        self.0.read_kept(chat)
    }
    fn remove_kept(&self, chat: &str) -> Result<(), AwayError> {
        self.0.remove_kept(chat)
    }
    fn all_removed(&self) -> Result<(Vec<RemovedCopy>, Vec<String>), AwayError> {
        self.0.all_removed()
    }
    fn read_removed(&self, chat: &str) -> Result<Option<RemovedCopy>, AwayError> {
        self.0.read_removed(chat)
    }
    fn save_removed(&self, removed: &RemovedCopy) -> Result<(), AwayError> {
        match removed.step {
            RemovedStep::IsClear => Err(AwayError::Files("not cleared".into())),
            _ => self.0.save_removed(removed),
        }
    }
    fn remove_removed(&self, chat: &str) -> Result<(), AwayError> {
        self.0.remove_removed(chat)
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_wtlist_004_what_is_cleared_later_is_written_down_once() {
    let kept = Kept::with(edits).await;
    let copy = kept.records().read_kept(CHAT).unwrap().unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let own = OwnCopies::new(
        kept.root.join("folders"),
        Arc::new(GitWorktrees::default()),
        Arc::new(NeverClear(kept.records())),
        kept.notes.clone(),
        sharing_in(&kept.root),
    );
    own.bind_chats(kept.chat.clone());
    let gone = || {
        let notes = kept.notes.0.lock().unwrap();
        let gone = notes.iter().filter(|note| note.action == "copy_removed");
        gone.map(|note| note.initiator.clone()).collect::<Vec<_>>()
    };
    let folders = kept.root.join("folders");
    let ours = kept.root.join("folders-before");
    std::fs::rename(&folders, &ours).unwrap();
    std::os::unix::fs::symlink(kept.root.join("nowhere/at-all"), &folders).unwrap();
    let refused = own.bring_back(CHAT, "ada").await;
    assert!(matches!(refused, Err(NotBroughtBack::Failed(_))));
    for _ in 0..2 {
        assert_eq!(gone(), ["ada", "ada"]);
        assert_eq!(kept.removed().step, RemovedStep::Clears);
        own.look().await;
    }
    std::fs::remove_file(&folders).unwrap();
    std::fs::rename(&ours, &folders).unwrap();

    *kept.notes.1.lock().unwrap() = Some("copy_brought_back");
    let refused = own.bring_back(CHAT, "ada").await;
    assert!(matches!(refused, Err(NotBroughtBack::Failed(_))));
    own.look().await;
    assert_eq!(gone(), ["ada", "ada"]);

    kept.records().keep(&copy).unwrap();
    let aside = kept.aside();
    if aside.exists() {
        std::fs::remove_dir_all(&aside).unwrap();
    }
    for _ in 0..2 {
        own.look().await;
        assert_eq!(gone(), ["ada", "ada", "nessa"]);
        assert_eq!(kept.removed().step, RemovedStep::Clears);
    }
}

#[tokio::test]
async fn spec_wtlist_004_one_that_went_back_is_written_down_later() {
    let kept = Kept::with(edits).await;
    *kept.notes.1.lock().unwrap() = Some("copy_brought_back");
    let copy = kept.records().read_kept(CHAT).unwrap().unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    removed.step = RemovedStep::Clears;
    kept.records().save_removed(&removed).unwrap();
    kept.records().keep(&copy).unwrap();
    let trees = GitWorktrees::default();
    let aside = kept.aside();
    let made = trees.make_saved(
        &kept.world.project,
        &aside,
        &removed.copy.folder,
        &removed.saved,
    );
    made.await.unwrap();
    for _ in 0..2 {
        kept.own.look().await;
        assert_eq!(kept.stands().await, [KEPT]);
        assert_eq!(kept.last_note().action, "copy_removed");
        assert_eq!(kept.records().read_removed(CHAT), Ok(Some(removed.clone())));
    }
    *kept.notes.1.lock().unwrap() = None;
    let project = &kept.world.project;
    let in_the_way = project.join(".git").join(format!("{REF}.lock"));
    std::fs::create_dir_all(in_the_way.parent().unwrap()).unwrap();
    std::fs::write(&in_the_way, "").unwrap();
    let notes = kept.notes.0.lock().unwrap().len();
    for _ in 0..2 {
        kept.own.look().await;
        assert_eq!(kept.last_note().action, "copy_brought_back");
        assert_eq!(kept.notes.0.lock().unwrap().len(), notes + 1);
        assert_eq!(kept.removed().step, RemovedStep::ComesBack);
    }
    std::fs::remove_file(&in_the_way).unwrap();
    kept.own.look().await;
    assert_eq!(kept.notes.0.lock().unwrap().len(), notes + 1);
    assert_eq!(kept.records().read_removed(CHAT), Ok(None));
}

#[tokio::test]
async fn spec_wtlist_004_a_project_that_is_gone() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let project = kept.world.project.clone();
    let aside = project.with_extension("aside");
    std::fs::rename(&project, &aside).unwrap();
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::NoProject));
    std::fs::create_dir(&project).unwrap();
    git(&project, &["init", "-q"]);
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::NoProject));
    assert!(kept.is_removed().await);
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::rename(&aside, &project).unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
}

#[tokio::test]
async fn spec_wtlist_004_the_chat_is_made_again() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let project = &kept.world.project;
    git(project, &["branch", "-q", "-D", BRANCH]);
    *kept.chat.0.lock().unwrap() = ThreadStands::Open;
    let refused = kept.own.start(asks_for(project)).await;
    assert!(matches!(refused, Err(NotStarted::Failed(_))));
    kept.own.look().await;
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtlist_001_what_comes_free() {
    let kept = Kept::with(|folder| {
        edits(folder);
        let store = folder.parent().unwrap().parent().unwrap().join("store");
        std::fs::write(&store, vec![2; 400_000]).unwrap();
        std::fs::hard_link(&store, folder.join("built/linked")).unwrap();
        std::fs::write(folder.join("built/one"), vec![3; 200_000]).unwrap();
        std::fs::hard_link(folder.join("built/one"), folder.join("built/two")).unwrap();
    })
    .await;
    let look = kept.own.look_into(CHAT).await.unwrap().unwrap();
    assert_eq!(look.held_by, None);
    let range = 300_000..400_000;
    assert!(range.contains(&look.frees_bytes), "{}", look.frees_bytes);
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    assert_eq!(kept.own.look_into(CHAT).await, Ok(None));
}

#[tokio::test]
async fn spec_wtlist_005_over_the_gateway() {
    let kept = Kept::with(edits).await;
    let area = WorktreeListArea {
        copies: kept.own.clone(),
    };
    let ada = owner(person("ada", "org"));
    let one = |stands: &str| {
        json!({
            "sessionId": CHAT,
            "project": kept.world.project.canonicalize().unwrap(),
            "branch": BRANCH,
            "folder": kept.folder,
            "stands": stands,
        })
    };
    let listed = ask::<WorktreesList>(&area, &ada, json!({})).await.unwrap();
    assert_eq!(
        listed,
        json!({ "items": [one("kept")], "truncated": false })
    );
    let chat = json!({ "sessionId": CHAT });
    let contents = ask::<WorktreesGetContents>(&area, &ada, chat.clone());
    assert!(contents.await.unwrap()["freesBytes"].as_u64().unwrap() > 100_000);
    let asks = json!({ "requestId": "one", "sessionId": CHAT });
    let outcome = |outcome: &str| Ok(json!({ "outcome": outcome }));
    let removes = || ask::<WorktreesRemove>(&area, &ada, asks.clone());
    let restores = || ask::<WorktreesRestore>(&area, &ada, asks.clone());
    assert_eq!(removes().await, outcome("done"));
    assert_eq!(removes().await, outcome("not_kept"));
    let contents = ask::<WorktreesGetContents>(&area, &ada, chat).await;
    assert_eq!(contents, Ok(json!({})));
    let mut listed = ask::<WorktreesList>(&area, &ada, json!({})).await.unwrap();
    let at = listed["items"][0]
        .as_object_mut()
        .unwrap()
        .remove("removedAtMs");
    assert!(at.unwrap().as_u64().unwrap() > 0);
    assert_eq!(listed["items"], json!([one("removed")]));
    assert_eq!(restores().await, outcome("done"));
    assert_eq!(restores().await, outcome("not_removed"));
    let odd = json!({ "requestId": "one", "sessionId": "../elsewhere" });
    let refused = ask::<WorktreesRemove>(&area, &ada, odd).await.unwrap_err();
    assert_eq!(refused.1, "invalid_request");
    assert_eq!(
        kept.notes.0.lock().unwrap().last().unwrap().initiator,
        "ada"
    );
}
