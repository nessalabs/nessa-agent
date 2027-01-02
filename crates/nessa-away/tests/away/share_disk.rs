use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, Filling, GatewayChoice, OwnCopies, SavedChoice, StartsFrom, ThreadStands,
        Worktrees,
    },
    domain::AwayError,
    infrastructure::{FileChoice, FileCopyRecords, GitWorktrees, ShareFile},
    presentation::WorktreeSettingsArea,
};
use nessa_contract_machines::methods::{WorktreesGetSettings, WorktreesSetSettings};
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_timer::clock;
use serde_json::json;
use std::{
    fs::File,
    io::{Error, ErrorKind},
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

const SHARES: Filling = Filling {
    longest: None,
    shares: true,
};

fn copies(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
    let mut from = from;
    let mode = if runs { 0o755 } else { 0o644 };
    let mut new = File::create_new(to)?;
    std::io::copy(&mut from, &mut new)?;
    new.set_permissions(std::fs::Permissions::from_mode(mode))
}

fn marks(_: &File, to: &Path, _: bool) -> std::io::Result<()> {
    std::fs::write(to.with_extension("shared"), "")?;
    Err(ErrorKind::AlreadyExists.into())
}

fn can_not(_: &File, _: &Path, _: bool) -> std::io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

fn commit(world: &World) {
    git(&world.project, &["add", "-A"]);
    git(&world.project, &["commit", "-qm", "More"]);
}

async fn makes(world: &World, share: ShareFile, from: &str, how: Filling) -> PathBuf {
    let name = format!("made-{}", from.len() + usize::from(how.shares) * 100);
    let folder = world.dir.path().join("made").join(&name);
    let trees = GitWorktrees::default().sharing_by(share);
    let made = trees.make_from(&world.project, &folder, &name, from, how);
    made.await.unwrap();
    assert_eq!(git(&folder, &["status", "--porcelain"]), "");
    folder
}

fn listed(folder: &Path) -> Vec<(PathBuf, u32, Vec<u8>)> {
    let mut all = Vec::new();
    let mut left = vec![folder.to_owned()];
    while let Some(at) = left.pop() {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            let known = path.symlink_metadata().unwrap();
            let holds = if known.is_symlink() {
                let to = std::fs::read_link(&path).unwrap();
                to.into_os_string().into_encoded_bytes()
            } else if known.is_dir() {
                left.push(path);
                continue;
            } else if path == folder.join(".git") {
                continue;
            } else {
                std::fs::read(&path).unwrap()
            };
            let name = path.strip_prefix(folder).unwrap().to_owned();
            all.push((name, known.permissions().mode() & 0o777, holds));
        }
    }
    all.sort();
    all
}

#[tokio::test]
async fn spec_sharedisk_001_only_the_same_files_are_shared() {
    let world = World::new();
    std::fs::write(world.project.join("app/other.txt"), "main\n").unwrap();
    symlink("a.txt", world.project.join("app/link.txt")).unwrap();
    commit(&world);
    git(&world.project, &["branch", "before"]);
    std::fs::write(world.project.join("app/other.txt"), "changed\n").unwrap();
    commit(&world);
    let folder = world.dir.path().join("made/one");
    let trees = GitWorktrees::default().sharing_by(marks);
    let made = trees.make_from(&world.project, &folder, "made", "before", SHARES);
    made.await.unwrap();
    let marked = |name: &str| folder.join(name).with_extension("shared").exists();
    assert!(marked("app/a.txt"));
    assert!(!marked("app/other.txt"));
    assert!(!marked("app/link.txt"));
}

