use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::permissions::{RuleSubject, TurnStanding};
use nessa_agent_ports::agent_execution::permissions::{
    IdlePermissionRules, PermissionCaller, PermissionRules, RememberRequest,
};
use nessa_auth_ports::{
    application::ports::Clock,
    domain::{OrganizationId, PrincipalId},
};
use nessa_browser_contracts::{
    accept_call, describe_line, fit_screenshot, read_line, read_world_source, refusal_name,
    screenshot_line, AgentAccessMode, BridgeCall, DescribeTab, DocumentToken, PageCapture,
    PublishedSite, ReadFinish, ReadMemory, ReadShape, Refusal, RequestId, ShotFinish, ShotMemory,
    ShotWire, TabId, WireRead, MAX_SCREENSHOT_BYTES, MAX_SCREENSHOT_LONG_EDGE_PX,
};
use nessa_conversation_core::ConversationId;
use serde_json::json;

use super::{
    perform_browser_tool, BrowserAnswer, BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord,
    BrowserCardAnswer, BrowserFailed, BrowserPorts, BrowserReadBridge, BrowserReadReview,
    BrowserTurn, CardAnswerer, ReadReviewShown, ReviewChoice,
};
use crate::application::{ChatAccessNow, ConversationCaller, ConversationFuture, RulePrincipal};
use crate::domain::{ChatAccess, GrantInitiator};
use crate::infrastructure::{CedarBrowserPolicyEvaluator, PermissionMemory};

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        1_700_000_000_000
    }
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(FixedClock)
}

struct Notes {
    rows: Mutex<Vec<BrowserAuditRecord>>,
    fail_outcome: bool,
    fail_review: bool,
}

impl BrowserAudit for Notes {
    fn record(&self, record: BrowserAuditRecord) -> ConversationFuture<'_, ()> {
        let fail = (self.fail_outcome && !matches!(record.outcome, BrowserAuditOutcome::Requested))
            || (self.fail_review
                && matches!(record.outcome, BrowserAuditOutcome::ReviewAsked { .. }));
        if !fail {
            self.rows.lock().expect("notes").push(record);
        }
        Box::pin(async move {
            if fail {
                Err(crate::application::ConversationError::Audit)
            } else {
                Ok(())
            }
        })
    }
}

struct Slot {
    id: TabId,
    title: String,
    site: Option<PublishedSite>,
    raw_site: Option<String>,
    incognito: bool,
    profile: String,
    live: bool,
    document: DocumentToken,
    text: String,
    elements: Vec<nessa_browser_contracts::AccessibilityElement>,
}

struct Host {
    access: AgentAccessMode,
    revision: Mutex<u64>,
    allowed: Mutex<Vec<String>>,
    tabs: Mutex<Vec<Slot>>,
    unsent: usize,
    active: Option<TabId>,
    reads: Mutex<ReadMemory>,
    shots: Mutex<ShotMemory>,
    calls: Mutex<Vec<String>>,
    lose: Mutex<bool>,
    shot: Vec<u8>,
    raw_shot: bool,
    hostile_read: Mutex<Option<String>>,
}

impl Host {
    fn new(access: AgentAccessMode) -> Self {
        Self {
            access,
            revision: Mutex::new(1),
            allowed: Mutex::new(vec![
                "wiki.corp.example".into(),
                "grafana.acme.example".into(),
            ]),
            tabs: Mutex::new(vec![slot(
                1,
                "Docs",
                Some("https://wiki.corp.example/docs"),
                "hello",
            )]),
            unsent: 0,
            active: Some(TabId::from_number(1)),
            reads: Mutex::new(ReadMemory::new()),
            shots: Mutex::new(ShotMemory::new()),
            calls: Mutex::new(Vec::new()),
            lose: Mutex::new(false),
            shot: Vec::new(),
            raw_shot: false,
            hostile_read: Mutex::new(None),
        }
    }
}

fn slot(number: u64, title: &str, site: Option<&str>, text: &str) -> Slot {
    Slot {
        id: TabId::from_number(number),
        title: title.to_owned(),
        site: site.map(|text| PublishedSite::parse(text).expect("site")),
        raw_site: None,
        incognito: false,
        profile: "browser".into(),
        live: true,
        document: DocumentToken::from_number(1),
        text: text.to_owned(),
        elements: vec![nessa_browser_contracts::clipped_element("link", "Next")],
    }
}

fn describe_of(host: &Host, id: &str) -> String {
    let tabs = host.tabs.lock().expect("tabs");
    if tabs.iter().any(|tab| tab.raw_site.is_some()) {
        let encoded: Vec<_> = tabs
            .iter()
            .map(|tab| {
                json!({
                    "id": tab.id.to_string(),
                    "title": tab.title,
                    "site": tab.raw_site.clone().or_else(|| tab.site.as_ref().map(|site| site.as_str().to_owned())),
                    "incognito": tab.incognito,
                    "profile": tab.profile,
                    "live": tab.live,
                })
            })
            .collect();
        return json!({
            "id": id,
            "op": "describe",
            "access": host.access.as_str(),
            "revision": *host.revision.lock().expect("revision"),
            "allowedHosts": host.allowed.lock().expect("allowed").clone(),
            "tabs": encoded,
            "unsent": host.unsent,
            "active": host.active.map(|id| id.to_string()),
        })
        .to_string();
    }
    let described: Vec<_> = tabs
        .iter()
        .map(|tab| DescribeTab {
            id: tab.id,
            title: tab.title.clone(),
            site: tab.site.clone(),
            incognito: tab.incognito,
            profile: tab.profile.clone(),
            live: tab.live,
        })
        .collect();
    describe_line(
        id,
        host.access,
        *host.revision.lock().expect("revision"),
        &host.allowed.lock().expect("allowed").clone(),
        &described,
        host.unsent,
        host.active,
    )
}

