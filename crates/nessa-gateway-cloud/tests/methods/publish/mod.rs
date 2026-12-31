use std::sync::Arc;

use crate::nessa_cloud::publish::{Approvers, PagesForAgents};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth_ports::{
    application::{
        ports::{AccessError, AccessReader, AccessSnapshot, PortFuture},
        session::AuthenticatedSession,
    },
    domain::{AudienceId, CredentialId, MembershipRole, OrganizationId, PrincipalId},
};
use nessa_cloud_contract::{LimitedUse, Refusal, ServiceFeature};
use nessa_conversation::application::{
    AgentPages, AgentPublish, ConversationCaller, NotPublished, PageAccessAsk, ReviewAnswerer,
};
use nessa_publish::{
    application::*,
    infrastructure::{
        stand_in::{Fault, JustMe, Operation, PagesStandIn},
        SqliteLedger,
    },
};
use nessa_session_view::view::ConversationPublishAccess;

use serde_json::{json, Value};

use super::front::{gateway, signed_in, Front, Standing};

mod artifact_shelf;

const APP: &str = "00000000000000000000000000000001";
const DOC: &str = "00000000000000000000000000000002";
const NO_PAGE: &str = "page_00000000000000000000000000000001";

struct Signed(std::sync::Mutex<Result<Session, AccountProblem>>);

#[async_trait]
impl Accounts for Signed {
    async fn session(&self) -> Result<Session, AccountProblem> {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Default)]
struct Held {
    is_gone: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl ArtifactVersions for Held {
    async fn version(
        &self,
        caller: &Caller,
        artifact: &str,
        version: u32,
    ) -> Result<ArtifactVersion, ArtifactProblem> {
        if self.is_gone.load(std::sync::atomic::Ordering::SeqCst) || caller.principal == "colleague"
        {
            return Err(ArtifactProblem::NotFound);
        }
        let (title, media_type) = match artifact {
            APP => ("Trip planner", "text/html"),
            DOC => ("Secret plan", "text/markdown"),
            _ => return Err(ArtifactProblem::NotFound),
        };
        Ok(ArtifactVersion {
            title: title.into(),
            media_type: media_type.into(),
            bytes: format!("{artifact} {version}").into_bytes(),
        })
    }

    async fn title(
        &self,
        caller: &Caller,
        artifact: &str,
    ) -> Result<Option<String>, ArtifactProblem> {
        Ok(self
            .version(caller, artifact, 1)
            .await
            .ok()
            .map(|version| version.title))
    }
}

#[derive(Default)]
struct Kept(std::sync::Mutex<Vec<AuditRecord>>);

#[async_trait]
impl PagesAudit for Kept {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

struct NoAnswer;

impl AccessReader for NoAnswer {
    fn read<'a>(&'a self, _credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
}

pub(super) struct Publishing {
    front: Front,
    session: AuthenticatedSession,
    cloud: Arc<PagesStandIn>,
    signed: Arc<Signed>,
    held: Arc<Held>,
    pages: Arc<Pages>,
    audit: Arc<Kept>,
    _folder: tempfile::TempDir,
}

impl Publishing {
    async fn new() -> Self {
        Self::of("user_1").await
    }

    async fn of(account: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let private = folder.path().join("pages");
        nessa_local_storage::create_directory(&private).unwrap();
        let cloud = Arc::new(PagesStandIn::new(account, Some("saurav")));
        let signed = Arc::new(Signed(std::sync::Mutex::new(Ok(Session {
            account: Account {
                id: account.into(),
                username: Some("saurav".into()),
                needs_username: false,
                badge: true,
            },
            pages: cloud.clone(),
            builders: Arc::new(JustMe::new(account)),
        }))));
        let audit = Arc::new(Kept::default());
        let held = Arc::new(Held::default());
        let pages = Arc::new(Pages::new(World {
            accounts: signed.clone(),
            artifacts: held.clone(),
            shared: Arc::new(AppsStay),
            ledger: Arc::new(SqliteLedger::open(&private.join("pages.sqlite3")).unwrap()),
            audit: audit.clone(),
        }));
        let front = Front {
            pages: Some(pages.clone()),
            ..Front::default()
        };
        let session = signed_in("person");
        Self {
            front,
            session,
            cloud,
            signed,
            held,
            pages,
            audit,
            _folder: folder,
        }
    }

    async fn answer(&self, method: &str, params: Value) -> Value {
        self.front.answers(&self.session, method, params).await
    }

