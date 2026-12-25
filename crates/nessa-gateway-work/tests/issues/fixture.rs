use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::trackers::StandInTrackers;
use async_trait::async_trait;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_contract_work::methods::{
    IssueProvidersCheck, IssueProvidersCloseIssue, IssuesAddComment, IssuesCallSlot,
    IssuesCloseSlot, IssuesCreate, IssuesGet, IssuesGetGithub, IssuesGetSource, IssuesGetText,
    IssuesList, IssuesListChildren, IssuesOpenSlot, IssuesSetExternalLink, IssuesSetHelper,
    IssuesSetLead, IssuesSetSource, IssuesSetStatus, IssuesSyncSource, IssuesUpdate,
};
use nessa_contract_work::shapes::{IssueErrorCode, IssueStartLead};
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_gateway_work::issues::{Board, Held, IssueDoor, IssuesArea, LeadRefused};
use nessa_issues::application::{
    CreateIssue, GithubRepos, IssueRef, IssueSources, IssueStore, IssuesService, Quiet,
    RepoIdentity, SourceError, SourceFuture, WallClock,
};
use nessa_issues::domain::{
    Actor, Description, GithubRepo, Issue, IssueId, Labels, Priority, ProjectId, ThreadId, Title,
};
use nessa_issues::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore};
use nessa_issues_wire::issue_ref;
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::{ErrorCode, Method};
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

pub const STARTED: &str = "started";
pub const REPOSITORY: &str = "nessalabs/nessa-agent";
pub const HIDDEN: &str = "hidden";
pub const LINK: &str = "nessalabs/nessa-agent#1531";
pub struct Ticking(AtomicI64);

impl WallClock for Ticking {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Open,
    Issue,
    Project,
    Thread,
    StartLead,
    Unstopped,
}

pub struct Door {
    pub issues: Arc<IssuesService>,
    pub shuts: Mutex<Option<(Asked, IssueErrorCode)>>,
    pub shared: AtomicBool,
    pub may_have_started: AtomicBool,
    pub held: Arc<AtomicUsize>,
    pub asked: Mutex<Vec<Asked>>,
    pub abandoned: Mutex<Vec<ThreadId>>,
    pub keeps_chats: AtomicBool,
    pub before_the_lead_starts: Mutex<Option<Issue>>,
    pub led: Mutex<Vec<Option<IssueId>>>,
    pub moves: OwnerMoves,
}

pub struct Holding(Arc<AtomicUsize>);

impl Drop for Holding {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Door {
    fn ask(&self, asked: Asked) -> Result<(), IssueErrorCode> {
        self.asked.lock().unwrap().push(asked);
        assert!(asked == Asked::Open || self.held.load(Ordering::SeqCst) > 0);
        match *self.shuts.lock().unwrap() {
            Some((at, code)) if at == asked => Err(code),
            _ => Ok(()),
        }
    }

    pub fn asked(&self) -> Vec<Asked> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

#[async_trait]
impl IssueDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        owner: Option<&WorkOwner>,
    ) -> Result<(Board, Held), IssueErrorCode> {
        self.ask(Asked::Open)?;
        assert!(method.starts_with("issues."));
        assert!(owner.is_none());
        let owner = Owner::person(caller.organization().clone(), principal("ann"));
        self.held.fetch_add(1, Ordering::SeqCst);
        let shared = self.shared.load(Ordering::SeqCst);
        Ok((
            Board { owner, shared },
            Box::new(Holding(self.held.clone())),
        ))
    }

    async fn issue(
        &self,
        _: &'static str,
        _: &Caller,
        board: &Board,
        issue: &str,
    ) -> Result<Issue, IssueErrorCode> {
        self.ask(Asked::Issue)?;
        let named = issue_ref(issue).map_err(|_| IssueErrorCode::InvalidRequest)?;
        self.issues
            .issue(board.owner.clone(), named)
            .await
            .map_err(|_| IssueErrorCode::IssueNotFound)
    }

    async fn project(
        &self,
        _: &'static str,
        _: &Caller,
        _: &Board,
        project: &ProjectId,
    ) -> Result<(), IssueErrorCode> {
        self.ask(Asked::Project)?;
        match project.as_str() {
            HIDDEN => Err(IssueErrorCode::NotAllowed),
            _ => Ok(()),
        }
    }

    async fn thread(&self, _: &Caller, thread: &str) -> Result<ThreadId, IssueErrorCode> {
        self.ask(Asked::Thread)?;
        Ok(ThreadId::new(thread).unwrap())
    }

