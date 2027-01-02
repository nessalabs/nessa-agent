use super::*;

use base64::Engine;
use nessa_account_sign_in::infrastructure::halfway::{signs_out_at, SignedOut};
use nessa_agent_domain::agent_execution::leases::LeaseId;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_artifacts::application::{
    ArtifactOwner, ArtifactWrite, CommentWrite, VersionAsk, VersionDraft, WriteTarget,
};
use nessa_artifacts::domain::{
    CommentAnchor, CommentAuthorKind, CommentChange, CommentId, CommentText, WholeWriter,
};
use nessa_auth_ports::{
    application::{
        people_admin::{PersonAdmin, PersonAdminError, PersonRenameRequest},
        ports::{AccessError, AccessSnapshot, Decision, PolicyEvaluator, PortFuture},
    },
    domain::{
        Action, AppNamespace, AuthContext, OrganizationId, Owner, PersonName, PrincipalId, Resource,
    },
};
use nessa_copies::application::ReadProblem;
use nessa_copies::application::{CopiesStore, CopySource};
use nessa_copies::domain::SourceProblem;
use nessa_session_view::domain::ConversationId;
use std::collections::BTreeMap;

use crate::nessa_cloud::copies::infrastructure::written;
use crate::nessa_cloud::copies::infrastructure::{ChatFacts, CopiedComments};
use crate::NoCopies;

mod signed_out_midway;

const MOST_TRIES: usize = 50;
const CHAT: &str = "00000000-0000-4000-8000-000000000001";
const ANOTHERS_CHAT: &str = "00000000-0000-4000-8000-000000000002";

struct Chats;

#[async_trait]
impl ChatFacts for Chats {
    async fn title(&self, conversation: &ConversationId) -> Result<Option<String>, SourceProblem> {
        Ok((conversation.to_string() == CHAT).then(|| "Trip plans".into()))
    }

    async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem> {
        written(
            None,
            &OrganizationId::new("organization").unwrap(),
            comments,
        )
        .await
    }
}

fn by(who: &str) -> ActionContext {
    ActionContext::new(who, "desktop", uuid::Uuid::new_v4().to_string()).unwrap()
}

impl Computer {
    fn opens_its_artifacts(&self) {
        self.copied.bind(
            self.artifacts.clone(),
            self.session.context().organization_id().clone(),
            Arc::new(Chats),
        );
    }

    fn me(&self) -> String {
        self.session.context().principal_id().as_str().to_owned()
    }

    async fn publishes(
        &self,
        person: &str,
        app: AppNamespace,
        name: &str,
        text: &str,
    ) -> ArtifactId {
        let organization = self.session.context().organization_id().clone();
        let chat = if person == self.me() {
            CHAT
        } else {
            ANOTHERS_CHAT
        };
        let target = WriteTarget::Named {
            conversation: ConversationId::new(chat).unwrap(),
            owner: ArtifactOwner {
                owner: Owner::person(organization, PrincipalId::new(person).unwrap()),
                app,
            },
            name: ArtifactName::new(name).unwrap(),
            fresh: ArtifactId::from_bytes(*uuid::Uuid::new_v4().as_bytes()),
            project: None,
        };
        self.stores(target, VersionAsk::Publish, person, text).await
    }

    async fn rewrites(&self, id: ArtifactId, base: u32, text: &str) {
        let target = WriteTarget::Artifact { id, chat: None };
        let ask = VersionAsk::Whole {
            base,
            by: WholeWriter::Person,
            replaced: None,
        };
        self.stores(target, ask, &self.me(), text).await;
    }

