use crate::support::*;
use async_trait::async_trait;
use nessa_away::{
    application::{
        AskForStart, CarriesWork, Filling, FillsDatabases, FoundDatabase, NotSetBack, NotStarted,
        OwnCopies, Ran, RanTo, RunsCommands, StartsFrom, ThreadStands, Worktrees,
        MOST_DATABASES_COPIED,
    },
    domain::{AwayError, OwnDatabase, OwnDatabases, SetBack, WhyMissing},
    infrastructure::{FileCopyRecords, GitWorktrees},
};
use nessa_databases_talk::{NotCopied, ProjectDatabases, SqliteFiles};
use nessa_timer::clock;
use std::{
    collections::HashMap,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{watch, Notify};

const FILLS: Filling = Filling {
    longest: None,
    shares: false,
};

pub const CHAT: &str = "99999999-2222-4333-8444-777777777777";

pub struct Reader {
    pub files: Mutex<Option<SqliteFiles>>,
    fails: Mutex<HashMap<String, NotCopied>>,
    holds: Mutex<bool>,
    began: Notify,
    most: Mutex<Vec<Duration>>,
    puts: Mutex<Puts>,
    pub meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

type Puts = Result<(), NotCopied>;

impl Default for Reader {
    fn default() -> Self {
        Self {
            files: Mutex::default(),
            fails: Mutex::default(),
            holds: Mutex::default(),
            began: Notify::default(),
            most: Mutex::default(),
            puts: Mutex::new(Ok(())),
            meanwhile: Mutex::default(),
        }
    }
}

#[async_trait]
impl ProjectDatabases for Reader {
    async fn of(&self, _: &Path, longest: Duration) -> Result<SqliteFiles, NotCopied> {
        self.most.lock().unwrap().push(longest);
        self.files.lock().unwrap().clone().ok_or(NotCopied::Failed)
    }

    async fn copy(
        &self,
        project: &Path,
        path: &str,
        to: &Path,
        longest: Duration,
    ) -> Result<(), NotCopied> {
        std::fs::write(to, "half").unwrap();
        self.began.notify_one();
        if *self.holds.lock().unwrap() {
            clock::sleep(longest).await;
            return Err(NotCopied::TooSlow);
        }
        if let Some(why) = self.fails.lock().unwrap().get(path) {
            return Err(*why);
        }
        std::fs::copy(project.join(path), to).unwrap();
        if let Some(happens) = self.meanwhile.lock().unwrap().take() {
            happens();
        }
        Ok(())
    }

    async fn put_back(
        &self,
        worktree: &Path,
        path: &str,
        from: &Path,
        _: Duration,
    ) -> Result<(), NotCopied> {
        clock::sleep(Duration::from_millis(20)).await;
        let puts = *self.puts.lock().unwrap();
        if !matches!(puts, Err(NotCopied::InUse)) {
            std::fs::copy(from, worktree.join(path)).unwrap();
        }
        puts
    }
}

struct Sees(Mutex<Vec<bool>>);

#[async_trait]
impl RunsCommands for Sees {
    async fn run(&self, _: &str, folder: &Path, _: &Path, _: watch::Receiver<bool>) -> Ran {
        self.0.lock().unwrap().push(folder.join("dev.db").exists());
        Ran {
            to: RanTo::GoodEnd,
            is_gone: true,
            said: String::new(),
        }
    }

    async fn clear(&self, _: &Path) -> Result<(), AwayError> {
        Ok(())
    }
}

pub struct Setting {
    pub world: World,
    pub root: PathBuf,
    pub notes: Arc<Notes>,
    reader: Arc<Reader>,
    pub chat: Arc<Standing>,
    pub own: Arc<OwnCopies>,
}

impl Setting {
    pub fn with(ignored: &[&str]) -> Self {
        let world = World::new();
        let rules = "*.db\n.env\n.env.*\n";
        std::fs::write(world.project.join(".gitignore"), rules).unwrap();
        git(&world.project, &["add", "-A"]);
        git(&world.project, &["commit", "-qm", "Ignore databases"]);
        let root = world.dir.path().canonicalize().unwrap().join("own");
        let notes = Arc::new(Notes::default());
        let reader = Arc::new(Reader::default());
        let chat = Arc::new(Standing(Mutex::new(ThreadStands::BeingMade)));
        let own = Self::opened(&root, &notes, &reader, &chat);
        let setting = Self {
            world,
            root,
            notes,
            reader,
            chat,
            own,
        };
        for path in ignored {
            setting.has(path, path);
        }
        setting.finds(ignored);
        setting
    }

    fn opened(
        root: &Path,
        notes: &Arc<Notes>,
        reader: &Arc<Reader>,
        chat: &Arc<Standing>,
    ) -> Arc<OwnCopies> {
        let own = OwnCopies::new(
            root.join("folders"),
            Arc::new(GitWorktrees::default()),
            Arc::new(FileCopyRecords::new(root.join("records"))),
            notes.clone(),
            sharing_in(root),
        )
        .waiting_at_most(Duration::from_secs(3));
        own.bind_chats(chat.clone());
        own.bind_databases(reader.clone());
        Arc::new(own)
    }

    pub fn finds_nothing_out(&self) {
        *self.reader.files.lock().unwrap() = None;
    }

    pub fn has(&self, path: &str, text: &str) {
        let at = self.world.project.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    fn finds(&self, paths: &[&str]) {
        let paths = paths.iter().map(|path| (*path).to_owned()).collect();
        *self.reader.files.lock().unwrap() = Some(SqliteFiles {
            paths,
            is_all: true,
        });
    }

    async fn asks(&self, base: StartsFrom) -> Result<Option<PathBuf>, NotStarted> {
        let ask = AskForStart {
            chat: CHAT.into(),
            folder: Some(self.world.project.clone()),
            base: Some(base),
            about: None,
            who: "owner".into(),
        };
        self.own.start(ask).await?;
        Ok(self.own.folder(CHAT).unwrap())
    }

    pub async fn starts(&self) -> PathBuf {
        let base = StartsFrom::Branch {
            branch: "main".into(),
            own_copy: true,
        };
        self.asks(base).await.unwrap().unwrap()
    }

    pub fn databases(&self) -> OwnDatabases {
        self.own.of(CHAT).unwrap().unwrap().databases.unwrap()
    }

    fn noted(&self) -> Vec<(String, String, Option<String>, String)> {
        let notes = self.notes.0.lock().unwrap();
        let of_databases = notes.iter().filter(|e| e.action.starts_with("database_"));
        let text = |event: &nessa_away::domain::AwayEvent| {
            (
                event.action.to_string(),
                event.after.clone(),
                event.failure.as_ref().map(ToString::to_string),
                event.initiator.clone(),
            )
        };
        of_databases.map(text).collect()
    }
}

fn copied(path: &str) -> OwnDatabase {
    OwnDatabase {
        path: path.into(),
        missing: None,
        set_back: None,
        is_on_a_server: false,
        name_there: None,
    }
}

fn missing(path: &str, why: WhyMissing) -> OwnDatabase {
    OwnDatabase {
        path: path.into(),
        missing: Some(why),
        set_back: None,
        is_on_a_server: false,
        name_there: None,
    }
}

fn text(folder: &Path, path: &str) -> String {
    std::fs::read_to_string(folder.join(path)).unwrap()
}

fn is_clean(folder: &Path) -> bool {
    git(folder, &["status", "--porcelain"]).trim().is_empty()
}

#[tokio::test]
async fn spec_owndata_001_at_the_same_place() {
    let setting = Setting::with(&["dev.db", "api/prisma/dev.db"]);
    let folder = setting.starts().await;
    assert_eq!(text(&folder, "dev.db"), "dev.db");
    assert_eq!(text(&folder, "api/prisma/dev.db"), "api/prisma/dev.db");
    assert!(is_clean(&folder));
    let all = OwnDatabases {
        found: vec![copied("dev.db"), copied("api/prisma/dev.db")],
        is_all: true,
    };
    assert_eq!(setting.databases(), all);
}

#[tokio::test]
async fn spec_owndata_001_what_git_follows_stays() {
    let setting = Setting::with(&[]);
    setting.has("seed.db", "seed");
    git(&setting.world.project, &["add", "-f", "seed.db"]);
    git(&setting.world.project, &["commit", "-qm", "Seed"]);
    setting.has("seed.db", "changed");
    setting.has("new.sqlite", "new");
    setting.finds(&["new.sqlite", "seed.db"]);
    let folder = setting.starts().await;
    assert_eq!(text(&folder, "seed.db"), "seed");
    assert!(!folder.join("new.sqlite").exists());
    let found = vec![missing("new.sqlite", WhyMissing::NotIgnored)];
    assert_eq!(setting.databases().found, found);
}

#[tokio::test]
async fn spec_owndata_001_before_the_setup() {
    let setting = Setting::with(&["dev.db"]);
    setting.has("package-lock.json", "");
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Lock file"]);
    let setups = setups_in(&setting.root, setting.notes.clone());
    let sees = Arc::new(Sees(Mutex::default()));
    setups.bind_runner(sees.clone());
    setting.own.bind_setups(setups.clone());
    let folder = setting.starts().await;
    let copy = setting.own.of(CHAT).unwrap().unwrap();
    let commands = ["npm ci".to_owned()];
    setups
        .answer(&copy, &commands, true, "owner")
        .await
        .unwrap();
    assert!(sees.0.lock().unwrap().is_empty());
    let ask = AskForStart {
        chat: "99999999-2222-4333-8444-888888888888".into(),
        folder: Some(setting.world.project.clone()),
        base: Some(StartsFrom::ByItself),
        about: None,
        who: "owner".into(),
    };
    setting.own.start(ask.clone()).await.unwrap();
    setups
        .wait(&ask.chat, Duration::from_secs(10))
        .await
        .unwrap();
    assert_eq!(*sees.0.lock().unwrap(), [true]);
    assert!(folder.join("dev.db").exists());
}

#[tokio::test]
async fn spec_owndata_002_by_another_name_of_the_folder() {
    let setting = Setting::with(&["dev.db"]);
    let project = setting.world.project.display().to_string();
    let other = setting.world.dir.path().join("other-name");
    std::os::unix::fs::symlink(&setting.world.project, &other).unwrap();
    let env = format!(
        "KEY=1\nA=file:{project}/dev.db\nB=sqlite:///{}/gone.db\nC={project}/app/../dev.db\nD={project}/a.txt\n",
        other.display()
    );
    setting.has(".env", &env);
    setting.has("app/.env.local", &env);
    setting.has(".env.example", &env);
    setting
        .reader
        .fails
        .lock()
        .unwrap()
        .insert("dev.db".into(), NotCopied::InUse);
    let folder = setting.starts().await;
    let at = folder.display().to_string();
    let at = at.trim_end_matches('/');
    let now = format!(
        "KEY=1\nA=file:{at}/dev.db\nB=sqlite:///{at}/gone.db\nC={at}/dev.db\nD={project}/a.txt\n"
    );
    assert_eq!(text(&folder, ".env"), now);
    assert_eq!(text(&folder, "app/.env.local"), now);
    assert_eq!(text(&setting.world.project, ".env"), env);
    assert!(!folder.join("dev.db").exists());
}

#[tokio::test]
async fn spec_owndata_003_the_others_are_there() {
    let all = ["a.db", "b.db", "c.db", "d.db", "dev.db"];
    let setting = Setting::with(&all);
    let fails = [
        ("a.db", NotCopied::InUse),
        ("b.db", NotCopied::TooLarge),
        ("c.db", NotCopied::NoRoom),
        ("d.db", NotCopied::Failed),
    ];
    let named = fails.map(|(path, why)| (path.to_owned(), why));
    setting.reader.fails.lock().unwrap().extend(named);
    let folder = setting.starts().await;
    assert_eq!(text(&folder, "dev.db"), "dev.db");
    let mut found: Vec<_> = fails.map(|(path, why)| missing(path, why.into())).into();
    assert!(found.iter().all(|one| !folder.join(&one.path).exists()));
    found.push(copied("dev.db"));
    assert_eq!(setting.databases().found, found);
    assert!(is_clean(&folder));

    let noted = setting.noted();
    assert_eq!(noted.len(), 5);
    let first = (
        "database_not_copied".into(),
        "database=a.db; missing".into(),
        Some("in use".into()),
        "owner".into(),
    );
    assert_eq!(noted[0], first);
    let last = (
        "database_copied".into(),
        "database=dev.db".into(),
        None,
        "owner".into(),
    );
    assert_eq!(noted[4], last);
}

#[tokio::test]
async fn spec_owndata_003_too_slow() {
    let setting = Setting::with(&["dev.db"]);
    *setting.reader.holds.lock().unwrap() = true;
    let began = clock::now();
    let folder = setting.asks(StartsFrom::ByItself).await.unwrap().unwrap();
    assert!(began.elapsed() < Duration::from_secs(8));
    assert!(folder.starts_with(&setting.root), "{}", folder.display());
    let found = vec![missing("dev.db", WhyMissing::TooSlow)];
    assert_eq!(setting.databases().found, found);
    assert!(is_clean(&folder));
    let most = setting.reader.most.lock().unwrap().clone();
    assert!(most[0] <= Duration::from_secs(3), "{most:?}");
}

#[tokio::test]
async fn spec_owndata_003_what_could_not_be_looked_at_is_said() {
    let setting = Setting::with(&[]);
    *setting.reader.files.lock().unwrap() = None;
    setting.starts().await;
    let unknown = OwnDatabases {
        found: Vec::new(),
        is_all: false,
    };
    assert_eq!(setting.databases(), unknown);

    let many: Vec<_> = (0..=MOST_DATABASES_COPIED)
        .map(|at| format!("{at}.db"))
        .collect();
    let many: Vec<_> = many.iter().map(String::as_str).collect();
    let setting = Setting::with(&many);
    setting.starts().await;
    let databases = setting.databases();
    assert_eq!(databases.found.len(), MOST_DATABASES_COPIED);
    assert!(!databases.is_all);
}

#[tokio::test]
async fn spec_owndata_003_nessa_stopped_meanwhile() {
    let mut setting = Setting::with(&["dev.db"]);
    *setting.reader.holds.lock().unwrap() = true;
    let base = StartsFrom::Branch {
        branch: "main".into(),
        own_copy: true,
    };
    tokio::select! {
        started = setting.asks(base) => panic!("{started:?}"),
        () = setting.reader.began.notified() => {}
    }
    setting.own = Setting::opened(
        &setting.root,
        &setting.notes,
        &setting.reader,
        &setting.chat,
    );
    let half = setting.root.join("folders").join(CHAT);
    assert!(half.exists());
    assert_eq!(setting.own.folder(CHAT).unwrap(), None);
    *setting.reader.holds.lock().unwrap() = false;
    let folder = setting.starts().await;
    assert_eq!(text(&folder, "dev.db"), "dev.db");
    assert!(is_clean(&folder));
}

#[tokio::test]
async fn spec_owndata_004_on_record() {
    let setting = Setting::with(&["dev.db", "locked.db"]);
    let locked = ("locked.db".to_owned(), NotCopied::InUse);
    setting.reader.fails.lock().unwrap().extend([locked]);
    *setting.notes.1.lock().unwrap() = Some("database_copied");
    let base = StartsFrom::Branch {
        branch: "main".into(),
        own_copy: true,
    };
    let started = setting.asks(base).await;
    assert!(matches!(started, Err(NotStarted::Failed(_))), "{started:?}");
    assert!(!setting.root.join("folders").join(CHAT).exists());
    assert_eq!(setting.own.of(CHAT).unwrap(), None);
    let noted = setting.noted();
    let failed: Vec<_> = noted.iter().map(|one| one.0.as_str()).collect();
    assert_eq!(failed, ["database_not_copied"]);
}

#[tokio::test]
async fn spec_owndata_001_what_sqlite_keeps_beside_a_database_is_nobodys_work() {
    let setting = Setting::with(&["dev.db"]);
    setting.has("dev.db-wal", "theirs");
    setting.has("dev.db-shm", "theirs");
    let folder = setting.asks(StartsFrom::ByItself).await.unwrap().unwrap();
    assert!(folder.starts_with(&setting.root), "{}", folder.display());
    assert!(!folder.join("dev.db-wal").exists());

    let trees = GitWorktrees::default();
    std::fs::write(folder.join("dev.db-wal"), "own").unwrap();
    assert!(!trees.has_open_changes(&folder).await.unwrap());
    assert_eq!(trees.tree_with_open_changes(&folder).await.unwrap(), None);
    git(&folder, &["add", "-f", "dev.db-wal"]);
    assert_eq!(trees.tree_with_open_changes(&folder).await.unwrap(), None);
    for path in ["new.sqlite", "new.sqlite-wal", "app/song-wal"] {
        std::fs::create_dir_all(folder.join("app")).unwrap();
        std::fs::write(folder.join(path), "work").unwrap();
    }
    let tree = trees
        .tree_with_open_changes(&folder)
        .await
        .unwrap()
        .unwrap();
    let listed = git(&folder, &["ls-tree", "-r", "--name-only", &tree]);
    let has = |path: &str| listed.lines().any(|line| line == path);
    assert!(has("new.sqlite") && has("new.sqlite-wal") && has("app/song-wal"));
    assert!(!has("dev.db-wal"));
}

#[tokio::test]
async fn spec_owndata_002_what_can_not_name_the_worktree_is_left_out() {
    let setting = Setting::with(&[]);
    let project = setting.world.project.clone();
    let named = format!("DB={}/dev.db\n", project.display());
    let mut odd = b"NAME=caf\xe9\n".to_vec();
    std::fs::write(project.join(".env.plain"), &odd).unwrap();
    odd.extend(named.as_bytes());
    std::fs::write(project.join(".env.odd"), odd).unwrap();
    setting.has(".env", &named);
    let only_read = std::fs::Permissions::from_mode(0o400);
    std::fs::set_permissions(project.join(".env"), only_read).unwrap();
    let folder = setting.starts().await;
    let now = format!("DB={}dev.db\n", folder.display());
    assert_eq!(text(&folder, ".env"), now);
    let rights = std::fs::metadata(folder.join(".env"))
        .unwrap()
        .permissions();
    assert_eq!(rights.mode() & 0o777, 0o400);
    assert!(folder.join(".env.plain").exists());
    assert!(!folder.join(".env.odd").exists());
    let found = vec![missing(".env.odd", WhyMissing::Address)];
    assert_eq!(setting.databases().found, found);
    let trees = GitWorktrees::default();
    let many: Vec<_> = (0..=MOST_DATABASES_COPIED)
        .map(|at| format!("{at}.db"))
        .collect();
    let all: Vec<_> = many.iter().map(String::as_str).collect();
    let setting = Setting::with(&all);
    let there = setting.world.project.display();
    setting.has(".env", &format!("DB='{there}/dev.db'\n"));
    let place = setting.world.dir.path().join("made/a'b");
    let made = trees.make_from(&setting.world.project, &place, "made", "main", FILLS);
    made.await.unwrap();
    assert!(!place.join(".env").exists());
    let found = trees.databases_missing(&setting.world.project, &place, &place, &many);
    let left_out = FoundDatabase {
        path: ".env".into(),
        stays_away: Some(WhyMissing::Address),
    };
    assert!(found.await.unwrap().contains(&left_out));
}

#[tokio::test]
async fn spec_owndata_003_a_place_without_a_look() {
    let setting = Setting::with(&["dev.db"]);
    let project = setting.world.project.display().to_string();
    setting.has(".data/deep.db", "deep");
    setting.has("inner/its.db", "its");
    git(&setting.world.project.join("inner"), &["init", "-q"]);
    setting.finds(&["dev.db", "inner/its.db"]);
    setting.has(
        ".env",
        &format!("A={project}/.data/deep.db\nB={project}/new.db\nC={project}/dev.db\n"),
    );
    let folder = setting.starts().await;
    let at = folder.to_str().unwrap().trim_end_matches('/');
    let now = format!("A={at}/.data/deep.db\nB={at}/new.db\nC={at}/dev.db\n");
    assert_eq!(text(&folder, ".env"), now);
    let found = vec![
        copied("dev.db"),
        missing(".data/deep.db", WhyMissing::NotLookedFor),
        missing("inner/its.db", WhyMissing::NotLookedFor),
    ];
    assert_eq!(setting.databases().found, found);
}

#[tokio::test]
async fn spec_owndata_001_again_when_a_worktree_comes_back() {
    let setting = Setting::with(&["dev.db"]);
    let env = format!("DB={}/dev.db\n", setting.world.project.display());
    setting.has(".env", &env);
    let folder = setting.starts().await;
    let before = text(&folder, ".env");
    std::fs::write(folder.join("a.txt"), "work\n").unwrap();
    *setting.chat.0.lock().unwrap() = ThreadStands::Deleted;
    setting.own.look().await;
    setting.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(!folder.exists());
    setting.has("dev.db", "newer");
    setting.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(text(&folder, "a.txt"), "work\n");
    assert_eq!(text(&folder, "dev.db"), "newer");
    assert_eq!(text(&folder, ".env"), before);
    assert_eq!(setting.noted().last().unwrap().3, "ada");
}

#[tokio::test]
async fn spec_owndata_003_a_left_out_file_is_told_whatever_else_is_not() {
    let many: Vec<_> = (0..=MOST_DATABASES_COPIED)
        .map(|at| format!("{at}.db"))
        .collect();
    let all: Vec<_> = many.iter().map(String::as_str).collect();
    for reads in [true, false] {
        let setting = Setting::with(&all);
        let mut odd = b"NAME=caf\xe9\nDB=".to_vec();
        odd.extend(setting.world.project.join("0.db").as_os_str().as_bytes());
        std::fs::write(setting.world.project.join(".env"), odd).unwrap();
        if !reads {
            *setting.reader.files.lock().unwrap() = None;
        }
        setting.starts().await;
        let databases = setting.databases();
        let left_out = missing(".env", WhyMissing::Address);
        assert!(databases.found.contains(&left_out));
        assert!(!databases.is_all);
        let copied = databases.found.iter().filter(|one| one.missing.is_none());
        let most = if reads { MOST_DATABASES_COPIED } else { 0 };
        assert_eq!(copied.count(), most);
    }
}

#[tokio::test]
async fn spec_owndata_001_what_sqlite_left_does_not_keep_the_worktree() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    std::fs::write(folder.join("dev.db-wal"), "own").unwrap();
    std::fs::write(folder.join("dev.db-shm"), "own").unwrap();
    *setting.chat.0.lock().unwrap() = ThreadStands::Deleted;
    setting.own.look().await;
    assert!(!folder.exists());
    assert_eq!(setting.own.of(CHAT).unwrap(), None);
}

#[tokio::test]
async fn spec_owndata_001_what_sqlite_left_and_an_agent_staged_is_not_kept_either() {
    for has_work in [false, true] {
        let setting = Setting::with(&["dev.db"]);
        let folder = setting.starts().await;
        std::fs::write(folder.join("dev.db-wal"), "own").unwrap();
        git(&folder, &["add", "-A"]);
        if has_work {
            std::fs::write(folder.join("new.txt"), "work").unwrap();
        }
        *setting.chat.0.lock().unwrap() = ThreadStands::Deleted;
        setting.own.look().await;
        assert_eq!(folder.exists(), has_work);
        if has_work {
            setting.own.clear_kept(CHAT, "ada").await.unwrap();
            assert!(!folder.exists());
            setting.own.bring_back(CHAT, "ada").await.unwrap();
            assert_eq!(text(&folder, "new.txt"), "work");
            assert!(!folder.join("dev.db-wal").exists());
        }
    }
}

#[tokio::test]
async fn spec_owndata_003_why_a_search_found_nothing() {
    let setting = Setting::with(&["dev.db"]);
    *setting.reader.files.lock().unwrap() = None;
    let env = format!("DB={}/dev.db", setting.world.project.display());
    setting.has(".env", &env);
    setting.starts().await;
    let found = vec![missing("dev.db", WhyMissing::Failed)];
    assert_eq!(setting.databases().found, found);
}

#[tokio::test]
async fn spec_owndata_001_a_folder_of_the_project_with_the_same_name_stays() {
    let setting = Setting::with(&["dev.db"]);
    setting.has(".nessa-copying/theirs.txt", "theirs");
    git(&setting.world.project, &["add", "-A"]);
    git(&setting.world.project, &["commit", "-qm", "Theirs"]);
    let folder = setting.starts().await;
    assert_eq!(text(&folder, ".nessa-copying/theirs.txt"), "theirs");
    assert_eq!(text(&folder, "dev.db"), "dev.db");
    assert!(is_clean(&folder));
}

#[tokio::test]
async fn spec_owndata_002_what_is_no_readable_env_file_holds_nothing_up() {
    let setting = Setting::with(&["dev.db"]);
    let project = &setting.world.project;
    setting.has(".gitignore", "*.db\n.env*\n");
    setting.has(".env", &format!("DB={}/dev.db\n", project.display()));
    setting.has(".env.large", &"#\n".repeat(600 * 1024));
    let pipe = std::process::Command::new("mkfifo")
        .arg(project.join(".env.pipe"))
        .status();
    assert!(pipe.unwrap().success());
    let folder = setting.starts().await;
    let own = format!("DB={}\n", folder.join("dev.db").display());
    assert_eq!(text(&folder, ".env"), own);
    assert!(!folder.join(".env.pipe").exists());
    assert!(!folder.join(".env.large").exists());
}

fn times(times: u32, is_over: bool) -> Option<SetBack> {
    let requests = vec!["one".into(); times as usize];
    Some(SetBack {
        times,
        is_over,
        requests,
    })
}

#[tokio::test]
async fn spec_owndata_006_the_projects_data_of_now() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    std::fs::write(folder.join("dev.db"), "the chat's").unwrap();
    setting.has("dev.db", "newer");
    let back = || {
        setting
            .own
            .set_back_database(CHAT, "dev.db", true, ("owner", "one"))
    };
    back().await.unwrap();
    assert_eq!(text(&folder, "dev.db"), "newer");
    assert_eq!(setting.databases().found[0].set_back, times(1, true));
    back().await.unwrap();
    assert_eq!(setting.databases().found[0].set_back, times(2, true));
    assert!(is_clean(&folder));
    let last = setting.noted().pop().unwrap();
    let after = "database=dev.db; the project's data".to_owned();
    let wanted = ("database_set_back".into(), after, None, "owner".into());
    assert_eq!(last, wanted);
}

#[tokio::test]
async fn spec_owndata_006_a_missing_one_is_tried_again() {
    let setting = Setting::with(&["dev.db"]);
    let fails = |why| {
        setting
            .reader
            .fails
            .lock()
            .unwrap()
            .insert("dev.db".into(), why)
    };
    fails(NotCopied::InUse);
    let folder = setting.starts().await;
    assert_eq!(
        setting.databases().found,
        [missing("dev.db", WhyMissing::InUse)]
    );
    let back = || {
        setting
            .own
            .set_back_database(CHAT, "dev.db", true, ("owner", "one"))
    };
    fails(NotCopied::TooLarge);
    assert_eq!(back().await, Err(NotSetBack::Missing(WhyMissing::TooLarge)));
    assert_eq!(
        setting.databases().found,
        [missing("dev.db", WhyMissing::InUse)]
    );
    assert!(!folder.join("dev.db").exists());
    setting.reader.fails.lock().unwrap().clear();
    std::fs::write(folder.join("dev.db-wal"), "left").unwrap();
    assert_eq!(back().await, Err(NotSetBack::Missing(WhyMissing::InUse)));
    assert_eq!(text(&folder, "dev.db-wal"), "left");
    std::fs::remove_file(folder.join("dev.db-wal")).unwrap();
    back().await.unwrap();
    assert_eq!(text(&folder, "dev.db"), "dev.db");
    let now = OwnDatabase {
        set_back: times(1, true),
        ..copied("dev.db")
    };
    assert_eq!(setting.databases().found, [now]);
}

#[tokio::test]
async fn spec_owndata_006_only_a_copy_of_the_chat() {
    let setting = Setting::with(&["dev.db"]);
    setting.has(".gitignore", ".env\n");
    setting.has("open.db", "open");
    setting.finds(&["dev.db", "open.db"]);
    git(&setting.world.project, &["add", ".gitignore"]);
    git(&setting.world.project, &["commit", "-qm", "Ignore less"]);
    let folder = setting.starts().await;
    for path in ["open.db", "other.db", "../dev.db", ".env"] {
        let back = setting
            .own
            .set_back_database(CHAT, path, true, ("owner", "one"))
            .await;
        assert_eq!(back, Err(NotSetBack::NoCopy), "{path}");
    }
    assert!(!folder.join("open.db").exists());
    let other = setting
        .own
        .set_back_database("other", "dev.db", true, ("owner", "one"));
    assert_eq!(other.await, Err(NotSetBack::NoCopy));
}

#[tokio::test]
async fn spec_owndata_006_nothing_is_lost_unasked() {
    let setting = Setting::with(&["store/dev.db"]);
    let fails = |why| {
        setting
            .reader
            .fails
            .lock()
            .unwrap()
            .insert("store/dev.db".into(), why)
    };
    fails(NotCopied::InUse);
    let folder = setting.starts().await;
    setting.reader.fails.lock().unwrap().clear();
    let asks = |may| {
        let own = &setting.own;
        own.set_back_database(CHAT, "store/dev.db", may, ("owner", "one"))
    };
    let lost = missing("store/dev.db", WhyMissing::InUse);
    let meanwhile = |happens: Box<dyn FnOnce() + Send>| {
        *setting.reader.meanwhile.lock().unwrap() = Some(happens);
    };

    let (there, project) = (folder.join("store"), setting.world.project.join("store"));
    std::fs::write(project.join("dev.db-wal"), "the project's").unwrap();
    let (link, to) = (there.clone(), project.clone());
    meanwhile(Box::new(move || {
        std::os::unix::fs::symlink(to, link).unwrap()
    }));
    assert_eq!(
        asks(false).await,
        Err(NotSetBack::Missing(WhyMissing::InUse))
    );
    assert_eq!(text(&project, "dev.db"), "store/dev.db");
    assert_eq!(text(&project, "dev.db-wal"), "the project's");
    std::fs::remove_file(&there).unwrap();

    let made = there.clone();
    meanwhile(Box::new(move || {
        std::fs::create_dir_all(&made).unwrap();
        std::fs::write(made.join("dev.db"), "the agent's").unwrap();
        std::fs::write(made.join("dev.db-wal"), "more").unwrap();
    }));
    assert_eq!(
        asks(false).await,
        Err(NotSetBack::Missing(WhyMissing::InUse))
    );
    assert_eq!(asks(false).await, Err(NotSetBack::ThereNow));
    assert_eq!(text(&there, "dev.db"), "the agent's");
    assert_eq!(text(&there, "dev.db-wal"), "more");
    assert_eq!(setting.databases().found, [lost]);
    asks(true).await.unwrap();
    assert_eq!(text(&there, "dev.db"), "store/dev.db");
}

#[tokio::test]
async fn spec_owndata_006_each_try_is_on_record() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    let began = |setting: &Setting| {
        let noted = setting.noted().into_iter().rev();
        let mut tries = noted.filter(|note| note.0.starts_with("database_set_back"));
        let (ended, began) = (tries.next().unwrap(), tries.next().unwrap());
        assert_eq!(began.0, "database_set_back_began");
        assert_eq!((began.3.as_str(), ended.3.as_str()), ("owner", "owner"));
        (ended.1, ended.2)
    };
    let own = &setting.own;
    let other = own
        .set_back_database(CHAT, "other.db", true, ("owner", "one"))
        .await;
    assert_eq!(other, Err(NotSetBack::NoCopy));
    let why = Some("the chat has no copy of it".to_owned());
    let as_it_was = "database=other.db; as it was".to_owned();
    assert_eq!(began(&setting), (as_it_was, why));

    *setting.reader.puts.lock().unwrap() = Err(NotCopied::NotThere);
    let linked = own
        .set_back_database(CHAT, "dev.db", true, ("owner", "one"))
        .await;
    assert_eq!(linked, Err(NotSetBack::NoCopy));
    assert_eq!(setting.databases().found, [copied("dev.db")]);
    *setting.reader.puts.lock().unwrap() = Ok(());

    let notes = setting.notes.clone();
    let folder_then = folder.clone();
    let seen = Arc::new(Mutex::new(None));
    let sees = seen.clone();
    std::fs::write(folder.join("dev.db"), "the chat's").unwrap();
    *setting.reader.meanwhile.lock().unwrap() = Some(Box::new(move || {
        let last = notes.0.lock().unwrap().last().unwrap().action.to_string();
        *sees.lock().unwrap() = Some((last, text(&folder_then, "dev.db")));
    }));
    let done = own
        .set_back_database(CHAT, "dev.db", true, ("owner", "one"))
        .await;
    done.unwrap();
    let wanted = (
        "database_set_back_began".to_owned(),
        "the chat's".to_owned(),
    );
    assert_eq!(*seen.lock().unwrap(), Some(wanted));
}

