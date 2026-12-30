use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_gateway_frame::testing::{
    connected as on_a_connection, owner, person, KeptEnds, StandInGate, StandInWire, Told,
};
use nessa_gateway_frame::{LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::github::{
    Github, GithubArea, LiveChoice, LiveEvents, LiveNow, LiveUnread, NotChosen, PullAt, PullPart,
    PullRead, PullWhole, RunTasks,
};
use nessa_github::application::{
    ApiFailure, DeviceAuthorization, DeviceCode, GithubAnswerMeta, GithubApi, GithubBody,
    GithubReadFailure, GithubResponse, GithubWriteRefusal, PollAnswer,
};
use nessa_github::domain::{
    AccessToken, BranchName, CommitSha, GithubAccount, GithubListedState, GithubReadKind,
    GithubRepository, GithubSignIn, GithubStatus, GithubUserRead, GithubWriteKind, MergeMethod,
    PullMerge,
};
use nessa_github_access::{
    AuditUnavailable, GithubAccess, GithubAudit, GithubAuditEvent, GithubAuditRecord, GithubCaller,
    GithubChange, GithubChangeStep, GithubChanged, GithubConnections, GithubNotChanged,
    GithubReadError, GithubTokenStore, StoreUnavailable,
};
use nessa_timer::manual::ManualTimer;
use serde_json::{json, Value};
use tokio::sync::Notify;

const NOW: u64 = 1_793_030_400_000;
const INSTALL: &str = "https://github.com/apps/nessa/installations/new";
const REPOSITORY: &str = "nessalabs/nessa-agent";
const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
const ROOM: usize = nessa_protocol::protocol::LISTED_ROOM_BYTES;

const METHODS: [&str; 18] = [
    "github.getStatus",
    "github.setLiveEvents",
    "github.connect",
    "github.cancelConnect",
    "github.disconnect",
    "github.listRepositories",
    "github.getFeed",
    "github.listIssues",
    "github.getDescription",
    "github.findPull",
    "github.getPull",
    "github.listPullFiles",
    "github.mergePull",
    "github.createIssue",
    "github.listComments",
    "github.addComment",
    "github.addReaction",
    "github.removeReaction",
];

fn params(method: &str) -> Value {
    match method {
        "github.setLiveEvents" => json!({"enabled": true}),
        "github.getFeed" => json!({"repositories": [REPOSITORY]}),
        "github.listIssues" => json!({"repository": REPOSITORY, "state": "open"}),
        "github.listComments" | "github.getDescription" => {
            json!({"repository": REPOSITORY, "number": 5})
        }
        "github.findPull" => json!({"repository": REPOSITORY, "branch": "topic"}),
        "github.getPull" | "github.listPullFiles" => {
            json!({"repository": REPOSITORY, "number": 8})
        }
        "github.mergePull" => json!({
            "requestId": "tap-1",
            "repository": REPOSITORY,
            "number": 8,
            "head": HEAD,
            "method": "squash"
        }),
        "github.createIssue" => json!({
            "requestId": "tap-2",
            "repository": REPOSITORY,
            "title": " It breaks ",
            "body": "On *Monday*."
        }),
        "github.addComment" => json!({"repository": REPOSITORY, "number": 5, "body": " Thanks "}),
        "github.addReaction" => {
            json!({"repository": REPOSITORY, "commentId": 9, "content": "rocket"})
        }
        "github.removeReaction" => {
            json!({"repository": REPOSITORY, "commentId": 9, "reactionId": 4})
        }
        _ => json!({}),
    }
}

struct Clock;

impl nessa_auth_ports::application::ports::Clock for Clock {
    fn unix_milliseconds(&self) -> u64 {
        NOW
    }
}

struct Vault(AtomicU64);

impl Vault {
    fn at(generation: u64) -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(generation)))
    }

    fn turn_to(&self, generation: u64) {
        self.0.store(generation, Ordering::SeqCst);
    }
}

impl GithubAccess for Vault {
    fn generation(&self) -> Option<u64> {
        Some(self.0.load(Ordering::SeqCst)).filter(|generation| *generation > 0)
    }
}

type Answer = Result<Value, GithubReadFailure>;

struct Scripted {
    device: Mutex<Result<(), ApiFailure>>,
    answers: Mutex<BTreeMap<String, Answer>>,
    asked: Mutex<Vec<String>>,
    existed: AtomicBool,
    hold: Mutex<Option<Arc<Notify>>>,
    started: Notify,
}

impl Default for Scripted {
    fn default() -> Self {
        Self {
            device: Mutex::new(Ok(())),
            answers: Mutex::default(),
            asked: Mutex::default(),
            existed: AtomicBool::new(false),
            hold: Mutex::default(),
            started: Notify::new(),
        }
    }
}

impl Scripted {
    fn says(&self, about: impl std::fmt::Debug, answer: Answer) {
        self.answers
            .lock()
            .unwrap()
            .insert(format!("{about:?}"), answer);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    async fn hold(&self) {
        self.started.notify_one();
        let hold = self.hold.lock().unwrap().clone();
        if let Some(hold) = hold {
            hold.notified().await;
        }
    }

    async fn answer(&self, about: impl std::fmt::Debug, payload: Option<Value>) -> GithubResponse {
        let about = format!("{about:?}");
        self.asked.lock().unwrap().push(match payload {
            Some(payload) => format!("{about} {payload}"),
            None => about.clone(),
        });
        self.hold().await;
        let answer = self.answers.lock().unwrap().get(&about).cloned();
        GithubResponse {
            meta: GithubAnswerMeta {
                created: !self.existed.load(Ordering::SeqCst),
                ..GithubAnswerMeta::default()
            },
            body: answer
                .unwrap_or(Err(GithubReadFailure::NotFound))
                .map(|value| GithubBody::Fresh {
                    bytes: value.to_string().len(),
                    value,
                }),
        }
    }
}

#[async_trait]
impl GithubApi for Scripted {
    async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure> {
        self.asked.lock().unwrap().push("a code".into());
        self.hold().await;
        (*self.device.lock().unwrap()).map(|()| DeviceAuthorization {
            device_code: DeviceCode("device".into()),
            user_code: "ABCD-1234".into(),
            verification_uri: "https://github.com/login/device".into(),
            expires_in: Duration::from_secs(900),
            interval: Duration::from_secs(5),
        })
    }

    async fn poll(&self, _: &DeviceCode) -> Result<PollAnswer, ApiFailure> {
        Ok(PollAnswer::Pending)
    }

    async fn account(&self, _: &AccessToken) -> Result<GithubAccount, ApiFailure> {
        Ok(octo())
    }

    async fn read_repository(
        &self,
        _: &AccessToken,
        repository: &GithubRepository,
        kind: GithubReadKind,
        _: Option<&str>,
    ) -> GithubResponse {
        assert!(repository.owner() == Some("nessalabs"));
        self.answer(kind, None).await
    }

    async fn read_user(&self, _: &AccessToken, read: GithubUserRead) -> GithubResponse {
        self.answer(read, None).await
    }

    async fn write_repository(
        &self,
        _: &AccessToken,
        repository: &GithubRepository,
        kind: GithubWriteKind,
        payload: Value,
    ) -> GithubResponse {
        assert_eq!(repository, &nessa_agent());
        self.answer(kind, Some(payload)).await
    }
}

#[derive(Default)]
struct Store {
    held: Mutex<Option<GithubSignIn>>,
    unwritable: AtomicBool,
}

#[async_trait]
impl GithubTokenStore for Store {
    async fn discard_plaintext(&self) -> Result<(), StoreUnavailable> {
        Ok(())
    }

    async fn load(&self, _: u64) -> Result<Option<GithubSignIn>, StoreUnavailable> {
        Ok(self.held.lock().unwrap().clone())
    }

    async fn save(&self, _: u64, sign_in: &GithubSignIn) -> Result<(), StoreUnavailable> {
        *self.held.lock().unwrap() = Some(sign_in.clone());
        Ok(())
    }

    async fn delete(&self, _: u64) -> Result<(), StoreUnavailable> {
        if self.unwritable.load(Ordering::SeqCst) {
            return Err(StoreUnavailable);
        }
        *self.held.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Audit {
    kept: Mutex<Vec<GithubAuditRecord>>,
    full: AtomicBool,
    full_after: Mutex<Option<usize>>,
}

#[async_trait]
impl GithubAudit for Audit {
    async fn record(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        self.record_cleanup(record)
    }

    fn record_cleanup(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        let kept = self.kept.lock().unwrap().len();
        let full_now = self
            .full_after
            .lock()
            .unwrap()
            .is_some_and(|most| kept >= most);
        if full_now || self.full.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.kept.lock().unwrap().push(record.clone());
        Ok(())
    }
}

struct Live {
    now: Mutex<Result<LiveNow, LiveUnread>>,
    refuses: Mutex<Option<NotChosen>>,
    chosen: Mutex<Vec<LiveChoice>>,
    locks: Mutex<Option<Arc<Vault>>>,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            now: Mutex::new(Ok(LiveNow {
                enabled: true,
                repositories: 3,
                gaps: 1,
            })),
            refuses: Mutex::default(),
            chosen: Mutex::default(),
            locks: Mutex::default(),
        }
    }
}

#[async_trait]
impl LiveEvents for Live {
    async fn now(&self) -> Result<LiveNow, LiveUnread> {
        *self.now.lock().unwrap()
    }

    async fn choose(&self, choice: LiveChoice) -> Result<(), NotChosen> {
        self.chosen.lock().unwrap().push(choice);
        if let Some(vault) = &*self.locks.lock().unwrap() {
            vault.turn_to(2);
        }
        self.refuses.lock().unwrap().map_or(Ok(()), Err)
    }
}

struct Desk {
    area: WayIn<StandInWire>,
    github: Arc<Scripted>,
    store: Arc<Store>,
    audit: Arc<Audit>,
    live: Arc<Live>,
    vault: Arc<Vault>,
    connections: Arc<GithubConnections>,
}

impl Desk {
    async fn signed_in() -> Arc<Self> {
        Self::open(Some(signed_in()), true).await
    }

    async fn signed_out() -> Arc<Self> {
        Self::open(None, true).await
    }