    async fn stores(
        &self,
        target: WriteTarget,
        ask: VersionAsk,
        person: &str,
        text: &str,
    ) -> ArtifactId {
        let write = ArtifactWrite {
            target,
            ask,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Lease {
                    lease: LeaseId::new("lease").unwrap(),
                    turn: None,
                },
                author: by(person),
                contributors: Vec::new(),
                recorded_at_ms: NOW_MS,
            },
        };
        self.artifacts.write(text.into(), write).await.unwrap().id
    }

    async fn writes(&self, name: &str, text: &str) -> ArtifactId {
        self.publishes(&self.me(), AppNamespace::Nessa, name, text)
            .await
    }

    async fn comments(&self, artifact: ArtifactId, at_ms: u64, change: CommentChange) {
        let written = CommentWrite {
            artifact,
            by: by(&self.me()),
            written_by: CommentAuthorKind::Person,
            execution: None,
            at_ms,
            change,
        };
        self.artifacts.comment(written).await.unwrap();
    }

    async fn catches_up(&self) {
        for _ in 0..60 {
            if matches!(self.copies.copies.work().await, Turn::Rest(rest) if !rest.is_zero()) {
                return;
            }
        }
        panic!("the copies did not settle");
    }

    async fn turns_copies_on(&self, request: &str) {
        let on = json!({"requestId": request, "on": true});
        self.asks("copies.set", on).await;
        self.catches_up().await;
        assert_eq!(self.copies_state().await["state"], "up_to_date");
    }

    async fn copies_state(&self) -> Value {
        self.asks("copies.getStatus", json!({})).await
    }

    async fn listed(&self, computer: &str) -> Vec<Value> {
        let page = json!({"computerId": computer});
        let page = self.asks("copies.list", page).await;
        page["items"].as_array().unwrap().clone()
    }

    async fn reads(&self, computer: &str, artifact: ArtifactId, version: u32) -> Vec<u8> {
        let asked = json!({
            "computerId": computer, "artifactId": artifact.to_string(), "version": version, "offset": 0,
        });
        let read = self.asks("copies.read", asked).await;
        let data = read["data"].as_str().unwrap();
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap()
    }

    async fn signs_out(&self) -> Result<(), String> {
        let caller = CloudCaller {
            organization_id: "organization".into(),
            principal_id: "person".into(),
            credential_id: "credential".into(),
        };
        let done = self.connections.disconnect(caller).await;
        done.map(drop).map_err(|error| format!("{error:?}"))
    }
}

async fn a_computer_with_copies() -> (Clouds, Computer, Computer, ArtifactId) {
    let (clouds, first, second) = two_computers().await;
    first.opens_its_artifacts();
    second.opens_its_artifacts();
    let plan = first.writes("plan.md", "one").await;
    first.turns_copies_on("on").await;
    (clouds, first, second, plan)
}

fn text(text: &str) -> CommentText {
    CommentText::new(text).unwrap()
}

fn comment_id(n: u8) -> CommentId {
    CommentId::from_bytes([n; 16])
}

#[tokio::test]
async fn spec_copy_016_another_computer_lists_and_reads_what_this_one_copied() {
    let (clouds, first, second, plan) = a_computer_with_copies().await;
    let notes = AppNamespace::extension("notes").unwrap();
    let of_an_app = first.publishes(&first.me(), notes, "list.md", "milk").await;
    let anothers = first
        .publishes("somebody", AppNamespace::Nessa, "theirs.md", "theirs")
        .await;
    first.rewrites(plan, 1, "two").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    let status = first.copies_state().await;
    assert_eq!(
        (&status["state"], &status["copied"]),
        (&json!("up_to_date"), &json!(2))
    );
    assert!(clouds
        .copies
        .copy_at(&first.device(), &anothers.to_string())
        .is_none());

    let ids = [plan, of_an_app, anothers].map(|id| id.to_string());
    let found = first.asks("copies.find", json!({"artifactIds": ids})).await;
    let states: Vec<_> = found["copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["artifactId"].as_str().unwrap().to_owned(),
                one["state"].clone(),
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            (ids[0].clone(), json!("copied")),
            (ids[1].clone(), json!("copied"))
        ]
    );

    let computers = second.asks("copies.listComputers", json!({})).await;
    let rows = computers["items"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["computerId"], first.device());
    let listed = second.listed(&first.device()).await;
    let row = listed.iter().find(|one| one["name"] == "plan.md").unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(
        (&row["version"], &row["kind"]),
        (&json!(2), &json!("document"))
    );
    assert_eq!(second.reads(&first.device(), plan, 2).await, b"two");
    assert_eq!(second.reads(&first.device(), plan, 1).await, b"one");
    for asked in [
        json!({"computerId": second.device()}),
        json!({"computerId": format!("device_{:032x}", 9)}),
    ] {
        assert_eq!(
            second.refuses("copies.list", asked).await,
            "computer_not_found"
        );
    }
}