#[async_trait]
impl BrowserReadBridge for Host {
    async fn exchange(&self, request: String) -> Result<String, ()> {
        let call = accept_call(&request).map_err(|_| ())?;
        let op = match &call {
            BridgeCall::Describe { .. } => "describe",
            BridgeCall::Read(_) => "read",
            BridgeCall::Screenshot(_) => "screenshot",
            BridgeCall::Policy(_) => "policy",
            BridgeCall::View { .. } => "view",
            BridgeCall::Navigate(_) => "navigate",
            BridgeCall::Act(_) => "act",
        };
        self.calls.lock().expect("calls").push(op.to_owned());
        match call {
            BridgeCall::Describe { id } => Ok(describe_of(self, &id)),
            BridgeCall::Read(ask) => {
                if let Some(line) = self.hostile_read.lock().expect("hostile").clone() {
                    return Ok(line);
                }
                let mut tabs = self.tabs.lock().expect("tabs");
                let Some(slot) = tabs.iter_mut().find(|tab| tab.id == ask.tab) else {
                    return Ok(read_line(
                        &ask.id,
                        &WireRead::Refused {
                            request: ask.request,
                            code: refusal_name(Refusal::UnknownTab).to_owned(),
                        },
                    ));
                };
                if !slot.live {
                    return Ok(read_line(
                        &ask.id,
                        &WireRead::Refused {
                            request: ask.request,
                            code: refusal_name(Refusal::TabNotLive).to_owned(),
                        },
                    ));
                }
                let site = slot.site.clone();
                let document = slot.document;
                let capture = PageCapture {
                    text: slot.text.clone(),
                    elements: slot.elements.clone(),
                    text_omitted: 0,
                    elements_omitted: 0,
                };
                drop(tabs);
                if *self.lose.lock().expect("lose") {
                    *self.lose.lock().expect("lose") = false;
                    let outcome = self.reads.lock().expect("reads").finish(
                        &ask.request,
                        ask.tab,
                        document,
                        ask.shape,
                        ReadFinish::Unconfirmed,
                    );
                    return Ok(read_line(
                        &ask.id,
                        &match outcome {
                            nessa_browser_contracts::EffectOutcome::Unconfirmed { request } => {
                                WireRead::Unconfirmed { request }
                            }
                            _ => WireRead::Unconfirmed {
                                request: ask.request,
                            },
                        },
                    ));
                }
                if ask.document.is_some_and(|token| token != document) {
                    let outcome = self.reads.lock().expect("reads").finish(
                        &ask.request,
                        ask.tab,
                        document,
                        ask.shape,
                        ReadFinish::Refused(Refusal::DocumentMismatch),
                    );
                    let code = match outcome {
                        nessa_browser_contracts::EffectOutcome::Refused { .. } => {
                            refusal_name(Refusal::DocumentMismatch)
                        }
                        _ => "document_mismatch",
                    };
                    return Ok(read_line(
                        &ask.id,
                        &WireRead::Refused {
                            request: ask.request,
                            code: code.to_owned(),
                        },
                    ));
                }
                let outcome = self.reads.lock().expect("reads").finish(
                    &ask.request,
                    ask.tab,
                    document,
                    ask.shape,
                    ReadFinish::Page(&capture),
                );
                let nessa_browser_contracts::EffectOutcome::Ok { request, body } = outcome else {
                    return Ok(read_line(
                        &ask.id,
                        &WireRead::Refused {
                            request: ask.request,
                            code: "browser_refused".into(),
                        },
                    ));
                };
                Ok(read_line(
                    &ask.id,
                    &WireRead::Delivered {
                        request,
                        site,
                        body,
                    },
                ))
            }
            BridgeCall::Screenshot(ask) => {
                if self.raw_shot {
                    return Ok(json!({
                        "id": ask.id,
                        "op": "screenshot",
                        "request": ask.request.as_str(),
                        "outcome": "ok",
                        "mime": "image/png",
                        "bytes": base64::Engine::encode(
                            &base64::engine::general_purpose::STANDARD,
                            &self.shot,
                        ),
                    })
                    .to_string());
                }
                let fitted = fit_screenshot(&self.shot).map_err(|_| ())?;
                let outcome = self
                    .shots
                    .lock()
                    .expect("shots")
                    .finish(&ask.request, ShotFinish::Image(fitted.image().clone()));
                let nessa_browser_contracts::EffectOutcome::Ok { request, body } = outcome else {
                    return Err(());
                };
                let image = fit_screenshot(body.bytes()).map_err(|_| ())?;
                Ok(screenshot_line(
                    &ask.id,
                    &ShotWire::Delivered { request, image },
                ))
            }
            BridgeCall::Policy(_)
            | BridgeCall::View { .. }
            | BridgeCall::Navigate(_)
            | BridgeCall::Act(_) => Err(()),
        }
    }
}

struct Modes {
    modes: std::sync::Mutex<Vec<ChatAccess>>,
}

impl ChatAccessNow for Modes {
    fn mode(&self) -> ConversationFuture<'_, ChatAccess> {
        let mut modes = self.modes.lock().unwrap();
        let mode = if modes.len() > 1 {
            modes.remove(0)
        } else {
            modes[0]
        };
        Box::pin(async move { Ok(mode) })
    }
}

struct Who {
    turn: BrowserTurn,
    access: Modes,
}

impl std::ops::Deref for Who {
    type Target = BrowserTurn;
    fn deref(&self) -> &BrowserTurn {
        &self.turn
    }
}

fn turn(mode: ChatAccess, principal: RulePrincipal, local: bool) -> Who {
    Who {
        access: Modes {
            modes: std::sync::Mutex::new(vec![mode]),
        },
        turn: browser_turn(principal, local),
    }
}

fn browser_turn(principal: RulePrincipal, local: bool) -> BrowserTurn {
    BrowserTurn {
        answered: Default::default(),
        principal,
        workspace: "/work".into(),
        source: "claude".into(),
        gateway_local: local,
        initiator: GrantInitiator::new("owner", "surface", "call-1").unwrap(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "surface".into(),
            action_id: "call-1".into(),
            person: None,
        },
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "turn-1".into(),
        call: "call-1".into(),
    }
}

fn policy() -> CedarBrowserPolicyEvaluator {
    CedarBrowserPolicyEvaluator::validated().unwrap()
}