    async fn open(held: Option<GithubSignIn>, with_live: bool) -> Arc<Self> {
        let github = Arc::new(Scripted::default());
        let store = Arc::new(Store {
            held: Mutex::new(held),
            ..Store::default()
        });
        let (audit, live, vault) = (
            Arc::<Audit>::default(),
            Arc::<Live>::default(),
            Vault::at(1),
        );
        let connections = Arc::new(
            GithubConnections::load(
                github.clone(),
                vault.clone(),
                store.clone(),
                audit.clone(),
                Arc::new(ManualTimer::default()),
                Arc::new(RunTasks),
            )
            .await,
        );
        let area = GithubArea {
            github: Some(Github {
                connections: connections.clone(),
                install_url: INSTALL.into(),
                live: with_live.then(|| live.clone() as Arc<dyn LiveEvents>),
            }),
            vault: Some(vault.clone()),
            clock: Arc::new(Clock),
        };
        Arc::new(Self {
            area: WayIn::new(area.routes(), StandInWire::default()),
            github,
            store,
            audit,
            live,
            vault,
            connections,
        })
    }

    async fn ask(&self, method: &str, params: Value) -> Told {
        ask(&self.area, method, params).await
    }

    async fn answer(&self, method: &str, params: Value) -> Value {
        match self.ask(method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refusal(&self, method: &str, params: Value) -> (&'static str, Happened) {
        refused(self.ask(method, params).await)
    }

    async fn while_held(
        self: &Arc<Self>,
        method: &'static str,
        meanwhile: impl FnOnce(&Self),
    ) -> Told {
        let release = Arc::new(Notify::new());
        *self.github.hold.lock().unwrap() = Some(release.clone());
        let started = self.github.started.notified();
        let asking = {
            let desk = self.clone();
            tokio::spawn(async move { desk.ask(method, params(method)).await })
        };
        started.await;
        meanwhile(self);
        *self.github.hold.lock().unwrap() = None;
        release.notify_waiters();
        asking.await.unwrap()
    }
}

async fn ask(area: &WayIn<StandInWire>, method: &str, params: Value) -> Told {
    let ends = Arc::new(KeptEnds::default());
    let request = area
        .request(
            method,
            "frame".into(),
            params,
            on_a_connection(person("ann", "org")),
            ends,
        )
        .expect("the area has the method");
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let admitted = area.admit(&lanes, request).expect("the lanes are free");
    area.answer(admitted, &StandInGate::default()).await
}

fn refused(told: Told) -> (&'static str, Happened) {
    match told {
        Told::Refusal(Refusal { code, happened, .. }) => (code, happened),
        Told::Answer(answer) => panic!("it was answered: {answer}"),
    }
}

fn nessa_agent() -> GithubRepository {
    GithubRepository::new("nessalabs", "nessa-agent").unwrap()
}

fn octo() -> GithubAccount {
    GithubAccount {
        id: 7,
        login: "octo".into(),
    }
}

fn signed_in() -> GithubSignIn {
    GithubSignIn {
        account: octo(),
        token: AccessToken::new("ghu_kept".into()).unwrap(),
        refresh_token: None,
    }
}

fn ann() -> GithubCaller {
    GithubCaller {
        organization_id: "org".into(),
        principal_id: "ann".into(),
        credential_id: owner(person("ann", "org")).credential().as_str().to_owned(),
    }
}

fn by_ann() -> String {
    let ann = ann();
    json!({
        "organizationId": ann.organization_id,
        "principalId": ann.principal_id,
        "credentialId": ann.credential_id,
    })
    .to_string()
}

fn connected() -> Value {
    json!({
        "state": "connected",
        "account": {"id": 7, "login": "octo"},
        "installUrl": INSTALL,
        "liveEvents": {"enabled": true, "repositories": 3, "gaps": 1}
    })
}

fn signed_out() -> Value {
    json!({
        "state": "signed_out",
        "installUrl": INSTALL,
        "liveEvents": {"enabled": true, "repositories": 3, "gaps": 1}
    })
}

fn comment(id: u64, body: &str) -> Value {
    json!({
        "id": id,
        "body": body,
        "user": {"login": "octo"},
        "html_url": format!("https://github.com/{REPOSITORY}/issues/5#issuecomment-{id}"),
        "created_at": "2026-12-01T00:00:00Z",
        "updated_at": "2026-12-01T00:00:00Z"
    })
}

const COMMENTS: GithubReadKind = GithubReadKind::IssueComments { number: 5, page: 1 };
const ISSUES: GithubReadKind = open_issues(1);
const CLOSED_ISSUES: GithubReadKind = GithubReadKind::Issues {
    state: GithubListedState::Closed,
    page: 1,
    per_page: 30,
};
const PULLS: GithubReadKind = GithubReadKind::Pulls {
    state: GithubListedState::Open,
    per_page: 50,
};
const CLOSED_PULLS: GithubReadKind = GithubReadKind::Pulls {
    state: GithubListedState::Closed,
    per_page: 30,
};
const DESCRIBED: GithubReadKind = GithubReadKind::Issue(5);
const ADD: GithubWriteKind = GithubWriteKind::IssueComment { number: 5 };
const REACT: GithubWriteKind = GithubWriteKind::CommentReaction { comment_id: 9 };
const UNREACT: GithubWriteKind = GithubWriteKind::DeleteCommentReaction {
    comment_id: 9,
    reaction_id: 4,
};

const fn open_issues(page: u32) -> GithubReadKind {
    GithubReadKind::Issues {
        state: GithubListedState::Open,
        page,
        per_page: 50,
    }
}

fn page(page: u32) -> GithubUserRead {
    GithubUserRead::InstallationRepositories {
        installation: 11,
        page,
    }
}

fn one_installation(github: &Scripted) {
    let installations = json!({"total_count": 1, "installations": [{"id": 11}]});
    github.says(GithubUserRead::Installations, Ok(installations));
}

fn found(id: u64, full_name: &str) -> Value {
    json!({"id": id, "full_name": full_name, "private": true, "archived": false})
}

fn feed_is(github: &Scripted, issues: Value, pulls: Value) {
    github.says(ISSUES, Ok(issues));
    github.says(PULLS, Ok(pulls));
    github.says(CLOSED_ISSUES, Ok(json!([])));
    github.says(CLOSED_PULLS, Ok(json!([])));
}

fn everything_answers(github: &Scripted) {
    one_installation(github);
    github.says(page(1), Ok(json!({"repositories": [found(1, REPOSITORY)]})));
    github.says(COMMENTS, Ok(json!([comment(9, "Hello")])));
    github.says(DESCRIBED, Ok(issue(5)));
    feed_is(github, json!([]), json!([]));
    pull_is(github, &open_pull());
    github.says(of_branch("topic"), Ok(json!([open_pull()])));
    github.says(FILES, Ok(json!([file("a.rs", "@@ -1 +1 @@\n-a\n+b")])));
    github.says(MERGE, Ok(json!({"sha": COMMIT, "merged": true})));
    github.says(GithubWriteKind::Issue, Ok(issue(12)));
    github.says(ADD, Ok(comment(10, "Thanks")));
    github.says(REACT, Ok(json!({"id": 4})));
    github.says(UNREACT, Ok(Value::Null));
}

#[tokio::test]
async fn spec_workarea_013_a_gateway_without_a_sign_in_or_with_a_locked_vault_refuses_every_method()
{
    let without = GithubArea {
        github: None,
        vault: None,
        clock: Arc::new(Clock),
    };
    let without = WayIn::new(without.routes(), StandInWire::default());
    let desk = Desk::signed_in().await;
    desk.vault.turn_to(0);
    for method in METHODS {
        assert_eq!(
            refused(ask(&without, method, params(method)).await),
            ("not_supported", Happened::No),
            "{method}"
        );
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("vault_locked", Happened::No),
            "{method}"
        );
    }
    assert_eq!(desk.github.asked(), Vec::<String>::new());
    assert_eq!(*desk.live.chosen.lock().unwrap(), []);
    assert_eq!(*desk.audit.kept.lock().unwrap(), []);
}

#[tokio::test]
async fn spec_workarea_014_the_sign_in_methods_do_their_work_as_the_caller() {
    let desk = Desk::signed_out().await;
    assert_eq!(
        desk.answer("github.getStatus", json!({})).await,
        signed_out()
    );
    let mut connecting = signed_out();
    connecting["state"] = json!("connecting");
    connecting["code"] = json!({
        "userCode": "ABCD-1234",
        "verificationUri": "https://github.com/login/device",
        "expiresInSeconds": 900
    });
    assert_eq!(desk.answer("github.connect", json!({})).await, connecting);
    let mut cancelled = signed_out();
    cancelled["last"] = json!("cancelled");
    assert_eq!(
        desk.answer("github.cancelConnect", json!({})).await,
        cancelled
    );
    let kept = desk.audit.kept.lock().unwrap().clone();
    assert_eq!(kept[0].event, GithubAuditEvent::ConnectRequested);
    assert_eq!(
        kept[1].event,
        GithubAuditEvent::ConnectCancelled { by: ann() }
    );
    assert!(kept.iter().all(|record| record.caller == ann()));
}

#[tokio::test]
async fn spec_workarea_014_live_events_are_chosen_and_a_sign_out_turns_them_off_first() {
    let desk = Desk::signed_in().await;
    let asked = json!({"enabled": true, "acceptGaps": true});
    assert_eq!(
        desk.answer("github.setLiveEvents", asked).await,
        connected()
    );
    assert_eq!(
        desk.answer("github.disconnect", json!({})).await,
        signed_out()
    );
    let choice = |enabled, accept_gaps| LiveChoice {
        generation: 1,
        enabled,
        accept_gaps,
        initiator: by_ann(),
    };
    assert_eq!(
        *desk.live.chosen.lock().unwrap(),
        [choice(true, true), choice(false, false)]
    );
    assert_eq!(*desk.store.held.lock().unwrap(), None);
    let kept = desk.audit.kept.lock().unwrap().clone();
    let events: Vec<_> = kept.iter().map(|record| record.event.clone()).collect();
    let asked = GithubAuditEvent::DisconnectRequested { account: octo() };
    assert_eq!(events, [asked, GithubAuditEvent::Disconnected]);
    assert!(kept.iter().all(|record| record.caller == ann()));
}

#[tokio::test]
async fn spec_workarea_014_a_gateway_without_live_events_leaves_them_out_and_still_signs_out() {
    let desk = Desk::open(Some(signed_in()), false).await;
    let told = desk.answer("github.getStatus", json!({})).await;
    assert_eq!(told.get("liveEvents"), None);
    assert_eq!(
        desk.refusal("github.setLiveEvents", json!({"enabled": true}))
            .await,
        ("github_live_unavailable", Happened::No)
    );
    let told = desk.answer("github.disconnect", json!({})).await;
    assert_eq!(told["state"], "signed_out");
}

#[tokio::test]
async fn spec_workarea_015_a_live_choice_says_what_it_came_to() {
    for (refusal, chosen, off) in [
        (
            NotChosen::Full,
            ("github_live_limit_reached", Happened::No),
            ("github_live_unavailable", Happened::No),
        ),
        (
            NotChosen::VaultLocked,
            ("vault_locked", Happened::No),
            ("vault_locked", Happened::No),
        ),
        (
            NotChosen::Refused,
            ("github_live_unavailable", Happened::No),
            ("github_live_unavailable", Happened::No),
        ),
        (
            NotChosen::Lost,
            ("github_live_unavailable", Happened::Unknown),
            ("github_live_unavailable", Happened::Unknown),
        ),
    ] {
        let desk = Desk::signed_in().await;
        *desk.live.refuses.lock().unwrap() = Some(refusal);
        let asked = json!({"enabled": true});
        assert_eq!(desk.refusal("github.setLiveEvents", asked).await, chosen);
        assert_eq!(desk.refusal("github.disconnect", json!({})).await, off);
        assert_eq!(*desk.store.held.lock().unwrap(), Some(signed_in()));
    }
}

#[tokio::test]
async fn spec_workarea_015_unreadable_live_events_after_a_change_leave_it_unknown() {
    for (unread, code) in [
        (LiveUnread::VaultLocked, "vault_locked"),
        (LiveUnread::Unavailable, "github_live_unavailable"),
    ] {
        for (method, happened) in [
            ("github.getStatus", Happened::No),
            ("github.setLiveEvents", Happened::Unknown),
            ("github.connect", Happened::Unknown),
            ("github.cancelConnect", Happened::Unknown),
            ("github.disconnect", Happened::Unknown),
        ] {
            let desk = Desk::signed_in().await;
            *desk.live.now.lock().unwrap() = Err(unread);
            assert_eq!(
                desk.refusal(method, params(method)).await,
                (code, happened),
                "{method}"
            );
        }
    }
}

#[tokio::test]
async fn spec_workarea_015_a_connect_that_cannot_start_says_why() {
    for (failure, code) in [
        (ApiFailure::Unreachable, "github_unreachable"),
        (ApiFailure::Rejected, "github_rejected"),
    ] {
        let desk = Desk::signed_out().await;
        *desk.github.device.lock().unwrap() = Err(failure);
        assert_eq!(
            desk.refusal("github.connect", json!({})).await,
            (code, Happened::No)
        );
        assert_eq!(
            desk.answer("github.getStatus", json!({})).await["state"],
            "signed_out"
        );
    }
    let desk = Desk::signed_out().await;
    desk.audit.full.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.refusal("github.connect", json!({})).await,
        ("audit_unavailable", Happened::No)
    );
    assert_eq!(desk.github.asked(), Vec::<String>::new());
}

#[tokio::test]
async fn spec_workarea_015_a_sign_out_that_fails_says_why_and_that_it_is_not_known() {
    let desk = Desk::signed_in().await;
    desk.store.unwritable.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.refusal("github.disconnect", json!({})).await,
        ("unavailable", Happened::Unknown)
    );
    desk.audit.full.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.refusal("github.disconnect", json!({})).await,
        ("audit_unavailable", Happened::Unknown)
    );
    assert_eq!(*desk.store.held.lock().unwrap(), Some(signed_in()));
}

