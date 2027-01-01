use super::super::directory_tools::tests::{access_over, grants_in, FILES};
use super::*;
use crate::application::{
    DirectoryDecisionRecord, DirectoryEntry, DirectoryGrantStore, DirectoryStoreError, FolderAsks,
    WalkRefusal, WalkedPath,
};
use std::{
    fs,
    os::unix::fs::symlink,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};

type Rows = Arc<Mutex<Vec<(&'static str, String, bool)>>>;

struct Noted {
    grants: Box<dyn DirectoryGrantStore>,
    rows: Rows,
}

impl DirectoryGrantStore for Noted {
    fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
        self.grants.constraint(subject)
    }
    fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError> {
        self.grants.share(subject, resource, grant, change)
    }
    fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError> {
        self.grants.revoke(subject, change)
    }
    fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError> {
        let row = (record.operation, record.target.clone(), record.allowed);
        self.rows.lock().unwrap().push(row);
        self.grants.record(record)
    }
    fn list(&self) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError> {
        self.grants.list()
    }
}

#[derive(Default)]
struct Meddling {
    puts: Option<PathBuf>,
}

struct Meddled {
    path: Box<dyn WalkedPath>,
    puts: Option<PathBuf>,
}

impl DirectoryFiles for Meddling {
    fn folder(&self, path: &str) -> Result<String, WalkRefusal> {
        FILES.folder(path)
    }
    fn place(&self, path: &str) -> Option<String> {
        FILES.place(path)
    }
    fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
        let path = FILES.walk(root, path)?;
        let puts = self.puts.clone();
        Ok(Box::new(Meddled { path, puts }))
    }
}

impl WalkedPath for Meddled {
    fn list(&self, max: usize) -> Result<Vec<DirectoryEntry>, WalkRefusal> {
        self.path.list(max)
    }
    fn read(&self, max: u64) -> Result<Vec<u8>, WalkRefusal> {
        let read = self.path.read(max);
        std::thread::sleep(Duration::from_millis(100));
        if let Some(file) = &self.puts {
            fs::write(file, "the person's").unwrap();
        }
        read
    }
    fn write(&self, bytes: &[u8]) -> Result<(), WalkRefusal> {
        self.path.write(bytes)
    }
    fn create(&self, bytes: &[u8]) -> Result<(), WalkRefusal> {
        self.path.create(bytes)
    }
    fn replace(&self, was: &[u8], bytes: &[u8]) -> Result<(), WalkRefusal> {
        self.path.replace(was, bytes)
    }
}

struct Computer {
    access: DirectoryAccess,
    files: Meddling,
    rows: Rows,
    base: PathBuf,
    changes: AtomicU64,
    _dir: tempfile::TempDir,
}

fn project(id: &str) -> ChannelId {
    ChannelId::new(&format!("ch_{id}")).unwrap()
}

fn computer() -> Computer {
    let dir = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(dir.path()).unwrap();
    let grants = Box::new(grants_in(&base));
    fs::create_dir(base.join("design")).unwrap();
    fs::write(base.join("design/notes.md"), "one two two").unwrap();
    fs::write(base.join("secret"), "outside").unwrap();
    let rows = Rows::default();
    let store = Arc::new(Noted {
        grants,
        rows: rows.clone(),
    });
    Computer {
        access: access_over(store),
        files: Meddling::default(),
        rows,
        base,
        changes: AtomicU64::new(0),
        _dir: dir,
    }
}

impl Computer {
    fn at(&self, path: &str) -> String {
        self.base.join(path).to_str().unwrap().to_owned()
    }

    fn change(&self) -> DirectoryChange {
        let change = self.changes.fetch_add(1, Ordering::SeqCst);
        DirectoryChange {
            initiator: "ada".into(),
            surface: "desktop".into(),
            request: format!("change-{change}"),
        }
    }