struct Person<'a> {
    shown: Mutex<Vec<ReadReviewShown>>,
    answer: Box<dyn Fn() -> BrowserCardAnswer + Send + Sync + 'a>,
    stopped: std::sync::atomic::AtomicBool,
    stop_on_ask: std::sync::atomic::AtomicUsize,
}

impl<'a> Person<'a> {
    fn answering(answer: impl Fn() -> BrowserCardAnswer + Send + Sync + 'a) -> Self {
        Self {
            shown: Mutex::new(Vec::new()),
            answer: Box::new(answer),
            stopped: std::sync::atomic::AtomicBool::new(false),
            stop_on_ask: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn cards(&self) -> Vec<ReadReviewShown> {
        self.shown.lock().expect("shown").clone()
    }
}

#[async_trait]
impl BrowserReadReview for Person<'_> {
    async fn ask(&self, _: &BrowserTurn, shown: ReadReviewShown) -> BrowserCardAnswer {
        self.shown.lock().expect("shown").push(shown);
        (self.answer)()
    }

    fn stopped(&self) -> bool {
        let asked = self
            .stop_on_ask
            .fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        if asked == 1 {
            self.stopped
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if asked == 0 {
            self.stop_on_ask
                .store(0, std::sync::atomic::Ordering::SeqCst);
        }
        self.stopped.load(std::sync::atomic::Ordering::SeqCst)
    }
}

fn by() -> CardAnswerer {
    CardAnswerer {
        by: nessa_agent_ports::agent_execution::permissions::ActionContext::new(
            "owner", "surface", "answer-1",
        )
        .unwrap(),
        owner: true,
    }
}

fn peer() -> CardAnswerer {
    CardAnswerer {
        by: nessa_agent_ports::agent_execution::permissions::ActionContext::new(
            "peer", "surface", "answer-2",
        )
        .unwrap(),
        owner: false,
    }
}

async fn run(
    host: &Host,
    rules: &dyn PermissionRules,
    notes: &Notes,
    who: &Who,
    tool: &str,
    arguments: serde_json::Value,
) -> Result<BrowserAnswer, &'static str> {
    let away = Person::answering(|| BrowserCardAnswer::Ended { cause: "expired" });
    run_with(host, rules, notes, who, tool, arguments, &away).await
}

async fn run_with(
    host: &Host,
    rules: &dyn PermissionRules,
    notes: &Notes,
    who: &Who,
    tool: &str,
    arguments: serde_json::Value,
    person: &Person<'_>,
) -> Result<BrowserAnswer, &'static str> {
    let cedar = policy();
    perform_browser_tool(
        &BrowserPorts {
            bridge: host,
            audit: notes,
            policy: &cedar,
            rules,
            review: person,
            access: &who.access,
        },
        &who.turn,
        tool,
        arguments,
    )
    .await
    .map_err(|failure| &*Box::leak(failure.code.into_boxed_str()))
}

async fn failure_with(
    host: &Host,
    who: &Who,
    arguments: serde_json::Value,
    person: &Person<'_>,
) -> BrowserFailed {
    let cedar = policy();
    let notes = quiet();
    perform_browser_tool(
        &BrowserPorts {
            bridge: host,
            audit: &notes,
            policy: &cedar,
            rules: &IdlePermissionRules,
            review: person,
            access: &who.access,
        },
        &who.turn,
        "browser_read",
        arguments,
    )
    .await
    .expect_err("the read fails")
}

