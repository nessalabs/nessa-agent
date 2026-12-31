use crate::databases::{Setting, CHAT};
use crate::support::git;
use async_trait::async_trait;
use nessa_away::{
    application::{ServerCopies, ServerCopyList, ThreadStands},
    domain::WhyMissing,
    infrastructure::FileServerCopyList,
};
use nessa_databases_talk::{NotCopied, Secret, ServerDatabases};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const ANOTHER_SERVER: &str = "127.0.0.2";

#[derive(Default)]
struct Servers {
    names: Mutex<BTreeSet<String>>,
    apart: Mutex<BTreeSet<String>>,
    fails: Mutex<BTreeMap<String, NotCopied>>,
    is_off: Mutex<bool>,
    addresses: Mutex<Vec<String>>,
    list: Mutex<Option<Arc<FileServerCopyList>>>,
    unlisted: Mutex<Vec<String>>,
}

impl Servers {
    fn names(&self) -> Vec<String> {
        self.names.lock().unwrap().iter().cloned().collect()
    }

    fn turns(&self, off: bool) {
        *self.is_off.lock().unwrap() = off;
    }

    fn is_on(&self) -> Result<(), NotCopied> {
        let is_off = *self.is_off.lock().unwrap();
        (!is_off).then_some(()).ok_or(NotCopied::ServerOff)
    }
}

#[async_trait]
impl ServerDatabases for Servers {
    async fn copy(
        &self,
        address: &Secret,
        name: &str,
        may_replace: bool,
        _: Duration,
    ) -> Result<(), NotCopied> {
        self.addresses.lock().unwrap().push(address.0.clone());
        self.is_on()?;
        let list = self.list.lock().unwrap().clone().unwrap();
        let listed = list.read(CHAT).unwrap();
        if !listed.iter().any(|one| one.name == name) {
            self.unlisted.lock().unwrap().push(name.into());
        }
        let theirs = name.rsplit_once("_nessa_").unwrap().0;
        if let Some(why) = self.fails.lock().unwrap().get(theirs) {
            return Err(*why);
        }
        let names = match address.0.contains(ANOTHER_SERVER) {
            true => &self.apart,
            false => &self.names,
        };
        let is_new = names.lock().unwrap().insert(name.into());
        (is_new || may_replace)
            .then_some(())
            .ok_or(NotCopied::InUse)
    }

    async fn remove(&self, address: &Secret, name: &str, _: Duration) -> Result<bool, NotCopied> {
        self.is_on()?;
        self.addresses.lock().unwrap().push(address.0.clone());
        let names = match address.0.contains(ANOTHER_SERVER) {
            true => &self.apart,
            false => &self.names,
        };
        Ok(names.lock().unwrap().remove(name))
    }
}

struct Shop {
    setting: Setting,
    servers: Arc<Servers>,
    list: Arc<FileServerCopyList>,
}

impl Shop {
    fn with(env: &str) -> Self {
        let setting = Setting::with(&[]);
        setting.has(".env", env);
        let servers = Arc::new(Servers::default());
        let list = Arc::new(FileServerCopyList::new(setting.root.join("servers")));
        *servers.list.lock().unwrap() = Some(list.clone());
        let copies = ServerCopies::new(servers.clone(), list.clone(), setting.notes.clone());
        setting.own.bind_servers(Arc::new(copies));
        Self {
            setting,
            servers,
            list,
        }
    }

    fn found(&self) -> Vec<(String, Option<WhyMissing>)> {
        let found = self.setting.databases().found.into_iter();
        let found = found.inspect(|one| assert!(one.is_on_a_server && !one.can_be_set_back()));
        found.map(|one| (one.path, one.missing)).collect()
    }

    fn listed(&self) -> Vec<String> {
        let listed = self.list.read(CHAT).unwrap().into_iter();
        listed.map(|one| one.name).collect()
    }

    async fn goes(&self) {
        *self.setting.chat.0.lock().unwrap() = ThreadStands::Deleted;
        self.setting.own.look().await;
        assert_eq!(self.setting.own.of(CHAT), Ok(None));
    }