    fn link(&self, project: &ChannelId, path: &str) {
        let path = self.at(path);
        let both = [DirectoryCapability::Read, DirectoryCapability::Write];
        let grant = DirectoryGrant::new(DirectoryCapabilities::new(&both).unwrap(), vec![]);
        self.access
            .share(
                &link_of(project, &path).unwrap(),
                &DirectoryResource::from_canonical("local".into(), path).unwrap(),
                &grant.unwrap(),
                &self.change(),
            )
            .unwrap();
    }

    fn unlink(&self, project: &ChannelId, path: &str) {
        let link = link_of(project, &self.at(path)).unwrap();
        assert!(self.access.revoke(&link, &self.change()).unwrap().is_some());
    }

    fn asks(&self, project: &ChannelId, request: FolderRequest) -> Result<String, String> {
        let call = DirectoryCall {
            conversation: "chat".into(),
            call: "call".into(),
            initiator: "ada".into(),
            surface: "box".into(),
        };
        use_folder(&self.access, &self.files, project, &request, &call)
    }

    fn read(&self, project: &ChannelId, path: &str) -> Result<serde_json::Value, String> {
        let path = self.at(path);
        let read = self.asks(project, FolderRequest::Read { path, offset: 0 });
        read.map(|read| serde_json::from_str(&read).unwrap())
    }

    fn write(
        &self,
        project: &ChannelId,
        path: &str,
        content: &str,
        version: Option<&str>,
    ) -> Result<String, String> {
        self.asks(
            project,
            FolderRequest::Write {
                path: self.at(path),
                content: content.into(),
                version: version.map(Into::into),
            },
        )
    }

    fn holds(&self, path: &str) -> String {
        fs::read_to_string(self.base.join(path)).unwrap()
    }
}

#[test]
fn spec_folderlink_001_nothing_opens_before_the_link_or_after_it_is_taken_back() {
    let computer = computer();
    let (ours, other) = (project("aaaaaaaaaa"), project("bbbbbbbbbb"));
    let refused = Err(NOT_LINKED.to_owned());
    assert_eq!(computer.read(&ours, "design/notes.md"), refused);

    computer.link(&ours, "design");
    let read = computer.read(&ours, "design/notes.md").unwrap();
    assert_eq!(read["content"], "one two two");
    assert_eq!(computer.read(&other, "design/notes.md"), refused);
    assert_eq!(computer.read(&ours, "secret"), refused);

    computer.unlink(&ours, "design");
    assert_eq!(computer.read(&ours, "design/notes.md"), refused);
    computer.link(&ours, "design");
    assert!(computer.read(&ours, "design/notes.md").is_ok());
}

#[test]
fn spec_wtclear_001_a_folder_is_lent_until_it_is_taken_back() {
    let computer = computer();
    let lent = || computer.access.folders_lent().unwrap();
    let ours = project("aaaaaaaaaa");
    assert!(lent().is_empty());
    computer.link(&ours, "design");
    assert_eq!(lent(), [computer.base.join("design")]);
    computer.unlink(&ours, "design");
    assert!(lent().is_empty());
}

#[test]
fn spec_folderlink_005_a_path_never_leaves_the_folder() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    symlink("../secret", computer.base.join("design/link")).unwrap();
    let refused = Err(NOT_LINKED.to_owned());
    assert_eq!(computer.read(&ours, "design/link"), refused);
    assert_eq!(
        computer.read(&ours, "design/../secret"),
        Err(NOT_A_PATH.to_owned())
    );
    assert_eq!(computer.read(&ours, "designs"), refused);
    symlink("..", computer.base.join("design/up")).unwrap();
    assert_eq!(
        computer.write(&ours, "design/up/new", "x", None),
        Err(NOT_LINKED.to_owned())
    );
    assert!(!computer.base.join("new").exists());
}

