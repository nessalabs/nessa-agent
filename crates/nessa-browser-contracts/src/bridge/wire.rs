//! The local bridge's messages. A response is accepted only after its site
//! parses as a [`PublishedSite`] and its read has been through [`present_read`].

use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    accept_screenshot, clipped_element, present_read, ActBatch, ActStep, FittedScreenshot,
    ReadError, ReadResult, ReadShape, Refusal, TabView,
};
use crate::caps::{
    BRIDGE_ALLOWANCE, MAX_ACT_STEPS, MAX_PUBLISHED_TABS, MAX_READ_ELEMENTS, MAX_SCREENSHOT_BYTES,
};
use crate::identity::{DocumentToken, RequestId, TabId};
use crate::lifecycle::TabResidency;
use crate::page::{PageError, PageUrl, PublishedSite};
use crate::policy::AgentAccessMode;

const PROFILE: &str = "browser";
const MAX_DESCRIBE_BYTES: usize = 256 * 1024;
const MAX_READ_BYTES: usize = 256 * 1024;
const MAX_SHOT_BYTES: usize = 4 * 1024 * 1024;
const MAX_TABS: usize = 64;
const MAX_TITLE_CHARS: usize = 300;
const MAX_UNSENT: usize = MAX_PUBLISHED_TABS;
const MAX_OMITTED: u64 = 1_000_000;

/// A bridge message that cannot be accepted. It carries no page text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WireError;

/// One tab the host may describe. `site` is already published.
pub struct DescribeTab {
    /// The tab id.
    pub id: TabId,
    /// The title.
    pub title: String,
    /// The site, when the tab has opened a page.
    pub site: Option<PublishedSite>,
    /// Set when the tab is not the person's ordinary profile.
    pub incognito: bool,
    /// The profile name. The in-app browser uses `browser`.
    pub profile: String,
    /// Whether the webview is on screen.
    pub live: bool,
}

/// A describe response after sites that still have a query or a fragment are dropped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AcceptedDescribe {
    /// The provider's access mode.
    pub access: AgentAccessMode,
    /// The provider's revision.
    pub revision: u64,
    /// Hosts the provider marked allowed, as plain host tokens.
    pub allowed_hosts: Vec<String>,
    /// Tabs an agent may be shown. Incognito and other profiles are already gone.
    pub tabs: Vec<AcceptedTab>,
    /// Publishable tabs the host did not include.
    pub unsent: usize,
    /// The front tab, when it was accepted.
    pub active: Option<TabId>,
}

/// One accepted tab. Its site has no query and no fragment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AcceptedTab {
    /// The tab id.
    pub id: TabId,
    /// The title, without control characters.
    pub title: String,
    /// The published site.
    pub site: Option<PublishedSite>,
    /// Whether the webview is on screen.
    pub live: bool,
}

/// A read response that is safe to hand to an agent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WireRead {
    /// The page, already shortened.
    Delivered {
        /// The request.
        request: RequestId,
        /// The published site, when the host named one.
        site: Option<PublishedSite>,
        /// The capped read.
        body: ReadResult,
    },
    /// The read did not run.
    Refused {
        /// The request.
        request: RequestId,
        /// A short reason code. It is not a URL and it is not page text.
        code: String,
    },
    /// The answer was lost.
    Unconfirmed {
        /// The request.
        request: RequestId,
    },
}

/// A screenshot response that is safe to hand to an agent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShotWire {
    /// An image that already fits.
    Delivered {
        /// The request.
        request: RequestId,
        /// The fitted image.
        image: FittedScreenshot,
    },
    /// The shot did not run.
    Refused {
        /// The request.
        request: RequestId,
        /// A short reason code.
        code: String,
    },
    /// The answer was lost.
    Unconfirmed {
        /// The request.
        request: RequestId,
    },
}

/// What the host was asked to do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BridgeCall {
    /// List the tabs.
    Describe {
        /// The message id.
        id: String,
    },
    /// Read one tab.
    Read(HostAsk),
    /// Screenshot one tab.
    Screenshot(HostAsk),
    /// Whether one host is on the loaded policy.
    Policy(PolicyAsk),
    /// The residency and document of one tab.
    View {
        /// The message id.
        id: String,
        /// The tab.
        tab: TabId,
    },
    /// Open a page in one tab.
    Navigate(NavigateAsk),
    /// Run steps in one tab.
    Act(ActAsk),
}

/// A policy question. The host is a concrete name, not a URL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyAsk {
    /// The message id.
    pub id: String,
    /// The host, without a scheme or a port.
    pub host: String,
    /// The port the page would use.
    pub port: u16,
}

/// The loaded policy's answer. It does not repeat the host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyReport {
    /// The provider's access mode.
    pub access: AgentAccessMode,
    /// The provider's revision.
    pub revision: u64,
    /// Whether the asked host and port are allowed.
    pub allowed: bool,
}