    async fn comes_back(&self) -> PathBuf {
        let branch = format!("nessa/chat-{CHAT}");
        git(&self.setting.world.project, &["branch", "-D", &branch]);
        *self.setting.chat.0.lock().unwrap() = ThreadStands::BeingMade;
        self.setting.starts().await
    }

    fn noted(&self) -> Vec<(String, String, String, Option<String>, String)> {
        let notes = self.setting.notes.0.lock().unwrap();
        let ours = notes.iter().filter(|one| one.action.starts_with("server_"));
        let text = |one: &nessa_away::domain::AwayEvent| {
            let failure = one.failure.as_ref().map(ToString::to_string);
            let (before, after) = (one.before.clone(), one.after.clone());
            let who = one.initiator.clone();
            (one.action.to_string(), before, after, failure, who)
        };
        ours.map(text).collect()
    }
}

fn env_in(folder: &Path) -> String {
    std::fs::read_to_string(folder.join(".env")).unwrap()
}

const TWO: &str = "A=postgres://me:secret@localhost/shop\nB=postgresql://localhost:5432/shop?a=b\nC=postgres://localhost:5433/other\n";

#[tokio::test]
async fn spec_serverdata_001_one_copy_for_two_addresses() {
    let shop = Shop::with(TWO);
    let folder = shop.setting.starts().await;
    let names = shop.servers.names();
    assert_eq!(names.len(), 2);
    assert!(names[1].starts_with("shop_nessa_"));
    let own = TWO.replace("/shop", &format!("/{}", names[1]));
    let own = own.replace("/other", &format!("/{}", names[0]));
    assert_eq!(env_in(&folder), own);
    assert_eq!(env_in(&shop.setting.world.project), TWO);
    let found = ["localhost:5432/shop", "localhost:5433/other"];
    assert_eq!(shop.found(), found.map(|one| (one.to_owned(), None)));
    assert_eq!(shop.listed().len(), 2);
    assert!(shop.servers.unlisted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_serverdata_001_two_servers_on_one_port() {
    let shop = Shop::with(
        "A=postgres://localhost/shop\nB=postgres://127.0.0.1/shop\nC=postgres://127.0.0.2/shop\n",
    );
    shop.setting.starts().await;
    let names = shop.servers.names();
    assert_eq!(names.len(), 1);
    let apart = || {
        shop.servers
            .apart
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(apart(), names);
    let found = shop.found();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|(_, missing)| missing.is_none()));
    assert!(found.iter().any(|(path, _)| path == "127.0.0.2:5432/shop"));
    assert_eq!(shop.listed().len(), 2);
    let failures = shop.noted().into_iter().filter_map(|note| note.3);
    assert_eq!(failures.count(), 0);

    shop.goes().await;
    assert!(shop.servers.names().is_empty());
    assert!(apart().is_empty());
    assert!(shop.listed().is_empty());
}

#[tokio::test]
async fn spec_serverdata_002_a_name_that_would_be_too_long() {
    let long = "n".repeat(50);
    let shop = Shop::with(&format!("A=postgres://localhost/{long}\n"));
    let folder = shop.setting.starts().await;
    assert!(!folder.join(".env").exists());
    assert!(shop.servers.names().is_empty());
    let found = shop.setting.databases().found;
    assert_eq!(found[0].path, ".env");
    assert_eq!(found[0].missing, Some(WhyMissing::Address));
}

#[tokio::test]
async fn spec_serverdata_003_each_says_why() {
    let shop = Shop::with(
        "A=postgres://localhost/a\nB=postgres://localhost/b\nC=postgres://localhost/c\nD=postgres://localhost/d\nE=postgres://db.example.com/e\n",
    );
    *shop.servers.fails.lock().unwrap() = BTreeMap::from([
        ("a".to_owned(), NotCopied::NotAllowed),
        ("b".to_owned(), NotCopied::TooLarge),
        ("c".to_owned(), NotCopied::NoProgram),
    ]);
    let folder = shop.setting.starts().await;
    let found = [
        ("localhost:5432/a", Some(WhyMissing::NotAllowed)),
        ("localhost:5432/b", Some(WhyMissing::TooLarge)),
        ("localhost:5432/c", Some(WhyMissing::NoProgram)),
        ("localhost:5432/d", None),
        ("db.example.com:5432/e", Some(WhyMissing::Shared)),
    ];
    assert_eq!(shop.found(), found.map(|(at, why)| (at.to_owned(), why)));
    let env = env_in(&folder);
    for name in ["a", "b", "c", "d"] {
        assert!(env.contains(&format!("localhost/{name}_nessa_")), "{env}");
    }
    assert!(env.contains("db.example.com/e\n"));
}

#[tokio::test]
async fn spec_serverdata_003_the_server_is_off() {
    let shop = Shop::with(TWO);
    shop.servers.turns(true);
    let folder = shop.setting.starts().await;
    assert!(!env_in(&folder).contains("/shop\n"));
    let off = Some(WhyMissing::ServerOff);
    assert_eq!(shop.found()[0], ("localhost:5432/shop".to_owned(), off));
}

#[tokio::test]
async fn spec_serverdata_004_goes_with_its_worktree() {
    let shop = Shop::with(TWO);
    shop.setting.starts().await;
    *shop.setting.chat.0.lock().unwrap() = ThreadStands::Open;
    shop.setting.own.look().await;
    assert_eq!(shop.servers.names().len(), 2);
    shop.goes().await;
    assert!(shop.servers.names().is_empty() && shop.listed().is_empty());
}

#[tokio::test]
async fn spec_serverdata_004_the_server_was_off() {
    let shop = Shop::with(TWO);
    shop.setting.starts().await;
    shop.servers.turns(true);
    shop.goes().await;
    assert_eq!((shop.servers.names().len(), shop.listed().len()), (2, 2));
    shop.servers.turns(false);
    shop.setting.own.look().await;
    assert!(shop.servers.names().is_empty() && shop.listed().is_empty());
}

#[tokio::test]
async fn spec_serverdata_004_a_name_that_is_taken() {
    let env = "A=postgres://localhost/shop\n";
    let shop = Shop::with(env);
    let folder = shop.setting.starts().await;
    let name = shop.servers.names().remove(0);
    shop.goes().await;
    assert!(!folder.exists());

    shop.servers.names.lock().unwrap().insert(name.clone());
    let again = shop.comes_back().await;
    assert_eq!(again, folder);
    let taken = Some(WhyMissing::InUse);
    assert_eq!(shop.found(), [("localhost:5432/shop".to_owned(), taken)]);
    assert!(shop.listed().is_empty());
    shop.goes().await;
    assert_eq!(shop.servers.names(), [name]);
}

#[tokio::test]
async fn spec_serverdata_004_nessa_stopped_meanwhile() {
    let shop = Shop::with("A=postgres://localhost/shop\n");
    shop.setting.starts().await;
    let listed = shop.list.read(CHAT).unwrap();
    shop.goes().await;
    shop.list.save(CHAT, &listed).unwrap();
    let name = listed[0].name.clone();
    shop.servers.names.lock().unwrap().insert(name);
    shop.setting.own.look().await;
    assert!(shop.servers.names().is_empty() && shop.listed().is_empty());
}

#[tokio::test]
async fn spec_serverdata_004_again_when_a_worktree_comes_back() {
    let shop = Shop::with("A=postgres://localhost/shop\n");
    shop.setting.starts().await;
    shop.servers.turns(true);
    shop.goes().await;
    shop.servers.turns(false);
    shop.comes_back().await;
    assert_eq!(shop.found(), [("localhost:5432/shop".to_owned(), None)]);
    assert_eq!(shop.servers.names(), shop.listed());
}

#[tokio::test]
async fn spec_serverdata_005_on_record() {
    let shop =
        Shop::with("A=postgres://me:secret@localhost/shop\nB=postgres://me:secret@localhost/big\n");
    let fails = BTreeMap::from([("big".to_owned(), NotCopied::TooLarge)]);
    *shop.servers.fails.lock().unwrap() = fails;
    shop.setting.starts().await;
    let name = shop.servers.names().remove(0);
    let listed = shop.list.read(CHAT).unwrap();
    shop.goes().await;
    let ending = name.strip_prefix("shop").unwrap();
    let none = || "none".to_owned();
    let dropped = |name: &str| {
        let before = format!("copy={name}{ending}; server=localhost:5432");
        (
            "server_database_dropped".to_owned(),
            before,
            none(),
            None,
            "nessa".to_owned(),
        )
    };
    let failed = "server=localhost:5432/big; missing".to_owned();
    let why = Some("too large".to_owned());
    let made = format!("server=localhost:5432/shop; copy={name}");
    let who = || "owner".to_owned();
    let expected = [
        (
            "server_database_not_copied".to_owned(),
            none(),
            failed,
            why,
            who(),
        ),
        (
            "server_database_copied".to_owned(),
            none(),
            made,
            None,
            who(),
        ),
        dropped("shop"),
    ];
    assert_eq!(shop.noted(), expected);
    let all = format!("{listed:?}{:?}", shop.setting.notes.0.lock().unwrap());
    assert!(!all.contains("secret"));
}

#[tokio::test]
async fn spec_serverdata_001_the_address_from_two_files() {
    let shop = Shop::with("S=postgresql://localhost:5433\n");
    let text = "A=${S}/shop\n";
    shop.setting.has(".env.local", text);
    let folder = shop.setting.starts().await;
    let name = shop.servers.names().remove(0);
    let now = std::fs::read_to_string(folder.join(".env.local")).unwrap();
    assert_eq!(now, text.replace("/shop", &format!("/{name}")));
    assert_eq!(shop.found(), [("localhost:5433/shop".to_owned(), None)]);
    shop.goes().await;
    let asked = shop.servers.addresses.lock().unwrap().clone();
    assert_eq!(asked, ["postgresql://localhost:5433/shop"; 2]);
    assert!(shop.servers.names().is_empty());
}

#[tokio::test]
async fn spec_serverdata_003_a_committed_file_that_names_one() {
    let shop = Shop::with("A=postgres://localhost/shop\n");
    let project = &shop.setting.world.project;
    shop.setting
        .has("web/.env.development", "B=postgres://localhost/shop\n");
    shop.setting
        .has("web/.env.test", "B=postgres://db.example.com/shop\n");
    let files = ["web/.env.development", "web/.env.test"];
    git(project, &["add", "-f", files[0], files[1]]);
    git(project, &["commit", "-qm", "Theirs"]);
    shop.setting.starts().await;
    let expected = [
        (files[0].to_owned(), Some(WhyMissing::Address)),
        ("localhost:5432/shop".to_owned(), None),
    ];
    let found = shop.setting.databases().found;
    let names: Vec<_> = found.iter().map(|one| one.name_there.clone()).collect();
    assert_eq!(names, [None, shop.servers.names().pop()]);
    let found = found.into_iter();
    let found: Vec<_> = found.map(|one| (one.path, one.missing)).collect();
    assert_eq!(found, expected);
}

#[tokio::test]
async fn spec_serverdata_003_when_the_files_cannot_be_looked_at() {
    let shop = Shop::with("A=postgres://localhost/shop\n");
    shop.setting.finds_nothing_out();
    shop.setting.starts().await;
    let databases = shop.setting.databases();
    assert!(!databases.is_all);
    assert_eq!(databases.found[0].path, "localhost:5432/shop");
    assert_eq!(databases.found[0].missing, None);
}

#[tokio::test]
async fn spec_serverdata_005_a_copy_that_stays() {
    let shop = Shop::with("A=postgres://localhost/shop\n");
    shop.setting.starts().await;
    shop.setting
        .has(".env", "A=postgres://localhost:5433/shop\n");
    shop.goes().await;
    shop.setting.own.look().await;
    let name = shop.servers.names().remove(0);
    let last = shop.noted().split_off(1);
    let same = format!("copy={name}; server=localhost:5432");
    let why = Some("the project no longer names its server".to_owned());
    let action = "server_database_not_dropped".to_owned();
    assert_eq!(
        last,
        [(action, same.clone(), same, why, "nessa".to_owned())]
    );
    shop.setting.has(".env", "B=postgres://localhost/another\n");
    shop.setting.own.look().await;
    assert!(shop.servers.names().is_empty() && shop.listed().is_empty());
}