#[test]
fn spec_folderlink_006_a_write_replaces_only_what_was_read() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    let read = computer.read(&ours, "design/notes.md").unwrap();
    let version = read["version"].as_str().unwrap();

    let blind = computer.write(&ours, "design/notes.md", "mine", None);
    assert!(blind.unwrap_err().starts_with("file_exists"));
    fs::write(computer.base.join("design/notes.md"), "the person's").unwrap();
    let late = computer.write(&ours, "design/notes.md", "mine", Some(version));
    assert!(late.unwrap_err().starts_with("file_changed"));
    assert_eq!(computer.holds("design/notes.md"), "the person's");

    let read = computer.read(&ours, "design/notes.md").unwrap();
    let written = computer.write(&ours, "design/notes.md", "mine", read["version"].as_str());
    let written: serde_json::Value = serde_json::from_str(&written.unwrap()).unwrap();
    assert_eq!(computer.holds("design/notes.md"), "mine");
    let again = computer.write(
        &ours,
        "design/notes.md",
        "more",
        written["version"].as_str(),
    );
    assert!(again.is_ok());
    computer.write(&ours, "design/new.md", "new", None).unwrap();
    assert_eq!(computer.holds("design/new.md"), "new");
    let gone = computer.write(&ours, "design/gone.md", "x", Some(version));
    assert!(gone.unwrap_err().starts_with("file_changed"));
}

#[test]
fn spec_folderlink_006_an_edit_changes_one_place_of_what_was_read() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    let read = computer.read(&ours, "design/notes.md").unwrap();
    let edit = |old: &str, version: &str| {
        computer.asks(
            &ours,
            FolderRequest::Edit {
                path: computer.at("design/notes.md"),
                old: old.into(),
                new: "1".into(),
                version: version.into(),
            },
        )
    };
    let version = read["version"].as_str().unwrap();
    assert!(edit("two", version)
        .unwrap_err()
        .starts_with("old_text_not_unique"));
    assert_eq!(edit("three", version).unwrap_err(), "old_text_not_found");
    assert_eq!(edit("", version).unwrap_err(), "old_text_empty");
    assert!(edit("one", "0").unwrap_err().starts_with("file_changed"));
    assert_eq!(computer.holds("design/notes.md"), "one two two");
    edit("one", version).unwrap();
    assert_eq!(computer.holds("design/notes.md"), "1 two two");
}

#[test]
fn spec_folderlink_003_a_refused_request_is_noted_as_well() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    let notes = computer.at("design/notes.md");
    let back = computer.at("design/../secret");
    computer.read(&ours, "design/notes.md").unwrap_err();
    computer
        .write(&ours, "design/notes.md", "x", None)
        .unwrap_err();
    computer.read(&ours, "design/../secret").unwrap_err();
    computer.link(&ours, "design");
    computer.read(&ours, "design/notes.md").unwrap();
    let rows = [
        ("read", notes.clone(), false),
        ("write", notes.clone(), false),
        ("read", back, false),
        ("read", notes, true),
    ];
    assert_eq!(*computer.rows.lock().unwrap(), rows);
}

#[test]
fn spec_folderlink_006_of_two_changes_at_once_one_is_made() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    let read = computer.read(&ours, "design/notes.md").unwrap();
    let version = read["version"].as_str();
    let write = |text| computer.write(&ours, "design/notes.md", text, version);
    let (one, two) = std::thread::scope(|threads| {
        let one = threads.spawn(|| write("one"));
        let two = threads.spawn(|| write("two"));
        (one.join().unwrap(), two.join().unwrap())
    });
    assert_ne!(one.is_ok(), two.is_ok());
    let kept = if one.is_ok() { "one" } else { "two" };
    assert_eq!(computer.holds("design/notes.md"), kept);
    let refused = one.err().or(two.err()).unwrap();
    assert!(refused.starts_with("file_changed"));
}