    async fn told(&self, method: &str, params: Value) -> Value {
        let answer = self.answer(method, params).await;
        assert!(answer["ok"].as_bool().unwrap(), "{method}: {answer}");
        answer["payload"].clone()
    }

    async fn refused(&self, method: &str, params: Value) -> String {
        let answer = self.answer(method, params).await;
        answer["error"]["code"]
            .as_str()
            .unwrap_or_else(|| panic!("{method}: {answer}"))
            .to_owned()
    }

    fn for_agents(&self) -> PagesForAgents {
        self.for_agents_asking(self.front.standing.clone())
    }

    fn for_agents_asking(&self, access: Arc<dyn AccessReader>) -> PagesForAgents {
        PagesForAgents::new(
            self.pages.clone(),
            Approvers {
                audience: AudienceId::new("gateway").unwrap(),
                gateway: gateway(),
                access,
                policy: self.front.policy.clone(),
                clock: self.front.standing.clone(),
            },
            "https://nessa.page".parse().unwrap(),
        )
    }

    async fn published(&self) -> Value {
        self.told("pages.publish", first("request-1", APP)).await["page"].clone()
    }
}

fn first(request: &str, artifact: &str) -> Value {
    json!({
        "requestId": request,
        "artifactId": artifact,
        "version": 1,
        "first": {
            "access": "public",
            "name": "trip",
            "options": {"copies": true, "searchable": true},
            "together": false
        }
    })
}

fn on(page: &Value, request: &str) -> Value {
    json!({
        "requestId": request,
        "pageId": page["summary"]["pageId"],
        "ifRevision": page["summary"]["revision"]
    })
}

fn with(mut params: Value, more: Value) -> Value {
    for (name, value) in more.as_object().unwrap() {
        params[name] = value.clone();
    }
    params
}

#[tokio::test]
async fn an_app_is_published_updated_restored_and_taken_down() {
    let publishing = Publishing::new().await;
    let one = publishing.published().await;
    assert_eq!(one["summary"]["state"], "live");
    assert_eq!(one["summary"]["title"], "Trip planner");
    assert_eq!(one["summary"]["artifactVersion"], 1);
    assert_eq!(one["badge"], true);
    assert_eq!(one["options"], json!({"copies": true, "searchable": true}));

    let update = with(
        on(&one, "request-2"),
        json!({"artifactId": APP, "version": 2, "note": "Adds hotels"}),
    );
    let two = publishing.told("pages.publish", update).await["page"].clone();
    assert_eq!(two["summary"]["artifactVersion"], 2);
    let page = json!({"pageId": two["summary"]["pageId"]});
    let releases = publishing.told("pages.listReleases", page.clone()).await;
    assert_eq!(releases["items"].as_array().unwrap().len(), 2);

    let back = with(
        on(&two, "request-3"),
        json!({"release": one["summary"]["release"]}),
    );
    let three = publishing.told("pages.restoreRelease", back).await["page"].clone();
    assert_eq!(three["summary"]["release"], one["summary"]["release"]);

    let down = publishing
        .told("pages.unpublish", on(&three, "request-4"))
        .await["page"]
        .clone();
    assert_eq!(down["summary"]["state"], "down");
    assert_eq!(down["summary"].get("release"), None);

    let listed = publishing.told("pages.list", json!({})).await;
    assert_eq!(listed["items"][0]["pageId"], one["summary"]["pageId"]);
    let found = publishing
        .told("pages.findByArtifact", json!({"artifactId": APP}))
        .await;
    assert_eq!(found["page"]["summary"]["state"], "down");
    let visits = publishing.told("pages.listVisits", page.clone()).await;
    assert_eq!(
        visits["items"],
        json!([{"day": "2025-12-06", "visits": 8}, {"day": "2025-12-05", "visits": 3}])
    );

    publishing
        .told("pages.delete", on(&down, "request-5"))
        .await;
    assert_eq!(
        publishing.refused("pages.get", page).await,
        "page_not_found"
    );
    let gone = publishing
        .told("pages.findByArtifact", json!({"artifactId": APP}))
        .await;
    assert_eq!(gone, json!({"artifactId": APP}));
}

#[tokio::test]
async fn the_same_request_after_a_lost_answer_publishes_once() {
    let publishing = Publishing::new().await;
    for _ in 0..3 {
        publishing.cloud.next(Operation::Switch, Fault::AnswerLost);
    }
    let asked = first("request-1", APP);
    assert_eq!(
        publishing.answer("pages.publish", asked.clone()).await["error"],
        json!({"code": "publish_unconfirmed", "applied": "unknown"})
    );
    let page = publishing.told("pages.publish", asked).await["page"].clone();
    assert_eq!(page["summary"]["state"], "live");
    assert_eq!(publishing.cloud.switches().len(), 1);
}

fn over(limit: LimitedUse, resets_at_ms: Option<u64>) -> Fault {
    Fault::Refused(Refusal::OverLimit {
        message: String::new(),
        limit,
        allowed: 50,
        used: 50,
        asked: 1,
        tier_helps: true,
        while_new: false,
        resets_at_ms,
    })
}

#[tokio::test]
async fn spec_cloudui_015_a_limit_reaches_the_app_and_an_agent_as_the_service_said_it() {
    let publishing = Publishing::new().await;
    let tomorrow = 86_400_000;
    publishing.cloud.next(
        Operation::Start,
        over(LimitedUse::PublishesPerDay, Some(tomorrow)),
    );
    let refused = publishing.answer("pages.publish", first("one", APP)).await;
    assert_eq!(refused["error"]["code"], "page_limit_reached");
    let made = publishing.told("pages.list", json!({})).await;
    assert_eq!(made["items"].as_array().unwrap().len(), 1);
    assert_eq!(refused["error"]["applied"], "unknown");
    assert_eq!(
        refused["error"]["details"],
        json!({
            "limit": "publishes_per_day",
            "allowed": 50,
            "used": 50,
            "tierHelps": true,
            "whileNew": false,
            "resetsAtMs": tomorrow,
        })
    );
    let paused = Refusal::FeaturePaused {
        message: String::new(),
        feature: ServiceFeature::Publishing,
        for_everyone: true,
    };
    publishing
        .cloud
        .next(Operation::Start, Fault::Refused(paused));
    let refused = publishing.answer("pages.publish", first("two", APP)).await;
    assert_eq!(refused["error"]["code"], "publishing_paused");
    assert_eq!(refused["error"]["details"], json!({"forEveryone": true}));

    let agents = publishing.for_agents();
    let asked = AgentPublish {
        name: Some("plan".into()),
        ..wants(DOC)
    };
    let ready = agents.prepare(&turn(), asked, 1).await.unwrap();
    publishing
        .cloud
        .next(Operation::Start, over(LimitedUse::Pages, None));
    let person = answered_by("person", "credential-person");
    assert_eq!(
        agents
            .publish(&turn(), "chat/turn", &ready, &person, going())
            .await,
        Err("page_limit_reached: pages, a higher plan allows more".to_owned())
    );
}

#[tokio::test]
async fn a_change_made_from_an_old_look_is_told_what_is_there_now() {
    let publishing = Publishing::new().await;
    let one = publishing.published().await;
    let update = with(
        on(&one, "request-2"),
        json!({"artifactId": APP, "version": 2}),
    );
    let two = publishing.told("pages.publish", update).await["page"].clone();
    let late = with(
        on(&one, "request-3"),
        json!({"artifactId": APP, "version": 3}),
    );
    let answer = publishing.answer("pages.publish", late).await;
    assert_eq!(answer["error"]["code"], "page_changed");
    let details = &answer["error"]["details"];
    assert_eq!(details["revision"], two["summary"]["revision"]);
    assert_eq!(details["release"], two["summary"]["release"]);
    let again = publishing
        .answer("pages.publish", first("request-4", APP))
        .await;
    assert_eq!(again["error"]["code"], "already_published");
}

#[tokio::test]
async fn access_and_live_settings_are_changed_on_the_page() {
    let publishing = Publishing::new().await;
    let doc = publishing
        .told("pages.publish", first("request-1", DOC))
        .await["page"]
        .clone();
    let private = publishing
        .told(
            "pages.setAccess",
            with(on(&doc, "request-2"), json!({"access": "private"})),
        )
        .await["page"]
        .clone();
    assert_eq!(private["summary"]["access"], "private");
    assert_eq!(private["options"]["searchable"], false);

    let mut app = first("request-3", APP);
    app["first"]["name"] = json!("planner");
    let app = publishing.told("pages.publish", app).await["page"].clone();
    let together = json!({
        "requestId": "request-4",
        "pageId": app["summary"]["pageId"],
        "ifLiveRevision": app["live"]["revision"],
        "together": true,
        "anyone": "edit"
    });
    let shared = publishing.told("pages.setLive", together).await["page"].clone();
    assert_eq!(shared["live"]["anyone"], "edit");
    assert!(shared.get("accessFixed").is_none());
    let id = shared["summary"]["pageId"].as_str().unwrap();
    publishing.cloud.write_content(id);
    let shared = publishing.told("pages.get", json!({"pageId": id})).await["page"].clone();
    assert_eq!(shared["accessFixed"], "shared_content");
    let switch = with(on(&shared, "request-5"), json!({"access": "private"}));
    assert_eq!(
        publishing.refused("pages.setAccess", switch).await,
        "shared_content_stays"
    );
}

#[tokio::test]
async fn a_page_whose_artifact_is_gone_is_not_opened_to_more_people() {
    let publishing = Publishing::new().await;
    let page = publishing.published().await;
    let gone = &publishing.held.is_gone;
    gone.store(true, std::sync::atomic::Ordering::SeqCst);
    let together = json!({
        "requestId": "request-2",
        "pageId": page["summary"]["pageId"],
        "ifLiveRevision": page["live"]["revision"],
        "together": true,
        "anyone": "edit"
    });
    let refused = publishing.refused("pages.setLive", together).await;
    assert_eq!(refused, "artifact_not_found");
}

fn link_of(page: &Value) -> &str {
    page["summary"]["link"].as_str().unwrap()
}

#[tokio::test]
async fn a_link_only_page_shows_its_link_and_gets_a_new_one() {
    let publishing = Publishing::new().await;
    let open = publishing.published().await;
    assert_eq!(open["summary"].get("link"), None);
    let by_link = with(on(&open, "request-2"), json!({"access": "link"}));
    let page = publishing.told("pages.setAccess", by_link).await["page"].clone();
    assert_eq!(page["summary"]["access"], "link");
    assert_eq!(
        page["options"],
        json!({"copies": true, "searchable": false})
    );
    assert!(!link_of(&page).contains('#'));

    let ask = on(&page, "request-3");
    let renewed = publishing.told("pages.replaceLink", ask.clone()).await["page"].clone();
    assert_ne!(link_of(&renewed), link_of(&page));
    let again = publishing.told("pages.replaceLink", ask).await["page"].clone();
    assert_eq!(link_of(&again), link_of(&renewed));
    assert_eq!(
        publishing
            .refused("pages.replaceLink", on(&page, "request-4"))
            .await,
        "page_changed"
    );

    let private = with(on(&renewed, "request-5"), json!({"access": "private"}));
    let private = publishing.told("pages.setAccess", private).await["page"].clone();
    assert_eq!(private["summary"].get("link"), None);
    let none = publishing
        .refused("pages.replaceLink", on(&private, "request-6"))
        .await;
    assert_eq!(none, "invalid_request");
    let records = publishing.audit.0.lock().unwrap();
    assert!(records
        .iter()
        .any(|record| record.act == PageAct::ReplaceLink));
    let (_, secret) = link_of(&renewed).rsplit_once('/').unwrap();
    assert!(!secret.is_empty() && !format!("{records:?}").contains(secret));
}

#[tokio::test]
async fn a_malformed_request_is_refused_before_anything_is_asked() {
    let publishing = Publishing::new().await;
    let page = json!({"summary": {"pageId": NO_PAGE, "change": 1}});
    let publish = first("request-1", APP);
    let mut named_private = publish.clone();
    named_private["first"]["access"] = json!("private");
    let mut named_link = publish.clone();
    named_link["first"]["access"] = json!("link");
    let mut unnamed = publish.clone();
    unnamed["first"].as_object_mut().unwrap().remove("name");
    let mut bad_name = publish.clone();
    bad_name["first"]["name"] = json!("Trip--1");
    let release = json!({"release": "release_1"});
    for (method, params) in [
        (
            "pages.publish",
            with(publish.clone(), json!({"requestId": ""})),
        ),
        (
            "pages.publish",
            with(publish.clone(), json!({"version": 0})),
        ),
        (
            "pages.publish",
            with(publish.clone(), json!({"version": 201})),
        ),
        ("pages.publish", with(publish.clone(), json!({"note": ""}))),
        (
            "pages.publish",
            with(publish.clone(), json!({"note": "a\u{0}"})),
        ),
        (
            "pages.publish",
            with(publish.clone(), json!({"artifactId": "1"})),
        ),
        (
            "pages.publish",
            with(publish.clone(), json!({"pageId": NO_PAGE})),
        ),
        ("pages.publish", named_private),
        ("pages.publish", named_link),
        (
            "pages.setAccess",
            with(
                on(&page, "request-1"),
                json!({"access": "link", "name": "trip"}),
            ),
        ),
        (
            "pages.replaceLink",
            with(on(&page, "request-1"), json!({"ifRevision": 0})),
        ),
        ("pages.publish", unnamed),
        ("pages.publish", bad_name),
        ("pages.get", json!({"pageId": "page_1"})),
        ("pages.list", json!({"after": "a b"})),
        (
            "pages.restoreRelease",
            with(on(&page, "request-1"), release),
        ),
        (
            "pages.unpublish",
            with(on(&page, "request-1"), json!({"ifRevision": 0})),
        ),
        (
            "pages.setAccess",
            with(on(&page, "request-1"), json!({"access": "public"})),
        ),
    ] {
        assert_eq!(
            publishing.refused(method, params.clone()).await,
            "invalid_request",
            "{method} {params}"
        );
    }
    assert!(publishing.cloud.calls().is_empty());
}

#[tokio::test]
async fn an_account_that_cannot_be_used_is_told_apart() {
    let publishing = Publishing::new().await;
    for (problem, code) in [
        (AccountProblem::Locked, "vault_locked"),
        (AccountProblem::NotConnected, "cloud_not_connected"),
        (AccountProblem::Unavailable, "unavailable"),
    ] {
        *publishing.signed.0.lock().unwrap() = Err(problem);
        assert_eq!(publishing.refused("pages.list", json!({})).await, code);
    }
    let without = Publishing {
        front: Front::default(),
        ..publishing
    };
    assert_eq!(
        without.refused("pages.list", json!({})).await,
        "cloud_not_set_up"
    );
}

fn owner_without_publishing() -> Vec<&'static str> {
    let mut grants = nessa_types::permissions::owner();
    grants.retain(|grant| *grant != "pages.publish");
    grants
}

fn turn() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("organization").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "credential-person".into(),
        action_id: "agent-call".into(),
        person: None,
    }
}

