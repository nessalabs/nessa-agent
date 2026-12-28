use super::*;
use crate::application::{
    DirectoryAccess, DirectoryChange, DirectoryFiles, FolderAsk, FolderGrantError, FolderRequest,
    FolderUser, LinkedFolder, WalkRefusal, WalkedPath,
};
use std::{os::unix::fs::PermissionsExt, time::Duration};

struct Now;

impl nessa_auth_ports::application::ports::Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        1
    }
}

struct Project {
    real: Fixture,
    chat: ConversationId,
    project: crate::domain::ChannelId,
    folder: String,
    dir: tempfile::TempDir,
    gate: Arc<tokio::sync::Mutex<()>>,
}

struct Gated(Arc<tokio::sync::Mutex<()>>);

impl DirectoryFiles for Gated {
    fn folder(&self, path: &str) -> Result<String, WalkRefusal> {
        let _open = self.0.blocking_lock();
        LocalDirectoryFiles.folder(path)
    }

    fn place(&self, path: &str) -> Option<String> {
        LocalDirectoryFiles.place(path)
    }

    fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal> {
        LocalDirectoryFiles.walk(root, path)
    }
}

type Asking = tokio::task::JoinHandle<Result<String, String>>;

fn change(request: &str) -> DirectoryChange {
    DirectoryChange {
        initiator: "person".into(),
        surface: "desktop".into(),
        request: request.into(),
    }
}

impl Project {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let store = base.join("store");
        let folder = base.join("notes");
        for path in [&store, &folder] {
            std::fs::create_dir(path).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let clock = Arc::new(Now);
        let grants = SqliteDirectoryGrants::open(&store.join("grants.sqlite3"), clock);
        let access = DirectoryAccess::new(
            Arc::new(grants.unwrap()),
            Arc::new(CedarDirectoryPolicyEvaluator),
        );
        let gate = Arc::default();
        let files = Arc::new(Gated(Arc::clone(&gate)));
        let real = Fixture::with_wiring(|_, _, wiring| {
            wiring.directory_access = Some(crate::application::DirectoryAccessWiring {
                access: Arc::new(access),
                files,
            });
        });
        let project = real.channel("folders", None).await;
        let chat = new_id();
        real.service
            .arrives(
                chat.clone(),
                caller("person", "arrives"),
                arriving(&project),
            )
            .await
            .unwrap();
        Self {
            real,
            chat,
            project: project.id().clone(),
            folder: folder.to_str().unwrap().to_owned(),
            dir,
            gate,
        }
    }

    fn asks(&self, path: &str) -> Asking {
        let service = self.real.service.clone();
        let by = FolderUser {
            conversation: self.chat.clone(),
            machine: "box".into(),
            person: "person".into(),
            call: "call".into(),
        };
        let (path, why) = (path.to_owned(), "to read them".to_owned());
        tokio::spawn(async move {
            let ask = FolderRequest::Ask { path, why };
            service.use_linked_folder(by, ask).await
        })
    }

    fn answers(
        &self,
        ask: &FolderAsk,
        allow: bool,
    ) -> tokio::task::JoinHandle<Result<(), FolderGrantError>> {
        let (service, ask) = (self.real.service.clone(), ask.id.clone());
        tokio::spawn(async move {
            let who = caller("person", "answer");
            service
                .answer_folder_ask(&who, &ask, allow, change("answer"), false)
                .await
        })
    }