#[test]
fn spec_folderlink_006_a_file_made_in_the_meantime_is_left_alone() {
    let mut computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    computer.files.puts = Some(computer.base.join("design/new.md"));
    let written = computer.write(&ours, "design/new.md", "mine", None);
    assert!(written.unwrap_err().starts_with("file_exists"));
    assert_eq!(computer.holds("design/new.md"), "the person's");
}

#[test]
fn spec_folderlink_006_a_save_between_the_look_and_the_change_is_kept() {
    let mut computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    let read = computer.read(&ours, "design/notes.md").unwrap();
    let version = read["version"].as_str().unwrap().to_owned();
    let notes = computer.base.join("design/notes.md");
    computer.files.puts = Some(notes.clone());
    let written = computer.write(&ours, "design/notes.md", "mine", Some(&version));
    assert!(written.unwrap_err().starts_with("file_changed"));
    assert_eq!(computer.holds("design/notes.md"), "the person's");

    fs::write(&notes, "one two two").unwrap();
    let edit = FolderRequest::Edit {
        path: computer.at("design/notes.md"),
        old: "one".into(),
        new: "1".into(),
        version,
    };
    let edited = computer.asks(&ours, edit);
    assert!(edited.unwrap_err().starts_with("file_changed"));
    assert_eq!(computer.holds("design/notes.md"), "the person's");
}

#[test]
fn a_list_that_is_cut_says_so() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    let list = || {
        let path = computer.at("design");
        let page = computer.asks(&ours, FolderRequest::List { path, after: None });
        serde_json::from_str::<serde_json::Value>(&page.unwrap()).unwrap()
    };
    assert_eq!(list()["complete"], true);
    for number in 0..1000 {
        fs::write(computer.base.join(format!("design/{number}")), "").unwrap();
    }
    assert_eq!(list()["complete"], false);
}

#[test]
fn a_folder_is_listed_in_answers_that_fit() {
    let computer = computer();
    let ours = project("aaaaaaaaaa");
    computer.link(&ours, "design");
    for number in 0..900 {
        let name = format!("design/{number:03}-{}", "x".repeat(60));
        fs::write(computer.base.join(name), "").unwrap();
    }
    let (mut after, mut seen) = (None, 0);
    loop {
        let path = computer.at("design");
        let page = computer
            .asks(&ours, FolderRequest::List { path, after })
            .unwrap();
        assert!(page.len() <= crate::application::MAX_FOLDER_ANSWER_BYTES);
        let page: serde_json::Value = serde_json::from_str(&page).unwrap();
        seen += page["entries"].as_array().unwrap().len();
        after = page["after"].as_str().map(str::to_owned);
        if after.is_none() {
            break;
        }
    }
    assert_eq!(seen, 901);
}

fn ask(id: &str, conversation: &str, path: &str) -> FolderAsk {
    FolderAsk {
        id: id.into(),
        conversation: conversation.into(),
        project: project("aaaaaaaaaa"),
        path: path.into(),
        why: "the logo".into(),
    }
}

#[tokio::test(start_paused = true)]
async fn spec_folderlink_004_the_person_answers_once_and_silence_is_no() {
    let asks = Arc::new(FolderAsks::default());
    let wait = |ask| {
        let asks = asks.clone();
        tokio::spawn(async move {
            Ok::<_, String>(asks.open(ask)?.wait(Duration::from_secs(600)).await)
        })
    };
    let settle = || tokio::time::sleep(Duration::from_millis(1));

    let first = wait(ask("1", "chat", "/design"));
    settle().await;
    assert_eq!(asks.of("chat").unwrap().path, "/design");
    let second = wait(ask("2", "chat", "/other"));
    assert!(second
        .await
        .unwrap()
        .unwrap_err()
        .starts_with("ask_waiting"));
    assert_eq!(asks.find("1").unwrap().why, "the logo");
    assert!(asks.answer("1", FolderAskEnd::Denied));
    assert_eq!(first.await.unwrap(), Ok(FolderAskEnd::Denied));
    assert!(!asks.answer("1", FolderAskEnd::Allowed));

    let silent = wait(ask("3", "chat", "/design"));
    assert_eq!(silent.await.unwrap(), Ok(FolderAskEnd::NoAnswer));
    assert_eq!(asks.of("chat"), None);
}