fn wants(artifact: &str) -> AgentPublish {
    AgentPublish {
        artifact: ArtifactId::parse(artifact).unwrap(),
        version: None,
        note: None,
        access: Some(PageAccessAsk::Public),
        name: Some("trip".into()),
        together: None,
    }
}

fn going() -> tokio::sync::watch::Receiver<bool> {
    tokio::sync::watch::channel(false).1
}

fn answered_by(principal: &str, credential: &str) -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: credential.into(),
        request_id: "answer".into(),
        owner: true,
    }
}

#[tokio::test]
async fn spec_pagepub_015_the_card_says_what_will_be_published_and_that_is_published() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    assert_eq!(ready.shown.title, "Trip planner");
    assert_eq!(
        ready.shown.url.as_deref(),
        Some("https://trip-saurav.nessa.page/")
    );
    assert_eq!(publishing.cloud.created(), 0);
    let person = answered_by("person", "credential-person");
    let done = agents
        .publish(&turn(), "chat/turn", &ready, &person, going())
        .await
        .unwrap();
    assert_eq!(done.version, 1);

    let update = AgentPublish {
        access: None,
        name: None,
        note: Some("Better map".into()),
        ..wants(APP)
    };
    let again = agents.prepare(&turn(), update, 2).await.unwrap();
    assert_eq!(again.shown.page_id.as_ref(), Some(&done.page));
    assert_eq!(again.shown.access, ConversationPublishAccess::Public);
    assert_eq!(again.shown.note.as_deref(), Some("Better map"));
    assert!(!again.shown.taken_down);
    assert_eq!(
        agents.prepare(&turn(), wants(APP), 2).await,
        Err("access_is_the_persons".into())
    );
    publishing.cloud.touch(&done.page);
    let later = ConversationCaller {
        action_id: "agent-call-2".into(),
        ..turn()
    };
    assert_eq!(
        agents
            .publish(&later, "chat/turn", &again, &person, going())
            .await,
        Err("page_changed".into())
    );
    let page = publishing
        .told("pages.get", json!({"pageId": done.page}))
        .await["page"]
        .clone();
    publishing
        .told("pages.unpublish", on(&page, "request-down"))
        .await;
    let back = AgentPublish {
        access: None,
        name: None,
        ..wants(APP)
    };
    let back = agents.prepare(&turn(), back, 2).await.unwrap();
    assert!(back.shown.taken_down);
}