#[tokio::test]
async fn spec_copy_025_another_admin_of_the_gateway_reads_and_changes_nothing() {
    let (_, first, mut second, plan) = a_computer_with_copies().await;
    first.catches_up().await;
    assert_eq!(second.reads(&first.device(), plan, 1).await, b"one");
    second.is_used_by_a_colleague();
    let device = first.device();
    let copy =
        json!({"computerId": device, "artifactId": plan.to_string(), "version": 1, "offset": 0});
    for (method, params) in [
        ("copies.getStatus", json!({})),
        ("copies.listComputers", json!({})),
        ("copies.list", json!({"computerId": device})),
        ("copies.find", json!({"artifactIds": [plan.to_string()]})),
        ("copies.read", copy),
        ("copies.set", json!({"requestId": "theirs", "on": true})),
        (
            "copies.setArtifact",
            json!({"requestId": "one", "artifactId": plan.to_string(), "copy": true}),
        ),
    ] {
        assert_eq!(
            second.refuses(method, params).await,
            "not_allowed",
            "{method}"
        );
    }
    let events = second.records.events(USER).await.unwrap();
    let refused: Vec<_> = events
        .iter()
        .filter(|one| one.cause == "not_allowed")
        .map(|one| (one.asked.as_deref(), one.principal.as_deref()))
        .collect();
    let by = Some("colleague");
    assert_eq!(refused, [(Some("on"), by), (Some("copy"), by)]);
}

struct ForgetsTheSignIn(Arc<SignedIn>, Arc<dyn PolicyEvaluator>);

impl PolicyEvaluator for ForgetsTheSignIn {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        self.0.connection_changed();
        self.1.evaluate(context, action, resource, snapshot)
    }
}

#[tokio::test]
async fn spec_copy_025_a_refusal_is_kept_for_the_account_it_was_made_for() {
    let (_, mut first, _, plan) = a_computer_with_copies().await;
    first.is_used_by_a_colleague();
    let policy = first.front.policy.clone();
    first.front.policy = Arc::new(ForgetsTheSignIn(first.signed_in.clone(), policy));
    let one = json!({"requestId": "one", "artifactId": plan.to_string(), "copy": false});
    assert_eq!(
        first.refuses("copies.setArtifact", one).await,
        "not_allowed"
    );
    assert!(first.signed_in.present().is_none());
    let events = first.records.events(USER).await.unwrap();
    let refused = events.iter().filter(|one| one.cause == "not_allowed");
    assert_eq!(refused.count(), 1);
}

#[tokio::test]
async fn spec_copy_025_a_change_refused_for_a_new_sign_in_is_kept_for_the_earlier_one() {
    let (_, mut first, _, _) = a_computer_with_copies().await;
    let policy = first.front.policy.clone();
    first.front.policy = Arc::new(ForgetsTheSignIn(first.signed_in.clone(), policy));
    let off = json!({"requestId": "off", "on": false});
    has_code(&first, "copies.set", off, "cloud_not_connected").await;
    let events = first.records.events(USER).await.unwrap();
    let last = events.last().unwrap();
    let kept = (
        last.account.as_deref(),
        last.asked.as_deref(),
        last.cause.as_str(),
    );
    assert_eq!(kept, (Some(USER), Some("off"), "not_connected"));
}