#[tokio::test(start_paused = true)]
async fn spec_folderlink_004_a_question_does_not_end_while_it_is_being_answered() {
    let asks = Arc::new(FolderAsks::default());
    let most = Duration::from_secs(600);
    for answer in [
        Some(FolderAskEnd::Allowed),
        Some(FolderAskEnd::LeftProject),
        None,
    ] {
        let waiting = {
            let asks = asks.clone();
            tokio::spawn(async move {
                let mut asked = asks.open(ask("1", "chat", "/design"))?;
                Ok::<_, String>(asked.wait(most).await)
            })
        };
        tokio::time::sleep(Duration::from_secs(599)).await;
        let answering = asks.answering("1").await.unwrap();
        assert_eq!(answering.ask.path, "/design");
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(!waiting.is_finished());
        if let Some(answer) = answer {
            assert!(asks.answer("1", answer));
        }
        drop(answering);
        let end = answer.unwrap_or(FolderAskEnd::NoAnswer);
        assert_eq!(waiting.await.unwrap(), Ok(end));
        assert!(asks.answering("1").await.is_none());
    }
}

#[tokio::test]
async fn spec_folderlink_003_a_question_ends_as_it_was_answered() {
    let asks = Arc::new(FolderAsks::default());
    let open = || asks.open(ask("1", "chat", "/design")).unwrap();
    let mut asked = open();
    assert_eq!(asked.end(), FolderAskEnd::TakenBack);
    let again = asked.wait(Duration::from_secs(1)).await;
    assert_eq!(again, FolderAskEnd::TakenBack);
    assert_eq!(asked.end(), FolderAskEnd::TakenBack);
    let mut asked = open();
    let answering = asks.answering("1").await.unwrap();
    assert_eq!(asked.end(), FolderAskEnd::TakenBackDuringAnswer);
    drop(answering);
    assert_eq!(asked.end(), FolderAskEnd::TakenBackDuringAnswer);
    let mut asked = open();
    assert!(asks.answer("1", FolderAskEnd::Denied));
    assert_eq!(asked.end(), FolderAskEnd::Denied);
}

#[tokio::test(start_paused = true)]
async fn spec_folderlink_004_one_yes_answers_every_chat_that_waits_for_the_folder() {
    let asks = Arc::new(FolderAsks::default());
    let wait = |ask| {
        let asks = asks.clone();
        tokio::spawn(async move {
            Ok::<_, String>(asks.open(ask)?.wait(Duration::from_secs(600)).await)
        })
    };
    let one = wait(ask("1", "one", "/design"));
    let two = wait(ask("2", "two", "/design/logo"));
    let beside = wait(ask("3", "three", "/designs"));
    tokio::time::sleep(Duration::from_millis(1)).await;
    asks.linked(&project("bbbbbbbbbb"), "/design");
    assert!(asks.of("one").is_some());
    asks.linked(&project("aaaaaaaaaa"), "/design");
    assert_eq!(one.await.unwrap(), Ok(FolderAskEnd::Allowed));
    assert_eq!(two.await.unwrap(), Ok(FolderAskEnd::Allowed));
    assert!(asks.of("three").is_some());
    beside.abort();
    let _ = beside.await;
    assert_eq!(asks.of("three"), None);
}

#[test]
fn as_many_short_folders_as_one_answer_can_carry_may_be_linked() {
    let paths = |most: usize| {
        (0..most)
            .map(|n| format!("/tmp/f{n:04}"))
            .collect::<Vec<_>>()
    };
    assert!(fit_one_list(paths(2_000).iter()));
    assert!(!fit_one_list(paths(3_000).iter()));
}
