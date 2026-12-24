use super::*;
use crate::providers::slots::{
    CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget, SlotError, SlotFuture, SlotLink,
    SlotName, SlotPage, SlotWriter,
};
use nessa_issues::domain::IssueId;
use std::sync::Mutex;

#[derive(Debug, PartialEq)]
enum Written {
    Comment {
        handle: String,
        by: String,
        body: String,
    },
    React {
        handle: String,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    },
}

struct FakeSlots {
    link: Mutex<Result<Option<SlotLink>, SlotError>>,
    native: Mutex<Value>,
    offers: Mutex<bool>,
    html: Mutex<String>,
    uri: Mutex<String>,
    written: Mutex<Vec<Written>>,
    revoked_at: Mutex<Option<&'static str>>,
    held_offers: Mutex<Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>)>>,
}

impl FakeSlots {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            link: Mutex::new(Ok(Some(link()))),
            native: Mutex::new(json!({"milestone": "alpha"})),
            offers: Mutex::new(true),
            html: Mutex::new("<p>extras</p>".to_owned()),
            uri: Mutex::new("ui://github/issue-details".to_owned()),
            written: Mutex::default(),
            revoked_at: Mutex::default(),
            held_offers: Mutex::default(),
        })
    }
}

fn link() -> SlotLink {
    SlotLink {
        registration: "github".to_owned(),
        grant: "github:1".to_owned(),
        scope: "repository-1".to_owned(),
        handle: "I_1".to_owned(),
        version: "v7".to_owned(),
    }
}

fn content() -> Value {
    json!({
        "kind": "issue", "title": "T", "body": "",
        "workflow": {"state": "todo", "native": "open", "labels": []},
        "assignees": [], "comments": [], "reviewHandles": [], "url": null,
        "reactions": []
    })
}

impl FakeSlots {
    fn revoked_at(&self, stage: &str) -> bool {
        *self.revoked_at.lock().unwrap() == Some(stage)
    }
}

impl ProviderSlots for FakeSlots {
    fn link<'a>(
        &'a self,
        _owner: &'a Owner,
        _project: &'a ProjectId,
        _issue: &'a IssueId,
        _source_version: u64,
    ) -> SlotFuture<'a, Result<Option<SlotLink>, SlotError>> {
        let answer = self.link.lock().unwrap().clone();
        Box::pin(async move { answer })
    }
    fn offers<'a>(
        &'a self,
        _link: &'a SlotLink,
        _slot: SlotName,
    ) -> SlotFuture<'a, Result<bool, SlotError>> {
        let offers = *self.offers.lock().unwrap();
        let revoked = self.revoked_at("offers");
        let held = self.held_offers.lock().unwrap().take();
        Box::pin(async move {
            if let Some((entered, release)) = held {
                entered.notify_one();
                release.notified().await;
            }
            if revoked {
                Err(SlotError::Revoked)
            } else {
                Ok(offers)
            }
        })
    }
    fn page<'a>(
        &'a self,
        _link: &'a SlotLink,
        _slot: SlotName,
    ) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>> {
        let html = self.html.lock().unwrap().clone();
        let uri = self.uri.lock().unwrap().clone();
        let native = self.native.lock().unwrap().clone();
        Box::pin(async move {
            Ok(Some(SlotPage {
                uri,
                html,
                prefers_border: Some(false),
                content: content(),
                native,
            }))
        })
    }
    fn comment<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter<'a>,
        body: String,
    ) -> SlotFuture<'a, Result<CommentOutcome, SlotError>> {
        if self.revoked_at("comment") {
            return Box::pin(async { Err(SlotError::Revoked) });
        }
        self.written.lock().unwrap().push(Written::Comment {
            handle: link.handle.clone(),
            by: writer.principal.as_str().to_owned(),
            body,
        });
        Box::pin(async move {
            Ok(CommentOutcome::Applied {
                comment: "C_9".to_owned(),
            })
        })
    }
    fn react<'a>(
        &'a self,
        link: &'a SlotLink,
        _writer: &'a SlotWriter<'a>,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    ) -> SlotFuture<'a, Result<ReactOutcome, SlotError>> {
        if self.revoked_at("react") {
            return Box::pin(async { Err(SlotError::Revoked) });
        }
        self.written.lock().unwrap().push(Written::React {
            handle: link.handle.clone(),
            target,
            reaction,
            on,
        });
        Box::pin(async move { Ok(ReactOutcome::Pending) })
    }
}

