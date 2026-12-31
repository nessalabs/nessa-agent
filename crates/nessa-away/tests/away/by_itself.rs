use crate::support::*;
use nessa_away::{
    application::{
        AskForStart, NotStarted, OwnCopies, StartsFrom, ThreadStands, MOST_BYTES_BY_ITSELF,
        MOST_FILES_BY_ITSELF,
    },
    infrastructure::{FileCopyRecords, GitWorktrees},
};
use nessa_conversation::domain::BranchWords;
use nessa_timer::clock;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

type Change = fn(&Project);

const CHAT: &str = "99999999-2222-4333-8444-666666666666";

struct Project {
    world: World,
    chat: Arc<Standing>,
    own: OwnCopies,
}

impl Project {
    fn new() -> Self {
        Self::with(GitWorktrees::default())
    }

    fn with(git: GitWorktrees) -> Self {
        let world = World::new();
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let chat = Arc::new(Standing(Mutex::new(ThreadStands::BeingMade)));
        let own = OwnCopies::new(
            root.join("folders"),
            Arc::new(git),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            Arc::new(Notes::default()),
            sharing_in(&root),
        )
        .waiting_at_most(Duration::from_secs(3));
        own.bind_chats(chat.clone());
        Self { world, chat, own }
    }

    async fn starts_in(&self, folder: Option<PathBuf>) -> Result<Option<PathBuf>, NotStarted> {
        let ask = AskForStart {
            chat: CHAT.into(),
            folder,
            base: Some(StartsFrom::ByItself),
            about: None,
            who: "owner".into(),
        };
        self.own.start(ask).await?;
        Ok(self.own.folder(CHAT).unwrap())
    }

    async fn starts(&self) -> Option<PathBuf> {
        let folder = Some(self.world.project.clone());
        self.starts_in(folder).await.unwrap()
    }

    async fn branch_for(&self, chat: &str, about: Option<&str>) -> String {
        let ask = AskForStart {
            chat: chat.into(),
            folder: Some(self.world.project.clone()),
            base: Some(StartsFrom::ByItself),
            about: about.and_then(BranchWords::of).map(|it| it.as_str().into()),
            who: "owner".into(),
        };
        self.own.start(ask).await.unwrap();
        let folder = self.own.folder(chat).unwrap().unwrap();
        git(&folder, &["branch", "--show-current"])
            .trim()
            .to_owned()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.world.project, args).trim().to_owned()
    }

    fn writes(&self, path: &str, text: &str) {
        std::fs::write(self.world.project.join(path), text).unwrap();
    }
}

fn read(folder: &Path, path: &str) -> String {
    std::fs::read_to_string(folder.join(path)).unwrap()
}

#[tokio::test]
async fn spec_chatbase_010_a_clean_project_gives_its_own_copy() {
    let project = Project::new();
    project.writes(".env.local", "KEY=1\n");
    project.git(&["checkout", "-qb", "feature"]);
    let app = project.world.project.join("app");
    let copy = project.starts_in(Some(app)).await.unwrap().unwrap();
    assert!(copy.ends_with("app"));
    assert_eq!(read(&copy, "a.txt"), "one\n");
    assert_eq!(read(&copy, "../.env.local"), "KEY=1\n");
    std::fs::write(copy.join("made.txt"), "made\n").unwrap();
    let stands = project.own.work(CHAT).await.unwrap().unwrap();
    assert_eq!((stands.into.as_str(), stands.can_add), ("feature", true));
}

#[tokio::test]
async fn spec_chatbase_010_anything_left_out_keeps_the_folder() {
    let changes: [(&str, Change); 9] = [
        ("edited", |project| project.writes("app/a.txt", "mine\n")),
        ("new", |project| project.writes("app/new.txt", "mine\n")),
        ("staged", |project| {
            project.writes("app/a.txt", "mine\n");
            project.git(&["add", "."]);
        }),
        ("deleted", |project| {
            std::fs::remove_file(project.world.project.join("app/a.txt")).unwrap();
        }),
        ("hidden from Git", |project| {
            project.git(&["update-index", "--assume-unchanged", "app/a.txt"]);
            project.writes("app/a.txt", "mine\n");
        }),
        ("another repository inside", |project| {
            let inside = project.world.project.join("app/inside");
            std::fs::create_dir(&inside).unwrap();
            git(&inside, &["init", "-q"]);
            std::fs::write(inside.join("theirs.txt"), "theirs\n").unwrap();
        }),
        ("an empty submodule", |project| {
            let commit = project.git(&["rev-parse", "HEAD"]);
            let link = format!("160000,{commit},app/linked");
            project.git(&["update-index", "--add", "--cacheinfo", &link]);
            project.git(&["commit", "-qm", "Linked"]);
            std::fs::create_dir(project.world.project.join("app/linked")).unwrap();
        }),
        ("a bisect", |project| {
            project.git(&["bisect", "start"]);
        }),
        ("no branch", |project| {
            project.git(&["checkout", "-q", "--detach"]);
        }),
    ];
    for (name, change) in changes {
        let project = Project::new();
        change(&project);
        assert_eq!(project.starts().await, None, "{name}");
        assert_eq!(project.git(&["branch", "--list", "nessa/*"]), "", "{name}");
    }
}