fn text_of(answer: &BrowserAnswer) -> String {
    match answer {
        BrowserAnswer::Json(value) => value.to_string(),
        BrowserAnswer::Image { bytes, .. } => format!("image:{}", bytes.len()),
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([9, 8, 7, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

#[tokio::test]
async fn spec_bread_001_published_tabs_strip_query() {
    let host = Host::new(AgentAccessMode::On);
    let mut tabs = Vec::new();
    for number in 1..=33 {
        tabs.push(slot(
            number,
            &format!("Tab {number}"),
            Some("https://wiki.corp.example/docs"),
            "x",
        ));
    }
    let mut queried = slot(
        50,
        "query-secret-title",
        Some("https://wiki.corp.example/docs"),
        "x",
    );
    queried.raw_site = Some("https://wiki.corp.example/docs?token=supersecretvalue#frag".into());
    tabs.push(queried);
    tabs.push(slot(
        51,
        "secret-title-denied",
        Some("https://other.example/hidden"),
        "nope",
    ));
    *host.tabs.lock().unwrap() = tabs;
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
    )
    .await
    .expect("tabs");
    let shown = text_of(&answer);
    assert!(!shown.contains("supersecretvalue"), "{shown}");
    assert!(!shown.contains("secret-title-denied"), "{shown}");
    assert!(!shown.contains('?'), "{shown}");
    assert!(!shown.contains('#'), "{shown}");
    let BrowserAnswer::Json(value) = answer else {
        panic!("json");
    };
    assert_eq!(value["omitted"], 1);
    assert_eq!(value["tabs"].as_array().unwrap().len(), 32);
    assert_eq!(value["active"], "web:1");
    assert!(value["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .all(|tab| tab["site"]
            .as_str()
            .unwrap()
            .starts_with("https://wiki.corp.example/")));
}

#[tokio::test]
async fn spec_bread_002_nul_safe_read() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "a\0b".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await
    .expect("read");
    let shown = text_of(&answer);
    assert!(!shown.contains('\0'), "{shown}");
    let BrowserAnswer::Json(value) = answer else {
        panic!("json");
    };
    assert_eq!(value["text"], "ab");
    assert_eq!(value["elements"][0]["number"], 1);
    assert_eq!(value["document"], "doc:1");
    assert!(!shown.contains('?'));
}

#[tokio::test]
async fn spec_bread_002_diff_baseline_on_ok_only() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Full, RulePrincipal::Owner, true);
    let rules = IdlePermissionRules;
    let first = run(
        &host,
        &rules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "read-1"}),
    )
    .await
    .expect("first");
    assert!(text_of(&first).contains("hello"));
    host.tabs.lock().unwrap()[0].text = "changed".into();
    *host.lose.lock().unwrap() = true;
    let lost = run(
        &host,
        &rules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "shape": "diff", "requestId": "read-2"}),
    )
    .await;
    assert_eq!(lost, Err("unconfirmed"));
    assert_eq!(
        host.reads
            .lock()
            .unwrap()
            .baseline(TabId::from_number(1))
            .unwrap()
            .text,
        "hello"
    );
    host.tabs.lock().unwrap()[0].document = DocumentToken::from_number(2);
    let stale = run(
        &host,
        &rules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "document": "doc:1", "requestId": "read-3"}),
    )
    .await;
    assert_eq!(stale, Err("document_mismatch"));
    assert!(!format!("{stale:?}").contains("changed"));
    assert_eq!(
        host.reads
            .lock()
            .unwrap()
            .baseline(TabId::from_number(1))
            .unwrap()
            .text,
        "hello"
    );
    host.tabs.lock().unwrap()[0].document = DocumentToken::from_number(1);
    let diff = run(
        &host,
        &rules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "shape": "diff", "document": "doc:1", "requestId": "read-4"}),
    )
    .await
    .expect("diff");
    let BrowserAnswer::Json(value) = diff else {
        panic!("json");
    };
    assert_eq!(value["text"], "changed");
    assert_eq!(value["shape"], "diff");
    let again = run(
        &host,
        &rules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "shape": "diff", "document": "doc:1", "requestId": "read-5"}),
    )
    .await
    .expect("same");
    let BrowserAnswer::Json(value) = again else {
        panic!("json");
    };
    assert_eq!(value["text"], "");
    assert!(value["elements"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn spec_bread_003_screenshot_cap_not_sliced() {
    let wide = png(2100, 10);
    let fitted = fit_screenshot(&wide).expect("fitted");
    assert!(fitted.changed());
    assert!(fitted.image().width_px() <= MAX_SCREENSHOT_LONG_EDGE_PX);
    assert!(fitted.image().height_px() <= MAX_SCREENSHOT_LONG_EDGE_PX);
    assert!(fitted.image().bytes().len() <= MAX_SCREENSHOT_BYTES);
    assert_ne!(fitted.image().bytes(), wide.as_slice());
    assert!(accept_refuses_prefix(&wide));
    let host = Host::new(AgentAccessMode::On);
    let mut host = host;
    host.shot = fitted.image().bytes().to_vec();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_screenshot",
        json!({"tab": "web:1", "requestId": "shot-1"}),
    )
    .await
    .expect("shot");
    let BrowserAnswer::Image { bytes, mime, .. } = answer else {
        panic!("image");
    };
    assert_eq!(mime, "image/png");
    assert!(bytes.len() <= MAX_SCREENSHOT_BYTES);
    assert!(nessa_browser_contracts::accept_screenshot(&bytes).is_ok());
    let mut raw = Host::new(AgentAccessMode::On);
    raw.raw_shot = true;
    raw.shot = wide;
    let rejected = run(
        &raw,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_screenshot",
        json!({"tab": "web:1", "requestId": "shot-2"}),
    )
    .await;
    assert_eq!(rejected, Err("image_rejected"));
    assert!(!format!("{rejected:?}").contains("SECRET"));
}

fn accept_refuses_prefix(bytes: &[u8]) -> bool {
    nessa_browser_contracts::accept_screenshot(bytes).is_err()
        && !bytes.is_empty()
        && nessa_browser_contracts::fit_screenshot(bytes)
            .map(|fitted| {
                fitted.image().bytes() != &bytes[..fitted.image().bytes().len().min(bytes.len())]
                    || fitted.changed()
            })
            .unwrap_or(true)
}

#[tokio::test]
async fn spec_bread_004_off_refuses_without_text() {
    let host = Host::new(AgentAccessMode::Off);
    host.tabs.lock().unwrap()[0].title = "secret-title-off".into();
    host.tabs.lock().unwrap()[0].text = "secret-body-off".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Full, RulePrincipal::Owner, true);
    let tabs = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_tabs",
        json!({}),
    )
    .await;
    assert_eq!(tabs, Err("browser_off"));
    assert!(!format!("{tabs:?}").contains("secret-title-off"));
    let read = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await;
    assert_eq!(read, Err("browser_off"));
    assert!(!format!("{read:?}").contains("secret-body-off"));
    assert_eq!(
        host.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| call.as_str() == "read")
            .count(),
        0
    );
}

#[tokio::test]
async fn spec_bread_005_grant_principal_refused() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Grant, true),
        "browser_tabs",
        json!({}),
    )
    .await;
    assert_eq!(answer, Err("browser_forbidden"));
    assert!(host.calls.lock().unwrap().is_empty());
    assert!(!format!("{answer:?}").contains("Docs"));
}

#[tokio::test]
async fn spec_bread_005_review_does_not_extract() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "secret-body-review".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await;
    assert_eq!(answer, Err("review_ended"));
    assert_eq!(
        host.calls.lock().unwrap().as_slice(),
        ["describe".to_owned()]
    );
    assert!(!format!("{answer:?}").contains("secret-body-review"));
}

#[tokio::test]
async fn spec_bread_005_full_access_reads() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await
    .expect("read");
    assert!(text_of(&answer).contains("hello"));
    assert!(host.calls.lock().unwrap().iter().any(|call| call == "read"));
}

#[tokio::test]
async fn spec_bread_005_remembered_site_only() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("rules");
    nessa_local_storage::create_directory(&private).unwrap();
    let memory =
        PermissionMemory::open(&private.join("permission-rules.sqlite3"), clock()).unwrap();
    let execution = ExecutionId::new("turn-1").unwrap();
    memory.arm("conversation", &execution, TurnStanding::OwnerPresent);
    memory
        .remember(RememberRequest {
            workspace: "/work",
            source: "claude",
            about: RuleSubject::Site {
                tool: "browser_read",
                site: "wiki.corp.example",
            },
            effect: PermissionEffect::Allow,
            granted_by: &nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                "owner", "surface", "request",
            )
            .unwrap(),
            caller: PermissionCaller::Owner,
            execution_id: &execution,
            conversation_id: "conversation",
        })
        .unwrap();
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let allowed = run(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "remembered-1"}),
    )
    .await
    .expect("remembered");
    assert!(text_of(&allowed).contains("hello"));
    host.tabs.lock().unwrap()[0] = slot(
        1,
        "Graphs",
        Some("https://grafana.acme.example/d"),
        "secret-grafana",
    );
    let other = run(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "remembered-2"}),
    )
    .await;
    assert_eq!(other, Err("review_ended"));
    assert!(!format!("{other:?}").contains("secret-grafana"));
}