/// What the desktop currently knows about one tab.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewReport {
    /// The provider's revision.
    pub revision: u64,
    /// The view, when the tab is the person's ordinary profile and is known.
    pub view: Option<TabView>,
    /// The published site, with no query and no fragment. Absent for a private tab.
    pub site: Option<PublishedSite>,
}

/// A navigation the person has already been asked about.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavigateAsk {
    /// The message id.
    pub id: String,
    /// The tab.
    pub tab: TabId,
    /// The page to open. The published result drops its query and fragment.
    pub url: PageUrl,
    /// The effect id.
    pub request: RequestId,
    /// The document the person approved.
    pub document: DocumentToken,
    /// The revision the grant was stamped with.
    pub revision: u64,
    /// How long the desktop has to start this, counted from its arrival there.
    pub allowed: Duration,
}

/// Steps the person has already been asked about.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActAsk {
    /// The message id.
    pub id: String,
    /// The tab.
    pub tab: TabId,
    /// The effect id.
    pub request: RequestId,
    /// The document the person approved.
    pub document: DocumentToken,
    /// The revision the grant was stamped with.
    pub revision: u64,
    /// The site the grant approved.
    pub site: PublishedSite,
    /// The steps.
    pub batch: ActBatch,
    /// How long the desktop has to start this, counted from its arrival there.
    pub allowed: Duration,
}

/// A navigation the desktop finished.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NavigateReport {
    /// The page was opened. `site` has no query and no fragment.
    Loaded {
        /// The tab.
        tab: TabId,
        /// The document token planted for the new page.
        document: DocumentToken,
        /// The published site.
        site: PublishedSite,
    },
    /// The navigation did not run.
    Refused {
        /// A short reason code.
        code: String,
    },
    /// The answer was lost.
    Unconfirmed {
        /// Whether the load may already have started.
        ran: bool,
    },
}

/// An act the desktop finished.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActReport {
    /// The steps that ran.
    Done {
        /// How many steps the script finished.
        steps: u32,
    },
    /// The act did not run.
    Refused {
        /// A short reason code.
        code: String,
    },
    /// The answer was lost.
    Unconfirmed {
        /// Whether a step may already have run.
        ran: bool,
    },
}

/// A read or a screenshot asked of one tab.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostAsk {
    /// The message id.
    pub id: String,
    /// The tab.
    pub tab: TabId,
    /// The document the agent already holds, if it sent one.
    pub document: Option<DocumentToken>,
    /// Page or diff. A screenshot ignores this.
    pub shape: ReadShape,
    /// The effect id. A repeat is the same effect.
    pub request: RequestId,
    /// The revision the grant was stamped with.
    pub revision: u64,
    /// How long the desktop has to start this, counted from its arrival there.
    pub allowed: Duration,
    /// The site the grant approved.
    pub site: PublishedSite,
}

/// The refusal as a reason code.
pub fn refusal_name(reason: Refusal) -> &'static str {
    match reason {
        Refusal::DocumentMismatch => "document_mismatch",
        Refusal::TabNotLive => "tab_not_live",
        Refusal::RevisionNotApplied => "revision_not_applied",
        Refusal::UnknownTab => "unknown_tab",
        Refusal::RequestConflict => "request_conflict",
        Refusal::EmptyAct => "empty_act",
    }
}

fn access_name(mode: AgentAccessMode) -> &'static str {
    mode.as_str()
}

fn parse_access(text: &str) -> Result<AgentAccessMode, WireError> {
    match text {
        "off" => Ok(AgentAccessMode::Off),
        "local_gateway_only" => Ok(AgentAccessMode::LocalGatewayOnly),
        "on" => Ok(AgentAccessMode::On),
        _ => Err(WireError),
    }
}

fn plain_host(text: &str) -> Option<String> {
    if text.is_empty() || text.len() > 253 {
        return None;
    }
    if text.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-'
    }) {
        Some(text.to_owned())
    } else {
        None
    }
}

fn plain_code(text: &str) -> Option<String> {
    if text.is_empty() || text.len() > 32 {
        return None;
    }
    if text
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    {
        Some(text.to_owned())
    } else {
        None
    }
}

fn clean_title(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character.is_control() {
            continue;
        }
        if out.chars().count() >= MAX_TITLE_CHARS {
            break;
        }
        out.push(character);
    }
    out
}

fn message_id(text: &str) -> Result<&str, WireError> {
    if text.is_empty() || text.len() > 64 {
        return Err(WireError);
    }
    if text
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
    {
        Ok(text)
    } else {
        Err(WireError)
    }
}

const TOKEN_HEX: usize = 64;

/// The hello a client sends. `token` is 64 hex characters.
pub fn hello_line(token: &str) -> Result<String, WireError> {
    if token.len() != TOKEN_HEX || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(WireError);
    }
    Ok(json!({"op": "hello", "token": token}).to_string())
}

/// The hello the host sends back.
pub fn hello_ok() -> String {
    json!({"op": "hello", "ok": true}).to_string()
}