#[tokio::test]
async fn spec_chatbase_010_nothing_to_copy_keeps_the_folder() {
    let project = Project::new();
    let plain = tempfile::tempdir().unwrap();
    let empty = tempfile::tempdir().unwrap();
    git(empty.path(), &["init", "-q"]);
    let gone = plain.path().join("gone");
    let ignored = project.world.project.join("ignored");
    std::fs::create_dir(&ignored).unwrap();
    for folder in [
        None,
        Some(plain.path().to_owned()),
        Some(empty.path().to_owned()),
        Some(gone),
        Some(ignored),
    ] {
        assert_eq!(
            project.starts_in(folder.clone()).await,
            Ok(None),
            "{folder:?}"
        );
    }
}

#[tokio::test]
async fn spec_chatbase_010_a_later_try_keeps_the_place() {
    let project = Project::new();
    let copy = project.starts().await.unwrap();
    project.writes("app/a.txt", "mine\n");
    assert_eq!(project.starts().await, Some(copy.clone()));
    assert_eq!(read(&copy, "app/a.txt"), "one\n");
    std::fs::remove_dir_all(&copy).unwrap();
    assert_eq!(project.starts().await, None);
    assert_eq!(project.own.keeps(CHAT), Ok(false));
}

#[tokio::test]
async fn spec_chatbase_010_a_first_try_in_the_folder() {
    let project = Project::new();
    project.writes("app/a.txt", "mine\n");
    assert_eq!(project.starts().await, None);
    project.git(&["commit", "-qam", "Mine"]);
    let copy = project.starts().await.unwrap();
    assert_eq!(read(&copy, "app/a.txt"), "mine\n");
}