#[tokio::test]
async fn spec_pagepub_007_an_answer_that_could_not_be_checked_is_recorded() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents_asking(Arc::new(NoAnswer));
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    let person = answered_by("person", "credential-person");
    assert_eq!(
        agents
            .publish(&turn(), "chat/turn", &ready, &person, going())
            .await,
        Err("unavailable".into())
    );
    let kept = publishing.audit.0.lock().unwrap();
    let [only] = kept.as_slice() else {
        panic!("{kept:?}");
    };
    assert_eq!(
        only.outcome,
        Outcome::Answered {
            how: CardAnswer::Unchecked,
            answer: Some("answer".into()),
        }
    );
    assert_eq!(publishing.cloud.created(), 0);
}

#[tokio::test]
async fn spec_pagepub_007_the_the_question_and_who_answered_it_are_recorded() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    let asking = turn();
    agents.asked(&asking, "chat/turn", &ready).await.unwrap();
    let person = answered_by("person", "credential-person");
    for why in [
        NotPublished::Declined(person.clone()),
        NotPublished::Nobody,
        NotPublished::TurnEnded(None),
        NotPublished::TurnEnded(Some(person.clone())),
        NotPublished::NotShown,
    ] {
        agents
            .not_published(&asking, "chat/turn", &ready, &why)
            .await;
    }
    let someone = answered_by("someone", "credential-person");
    for by in [&someone, &person] {
        let _ = agents
            .publish(&asking, "chat/turn", &ready, by, going())
            .await;
    }
    let kept = publishing.audit.0.lock().unwrap();
    let told: Vec<_> = kept
        .iter()
        .map(|record| (record.caller.principal.as_str(), record.outcome.clone()))
        .collect();
    let answer = |how, answer: Option<&str>| Outcome::Answered {
        how,
        answer: answer.map(str::to_owned),
    };
    let [told @ .., (_, Outcome::Done(_))] = told.as_slice() else {
        panic!("{told:?}");
    };
    assert_eq!(
        told,
        [
            ("person", Outcome::Asked),
            ("person", answer(CardAnswer::Declined, Some("answer"))),
            ("person", answer(CardAnswer::Nobody, None)),
            ("person", answer(CardAnswer::TurnEnded, None)),
            ("person", answer(CardAnswer::TurnEnded, Some("answer"))),
            ("person", answer(CardAnswer::NotShown, None)),
            ("someone", answer(CardAnswer::MayNot, Some("answer"))),
            ("person", answer(CardAnswer::Allowed, Some("answer"))),
            ("person", Outcome::Requested),
        ]
    );
    assert!(kept
        .iter()
        .all(|record| record.operation == "agent-call" && record.account == "user_1"));
}