#[tokio::test]
async fn spec_copy_014_a_change_asked_while_nobody_is_signed_in_is_recorded() {
    let (_, first, _, plan) = a_computer_with_copies().await;
    first.signs_out().await.unwrap();
    let on = json!({"requestId": "late", "on": true});
    has_code(&first, "copies.set", on, "cloud_not_connected").await;
    first.vault.lock(&first.window.lease()).unwrap();
    let one = json!({"requestId": "one", "artifactId": plan.to_string(), "copy": false});
    has_code(&first, "copies.setArtifact", one, "vault_locked").await;
    let events = first.records.events_page(USER, 0, 500, true).await.unwrap();
    let last: Vec<_> = events[events.len() - 2..]
        .iter()
        .map(|one| {
            (
                one.account.as_deref(),
                one.asked.as_deref(),
                one.cause.as_str(),
            )
        })
        .collect();
    let expected = [
        (None, Some("on"), "not_connected"),
        (None, Some("leave_out"), "vault_locked"),
    ];
    assert_eq!(last, expected);
    assert!(events[events.len() - 2..]
        .iter()
        .all(|one| one.principal.as_deref() == Some(first.me().as_str())));
}

#[tokio::test]
async fn spec_copy_025_what_is_read_while_somebody_signs_in_is_not_answered() {
    let (_, first, _, plan) = a_computer_with_copies().await;
    for (method, params) in [
        ("copies.getStatus", json!({})),
        ("copies.find", json!({"artifactIds": [plan.to_string()]})),
    ] {
        first.asks(method, params.clone()).await;
        let mut refused = None;
        for _ in 0..MOST_TRIES {
            let run = signs_out_at(
                0,
                first.answers_step_by_step(method, params.clone()),
                async {
                    first.signed_in.connection_changed();
                },
            )
            .await;
            if run.signed_out == SignedOut::BeforeTheAnswer {
                refused = Some(run.answer);
                break;
            }
        }
        let refused = refused.expect("the sign-in never changed while it was read");
        assert_eq!(refused["error"]["code"], "cloud_not_connected", "{method}");
    }
}