#[tokio::test]
async fn spec_owndata_006_asked_again_is_done_once() {
    let setting = Setting::with(&["dev.db"]);
    setting.starts().await;
    let before = |request: &str| {
        let before = setting.own.set_back_before(CHAT, "dev.db", request);
        before.unwrap()
    };
    let asks = async |request: String| {
        let by = ("owner", request.as_str());
        let own = &setting.own;
        own.set_back_database(CHAT, "dev.db", true, by).await
    };
    assert_eq!(before("one"), None);
    asks("one".into()).await.unwrap();
    assert_eq!(before("one"), Some(Ok(())));
    assert_eq!(before("two"), None);

    *setting.reader.puts.lock().unwrap() = Err(NotCopied::InUse);
    asks("two".into()).await.unwrap_err();
    assert_eq!(before("two"), None);
    assert_eq!(before("one"), Some(Ok(())));

    *setting.reader.puts.lock().unwrap() = Err(NotCopied::TooSlow);
    asks("two".into()).await.unwrap_err();
    let unknown = Some(Err(NotSetBack::Missing(WhyMissing::Failed)));
    assert_eq!((before("one"), before("two")), (unknown.clone(), unknown));

    *setting.reader.puts.lock().unwrap() = Ok(());
    for turn in 0..9 {
        asks(format!("more {turn}")).await.unwrap();
    }
    let kept = setting.databases().found.remove(0).set_back.unwrap();
    assert_eq!((kept.times, kept.requests.len()), (11, 8));
    assert_eq!(before("more 8"), Some(Ok(())));
}

