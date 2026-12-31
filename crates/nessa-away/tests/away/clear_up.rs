use crate::{
    removed_copies::{asks_for, Kept, CHAT},
    support::*,
};
use nessa_away::{
    application::{
        AskForStart, CopyRecords, CopyStands, GatewayChoice, OwnCopies, SavedChoice, StartsFrom,
        ThreadStands, QUIET_FOR_MS,
    },
    domain::{AwayError, OwnCopy},
    infrastructure::{FileCopyRecords, GitWorktrees},
    presentation::WorktreeSettingsArea,
};
use nessa_contract_machines::methods::{WorktreesGetSettings, WorktreesSetSettings};
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_timer::clock;
use serde_json::json;
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, UNIX_EPOCH},
};

const HOUR: u64 = 60 * 60 * 1000;
const OLD: u64 = QUIET_FOR_MS + HOUR;

fn ago(ms: u64) -> u64 {
    let now = clock::wall_now().duration_since(UNIX_EPOCH).unwrap();
    u64::try_from(now.as_millis()).unwrap() - ms
}

fn changed(place: &Path, at_ms: u64) {
    let at = UNIX_EPOCH + Duration::from_millis(at_ms);
    File::open(place).unwrap().set_modified(at).unwrap();
}

fn all_changed(folder: &Path, at_ms: u64) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all_changed(&path, at_ms);
        } else {
            changed(&path, at_ms);
        }
    }
    changed(folder, at_ms);
}

fn edits(folder: &Path) {
    std::fs::write(folder.join("app/a.txt"), "edited\n").unwrap();
    std::fs::write(folder.join("new.txt"), "new\n").unwrap();
    std::fs::create_dir(folder.join("built")).unwrap();
    std::fs::write(folder.join("built/log"), "one\n").unwrap();
}

impl Kept {
    fn kept(&self) -> OwnCopy {
        self.records().read_kept(CHAT).unwrap().unwrap()
    }

    fn counts_from(&self, since: Option<u64>) {
        let kept = OwnCopy {
            quiet_since_ms: since,
            ..self.kept()
        };
        self.records().keep(&kept).unwrap();
    }

    fn is_old(&self) {
        all_changed(&self.folder, ago(OLD));
        self.counts_from(Some(ago(OLD)));
    }

    async fn clearing(work: impl Fn(&Path)) -> Self {
        let kept = Self::with(work).await;
        kept.own.bind_clearing_up(clearing_in(&kept.root));
        kept
    }

    fn removals(&self) -> usize {
        let notes = self.notes.0.lock().unwrap();
        notes
            .iter()
            .filter(|it| it.action == "copy_removed")
            .count()
    }
}

fn is_since(kept: &Kept, at_ms: u64) -> bool {
    let since = kept.kept().quiet_since_ms;
    since.is_some_and(|since| since.abs_diff(at_ms) < HOUR)
}

#[tokio::test]
async fn spec_wtclear_001_a_week_without_a_change() {
    let kept = Kept::clearing(edits).await;
    kept.is_old();
    kept.own.look().await;
    assert!(kept.is_removed().await);
    let note = kept.last_note();
    assert_eq!((&*note.action, &*note.initiator), ("copy_removed", "nessa"));
    assert!(note.cause.contains("for a week"));
    assert_eq!(note.failure, None);

    kept.own.bring_back(CHAT, "Ada").await.unwrap();
    assert_eq!(kept.reads("app/a.txt"), "edited\n");
    assert_eq!(kept.reads("new.txt"), "new\n");
}

#[tokio::test]
async fn spec_wtclear_001_a_change_starts_the_week_again() {
    let kept = Kept::clearing(edits).await;
    for name in ["app/a.txt", "built/log", "built", "app"] {
        kept.is_old();
        let day = 24 * HOUR;
        changed(&kept.folder.join(name), ago(day));
        kept.own.look().await;
        assert!(!kept.is_removed().await, "{name}");
        assert!(is_since(&kept, ago(day)), "{name}");
    }
    assert_eq!(kept.removals(), 0);
    kept.is_old();
    changed(&kept.folder.join("new.txt"), ago(0) + 10 * QUIET_FOR_MS);
    kept.own.look().await;
    assert!(is_since(&kept, ago(0)));
}