    async fn start_lead(
        &self,
        _: &Caller,
        project: &ProjectId,
        _: &IssueStartLead,
        issue: Option<&IssueId>,
    ) -> Result<ThreadId, LeadRefused> {
        self.led.lock().unwrap().push(issue.cloned());
        assert_eq!(project.as_str(), "default");
        self.ask(Asked::StartLead).map_err(|code| LeadRefused {
            code,
            may_have_started: self.may_have_started.load(Ordering::SeqCst),
        })?;
        let moved = self.before_the_lead_starts.lock().unwrap().take();
        if let Some(issue) = moved {
            let edit = nessa_issues::domain::IssueEdit {
                title: Some(Title::new("Renamed meanwhile").unwrap()),
                ..Default::default()
            };
            let change = nessa_issues::application::PersonChange::Edit(edit);
            let steady = self.moves.steady().await;
            self.issues
                .person_change(
                    ann(),
                    author(),
                    IssueRef::Id(issue.id),
                    issue.version,
                    change,
                    &steady,
                )
                .await
                .unwrap();
        }
        Ok(ThreadId::new(STARTED).unwrap())
    }

    async fn abandon(&self, caller: &Caller, started: ThreadId) -> bool {
        if matches!(caller.admitted_as(), AdmittedAs::App { .. }) {
            return false;
        }
        self.abandoned.lock().unwrap().push(started);
        !self.keeps_chats.load(Ordering::SeqCst)
    }

    async fn unstopped(&self, _: &Caller) -> Result<Held, IssueErrorCode> {
        self.ask(Asked::Unstopped)?;
        Ok(Box::new(()))
    }

    async fn may_use_github(&self, _: &Caller) -> bool {
        false
    }
}

pub struct Hub;

impl GithubRepos for Hub {
    fn resolve(&self, name: &GithubRepo) -> SourceFuture<'_, RepoIdentity> {
        let found = match name.to_string().as_str() {
            REPOSITORY => Ok(RepoIdentity {
                id: 7,
                name: name.clone(),
            }),
            _ => Err(SourceError::NotFound),
        };
        Box::pin(async move { found })
    }
}

pub struct Fixture {
    pub area: IssuesArea,
    pub door: Arc<Door>,
    pub trackers: Arc<StandInTrackers>,
    pub issues: Arc<IssuesService>,
    pub store: Arc<LocalIssueStore>,
    pub caller: Caller,
    pub _directory: tempfile::TempDir,
}

pub fn principal(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

pub fn ann() -> Owner {
    let caller = person("ann", "org");
    Owner::person(caller.context().organization_id().clone(), principal("ann"))
}

pub fn author() -> Actor {
    Actor::Person(principal("ann"))
}

impl Fixture {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let private = directory.path().join("private");
        nessa_local_storage::create_directory(&private).unwrap();
        let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
        let clock = Arc::new(Ticking(AtomicI64::new(1_000)));
        let sources = IssueSources::new(
            store.clone(),
            Some(Arc::new(Hub)),
            None,
            clock.clone(),
            Arc::new(Quiet),
        );
        let issues = IssuesService::new(
            store.clone() as Arc<dyn IssueStore>,
            Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
            clock,
        );
        let issues = Arc::new(issues.with_sources(sources));
        let trackers = Arc::new(StandInTrackers::default());
        let moves = OwnerMoves::default();
        let door = Arc::new(Door {
            issues: issues.clone(),
            shuts: Mutex::default(),
            shared: AtomicBool::new(false),
            may_have_started: AtomicBool::new(false),
            held: Arc::default(),
            asked: Mutex::default(),
            abandoned: Mutex::default(),
            keeps_chats: AtomicBool::new(false),
            before_the_lead_starts: Mutex::default(),
            led: Mutex::default(),
            moves: moves.clone(),
        });
        Self {
            area: IssuesArea {
                door: door.clone(),
                trackers: trackers.clone(),
                issues: Some(issues.clone()),
                moves,
            },
            door,
            trackers,
            issues,
            store,
            caller: admitted(person("ann", "org"), AdmittedAs::Owner),
            _directory: directory,
        }
    }

    pub async fn open(&self, title: &str, parent: Option<&Issue>) -> Issue {
        self.open_in("default", title, parent).await
    }

    pub async fn open_in(&self, project: &str, title: &str, parent: Option<&Issue>) -> Issue {
        let create = CreateIssue {
            named: None,
            project: ProjectId::new(project).unwrap(),
            title: Title::new(title).unwrap(),
            description: Description::new("As it was").unwrap(),
            priority: Priority::None,
            labels: Labels::default(),
            parent: parent.map(|issue| IssueRef::Id(issue.id.clone())),
            external: Vec::new(),
            lead: None,
        };
        let steady = OwnerMoves::default().steady().await;
        self.issues
            .create(ann(), author(), create, &steady)
            .await
            .unwrap()
    }

    pub async fn stored(&self, issue: &IssueId) -> Issue {
        self.issues
            .issue(ann(), IssueRef::Id(issue.clone()))
            .await
            .unwrap()
    }

    pub async fn call(&self, method: &str, params: Value) -> Told {
        let answer = call(&self.area, &self.caller, method, params).await;
        assert_eq!(self.door.held.load(Ordering::SeqCst), 0, "{method}");
        answer
    }

    pub async fn change(&self, method: &str, issue: &Issue, more: Value) -> Issue {
        let answer = self.call(method, on(issue, more)).await.unwrap();
        let stored = self.stored(&issue.id).await;
        assert_eq!(answer["issue"]["issueId"], stored.id.as_str());
        assert_eq!(answer["issue"]["revision"], stored.version);
        stored
    }

    pub fn shut(&self, at: Asked, code: IssueErrorCode) {
        *self.door.shuts.lock().unwrap() = Some((at, code));
    }
}