#[tokio::test]
async fn spec_workarea_015_a_cancel_that_cannot_be_recorded_is_not_known() {
    let desk = Desk::signed_out().await;
    desk.answer("github.connect", json!({})).await;
    desk.audit.full.store(true, Ordering::SeqCst);
    assert_eq!(
        desk.refusal("github.cancelConnect", json!({})).await,
        ("audit_unavailable", Happened::Unknown)
    );
}

#[tokio::test]
async fn spec_workarea_016_a_sign_out_waiting_for_a_connect_leaves_the_next_unlock_alone() {
    let desk = Desk::signed_in().await;
    let release = Arc::new(Notify::new());
    *desk.github.hold.lock().unwrap() = Some(release.clone());
    desk.connections.disconnect(ann()).await.unwrap();
    let started = desk.github.started.notified();
    let ask = |method: &'static str| {
        let desk = desk.clone();
        tokio::spawn(async move { desk.ask(method, json!({})).await })
    };
    let connect = ask("github.connect");
    started.await;
    let queued = ask("github.disconnect");
    tokio::task::yield_now().await;
    desk.vault.turn_to(2);
    *desk.store.held.lock().unwrap() = Some(signed_in());
    desk.connections.restore().await.unwrap();
    release.notify_waiters();
    connect.await.unwrap();
    assert_eq!(
        refused(queued.await.unwrap()),
        ("vault_locked", Happened::No)
    );
    assert!(matches!(
        desk.connections.status(),
        GithubStatus::Connected { .. }
    ));
    assert_eq!(*desk.store.held.lock().unwrap(), Some(signed_in()));
    assert_eq!(*desk.live.chosen.lock().unwrap(), []);
}

#[tokio::test]
async fn spec_workarea_016_a_vault_that_locks_while_live_events_change_stops_there() {
    for method in ["github.setLiveEvents", "github.disconnect"] {
        let desk = Desk::signed_in().await;
        *desk.live.locks.lock().unwrap() = Some(desk.vault.clone());
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("vault_locked", Happened::Unknown),
            "{method}"
        );
        assert_eq!(*desk.store.held.lock().unwrap(), Some(signed_in()));
    }
}

#[tokio::test]
async fn spec_workarea_016_an_answer_read_across_a_lock_is_not_told() {
    for (method, happened) in [
        ("github.listRepositories", Happened::No),
        ("github.getFeed", Happened::No),
        ("github.listIssues", Happened::No),
        ("github.getDescription", Happened::No),
        ("github.listComments", Happened::No),
        ("github.findPull", Happened::No),
        ("github.getPull", Happened::No),
        ("github.listPullFiles", Happened::No),
        ("github.mergePull", Happened::Unknown),
        ("github.createIssue", Happened::Unknown),
        ("github.addComment", Happened::Unknown),
        ("github.addReaction", Happened::Unknown),
        ("github.removeReaction", Happened::Unknown),
    ] {
        let desk = Desk::signed_in().await;
        everything_answers(&desk.github);
        let told = desk.while_held(method, |desk| desk.vault.turn_to(2)).await;
        assert_eq!(refused(told), ("vault_locked", happened), "{method}");
    }
}

#[tokio::test]
async fn spec_workarea_017_every_method_about_a_repository_needs_the_sign_in_and_github() {
    let methods = [
        (
            "github.listRepositories",
            format!("{:?}", GithubUserRead::Installations),
        ),
        ("github.listIssues", format!("{ISSUES:?}")),
        ("github.getDescription", format!("{DESCRIBED:?}")),
        ("github.listComments", format!("{COMMENTS:?}")),
        ("github.addComment", format!("{ADD:?}")),
        ("github.addReaction", format!("{REACT:?}")),
        ("github.removeReaction", format!("{UNREACT:?}")),
    ];
    for (method, about) in methods {
        let desk = Desk::signed_out().await;
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("github_not_connected", Happened::No),
            "{method}"
        );
        assert_eq!(desk.github.asked(), Vec::<String>::new());
        let writes = !method.starts_with("github.list") && !method.starts_with("github.get");
        for (failure, code, landed) in [
            (
                GithubReadFailure::Unauthorized,
                "github_not_connected",
                false,
            ),
            (GithubReadFailure::Forbidden, "github_unreachable", false),
            (GithubReadFailure::RateLimited, "github_unreachable", false),
            (GithubReadFailure::Moved, "github_unreachable", false),
            (GithubReadFailure::Unreachable, "github_unreachable", true),
            (GithubReadFailure::TooLarge, "github_unreachable", true),
            (GithubReadFailure::InvalidAnswer, "github_unreachable", true),
        ] {
            let desk = Desk::signed_in().await;
            desk.github
                .answers
                .lock()
                .unwrap()
                .insert(about.clone(), Err(failure));
            let happened = if writes && landed {
                Happened::Unknown
            } else {
                Happened::No
            };
            assert_eq!(
                desk.refusal(method, params(method)).await,
                (code, happened),
                "{method} {failure:?}"
            );
        }
    }
}

#[tokio::test]
async fn spec_workarea_017_what_the_caller_got_wrong_never_reaches_github() {
    let desk = Desk::signed_in().await;
    let long = "é".repeat(8193);
    for (method, field, wrong) in [
        ("github.getFeed", "repositories", json!(["nessalabs"])),
        ("github.getFeed", "repositories", json!(["nessalabs/a b"])),
        ("github.listIssues", "repository", json!("nessalabs")),
        ("github.listIssues", "state", json!("all")),
        ("github.listIssues", "after", json!(0)),
        ("github.listIssues", "after", json!(100_000)),
        ("github.getDescription", "repository", json!("nessalabs")),
        ("github.getDescription", "number", json!(0)),
        ("github.findPull", "repository", json!("nessalabs")),
        ("github.findPull", "branch", json!("")),
        ("github.findPull", "branch", json!("b".repeat(201))),
        ("github.getPull", "repository", json!("nessalabs")),
        ("github.getPull", "number", json!(0)),
        ("github.listPullFiles", "repository", json!("nessalabs")),
        ("github.listPullFiles", "number", json!(0)),
        ("github.listPullFiles", "after", json!(0)),
        ("github.listPullFiles", "after", json!(3001)),
        ("github.mergePull", "repository", json!("nessalabs")),
        ("github.mergePull", "number", json!(0)),
        ("github.mergePull", "head", json!("main")),
        ("github.mergePull", "method", json!("force")),
        ("github.createIssue", "repository", json!("nessalabs")),
        ("github.createIssue", "title", json!("  ")),
        ("github.createIssue", "title", json!("é".repeat(257))),
        ("github.createIssue", "body", json!("é".repeat(32_769))),
        ("github.listComments", "repository", json!("nessalabs")),
        ("github.listComments", "number", json!(0)),
        ("github.addComment", "repository", json!("nessalabs/../x")),
        ("github.addComment", "number", json!(0)),
        ("github.addComment", "body", json!("  ")),
        ("github.addComment", "body", json!(long)),
        ("github.addReaction", "repository", json!("/x")),
        ("github.addReaction", "commentId", json!(0)),
        ("github.addReaction", "content", json!("clap")),
        ("github.removeReaction", "repository", json!("x/")),
        ("github.removeReaction", "commentId", json!(0)),
        ("github.removeReaction", "reactionId", json!(0)),
    ] {
        let mut asked = params(method);
        asked[field] = wrong;
        assert_eq!(
            desk.refusal(method, asked).await,
            ("invalid_request", Happened::No),
            "{method} {field}"
        );
    }
    assert_eq!(desk.github.asked(), Vec::<String>::new());
    assert_eq!(*desk.audit.kept.lock().unwrap(), []);
}