#[tokio::test]
async fn spec_wtclear_001_one_a_chat_uses_stays() {
    let world = World::new();
    let root = world.dir.path().canonicalize().unwrap().join("own");
    let records = Arc::new(FileCopyRecords::new(root.join("records")));
    let own = OwnCopies::new(
        root.join("folders"),
        Arc::new(GitWorktrees::default()),
        records.clone(),
        Arc::new(Notes::default()),
        sharing_in(&root),
    );
    own.bind_chats(Arc::new(Standing(Mutex::new(ThreadStands::Open))));
    own.bind_clearing_up(clearing_in(&root));
    own.start(AskForStart {
        chat: CHAT.into(),
        folder: Some(world.project.clone()),
        base: Some(StartsFrom::Branch {
            branch: "main".into(),
            own_copy: true,
        }),
        about: None,
        who: "Ada".into(),
    })
    .await
    .unwrap();
    let folder = root.join("folders").join(CHAT);
    edits(&folder);
    all_changed(&folder, ago(OLD));
    let used = records.read(CHAT).unwrap().unwrap();
    let old = OwnCopy {
        quiet_since_ms: Some(ago(OLD)),
        ..used
    };
    records.save(&old).unwrap();
    own.look().await;
    assert!(folder.join("new.txt").exists());
    assert_eq!(own.list().await.unwrap()[0].stands, CopyStands::Used);
}

fn used_by(kept: &Kept, used: impl Fn() -> Vec<PathBuf> + Send + Sync + 'static) -> OwnCopies {
    let own = OwnCopies::new(
        kept.root.join("folders"),
        Arc::new(GitWorktrees::default()),
        Arc::new(kept.records()),
        kept.notes.clone(),
        sharing_in(&kept.root),
    );
    own.bind_chats(Arc::new(Used(ThreadStands::Open, used)));
    own.bind_clearing_up(clearing_in(&kept.root));
    own
}

#[tokio::test]
async fn spec_wtclear_001_one_a_project_is_in_stays() {
    let kept = Kept::clearing(edits).await;
    let linked = kept.root.join("linked");
    std::os::unix::fs::symlink(&kept.folder, &linked).unwrap();
    let inside = [
        kept.folder.clone(),
        kept.folder.join("app"),
        linked.join("app"),
    ];
    for used in inside {
        kept.is_old();
        let own = used_by(&kept, move || vec![used.clone()]);
        own.look().await;
        assert!(!kept.is_removed().await);
        assert!(is_since(&kept, ago(0)));
    }
    assert_eq!(kept.removals(), 0);

    kept.is_old();
    let beside = PathBuf::from(format!("{}-2", kept.folder.display()));
    let above = kept.root.join("folders");
    let own = used_by(&kept, move || vec![beside.clone(), above.clone()]);
    own.look().await;
    assert!(kept.is_removed().await);
}

#[tokio::test]
async fn spec_wtclear_001_one_made_from_a_kept_one() {
    const OTHER: &str = "11111111-2222-4333-8444-555555555555";
    let kept = Kept::clearing(edits).await;
    let own = used_by(&kept, Vec::new);
    own.start(AskForStart {
        chat: OTHER.into(),
        ..asks_for(&kept.folder)
    })
    .await
    .unwrap();
    let other = kept.records().read(OTHER).unwrap().unwrap();
    assert_eq!(other.project, kept.world.project.canonicalize().unwrap());
    assert_eq!(other.begun_in.as_ref(), Some(&kept.folder));
    kept.is_old();
    own.look().await;
    assert!(kept.folder.join("new.txt").exists());

    kept.records().remove(OTHER).unwrap();
    kept.is_old();
    own.look().await;
    assert!(kept.is_removed().await);
}

#[tokio::test]
async fn spec_wtclear_001_a_change_while_it_is_saved() {
    let kept = Kept::clearing(edits).await;
    let aside = kept.aside();
    let own = used_by(&kept, move || {
        if aside.exists() {
            std::fs::write(aside.join("built/log"), "two\n").unwrap();
        }
        Vec::new()
    });
    kept.is_old();
    own.look().await;
    assert_eq!(kept.reads("built/log"), "two\n");
    assert!(is_since(&kept, ago(0)));
    let note = kept.last_note();
    assert_eq!((&*note.action, &*note.initiator), ("copy_removed", "nessa"));
    assert!(note.failure.unwrap().contains("while it was being removed"));

    kept.is_old();
    let (aside, folder) = (kept.aside(), kept.folder.clone());
    let own = used_by(&kept, move || match aside.exists() {
        true => vec![folder.join("app")],
        false => Vec::new(),
    });
    own.look().await;
    assert!(!kept.is_removed().await);
    assert!(is_since(&kept, ago(0)));
}

#[tokio::test]
async fn spec_wtclear_002_one_that_came_back_has_a_new_week() {
    let kept = Kept::clearing(edits).await;
    kept.counts_from(None);
    all_changed(&kept.folder, ago(OLD));
    kept.own.look().await;
    assert!(is_since(&kept, ago(0)));
    let goes = CopyStands::Kept {
        goes_at_ms: kept.kept().quiet_since_ms.map(|at| at + QUIET_FOR_MS),
    };
    assert_eq!(kept.stands().await, [goes]);

    kept.is_old();
    kept.own.look().await;
    assert!(kept.is_removed().await);
    kept.own.bring_back(CHAT, "Ada").await.unwrap();
    assert_eq!(kept.kept().quiet_since_ms, None);
    all_changed(&kept.folder, ago(OLD));
    kept.own.look().await;
    kept.own.look().await;
    assert!(is_since(&kept, ago(0)));
    assert_eq!(kept.removals(), 1);
}