#[tokio::test]
async fn spec_pagepub_014_another_account_signed_in_meanwhile_publishes_nothing() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    if let Ok(session) = &mut *publishing.signed.0.lock().unwrap() {
        session.account.id = "user_2".into();
    }
    let person = answered_by("person", "credential-person");
    assert_eq!(
        agents
            .publish(&turn(), "chat/turn", &ready, &person, going())
            .await,
        Err("page_changed".into())
    );
    assert_eq!(publishing.cloud.created(), 0);
    let kept = publishing.audit.0.lock().unwrap();
    let last = kept.last().unwrap();
    assert_eq!(last.account, "user_1");
    assert_eq!(
        last.outcome,
        Outcome::Failed {
            cause: "page_changed"
        }
    );
}

#[tokio::test]
async fn spec_pagepub_015_only_someone_who_may_publish_can_allow_it() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    let refused = Err("page_role_too_low".to_owned());
    let asking = turn();
    let person = answered_by("person", "credential-person");
    let someone = answered_by("someone", "credential-person");
    let elsewhere = ConversationCaller {
        organization_id: OrganizationId::new("another").unwrap(),
        ..turn()
    };
    for (asking, by) in [(&asking, &someone), (&elsewhere, &person)] {
        assert_eq!(
            agents
                .publish(asking, "chat/turn", &ready, by, going())
                .await,
            refused
        );
    }
    let without_publish = owner_without_publishing();
    for (role, grants) in [
        (
            MembershipRole::Member,
            &nessa_types::permissions::MANAGE[..],
        ),
        (MembershipRole::Admin, &without_publish[..]),
    ] {
        let grants = grants.to_vec();
        let agents = publishing.for_agents_asking(Arc::new(Standing { role, grants }));
        assert_eq!(
            agents
                .publish(&asking, "chat/turn", &ready, &person, going())
                .await,
            refused
        );
    }
    assert_eq!(publishing.cloud.created(), 0);
}