    async fn notes_reach(&self, count: usize) {
        let reached = async {
            while self.notes().len() < count {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let reached = tokio::time::timeout(Duration::from_secs(30), reached).await;
        assert!(reached.is_ok(), "{:?}", self.notes());
    }

    fn last_note(&self) -> Option<String> {
        self.notes().pop().unwrap().2
    }

    fn notes(&self) -> Vec<(String, bool, Option<String>)> {
        let store = self.dir.path().join("store/grants.sqlite3");
        let store = nessa_data::local::rusqlite::Connection::open(store).unwrap();
        let mut notes = store
            .prepare("SELECT target, allowed, reason FROM directory_decisions ORDER BY sequence")
            .unwrap();
        let notes = notes
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap();
        notes.collect::<Result<_, _>>().unwrap()
    }

    async fn waits(&self) -> (Asking, FolderAsk) {
        let asking = self.asks(&self.folder);
        loop {
            if let Some(ask) = self.real.service.folder_ask(&self.chat.to_string()) {
                return (asking, ask);
            }
            assert!(!asking.is_finished());
            tokio::task::yield_now().await;
        }
    }

    async fn links(&self, paired: bool) -> Result<Vec<LinkedFolder>, FolderGrantError> {
        let who = caller("person", "list");
        let service = &self.real.service;
        service
            .linked_folders(&who, &self.project, change("list"), paired)
            .await
    }
}

#[tokio::test]
async fn spec_folderlink_003_a_question_nobody_answered_is_noted() {
    let at = Project::new().await;
    let (asking, _) = at.waits().await;
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    let (asking, _) = at.waits().await;
    tokio::time::pause();
    let silent = asking.await.unwrap().unwrap_err();
    assert!(silent.starts_with("no_answer"));
    let note = |allowed, why: Option<&str>| (at.folder.clone(), allowed, why.map(Into::into));
    let back = Some("taken back before the person answered");
    let silent = Some("the person didn't answer");
    let kept = [
        note(true, None),
        note(false, back),
        note(true, None),
        note(false, silent),
    ];
    assert_eq!(at.notes(), kept);
    tokio::time::resume();
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_003_a_question_stopped_while_the_folder_is_looked_up_is_noted() {
    let at = Project::new().await;
    let held = at.gate.lock().await;
    let asking = at.asks(&at.folder);
    at.notes_reach(1).await;
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    drop(held);
    at.notes_reach(2).await;
    assert_eq!(at.last_note(), Some("the person wasn't asked".into()));
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_003_an_answer_given_as_the_agent_stops_is_how_it_ended() {
    let at = Project::new().await;
    let (asking, ask) = at.waits().await;
    assert_eq!(at.answers(&ask, false).await.unwrap(), Ok(()));
    asking.abort();
    let _ = asking.await;
    assert_eq!(at.notes().len(), 2);
    assert_eq!(at.last_note(), None);

    let (asking, ask) = at.waits().await;
    let held = at.gate.lock().await;
    let yes = at.answers(&ask, true);
    at.notes_reach(4).await;
    asking.abort();
    let _ = asking.await;
    let why = "taken back while the person's answer was carried out";
    assert_eq!(at.last_note(), Some(why.into()));
    drop(held);
    assert_eq!(yes.await.unwrap(), Ok(()));
    assert_eq!(at.links(false).await.unwrap().len(), 1);
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_003_a_chat_that_left_the_project_is_not_told_the_person_said_no() {
    let at = Project::new().await;
    let (asking, ask) = at.waits().await;
    let store = at.real.service.channel_store().unwrap();
    store.forget(&at.chat).await.unwrap();
    assert_eq!(
        at.answers(&ask, true).await.unwrap(),
        Err(FolderGrantError::Gone)
    );
    let told = asking.await.unwrap().unwrap_err();
    assert!(told.starts_with("left_project"));
    assert_eq!(at.last_note(), Some("the chat left the project".into()));
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_004_a_yes_that_takes_long_still_counts_and_only_once() {
    let at = Project::new().await;
    let (asking, ask) = at.waits().await;
    let held = at.gate.lock().await;
    let first = at.answers(&ask, true);
    at.notes_reach(2).await;
    let second = at.answers(&ask, false);
    tokio::time::pause();
    tokio::time::advance(crate::application::FOLDER_ASK_WAIT * 2).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    tokio::time::resume();
    assert!(!asking.is_finished());
    drop(held);
    assert_eq!(first.await.unwrap(), Ok(()));
    assert_eq!(second.await.unwrap(), Err(FolderGrantError::Gone));
    assert!(asking.await.unwrap().is_ok());
    assert_eq!(at.notes().len(), 2);
    assert!(at.asks(&at.folder).await.unwrap().is_ok());
    let why = "the person wasn't asked: the folder is linked already";
    assert_eq!(at.last_note(), Some(why.into()));
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_004_a_yes_links_only_the_folder_that_was_shown() {
    let at = Project::new().await;
    let (asking, ask) = at.waits().await;
    let private = at.dir.path().join("private");
    std::fs::create_dir(&private).unwrap();
    std::fs::remove_dir(&at.folder).unwrap();
    std::os::unix::fs::symlink(&private, &at.folder).unwrap();
    let who = caller("person", "answer");
    let service = &at.real.service;
    let yes = || service.answer_folder_ask(&who, &ask.id, true, change("yes"), false);
    assert_eq!(
        yes().await,
        Err(FolderGrantError::Unusable(WalkRefusal::Missing))
    );
    let store = at.dir.path().join("store/grants.sqlite3");
    let store = nessa_data::local::rusqlite::Connection::open(store).unwrap();
    let of = "SELECT conversation FROM directory_decisions ORDER BY sequence DESC LIMIT 1";
    let of: String = store.query_row(of, [], |row| row.get(0)).unwrap();
    assert_eq!(of, at.chat.to_string());
    let notes = at.notes();
    assert!(notes[1].2.as_ref().unwrap().contains("leads elsewhere"));
    assert!(notes.iter().all(|(named, ..)| *named == at.folder));
    assert_eq!(at.links(false).await, Ok(Vec::new()));
    assert!(!asking.is_finished());
    std::fs::remove_file(&at.folder).unwrap();
    std::fs::create_dir(&at.folder).unwrap();
    assert_eq!(yes().await, Ok(()));
    assert!(asking.await.unwrap().is_ok());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn folders_linked_at_once_still_fit_one_list() {
    let at = Project::new().await;
    let deep = format!("{}/{}", at.folder, vec!["x".repeat(200); 4].join("/"));
    let links = (0..80).map(|number| {
        let path = format!("{deep}/{number}");
        std::fs::create_dir_all(&path).unwrap();
        let (service, project) = (at.real.service.clone(), at.project.clone());
        tokio::spawn(async move {
            let who = caller("person", "link");
            let change = change(&format!("link-{number}"));
            service
                .link_folder(&who, &project, path, change, false)
                .await
        })
    });
    let links = futures_util::future::join_all(links).await;
    let is_full = |one: &Result<_, _>| *one == Err(FolderGrantError::TooMany);
    let links: Vec<_> = links.into_iter().map(Result::unwrap).collect();
    assert!(links.iter().any(is_full));
    assert!(links.iter().all(|one| one.is_ok() || is_full(one)));
    let listed = at.links(false).await.unwrap();
    assert!(crate::application::fit_one_list(
        listed.iter().map(|one| &one.path)
    ));
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_009_only_the_projects_owner_here_answers_and_links() {
    let at = Project::new().await;
    let service = &at.real.service;
    let (asking, ask) = at.waits().await;
    for (who, paired) in [("person", true), ("other", false)] {
        for allow in [true, false] {
            let who = caller(who, "answer");
            let answered = service
                .answer_folder_ask(&who, &ask.id, allow, change("no"), paired)
                .await;
            assert_eq!(answered, Err(FolderGrantError::NotAllowed));
        }
        let who = caller(who, "link");
        let linked = service
            .link_folder(&who, &at.project, at.folder.clone(), change("no"), paired)
            .await;
        assert_eq!(linked, Err(FolderGrantError::NotAllowed));
    }
    assert_eq!(at.links(false).await, Ok(Vec::new()));
    assert_eq!(at.links(true).await, Err(FolderGrantError::NotAllowed));
    assert!(!asking.is_finished());

    let owner = caller("person", "answer");
    let no = service.answer_folder_ask(&owner, &ask.id, false, change("deny"), false);
    no.await.unwrap();
    assert!(asking.await.unwrap().unwrap_err().starts_with("denied"));
    at.real.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_folderlink_004_yes_links_the_folder_until_it_is_taken_back() {
    let at = Project::new().await;
    let service = &at.real.service;
    let gone = at.asks("/nowhere/at/all").await.unwrap().unwrap_err();
    assert!(gone.starts_with("cannot_link"));
    let (asking, ask) = at.waits().await;
    assert_eq!(ask.path, at.folder);
    let more = at.asks(&at.folder).await.unwrap().unwrap_err();
    assert!(more.starts_with("ask_waiting"));

    let owner = caller("person", "answer");
    let yes = service.answer_folder_ask(&owner, &ask.id, true, change("yes"), false);
    yes.await.unwrap();
    assert!(asking.await.unwrap().is_ok());
    let path = at.folder.clone();
    assert_eq!(at.links(false).await, Ok(vec![LinkedFolder { path }]));
    assert!(at.asks(&at.folder).await.unwrap().is_ok());

    let spelled = format!("{}/", at.folder);
    let back = service.unlink_folder(&owner, &at.project, &spelled, change("back"), true);
    assert_eq!(back.await, Err(FolderGrantError::NotAllowed));
    let back = service.unlink_folder(&owner, &at.project, &spelled, change("back"), false);
    assert_eq!(back.await, Ok(true));
    assert_eq!(at.links(false).await, Ok(Vec::new()));
    at.real.service.shutdown().await.unwrap();
}