async fn window_fixture() -> IssueFixture {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let service = issues_at(&path);
    let (state, authority) = fixture(MembershipRole::Member);
    grants(&authority, &nessa_types::permissions::person_and(&[]));
    let state = state.with_issues(service.clone());
    let session = authenticate(&state).await;
    IssueFixture {
        state,
        session,
        service,
        path,
        _directory: directory,
    }
}

async fn with_slots() -> (IssueFixture, Arc<FakeSlots>) {
    let mut fixture = window_fixture().await;
    let slots = FakeSlots::new();
    let folder = fixture._directory.path().join("private");
    let apps = nessa_installed_apps::application::InstalledApps::new(
        Box::new(
            nessa_gateway_work::installed_apps::SqliteAppStore::open(&folder.join("apps.sqlite3"))
                .unwrap(),
        ),
        Arc::new(NoAudit),
        Arc::new(nessa_gateway_work::installed_apps::CedarAppVersionPolicy::new().unwrap()),
        nessa_gateway_work::installed_apps::listing_fits,
        nessa_gateway_work::installed_apps::catalogue_fits,
    );
    let state = fixture.state.clone().with_apps(Arc::new(apps));
    fixture.state = super::super::installed_apps_tests::with_apps_area(state)
        .with_provider_slots(slots.clone());
    (fixture, slots)
}

struct NoAudit;
impl nessa_installed_apps::application::AppsAudit for NoAudit {
    fn record(
        &self,
        _record: &nessa_installed_apps::application::AppsRecord,
    ) -> Result<(), nessa_installed_apps::application::AuditUnavailable> {
        Ok(())
    }
}

async fn ask(client: &mut Client, method: &str, params: Value) -> Value {
    client.send("ask", method, params);
    client.reply("ask").await.0
}

#[tokio::test]
async fn without_a_provider_an_issue_has_no_slot_page_but_names_its_versions() {
    let fixture = IssueFixture::new().await;
    let issue = fixture.open("plain").await;
    let mut client = fixture.connect();
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(
        reply["payload"],
        json!({"issueRevision": issue.version, "sourceRevision": 0})
    );
    client.close().await;
}

#[tokio::test]
async fn a_provider_issue_answers_its_page_and_the_one_input_it_may_see() {
    let (fixture, _slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    let page = &reply["payload"]["page"];
    assert_eq!(page["uri"], "ui://github/issue-details");
    assert_eq!(page["html"], "<p>extras</p>");
    let input: Value = serde_json::from_str(page["inputJson"].as_str().unwrap()).unwrap();
    assert_eq!(input["slot"], "issue.details");
    assert_eq!(input["handle"], "I_1");
    assert_eq!(input["version"], "v7");
    assert_eq!(input["native"], json!({"milestone": "alpha"}));
    assert_eq!(reply["payload"]["issueRevision"], issue.version);
    assert_eq!(
        reply["payload"]["pageId"].as_str().map(str::len),
        Some(36),
        "{reply}"
    );
    client.close().await;
}

#[tokio::test]
async fn a_page_the_provider_does_not_list_or_cannot_make_shows_the_plain_issue() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    *slots.offers.lock().unwrap() = false;
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    *slots.offers.lock().unwrap() = true;
    *slots.native.lock().unwrap() = json!(["not", "an", "object"]);
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    *slots.native.lock().unwrap() = json!({"milestone": "alpha"});
    *slots.link.lock().unwrap() = Ok(None);
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    *slots.link.lock().unwrap() = Ok(Some(link()));
    for uri in ["ui://", "https://example.com/page"] {
        *slots.uri.lock().unwrap() = uri.to_owned();
        let reply = ask(
            &mut client,
            "issues.openSlot",
            json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
        )
        .await;
        assert!(reply["payload"].get("pageId").is_none(), "{uri}: {reply}");
    }
    *slots.uri.lock().unwrap() = "ui://github/issue-details".to_owned();
    for _ in 0..16 {
        open_page(&mut client, issue.id.as_str()).await;
    }
    client.close().await;
}