/// The token in a hello, when the line is only a hello.
pub fn accept_hello(line: &str) -> Result<String, WireError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Hello {
        op: String,
        token: String,
    }
    if line.len() > 128 {
        return Err(WireError);
    }
    let hello: Hello = serde_json::from_str(line).map_err(|_| WireError)?;
    if hello.op != "hello" {
        return Err(WireError);
    }
    let _ = hello_line(&hello.token)?;
    Ok(hello.token)
}

/// Whether `line` is the host's hello answer.
pub fn accept_hello_ok(line: &str) -> Result<(), WireError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ready {
        op: String,
        ok: bool,
    }
    if line.len() > 64 {
        return Err(WireError);
    }
    let ready: Ready = serde_json::from_str(line).map_err(|_| WireError)?;
    if ready.op == "hello" && ready.ok {
        Ok(())
    } else {
        Err(WireError)
    }
}

/// The describe request.
pub fn describe_request(id: &str) -> Result<String, WireError> {
    let id = message_id(id)?;
    Ok(json!({"id": id, "op": "describe"}).to_string())
}

fn ask_line(op: &str, ask: &HostAsk) -> Result<String, WireError> {
    let _ = message_id(&ask.id)?;
    Ok(json!({
        "id": ask.id,
        "op": op,
        "tab": ask.tab.to_string(),
        "document": ask.document.map(|token| token.to_string()),
        "shape": match ask.shape {
            ReadShape::Page => "page",
            ReadShape::Diff => "diff",
        },
        "request": ask.request.as_str(),
        "revision": ask.revision,
        "allowedMs": allowed_ms(ask.allowed)?,
        "site": ask.site.as_str(),
    })
    .to_string())
}

/// The read request. `site` is written from [`PublishedSite`].
pub fn read_request(ask: &HostAsk) -> Result<String, WireError> {
    ask_line("read", ask)
}

