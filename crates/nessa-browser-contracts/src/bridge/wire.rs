//! The local bridge's messages. A response is accepted only after its site
//! parses as a [`PublishedSite`] and its read has been through [`present_read`].

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    accept_screenshot, clipped_element, present_read, FittedScreenshot, ReadError, ReadResult,
    ReadShape, Refusal,
};
use crate::caps::{MAX_PUBLISHED_TABS, MAX_READ_ELEMENTS, MAX_SCREENSHOT_BYTES};
use crate::identity::{DocumentToken, RequestId, TabId};
use crate::page::{PageError, PublishedSite};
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

/// Alias kept for the gateway's read path.
pub type AcceptedRead = WireRead;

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

/// Alias kept for the gateway's screenshot path.
pub type AcceptedShot = ShotWire;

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
    /// `now` on the gateway's timer, in nanoseconds from its origin.
    pub now_ns: u64,
    /// The deadline on that same timer.
    pub deadline_ns: u64,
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
        "nowNs": ask.now_ns,
        "deadlineNs": ask.deadline_ns,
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
    now_ns: Option<u64>,
    #[serde(default)]
    deadline_ns: Option<u64>,
    #[serde(default)]
    site: Option<String>,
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
            if raw.tab.is_some() || raw.site.is_some() || raw.request.is_some() {
                return Err(WireError);
            }
            Ok(BridgeCall::Describe { id })
        }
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
                now_ns: raw.now_ns.ok_or(WireError)?,
                deadline_ns: raw.deadline_ns.ok_or(WireError)?,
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