#[tokio::test]
async fn spec_workarea_018_the_repositories_of_every_installation_are_listed_by_name() {
    let desk = Desk::signed_in().await;
    let installations = json!({
        "total_count": 2,
        "installations": [{"id": 11}, {"id": 12, "suspended_at": "2026-12-01T00:00:00Z"}]
    });
    desk.github
        .says(GithubUserRead::Installations, Ok(installations));
    let mut first: Vec<Value> = (2..101)
        .map(|id| found(id, &format!("octo/Z{id:03}")))
        .collect();
    first.push(found(2, "octo/Z002"));
    desk.github
        .says(page(1), Ok(json!({"repositories": first})));
    desk.github
        .says(page(2), Ok(json!({"repositories": [found(1, REPOSITORY)]})));
    let told = desk.answer("github.listRepositories", json!({})).await;
    let listed = told["items"].as_array().unwrap();
    assert_eq!(listed.len(), 100);
    assert_eq!(
        listed[0],
        json!({"id": 1, "fullName": REPOSITORY, "private": true, "archived": false})
    );
    assert_eq!(told["complete"], true);
    assert_eq!(told["installUrl"], INSTALL);
}

#[tokio::test]
async fn spec_workarea_018_a_repository_list_too_long_to_tell_is_cut_and_says_so() {
    let desk = Desk::signed_in().await;
    one_installation(&desk.github);
    for number in 1..=7 {
        let start = u64::from(number - 1) * 100;
        let rows: Vec<Value> = (start..start + if number == 7 { 99 } else { 100 })
            .map(|id| {
                found(
                    id + 1,
                    &format!("{}/{}{id:04}", "o".repeat(39), "r".repeat(90)),
                )
            })
            .collect();
        desk.github
            .says(page(number), Ok(json!({"repositories": rows})));
    }
    let told = desk.answer("github.listRepositories", json!({})).await;
    assert!(told.to_string().len() <= ROOM + 100);
    let listed = told["items"].as_array().unwrap();
    assert!(listed.len() < 699 && listed.len() > 100, "{}", listed.len());
    assert_eq!(listed[0]["id"], 1);
    assert_eq!(told["complete"], false);
}

#[tokio::test]
async fn spec_workarea_018_comments_are_told_and_cut_to_their_room() {
    let desk = Desk::signed_in().await;
    desk.github.says(COMMENTS, Ok(json!([comment(9, "Hello")])));
    let told = desk
        .answer("github.listComments", params("github.listComments"))
        .await;
    assert_eq!(told["truncated"], false);
    assert_eq!(told["items"][0]["id"], 9);
    assert_eq!(told["items"][0]["body"], "Hello");
    let long: Vec<Value> = (1..=100)
        .map(|id| comment(id, &"x".repeat(60_000)))
        .collect();
    desk.github.says(COMMENTS, Ok(json!(long)));
    let told = desk
        .answer("github.listComments", params("github.listComments"))
        .await;
    assert_eq!(told["truncated"], true);
    assert!(!told["items"].as_array().unwrap().is_empty());
    assert!(told.to_string().len() <= ROOM + 100);
}

#[tokio::test]
async fn spec_workarea_018_comments_and_reactions_are_written_as_asked() {
    let desk = Desk::signed_in().await;
    everything_answers(&desk.github);
    let added = desk
        .answer("github.addComment", params("github.addComment"))
        .await;
    assert_eq!(added["comment"]["id"], 10);
    let reacted = desk
        .answer("github.addReaction", params("github.addReaction"))
        .await;
    assert_eq!(
        reacted,
        json!({"id": 4, "content": "rocket", "created": true})
    );
    let longest = json!({"repository": REPOSITORY, "number": 5, "body": "é".repeat(8192)});
    desk.answer("github.addComment", longest).await;
    desk.github.asked.lock().unwrap().remove(2);
    desk.github.existed.store(true, Ordering::SeqCst);
    let again = desk
        .answer("github.addReaction", params("github.addReaction"))
        .await;
    assert_eq!(again["created"], false);
    let removed = json!({"removed": true});
    let asked = params("github.removeReaction");
    assert_eq!(
        desk.answer("github.removeReaction", asked.clone()).await,
        removed
    );
    desk.github.says(UNREACT, Err(GithubReadFailure::NotFound));
    assert_eq!(desk.answer("github.removeReaction", asked).await, removed);
    assert_eq!(
        desk.github.asked(),
        [
            format!("{ADD:?} {}", json!({"body": "Thanks"})),
            format!("{REACT:?} {}", json!({"content": "rocket"})),
            format!("{REACT:?} {}", json!({"content": "rocket"})),
            format!("{UNREACT:?} null"),
            format!("{UNREACT:?} null"),
        ]
    );
}

#[tokio::test]
async fn spec_workarea_018_a_write_github_answered_unreadably_is_not_known() {
    let desk = Desk::signed_in().await;
    desk.github.says(ADD, Ok(json!({})));
    desk.github.says(REACT, Ok(json!({"id": 0})));
    for method in ["github.addComment", "github.addReaction"] {
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("github_unreachable", Happened::Unknown),
            "{method}"
        );
    }
}

fn issue(number: u64) -> Value {
    json!({
        "number": number,
        "title": format!("Issue {number}"),
        "state": "open",
        "user": {"login": "octo"},
        "html_url": format!("https://github.com/{REPOSITORY}/issues/{number}"),
        "created_at": "2026-12-01T00:00:00Z",
        "updated_at": "2026-12-02T00:00:00Z"
    })
}

fn pull(number: u64, closes: u64) -> Value {
    let mut pull = issue(number);
    pull["html_url"] = json!(format!("https://github.com/{REPOSITORY}/pull/{number}"));
    pull["body"] = json!(format!("Closes #{closes}"));
    pull["head"] = json!({"ref": "topic", "sha": "a".repeat(40)});
    pull["base"] = json!({"ref": "main"});
    pull
}

#[tokio::test]
async fn spec_workarea_019_a_feed_joins_a_pull_request_to_the_issue_it_closes() {
    let desk = Desk::signed_in().await;
    feed_is(
        &desk.github,
        json!([issue(5), issue(6)]),
        json!([pull(8, 5)]),
    );
    let mut detail = pull(8, 5);
    detail["additions"] = json!(12);
    detail["deletions"] = json!(3);
    desk.github.says(GithubReadKind::PullRequest(8), Ok(detail));
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert_eq!(told["viewerLogin"], "octo");
    assert_eq!(told["repositories"], json!([REPOSITORY]));
    assert_eq!(told["fetchedAtMs"], NOW);
    assert_eq!(told["truncated"], false);
    assert_eq!(told["issues"].as_array().unwrap().len(), 2);
    let linked: Vec<&Value> = told["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|issue| issue.get("linkedPr"))
        .collect();
    assert_eq!(linked, [&json!(format!("{REPOSITORY}#8"))]);
    assert_eq!(told["pullRequests"][0]["linkedIssue"], 5);
    assert_eq!(told["pullRequests"][0]["additions"], 12);
}

#[tokio::test]
async fn spec_workarea_019_a_feed_names_its_own_repositories_when_the_caller_names_none() {
    let desk = Desk::signed_in().await;
    one_installation(&desk.github);
    let mut archived = found(2, "octo/old");
    archived["archived"] = json!(true);
    let rows = json!({"total_count": 2, "repositories": [found(1, REPOSITORY), archived]});
    desk.github.says(page(1), Ok(rows));
    feed_is(&desk.github, json!([issue(5)]), json!([]));
    let told = desk.answer("github.getFeed", json!({})).await;
    assert_eq!(told["repositories"], json!([REPOSITORY]));
    assert_eq!(told["issues"][0]["number"], 5);
}

#[tokio::test]
async fn spec_workarea_019_a_feed_that_reads_nothing_says_why() {
    let desk = Desk::signed_out().await;
    assert_eq!(
        desk.refusal("github.getFeed", params("github.getFeed"))
            .await,
        ("github_not_connected", Happened::No)
    );
    for (issues, pulls, code) in [
        (
            GithubReadFailure::Unauthorized,
            GithubReadFailure::Unreachable,
            "github_not_connected",
        ),
        (
            GithubReadFailure::Unreachable,
            GithubReadFailure::RateLimited,
            "github_unreachable",
        ),
    ] {
        let desk = Desk::signed_in().await;
        desk.github.says(ISSUES, Err(issues));
        desk.github.says(PULLS, Err(pulls));
        assert_eq!(
            desk.refusal("github.getFeed", params("github.getFeed"))
                .await,
            (code, Happened::No)
        );
        desk.github.says(GithubUserRead::Installations, Err(issues));
        assert_eq!(
            desk.refusal("github.getFeed", json!({})).await,
            (code, Happened::No)
        );
    }
    let desk = Desk::signed_in().await;
    desk.github.says(ISSUES, Ok(json!([issue(5)])));
    desk.github.says(PULLS, Err(GithubReadFailure::Unreachable));
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert_eq!(told["issues"][0]["number"], 5);
    assert_eq!(told["truncated"], true);
    assert_eq!(told["morePullRequestsIn"], json!([REPOSITORY]));
}

fn closed(mut row: Value) -> Value {
    row["state"] = json!("closed");
    row
}

fn numbers(rows: &Value) -> Vec<u64> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["number"].as_u64().unwrap())
        .collect()
}