#[tokio::test]
async fn spec_copy_017_every_comment_and_reply_is_in_the_copy() {
    let (clouds, first, _, plan) = a_computer_with_copies().await;
    let minute = |n: u64| NOW_MS + n * 60_000;
    for n in 0..40 {
        let thread = CommentChange::Thread {
            id: comment_id(n),
            version: 1,
            anchor: (n == 0).then(|| CommentAnchor::new("one", "", "").unwrap()),
            text: text(&format!("thread {n}")),
        };
        first.comments(plan, minute(u64::from(n)), thread).await;
    }
    for n in 0..45 {
        let reply = CommentChange::Reply {
            thread: comment_id(0),
            id: comment_id(100 + n),
            text: text(&format!("reply {n}")),
        };
        first.comments(plan, minute(40 + u64::from(n)), reply).await;
    }
    first.rewrites(plan, 1, "two").await;
    let (me, id) = (first.me(), plan.to_string());
    let read = first.copied.artifact(&me, &id).await.unwrap();
    assert_eq!(read.chat_title.as_deref(), Some("Trip plans"));
    let file: Value = serde_json::from_slice(&read.comments.unwrap()).unwrap();
    let threads = file["items"].as_array().unwrap();
    assert_eq!(threads.len(), 40);
    assert!(file.get("next").is_none());
    let says = |rows: &Value| -> Vec<String> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|one| one["text"].as_str().unwrap().to_owned())
            .collect()
    };
    let named = |what: &str, count| {
        (0..count)
            .map(|n| format!("{what} {n}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(says(&file["items"]), named("thread", 40));
    assert_eq!(says(&threads[0]["replies"]), named("reply", 45));
    assert_eq!(threads[0]["outdated"], true);
    assert_eq!(threads[1]["outdated"], false);

    first.copies.copies.look_now();
    first.catches_up().await;
    let copy = clouds.copies.copy_at(&first.device(), &plan.to_string());
    assert_eq!(copy.unwrap().parts.len(), 3);
}

#[tokio::test]
async fn spec_copy_018_signing_out_leaves_no_copy_of_this_computer() {
    let (clouds, first, _, plan) = a_computer_with_copies().await;
    let device = first.device();
    assert!(clouds.copies.copy_at(&device, &plan.to_string()).is_some());
    first.signs_out().await.unwrap();
    assert_eq!(clouds.copies.copies_held(), 0);
    assert!(!clouds.copies.is_open(&device));
    first.rewrites(plan, 1, "after").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    clouds.copies.late_requests_arrive();
    assert_eq!(clouds.copies.copies_held(), 0);
    assert_eq!(first.copies_state().await["state"], "off");
    let list = json!({"computerId": device});
    has_code(&first, "copies.list", list, "cloud_not_connected").await;

    first.signs_in().await;
    first.turns_copies_on("again").await;
    assert_eq!(first.reads(&device, plan, 2).await, b"after");
}

#[tokio::test]
async fn spec_copy_018_copies_can_start_again_after_a_sign_out_whose_history_failed() {
    let (_, first, _, _) = a_computer_with_copies().await;
    first
        .cloud_audit
        .refuses_the_end
        .store(true, Ordering::SeqCst);
    assert!(first.signs_out().await.is_err());
    first
        .cloud_audit
        .refuses_the_end
        .store(false, Ordering::SeqCst);
    first.signs_in().await;
    first.turns_copies_on("again").await;
}

#[tokio::test]
async fn spec_copy_020_each_refusal_has_its_own_code() {
    let (_, mut first, _) = two_computers().await;
    first.opens_its_artifacts();
    let gone = format!("{:032x}", 7);
    let one = json!({"requestId": "one", "artifactId": gone, "copy": false});
    let refused = first.answers("copies.setArtifact", one).await;
    assert_eq!(
        refused["error"],
        json!({"code": "artifact_not_found", "applied": "unknown"})
    );
    first.turns_copies_on("on").await;
    let reused = json!({"requestId": "on", "on": false});
    has_code(&first, "copies.set", reused, "request_reused").await;
    let read = json!({"computerId": first.device(), "artifactId": gone, "version": 1, "offset": 0});
    has_code(&first, "copies.read", read, "copy_not_found").await;
    first.vault.lock(&first.window.lease()).unwrap();
    has_code(&first, "copies.listComputers", json!({}), "vault_locked").await;
    first.front.copies = Err(NoCopies::NotConfigured);
    has_code(&first, "copies.getStatus", json!({}), "cloud_not_set_up").await;
    first.front.copies = Err(NoCopies::StorageUnavailable);
    has_code(&first, "copies.getStatus", json!({}), "unavailable").await;
}

#[tokio::test]
async fn spec_copy_020_params_outside_the_contract_are_refused() {
    let (_, first, _) = two_computers().await;
    first.opens_its_artifacts();
    let artifact = format!("{:032x}", 1);
    let device = first.device();
    let many = |count: usize| json!({"artifactIds": (0..count).map(|n| format!("{n:032x}")).collect::<Vec<_>>()});
    let long = "x".repeat(257);
    for (method, params) in [
        ("copies.getStatus", json!({"extra": 1})),
        ("copies.set", json!({"requestId": "", "on": true})),
        ("copies.set", json!({"requestId": long, "on": true})),
        (
            "copies.setArtifact",
            json!({"requestId": "a", "artifactId": "x", "copy": true}),
        ),
        (
            "copies.setArtifact",
            json!({"requestId": "a", "artifactId": artifact.replace('0', "A"), "copy": true}),
        ),
        ("copies.listComputers", json!({"after": ""})),
        ("copies.list", json!({"computerId": "device_1"})),
        (
            "copies.list",
            json!({"computerId": device, "after": "x".repeat(513)}),
        ),
        (
            "copies.list",
            json!({"computerId": device, "after": "a b/"}),
        ),
        ("copies.find", json!({"artifactIds": [artifact, artifact]})),
        ("copies.find", many(0)),
        ("copies.find", many(101)),
        (
            "copies.read",
            json!({"computerId": device, "artifactId": "x", "version": 1, "offset": 0}),
        ),
        (
            "copies.read",
            json!({"computerId": device, "artifactId": artifact, "version": 0, "offset": 0}),
        ),
        (
            "copies.read",
            json!({"computerId": device, "artifactId": artifact, "version": 1, "offset": 67_108_864}),
        ),
    ] {
        has_code(&first, method, params, "invalid_request").await;
    }
    first.asks("copies.find", many(100)).await;
}

struct NamesFail;

impl PersonAdmin for NamesFail {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }
}

struct ChatsWhoseNamesFail;

#[async_trait]
impl ChatFacts for ChatsWhoseNamesFail {
    async fn title(&self, _: &ConversationId) -> Result<Option<String>, SourceProblem> {
        Ok(None)
    }

    async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem> {
        let organization = OrganizationId::new("organization").unwrap();
        written(Some(&NamesFail), &organization, comments).await
    }
}

#[tokio::test]
async fn spec_copy_017_names_that_were_not_read_are_not_copied_as_missing() {
    let (_, first, _) = two_computers().await;
    let organization = first.session.context().organization_id().clone();
    let chats = Arc::new(ChatsWhoseNamesFail);
    first
        .copied
        .bind(first.artifacts.clone(), organization, chats);
    let plan = first.writes("plan.md", "one").await;
    let (me, id) = (first.me(), plan.to_string());
    assert!(first.copied.artifact(&me, &id).await.is_ok());
    let thread = CommentChange::Thread {
        id: comment_id(1),
        version: 1,
        anchor: None,
        text: text("hello"),
    };
    first.comments(plan, NOW_MS, thread).await;
    let read = first.copied.artifact(&me, &id).await;
    assert!(matches!(read, Err(SourceProblem::Unavailable(_))));
}

#[tokio::test]
async fn spec_copy_011_a_list_says_how_many_it_left_out() {
    let (clouds, first, _, plan) = a_computer_with_copies().await;
    first.writes("more.md", "more").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    let mut changed = clouds
        .copies
        .copy_at(&first.device(), &plan.to_string())
        .unwrap();
    changed.details.files.clear();
    clouds.copies.put_back(changed);
    let asked = json!({"computerId": first.device()});
    let page = first.asks("copies.list", asked).await;
    assert_eq!(page["unreadable"], 1);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_copy_021_an_opened_vault_starts_the_copies_that_wait_for_it() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
    let running = tokio::spawn(first.copies.clone().run());
    first.vault.lock(&first.window.lease()).unwrap();
    let more = first.writes("more.md", "more").await;
    first.copies.copies.look_now();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(clouds.copies.copies_held(), 1);
    first
        .vault
        .unlock(&first.window.lease(), passphrase())
        .unwrap();
    let there = async {
        while clouds
            .copies
            .copy_at(&first.device(), &more.to_string())
            .is_none()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), there)
        .await
        .unwrap();
    running.abort();
}