#[tokio::test]
async fn spec_owndata_006_what_a_stopped_try_left_is_cleared() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    let left = folder.join(".nessa-copying-left");
    let theirs = folder.join(".nessa-copying-user-data");
    let of_nessa = "# Nessa makes copies of databases here, and clears this folder by itself.\n*\n";
    for (room, said) in [(&left, of_nessa), (&theirs, "*\n")] {
        std::fs::create_dir(room).unwrap();
        std::fs::write(room.join(".gitignore"), said).unwrap();
        std::fs::write(room.join("0"), "half").unwrap();
    }
    let back = setting
        .own
        .set_back_database(CHAT, "dev.db", true, ("owner", "one"));
    back.await.unwrap();
    assert!(!left.exists());
    assert_eq!(std::fs::read(theirs.join("0")).unwrap(), b"half");
    assert!(is_clean(&folder));
}

#[tokio::test]
async fn spec_owndata_007_told_when_nobody_can_tell() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    let back = || {
        setting
            .own
            .set_back_database(CHAT, "dev.db", true, ("owner", "one"))
    };
    *setting.reader.puts.lock().unwrap() = Err(NotCopied::InUse);
    assert_eq!(back().await, Err(NotSetBack::Missing(WhyMissing::InUse)));
    assert_eq!(setting.databases().found, [copied("dev.db")]);
    let last = setting.noted().pop().unwrap();
    assert_eq!(last.1, "database=dev.db; as it was");
    *setting.reader.puts.lock().unwrap() = Err(NotCopied::TooSlow);
    assert_eq!(back().await, Err(NotSetBack::Missing(WhyMissing::TooSlow)));
    assert_eq!(setting.databases().found[0].set_back, times(1, false));
    let last = setting.noted().pop().unwrap();
    assert_eq!(last.1, "database=dev.db; not known whether set back");
    assert_eq!(last.2.as_deref(), Some("too slow"));
    assert!(is_clean(&folder));
}