#[tokio::test]
async fn spec_workarea_019_open_issues_are_told_before_closed_ones_and_what_is_left_is_named() {
    let desk = Desk::signed_in().await;
    let mut open: Vec<Value> = (1..=49).map(issue).collect();
    feed_is(&desk.github, json!(open), json!([]));
    desk.github
        .says(CLOSED_ISSUES, Ok(json!([closed(issue(60))])));
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert_eq!(told["issues"].as_array().unwrap().len(), 50);
    assert_eq!(told["issues"][49]["number"], 60);
    assert_eq!(told["moreIssuesIn"], json!([]));
    assert_eq!(told["truncated"], false);
    let mut listed_with_them = pull(50, 1);
    listed_with_them["pull_request"] = json!({"url": "x"});
    open.push(listed_with_them);
    desk.github.says(ISSUES, Ok(json!(open)));
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert_eq!(told["issues"].as_array().unwrap().len(), 50);
    assert_eq!(told["moreIssuesIn"], json!([REPOSITORY]));
    assert_eq!(told["morePullRequestsIn"], json!([]));
    assert_eq!(told["truncated"], true);
    let many: Vec<Value> = (1..=50).map(|number| pull(number, 1)).collect();
    feed_is(&desk.github, json!([]), json!(many));
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert_eq!(told["moreIssuesIn"], json!([]));
    assert_eq!(told["morePullRequestsIn"], json!([REPOSITORY]));
    assert_eq!(told["truncated"], true);
}

#[tokio::test]
async fn spec_workarea_019_checks_give_way_to_the_rows_and_a_failing_one_stays_longest() {
    let desk = Desk::signed_in().await;
    let pulls: Vec<Value> = (101..=115)
        .map(|number| {
            let mut pull = pull(number, 1);
            pull["head"]["sha"] = json!(format!("{number:040}"));
            pull
        })
        .collect();
    let issues: Vec<Value> = (1..=40).map(issue).collect();
    feed_is(&desk.github, json!(issues), json!(pulls));
    for number in 101..=115 {
        let runs: Vec<Value> = (0..60)
            .map(|run| {
                let conclusion = if run == 0 { "failure" } else { "success" };
                json!({
                    "id": run + 1,
                    "name": format!("check {run} {}", "x".repeat(60)),
                    "status": "completed",
                    "conclusion": conclusion,
                })
            })
            .collect();
        let sha = CommitSha::parse(&format!("{number:040}")).unwrap();
        desk.github.says(
            GithubReadKind::CheckRuns { sha, page: 1 },
            Ok(json!({"check_runs": runs})),
        );
    }
    let told = desk
        .answer("github.getFeed", params("github.getFeed"))
        .await;
    assert!(told.to_string().len() <= ROOM);
    assert_eq!(told["issues"].as_array().unwrap().len(), 40);
    assert_eq!(told["truncated"], false);
    let kept: Vec<usize> = told["pullRequests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pull| {
            assert_eq!(pull["checks"], "fail");
            pull["checkRuns"].as_array().unwrap().len()
        })
        .collect();
    assert_eq!(kept.len(), 15);
    assert_eq!(kept[0], 60);
    assert_eq!(kept[14], 1);
}

#[tokio::test]
async fn spec_workarea_045_every_open_issue_is_listed_a_part_at_a_time_without_pull_requests() {
    let desk = Desk::signed_in().await;
    let mut listed_with_them = pull(200, 1);
    listed_with_them["pull_request"] = json!({"url": "x"});
    let mut first: Vec<Value> = (1..=49).map(|number| wide(issue(number))).collect();
    for row in &mut first {
        row["labels"] = json!((0..20)
            .map(|label| json!({"name": format!("{label}{}", "l".repeat(90))}))
            .collect::<Vec<_>>());
    }
    first.insert(0, listed_with_them);
    desk.github.says(open_issues(1), Ok(json!(first)));
    let second: Vec<Value> = (50..=56).map(issue).collect();
    desk.github.says(open_issues(2), Ok(json!(second)));
    let mut asked = params("github.listIssues");
    let mut found = Vec::new();
    let mut parts = 0;
    loop {
        let told = desk.answer("github.listIssues", asked.clone()).await;
        assert!(told.to_string().len() <= ROOM + 100);
        found.extend(numbers(&told["items"]));
        parts += 1;
        match told.get("next") {
            Some(after) => asked["after"] = after.clone(),
            None => break,
        }
    }
    assert_eq!(found, (1..=56).collect::<Vec<u64>>());
    assert!(parts > 2, "{parts}");
}

#[tokio::test]
async fn spec_workarea_045_closed_issues_are_listed_when_asked_for() {
    let desk = Desk::signed_in().await;
    let kind = GithubReadKind::Issues {
        state: GithubListedState::Closed,
        page: 1,
        per_page: 50,
    };
    desk.github.says(kind, Ok(json!([closed(issue(3))])));
    let asked = json!({"repository": REPOSITORY, "state": "closed"});
    let told = desk.answer("github.listIssues", asked).await;
    assert_eq!(told["items"][0]["state"], "closed");
    assert_eq!(told.get("next"), None);
}

#[tokio::test]
async fn spec_workarea_045_a_description_is_told_whole_and_says_when_it_was_cut() {
    let desk = Desk::signed_in().await;
    let mut told_by_github = issue(5);
    for (body, cut) in [
        (Value::Null, false),
        (json!("é\n\"".repeat(10_000)), false),
        (json!("é\n\"\u{1}".repeat(10_000)), true),
    ] {
        told_by_github["body"] = body.clone();
        desk.github.says(DESCRIBED, Ok(told_by_github.clone()));
        let told = desk
            .answer("github.getDescription", params("github.getDescription"))
            .await;
        let whole = body.as_str().unwrap_or("");
        let text = told["body"].as_str().unwrap();
        assert_eq!(told["truncated"], cut);
        assert_eq!(text == whole, !cut);
        assert!(whole.starts_with(text));
        assert!(told.to_string().len() <= ROOM + 100);
        assert!(!cut || told.to_string().len() > ROOM - 100);
    }
}

fn wide(mut row: Value) -> Value {
    row["title"] = json!("\u{1}".repeat(150));
    row
}

#[tokio::test]
async fn spec_workarea_019_a_feed_too_long_to_tell_is_cut_and_says_so() {
    let many: Vec<String> = (0..9)
        .map(|number| format!("nessalabs/r{number}"))
        .collect();
    let rows = |row: fn(u64) -> Value| -> Vec<Value> {
        (1..=30).map(|number| wide(row(number))).collect()
    };
    for (issues, pulls, cut) in [
        (rows(issue), vec![], "issues"),
        (
            vec![],
            rows(|number| closed(pull(number, 5))),
            "pullRequests",
        ),
    ] {
        let desk = Desk::signed_in().await;
        feed_is(&desk.github, json!(issues), json!([]));
        desk.github.says(CLOSED_PULLS, Ok(json!(pulls)));
        let few = json!({"repositories": [REPOSITORY]});
        let told = desk.answer("github.getFeed", few).await;
        assert_eq!(told[cut].as_array().unwrap().len(), 30);
        assert_eq!(told["truncated"], false);
        let told = desk
            .answer("github.getFeed", json!({"repositories": many}))
            .await;
        assert!(told.to_string().len() <= ROOM);
        let kept = told[cut].as_array().unwrap().len();
        assert!((30..270).contains(&kept), "{cut}: {kept}");
        assert_eq!(told["truncated"], true);
        let left = told["moreIssuesIn"].as_array().unwrap().len();
        assert_eq!(left > 0, cut == "issues");
    }
}

const FILES: GithubReadKind = pull_files(1);
const REVIEWS: GithubReadKind = GithubReadKind::PullReviews { number: 8, page: 1 };
const NOTES: GithubReadKind = GithubReadKind::PullComments { number: 8, page: 1 };
const DETAIL: GithubReadKind = GithubReadKind::PullRequest(8);
const MERGE: GithubWriteKind = GithubWriteKind::PullMerge { number: 8 };

const fn pull_files(page: u32) -> GithubReadKind {
    GithubReadKind::PullFiles { number: 8, page }
}

fn of_branch(name: &str) -> GithubReadKind {
    GithubReadKind::PullsOfBranch {
        branch: BranchName::parse(name).unwrap(),
    }
}

fn sha(text: &str) -> CommitSha {
    CommitSha::parse(text).unwrap()
}

fn open_pull() -> Value {
    let mut detail = pull(8, 5);
    detail["head"]["sha"] = json!(HEAD);
    detail["changed_files"] = json!(31);
    detail["mergeable"] = json!(true);
    detail["mergeable_state"] = json!("clean");
    detail
}

fn merged_pull() -> Value {
    let mut detail = open_pull();
    detail["state"] = json!("closed");
    detail["merged"] = json!(true);
    detail["merged_at"] = json!("2026-12-03T00:00:00Z");
    detail["merge_commit_sha"] = json!(COMMIT);
    detail
}

fn review(id: u64, login: &str, state: &str, body: &str) -> Value {
    json!({
        "id": id,
        "user": {"login": login},
        "state": state,
        "body": body,
        "submitted_at": format!("2026-12-02T00:00:{id:02}Z")
    })
}

fn file(path: &str, patch: &str) -> Value {
    json!({
        "filename": path, "status": "modified", "additions": 1, "deletions": 1, "patch": patch
    })
}

fn pull_is(github: &Scripted, detail: &Value) {
    let head = sha(HEAD);
    github.says(DETAIL, Ok(detail.clone()));
    github.says(
        GithubReadKind::Repository,
        Ok(json!({"permissions": {"push": true}, "allow_rebase_merge": false})),
    );
    github.says(REVIEWS, Ok(json!([])));
    github.says(NOTES, Ok(json!([])));
    github.says(
        GithubReadKind::CheckRuns { sha: head, page: 1 },
        Ok(json!({"check_runs": [
            {"id": 1, "name": "Unit", "status": "completed", "conclusion": "failure"}
        ]})),
    );
    github.says(
        GithubReadKind::CombinedStatus { sha: head },
        Ok(json!({"state": "success", "statuses": []})),
    );
}