#[tokio::test]
async fn a_page_past_one_frame_comes_back_as_a_transfer() {
    let (fixture, slots) = with_slots().await;
    *slots.html.lock().unwrap() = format!("<p>{}</p>", "x".repeat(200 * 1024));
    let issue = fixture.open("large").await;
    let mut client = fixture.connect();
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    let transfer = &reply["payload"]["transfer"];
    assert!(transfer["size"].as_u64().unwrap() > 200 * 1024, "{reply}");
    let size = transfer["size"].as_u64().unwrap();
    let mut bytes = Vec::new();
    while (bytes.len() as u64) < size {
        let read = ask(
            &mut client,
            "plugins.readTransfer",
            json!({"transferId": transfer["transferId"], "offset": bytes.len(), "maxBytes": 32768}),
        )
        .await;
        assert_eq!(read["ok"], true, "{read}");
        use base64::Engine as _;
        bytes.extend(
            base64::engine::general_purpose::STANDARD
                .decode(read["payload"]["data"].as_str().unwrap())
                .unwrap(),
        );
    }
    let page: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(page["uri"], "ui://github/issue-details");
    let again = ask(
        &mut client,
        "plugins.readTransfer",
        json!({"transferId": transfer["transferId"], "offset": 0, "maxBytes": 1}),
    )
    .await;
    assert_eq!(
        again["error"]["code"], "plugin_transfer_not_found",
        "{again}"
    );
    client.close().await;
}

async fn open_page(client: &mut Client, issue: &str) -> String {
    let reply = ask(
        client,
        "issues.openSlot",
        json!({"issueId": issue, "slot": "issue.details"}),
    )
    .await;
    reply["payload"]["pageId"]
        .as_str()
        .expect("a page instance")
        .to_owned()
}

async fn comment(client: &mut Client, page: &str) -> Value {
    ask(
        client,
        "issues.callSlot",
        json!({"page": page, "call": {"tool": "provider_comment", "body": "hi"}}),
    )
    .await
}

#[tokio::test]
async fn a_page_comments_and_reacts_only_on_its_own_issue_as_the_person() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    let page = open_page(&mut client, issue.id.as_str()).await;
    let comment = comment(&mut client, &page).await;
    assert_eq!(
        comment["payload"],
        json!({"outcome": "applied", "comment": "C_9"}),
        "{comment}"
    );
    let react = ask(
        &mut client,
        "issues.callSlot",
        json!({"page": page,
               "call": {"tool": "provider_react", "target": {"kind": "comment", "comment": "C_9"},
                        "reaction": "+1", "on": true}}),
    )
    .await;
    assert_eq!(react["payload"], json!({"outcome": "pending"}), "{react}");
    let principal = fixture.session.context().principal_id().as_str().to_owned();
    assert_eq!(
        *slots.written.lock().unwrap(),
        vec![
            Written::Comment {
                handle: "I_1".to_owned(),
                by: principal,
                body: "hi".to_owned()
            },
            Written::React {
                handle: "I_1".to_owned(),
                target: ReactionTarget::Comment("C_9".to_owned()),
                reaction: "+1".to_owned(),
                on: true,
            },
        ]
    );
    client.close().await;
}