#[tokio::test]
async fn spec_chatbase_010_an_earlier_copy_in_the_way() {
    let project = Project::new();
    let copy = project.starts().await.unwrap();
    std::fs::remove_dir_all(copy).unwrap();
    *project.chat.0.lock().unwrap() = ThreadStands::Open;
    let folder = Some(project.world.project.clone());
    assert!(matches!(
        project.starts_in(folder).await,
        Err(NotStarted::Failed(_))
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_010_never_refused_for_it() {
    let many = MOST_FILES_BY_ITSELF + 1;
    for (when, does) in [
        ("status", "exit 9".to_owned()),
        ("ls-files", "exit 9".to_owned()),
        ("worktree", "exit 9".to_owned()),
        (
            "-r",
            format!(
                "printf '100644 blob 1 {}\\ta\\0'; exit 0",
                MOST_BYTES_BY_ITSELF + 1
            ),
        ),
        (
            "status",
            "git -c user.name=N -c user.email=n@example.com commit -q --allow-empty -m Later"
                .to_owned(),
        ),
        ("status", "git checkout -qb later".to_owned()),
        ("--show-toplevel", "exec sleep 60".to_owned()),
        ("status", "exec sleep 60".to_owned()),
        ("add", "exec sleep 60".to_owned()),
        ("check-ignore", "exec sleep 60".to_owned()),
        ("reset", "exit 9".to_owned()),
        ("reset", "exec sleep 60".to_owned()),
        (
            "-r",
            format!("seq {many} | sed 's/^/100644 blob 1 1\\t/' | tr '\\n' '\\0'; exit 0"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::with(git_that(dir.path(), when, &does));
        let started = clock::timeout(Duration::from_secs(30), project.starts()).await;
        assert_eq!(started, Ok(None), "{when} {does}");
        assert_eq!(project.own.keeps(CHAT), Ok(false), "{when} {does}");
        assert_eq!(project.git(&["branch", "--list", "nessa/*"]), "", "{does}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_010_what_can_not_be_cleaned_up() {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::with(git_that(dir.path(), "reset", "exit 9"));
    let folder = || Some(project.world.project.clone());
    let held = project.world.project.join(".git/packed-refs.lock");
    std::fs::write(&held, "").unwrap();
    for _ in 0..2 {
        assert!(matches!(
            project.starts_in(folder()).await,
            Err(NotStarted::LeftBehind(_) | NotStarted::Failed(_))
        ));
        assert_eq!(project.own.keeps(CHAT), Ok(true));
    }
    std::fs::remove_file(&held).unwrap();
    assert_eq!(project.starts_in(folder()).await, Ok(None));
    assert_eq!(project.own.keeps(CHAT), Ok(false));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_010_what_takes_too_long_to_clean_up() {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::with(git_that(dir.path(), "worktree", "exec sleep 60"));
    let folder = Some(project.world.project.clone());
    let started = clock::timeout(Duration::from_secs(30), project.starts_in(folder)).await;
    assert!(matches!(started, Ok(Err(NotStarted::LeftBehind(_)))));
    assert_eq!(project.own.keeps(CHAT), Ok(true));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatbase_010_a_branch_that_moves_after_the_look() {
    let dir = tempfile::tempdir().unwrap();
    let empties = "commit=$(git -c user.name=N -c user.email=n@example.com commit-tree -m Empty \"$(git mktree </dev/null)\"); git update-ref refs/heads/main \"$commit\"";
    let project = Project::with(git_that(dir.path(), "add", empties));
    let app = project.world.project.join("app");
    let copy = project.starts_in(Some(app)).await.unwrap().unwrap();
    assert_eq!(project.git(&["ls-tree", "-r", "main"]), "");
    assert_eq!(read(&copy, "a.txt"), "one\n");
}

#[tokio::test]
async fn spec_threadbranch_001_from_the_starters_last_commit() {
    let project = Project::new();
    let first = project.starts().await.unwrap();
    std::fs::write(first.join("mine.txt"), "mine\n").unwrap();
    git(&first, &["add", "."]);
    git(&first, &["commit", "-qm", "Mine"]);
    let ask = |chat: &str| AskForStart {
        chat: chat.into(),
        folder: Some(first.clone()),
        base: Some(StartsFrom::ByItself),
        about: None,
        who: "owner".into(),
    };
    let chat = "99999999-2222-4333-8444-777777777777";
    project.own.start(ask(chat)).await.unwrap();
    let below = project.own.folder(chat).unwrap().unwrap();
    assert_ne!(below, first);
    assert_eq!(read(&below, "mine.txt"), "mine\n");
    let stands = project.own.work(chat).await.unwrap().unwrap();
    assert_eq!(stands.into, format!("nessa/chat-{CHAT}"));
    std::fs::write(first.join("open.txt"), "open\n").unwrap();
    let shares = "99999999-2222-4333-8444-888888888888";
    project.own.start(ask(shares)).await.unwrap();
    assert_eq!(project.own.folder(shares).unwrap(), None);
}

#[tokio::test]
async fn spec_threadbranch_001_an_unreadable_record_keeps_the_folder() {
    let project = Project::new();
    let first = project.starts().await.unwrap();
    let records = project.world.dir.path().join("own/records");
    let of_first = std::fs::read_dir(&records)
        .unwrap()
        .map(|each| each.unwrap().path())
        .find(|path| path.to_str().unwrap().contains(CHAT))
        .unwrap();
    std::fs::write(of_first, "{").unwrap();
    let chat = "99999999-2222-4333-8444-777777777777";
    let ask = AskForStart {
        chat: chat.into(),
        folder: Some(first),
        base: Some(StartsFrom::ByItself),
        about: None,
        who: "owner".into(),
    };
    project.own.start(ask).await.unwrap();
    assert_eq!(project.own.folder(chat).unwrap(), None);
}

#[tokio::test]
async fn spec_threadbranch_005_a_name_from_the_first_words() {
    let project = Project::new();
    let about = Some("Fix the login button, please and thanks");
    let branch = project.branch_for(CHAT, about).await;
    assert_eq!(branch, "nessa/fix-the-login-button-please-99999999");
}

#[tokio::test]
async fn spec_threadbranch_005_no_words_to_use() {
    let project = Project::new();
    let branch = project.branch_for(CHAT, Some("修正 登录 42")).await;
    assert_eq!(branch, format!("nessa/chat-{CHAT}"));
}

#[test]
fn spec_threadbranch_005_nothing_that_could_be_a_secret() {
    for (text, words) in [
        ("use sk-abc123 here", Some("use-here")),
        ("open /home/sam/notes now", Some("open-now")),
        ("open /home/sam/keys now", None),
        ("mail sam@example.com", Some("mail")),
        ("token abcdefghijklmnop", None),
        ("Set db-password to letmein", None),
        ("**password** letmein", None),
        ("`DB_PASSWORD` letmein", None),
        ("the pwd is letmein", None),
        ("dbPassword=x is letmein", None),
        ("my pin is hunter", None),
        ("accessToken is hunter", None),
        ("my aws keys are hunter", None),
        ("AWSKey hunter", None),
        ("awsKey hunter", None),
        ("the passkeys are hunter", None),
        ("the api-key is hunter", None),
        ("**Fix** the `login`", Some("fix-the-login")),
        ("open the keyboard", Some("open-the-keyboard")),
        ("rm --force ../x", Some("rm")),
        ("a.b c/d 7", None),
        ("the password: is swordfish", None),
        ("My passphrase is correct horse", None),
        ("", None),
    ] {
        let named = BranchWords::of(text);
        assert_eq!(named.as_ref().map(BranchWords::as_str), words, "{text}");
    }
}