#[tokio::test]
async fn spec_workarea_046_a_pull_request_is_told_with_what_decides_on_it() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    desk.github.says(
        REVIEWS,
        Ok(json!([
            review(1, "maya", "CHANGES_REQUESTED", "Please split it"),
            review(2, "leo", "COMMENTED", ""),
            review(3, "leo", "PENDING", "not sent yet"),
            review(4, "maya", "APPROVED", ""),
            review(5, "kim", "DISMISSED", "old")
        ])),
    );
    let note = |review: u64| json!({"id": 1, "pull_request_review_id": review});
    desk.github
        .says(NOTES, Ok(json!([note(2), note(1), note(2)])));
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["head"], HEAD);
    assert_eq!(told["body"], "Closes #5");
    assert_eq!(told["bodyTruncated"], false);
    assert_eq!(told["mergeable"], "ready");
    assert_eq!(told["methods"], json!(["squash", "merge"]));
    assert_eq!(told["pull"]["number"], 8);
    assert_eq!(told["pull"]["review"], "approved");
    assert_eq!(told["pull"]["checks"], "fail");
    assert_eq!(told["checksComplete"], true);
    assert_eq!(told["pull"]["checkRuns"][0]["name"], "Unit");
    assert_eq!(told["reviewsTruncated"], false);
    assert_eq!(told["notesComplete"], true);
    let rows: Vec<_> = told["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["id"].as_str().unwrap(),
                row["verdict"].as_str().unwrap(),
                row["notes"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "changes", 1),
            ("2", "commented", 2),
            ("4", "approved", 0),
            ("5", "commented", 0)
        ]
    );
}

#[tokio::test]
async fn spec_workarea_046_every_page_of_reviews_counts_and_no_right_to_push_leaves_no_method() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    let first: Vec<Value> = (1..=100)
        .map(|id| {
            let mut row = review(1, "maya", "APPROVED", "");
            row["id"] = json!(id);
            row
        })
        .collect();
    let second = GithubReadKind::PullReviews { number: 8, page: 2 };
    desk.github.says(REVIEWS, Ok(json!(first)));
    desk.github.says(
        second,
        Ok(json!([review(59, "leo", "CHANGES_REQUESTED", "")])),
    );
    desk.github.says(
        GithubReadKind::Repository,
        Ok(json!({"permissions": {"push": false}})),
    );
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["reviews"].as_array().unwrap().len(), 101);
    assert_eq!(told["pull"]["review"], "changes");
    assert_eq!(told["methods"], json!([]));
}

#[tokio::test]
async fn spec_workarea_046_more_reviews_than_are_read_never_say_approved() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    for page in 1..=GithubReadKind::MAX_LIST_PAGES {
        let first = u64::from(page - 1) * 100;
        let rows: Vec<Value> = (first + 1..=first + 100)
            .map(|id| {
                let mut row = review(1, "maya", "APPROVED", "");
                row["id"] = json!(id);
                row
            })
            .collect();
        let kind = GithubReadKind::PullReviews { number: 8, page };
        desk.github.says(kind, Ok(json!(rows)));
    }
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["reviewsTruncated"], true);
    assert_eq!(told["pull"]["review"], "required");
}

#[tokio::test]
async fn spec_workarea_046_more_notes_than_are_read_are_told_as_an_incomplete_count() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    desk.github
        .says(REVIEWS, Ok(json!([review(7, "maya", "COMMENTED", "")])));
    let of_another: Vec<Value> = (0..100)
        .map(|_| json!({"pull_request_review_id": 1}))
        .collect();
    for page in 1..=GithubReadKind::MAX_LIST_PAGES {
        let kind = GithubReadKind::PullComments { number: 8, page };
        desk.github.says(kind, Ok(json!(of_another)));
    }
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["reviews"][0]["notes"], 0);
    assert_eq!(told["notesComplete"], false);
    assert_eq!(told["reviewsTruncated"], false);
}

#[tokio::test]
async fn spec_workarea_046_checks_that_cannot_be_read_leave_the_pull_request_readable() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    for kind in [
        GithubReadKind::CheckRuns {
            sha: sha(HEAD),
            page: 1,
        },
        GithubReadKind::CombinedStatus { sha: sha(HEAD) },
    ] {
        desk.github.says(kind, Err(GithubReadFailure::Forbidden));
    }
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["pull"]["checks"], "pending");
    assert_eq!(told["pull"]["checkRuns"], json!([]));
    assert_eq!(told["checksComplete"], false);
    assert_eq!(told["mergeable"], "ready");
    let passing = json!({"check_runs": [
        {"id": 1, "name": "Unit", "status": "completed", "conclusion": "success"}
    ]});
    desk.github.says(check_runs(1), Ok(passing));
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["pull"]["checks"], "pending");
    assert_eq!(told["pull"]["checkRuns"][0]["status"], "pass");
    assert_eq!(told["checksComplete"], false);
}

#[tokio::test]
async fn spec_workarea_046_a_failing_status_is_not_hidden_by_a_check_of_the_same_name() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    let run = |conclusion: &str| {
        json!({"check_runs": [
            {"id": 1, "name": "Build", "status": "completed", "conclusion": conclusion}
        ]})
    };
    let status = |state: &str| json!({"statuses": [{"context": "build", "state": state}]});
    for (conclusion, state) in [("success", "failure"), ("failure", "success")] {
        desk.github.says(check_runs(1), Ok(run(conclusion)));
        desk.github.says(
            GithubReadKind::CombinedStatus { sha: sha(HEAD) },
            Ok(status(state)),
        );
        let told = desk
            .answer("github.getPull", params("github.getPull"))
            .await;
        assert_eq!(told["pull"]["checks"], "fail");
        assert_eq!(told["pull"]["checkRuns"].as_array().unwrap().len(), 1);
        assert_eq!(told["pull"]["checkRuns"][0]["status"], "fail");
    }
}

#[tokio::test]
async fn spec_workarea_046_checks_answered_in_another_shape_are_not_read() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    for odd in [json!([]), json!({}), json!("none")] {
        desk.github.says(check_runs(1), Ok(odd));
        let told = desk
            .answer("github.getPull", params("github.getPull"))
            .await;
        assert_eq!(told["checksComplete"], false);
        assert_ne!(told["pull"]["checks"], "pass");
    }
}

fn check_runs(page: u32) -> GithubReadKind {
    GithubReadKind::CheckRuns {
        sha: sha(HEAD),
        page,
    }
}

#[tokio::test]
async fn spec_workarea_046_a_failing_check_past_the_first_page_is_told() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    let run = |id: u64, conclusion: &str| {
        json!({
            "id": id, "name": format!("Check {id:03}"), "status": "completed",
            "conclusion": conclusion
        })
    };
    let first: Vec<Value> = (0..100).map(|id| run(id, "success")).collect();
    desk.github
        .says(check_runs(1), Ok(json!({"check_runs": first})));
    desk.github.says(
        check_runs(2),
        Ok(json!({"check_runs": [run(100, "failure")]})),
    );
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["pull"]["checks"], "fail");
    assert_eq!(told["checksComplete"], false);
    let kept = told["pull"]["checkRuns"].as_array().unwrap();
    assert_eq!(kept.len(), 64);
    assert_eq!(kept[63]["name"], "Check 100");
}

#[tokio::test]
async fn spec_workarea_046_a_merged_pull_request_is_told_as_the_feed_tells_it() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &merged_pull());
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert_eq!(told["pull"]["state"], "merged");
    assert_eq!(told["pull"]["review"], "approved");
    assert_eq!(told["pull"]["checks"], "pass");
    assert_eq!(told["mergeable"], "blocked");
    assert!(desk
        .github
        .asked()
        .iter()
        .all(|asked| !asked.contains("CheckRuns")));
}

#[tokio::test]
async fn spec_workarea_046_a_long_pull_request_fits_one_answer_and_says_what_is_missing() {
    let desk = Desk::signed_in().await;
    let mut detail = open_pull();
    detail["body"] = json!("\"é\"\n".repeat(20_000));
    pull_is(&desk.github, &detail);
    let long: Vec<Value> = (1..=50)
        .map(|id| review(id, "maya", "COMMENTED", &"\"é\"\n".repeat(4_000)))
        .collect();
    desk.github.says(REVIEWS, Ok(json!(long)));
    let runs: Vec<Value> = (0..60)
        .map(|id| {
            json!({
                "id": id,
                "name": format!("Check {id:02} {}", "n".repeat(200)),
                "status": "completed",
                "conclusion": if id == 59 { "failure" } else { "success" },
                "output": {"title": "t".repeat(400)}
            })
        })
        .collect();
    desk.github.says(
        GithubReadKind::CheckRuns {
            sha: sha(HEAD),
            page: 1,
        },
        Ok(json!({"check_runs": runs})),
    );
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert!(told.to_string().len() <= ROOM, "{}", told.to_string().len());
    assert_eq!(told["bodyTruncated"], true);
    assert!(told["body"].as_str().unwrap().len() > 8_000);
    assert_eq!(told["reviewsTruncated"], true);
    let reviews = told["reviews"].as_array().unwrap();
    assert_eq!(reviews.last().unwrap()["id"], "50");
    assert_eq!(reviews[0]["bodyTruncated"], true);
    assert_eq!(told["checksComplete"], false);
    let kept = told["pull"]["checkRuns"].as_array().unwrap();
    assert!(kept.len() < 60);
    assert!(kept.iter().any(|run| run["status"] == "fail"));
    let mut short = open_pull();
    short["body"] = json!("x".repeat(60_000));
    pull_is(&desk.github, &short);
    let told = desk
        .answer("github.getPull", params("github.getPull"))
        .await;
    assert!(told.to_string().len() <= ROOM);
    assert!(told["body"].as_str().unwrap().len() > 55_000);
}

#[tokio::test]
async fn spec_workarea_047_changed_files_are_listed_with_their_diffs_to_the_end() {
    let desk = Desk::signed_in().await;
    let mut first: Vec<Value> = (0..30)
        .map(|at| file(&format!("src/{at}.rs"), "@@ -1 +1 @@\n-a\n+b"))
        .collect();
    first[0] = json!({
        "filename": "new.rs", "previous_filename": "old.rs", "status": "renamed",
        "additions": 0, "deletions": 0
    });
    first[1]["status"] = json!("removed");
    first[1]["contents_url"] = json!(format!("https://api.github.com/x?ref={}", "b".repeat(40)));
    first[2]["status"] = json!("added");
    first[2]["contents_url"] = json!(format!("https://api.github.com/x?ref={HEAD}"));
    desk.github.says(FILES, Ok(json!(first)));
    desk.github
        .says(pull_files(2), Ok(json!([file("last.rs", "@@ -1 +1 @@")])));
    let told = desk
        .answer("github.listPullFiles", params("github.listPullFiles"))
        .await;
    let items = told["items"].as_array().unwrap();
    assert_eq!(items.len(), 30);
    assert_eq!(
        items[0],
        json!({
            "path": "new.rs", "previousPath": "old.rs", "status": "renamed",
            "additions": 0, "deletions": 0, "patchTruncated": false
        })
    );
    assert_eq!(items[1]["status"], "deleted");
    assert_eq!(items[2]["status"], "added");
    assert_eq!(items[3]["patch"], "@@ -1 +1 @@\n-a\n+b");
    assert_eq!(told["head"], HEAD);
    assert_eq!(told["next"], 30);
    let mut rest = params("github.listPullFiles");
    rest["after"] = told["next"].clone();
    let told = desk.answer("github.listPullFiles", rest.clone()).await;
    assert_eq!(told["items"][0]["path"], "last.rs");
    assert_eq!(told.get("head"), None);
    assert_eq!(told.get("next"), None);
    rest["after"] = json!(3000);
    let told = desk.answer("github.listPullFiles", rest).await;
    assert_eq!(told, json!({"items": []}));
}

