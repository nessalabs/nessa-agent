use async_trait::async_trait;
use nessa_agent_domain::agent_execution::{executions::MessageKind, tools::ToolStatus};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_away::{
    application::{
        Ask, AskForSignIn, AwayAudit, AwayEvent, AwayRecords, AwaySettings, Aways, FarMachine,
        Files, Machines, MoveFailure, Opened, Place, SignIn, SignIns, ThreadStands, Threads, Told,
        Turn, Worktrees,
    },
    domain::{AwayError, AwayRecord, KnownMachine, LentKey},
    infrastructure::{Carrier, FileAwayRecords, GitWorktrees},
};
use nessa_away_core::{Stands, Work};
use nessa_contract_sessions::shapes;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tempfile::TempDir;
use tokio::sync::watch;
use workspace_sdk::moving::{Folder, IFolder};

pub const THREAD: &str = "11111111-2222-4333-8444-555555555555";
pub const THEIRS: &str = "their-box";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Answers(&'static str),
    Fails(&'static str),
    FailsAfter(&'static str),
    Echoes,
    Runs,
    Asks,
    Garbage,
}

#[derive(Default)]
pub struct Far {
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
    at_work: Mutex<Option<String>>,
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
            "channel.create" => {
                *self.root.lock().unwrap() = params["folder"].as_str().unwrap().into();
                json!({"channel": {
                    "owner": {"kind": "person", "id": "owner"}, "channelId": "far-channel",
                    "name": params["name"], "folder": params["folder"], "folderMade": false,
                    "agent": params["agent"], "model": params["model"],
                    "approvalMode": params["approvalMode"], "notes": "", "createdAtMs": 1,
                    "coordinatorConversationId": null, "coordinatorOn": false,
                    "place": {"version": 1, "homeBox": null, "twins": []}, "twinOf": null,
                }})
            }
            "conversation.send" => {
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
                let id = params["executionId"].as_str().unwrap().to_owned();
                let mut at_work = self.at_work.lock().unwrap();
                assert!(
                    at_work.as_ref().is_none_or(|earlier| *earlier == id),
                    "{id} is sent beside {at_work:?}"
                );
                *at_work = Some(id.clone());
                *turn = Some((id, next, "running"));
                json!({})
            }
            "conversation.stop" => {
                if let Some(turn) = turn.as_mut() {
                    assert_eq!(params["executionId"], turn.0);
                    turn.2 = "stopping";
                }
                json!({})
            }
            "conversation.permissionReview" => {
                let review = json!({
                    "executionId": params["conversationId"], "permissionId": "p", "title": "Delete it",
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
            "conversation.answer" => {
                if let Some(turn) = turn.as_mut() {
                    turn.1 = Does::Answers("done without it");
                }
                json!({})
            }
            "conversation.read" => {
                if *self.never_stops.lock().unwrap() {
                    if let Some(turn) = turn.as_mut().filter(|turn| turn.2 == "still stopping") {
                        turn.2 = "stopping";
                    }
                }
                let view = view(&mut turn, &self.text.lock().unwrap());
                let ends = ["completed", "failed", "cancelled"];
                if ends.iter().any(|end| view["messages"][0]["status"] == *end) {
                    *self.at_work.lock().unwrap() = None;
                }
                view
            }
            _ => json!({}),
        }
    }
}

fn view(turn: &mut Option<(String, Does, &'static str)>, asked: &str) -> Value {
    let Some((id, does, status)) = turn else {
        return json!({"messages": []});
    };
    let message = |status: &str, text: &str, error: Option<&str>| {
        json!({"messages": [{
            "executionId": id, "turn": 1, "userText": asked, "status": status, "error": error,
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
        Does::FailsAfter(text) => message("failed", text, Some("it is gone")),
        Does::Fails(why) => message("failed", "", Some(*why)),
        Does::Runs => message("running", "working", None),
        Does::Asks => {
            let mut view = message("running", "", None);
            view["permissions"] = json!([{"review": "r", "origin": "agent", "toolName": "Bash"}]);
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
            .filter(|id| *id == THEIRS)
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
        Ok(Arc::new(Reached(self.0.clone(), id.into())))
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
    async fn call(&self, method: &str, params: Value) -> Result<Value, AwayError> {
        let far = &self.0.far;
        {
            let mut lost = far.lost.lock().unwrap();
            if *lost > 0 {
                *lost -= 1;
                return Err(AwayError::Lost("no answer".into()));
            }
        }
        let mut loses = far.loses.lock().unwrap();
        if let Some(at) = loses.iter().position(|lost| *lost == method) {
            loses.remove(at);
            return Err(AwayError::Lost("no answer".into()));
        }
        drop(loses);
        let refused = far.refuses.lock().unwrap().remove(method);
        if let Some(refused) = refused {
            if refused == AwayError::NoSession {
                *far.turn.lock().unwrap() = None;
                *far.at_work.lock().unwrap() = None;
            }
            return Err(refused);
        }
        assert_eq!(asked_as_agreed(method, &params), Ok(()), "{method}");
        let answer = far.answer(method, &params);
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
        "channel.create" => is::<shapes::ChannelCreateParams>(params),
        "conversation.create" => is::<shapes::ConversationCreateParams>(params),
        "conversation.setApprovalMode" => is::<shapes::ConversationSetApprovalModeParams>(params),
        "conversation.setModel" => is::<shapes::ConversationSetModelParams>(params),
        "conversation.send" => is::<shapes::ConversationSendParams>(params),
        "conversation.stop" => is::<shapes::ConversationStopParams>(params),
        "conversation.read" => is::<shapes::ConversationReadParams>(params),
        "conversation.permissionReview" => is::<shapes::ConversationPermissionReviewParams>(params),
        "conversation.answer" => is::<shapes::ConversationAnswerParams>(params),
        "awayKey.lend" => is::<nessa_contract_machines::shapes::AwayKeyLendParams>(params),
        other => Err(format!("{other} isn't agreed")),
    }
}

fn answered_as_agreed(method: &str, answer: &Value) -> Result<(), String> {
    match method {
        "channel.create" => is::<shapes::ChannelCreateResult>(answer),
        "conversation.permissionReview" => is::<shapes::ConversationPermissionReviewResult>(answer),
        "conversation.read" if answer.is_object() => {
            is::<Vec<shapes::ConversationMessage>>(&answer["messages"])?;
            match answer.get("permissions") {
                Some(waiting) => is::<Vec<shapes::ConversationReviewEntry>>(waiting),
                None => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

#[derive(Default)]
pub struct Notes(pub Mutex<Vec<AwayEvent>>);

impl AwayAudit for Notes {
    fn record(&self, event: &AwayEvent) -> Result<(), AwayError> {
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

#[async_trait]
impl Threads for Standing {
    async fn stands(&self, _: &str) -> Result<ThreadStands, AwayError> {
        Ok(*self.0.lock().unwrap())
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
        std::fs::write(project.join(".gitignore"), "ignored\n").unwrap();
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