#[tokio::test]
async fn spec_wtclear_002_a_clock_that_went_back() {
    let kept = Kept::clearing(edits).await;
    all_changed(&kept.folder, ago(OLD));
    kept.counts_from(Some(ago(0) + 10 * QUIET_FOR_MS));
    kept.own.look().await;
    assert!(is_since(&kept, ago(0)));
    assert_eq!(kept.removals(), 0);
}

#[tokio::test]
async fn spec_wtclear_003_what_can_not_be_saved_is_tried_again_later() {
    let kept = Kept::clearing(|folder| {
        edits(folder);
        let inside = folder.join("inside");
        std::fs::create_dir(&inside).unwrap();
        git(&inside, &["init", "-q"]);
    })
    .await;
    kept.is_old();
    kept.own.look().await;
    kept.own.look().await;
    assert!(!kept.is_removed().await);
    assert_eq!(kept.removals(), 1);
    let note = kept.last_note();
    assert_eq!(&*note.initiator, "nessa");
    assert_eq!(note.before, note.after);
    assert!(note.failure.is_some());
    assert!(is_since(&kept, ago(0)));

    std::fs::remove_dir_all(kept.folder.join("inside")).unwrap();
    kept.is_old();
    kept.own.look().await;
    assert!(kept.is_removed().await);
}

#[tokio::test]
async fn spec_wtclear_004_on_until_turned_off() {
    let kept = Kept::with(edits).await;
    let choice = clearing_in(&kept.root);
    assert_eq!(choice.is_on(), Ok(true));
    choice.change(false, "Ada").unwrap();
    assert_eq!(clearing_in(&kept.root).is_on(), Ok(false));
    assert_eq!(sharing_in(&kept.root).is_on(), Ok(true));
    kept.own.bind_clearing_up(choice.clone());
    kept.is_old();
    kept.own.look().await;
    assert_eq!(kept.removals(), 0);
    let stays = CopyStands::Kept { goes_at_ms: None };
    assert_eq!(kept.stands().await, [stays]);
    choice.change(true, "Ada").unwrap();
    kept.own.look().await;
    assert!(kept.is_removed().await);
}

struct Torn;

impl SavedChoice for Torn {
    fn read(&self) -> Result<Option<bool>, AwayError> {
        Err(AwayError::Record("torn".into()))
    }

    fn save(&self, _: bool) -> Result<(), AwayError> {
        Err(AwayError::Record("torn".into()))
    }
}

#[tokio::test]
async fn spec_wtclear_004_a_choice_that_can_not_be_read() {
    let kept = Kept::with(edits).await;
    let choice = GatewayChoice::clears_up(Arc::new(Torn), kept.notes.clone());
    kept.own.bind_clearing_up(Arc::new(choice));
    kept.is_old();
    kept.own.look().await;
    assert_eq!(kept.removals(), 0);
    assert!(kept.folder.join("new.txt").exists());
}

#[tokio::test]
async fn spec_wtclear_004_both_choices_over_the_gateway() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("own");
    let notes = Arc::new(Notes::default());
    let area = WorktreeSettingsArea {
        sharing: sharing_in(&root),
        clearing: nessa_away::infrastructure::clears_up(&root, notes.clone()),
        setups: setups_in(dir.path(), notes.clone()),
    };
    let ada = owner(person("ada", "org"));
    let sets = |change: serde_json::Value| ask::<WorktreesSetSettings>(&area, &ada, change);
    let stand = |shares: bool, clears: bool| json!({ "shareDiskSpace": shares, "clearOldWorktrees": clears });
    let off = json!({ "requestId": "one", "clearOldWorktrees": false });
    assert_eq!(sets(off).await, Ok(stand(true, false)));
    let noted = notes.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        (&*noted.action, &*noted.initiator),
        ("clearing_up_changed", "ada")
    );
    assert_eq!(
        (&*noted.before, &*noted.after),
        ("clears up old worktrees", "leaves old worktrees")
    );
    assert_eq!(
        sets(json!({ "requestId": "two" })).await,
        Ok(stand(true, false))
    );

    *notes.1.lock().unwrap() = Some("clearing_up_changed");
    let one = json!({ "requestId": "three", "clearOldWorktrees": true });
    assert_eq!(sets(one).await.unwrap_err().0, Happened::Nothing);
    let both = json!({ "requestId": "four", "shareDiskSpace": false, "clearOldWorktrees": true });
    assert_eq!(sets(both).await.unwrap_err().0, Happened::Unknown);
    let now = ask::<WorktreesGetSettings>(&area, &ada, json!({})).await;
    assert_eq!(now, Ok(stand(false, false)));
}