#[tokio::test]
async fn spec_workarea_047_a_diff_past_one_answer_is_cut_after_a_whole_line_and_says_so() {
    let desk = Desk::signed_in().await;
    let line = format!("+{}\n", "\"é".repeat(40));
    let long = line.repeat(2_000);
    let half = line.repeat(230);
    desk.github.says(
        FILES,
        Ok(json!([
            file("one.rs", &half),
            file("two.rs", &half),
            file("three.rs", &long),
            file("four.rs", "+x")
        ])),
    );
    let mut asked = params("github.listPullFiles");
    let mut read = Vec::new();
    loop {
        let told = desk.answer("github.listPullFiles", asked.clone()).await;
        assert!(told.to_string().len() <= ROOM + 100);
        read.extend(told["items"].as_array().unwrap().iter().cloned());
        let Some(next) = told.get("next") else { break };
        asked["after"] = next.clone();
    }
    let paths: Vec<_> = read
        .iter()
        .map(|row| row["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["one.rs", "two.rs", "three.rs", "four.rs"]);
    let truncated: Vec<_> = read
        .iter()
        .map(|row| row["patchTruncated"] == true)
        .collect();
    assert_eq!(truncated, [false, false, true, false]);
    let kept = read[2]["patch"].as_str().unwrap();
    assert!(kept.len() > 30_000);
    assert!(kept.lines().all(|kept| kept == line.trim_end()));
}

fn changes(desk: &Desk) -> Vec<(GithubChange, GithubChangeStep)> {
    let kept = desk.audit.kept.lock().unwrap().clone();
    assert!(kept.iter().all(|record| record.caller == ann()));
    assert!(kept
        .windows(2)
        .all(|pair| pair[0].operation_id == pair[1].operation_id));
    kept.into_iter()
        .map(|record| match record.event {
            GithubAuditEvent::Change { change, step } => (change, step),
            other => panic!("{other:?} is no change"),
        })
        .collect()
}

fn merging() -> GithubChange {
    GithubChange::MergePull {
        repository: nessa_agent(),
        merge: PullMerge {
            number: 8,
            head: sha(HEAD),
            method: MergeMethod::Squash,
        },
    }
}

fn requested(id: &str) -> GithubChangeStep {
    GithubChangeStep::Requested {
        request_id: id.into(),
    }
}

#[tokio::test]
async fn spec_workarea_048_a_merge_names_the_head_the_person_saw_and_is_recorded_as_theirs() {
    let desk = Desk::signed_in().await;
    desk.github
        .says(MERGE, Ok(json!({"sha": COMMIT, "merged": true})));
    let told = desk
        .answer("github.mergePull", params("github.mergePull"))
        .await;
    assert_eq!(told, json!({"merged": true, "commit": COMMIT}));
    assert_eq!(
        desk.github.asked(),
        [format!(
            "{MERGE:?} {}",
            json!({"sha": HEAD, "merge_method": "squash"})
        )]
    );
    let done = GithubChanged::Merged {
        commit: sha(COMMIT),
    };
    assert_eq!(
        changes(&desk),
        [
            (merging(), requested("tap-1")),
            (merging(), GithubChangeStep::Ended(Ok(done)))
        ]
    );
}

#[tokio::test]
async fn spec_workarea_048_a_refused_or_unanswered_merge_is_settled_by_how_the_pull_request_stands()
{
    let not_allowed = GithubReadFailure::NotWritten(GithubWriteRefusal::NotAllowed);
    let conflict = GithubReadFailure::NotWritten(GithubWriteRefusal::Conflict);
    let gone = GithubReadFailure::Unreachable;
    let mut moved = open_pull();
    moved["head"]["sha"] = json!(COMMIT);
    let mut merged_elsewhere = merged_pull();
    merged_elsewhere["head"]["sha"] = json!(COMMIT);
    let unread = || Err(GithubReadFailure::Unreachable);
    let head_moved = ("github_head_moved", Happened::No);
    let not_mergeable = ("github_not_mergeable", Happened::No);
    let unknown = ("github_unreachable", Happened::Unknown);
    for (failure, stands, came_to) in [
        (not_allowed, Ok(merged_pull()), None),
        (conflict, Ok(merged_pull()), None),
        (gone, Ok(merged_pull()), None),
        (not_allowed, Ok(open_pull()), Some(not_mergeable)),
        (not_allowed, Ok(moved.clone()), Some(head_moved)),
        (not_allowed, Ok(merged_elsewhere), Some(head_moved)),
        (not_allowed, unread(), Some(unknown)),
        (conflict, Ok(moved.clone()), Some(head_moved)),
        (conflict, unread(), Some(unknown)),
        (gone, Ok(open_pull()), Some(unknown)),
        (gone, Ok(moved), Some(unknown)),
        (gone, unread(), Some(unknown)),
    ] {
        let desk = Desk::signed_in().await;
        desk.github.says(MERGE, Err(failure));
        desk.github.says(DETAIL, stands);
        let told = desk
            .ask("github.mergePull", params("github.mergePull"))
            .await;
        let GithubChangeStep::Ended(recorded) = changes(&desk)[1].1.clone() else {
            panic!("the end was not recorded");
        };
        match came_to {
            None => {
                let Told::Answer(told) = told else {
                    panic!("{failure:?} was refused");
                };
                assert_eq!(told["commit"], COMMIT);
                let found = GithubChanged::FoundMerged {
                    commit: sha(COMMIT),
                };
                assert_eq!(recorded, Ok(found));
            }
            Some(why) => {
                assert_eq!(refused(told), why, "{failure:?}");
                let expected = match why.0 {
                    "github_head_moved" => GithubNotChanged::HeadMoved,
                    "github_not_mergeable" => GithubNotChanged::NotMergeable,
                    _ => GithubNotChanged::Unknown(GithubReadError::Api(gone)),
                };
                assert_eq!(recorded, Err(expected), "{failure:?}");
            }
        }
    }
}

#[tokio::test]
async fn spec_workarea_048_a_merge_is_finished_and_recorded_when_nobody_waits_for_it() {
    let desk = Desk::signed_in().await;
    desk.github
        .says(MERGE, Ok(json!({"sha": COMMIT, "merged": true})));
    let release = Arc::new(Notify::new());
    *desk.github.hold.lock().unwrap() = Some(release.clone());
    let started = desk.github.started.notified();
    let asking = {
        let desk = desk.clone();
        tokio::spawn(async move {
            desk.ask("github.mergePull", params("github.mergePull"))
                .await
        })
    };
    started.await;
    asking.abort();
    assert!(asking.await.unwrap_err().is_cancelled());
    release.notify_waiters();
    let recorded = async {
        while desk.audit.kept.lock().unwrap().len() < 2 {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), recorded)
        .await
        .expect("the end is recorded");
    assert!(matches!(
        changes(&desk)[1].1,
        GithubChangeStep::Ended(Ok(GithubChanged::Merged { .. }))
    ));
}

#[tokio::test]
async fn spec_workarea_048_a_merge_cut_off_by_a_lock_is_recorded_as_not_known() {
    let desk = Desk::signed_in().await;
    desk.github
        .says(MERGE, Ok(json!({"sha": COMMIT, "merged": true})));
    let told = desk
        .while_held("github.mergePull", |desk| desk.vault.turn_to(2))
        .await;
    assert_eq!(refused(told), ("vault_locked", Happened::Unknown));
    assert_eq!(
        changes(&desk)[1].1,
        GithubChangeStep::Ended(Err(GithubNotChanged::Unknown(
            GithubReadError::NotConnected
        )))
    );
}

#[tokio::test]
async fn spec_workarea_049_an_issue_is_made_once_and_told_as_the_feed_tells_it() {
    let desk = Desk::signed_in().await;
    desk.github.says(GithubWriteKind::Issue, Ok(issue(12)));
    let told = desk
        .answer("github.createIssue", params("github.createIssue"))
        .await;
    assert_eq!(told["issue"]["number"], 12);
    assert_eq!(told["issue"]["repository"], REPOSITORY);
    assert_eq!(
        desk.github.asked(),
        [format!(
            "Issue {}",
            json!({"title": "It breaks", "body": "On *Monday*."})
        )]
    );
    let change = GithubChange::CreateIssue {
        repository: nessa_agent(),
        title: "It breaks".into(),
    };
    let done = GithubChanged::IssueCreated { number: 12 };
    assert_eq!(
        changes(&desk),
        [
            (change.clone(), requested("tap-2")),
            (change, GithubChangeStep::Ended(Ok(done)))
        ]
    );
}

#[tokio::test]
async fn spec_workarea_049_a_change_that_cannot_be_recorded_is_not_begun_or_not_known() {
    for method in ["github.mergePull", "github.createIssue"] {
        let desk = Desk::signed_in().await;
        everything_answers(&desk.github);
        desk.audit.full.store(true, Ordering::SeqCst);
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("audit_unavailable", Happened::No)
        );
        assert_eq!(desk.github.asked(), Vec::<String>::new());
        desk.audit.full.store(false, Ordering::SeqCst);
        *desk.audit.full_after.lock().unwrap() = Some(1);
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("audit_unavailable", Happened::Unknown)
        );
        assert_eq!(desk.github.asked().len(), 1);
    }
}