#[tokio::test]
async fn spec_pagepub_015_a_first_publish_needs_an_access_and_a_username() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let without = AgentPublish {
        access: None,
        ..wants(APP)
    };
    assert_eq!(
        agents.prepare(&turn(), without, 1).await,
        Err("access_needed".into())
    );
    let named_private = AgentPublish {
        access: Some(PageAccessAsk::Private),
        ..wants(APP)
    };
    assert_eq!(
        agents.prepare(&turn(), named_private, 1).await,
        Err("invalid_request".into())
    );
    if let Ok(session) = publishing.signed.0.lock().unwrap().as_mut() {
        session.account.username = None;
        session.account.needs_username = true;
    }
    assert_eq!(
        agents.prepare(&turn(), wants(APP), 1).await,
        Err("username_needed".into())
    );
}

#[tokio::test]
async fn spec_pagepub_014_an_agent_whose_turn_ended_after_the_answer_publishes_nothing() {
    let publishing = Publishing::new().await;
    let agents = publishing.for_agents();
    let ready = agents.prepare(&turn(), wants(APP), 1).await.unwrap();
    let person = answered_by("person", "credential-person");
    let stopped = tokio::sync::watch::channel(true).1;
    assert_eq!(
        agents
            .publish(&turn(), "chat/turn", &ready, &person, stopped)
            .await,
        Err("lease_ended".into())
    );
    assert_eq!(publishing.cloud.created(), 0);
}

