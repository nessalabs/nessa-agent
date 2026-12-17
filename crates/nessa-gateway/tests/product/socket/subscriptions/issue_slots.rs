//! `issue.slot`, `issue.slotCall` and `issue.slotClose` over a real socket
//! and a real issue store, with the provider behind a fake `ProviderSlots`
//! (crates/nessa-gateway/src/product/issue_slots.rs).
use super::*;
use crate::providers::slots::{
    CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget, SlotError, SlotFuture, SlotLink,
    SlotName, SlotPage, SlotWriter,
};
use nessa_issues::domain::IssueId;
use std::sync::Mutex;

#[derive(Debug, PartialEq)]
enum Written {
    Comment { handle: String, by: String, body: String },
    React { handle: String, target: ReactionTarget, reaction: String, on: bool },
}

struct FakeSlots {
    link: Mutex<Result<Option<SlotLink>, SlotError>>,
    offers: Mutex<bool>,
    html: Mutex<String>,
    written: Mutex<Vec<Written>>,
}

impl FakeSlots {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            link: Mutex::new(Ok(Some(link()))),
            offers: Mutex::new(true),
            html: Mutex::new("<p>extras</p>".to_owned()),
            written: Mutex::default(),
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
        content: json!({
            "kind": "issue", "title": "T", "body": "", 
            "workflow": {"state": "todo", "native": "open", "labels": []},
            "assignees": [], "comments": [], "reviewHandles": [], "url": null,
            "reactions": []
        }),
        native: json!({"milestone": "alpha"}),
    }
}

impl ProviderSlots for FakeSlots {
    fn link<'a>(
        &'a self,
        _owner: &'a Owner,
        _project: &'a ProjectId,
        _issue: &'a IssueId,
    ) -> SlotFuture<'a, Result<Option<SlotLink>, SlotError>> {
        let answer = self.link.lock().unwrap().clone();
        Box::pin(async move { answer })
    }
    fn offers<'a>(&'a self, _link: &'a SlotLink, _slot: SlotName) -> SlotFuture<'a, Result<bool, SlotError>> {
        let offers = *self.offers.lock().unwrap();
        Box::pin(async move { Ok(offers) })
    }
    fn page<'a>(&'a self, _link: &'a SlotLink, _slot: SlotName) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>> {
        let html = self.html.lock().unwrap().clone();
        Box::pin(async move {
            Ok(Some(SlotPage {
                uri: "ui://github/issue-details".to_owned(),
                html,
                prefers_border: Some(false),
            }))
        })
    }
    fn comment<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter,
        body: String,
    ) -> SlotFuture<'a, Result<CommentOutcome, SlotError>> {
        self.written.lock().unwrap().push(Written::Comment {
            handle: link.handle.clone(),
            by: writer.principal.as_str().to_owned(),
            body,
        });
        Box::pin(async move { Ok(CommentOutcome::Applied { comment: "C_9".to_owned() }) })
    }
    fn react<'a>(
        &'a self,
        link: &'a SlotLink,
        _writer: &'a SlotWriter,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    ) -> SlotFuture<'a, Result<ReactOutcome, SlotError>> {
        self.written.lock().unwrap().push(Written::React {
            handle: link.handle.clone(),
            target,
            reaction,
            on,
        });
        Box::pin(async move { Ok(ReactOutcome::Pending) })
    }
}

async fn with_slots() -> (IssueFixture, Arc<FakeSlots>) {
    let mut fixture = IssueFixture::new().await;
    let slots = FakeSlots::new();
    let folder = fixture._directory.path().join("private");
    let apps = crate::installed_apps::application::InstalledApps::new(
        Box::new(crate::installed_apps::infrastructure::SqliteAppStore::open(&folder.join("apps.sqlite3")).unwrap()),
        Arc::new(NoAudit),
    );
    fixture.state = fixture
        .state
        .clone()
        .with_apps(Arc::new(apps))
        .with_provider_slots(slots.clone());
    (fixture, slots)
}

struct NoAudit;
impl crate::installed_apps::application::AppsAudit for NoAudit {
    fn record(
        &self,
        _record: &crate::installed_apps::application::AppsRecord,
    ) -> Result<(), crate::installed_apps::application::AuditUnavailable> {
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
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["payload"], json!({"issueVersion": issue.version, "sourceVersion": 0}));
    client.close().await;
}

