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
    Github, GithubArea, LiveChoice, LiveEvents, LiveNow, LiveUnread, NotChosen, RunTasks,
};
use nessa_github::application::{
    ApiFailure, DeviceAuthorization, DeviceCode, GithubAnswerMeta, GithubApi, GithubBody,
    GithubReadFailure, GithubResponse, PollAnswer,
};
use nessa_github::domain::{
    AccessToken, CommitSha, GithubAccount, GithubListedState, GithubReadKind, GithubRepository,
    GithubSignIn, GithubStatus, GithubUserRead, GithubWriteKind,
};
use nessa_github_access::{
    AuditUnavailable, GithubAccess, GithubAudit, GithubAuditEvent, GithubAuditRecord, GithubCaller,
    GithubConnections, GithubTokenStore, StoreUnavailable,
};
use nessa_timer::manual::ManualTimer;
use serde_json::{json, Value};
use tokio::sync::Notify;

const NOW: u64 = 1_793_030_400_000;
const INSTALL: &str = "https://github.com/apps/nessa/installations/new";
const REPOSITORY: &str = "nessalabs/nessa-agent";
const ROOM: usize = nessa_protocol::protocol::LISTED_ROOM_BYTES;

const METHODS: [&str; 13] = [
    "github.getStatus",
    "github.setLiveEvents",
    "github.connect",
    "github.cancelConnect",
    "github.disconnect",
    "github.listRepositories",
    "github.getFeed",
    "github.listIssues",
    "github.getDescription",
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
}

#[async_trait]
impl GithubAudit for Audit {
    async fn record(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        self.record_cleanup(record)
    }

    fn record_cleanup(&self, record: &GithubAuditRecord) -> Result<(), AuditUnavailable> {
        if self.full.load(Ordering::SeqCst) {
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