#[tokio::test]
async fn spec_owndata_002_what_the_worktrees_branch_says() {
    let setting = Setting::with(&["dev.db"]);
    let project = &setting.world.project;
    setting.has(".env.shared", &format!("ROOT='{}'\n", project.display()));
    git(project, &["add", "-f", ".env.shared"]);
    git(project, &["commit", "-qm", "Share"]);
    git(project, &["switch", "-qc", "other"]);
    setting.has(".env.shared", "ROOT=/elsewhere\n");
    git(project, &["commit", "-qam", "Elsewhere"]);
    setting.has(".env", "DB=\"$ROOT/dev.db\"\n");
    let folder = setting.starts().await;
    let own = format!("DB=\"{}\"\n", folder.join("dev.db").display());
    assert_eq!(text(&folder, ".env"), own);
}

#[tokio::test]
async fn spec_owndata_002_a_shared_file_too_large_to_read() {
    let setting = Setting::with(&["dev.db"]);
    let project = &setting.world.project;
    setting.has(".env.shared", &"#\n".repeat(600 * 1024));
    git(project, &["add", "-f", ".env.shared"]);
    git(project, &["commit", "-qm", "Share"]);
    setting.has(".env", "DB=$ROOT/dev.db\n");
    setting.has(".env.plain", "PORT=3000\n");
    let folder = setting.starts().await;
    assert!(!folder.join(".env").exists());
    assert_eq!(text(&folder, ".env.plain"), "PORT=3000\n");
    let left_out = missing(".env", WhyMissing::Address);
    assert!(setting.databases().found.contains(&left_out));
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn spec_owndata_001_a_name_that_is_no_text_is_kept_as_work() {
    let setting = Setting::with(&["dev.db"]);
    let folder = setting.starts().await;
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.db-wal");
    std::fs::write(folder.join(name), "odd").unwrap();
    std::fs::write(folder.join("dev.db-wal"), "own").unwrap();
    git(&folder, &["add", "-A"]);
    *setting.chat.0.lock().unwrap() = ThreadStands::Deleted;
    setting.own.look().await;
    assert!(folder.exists());
    setting.own.clear_kept(CHAT, "ada").await.unwrap();
    assert!(!folder.exists());
    setting.own.bring_back(CHAT, "ada").await.unwrap();
    assert_eq!(std::fs::read(folder.join(name)).unwrap(), b"odd");
    assert!(!folder.join("dev.db-wal").exists());
}