#[tokio::test]
async fn spec_copy_024_an_artifact_written_while_copies_rest_is_copied_soon() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
    let running = [
        tokio::spawn(first.copies.clone().run()),
        tokio::spawn(
            first
                .copies
                .clone()
                .follows_artifacts(first.artifacts.changes()),
        ),
    ];
    tokio::time::sleep(Duration::from_millis(300)).await;
    let more = first.writes("more.md", "more").await;
    let there = async {
        while clouds
            .copies
            .copy_at(&first.device(), &more.to_string())
            .is_none()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), there)
        .await
        .unwrap();
    running.iter().for_each(|one| one.abort());
}

#[tokio::test]
async fn spec_copy_012_computers_are_not_shown_after_signing_out_while_names_were_read() {
    let (_, _first, second, _) = a_computer_with_copies().await;
    second.time.set(NOW_MS + 30_000);
    second.names.at_list.store(true, Ordering::SeqCst);
    let (refused, ()) = tokio::join!(second.refuses("copies.listComputers", json!({})), async {
        second.names.reached.notified().await;
        second.connections.disconnect(cloud_caller()).await.unwrap();
        second.names.go_on.notify_one();
    });
    assert_eq!(refused, "cloud_not_connected");

    second.names.at_list.store(false, Ordering::SeqCst);
    second.signs_in().await;
    let reading = second.copies.reader.reading().await.unwrap();
    second.connections.disconnect(cloud_caller()).await.unwrap();
    second.signs_in().await;
    let still = second.copies.reader.still(&reading).await;
    assert_eq!(still, Err(ReadProblem::NotConnected));
    let reading = second.copies.reader.reading().await.unwrap();
    second.vault.lock(&second.window.lease()).unwrap();
    second
        .vault
        .unlock(&second.window.lease(), passphrase())
        .unwrap();
    let still = second.copies.reader.still(&reading).await;
    assert_eq!(still, Err(ReadProblem::VaultLocked));
}

