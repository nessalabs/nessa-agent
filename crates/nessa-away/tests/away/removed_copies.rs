use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, CopyRecords, CopyStands, HeldWork, KeepsRemoved, NotBroughtBack, NotCleared,
        NotStarted, OwnCopies, StartsFrom, ThreadStands,
    },
    domain::{AwayError, RemovedCopy},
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

const CHAT: &str = "99999999-2222-4333-8444-555555555555";
const BRANCH: &str = "nessa/chat-99999999-2222-4333-8444-555555555555";
const REF: &str = "refs/nessa/removed/99999999-2222-4333-8444-555555555555";

struct Kept {
    world: World,
    root: PathBuf,
    folder: PathBuf,
    notes: Arc<Notes>,
    chat: Arc<Standing>,
    own: Arc<OwnCopies>,
}

impl Kept {
    async fn with(work: impl Fn(&Path)) -> Self {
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
        assert_eq!(own.list().unwrap()[0].stands, CopyStands::Used);
        work(&folder);
        *chat.0.lock().unwrap() = ThreadStands::Deleted;
        own.look().await;
        assert_eq!(own.list().unwrap()[0].stands, CopyStands::Kept);
        Self {
            world,
            root,
            folder,
            notes,
            chat,
            own,
        }
    }

    fn records(&self) -> FileCopyRecords {
        FileCopyRecords::new(self.root.join("records"))
    }

    fn stands(&self) -> Vec<CopyStands> {
        let listed = self.own.list().unwrap();
        listed.into_iter().map(|one| one.stands).collect()
    }

    fn is_removed(&self) -> bool {
        matches!(self.stands()[..], [CopyStands::Removed { .. }]) && !self.folder.exists()
    }

    fn removed(&self) -> RemovedCopy {
        self.records().read_removed(CHAT).unwrap().unwrap()
    }
}

fn asks_for(project: &Path) -> AskForStart {
    AskForStart {
        chat: CHAT.into(),
        folder: Some(project.to_owned()),
        base: Some(StartsFrom::Branch {
            branch: "main".into(),
            own_copy: true,
        }),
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
    assert!(kept.is_removed());
    assert!(!git(&kept.world.project, &["worktree", "list"]).contains(CHAT));
    kept.own.look().await;
    assert!(kept.is_removed());
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(kept.stands(), [CopyStands::Kept]);
    let folder = &kept.folder;
    assert_eq!(git(folder, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(folder, &["branch", "--show-current"]), BRANCH);
    assert_eq!(
        status(folder),
        " M app/a.txt\n?? link\n?? new.txt\n?? run.sh"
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
        assert_eq!(kept.stands(), [CopyStands::Kept]);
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
    assert_eq!(kept.stands(), []);
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::NotRemoved));
    git(&kept.world.project, &["worktree", "prune"]);
    git(&kept.world.project, &["branch", "-q", "-D", BRANCH]);
    kept.own.start(asks_for(&kept.world.project)).await.unwrap();
    let refused = kept.own.clear_kept(CHAT, "ada").await;
    assert_eq!(refused, Err(NotCleared::NotKept));
    assert_eq!(kept.stands(), [CopyStands::Used]);
}

#[tokio::test]
async fn spec_wtlist_004_nessa_stopped_before_the_folder_went() {
    let kept = Kept::with(edits).await;
    let copy = kept.records().read_kept(CHAT).unwrap().unwrap();
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    git(
        &kept.world.project,
        &["update-ref", REF, &removed.saved.commit],
    );
    removed.is_clear = false;
    kept.records().save_removed(&removed).unwrap();
    std::fs::write(kept.folder.join("app/a.txt"), "later\n").unwrap();
    kept.own.look().await;
    assert_eq!(kept.stands(), [CopyStands::Kept]);
    let there = std::fs::read_to_string(kept.folder.join("app/a.txt")).unwrap();
    assert_eq!(there, "later\n");
    assert_eq!(kept.records().read_removed(CHAT), Ok(None));
    assert_eq!(kept.records().read_kept(CHAT), Ok(Some(copy)));
}

#[tokio::test]
async fn spec_wtlist_004_nessa_stopped_while_the_folder_went_or_came() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    removed.is_clear = false;
    kept.records().save_removed(&removed).unwrap();
    let trees = GitWorktrees::default();
    let project = &kept.world.project;
    let made = trees.make_saved(project, &kept.folder, BRANCH, &removed.saved);
    made.await.unwrap();
    std::fs::remove_file(kept.folder.join("new.txt")).unwrap();
    kept.own.look().await;
    assert!(kept.is_removed() && kept.removed().is_clear);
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
    assert!(kept.is_removed());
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
    assert_eq!(kept.stands(), [CopyStands::Kept]);
    *kept.notes.1.lock().unwrap() = Some("copy_brought_back");
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert!(matches!(
        refused,
        Err(NotBroughtBack::Failed(AwayError::Unrecorded(_)))
    ));
    assert!(kept.is_removed());
    *kept.notes.1.lock().unwrap() = None;
    kept.own.bring_back(CHAT, "ada").await.unwrap();
    assert!(kept.folder.join("new.txt").exists());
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
    assert!(kept.is_removed());
    std::fs::remove_dir_all(&project).unwrap();
    std::fs::rename(&aside, &project).unwrap();
    kept.own.bring_back(CHAT, "ada").await.unwrap();
}

#[tokio::test]
async fn spec_wtlist_004_a_chat_that_has_the_folder() {
    let kept = Kept::with(edits).await;
    kept.own.clear_kept(CHAT, "ada").await.unwrap();
    let mut removed = kept.removed();
    removed.is_clear = false;
    let project = &kept.world.project;
    let refused = kept.own.start(asks_for(project)).await;
    assert!(matches!(refused, Err(NotStarted::Failed(_))));
    kept.records().save_removed(&removed).unwrap();
    git(project, &["branch", "-q", "-D", BRANCH]);
    *kept.chat.0.lock().unwrap() = ThreadStands::Open;
    kept.own.start(asks_for(project)).await.unwrap();
    let refused = kept.own.bring_back(CHAT, "ada").await;
    assert_eq!(refused, Err(NotBroughtBack::Failed(AwayError::AtWork)));
    kept.own.look().await;
    assert!(kept.folder.join("app/a.txt").exists());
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
            "chat": CHAT,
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
    let chat = json!({ "chat": CHAT });
    let contents = ask::<WorktreesGetContents>(&area, &ada, chat.clone());
    assert!(contents.await.unwrap()["freesBytes"].as_u64().unwrap() > 100_000);
    let asks = json!({ "requestId": "one", "chat": CHAT });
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
    let odd = json!({ "requestId": "one", "chat": "../elsewhere" });
    let refused = ask::<WorktreesRemove>(&area, &ada, odd).await.unwrap_err();
    assert_eq!(refused.1, "invalid_request");
    assert_eq!(
        kept.notes.0.lock().unwrap().last().unwrap().initiator,
        "ada"
    );
}