pub fn on(issue: &Issue, more: Value) -> Value {
    let mut params = json!({"issueId": issue.id.as_str(), "ifRevision": issue.version});
    for (field, value) in more.as_object().unwrap() {
        params[field] = value.clone();
    }
    params
}

pub type Told = Result<Value, (&'static str, &'static str)>;

pub async fn ask<M>(area: &IssuesArea, caller: &Caller, params: Value) -> Told
where
    M: Method,
    M::Params: DeserializeOwned,
    M::Answer: Serialize,
    IssuesArea: Handle<M>,
{
    let Ok(params) = serde_json::from_value(params) else {
        return Err(("invalid_request", "no"));
    };
    match Handle::<M>::handle(area, caller, params).await {
        Ok(answer) => Ok(serde_json::to_value(answer).unwrap()),
        Err(Refused::Because(error)) => Err((error.code(), "no")),
        Err(Refused::Unknown(error)) => Err((error.code(), "unknown")),
        Err(Refused::Shared(shared)) => Err((shared.code(), "no")),
        Err(Refused::UnknownShared(shared)) => Err((shared.code(), "unknown")),
    }
}

static REQUESTS: AtomicI64 = AtomicI64::new(0);

pub async fn call(area: &IssuesArea, caller: &Caller, method: &str, mut params: Value) -> Told {
    if ["issues.create", "issues.addComment"].contains(&method) && params.get("requestId").is_none()
    {
        let next = REQUESTS.fetch_add(1, Ordering::SeqCst);
        params["requestId"] = json!(format!("request-{next}"));
    }
    match method {
        "issues.getText" => ask::<IssuesGetText>(area, caller, params).await,
        "issues.listChildren" => ask::<IssuesListChildren>(area, caller, params).await,
        "issues.getGithub" => ask::<IssuesGetGithub>(area, caller, params).await,
        "issues.update" => ask::<IssuesUpdate>(area, caller, params).await,
        "issues.setStatus" => ask::<IssuesSetStatus>(area, caller, params).await,
        "issues.setLead" => ask::<IssuesSetLead>(area, caller, params).await,
        "issues.setHelper" => ask::<IssuesSetHelper>(area, caller, params).await,
        "issues.addComment" => ask::<IssuesAddComment>(area, caller, params).await,
        "issues.setExternalLink" => ask::<IssuesSetExternalLink>(area, caller, params).await,
        "issues.create" => ask::<IssuesCreate>(area, caller, params).await,
        "issues.list" => ask::<IssuesList>(area, caller, params).await,
        "issues.get" => ask::<IssuesGet>(area, caller, params).await,
        "issues.getSource" => ask::<IssuesGetSource>(area, caller, params).await,
        "issues.setSource" => ask::<IssuesSetSource>(area, caller, params).await,
        "issues.syncSource" => ask::<IssuesSyncSource>(area, caller, params).await,
        "issues.openSlot" => ask::<IssuesOpenSlot>(area, caller, params).await,
        "issues.callSlot" => ask::<IssuesCallSlot>(area, caller, params).await,
        "issues.closeSlot" => ask::<IssuesCloseSlot>(area, caller, params).await,
        "issueProviders.check" => ask::<IssueProvidersCheck>(area, caller, params).await,
        "issueProviders.closeIssue" => ask::<IssueProvidersCloseIssue>(area, caller, params).await,
        other => panic!("{other} is not asked of the area"),
    }
}

pub fn no(code: &'static str) -> Told {
    Err((code, "no"))
}

pub fn nobody() -> [Caller; 2] {
    [
        AdmittedAs::App {
            app: ExtensionAppId::new("tasks").unwrap(),
            person: principal("ann"),
            project: Some("default".to_owned()),
        },
        AdmittedAs::Visitor {
            person: principal("ann"),
        },
    ]
    .map(|admitted_as| admitted(person("ann", "org"), admitted_as))
}