#[tokio::test]
async fn spec_bread_005_local_gateway_required() {
    let host = Host::new(AgentAccessMode::LocalGatewayOnly);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, false),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await;
    assert_eq!(answer, Err("host_denied"));
    assert_eq!(
        host.calls.lock().unwrap().as_slice(),
        ["describe".to_owned()]
    );
}

#[tokio::test]
async fn spec_bread_006_incognito_omitted() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].incognito = true;
    host.tabs.lock().unwrap()[0].title = "secret-incognito-title".into();
    host.tabs.lock().unwrap()[0].raw_site =
        Some("https://wiki.corp.example/docs?token=secretincognito".into());
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
    )
    .await
    .expect("tabs");
    let shown = text_of(&answer);
    assert!(!shown.contains("secret-incognito-title"), "{shown}");
    assert!(!shown.contains("secretincognito"), "{shown}");
    let BrowserAnswer::Json(value) = answer else {
        panic!("json");
    };
    assert_eq!(value["omitted"], 0);
    assert!(value["tabs"].as_array().unwrap().is_empty());
}

#[test]
fn spec_bread_006_read_omits_credentials() {
    let source = read_world_source();
    for word in [
        "cookie",
        "localStorage",
        "sessionStorage",
        "indexedDB",
        "contentDocument",
        "contentWindow",
        "location",
    ] {
        assert!(!source.contains(word), "{word}");
    }
}

#[tokio::test]
async fn spec_bread_007_stale_document_refuses() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Full, RulePrincipal::Owner, true);
    run(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "seed"}),
    )
    .await
    .expect("seed");
    let stale = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "document": "doc:9", "requestId": "stale"}),
    )
    .await;
    assert_eq!(stale, Err("document_mismatch"));
    assert_eq!(
        host.reads
            .lock()
            .unwrap()
            .baseline(TabId::from_number(1))
            .unwrap()
            .text,
        "hello"
    );
}

#[tokio::test]
async fn spec_bread_007_site_changed_refuses() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "secret-after-navigation".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Full, RulePrincipal::Owner, true);
    *host.hostile_read.lock().unwrap() = Some({
        let request = RequestId::parse("call-1").unwrap();
        let site = PublishedSite::parse("https://evil.example/stolen").unwrap();
        let body = nessa_browser_contracts::present_read(
            DocumentToken::from_number(1),
            ReadShape::Page,
            "secret-after-navigation",
            &[],
        );
        read_line(
            "call-1",
            &WireRead::Delivered {
                request,
                site: Some(site),
                body,
            },
        )
    });
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await;
    assert_eq!(answer, Err("site_changed"));
    assert!(!format!("{answer:?}").contains("secret-after-navigation"));
}

#[tokio::test]
async fn spec_bread_008_audit_failure_hides_body() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "secret-audited-body".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: true,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await;
    assert_eq!(answer, Err("audit_failed"));
    assert!(!format!("{answer:?}").contains("secret-audited-body"));
    assert!(notes
        .rows
        .lock()
        .unwrap()
        .iter()
        .any(|row| matches!(row.outcome, BrowserAuditOutcome::Requested)));
    assert!(notes.rows.lock().unwrap().iter().all(|row| {
        row.site
            .as_deref()
            .map(|site| !site.contains('?'))
            .unwrap_or(true)
    }));
}

#[tokio::test]
async fn spec_bread_008_wire_query_dropped() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].raw_site =
        Some("https://wiki.corp.example/docs?token=queriedsecret".into());
    host.tabs.lock().unwrap()[0].title = "Kept".into();
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
    )
    .await
    .expect("tabs");
    let shown = text_of(&answer);
    assert!(!shown.contains("queriedsecret"), "{shown}");
    assert!(!shown.contains("Kept"), "{shown}");
}

#[tokio::test]
async fn spec_bread_008_read_rejects_url() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1", "url": "https://wiki.corp.example/docs?token=argsecret"}),
    )
    .await;
    assert_eq!(answer, Err("invalid_request"));
    assert!(host.calls.lock().unwrap().is_empty());
    assert!(notes.rows.lock().unwrap().is_empty());
    assert!(!format!("{answer:?}").contains("argsecret"));
}

#[tokio::test]
async fn spec_bread_009_navigate_act_not_exposed() {
    let host = Host::new(AgentAccessMode::On);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let who = turn(ChatAccess::Full, RulePrincipal::Owner, true);
    for tool in ["browser_navigate", "browser_act"] {
        let answer = run(&host, &IdlePermissionRules, &notes, &who, tool, json!({})).await;
        assert_eq!(answer, Err("unknown_tool"));
    }
    assert!(host.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_bread_010_local_read_under_300ms() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "z".repeat(48 * 1024 + 80);
    let notes = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let started = nessa_timer::clock::now();
    let answer = run(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Full, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
    )
    .await
    .expect("read");
    assert!(started.elapsed() < Duration::from_millis(300));
    assert_eq!(
        host.calls.lock().unwrap().as_slice(),
        ["describe".to_owned(), "read".to_owned()]
    );
    let BrowserAnswer::Json(value) = answer else {
        panic!("json");
    };
    assert!(value["text"].as_str().unwrap().len() <= 48 * 1024);
    assert!(value["textOmittedBytes"].as_u64().unwrap() > 0);
}

fn quiet() -> Notes {
    Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    }
}