#[tokio::test]
async fn spec_workarea_049_what_github_refuses_about_one_thing_is_told_apart() {
    let rejected = GithubReadFailure::NotWritten(GithubWriteRefusal::Invalid);
    for (method, about) in [
        ("github.getPull", format!("{DETAIL:?}")),
        (
            "github.getPull",
            format!("{:?}", GithubReadKind::Repository),
        ),
        ("github.getPull", format!("{REVIEWS:?}")),
        ("github.getPull", format!("{NOTES:?}")),
        ("github.listPullFiles", format!("{FILES:?}")),
        ("github.mergePull", format!("{MERGE:?}")),
        ("github.createIssue", "Issue".into()),
    ] {
        let desk = Desk::signed_out().await;
        assert_eq!(
            desk.refusal(method, params(method)).await,
            ("github_not_connected", Happened::No),
            "{method}"
        );
        let writes = !method.starts_with("github.list") && !method.starts_with("github.get");
        for (failure, code, landed) in [
            (
                GithubReadFailure::Unauthorized,
                "github_not_connected",
                false,
            ),
            (GithubReadFailure::NotFound, "github_not_found", false),
            (GithubReadFailure::Moved, "github_not_found", false),
            (GithubReadFailure::Forbidden, "github_rejected", false),
            (rejected, "github_rejected", false),
            (GithubReadFailure::RateLimited, "github_unreachable", false),
            (GithubReadFailure::Unreachable, "github_unreachable", true),
            (GithubReadFailure::TooLarge, "github_unreachable", true),
            (GithubReadFailure::InvalidAnswer, "github_unreachable", true),
        ] {
            let desk = Desk::signed_in().await;
            everything_answers(&desk.github);
            desk.github
                .answers
                .lock()
                .unwrap()
                .insert(about.clone(), Err(failure));
            let happened = if writes && landed {
                Happened::Unknown
            } else {
                Happened::No
            };
            assert_eq!(
                desk.refusal(method, params(method)).await,
                (code, happened),
                "{method} {about} {failure:?}"
            );
        }
    }
}

fn at(path: &str, head: &str) -> Value {
    let mut row = file(path, "@@ -1 +1 @@\n-a\n+b");
    row["contents_url"] = json!(format!("https://api.github.com/x?ref={head}"));
    row
}

fn reading<'a>(
    desk: &'a Desk,
    on: &'a GithubRepository,
    stop: &tokio::sync::watch::Sender<bool>,
) -> PullRead<'a> {
    PullRead {
        connections: &desk.connections,
        on,
        number: 8,
        stop: stop.subscribe(),
    }
}

#[tokio::test]
async fn spec_ghpage_007_an_agent_reads_the_files_with_or_without_their_lines() {
    let desk = Desk::signed_in().await;
    let on = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop, _held) = tokio::sync::watch::channel(false);
    desk.github.says(FILES, Ok(json!([at("a.rs", HEAD)])));
    for patches in [true, false] {
        let part = PullPart {
            after: 0,
            room: 1_000,
            patches,
        };
        let read = reading(&desk, &on, &stop).part(part).await.unwrap();
        assert_eq!(read.items[0].path, "a.rs");
        assert_eq!(read.items[0].patch.is_some(), patches);
        assert!(!read.items[0].patch_truncated);
    }
}

#[tokio::test]
async fn spec_ghpage_008_a_whole_pull_request_is_of_one_commit_or_is_not_told() {
    let desk = Desk::signed_in().await;
    let on = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop, _held) = tokio::sync::watch::channel(false);
    let full =
        |head: &str| -> Vec<Value> { (0..30).map(|n| at(&format!("{n}.rs"), head)).collect() };
    let mut gone = file("gone.rs", "@@ -1 +0,0 @@\n-a");
    gone["status"] = json!("removed");
    pull_is(&desk.github, &open_pull());
    desk.github.says(FILES, Ok(json!(full(HEAD))));
    desk.github.says(pull_files(2), Ok(json!([gone])));
    let pull = reading(&desk, &on, &stop);
    let now = pull.at().await.unwrap();
    assert_eq!((now.head.as_str(), now.files), (HEAD, 31));
    let whole = |at: PullAt| {
        let pull = &pull;
        async move { pull.whole(&at, |file| file.path).await.unwrap() }
    };
    let PullWhole::Read(paths) = whole(now.clone()).await else {
        panic!("not read");
    };
    assert_eq!((paths.len(), paths[30].as_str()), (31, "gone.rs"));
    let larger = PullAt {
        files: 32,
        ..now.clone()
    };
    assert_eq!(whole(larger).await, PullWhole::Cut);

    let mut moved = open_pull();
    moved["head"]["sha"] = json!(COMMIT);
    pull_is(&desk.github, &moved);
    assert_eq!(whole(now.clone()).await, PullWhole::Moved);

    let mut retargeted = open_pull();
    retargeted["base"]["ref"] = json!("next");
    pull_is(&desk.github, &retargeted);
    assert_eq!(whole(now.clone()).await, PullWhole::Moved);

    pull_is(&desk.github, &open_pull());
    desk.github
        .says(pull_files(2), Ok(json!([at("late.rs", COMMIT)])));
    assert_eq!(whole(now).await, PullWhole::Moved);
}

#[tokio::test]
async fn spec_ghpage_007_a_part_is_told_only_while_the_head_and_the_base_stay() {
    let desk = Desk::signed_in().await;
    let on = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop, _held) = tokio::sync::watch::channel(false);
    let mut gone = file("gone.rs", "@@ -1 +0,0 @@\n-a");
    gone["status"] = json!("removed");
    pull_is(&desk.github, &open_pull());
    desk.github.says(FILES, Ok(json!([gone])));
    let pull = reading(&desk, &on, &stop);
    let now = pull.at().await.unwrap();
    let part = PullPart {
        after: 0,
        room: 1_000,
        patches: false,
    };
    assert!(pull.part_of(&now, part).await.unwrap().is_some());

    let mut moved = open_pull();
    moved["head"]["sha"] = json!(COMMIT);
    pull_is(&desk.github, &moved);
    assert!(pull.part_of(&now, part).await.unwrap().is_none());

    let mut retargeted = open_pull();
    retargeted["base"]["ref"] = json!("next");
    pull_is(&desk.github, &retargeted);
    desk.github
        .says(FILES, Ok(json!([file("a.rs", "@@ -1 +1 @@\n-a\n+b")])));
    assert!(pull.part_of(&now, part).await.unwrap().is_none());
}

fn numbered(number: u64, mut pull: Value) -> Value {
    pull["number"] = json!(number);
    pull
}

async fn found_among(listed: Value) -> (Value, Arc<Desk>) {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    desk.github.says(of_branch("topic"), Ok(listed));
    let told = desk
        .answer("github.findPull", params("github.findPull"))
        .await;
    (told["found"].clone(), desk)
}

#[tokio::test]
async fn spec_chatcard_005_the_open_pull_request_of_a_branch_is_found_with_its_checks() {
    let newer = numbered(12, merged_pull());
    let (found, _) = found_among(json!([newer, open_pull()])).await;
    assert_eq!(found["pull"]["number"], 8);
    assert_eq!(found["pull"]["state"], "open");
    assert_eq!(found["pull"]["checks"], "fail");
    assert_eq!(found["pull"]["checkRuns"][0]["name"], "Unit");
    assert_eq!(found["checksComplete"], true);
    assert_eq!(found["mergeable"], "ready");
}

#[tokio::test]
async fn spec_chatcard_005_without_an_open_one_the_one_touched_last_is_found_in_one_read() {
    let listed = json!([numbered(12, merged_pull()), numbered(11, merged_pull())]);
    let (found, desk) = found_among(listed).await;
    assert_eq!(found["pull"]["number"], 12);
    assert_eq!(found["pull"]["state"], "merged");
    assert_eq!(found["checksComplete"], false);
    assert_eq!(found["mergeable"], "blocked");
    assert_eq!(desk.github.asked().len(), 1);
}

#[tokio::test]
async fn spec_chatcard_005_an_open_one_behind_a_full_page_of_closed_ones_is_still_found() {
    let open_ones = GithubReadKind::OpenPullsOfBranch {
        branch: BranchName::parse("topic").unwrap(),
    };
    let full = u64::try_from(GithubReadKind::PULLS_OF_A_BRANCH).unwrap();
    let closed: Vec<Value> = (100..100 + full)
        .map(|number| numbered(number, merged_pull()))
        .collect();
    for (open, shown, state) in [
        (json!([open_pull()]), 8, "open"),
        (json!([]), 100, "merged"),
    ] {
        let desk = Desk::signed_in().await;
        pull_is(&desk.github, &open_pull());
        desk.github.says(of_branch("topic"), Ok(json!(closed)));
        desk.github.says(open_ones, Ok(open));
        let told = desk
            .answer("github.findPull", params("github.findPull"))
            .await;
        assert_eq!(told["found"]["pull"]["number"], shown);
        assert_eq!(told["found"]["pull"]["state"], state);
    }
}

#[tokio::test]
async fn spec_chatcard_005_a_branch_in_no_pull_request_or_of_another_name_finds_none() {
    let mut other = open_pull();
    other["head"]["ref"] = json!("topic-2");
    for listed in [json!([]), json!([other])] {
        let (found, desk) = found_among(listed).await;
        assert_eq!(found, Value::Null);
        assert_eq!(desk.github.asked().len(), 1);
    }
}

#[tokio::test]
async fn spec_chatcard_005_checks_that_cannot_be_read_are_told_as_not_whole() {
    let desk = Desk::signed_in().await;
    pull_is(&desk.github, &open_pull());
    desk.github
        .says(of_branch("topic"), Ok(json!([open_pull()])));
    desk.github.says(
        GithubReadKind::CheckRuns {
            sha: sha(HEAD),
            page: 1,
        },
        Err(GithubReadFailure::Forbidden),
    );
    let told = desk
        .answer("github.findPull", params("github.findPull"))
        .await;
    assert_eq!(told["found"]["checksComplete"], false);
}

#[tokio::test]
async fn spec_chatcard_005_a_refused_read_says_whether_the_sign_in_or_github_was_the_reason() {
    let ask = params("github.findPull");
    let out = Desk::signed_out().await;
    assert_eq!(
        out.refusal("github.findPull", ask.clone()).await,
        ("github_not_connected", Happened::No)
    );
    for (failure, code) in [
        (GithubReadFailure::Unauthorized, "github_not_connected"),
        (GithubReadFailure::NotFound, "github_not_found"),
        (GithubReadFailure::Forbidden, "github_rejected"),
        (GithubReadFailure::RateLimited, "github_unreachable"),
        (GithubReadFailure::Unreachable, "github_unreachable"),
    ] {
        let desk = Desk::signed_in().await;
        desk.github.says(of_branch("topic"), Err(failure));
        assert_eq!(
            desk.refusal("github.findPull", ask.clone()).await,
            (code, Happened::No),
            "{failure:?}"
        );
    }
}