#[tokio::test]
async fn a_call_out_of_shape_writes_nothing() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    let page = open_page(&mut client, issue.id.as_str()).await;
    for call in [
        json!({"tool": "provider_comment", "body": "hi", "on": true}),
        json!({"tool": "provider_react", "reaction": "+1", "on": true}),
        json!({"tool": "provider_react", "target": {"kind": "issue", "comment": "C"}, "reaction": "+1", "on": true}),
    ] {
        let reply = ask(
            &mut client,
            "issues.callSlot",
            json!({"page": page, "call": call}),
        )
        .await;
        assert_eq!(reply["error"]["code"], "invalid_request", "{reply}");
    }
    let named = ask(
        &mut client,
        "issues.callSlot",
        json!({"page": page, "issue": issue.id.as_str(), "call": {"tool": "provider_comment", "body": "hi"}}),
    )
    .await;
    assert_eq!(named["error"]["code"], "invalid_request", "{named}");
    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn only_a_page_instance_still_open_on_this_connection_is_admitted() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();
    let never = comment(&mut client, "00000000-0000-4000-8000-000000000000").await;
    assert_eq!(never["error"]["code"], "issue_slot_closed", "{never}");

    let closed = open_page(&mut client, id).await;
    let done = ask(&mut client, "issues.closeSlot", json!({"page": closed})).await;
    assert_eq!(done["payload"], json!({}), "{done}");
    let reply = comment(&mut client, &closed).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");

    let elsewhere = open_page(&mut client, id).await;
    let mut other = fixture.connect();
    let reply = comment(&mut other, &elsewhere).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    other.close().await;

    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn a_connection_full_of_pages_refuses_another_and_keeps_the_ones_it_holds() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();
    let first = open_page(&mut client, id).await;
    for _ in 1..crate::providers::slot_pages::MAX_CONNECTION_PAGES {
        open_page(&mut client, id).await;
    }
    let full = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": id, "slot": "issue.details"}),
    )
    .await;
    assert_eq!(full["error"]["code"], "issue_slot_limit_reached", "{full}");
    let reply = comment(&mut client, &first).await;
    assert_eq!(reply["payload"]["outcome"], "applied", "{reply}");
    ask(&mut client, "issues.closeSlot", json!({"page": first})).await;
    let room = open_page(&mut client, id).await;
    assert_eq!(room.len(), 36);
    assert_eq!(slots.written.lock().unwrap().len(), 1);
    client.close().await;
}

#[tokio::test]
async fn a_call_the_board_refuses_ends_its_page_and_a_close_needs_no_board() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();
    let page = open_page(&mut client, id).await;
    let refused = ask(
        &mut client,
        "issues.callSlot",
        json!({"owner": {"kind": "person", "id": "someone-else"}, "page": page,
               "call": {"tool": "provider_comment", "body": "hi"}}),
    )
    .await;
    assert_eq!(refused["error"]["code"], "not_allowed", "{refused}");
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");

    let page = open_page(&mut client, id).await;
    let closed = ask(
        &mut client,
        "issues.closeSlot",
        json!({"owner": {"kind": "person", "id": "someone-else"}, "page": page}),
    )
    .await;
    assert_eq!(closed["payload"], json!({}), "{closed}");
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn an_ended_grant_ends_the_page_for_good_and_an_unlisted_page_takes_no_call() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();

    let page = open_page(&mut client, id).await;
    *slots.offers.lock().unwrap() = false;
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    *slots.offers.lock().unwrap() = true;
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");

    *slots.link.lock().unwrap() = Err(SlotError::Revoked);
    let plain = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": id, "slot": "issue.details"}),
    )
    .await;
    assert!(plain["payload"].get("pageId").is_none(), "{plain}");
    *slots.link.lock().unwrap() = Ok(Some(link()));

    let page = open_page(&mut client, id).await;

    *slots.link.lock().unwrap() = Err(SlotError::Revoked);
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_not_found", "{reply}");
    *slots.link.lock().unwrap() = Ok(Some(link()));
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");

    let page = open_page(&mut client, id).await;
    let mut regranted = link();
    regranted.grant = "github:2".to_owned();
    *slots.link.lock().unwrap() = Ok(Some(regranted));
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn a_revocation_seen_at_any_provider_step_ends_the_page_for_good() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();
    let react = json!({"tool": "provider_react", "target": {"kind": "issue"}, "reaction": "+1", "on": true});
    let comment_call = json!({"tool": "provider_comment", "body": "hi"});

    for (stage, call) in [
        ("offers", &comment_call),
        ("comment", &comment_call),
        ("react", &react),
    ] {
        let page = open_page(&mut client, id).await;
        *slots.revoked_at.lock().unwrap() = Some(stage);
        let reply = ask(
            &mut client,
            "issues.callSlot",
            json!({"page": page, "call": call}),
        )
        .await;
        assert_eq!(
            reply["error"]["code"], "issue_not_found",
            "{stage}: {reply}"
        );
        *slots.revoked_at.lock().unwrap() = None;
        let reply = ask(
            &mut client,
            "issues.callSlot",
            json!({"page": page, "call": call}),
        )
        .await;
        assert_eq!(
            reply["error"]["code"], "issue_slot_closed",
            "{stage}: {reply}"
        );
    }
    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn a_call_outside_the_published_bounds_or_on_a_moved_item_writes_nothing() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let id = issue.id.as_str();
    let mut client = fixture.connect();
    let page = open_page(&mut client, id).await;
    for call in [
        json!({"tool": "provider_comment", "body": ""}),
        json!({"tool": "provider_comment", "body": "é".repeat(8193)}),
        json!({"tool": "provider_react", "target": {"kind": "comment", "comment": ""}, "reaction": "+1", "on": true}),
    ] {
        let reply = ask(
            &mut client,
            "issues.callSlot",
            json!({"page": page, "call": call}),
        )
        .await;
        assert_eq!(reply["error"]["code"], "invalid_request", "{call}: {reply}");
    }
    let mut moved = link();
    moved.version = "v8".to_owned();
    *slots.link.lock().unwrap() = Ok(Some(moved));
    let reply = comment(&mut client, &page).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    assert!(slots.written.lock().unwrap().is_empty());
    client.close().await;
}