/// The screenshot request.
pub fn screenshot_request(ask: &HostAsk) -> Result<String, WireError> {
    ask_line("screenshot", ask)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCall {
    id: String,
    op: String,
    #[serde(default)]
    tab: Option<String>,
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    shape: Option<String>,
    #[serde(default)]
    request: Option<String>,
    #[serde(default)]
    revision: Option<u64>,
    #[serde(default)]
    allowed_ms: Option<u64>,
    #[serde(default)]
    site: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    steps: Option<Vec<RawStep>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawStep {
    kind: String,
    #[serde(default)]
    element: Option<u32>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    delta_y: Option<i32>,
    #[serde(default)]
    value: Option<String>,
}

/// Accept a request. A site that still has a query or a fragment is rejected.
pub fn accept_call(line: &str) -> Result<BridgeCall, WireError> {
    if line.len() > MAX_DESCRIBE_BYTES {
        return Err(WireError);
    }
    let raw: RawCall = serde_json::from_str(line).map_err(|_| WireError)?;
    let id = message_id(&raw.id)?.to_owned();
    match raw.op.as_str() {
        "describe" => {
            if raw.tab.is_some()
                || raw.site.is_some()
                || raw.request.is_some()
                || raw.url.is_some()
                || raw.host.is_some()
                || raw.steps.is_some()
            {
                return Err(WireError);
            }
            Ok(BridgeCall::Describe { id })
        }
        "policy" => policy_call(id, raw),
        "view" => {
            if raw.url.is_some() || raw.host.is_some() || raw.steps.is_some() || raw.site.is_some()
            {
                return Err(WireError);
            }
            let tab = TabId::parse(raw.tab.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            Ok(BridgeCall::View { id, tab })
        }
        "navigate" => navigate_call(id, raw),
        "act" => act_call(id, raw),
        "read" | "screenshot" => {
            let tab = TabId::parse(raw.tab.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            let document = match raw.document.as_deref() {
                None => None,
                Some(text) => Some(DocumentToken::parse(text).map_err(|_| WireError)?),
            };
            let shape = shape_of(raw.shape.as_deref().unwrap_or("page"))?;
            let request =
                RequestId::parse(raw.request.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            let site = published(raw.site.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            let ask = HostAsk {
                id,
                tab,
                document,
                shape,
                request,
                revision: raw.revision.ok_or(WireError)?,
                allowed: allowed(raw.allowed_ms)?,
                site,
            };
            if raw.op == "read" {
                Ok(BridgeCall::Read(ask))
            } else {
                Ok(BridgeCall::Screenshot(ask))
            }
        }
        _ => Err(WireError),
    }
}

/// Encode a describe response. `site` is written only from [`PublishedSite`].
pub fn describe_line(
    id: &str,
    access: AgentAccessMode,
    revision: u64,
    allowed_hosts: &[String],
    tabs: &[DescribeTab],
    unsent: usize,
    active: Option<TabId>,
) -> String {
    let tabs: Vec<Value> = tabs
        .iter()
        .map(|tab| {
            json!({
                "id": tab.id.to_string(),
                "title": tab.title,
                "site": tab.site.as_ref().map(PublishedSite::as_str),
                "incognito": tab.incognito,
                "profile": tab.profile,
                "live": tab.live,
            })
        })
        .collect();
    json!({
        "id": id,
        "op": "describe",
        "access": access_name(access),
        "revision": revision,
        "allowedHosts": allowed_hosts,
        "tabs": tabs,
        "unsent": unsent,
        "active": active.map(|id| id.to_string()),
    })
    .to_string()
}

/// Encode a read response.
pub fn read_line(id: &str, read: &WireRead) -> String {
    let value = match read {
        WireRead::Delivered {
            request,
            site,
            body,
        } => json!({
            "id": id,
            "op": "read",
            "request": request.as_str(),
            "outcome": "ok",
            "document": body.document().to_string(),
            "shape": match body.shape() {
                ReadShape::Page => "page",
                ReadShape::Diff => "diff",
            },
            "text": body.text(),
            "textOmittedBytes": body.text_omitted_bytes(),
            "elements": body.elements().iter().map(|element| json!({
                "number": element.number(),
                "role": element.role(),
                "name": element.name(),
            })).collect::<Vec<_>>(),
            "elementsOmitted": body.elements_omitted(),
            "site": site.as_ref().map(PublishedSite::as_str),
        }),
        WireRead::Refused { request, code } => json!({
            "id": id,
            "op": "read",
            "request": request.as_str(),
            "outcome": "refused",
            "reason": code,
        }),
        WireRead::Unconfirmed { request } => json!({
            "id": id,
            "op": "read",
            "request": request.as_str(),
            "outcome": "unconfirmed",
        }),
    };
    value.to_string()
}

/// Encode a screenshot response. The bytes are the fitted image.
pub fn screenshot_line(id: &str, shot: &ShotWire) -> String {
    let value = match shot {
        ShotWire::Delivered { request, image } => json!({
            "id": id,
            "op": "screenshot",
            "request": request.as_str(),
            "outcome": "ok",
            "mime": image.mime(),
            "bytes": STANDARD.encode(image.image().bytes()),
        }),
        ShotWire::Refused { request, code } => json!({
            "id": id,
            "op": "screenshot",
            "request": request.as_str(),
            "outcome": "refused",
            "reason": code,
        }),
        ShotWire::Unconfirmed { request } => json!({
            "id": id,
            "op": "screenshot",
            "request": request.as_str(),
            "outcome": "unconfirmed",
        }),
    };
    value.to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawDescribe {
    id: String,
    op: String,
    access: String,
    revision: u64,
    allowed_hosts: Vec<String>,
    tabs: Vec<RawTab>,
    unsent: usize,
    active: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawTab {
    id: String,
    title: String,
    #[serde(default)]
    site: Option<String>,
    incognito: bool,
    profile: String,
    live: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawElement {
    #[serde(default)]
    number: u32,
    #[serde(default)]
    role: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawRead {
    id: String,
    op: String,
    request: String,
    outcome: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    shape: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    text_omitted_bytes: Option<u64>,
    #[serde(default)]
    elements: Option<Vec<RawElement>>,
    #[serde(default)]
    elements_omitted: Option<u64>,
    #[serde(default)]
    site: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawShot {
    id: String,
    op: String,
    request: String,
    outcome: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    mime: Option<String>,
    #[serde(default)]
    bytes: Option<String>,
}

fn published(text: &str) -> Result<PublishedSite, PageError> {
    PublishedSite::parse(text)
}

/// Accept a describe line. A tab whose site still has a query or a fragment is
/// omitted, and so is an incognito tab or a tab from another profile.
pub fn accept_describe(line: &str, message_id: &str) -> Result<AcceptedDescribe, WireError> {
    if line.len() > MAX_DESCRIBE_BYTES {
        return Err(WireError);
    }
    let raw: RawDescribe = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "describe" || raw.tabs.len() > MAX_TABS {
        return Err(WireError);
    }
    let access = parse_access(&raw.access)?;
    let mut allowed_hosts = Vec::new();
    for host in raw.allowed_hosts {
        if let Some(host) = plain_host(&host) {
            if !allowed_hosts.contains(&host) {
                allowed_hosts.push(host);
            }
        }
    }
    let mut tabs = Vec::new();
    for tab in raw.tabs {
        if tab.incognito || tab.profile != PROFILE {
            continue;
        }
        let Ok(id) = TabId::parse(&tab.id) else {
            continue;
        };
        let site = match tab.site.as_deref() {
            None => None,
            Some(text) => match published(text) {
                Ok(site) => Some(site),
                Err(_) => continue,
            },
        };
        if tabs.iter().any(|seen: &AcceptedTab| seen.id == id) {
            continue;
        }
        tabs.push(AcceptedTab {
            id,
            title: clean_title(&tab.title),
            site,
            live: tab.live,
        });
    }
    let active = raw
        .active
        .as_deref()
        .and_then(|text| TabId::parse(text).ok())
        .filter(|id| tabs.iter().any(|tab| tab.id == *id));
    Ok(AcceptedDescribe {
        access,
        revision: raw.revision,
        allowed_hosts,
        tabs,
        unsent: raw.unsent.min(MAX_UNSENT),
        active,
    })
}

fn shape_of(text: &str) -> Result<ReadShape, WireError> {
    match text {
        "page" => Ok(ReadShape::Page),
        "diff" => Ok(ReadShape::Diff),
        _ => Err(WireError),
    }
}

/// Accept a read line. A site that still has a query or a fragment rejects the
/// whole line, so the text is not returned.
pub fn accept_read(
    line: &str,
    message_id: &str,
    request: &RequestId,
) -> Result<WireRead, WireError> {
    if line.len() > MAX_READ_BYTES {
        return Err(WireError);
    }
    let raw: RawRead = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "read" || raw.request != request.as_str() {
        return Err(WireError);
    }
    match raw.outcome.as_str() {
        "refused" => {
            let code = plain_code(raw.reason.as_deref().unwrap_or("")).ok_or(WireError)?;
            Ok(WireRead::Refused {
                request: request.clone(),
                code,
            })
        }
        "unconfirmed" => Ok(WireRead::Unconfirmed {
            request: request.clone(),
        }),
        "ok" => {
            let document = DocumentToken::parse(raw.document.as_deref().unwrap_or(""))
                .map_err(|_| WireError)?;
            let shape = shape_of(raw.shape.as_deref().unwrap_or(""))?;
            let site = match raw.site.as_deref() {
                None => None,
                Some(text) => Some(published(text).map_err(|_| WireError)?),
            };
            let elements: Vec<_> = raw
                .elements
                .unwrap_or_default()
                .iter()
                .take(MAX_READ_ELEMENTS)
                .map(|element| {
                    let _ = element.number;
                    clipped_element(&element.role, &element.name)
                })
                .collect();
            let body = present_read(
                document,
                shape,
                raw.text.as_deref().unwrap_or(""),
                &elements,
            );
            let claimed_text = raw.text_omitted_bytes.unwrap_or(0).min(MAX_OMITTED) as usize;
            let claimed_elements = raw.elements_omitted.unwrap_or(0).min(MAX_OMITTED) as usize;
            let elements_omitted =
                if claimed_elements > 0 && body.elements().len() == MAX_READ_ELEMENTS {
                    claimed_elements
                } else {
                    body.elements_omitted()
                };
            let body = ReadResult::try_new(
                body.document(),
                body.shape(),
                body.text(),
                body.text_omitted_bytes().max(claimed_text),
                body.elements().to_vec(),
                elements_omitted,
            )
            .map_err(|_| WireError)?;
            Ok(WireRead::Delivered {
                request: request.clone(),
                site,
                body,
            })
        }
        _ => Err(WireError),
    }
}

/// Accept a screenshot line. Bytes that still need fitting are rejected.
pub fn accept_shot(
    line: &str,
    message_id: &str,
    request: &RequestId,
) -> Result<ShotWire, WireError> {
    if line.len() > MAX_SHOT_BYTES {
        return Err(WireError);
    }
    let raw: RawShot = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "screenshot" || raw.request != request.as_str() {
        return Err(WireError);
    }
    match raw.outcome.as_str() {
        "refused" => {
            let code = plain_code(raw.reason.as_deref().unwrap_or("")).ok_or(WireError)?;
            Ok(ShotWire::Refused {
                request: request.clone(),
                code,
            })
        }
        "unconfirmed" => Ok(ShotWire::Unconfirmed {
            request: request.clone(),
        }),
        "ok" => {
            let encoded = raw.bytes.ok_or(WireError)?;
            if encoded.len() > MAX_SCREENSHOT_BYTES * 2 {
                return Err(WireError);
            }
            let bytes = STANDARD.decode(encoded).map_err(|_| WireError)?;
            let image = accept_screenshot(&bytes).map_err(|error| match error {
                ReadError::Image | ReadError::Text | ReadError::Elements => WireError,
            })?;
            if let Some(mime) = raw.mime {
                if mime != image.mime() {
                    return Err(WireError);
                }
            }
            Ok(ShotWire::Delivered {
                request: request.clone(),
                image,
            })
        }
        _ => Err(WireError),
    }
}

fn allowed_ms(allowed: Duration) -> Result<u64, WireError> {
    if allowed.is_zero() || allowed > BRIDGE_ALLOWANCE {
        return Err(WireError);
    }
    u64::try_from(allowed.as_millis()).map_err(|_| WireError)
}

fn allowed(millis: Option<u64>) -> Result<Duration, WireError> {
    let allowed = Duration::from_millis(millis.ok_or(WireError)?);
    allowed_ms(allowed).map(|_| allowed)
}

fn policy_call(id: String, raw: RawCall) -> Result<BridgeCall, WireError> {
    if raw.tab.is_some() || raw.url.is_some() || raw.site.is_some() || raw.steps.is_some() {
        return Err(WireError);
    }
    let host = plain_host(&raw.host.unwrap_or_default()).ok_or(WireError)?;
    let port = raw.port.filter(|port| *port != 0).ok_or(WireError)?;
    Ok(BridgeCall::Policy(PolicyAsk { id, host, port }))
}

fn navigate_call(id: String, raw: RawCall) -> Result<BridgeCall, WireError> {
    if raw.host.is_some() || raw.steps.is_some() || raw.site.is_some() {
        return Err(WireError);
    }
    let tab = TabId::parse(raw.tab.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let url = PageUrl::parse(raw.url.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    if url.as_str().len() > 8 * 1024 {
        return Err(WireError);
    }
    let request = RequestId::parse(raw.request.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let document =
        DocumentToken::parse(raw.document.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    Ok(BridgeCall::Navigate(NavigateAsk {
        id,
        tab,
        url,
        request,
        document,
        revision: raw.revision.ok_or(WireError)?,
        allowed: allowed(raw.allowed_ms)?,
    }))
}

fn act_call(id: String, raw: RawCall) -> Result<BridgeCall, WireError> {
    if raw.url.is_some() || raw.host.is_some() {
        return Err(WireError);
    }
    let tab = TabId::parse(raw.tab.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let request = RequestId::parse(raw.request.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let document =
        DocumentToken::parse(raw.document.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let site = published(raw.site.as_deref().unwrap_or("")).map_err(|_| WireError)?;
    let batch = act_batch(raw.steps.unwrap_or_default())?;
    Ok(BridgeCall::Act(ActAsk {
        id,
        tab,
        request,
        document,
        revision: raw.revision.ok_or(WireError)?,
        site,
        batch,
        allowed: allowed(raw.allowed_ms)?,
    }))
}

fn act_batch(steps: Vec<RawStep>) -> Result<ActBatch, WireError> {
    if steps.is_empty() || steps.len() > MAX_ACT_STEPS {
        return Err(WireError);
    }
    let mut built = Vec::new();
    for step in steps {
        let parsed = match step.kind.as_str() {
            "click" => ActStep::click(step.element.unwrap_or(0)),
            "type" => ActStep::type_text(
                step.element.unwrap_or(0),
                step.text.as_deref().unwrap_or(""),
            ),
            "press" => ActStep::press(step.key.as_deref().unwrap_or("")),
            "scroll" => ActStep::scroll(step.delta_y.unwrap_or(0)),
            "select" => ActStep::select(
                step.element.unwrap_or(0),
                step.value.as_deref().unwrap_or(""),
            ),
            "waitForLoad" => Ok(ActStep::WaitForLoad),
            _ => return Err(WireError),
        };
        built.push(parsed.map_err(|_| WireError)?);
    }
    ActBatch::try_new(built, false).map_err(|_| WireError)
}

/// The policy question. `host` is a concrete name.
pub fn policy_request(id: &str, host: &str, port: u16) -> Result<String, WireError> {
    let id = message_id(id)?;
    let host = plain_host(host).ok_or(WireError)?;
    if port == 0 {
        return Err(WireError);
    }
    Ok(json!({"id": id, "op": "policy", "host": host, "port": port}).to_string())
}

/// The policy answer. The host is not repeated.
pub fn policy_line(id: &str, report: &PolicyReport) -> String {
    json!({
        "id": id,
        "op": "policy",
        "access": access_name(report.access),
        "revision": report.revision,
        "allowed": report.allowed,
    })
    .to_string()
}

/// Accept a policy answer. A line that names a URL is rejected.
pub fn accept_policy(line: &str, message_id: &str) -> Result<PolicyReport, WireError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        id: String,
        op: String,
        access: String,
        revision: u64,
        allowed: bool,
    }
    if line.len() > 512 || line.contains('?') || line.contains('#') {
        return Err(WireError);
    }
    let raw: Raw = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "policy" {
        return Err(WireError);
    }
    Ok(PolicyReport {
        access: parse_access(&raw.access)?,
        revision: raw.revision,
        allowed: raw.allowed,
    })
}

/// The view question.
pub fn view_request(id: &str, tab: TabId) -> Result<String, WireError> {
    let id = message_id(id)?;
    Ok(json!({"id": id, "op": "view", "tab": tab.to_string()}).to_string())
}

/// The view answer. A private tab is `closed` and has no document.
pub fn view_line(id: &str, report: &ViewReport) -> String {
    let residency = match report.view.as_ref().map(|view| view.residency) {
        Some(TabResidency::Live) => "live",
        Some(TabResidency::Parked) => "parked",
        Some(TabResidency::Closed) | None => "closed",
    };
    json!({
        "id": id,
        "op": "view",
        "revision": report.revision,
        "residency": residency,
        "document": report.view.as_ref().map(|view| view.document.to_string()),
        "site": report.site.as_ref().map(PublishedSite::as_str),
    })
    .to_string()
}

/// Accept a view answer.
pub fn accept_view(line: &str, message_id: &str) -> Result<ViewReport, WireError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        id: String,
        op: String,
        revision: u64,
        residency: String,
        #[serde(default)]
        document: Option<String>,
        #[serde(default)]
        site: Option<String>,
    }
    if line.len() > 512 {
        return Err(WireError);
    }
    let raw: Raw = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "view" {
        return Err(WireError);
    }
    let residency = match raw.residency.as_str() {
        "live" => Some(TabResidency::Live),
        "parked" => Some(TabResidency::Parked),
        "closed" => None,
        _ => return Err(WireError),
    };
    let view = match residency {
        None => None,
        Some(residency) => {
            let document = DocumentToken::parse(raw.document.as_deref().unwrap_or(""))
                .map_err(|_| WireError)?;
            Some(TabView {
                residency,
                document,
            })
        }
    };
    let site = match raw.site.as_deref() {
        None | Some("") => None,
        Some(text) => Some(published(text).map_err(|_| WireError)?),
    };
    Ok(ViewReport {
        revision: raw.revision,
        view,
        site,
    })
}

/// The navigation request. The URL is the page to open, not the published site.
pub fn navigate_request(ask: &NavigateAsk) -> Result<String, WireError> {
    let _ = message_id(&ask.id)?;
    if ask.url.as_str().len() > 8 * 1024 {
        return Err(WireError);
    }
    Ok(json!({
        "id": ask.id,
        "op": "navigate",
        "tab": ask.tab.to_string(),
        "url": ask.url.as_str(),
        "request": ask.request.as_str(),
        "document": ask.document.to_string(),
        "revision": ask.revision,
        "allowedMs": allowed_ms(ask.allowed)?,
    })
    .to_string())
}

/// The navigation answer. `site` is written only from [`PublishedSite`].
pub fn navigate_line(id: &str, request: &RequestId, report: &NavigateReport) -> String {
    match report {
        NavigateReport::Loaded {
            tab,
            document,
            site,
        } => json!({
            "id": id,
            "op": "navigate",
            "request": request.as_str(),
            "outcome": "ok",
            "tab": tab.to_string(),
            "document": document.to_string(),
            "site": site.as_str(),
        })
        .to_string(),
        NavigateReport::Refused { code } => json!({
            "id": id,
            "op": "navigate",
            "request": request.as_str(),
            "outcome": "refused",
            "reason": code,
        })
        .to_string(),
        NavigateReport::Unconfirmed { ran } => json!({
            "id": id,
            "op": "navigate",
            "request": request.as_str(),
            "outcome": "unconfirmed",
            "ran": ran,
        })
        .to_string(),
    }
}

/// Accept a navigation answer. A site that still has a query or a fragment rejects the line.
pub fn accept_navigate(
    line: &str,
    message_id: &str,
    request: &RequestId,
) -> Result<NavigateReport, WireError> {
    effect_outcome(line, message_id, request, "navigate")
}

/// The act request.
pub fn act_request(ask: &ActAsk) -> Result<String, WireError> {
    let _ = message_id(&ask.id)?;
    let steps: Vec<_> = ask
        .batch
        .steps()
        .iter()
        .map(|step| match step {
            ActStep::Click { element } => json!({"kind": "click", "element": element}),
            ActStep::Type { element, text } => {
                json!({"kind": "type", "element": element, "text": text})
            }
            ActStep::Press { key } => json!({"kind": "press", "key": key}),
            ActStep::Scroll { delta_y } => json!({"kind": "scroll", "deltaY": delta_y.get()}),
            ActStep::Select { element, value } => {
                json!({"kind": "select", "element": element, "value": value})
            }
            ActStep::WaitForLoad => json!({"kind": "waitForLoad"}),
        })
        .collect();
    Ok(json!({
        "id": ask.id,
        "op": "act",
        "tab": ask.tab.to_string(),
        "request": ask.request.as_str(),
        "document": ask.document.to_string(),
        "revision": ask.revision,
        "allowedMs": allowed_ms(ask.allowed)?,
        "site": ask.site.as_str(),
        "steps": steps,
    })
    .to_string())
}

/// The act answer. It carries a step count, not page text.
pub fn act_line(id: &str, request: &RequestId, report: &ActReport) -> String {
    match report {
        ActReport::Done { steps } => json!({
            "id": id,
            "op": "act",
            "request": request.as_str(),
            "outcome": "ok",
            "steps": steps,
        })
        .to_string(),
        ActReport::Refused { code } => json!({
            "id": id,
            "op": "act",
            "request": request.as_str(),
            "outcome": "refused",
            "reason": code,
        })
        .to_string(),
        ActReport::Unconfirmed { ran } => json!({
            "id": id,
            "op": "act",
            "request": request.as_str(),
            "outcome": "unconfirmed",
            "ran": ran,
        })
        .to_string(),
    }
}

/// Accept an act answer.
pub fn accept_act(
    line: &str,
    message_id: &str,
    request: &RequestId,
) -> Result<ActReport, WireError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        id: String,
        op: String,
        request: String,
        outcome: String,
        #[serde(default)]
        reason: Option<String>,
        #[serde(default)]
        steps: Option<u32>,
        #[serde(default)]
        ran: Option<bool>,
    }
    if line.len() > 1024 || line.contains('?') || line.contains('#') {
        return Err(WireError);
    }
    let raw: Raw = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != "act" || raw.request != request.as_str() {
        return Err(WireError);
    }
    match raw.outcome.as_str() {
        "ok" => Ok(ActReport::Done {
            steps: raw.steps.ok_or(WireError)?,
        }),
        "refused" => Ok(ActReport::Refused {
            code: plain_code(raw.reason.as_deref().unwrap_or("")).ok_or(WireError)?,
        }),
        "unconfirmed" => Ok(ActReport::Unconfirmed {
            ran: raw.ran.unwrap_or(false),
        }),
        _ => Err(WireError),
    }
}

fn effect_outcome(
    line: &str,
    message_id: &str,
    request: &RequestId,
    op: &str,
) -> Result<NavigateReport, WireError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Raw {
        id: String,
        op: String,
        request: String,
        outcome: String,
        #[serde(default)]
        reason: Option<String>,
        #[serde(default)]
        tab: Option<String>,
        #[serde(default)]
        document: Option<String>,
        #[serde(default)]
        site: Option<String>,
        #[serde(default)]
        ran: Option<bool>,
    }
    if line.len() > 8 * 1024 {
        return Err(WireError);
    }
    let raw: Raw = serde_json::from_str(line).map_err(|_| WireError)?;
    if raw.id != message_id || raw.op != op || raw.request != request.as_str() {
        return Err(WireError);
    }
    match raw.outcome.as_str() {
        "ok" => {
            let tab = TabId::parse(raw.tab.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            let document = DocumentToken::parse(raw.document.as_deref().unwrap_or(""))
                .map_err(|_| WireError)?;
            let site = published(raw.site.as_deref().unwrap_or("")).map_err(|_| WireError)?;
            Ok(NavigateReport::Loaded {
                tab,
                document,
                site,
            })
        }
        "refused" => Ok(NavigateReport::Refused {
            code: plain_code(raw.reason.as_deref().unwrap_or("")).ok_or(WireError)?,
        }),
        "unconfirmed" => Ok(NavigateReport::Unconfirmed {
            ran: raw.ran.unwrap_or(false),
        }),
        _ => Err(WireError),
    }
}

#[cfg(test)]
mod effect_wire_tests {
    use super::*;

    #[test]
    fn a_navigation_result_rejects_a_query() {
        let request = RequestId::parse("nav-1").unwrap();
        let leaked = json!({
            "id": "nav-1",
            "op": "navigate",
            "request": "nav-1",
            "outcome": "ok",
            "tab": "web:1",
            "document": "doc:2",
            "site": "https://wiki.example/docs?token=secret",
        })
        .to_string();
        assert!(accept_navigate(&leaked, "nav-1", &request).is_err());
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let line = navigate_line(
            "nav-1",
            &request,
            &NavigateReport::Loaded {
                tab: TabId::from_number(1),
                document: DocumentToken::from_number(2),
                site,
            },
        );
        assert!(!line.contains('?'));
        assert!(!line.contains('#'));
        assert!(accept_navigate(&line, "nav-1", &request).is_ok());
    }

    #[test]
    fn spec_browser_024_every_request_carries_how_long_it_may_wait() {
        let tab = TabId::from_number(1);
        let document = DocumentToken::from_number(2);
        let request = RequestId::parse("ask-1").unwrap();
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let step = json!({ "kind": "press", "key": "Enter" });
        let lines = ["read", "screenshot", "navigate", "act"].map(|op| {
            let mut line = json!({
                "id": "ask-1",
                "op": op,
                "tab": tab.to_string(),
                "document": document.to_string(),
                "request": request.as_str(),
                "revision": 1,
            });
            match op {
                "navigate" => line["url"] = json!("https://wiki.example/next"),
                "act" => {
                    line["site"] = json!(site.as_str());
                    line["steps"] = json!([step]);
                }
                _ => line["site"] = json!(site.as_str()),
            }
            line
        });
        let longest = u64::try_from(BRIDGE_ALLOWANCE.as_millis()).unwrap();
        for line in lines {
            let with = |allowed: serde_json::Value| {
                let mut line = line.clone();
                line["allowedMs"] = allowed;
                accept_call(&line.to_string())
            };
            assert!(with(json!(1)).is_ok(), "{line}");
            assert!(with(json!(longest)).is_ok(), "{line}");
            assert!(accept_call(&line.to_string()).is_err(), "{line}");
            assert!(with(json!(0)).is_err(), "{line}");
            assert!(with(json!(longest + 1)).is_err(), "{line}");
        }
    }
}