#[tokio::test]
async fn a_provider_issue_answers_its_page_and_the_one_input_it_may_see() {
    let (fixture, _slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert_eq!(reply["ok"], true, "{reply}");
    let page = &reply["payload"]["page"];
    assert_eq!(page["uri"], "ui://github/issue-details");
    assert_eq!(page["html"], "<p>extras</p>");
    let input: Value = serde_json::from_str(page["inputJson"].as_str().unwrap()).unwrap();
    assert_eq!(input["slot"], "issue.details");
    assert_eq!(input["handle"], "I_1");
    assert_eq!(input["version"], "v7");
    assert_eq!(input["native"], json!({"milestone": "alpha"}));
    assert_eq!(reply["payload"]["issueVersion"], issue.version);
    assert_eq!(reply["payload"]["pageId"].as_str().map(str::len), Some(36), "{reply}");
    client.close().await;
}

#[tokio::test]
async fn a_page_the_provider_does_not_list_or_cannot_make_shows_the_plain_issue() {
    let (fixture, slots) = with_slots().await;
    let issue = fixture.open("mirrored").await;
    let mut client = fixture.connect();
    *slots.offers.lock().unwrap() = false;
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    *slots.offers.lock().unwrap() = true;
    let mut bad = link();
    bad.native = json!(["not", "an", "object"]);
    *slots.link.lock().unwrap() = Ok(Some(bad));
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    *slots.link.lock().unwrap() = Ok(None);
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    client.close().await;
}

#[tokio::test]
async fn a_page_past_one_frame_comes_back_as_a_transfer() {
    let (fixture, slots) = with_slots().await;
    *slots.html.lock().unwrap() = format!("<p>{}</p>", "x".repeat(200 * 1024));
    let issue = fixture.open("large").await;
    let mut client = fixture.connect();
    let reply = ask(&mut client, "issue.slot", json!({"issue": issue.id.as_str(), "slot": "issue.details"})).await;
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["payload"].get("page").is_none(), "{reply}");
    let transfer = &reply["payload"]["transfer"];
    assert!(transfer["size"].as_u64().unwrap() > 200 * 1024, "{reply}");
    let size = transfer["size"].as_u64().unwrap();
    let mut bytes = Vec::new();
    while (bytes.len() as u64) < size {
        let read = ask(
            &mut client,
            "issue.slotRead",
            json!({"transferId": transfer["transferId"], "offset": bytes.len(), "maxBytes": 32768}),
        )
        .await;
        assert_eq!(read["ok"], true, "{read}");
        use base64::Engine as _;
        bytes.extend(base64::engine::general_purpose::STANDARD.decode(read["payload"]["data"].as_str().unwrap()).unwrap());
    }
    let page: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(page["uri"], "ui://github/issue-details");
    let again = ask(
        &mut client,
        "issue.slotRead",
        json!({"transferId": transfer["transferId"], "offset": 0, "maxBytes": 1}),
    )
    .await;
    assert_eq!(again["error"]["code"], "issue_slot_closed", "{again}");
    client.close().await;
}

async fn open_page(client: &mut Client, issue: &str) -> String {
    let reply = ask(client, "issue.slot", json!({"issue": issue, "slot": "issue.details"})).await;
    reply["payload"]["pageId"].as_str().expect("a page instance").to_owned()
}

async fn comment(client: &mut Client, page: &str) -> Value {
    ask(
        client,
        "issue.slotCall",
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
    assert_eq!(comment["payload"], json!({"outcome": "applied", "comment": "C_9"}), "{comment}");
    let react = ask(
        &mut client,
        "issue.slotCall",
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
            Written::Comment { handle: "I_1".to_owned(), by: principal, body: "hi".to_owned() },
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
        let reply = ask(&mut client, "issue.slotCall", json!({"page": page, "call": call})).await;
        assert_eq!(reply["error"]["code"], "invalid_request", "{reply}");
    }
    let named = ask(
        &mut client,
        "issue.slotCall",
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
    let done = ask(&mut client, "issue.slotClose", json!({"page": closed})).await;
    assert_eq!(done["payload"], json!({}), "{done}");
    let reply = comment(&mut client, &closed).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");

    let elsewhere = open_page(&mut client, id).await;
    let mut other = fixture.connect();
    let reply = comment(&mut other, &elsewhere).await;
    assert_eq!(reply["error"]["code"], "issue_slot_closed", "{reply}");
    other.close().await;

    let oldest = open_page(&mut client, id).await;
    for _ in 0..crate::providers::slot_pages::MAX_CONNECTION_PAGES {
        open_page(&mut client, id).await;
    }
    let reply = comment(&mut client, &oldest).await;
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