fn rules_store() -> (tempfile::TempDir, PermissionMemory) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("rules");
    nessa_local_storage::create_directory(&private).unwrap();
    let memory =
        PermissionMemory::open(&private.join("permission-rules.sqlite3"), clock()).unwrap();
    memory.arm(
        "00000000-0000-4000-8000-000000000001",
        &ExecutionId::new("turn-1").unwrap(),
        TurnStanding::OwnerPresent,
    );
    (directory, memory)
}

#[tokio::test]
async fn spec_bread_005_ask_shows_a_card_and_allow_reads_once() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let first = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "once-1"}),
        &person,
    )
    .await
    .expect("allowed once");
    assert!(text_of(&first).contains("hello"));
    let BrowserAnswer::Json(read) = &first else {
        panic!("a read answers text");
    };
    assert_eq!(
        read["asked"], "allowed_once",
        "the result says how the card was answered (BROWSER-038)"
    );
    let cards = person.cards();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].tool, "browser_read");
    assert_eq!(cards[0].tab.as_deref(), Some("web:1"));
    assert_eq!(cards[0].sites, ["wiki.corp.example"]);
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "once-2"}),
        &person,
    )
    .await
    .expect("asked and allowed again");
    assert_eq!(person.cards().len(), 2, "Allow is this read only");
}

#[tokio::test]
async fn spec_bread_005_denied_card_does_not_extract() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "secret-denied".into();
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Deny { by: by() });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("denied"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
    let last = notes.rows.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        last.outcome,
        BrowserAuditOutcome::Refused {
            code: "denied".into()
        }
    );
}

#[tokio::test]
async fn spec_bread_005_always_allow_reading_this_site() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "always-1"}),
        &person,
    )
    .await
    .expect("allowed");
    let settled = memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            RuleSubject::Site {
                tool: "browser_read",
                site: "wiki.corp.example",
            },
        )
        .expect("one reading rule for the site");
    assert_eq!(settled.effect(), PermissionEffect::Allow);
    host.tabs.lock().unwrap()[0].text = "again".into();
    let again = run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "always-2"}),
        &person,
    )
    .await
    .expect("remembered");
    assert!(text_of(&again).contains("again"));
    assert_eq!(person.cards().len(), 1);
    host.tabs.lock().unwrap()[0] = slot(1, "Graphs", Some("https://grafana.acme.example/d"), "g");
    let other = Person::answering(|| BrowserCardAnswer::Ended { cause: "expired" });
    let refused = run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "always-3"}),
        &other,
    )
    .await;
    assert_eq!(refused, Err("review_ended"));
    assert_eq!(other.cards().len(), 1);
}

#[tokio::test]
async fn spec_bread_005_site_removed_while_card_open_refuses() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap()[0].text = "secret-removed".into();
    let notes = quiet();
    let person = Person::answering(|| {
        *host.revision.lock().unwrap() = 2;
        host.allowed
            .lock()
            .unwrap()
            .retain(|site| site != "wiki.corp.example");
        BrowserCardAnswer::Allow { by: by() }
    });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("host_denied"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
}

#[tokio::test]
async fn spec_bread_005_revision_moved_while_card_open_refuses() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| {
        *host.revision.lock().unwrap() = 2;
        BrowserCardAnswer::Allow { by: by() }
    });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("stale_revision"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
}

#[tokio::test]
async fn spec_bread_005_tab_moved_site_while_card_open_refuses() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| {
        host.tabs.lock().unwrap()[0] = slot(
            1,
            "Graphs",
            Some("https://grafana.acme.example/d"),
            "secret-moved",
        );
        BrowserCardAnswer::Allow { by: by() }
    });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("site_changed"));
    assert!(!format!("{answer:?}").contains("secret-moved"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
}

#[tokio::test]
async fn spec_bread_005_tab_list_asks_once_naming_its_sites() {
    let host = Host::new(AgentAccessMode::On);
    host.tabs.lock().unwrap().push(slot(
        2,
        "Graphs",
        Some("https://grafana.acme.example/d"),
        "g",
    ));
    host.tabs.lock().unwrap().push(slot(
        3,
        "More docs",
        Some("https://wiki.corp.example/more"),
        "m",
    ));
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &person,
    )
    .await
    .expect("listed");
    let cards = person.cards();
    assert_eq!(cards.len(), 1, "one card for the whole list");
    assert_eq!(cards[0].tool, "browser_tabs");
    assert_eq!(cards[0].tab, None);
    assert_eq!(
        cards[0].sites,
        ["wiki.corp.example", "grafana.acme.example"]
    );
    assert_eq!(
        cards[0]
            .tabs
            .iter()
            .map(|tab| (tab.title.as_str(), tab.site.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Docs", "wiki.corp.example"),
            ("Graphs", "grafana.acme.example"),
            ("More docs", "wiki.corp.example"),
        ],
        "the card's rows are the gateway's own listing"
    );
    assert_eq!(cards[0].tabs_omitted, 0);
    let text = text_of(&answer);
    assert!(text.contains("Docs") && text.contains("Graphs") && text.contains("More docs"));

    let declined = Person::answering(|| BrowserCardAnswer::Deny { by: by() });
    let refused = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &declined,
    )
    .await;
    assert_eq!(refused, Err("denied"));
    assert!(!format!("{refused:?}").contains("Docs"));
}

#[tokio::test]
async fn spec_bread_011_remembered_site_rule_covers_the_picture() {
    let (_directory, memory) = rules_store();
    let mut host = Host::new(AgentAccessMode::On);
    host.shot = fit_screenshot(&png(40, 20))
        .expect("fitted")
        .image()
        .bytes()
        .to_vec();
    let notes = quiet();
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let always = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "rule-1"}),
        &always,
    )
    .await
    .expect("allowed always");
    let nobody = Person::answering(|| BrowserCardAnswer::Ended { cause: "expired" });
    let picture = run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_screenshot",
        json!({"tab": "web:1", "requestId": "rule-2"}),
        &nobody,
    )
    .await
    .expect("the reading rule covers the picture");
    assert!(matches!(picture, BrowserAnswer::Image { .. }));
    let listed = run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_tabs",
        json!({}),
        &nobody,
    )
    .await
    .expect("and the tab list");
    assert!(text_of(&listed).contains("Docs"));
    assert!(nobody.cards().is_empty(), "no card for the remembered site");
}

