use async_trait::async_trait;
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, MessageKind, Resumption},
    tools::ToolStatus,
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_away::{
    application::{
        Ask, AskForSignIn, AwayAudit, AwayRecords, AwaySettings, Aways, CallsAs, FarMachine, Files,
        GatewayChoice, Machines, MoveFailure, Opened, Place, Setups, SignIn, SignIns, ThreadStands,
        Threads, Told, Turn, Worktrees,
    },
    domain::{AwayError, AwayEvent, AwayRecord, KnownMachine, LentKey},
    infrastructure::{
        Carrier, FileAwayRecords, FileChoice, FileSetupRecords, GitWorktrees, LocalSetupFiles,
    },
};
use nessa_away_core::{Stands, Work};
use nessa_contract_machines::shapes as machines;
use nessa_contract_sessions::shapes;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tempfile::TempDir;
use tokio::sync::watch;
use tokio::sync::{oneshot, Notify};
use workspace_sdk::moving::{Folder, IFolder};

pub const THREAD: &str = "11111111-2222-4333-8444-555555555555";
pub const THEIRS: &str = "their-box";
pub const ANOTHER: &str = "their-other-box";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Answers(&'static str),
    Fails(&'static str),
    Breaks(&'static str),
    Echoes,
    Runs,
    Asks,
    Garbage,
    EndsFirst(&'static str, Box<Does>),
}

#[async_trait]
pub trait FarChats: Send + Sync {
    async fn answer(&self, method: &str, params: &Value) -> Result<Value, AwayError>;
}

#[derive(Default)]
pub struct Far {
    pub chats: Mutex<BTreeMap<String, Arc<dyn FarChats>>>,
    pub answers_lost: Mutex<Vec<&'static str>>,
    pub does: Mutex<Vec<Does>>,
    pub always: Mutex<Option<Does>>,
    pub calls: Mutex<Vec<(String, Value)>>,
    pub lost: Mutex<u32>,
    pub loses: Mutex<Vec<&'static str>>,
    pub never_stops: Mutex<bool>,
    pub refuses: Mutex<BTreeMap<&'static str, AwayError>>,
    pub folders_lost: Mutex<bool>,
    pub writes: Mutex<Vec<(String, &'static str)>>,
    root: Mutex<PathBuf>,
    text: Mutex<String>,
    turn: Mutex<Option<(String, Does, &'static str)>>,
    earlier: Mutex<Vec<Value>>,
    at_work: Mutex<Option<String>>,
    held: Mutex<Option<Held>>,
}

type Held = (&'static str, Arc<Notify>, oneshot::Receiver<()>);

impl Far {
    pub fn holds(&self, method: &'static str) -> (Arc<Notify>, oneshot::Sender<()>) {
        let reached = Arc::new(Notify::new());
        let (release, released) = oneshot::channel();
        *self.held.lock().unwrap() = Some((method, reached.clone(), released));
        (reached, release)
    }
}

fn taken(names: &Mutex<Vec<&'static str>>, method: &str) -> bool {
    let mut names = names.lock().unwrap();
    let at = names.iter().position(|name| *name == method);
    at.map(|at| names.remove(at)).is_some()
}

impl Far {
    pub fn asked(&self, method: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    pub fn does(&self, next: impl IntoIterator<Item = Does>) {
        self.does.lock().unwrap().extend(next);
    }

    fn answer(&self, method: &str, params: &Value) -> Value {
        let mut turn = self.turn.lock().unwrap();
        match method {
            "projects.create" => {
                *self.root.lock().unwrap() = params["folder"].as_str().unwrap().into();
                json!({"project": {
                    "owner": {"kind": "person", "id": "owner"}, "projectId": "far-channel",
                    "name": params["name"], "folder": params["folder"], "folderMade": false,
                    "agent": params["agent"], "model": params["model"],
                    "approvalMode": params["approvalMode"], "notes": "", "createdAtMs": 1,
                    "coordinatorSessionId": null, "coordinatorOn": false, "ownBranches": true,
                    "place": {"revision": 1, "homeBox": null, "twins": []}, "twinOf": null,
                }})
            }
            "sessions.send" => {
                let mut does = self.does.lock().unwrap();
                let next = if does.is_empty() {
                    let always = self.always.lock().unwrap().clone();
                    always.unwrap_or(Does::Answers("done"))
                } else {
                    does.remove(0)
                };
                *self.text.lock().unwrap() = params["text"].as_str().unwrap().into();
                for (name, text) in self.writes.lock().unwrap().drain(..) {
                    std::fs::write(self.root.lock().unwrap().join(name), text).unwrap();
                }
                let id = params["turnId"].as_str().unwrap().to_owned();
                let mut at_work = self.at_work.lock().unwrap();
                assert!(
                    at_work.as_ref().is_none_or(|earlier| *earlier == id),
                    "{id} is sent beside {at_work:?}"
                );
                *at_work = Some(id.clone());
                *turn = Some((id, next, "running"));
                self.earlier.lock().unwrap().clear();
                json!({})
            }
            "turns.stop" => {
                if let Some(turn) = turn.as_mut() {
                    assert_eq!(params["turnId"], turn.0);
                    turn.2 = "stopping";
                }
                json!({})
            }
            "reviews.read" => {
                let review = json!({
                    "turnId": params["sessionId"], "permissionId": "p", "title": "Delete it",
                    "options": [
                        {"id": "yes", "effect": "allow"},
                        {"id": "never", "effect": "deny", "remembers": true},
                        {"id": "no", "effect": "deny"},
                    ],
                })
                .to_string();
                use base64::{engine::general_purpose::STANDARD, Engine};
                let from = params["offset"].as_u64().unwrap() as usize;
                let to = (from + 40).min(review.len());
                json!({
                    "offset": from,
                    "totalBytes": review.len(),
                    "data": STANDARD.encode(&review.as_bytes()[from..to]),
                })
            }
            "reviews.answer" => {
                if let Some(turn) = turn.as_mut() {
                    turn.1 = Does::Answers("done without it");
                }
                json!({})
            }
            "sessions.get" => {
                if *self.never_stops.lock().unwrap() {
                    if let Some(turn) = turn.as_mut().filter(|turn| turn.2 == "still stopping") {
                        turn.2 = "stopping";
                    }
                }
                let mut earlier = self.earlier.lock().unwrap();
                let mut view = view(&mut turn, &self.text.lock().unwrap(), &mut earlier);
                let ends = ["completed", "failed", "cancelled"];
                let last = &view["messages"][0];
                if ends.iter().any(|end| last["status"] == *end) && last["retryOwed"] != true {
                    *self.at_work.lock().unwrap() = None;
                }
                if let Some(messages) = view.get_mut("messages").and_then(Value::as_array_mut) {
                    messages.splice(0..0, earlier.iter().cloned());
                }
                view
            }
            _ => json!({}),
        }
    }
}

fn view(
    turn: &mut Option<(String, Does, &'static str)>,
    asked: &str,
    earlier: &mut Vec<Value>,
) -> Value {
    if let Some((id, Does::EndsFirst(first, next), status @ "again")) = turn {
        let successor = Resumption::of(&ExecutionId::new(id.clone()).unwrap())
            .successor()
            .unwrap();
        earlier.push(json!({
            "turnId": id, "turn": 1, "userText": asked, "status": first, "attachments": [],
            "files": [],
            "parts": [{"offset": 0, "kind": "text", "text": "begun", "toolId": "", "noticeId": ""}],
        }));
        *status = "running";
        *turn = Some((successor.as_str().into(), next.as_ref().clone(), "running"));
    }
    let Some((id, does, status)) = turn else {
        return json!({"messages": []});
    };
    let message = |status: &str, text: &str, error: Option<&str>| {
        json!({"messages": [{
            "turnId": id, "turn": 1, "userText": asked, "status": status, "error": error,
            "attachments": [], "files": [],
            "parts": [{"offset": 0, "kind": "text", "text": text, "toolId": "", "noticeId": ""}],
        }]})
    };
    match does {
        _ if *status == "stopping" => {
            *status = "still stopping";
            message("running", "working", None)
        }
        _ if *status == "still stopping" => {
            *status = "cancelled";
            message("running", "working", None)
        }
        _ if *status == "cancelled" => message("cancelled", "working", None),
        Does::Answers(text) if *status == "running" => {
            let half = &text[..text.len() / 2];
            let half = message("running", half, None);
            *status = "answered";
            half
        }
        Does::Answers(text) => message("completed", text, None),
        Does::Echoes => message("completed", asked, None),
        Does::Breaks(text) if *status == "running" && !text.is_empty() => {
            *status = "breaking";
            message("running", text, None)
        }
        Does::Breaks(_) => {
            *does = Does::Fails("it is gone");
            Value::Null
        }
        Does::Fails(why) => message("failed", "", Some(*why)),
        Does::Runs => message("running", "working", None),
        Does::EndsFirst(first, _) => {
            *status = "again";
            let mut view = message(first, "begun", Some("overloaded"));
            view["messages"][0]["retryOwed"] = json!(true);
            view
        }
        Does::Asks => {
            let mut view = message("running", "", None);
            view["permissions"] = json!([{"reviewId": "r", "origin": "agent", "toolName": "Bash"}]);
            view
        }
        Does::Garbage => {
            *does = Does::Fails("");
            json!("nothing to read")
        }
    }
}

#[derive(Default)]
pub struct Cloud {
    pub root: PathBuf,
    pub far: Arc<Far>,
    pub refuses: Mutex<Option<AwayError>>,
    pub unready: Mutex<bool>,
    pub unseen: Mutex<bool>,
    pub boxes: Mutex<BTreeMap<String, Stands>>,
    pub done: Mutex<Vec<String>>,
    pub wakes: Mutex<usize>,
    in_use: Mutex<Weak<Reached>>,
}

impl Cloud {
    pub fn log(&self) -> Vec<String> {
        self.done.lock().unwrap().clone()
    }

    fn say(&self, what: &str) {
        self.done.lock().unwrap().push(what.to_owned());
    }
}

pub struct CloudPort(pub Arc<Cloud>);

struct Reached(Arc<Cloud>, String);

#[async_trait]
impl Machines for CloudPort {
    async fn known(&self) -> Result<Vec<KnownMachine>, AwayError> {
        let boxes = self.0.boxes.lock().unwrap();
        Ok(boxes
            .keys()
            .filter(|id| [THEIRS, ANOTHER].contains(&id.as_str()))
            .map(|id| KnownMachine {
                id: id.clone(),
                name: "A box".into(),
            })
            .collect())
    }
    async fn can_make(&self) -> Result<(), AwayError> {
        self.0.refuses.lock().unwrap().clone().map_or(Ok(()), Err)
    }
    async fn stands(&self, id: &str) -> Result<Option<Stands>, AwayError> {
        if *self.0.unseen.lock().unwrap() {
            return Err(AwayError::Lost("no answer".into()));
        }
        Ok(self.0.boxes.lock().unwrap().get(id).copied())
    }
    async fn make(&self, id: &str, _: &str, _: &str) -> Result<(), AwayError> {
        self.0.say("make");
        let mut boxes = self.0.boxes.lock().unwrap();
        boxes.insert(id.into(), Stands::MayRun);
        Ok(())
    }
    async fn reach(&self, id: &str, _: &str) -> Result<Arc<dyn FarMachine>, AwayError> {
        let mut boxes = self.0.boxes.lock().unwrap();
        let Some(stands) = boxes.get_mut(id) else {
            return Err(AwayError::MachineGone);
        };
        *stands = Stands::MayRun;
        let mut in_use = self.0.in_use.lock().unwrap();
        if let Some(shared) = in_use.upgrade().filter(|one| one.1 == id) {
            return Ok(shared);
        }
        *self.0.wakes.lock().unwrap() += 1;
        let reached = Arc::new(Reached(self.0.clone(), id.into()));
        *in_use = Arc::downgrade(&reached);
        Ok(reached)
    }
    async fn stop(&self, id: &str, _: &str) -> Result<bool, AwayError> {
        if *self.0.unready.lock().unwrap() {
            return Ok(false);
        }
        self.0.say("stop");
        self.0
            .boxes
            .lock()
            .unwrap()
            .insert(id.into(), Stands::Rests);
        Ok(true)
    }
    async fn delete(&self, id: &str, _: &str) -> Result<bool, AwayError> {
        if self.0.boxes.lock().unwrap().remove(id).is_some() {
            self.0.say("delete");
        }
        Ok(true)
    }
}

#[async_trait]
impl FarMachine for Reached {
    async fn home(&self) -> Result<String, AwayError> {
        Ok(self.0.root.join(&self.1).display().to_string())
    }
    async fn folder(&self, root: &str) -> Result<Arc<dyn IFolder>, AwayError> {
        if *self.0.far.folders_lost.lock().unwrap() {
            return Err(AwayError::Lost("no answer".into()));
        }
        let at = self.0.root.join(&self.1).join(root);
        std::fs::create_dir_all(&at).unwrap();
        Ok(Arc::new(Folder::open(at).unwrap()))
    }
    async fn call(&self, who: CallsAs, method: &str, params: Value) -> Result<Value, AwayError> {
        let far = &self.0.far;
        let is_a_chat = far.chats.lock().unwrap().contains_key(&self.1);
        assert_eq!(who == CallsAs::Window, is_a_chat, "{method} as {who:?}");
        {
            let mut lost = far.lost.lock().unwrap();
            if *lost > 0 {
                *lost -= 1;
                return Err(AwayError::Lost("no answer".into()));
            }
        }
        if taken(&far.loses, method) {
            return Err(AwayError::Lost("no answer".into()));
        }
        let refused = far.refuses.lock().unwrap().remove(method);
        if let Some(refused) = refused {
            if refused == AwayError::NoSession {
                *far.turn.lock().unwrap() = None;
                *far.at_work.lock().unwrap() = None;
            }
            return Err(refused);
        }
        assert_eq!(asked_as_agreed(method, &params), Ok(()), "{method}");
        let held = far.held.lock().unwrap().take_if(|held| held.0 == method);
        if let Some((_, reached, release)) = held {
            reached.notify_one();
            let _ = release.await;
        }
        let chats = far.chats.lock().unwrap().get(&self.1).cloned();
        let answer = match chats
            .filter(|_| method.starts_with("sessionCopies.") || method.starts_with("folderCalls."))
        {
            Some(chats) => chats.answer(method, &params).await?,
            None => far.answer(method, &params),
        };
        if taken(&far.answers_lost, method) {
            return Err(AwayError::Lost("no answer".into()));
        }
        if answer.is_null() {
            return Err(AwayError::Refused("it is gone".into()));
        }
        assert_eq!(answered_as_agreed(method, &answer), Ok(()), "{method}");
        far.calls.lock().unwrap().push((method.into(), params));
        Ok(answer)
    }
}

fn is<T: DeserializeOwned>(value: &Value) -> Result<(), String> {
    serde_json::from_value::<T>(value.clone())
        .map(drop)
        .map_err(|error| error.to_string())
}

fn asked_as_agreed(method: &str, params: &Value) -> Result<(), String> {
    match method {
        "projects.create" => is::<shapes::ProjectsCreateParams>(params),
        "projects.setOwnBranches" => is::<shapes::ProjectsSetOwnBranchesParams>(params),
        "sessions.create" => is::<shapes::SessionsCreateParams>(params),
        "sessions.setApprovalMode" => is::<shapes::SessionsSetApprovalModeParams>(params),
        "sessions.setModel" => is::<shapes::SessionsSetModelParams>(params),
        "sessions.send" => is::<shapes::SessionSendParams>(params),
        "turns.stop" => is::<shapes::TurnsStopParams>(params),
        "sessions.get" => is::<shapes::SessionsGetParams>(params),
        "reviews.read" => is::<shapes::ReviewsReadParams>(params),
        "reviews.answer" => is::<shapes::ReviewsAnswerParams>(params),
        "awayKeys.lend" => is::<machines::AwayKeyLendParams>(params),
        "sessions.delete" => is::<shapes::SessionsDeleteParams>(params),
        "sessionCopies.get" => is::<machines::SessionCopiesGetParams>(params),
        "sessionCopies.add" => is::<machines::SessionCopiesAddParams>(params),
        "sessionCopies.open" => is::<machines::SessionCopiesOpenParams>(params),
        "sessionCopies.close" => is::<machines::SessionCopiesCloseParams>(params),
        "sessionCopies.pack" => is::<machines::SessionCopiesPackParams>(params),
        "sessionCopies.delete" => is::<machines::SessionCopiesDeleteParams>(params),
        "folderCalls.take" => is::<machines::FolderCallsTakeParams>(params),
        "folderCalls.answer" => is::<machines::FolderCallsAnswerParams>(params),
        other => Err(format!("{other} isn't agreed")),
    }
}

fn answered_as_agreed(method: &str, answer: &Value) -> Result<(), String> {
    match method {
        "projects.create" => is::<shapes::ProjectsCreateResult>(answer),
        "reviews.read" => is::<shapes::ReviewsReadResult>(answer),
        "folderCalls.take" => is::<machines::FolderCallsTakeResult>(answer),
        "sessions.get" if answer.is_object() => {
            is::<Vec<shapes::SessionMessage>>(&answer["messages"])?;
            match answer.get("permissions") {
                Some(waiting) => is::<Vec<shapes::SessionReviewEntry>>(waiting),
                None => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

#[derive(Default)]
pub struct Notes(pub Mutex<Vec<AwayEvent>>, pub Mutex<Option<&'static str>>);

impl AwayAudit for Notes {
    fn record(&self, event: &AwayEvent) -> Result<(), AwayError> {
        if self
            .1
            .lock()
            .unwrap()
            .is_some_and(|action| action == event.action)
        {
            return Err(AwayError::Unrecorded("the disk is full".into()));
        }
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }
}

pub type Loan = (Option<String>, Result<(), &'static str>);

#[derive(Default)]
pub struct Keys {
    pub saved: Mutex<Option<Result<String, String>>>,
    pub taken: Mutex<Vec<AskForSignIn>>,
    pub ended: Mutex<Vec<Loan>>,
    pub unrecorded: Mutex<bool>,
}

#[async_trait]
impl SignIns for Keys {
    async fn is_there(&self, _: &AskForSignIn) -> Result<(), AwayError> {
        match &*self.saved.lock().unwrap() {
            Some(Err(why)) => Err(AwayError::NoSignIn(why.clone())),
            _ => Ok(()),
        }
    }
    async fn take(&self, ask: &AskForSignIn) -> Result<SignIn, AwayError> {
        self.is_there(ask).await?;
        self.taken.lock().unwrap().push(ask.clone());
        Ok(match &*self.saved.lock().unwrap() {
            Some(Ok(key)) if ask.made_for_it => SignIn::Lent {
                id: key[key.len() - 4..].to_owned(),
                key: LentKey::new(key.clone().into()).unwrap(),
            },
            _ => SignIn::ItsOwn,
        })
    }
    async fn lent(
        &self,
        ask: &AskForSignIn,
        ended: Result<(), &'static str>,
    ) -> Result<(), AwayError> {
        let mut all = self.ended.lock().unwrap();
        all.push((ask.machine.clone(), ended));
        match *self.unrecorded.lock().unwrap() {
            true => Err(AwayError::NoSignIn("Not on record.".into())),
            false => Ok(()),
        }
    }
}

pub struct Standing(pub Mutex<ThreadStands>);

pub struct Used<F>(pub ThreadStands, pub F);

#[async_trait]
impl<F: Fn() -> Vec<PathBuf> + Send + Sync> Threads for Used<F> {
    async fn stands(&self, _: &str) -> Result<ThreadStands, AwayError> {
        Ok(self.0)
    }

    async fn folders_used(&self) -> Result<Vec<PathBuf>, AwayError> {
        Ok(self.1())
    }
}

#[async_trait]
impl Threads for Standing {
    async fn stands(&self, _: &str) -> Result<ThreadStands, AwayError> {
        Ok(*self.0.lock().unwrap())
    }

    async fn folders_used(&self) -> Result<Vec<PathBuf>, AwayError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
pub struct Heard(pub Mutex<Vec<ExecutionUpdate>>);

impl Told for Heard {
    fn tell(&self, update: ExecutionUpdate) {
        self.0.lock().unwrap().push(update);
    }
}

impl Heard {
    pub fn text(&self) -> String {
        let told = self.0.lock().unwrap();
        told.iter()
            .filter_map(|update| match update {
                ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                    Some(chunk.as_str().to_owned())
                }
                _ => None,
            })
            .collect()
    }

    pub fn steps(&self) -> Vec<(String, ToolStatus, String)> {
        let told = self.0.lock().unwrap();
        told.iter()
            .filter_map(|update| match update {
                ExecutionUpdate::Tool(tool) => Some((
                    tool.title().clone().unwrap_or_default(),
                    (*tool.status())?,
                    format!("{:?}", tool.content()),
                )),
                _ => None,
            })
            .collect()
    }
}

pub fn git(at: &Path, args: &[&str]) -> String {
    let ran = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(at)
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).unwrap().trim_end().to_owned()
}

struct Unmoved;

#[async_trait]
impl Files for Unmoved {
    async fn carry_out(
        &self,
        _: &str,
        _: &Path,
        _: &dyn IFolder,
    ) -> Result<Vec<String>, MoveFailure> {
        Ok(Vec::new())
    }
    async fn carry_home(
        &self,
        _: &str,
        _: &str,
        _: &dyn IFolder,
        _: &Path,
    ) -> Result<Vec<String>, MoveFailure> {
        Ok(Vec::new())
    }
    async fn give_up_out(&self, _: &str, _: &Path, _: &dyn IFolder) -> Result<(), AwayError> {
        Ok(())
    }
    async fn give_up_home(
        &self,
        _: &str,
        _: &dyn IFolder,
        _: &Path,
    ) -> Result<Option<PathBuf>, AwayError> {
        Ok(None)
    }
    async fn open_again(&self, _: &str, _: Work, _: &Path) -> Result<Opened, AwayError> {
        Ok(Opened::default())
    }
}

pub struct World {
    pub dir: TempDir,
    pub project: PathBuf,
    pub cloud: Arc<Cloud>,
    pub notes: Arc<Notes>,
    pub threads: Arc<Standing>,
    pub keys: Arc<Keys>,
    pub aways: Arc<Aways>,
    pub settings: AwaySettings,
    files: fn(&Path) -> Arc<dyn Files>,
}

impl World {
    pub fn new() -> Self {
        Self::with(|at| Arc::new(Carrier::new(at.join("nessa/moves")).unwrap()))
    }

    pub fn without_moves() -> Self {
        Self::with(|_| Arc::new(Unmoved))
    }

    fn with(files: fn(&Path) -> Arc<dyn Files>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().canonicalize().unwrap();
        let project = at.join("project");
        std::fs::create_dir_all(project.join("app")).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        std::fs::write(project.join("app/a.txt"), "one\n").unwrap();
        std::fs::write(project.join(".gitignore"), "ignored\n.env.local\n").unwrap();
        git(&project, &["add", "-A"]);
        git(&project, &["commit", "-qm", "First"]);
        let cloud = Arc::new(Cloud {
            root: at.join("cloud"),
            boxes: Mutex::new(BTreeMap::from([(THEIRS.into(), Stands::MayRun)])),
            ..Cloud::default()
        });
        let mut settings = AwaySettings::new(at.join("nessa/folders"), 1);
        settings.read_every = Duration::from_millis(1);
        settings.try_again = Duration::from_millis(1);
        let notes = Arc::new(Notes::default());
        let threads = Arc::new(Standing(Mutex::new(ThreadStands::Open)));
        let keys = Arc::new(Keys::default());
        let aways = built(
            &at,
            files,
            &cloud,
            &notes,
            &threads,
            &keys,
            settings.clone(),
        );
        Self {
            dir,
            project,
            cloud,
            notes,
            threads,
            keys,
            aways,
            settings,
            files,
        }
    }

    pub fn again(&mut self, change: impl FnOnce(&mut AwaySettings)) {
        change(&mut self.settings);
        let at = self.dir.path().canonicalize().unwrap();
        self.aways = built(
            &at,
            self.files,
            &self.cloud,
            &self.notes,
            &self.threads,
            &self.keys,
            self.settings.clone(),
        );
    }

    pub fn ask(&self, thread: &str, place: Place) -> Ask {
        Ask {
            thread: thread.into(),
            place,
            folder: Some(self.project.clone()),
            agent: "claude".into(),
            who: "owner".into(),
        }
    }

    pub fn record(&self) -> AwayRecord {
        self.records().read(THREAD).unwrap().unwrap()
    }

    pub fn records(&self) -> FileAwayRecords {
        FileAwayRecords::new(
            self.dir
                .path()
                .canonicalize()
                .unwrap()
                .join("nessa/records"),
        )
    }

    pub fn home(&self) -> PathBuf {
        self.record().folder
    }

    pub fn there(&self) -> PathBuf {
        let record = self.record();
        self.cloud
            .root
            .join(&record.machine.id)
            .join(record.far_root())
    }

    pub async fn turn(&self, id: &str) -> (Result<String, AwayError>, Heard) {
        let heard = Heard::default();
        let (_stop, stopped) = watch::channel(false);
        let ended = self.aways.turn(&turn(id), &heard, stopped).await;
        (ended.map(|outcome| format!("{outcome:?}")), heard)
    }
}

fn built(
    at: &Path,
    files: fn(&Path) -> Arc<dyn Files>,
    cloud: &Arc<Cloud>,
    notes: &Arc<Notes>,
    threads: &Arc<Standing>,
    keys: &Arc<Keys>,
    settings: AwaySettings,
) -> Arc<Aways> {
    let worktrees: Arc<dyn Worktrees> = Arc::new(GitWorktrees::default());
    let aways = Arc::new(Aways::new(
        Arc::new(CloudPort(cloud.clone())),
        keys.clone(),
        files(at),
        worktrees,
        Arc::new(FileAwayRecords::new(at.join("nessa/records"))),
        notes.clone(),
        settings,
    ));
    aways.bind_threads(threads.clone());
    aways
}

pub fn turn(id: &str) -> Turn {
    Turn {
        thread: THREAD.into(),
        execution: id.into(),
        text: format!("Do {id}"),
        agent: "claude".into(),
        model: "a-model".into(),
        mode: "full".into(),
    }
}

#[cfg(unix)]
pub fn git_that(dir: &Path, when: &str, does: &str) -> nessa_away::infrastructure::GitWorktrees {
    use std::os::unix::fs::PermissionsExt;
    let program = dir.join("git-that");
    let script = format!(
        "#!/bin/sh\nfor word in \"$@\"; do\n  if [ \"$word\" = {when} ]; then\n    {does}\n    break\n  fi\ndone\nexec git \"$@\"\n"
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    nessa_away::infrastructure::GitWorktrees::running(program)
}

pub fn sharing_in(root: &Path) -> Arc<GatewayChoice> {
    let choice = FileChoice::shares_disk_space(root);
    Arc::new(GatewayChoice::shares_disk_space(
        Arc::new(choice),
        Arc::new(Notes::default()),
    ))
}

pub fn clearing_in(root: &Path) -> Arc<GatewayChoice> {
    let choice = FileChoice::clears_up(root);
    Arc::new(GatewayChoice::clears_up(
        Arc::new(choice),
        Arc::new(Notes::default()),
    ))
}

pub fn setups_in(root: &Path, notes: Arc<Notes>) -> Arc<Setups> {
    Arc::new(Setups::new(
        Arc::new(FileSetupRecords::new(&root.join("setups"))),
        Arc::new(LocalSetupFiles),
        notes,
    ))
}