#[tokio::test(start_paused = true)]
async fn spec_ndev_081_names_never_hold_up_an_answer_and_are_asked_for_sparingly() {
    let (_, first, second, _) = a_computer_with_copies().await;
    second.names.asked.store(0, Ordering::SeqCst);
    let device = first.device();
    let fallback = format!("Device {}", &device[device.len() - 4..]);
    let name = async || {
        let rows = second.asks("copies.listComputers", json!({})).await;
        rows["items"][0]["name"].as_str().unwrap().to_owned()
    };
    let asked = || second.names.asked.load(Ordering::SeqCst);
    assert_eq!(name().await, fallback);
    assert_eq!(asked(), 1);
    second.names.calls(&device, "Studio");
    assert_eq!(name().await, fallback);
    assert_eq!(asked(), 1);
    second.time.set(NOW_MS + 30_000);
    assert_eq!(name().await, "Studio");
    second.time.set(NOW_MS + 300_000);
    assert_eq!(name().await, "Studio");
    assert_eq!(asked(), 2);
    second.names.never_answers.store(true, Ordering::SeqCst);
    second.time.set(NOW_MS + 330_000);
    let answered = tokio::time::timeout(Duration::from_secs(4), name()).await;
    assert_eq!(answered.unwrap(), "Studio");
    assert_eq!(asked(), 3);
}

#[tokio::test]
async fn binding_artifacts_after_keeper_starts_wakes_copies_without_backoff() {
    let (clouds, first, second, _plan) = a_computer_with_copies().await;
    assert_eq!(second.listed(&first.device()).await.len(), 1);
    let fresh_copied = Arc::new(StoredArtifacts::default());
    let address = ServiceAddress::read("https://service.example").unwrap();
    let client = CloudClient::builder(address, clouds.devices.clone())
        .tries(1)
        .build()
        .unwrap();
    let calls = CloudCalls::new(client);
    let ports = CopyPorts {
        sign_ins: Arc::new(CopySignIns {
            signed_in: first.signed_in.clone(),
            calls,
        }),
        service: Arc::new(CloudCopies),
        source: fresh_copied.clone(),
        store: first.records.clone(),
        clock: Arc::new(CopyTime(first.time.clone())),
        entropy: Arc::new(OsEntropy),
    };
    let restarted = Arc::new(CopyKeeper::new(
        ports,
        first.copies.devices.clone(),
        first.signed_in.clone(),
    ));
    fresh_copied.wake_on_bind(Arc::downgrade(&restarted.copies));
    first.writes("after-restart.md", "two").await;
    let running = tokio::spawn(restarted.clone().run());
    while !restarted.copies.is_waiting() {
        tokio::task::yield_now().await;
    }
    assert_eq!(second.listed(&first.device()).await.len(), 1);
    fresh_copied.bind(
        first.artifacts.clone(),
        first.session.context().organization_id().clone(),
        Arc::new(Chats),
    );
    let synced = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if second.listed(&first.device()).await.len() == 2 {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    running.abort();
    assert!(
        synced.is_ok(),
        "copies should wake immediately on bind without waiting on startup backoff"
    );
}