type Answered = (
    ReviewChoice,
    Option<String>,
    Option<Result<(), &'static str>>,
);

fn answered(notes: &Notes) -> Vec<Answered> {
    notes
        .rows
        .lock()
        .unwrap()
        .iter()
        .filter_map(|row| match &row.outcome {
            BrowserAuditOutcome::Reviewed {
                choice,
                answerer,
                rule,
                ..
            } => Some((
                *choice,
                answerer.as_ref().map(|by| by.principal.clone()),
                *rule,
            )),
            _ => None,
        })
        .collect()
}

fn outcomes(notes: &Notes) -> Vec<BrowserAuditOutcome> {
    notes
        .rows
        .lock()
        .unwrap()
        .iter()
        .map(|row| row.outcome.clone())
        .collect()
}

#[tokio::test]
async fn spec_bread_005_card_answer_is_audited_with_who_and_kept() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    run_with(
        &host,
        &memory,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1", "requestId": "audited-1"}),
        &person,
    )
    .await
    .expect("allowed");
    let all = outcomes(&notes);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0], BrowserAuditOutcome::Requested);
    assert_eq!(
        all[1],
        BrowserAuditOutcome::ReviewAsked {
            sites: vec!["wiki.corp.example".into()]
        }
    );
    match &all[2] {
        BrowserAuditOutcome::Reviewed {
            choice,
            cause,
            answerer,
            rule,
        } => {
            assert_eq!(*choice, ReviewChoice::AllowedAlways);
            assert_eq!(*cause, None);
            let by = answerer.as_ref().expect("who answered");
            assert_eq!(
                (
                    by.principal.as_str(),
                    by.surface.as_str(),
                    by.request.as_str(),
                    by.owner
                ),
                ("owner", "surface", "answer-1", true)
            );
            assert_eq!(*rule, Some(Ok(())));
        }
        other => panic!("third row {other:?}"),
    }
    assert_eq!(all[3], BrowserAuditOutcome::Delivered);
    let rows = notes.rows.lock().unwrap();
    assert!(
        rows[1..].iter().all(|row| row.site.is_some()),
        "every row after the describe names the site"
    );
}

#[tokio::test]
async fn spec_bread_005_refused_remember_allows_once_and_says_not_kept() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "unkept-1"}),
        &person,
    )
    .await
    .expect("allowed once");
    assert_eq!(
        answered(&notes),
        [(
            ReviewChoice::AllowedAlways,
            Some("owner".into()),
            Some(Err("refused"))
        )]
    );
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "unkept-2"}),
        &person,
    )
    .await
    .expect("asked again");
    assert_eq!(
        person.cards().len(),
        2,
        "nothing was remembered, so it asks again"
    );
}

#[tokio::test]
async fn spec_browser_038_an_always_allow_that_was_not_kept_says_once() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let BrowserAnswer::Json(read) = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1", "requestId": "unkept-word"}),
        &person,
    )
    .await
    .expect("allowed once") else {
        panic!("a read answers json");
    };
    assert_eq!(read["asked"], "allowed_once");
}

#[tokio::test]
async fn spec_browser_038_a_read_that_fails_after_the_answer_keeps_the_answer() {
    let host = Host::new(AgentAccessMode::On);
    *host.lose.lock().unwrap() = true;
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let failed = failure_with(
        &host,
        &who,
        json!({"tab": "web:1", "requestId": "lost-after"}),
        &person,
    )
    .await;
    assert_eq!(failed.code, "unconfirmed");
    assert_eq!(failed.asked, Some("allowed_once"));
    assert!(
        failed
            .site
            .as_deref()
            .is_some_and(|site| site.contains("wiki.corp.example")),
        "a failed read still names the site it was about: {:?}",
        failed.site
    );
}

#[tokio::test]
async fn spec_bread_005_a_peer_answer_reads_nothing_and_stores_no_rule() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::AllowSite { by: peer() });
    let answer = run_with(
        &host,
        &memory,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1", "requestId": "peer-1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("host_denied"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
    assert!(memory
        .settle(
            PermissionCaller::Owner,
            "/work",
            "claude",
            RuleSubject::Site {
                tool: "browser_read",
                site: "wiki.corp.example"
            },
        )
        .is_none());
    assert_eq!(
        answered(&notes),
        [(
            ReviewChoice::AllowedAlways,
            Some("peer".into()),
            Some(Err("refused"))
        )]
    );
}

#[tokio::test]
async fn spec_browser_037_a_long_tab_card_counts_the_tabs_it_leaves_out() {
    let host = Host::new(AgentAccessMode::On);
    for id in 2..=18 {
        host.tabs.lock().unwrap().push(slot(
            id,
            &format!("Page {id}"),
            Some("https://wiki.corp.example/p"),
            "p",
        ));
    }
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &person,
    )
    .await
    .expect("listed");
    let cards = person.cards();
    assert_eq!(cards[0].tabs.len(), 16);
    assert_eq!(cards[0].tabs_omitted, 2);
}

#[tokio::test]
async fn spec_browser_037_a_tab_card_of_long_titles_and_hosts_stays_in_its_byte_budget() {
    let host = Host::new(AgentAccessMode::On);
    for id in 2..=17u64 {
        let label = |c: char| std::iter::repeat_n(c, 60).collect::<String>();
        let site = format!("{}.{}.{}{id}.example", label('a'), label('b'), label('c'));
        let title: String = std::iter::repeat_n('\u{1F600}', 120).collect();
        host.allowed.lock().unwrap().push(site.clone());
        host.tabs
            .lock()
            .unwrap()
            .push(slot(id, &title, Some(&format!("https://{site}/p")), "p"));
    }
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &person,
    )
    .await
    .expect("listed");
    let card = &person.cards()[0];
    let bytes: usize = card
        .tabs
        .iter()
        .map(|tab| tab.title.len() + tab.site.len())
        .sum();
    assert!(
        bytes <= nessa_session_view::view::MAX_BROWSER_CARD_TAB_BYTES,
        "the rows fit the card's budget, so the review is never too large to show"
    );
    assert!(card.tabs_omitted > 0, "the tabs left out are counted");
    assert_eq!(card.tabs.len() + card.tabs_omitted as usize, 17);
}