#[tokio::test]
async fn a_page_or_input_past_the_published_bounds_opens_no_instance() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    *slots.native.lock().unwrap() = json!({"blob": "x".repeat(1_048_577)});
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["payload"].get("pageId").is_none(), "{reply}");
    *slots.native.lock().unwrap() = json!({"milestone": "alpha"});
    *slots.html.lock().unwrap() = "x".repeat(1_048_577);
    let reply = ask(
        &mut client,
        "issues.openSlot",
        json!({"issueId": issue.id.as_str(), "slot": "issue.details"}),
    )
    .await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["payload"].get("pageId").is_none(), "{reply}");
    *slots.html.lock().unwrap() = "<p>extras</p>".to_owned();
    for _ in 0..16 {
        open_page(&mut client, issue.id.as_str()).await;
    }
    client.close().await;
}

#[tokio::test]
async fn a_source_switched_while_the_provider_answers_ends_the_page_before_any_write() {
    let (mut fixture, slots) = with_slots().await;
    let (service, _) = super::issues::issues_with_source(
        &fixture._directory.path().join("private/sourced.sqlite3"),
        CedarIssuePolicyEvaluator::new().unwrap(),
    );
    fixture.state = fixture.state.clone().with_issues(service.clone());
    fixture.service = service;
    let issue = fixture.open("mirrored").await;
    let mut page_client = fixture.connect();
    let page = open_page(&mut page_client, issue.id.as_str()).await;
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    *slots.held_offers.lock().unwrap() = Some((entered.clone(), release.clone()));
    page_client.send(
        "call",
        "issues.callSlot",
        json!({"page": page, "call": {"tool": "provider_comment", "body": "hi"}}),
    );
    entered.notified().await;
    let mut writer = fixture.connect();
    let switched = ask(
        &mut writer,
        "issues.setSource",
        json!({"projectId": "default", "source": {"kind": "nessa"}, "ifSourceRevision": 0}),
    )
    .await;
    assert_eq!(
        switched["payload"]["sync"]["sourceRevision"], 1,
        "{switched}"
    );
    release.notify_one();
    let reply = page_client.reply("call").await.0;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    assert!(slots.written.lock().unwrap().is_empty());
    let again = comment(&mut page_client, &page).await;
    assert_eq!(again["error"]["code"], "issue_slot_closed", "{again}");
    writer.close().await;
    page_client.close().await;
}

#[tokio::test]
async fn a_call_waiting_on_the_provider_when_its_connection_closes_writes_nothing() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    let page = open_page(&mut client, issue.id.as_str()).await;
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    *slots.held_offers.lock().unwrap() = Some((entered.clone(), release.clone()));
    client.send(
        "call",
        "issues.callSlot",
        json!({"page": page, "call": {"tool": "provider_comment", "body": "hi"}}),
    );
    entered.notified().await;
    let closing = tokio::spawn(client.close());
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    release.notify_one();
    closing.await.unwrap();
    assert!(slots.written.lock().unwrap().is_empty());
}