#[tokio::test]
async fn spec_sharedisk_001_a_change_stays_on_its_side() {
    let world = World::new();
    let folder = world.dir.path().join("made/one");
    let trees = GitWorktrees::default();
    let made = trees.make_from(&world.project, &folder, "made", "main", SHARES);
    made.await.unwrap();
    let here = world.project.join("app/a.txt");
    let there = folder.join("app/a.txt");
    let before = std::fs::read(&here).unwrap();
    assert_eq!(std::fs::read(&there).unwrap(), before);
    std::fs::write(&there, "the chat\n").unwrap();
    assert_eq!(std::fs::read(&here).unwrap(), before);
    std::fs::write(&here, "the person\n").unwrap();
    assert_eq!(std::fs::read(&there).unwrap(), b"the chat\n");
}

#[tokio::test]
async fn spec_sharedisk_002_whatever_the_folder_holds() {
    let world = World::new();
    let at = |name: &str| world.project.join(name);
    for name in [
        "edited", "gone", "a folder", "linked", "locked", "runs", "plain", "in/x",
    ] {
        std::fs::create_dir_all(at(name).parent().unwrap()).unwrap();
        std::fs::write(at(name), format!("{name}\n")).unwrap();
    }
    let may = |name: &str, mode| {
        std::fs::set_permissions(at(name), std::fs::Permissions::from_mode(mode)).unwrap();
    };
    may("runs", 0o755);
    symlink("plain", at("a link")).unwrap();
    commit(&world);
    let apart = makes(&world, copies, "main", Filling::default()).await;

    std::fs::write(at("edited"), "EDITED\n").unwrap();
    std::fs::remove_file(at("gone")).unwrap();
    std::fs::remove_file(at("a folder")).unwrap();
    std::fs::create_dir(at("a folder")).unwrap();
    std::fs::remove_file(at("linked")).unwrap();
    symlink("plain", at("linked")).unwrap();
    std::fs::remove_dir_all(at("in")).unwrap();
    symlink(world.dir.path(), at("in")).unwrap();
    std::fs::write(world.dir.path().join("x"), "outside\n").unwrap();
    may("locked", 0o444);
    may("runs", 0o644);
    may("plain", 0o755);
    let shared = makes(&world, copies, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
}

#[tokio::test]
async fn spec_sharedisk_002_files_git_changes_on_the_way() {
    let world = World::new();
    let write = |name: &str, text: &str| std::fs::write(world.project.join(name), text).unwrap();
    let config = |name: &str, value: &str| git(&world.project, &["config", name, value]);
    config("filter.loud.clean", "tr A-Z a-z");
    config("filter.loud.smudge", "tr a-z A-Z");
    let rules = "* text=auto\n*.loud filter=loud\n*.id ident\n*.bat eol=crlf\n*.wide working-tree-encoding=UTF-16LE\n";
    write(".gitattributes", rules);
    for name in ["plain", "ends.sh", "a.loud", "an.id", "a.bat"] {
        write(name, "one $Id$\ntwo\n");
    }
    write("a.wide", "o\0n\0e\0");
    git(&world.project, &["add", "--renormalize", "."]);
    commit(&world);
    write("ends.sh", "one $Id$\r\ntwo\r\n");
    write("a.loud", "one $id$\ntwo\n");
    git(&world.project, &["add", "-A"]);
    assert_eq!(git(&world.project, &["status", "--porcelain"]), "");
    let apart = makes(&world, copies, "main", Filling::default()).await;
    assert_eq!(
        std::fs::read(apart.join("ends.sh")).unwrap(),
        b"one $Id$\ntwo\n"
    );
    let shared = makes(&world, copies, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
}

#[tokio::test]
async fn spec_sharedisk_002_a_repository_that_asks_for_other_line_ends() {
    let world = World::new();
    std::fs::write(world.project.join(".gitattributes"), "* text=auto\n").unwrap();
    commit(&world);
    git(&world.project, &["config", "core.autocrlf", "true"]);
    let apart = makes(&world, copies, "main", Filling::default()).await;
    let shared = makes(&world, copies, "main", SHARES).await;
    assert_eq!(std::fs::read(shared.join("app/a.txt")).unwrap(), b"one\r\n");
    assert_eq!(listed(&shared), listed(&apart));
}

#[tokio::test]
async fn spec_sharedisk_002_a_repository_that_ignores_what_may_run() {
    let world = World::new();
    let runs = world.project.join("runs");
    std::fs::write(&runs, "runs\n").unwrap();
    std::fs::set_permissions(&runs, std::fs::Permissions::from_mode(0o755)).unwrap();
    commit(&world);
    git(&world.project, &["config", "core.fileMode", "false"]);
    std::fs::set_permissions(&runs, std::fs::Permissions::from_mode(0o644)).unwrap();
    let apart = makes(&world, copies, "main", Filling::default()).await;
    let shared = makes(&world, copies, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
}

#[tokio::test]
async fn spec_sharedisk_002_another_branch_than_the_folder_is_on() {
    let world = World::new();
    git(&world.project, &["checkout", "-qb", "another"]);
    std::fs::write(world.project.join("app/a.txt"), "another\n").unwrap();
    std::fs::write(world.project.join("only-here"), "another\n").unwrap();
    commit(&world);
    let apart = makes(&world, copies, "main", Filling::default()).await;
    let shared = makes(&world, copies, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
    assert!(!shared.join("only-here").exists());
}

#[tokio::test]
async fn spec_sharedisk_003_a_disk_that_can_not_share() {
    let world = World::new();
    let apart = makes(&world, can_not, "main", Filling::default()).await;
    let shared = makes(&world, can_not, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
}

#[tokio::test]
async fn spec_sharedisk_003_a_disk_that_stops_sharing() {
    static TRIED: AtomicUsize = AtomicUsize::new(0);
    fn once(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
        match TRIED.fetch_add(1, Ordering::Relaxed) {
            0 => copies(from, to, runs),
            _ => Err(Error::from(ErrorKind::StorageFull)),
        }
    }
    let world = World::new();
    for name in ["one", "two", "three"] {
        std::fs::write(world.project.join(name), name).unwrap();
    }
    commit(&world);
    let apart = makes(&world, once, "main", Filling::default()).await;
    let shared = makes(&world, once, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
    assert_eq!(TRIED.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn spec_sharedisk_003_one_file_that_can_not_be_shared() {
    static SHARED: AtomicUsize = AtomicUsize::new(0);
    fn all_but_one(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
        if to.ends_with(".gitignore") {
            return Err(ErrorKind::InvalidInput.into());
        }
        SHARED.fetch_add(1, Ordering::Relaxed);
        copies(from, to, runs)
    }
    let world = World::new();
    std::fs::write(world.project.join("Icon\r"), "drawn\n").unwrap();
    commit(&world);
    let apart = makes(&world, all_but_one, "main", Filling::default()).await;
    let shared = makes(&world, all_but_one, "main", SHARES).await;
    assert_eq!(listed(&shared), listed(&apart));
    assert_eq!(SHARED.load(Ordering::Relaxed), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_sharedisk_004_nothing_comes_back() {
    static LANDED: AtomicUsize = AtomicUsize::new(0);
    fn slowly(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
        std::thread::sleep(Duration::from_millis(1_500));
        copies(from, to, runs)?;
        LANDED.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
    let world = World::new();
    for name in ["one", "two", "three"] {
        std::fs::write(world.project.join(name), name).unwrap();
    }
    commit(&world);
    let folder = world.dir.path().join("made/one");
    let trees = GitWorktrees::default().sharing_by(slowly);
    let how = Filling {
        longest: Some(Duration::from_secs(1)),
        shares: true,
    };
    let made = trees.make_from(&world.project, &folder, "made", "main", how);
    assert!(made.await.is_err());
    let landed = LANDED.load(Ordering::Relaxed);
    assert_eq!(landed, 1);
    trees.undo(&world.project, &folder, "made").await.unwrap();
    clock::sleep(Duration::from_secs(2)).await;
    assert_eq!(LANDED.load(Ordering::Relaxed), landed);
    assert!(!folder.exists());
}

#[tokio::test]
async fn spec_sharedisk_005_on_until_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let sharing = sharing_in(&dir.path().join("own"));
    assert_eq!(sharing.is_on(), Ok(true));
    sharing.change(false, "Ada").unwrap();
    assert_eq!(sharing.is_on(), Ok(false));
    let after_a_restart = sharing_in(&dir.path().join("own"));
    assert_eq!(after_a_restart.is_on(), Ok(false));
    after_a_restart.change(true, "Ada").unwrap();
    assert_eq!(sharing.is_on(), Ok(true));
}

struct Keeps {
    kept: Mutex<Result<Option<bool>, AwayError>>,
    keeps: bool,
    fails: bool,
}

impl SavedChoice for Keeps {
    fn read(&self) -> Result<Option<bool>, AwayError> {
        self.kept.lock().unwrap().clone()
    }

    fn save(&self, is_on: bool) -> Result<(), AwayError> {
        if self.keeps {
            *self.kept.lock().unwrap() = Ok(Some(is_on));
        }
        if self.fails {
            return Err(AwayError::Record("full".into()));
        }
        Ok(())
    }
}

#[tokio::test]
async fn spec_sharedisk_005_each_change_is_written_down() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Arc::new(Notes::default());
    let kept = || Arc::new(FileChoice::shares_disk_space(&dir.path().join("own")));
    let sharing = GatewayChoice::shares_disk_space(kept(), notes.clone());
    sharing.change(true, "Ada").unwrap();
    assert!(notes.0.lock().unwrap().is_empty());
    sharing.change(false, "Ada").unwrap();
    let noted = notes.0.lock().unwrap().clone();
    let [event] = &noted[..] else {
        panic!("one change is written down once")
    };
    assert_eq!(event.action, "disk_sharing_changed");
    assert_eq!(
        (&*event.before, &*event.after),
        ("shares disk space", "keeps files apart")
    );
    assert_eq!(event.initiator, "Ada");
    assert_eq!(event.failure, None);

    *notes.1.lock().unwrap() = Some("disk_sharing_changed");
    assert!(sharing.change(true, "Ada").is_err());
    assert_eq!(sharing.is_on(), Ok(false));
    *notes.1.lock().unwrap() = None;

    for (keeps, after) in [(false, "shares disk space"), (true, "keeps files apart")] {
        let full = Keeps {
            kept: Mutex::new(Ok(None)),
            keeps,
            fails: true,
        };
        let sharing = GatewayChoice::shares_disk_space(Arc::new(full), notes.clone());
        assert!(sharing.change(false, "Ada").is_err());
        assert_eq!(sharing.is_on(), Ok(!keeps));
        let noted = notes.0.lock().unwrap().last().cloned().unwrap();
        assert_eq!(
            (&*noted.before, &*noted.after),
            ("shares disk space", after)
        );
        assert!(noted.failure.is_some());
    }
}

#[tokio::test]
async fn spec_sharedisk_005_a_choice_that_can_not_be_read() {
    let world = World::new();
    let root = world.dir.path().canonicalize().unwrap().join("own");
    let choice = Arc::new(Keeps {
        kept: Mutex::new(Err(AwayError::Record("torn".into()))),
        keeps: true,
        fails: false,
    });
    let sharing = Arc::new(GatewayChoice::shares_disk_space(
        choice,
        Arc::new(Notes::default()),
    ));
    let own = OwnCopies::new(
        root.join("folders"),
        Arc::new(GitWorktrees::default().sharing_by(marks)),
        Arc::new(FileCopyRecords::new(root.join("records"))),
        Arc::new(Notes::default()),
        sharing.clone(),
    );
    own.bind_chats(Arc::new(Standing(Mutex::new(ThreadStands::BeingMade))));
    let shares = |last: char| {
        let chat = format!("99999999-2222-4333-8444-66666666666{last}");
        let ask = AskForStart {
            chat: chat.clone(),
            folder: Some(world.project.clone()),
            base: Some(StartsFrom::ByItself),
            about: None,
            who: "owner".into(),
        };
        let own = &own;
        async move {
            own.start(ask).await.unwrap();
            let folder = own.folder(&chat).unwrap().unwrap();
            folder.join("app/a.shared").exists()
        }
    };
    assert!(sharing.is_on().is_err());
    assert!(!shares('1').await);
    sharing.change(true, "Ada").unwrap();
    assert!(shares('2').await);
    sharing.change(false, "Ada").unwrap();
    assert!(!shares('3').await);
}

#[tokio::test]
async fn spec_sharedisk_005_the_choice_over_the_gateway() {
    let dir = tempfile::tempdir().unwrap();
    let notes = Arc::new(Notes::default());
    let choice = Arc::new(FileChoice::shares_disk_space(&dir.path().join("own")));
    let sharing = Arc::new(GatewayChoice::shares_disk_space(choice, notes.clone()));
    let area = WorktreeSettingsArea {
        sharing: sharing.clone(),
        clearing: clearing_in(&dir.path().join("own")),
        setups: setups_in(dir.path(), notes.clone()),
    };
    let ada = owner(person("ada", "org"));
    let on = json!({ "shareDiskSpace": true });
    let off = json!({ "shareDiskSpace": false });
    let reads = || ask::<WorktreesGetSettings>(&area, &ada, json!({}));
    let change = |request: &str, to: &serde_json::Value| {
        let mut change = to.clone();
        change["requestId"] = json!(request);
        change
    };
    let sets =
        |to: &serde_json::Value| ask::<WorktreesSetSettings>(&area, &ada, change("change-1", to));
    let says = |to: &serde_json::Value| {
        let mut settings = to.clone();
        settings["clearOldWorktrees"] = json!(true);
        settings
    };
    assert_eq!(reads().await, Ok(says(&on)));
    assert_eq!(sets(&off).await, Ok(says(&off)));
    assert_eq!(reads().await, Ok(says(&off)));
    assert_eq!(notes.0.lock().unwrap()[0].initiator, "ada");
    for odd in ["", &"r".repeat(257)] {
        let refused = ask::<WorktreesSetSettings>(&area, &ada, change(odd, &on)).await;
        assert_eq!(refused.unwrap_err().1, "invalid_request");
        assert_eq!(reads().await, Ok(says(&off)));
    }

    *notes.1.lock().unwrap() = Some("disk_sharing_changed");
    let refused = sets(&on).await.unwrap_err();
    assert_eq!((refused.0, refused.1), (Happened::Nothing, "unavailable"));
    assert_eq!(reads().await, Ok(says(&off)));

    let unread = Arc::new(Keeps {
        kept: Mutex::new(Err(AwayError::Record("torn".into()))),
        keeps: true,
        fails: false,
    });
    let unwritten = GatewayChoice::shares_disk_space(unread.clone(), notes.clone());
    assert!(unwritten.change(true, "ada").is_err());
    assert!(unread.read().is_err());

    let torn = Keeps {
        kept: Mutex::new(Err(AwayError::Record("torn".into()))),
        keeps: false,
        fails: true,
    };
    *notes.1.lock().unwrap() = None;
    let area = WorktreeSettingsArea {
        sharing: Arc::new(GatewayChoice::shares_disk_space(
            Arc::new(torn),
            notes.clone(),
        )),
        clearing: clearing_in(&dir.path().join("own")),
        setups: setups_in(dir.path(), notes),
    };
    let unread = ask::<WorktreesGetSettings>(&area, &ada, json!({})).await;
    assert_eq!(unread.unwrap_err().1, "unavailable");
    let unsure = ask::<WorktreesSetSettings>(&area, &ada, change("change-2", &on))
        .await
        .unwrap_err();
    assert_eq!((unsure.0, unsure.1), (Happened::Unknown, "unavailable"));
}