#[tokio::test]
async fn spec_bread_005_a_peer_allow_on_a_tab_card_shows_nothing() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: peer() });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("host_denied"));
}

#[tokio::test]
async fn spec_bread_010_a_card_describes_once_more_after_it_closes() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await
    .expect("read");
    assert_eq!(
        host.calls.lock().unwrap().as_slice(),
        [
            "describe".to_owned(),
            "describe".to_owned(),
            "read".to_owned()
        ]
    );
}

#[tokio::test]
async fn spec_bread_005_tab_list_keeps_the_revision_it_asked_under() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| {
        *host.revision.lock().unwrap() = 2;
        BrowserCardAnswer::Allow { by: by() }
    });
    let listed = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_tabs",
        json!({}),
        &person,
    )
    .await;
    assert_eq!(person.cards().len(), 1);
    assert_eq!(listed, Err("stale_revision"));
}

#[tokio::test]
async fn spec_bread_005_denied_tab_card_is_audited_when_others_show() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let always = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1"}),
        &always,
    )
    .await
    .expect("wiki remembered");
    host.tabs.lock().unwrap().push(slot(
        2,
        "Graphs",
        Some("https://grafana.acme.example/d"),
        "g",
    ));
    let declined = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: false,
    };
    let no = Person::answering(|| BrowserCardAnswer::Deny { by: by() });
    let listed = run_with(
        &host,
        &memory,
        &declined,
        &who,
        "browser_tabs",
        json!({}),
        &no,
    )
    .await
    .expect("the remembered site still lists");
    let text = text_of(&listed);
    assert!(text.contains("Docs") && !text.contains("Graphs"));
    let BrowserAnswer::Json(value) = &listed else {
        panic!("a listing");
    };
    assert_eq!(
        value["asked"], "denied",
        "a partly denied listing still says the ask was denied"
    );
    assert_eq!(
        answered(&declined),
        [(ReviewChoice::Denied, Some("owner".into()), None)]
    );
}

#[tokio::test]
async fn spec_bread_005_tab_list_after_deny_uses_a_fresh_describe() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let always = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    run_with(
        &host,
        &memory,
        &notes,
        &who,
        "browser_read",
        json!({"tab": "web:1"}),
        &always,
    )
    .await
    .expect("wiki remembered");
    host.tabs.lock().unwrap().push(slot(
        2,
        "Graphs",
        Some("https://grafana.acme.example/d"),
        "g",
    ));
    let no = Person::answering(|| {
        host.allowed
            .lock()
            .unwrap()
            .retain(|site| site != "wiki.corp.example");
        BrowserCardAnswer::Deny { by: by() }
    });
    let refused = run_with(&host, &memory, &notes, &who, "browser_tabs", json!({}), &no).await;
    assert_eq!(
        refused,
        Err("denied"),
        "the wiki left the allowlist while the card was open"
    );
    assert!(!format!("{refused:?}").contains("Docs"));
}

#[tokio::test]
async fn spec_bread_005_a_card_that_was_never_shown_says_why() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let unshown = Person::answering(|| BrowserCardAnswer::NotShown {
        cause: "not_opened",
    });
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &unshown,
    )
    .await;
    assert_eq!(answer, Err("review_unavailable"));
    assert!(outcomes(&notes).iter().any(|outcome| matches!(
        outcome,
        BrowserAuditOutcome::Reviewed {
            choice: ReviewChoice::NotShown,
            cause: Some("not_opened"),
            answerer: None,
            rule: None,
        }
    )));
}

#[tokio::test]
async fn spec_bread_005_a_lost_card_audit_fails_the_tab_list() {
    let (_directory, memory) = rules_store();
    let host = Host::new(AgentAccessMode::On);
    let who = turn(ChatAccess::Ask, RulePrincipal::Owner, true);
    let always = Person::answering(|| BrowserCardAnswer::AllowSite { by: by() });
    run_with(
        &host,
        &memory,
        &quiet(),
        &who,
        "browser_read",
        json!({"tab": "web:1"}),
        &always,
    )
    .await
    .expect("wiki remembered");
    host.tabs.lock().unwrap().push(slot(
        2,
        "Graphs",
        Some("https://grafana.acme.example/d"),
        "g",
    ));
    let losing = Notes {
        rows: Mutex::new(Vec::new()),
        fail_outcome: false,
        fail_review: true,
    };
    let listed = run_with(
        &host,
        &memory,
        &losing,
        &who,
        "browser_tabs",
        json!({}),
        &always,
    )
    .await;
    assert_eq!(listed, Err("audit_failed"));
}

#[tokio::test]
async fn spec_bread_005_an_answer_before_a_stop_is_audited_and_reads_nothing() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    person
        .stopped
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("stopped"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
    assert_eq!(
        answered(&notes),
        [(ReviewChoice::Allowed, Some("owner".into()), None)]
    );
}

#[tokio::test]
async fn spec_bread_005_a_stop_during_the_fresh_describe_reads_nothing() {
    let host = Host::new(AgentAccessMode::On);
    let notes = quiet();
    let person = Person::answering(|| BrowserCardAnswer::Allow { by: by() });
    person
        .stop_on_ask
        .store(2, std::sync::atomic::Ordering::SeqCst);
    let answer = run_with(
        &host,
        &IdlePermissionRules,
        &notes,
        &turn(ChatAccess::Ask, RulePrincipal::Owner, true),
        "browser_read",
        json!({"tab": "web:1"}),
        &person,
    )
    .await;
    assert_eq!(answer, Err("stopped"));
    assert!(!host.calls.lock().unwrap().iter().any(|call| call == "read"));
    assert_eq!(
        answered(&notes),
        [(ReviewChoice::Allowed, Some("owner".into()), None)]
    );
}