#[tokio::test]
async fn another_admin_cannot_open_options_and_owner_can_delete_after_artifact_removed() {
    let publishing = Publishing::new().await;
    let page = publishing.published().await;
    let colleague = signed_in("colleague");

    let open_copies = json!({
        "requestId": "request-open-copies",
        "pageId": page["summary"]["pageId"],
        "ifRevision": page["summary"]["revision"],
        "options": { "copies": true, "searchable": false },
    });
    let refused = publishing
        .front
        .answers(&colleague, "pages.setOptions", open_copies)
        .await;
    assert_eq!(refused["error"]["code"], "page_role_too_low");

    let open_search = json!({
        "requestId": "request-open-search",
        "pageId": page["summary"]["pageId"],
        "ifRevision": page["summary"]["revision"],
        "options": { "copies": false, "searchable": true },
    });
    let refused = publishing
        .front
        .answers(&colleague, "pages.setOptions", open_search)
        .await;
    assert_eq!(refused["error"]["code"], "page_role_too_low");

    let close_options = json!({
        "requestId": "request-close-options",
        "pageId": page["summary"]["pageId"],
        "ifRevision": page["summary"]["revision"],
        "options": { "copies": false, "searchable": false },
    });
    let closed = publishing
        .front
        .answers(&colleague, "pages.setOptions", close_options)
        .await;
    assert!(closed["ok"].as_bool().unwrap(), "{closed}");
    let page = closed["payload"]["page"].clone();

    let down = publishing
        .front
        .answers(&colleague, "pages.unpublish", on(&page, "request-down"))
        .await;
    assert!(down["ok"].as_bool().unwrap(), "{down}");
    let page = down["payload"]["page"].clone();

    publishing
        .held
        .is_gone
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let deleted = publishing
        .told("pages.delete", on(&page, "request-delete"))
        .await;
    assert_eq!(deleted["pageId"], page["summary"]["pageId"]);

    let audit = publishing.audit.0.lock().unwrap();
    for operation in ["request-open-copies", "request-open-search"] {
        let records: Vec<_> = audit
            .iter()
            .filter(|record| record.operation == operation)
            .collect();
        assert_eq!(records.len(), 2, "{operation}: {records:?}");
        assert_eq!(records[0].caller.principal, "colleague");
        assert!(matches!(
            records[0].outcome,
            nessa_publish::application::Outcome::Requested
        ));
        assert!(matches!(
            records[1].outcome,
            nessa_publish::application::Outcome::Failed {
                cause: "page_role_too_low"
            }
        ));
    }
}
