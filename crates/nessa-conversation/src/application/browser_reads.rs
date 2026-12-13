//! Built-in browser reads: list tabs, read a page, take a screenshot.
//!
//! ```text
//! tool ──admit──▶ audit requested ──▶ describe (no page text)
//!                                      │
//!                    off / grant ──────┼──▶ refuse, no title and no text
//!                    cedar grant ──────┼──▶ recheck ──▶ extract or shot
//!                                      ▼
//!                               audit outcome ──▶ the capped result
//! ```
//!
//! An arrow is one step. Extract runs only after Cedar allows it. The outcome
//! audit is written before the result is returned; if that write fails, the
//! result is dropped.

use async_trait::async_trait;
use nessa_browser_contracts::{
    accept_describe, accept_read, accept_shot, describe_request, read_request, screenshot_request,
    AgentAccessMode, DocumentToken, HostAsk, PublishedSite, ReadResult, ReadShape, RequestId,
    TabId, TabSummary, WindowPublicationBrowserTabs, MAX_PUBLISHED_TABS,
};
use nessa_sdk::application::agent_execution::permissions::PermissionRules;
use nessa_timer::{Timer, TokioTimer};
use serde_json::{json, Value};
use std::time::Duration;

use super::{
    open_browser_bridge, recheck_browser_send, BridgeRefusal, BrowserFacts, BrowserPolicyEvaluator,
    BrowserReview, BrowserSend, ConversationCaller, ConversationFuture, OpenBrowserBridge,
    RulePrincipal,
};
use crate::domain::{AgentAccess, BrowserTool, ChatAccess, GrantInitiator, Site};
use nessa_protocol::conversation::domain::ConversationId;

/// Who is reading, and the conversation the read belongs to.
pub struct BrowserTurn {
    /// Owner or grant.
    pub principal: RulePrincipal,
    /// The conversation's permission mode.
    pub mode: ChatAccess,
    /// The workspace a remembered rule is scoped to.
    pub workspace: String,
    /// The agent the rule is scoped to.
    pub source: String,
    /// Whether this gateway is the local one.
    pub gateway_local: bool,
    /// Who asked.
    pub initiator: GrantInitiator,
    /// The caller the audit names.
    pub caller: ConversationCaller,
    /// The conversation.
    pub conversation: ConversationId,
    /// The execution.
    pub execution: String,
    /// The tool call id.
    pub call: String,
}

/// What the tool returns to the conversation server.
#[derive(Debug, PartialEq, Eq)]
pub enum BrowserAnswer {
    /// JSON the agent can read.
    Json(Value),
    /// A screenshot that already fits.
    Image {
        /// `image/png` or `image/jpeg`.
        mime: &'static str,
        /// The fitted bytes.
        bytes: Vec<u8>,
    },
}

/// One step of a browser read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserReadAuditOutcome {
    /// Recorded before the host is asked.
    Requested,
    /// The tool returned a result.
    Delivered,
    /// The tool refused.
    Refused {
        /// The code the agent was told.
        code: String,
    },
    /// The host did not answer.
    Unconfirmed {
        /// The code the agent was told.
        code: String,
    },
}

/// Evidence of one browser read. The site is a published site or a host, never a raw URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserReadAuditRecord {
    /// Shared by the request and its outcome.
    pub operation_id: String,
    /// The caller.
    pub caller: ConversationCaller,
    /// The conversation.
    pub conversation: ConversationId,
    /// The execution.
    pub execution: String,
    /// The tool call.
    pub call: String,
    /// `browser_tabs`, `browser_read`, or `browser_screenshot`.
    pub tool: String,
    /// The tab, when the tool named one.
    pub tab: Option<String>,
    /// The published site or its host.
    pub site: Option<String>,
    /// Cedar rules that allowed it, when they did.
    pub policies: Vec<String>,
    /// What this record is.
    pub outcome: BrowserReadAuditOutcome,
}

/// Commits each record before the step it records is reported.
pub trait BrowserReadAudit: Send + Sync {
    /// Write `record`.
    fn record(&self, record: BrowserReadAuditRecord) -> ConversationFuture<'_, ()>;
}

/// The desktop bridge. One exchange is one local round trip.
#[async_trait]
pub trait BrowserReadBridge: Send + Sync {
    /// Send one request line and wait for one response line.
    async fn exchange(&self, request: String) -> Result<String, ()>;
}

/// The ports a read uses. Cedar stays on `policy`.
pub struct BrowserPorts<'a> {
    /// The desktop.
    pub bridge: &'a dyn BrowserReadBridge,
    /// The audit.
    pub audit: &'a dyn BrowserReadAudit,
    /// Cedar.
    pub policy: &'a dyn BrowserPolicyEvaluator,
    /// Remembered rules.
    pub rules: &'a dyn PermissionRules,
}

struct Hold {
    review: bool,
}

fn operation_id(call: &str) -> String {
    let mut out = String::new();
    for byte in call.bytes().take(64) {
        let character = byte as char;
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            out.push(character);
        }
    }
    if out.is_empty() {
        "call".to_owned()
    } else {
        out
    }
}

fn agent_access(mode: AgentAccessMode) -> AgentAccess {
    match mode {
        AgentAccessMode::Off => AgentAccess::Off,
        AgentAccessMode::LocalGatewayOnly => AgentAccess::LocalGatewayOnly,
        AgentAccessMode::On => AgentAccess::On,
    }
}

fn agent_code(code: &str) -> &'static str {
    match code {
        "document_mismatch" => "document_mismatch",
        "tab_not_live" => "tab_not_live",
        "revision_not_applied" => "stale_revision",
        "unknown_tab" => "unknown_tab",
        "request_conflict" => "request_conflict",
        "site_changed" => "site_changed",
        "host_denied" => "host_denied",
        "browser_off" => "browser_off",
        _ => "browser_refused",
    }
}

fn facts<'a>(
    turn: &'a BrowserTurn,
    host: &'a str,
    access: AgentAccess,
    allowed: &'a [Site],
    revision: u64,
) -> BrowserFacts<'a> {
    BrowserFacts {
        principal: turn.principal,
        site: host,
        agent_access: access,
        gateway_local: turn.gateway_local,
        allowed_sites: allowed,
        policy_revision: revision,
        mode: turn.mode,
        workspace: &turn.workspace,
        source: &turn.source,
    }
}

fn blank(turn: &BrowserTurn, tool: &str, tab: Option<String>) -> BrowserReadAuditRecord {
    BrowserReadAuditRecord {
        operation_id: operation_id(&turn.call),
        caller: turn.caller.clone(),
        conversation: turn.conversation.clone(),
        execution: turn.execution.clone(),
        call: turn.call.clone(),
        tool: tool.to_owned(),
        tab,
        site: None,
        policies: Vec::new(),
        outcome: BrowserReadAuditOutcome::Requested,
    }
}

async fn note(
    audit: &dyn BrowserReadAudit,
    record: BrowserReadAuditRecord,
) -> Result<(), &'static str> {
    audit.record(record).await.map_err(|_| "audit_failed")
}

async fn refuse(
    audit: &dyn BrowserReadAudit,
    mut record: BrowserReadAuditRecord,
    code: &'static str,
) -> Result<BrowserAnswer, &'static str> {
    record.outcome = BrowserReadAuditOutcome::Refused {
        code: code.to_owned(),
    };
    note(audit, record).await?;
    Err(code)
}

fn moments() -> (u64, u64) {
    let timer = TokioTimer::new();
    let now = timer.now();
    let deadline = now + Duration::from_secs(2);
    let nanos = |moment: nessa_timer::Moment| {
        u64::try_from(moment.since_origin().as_nanos()).unwrap_or(u64::MAX)
    };
    (nanos(now), nanos(deadline))
}

fn request_of(call: &str, given: Option<&str>) -> Result<RequestId, &'static str> {
    RequestId::parse(given.unwrap_or(call)).map_err(|_| "invalid_request")
}

fn message_of(request: &RequestId) -> Result<String, &'static str> {
    let text = request.as_str();
    if text.len() > 64 {
        return Err("invalid_request");
    }
    Ok(text.to_owned())
}

fn allowed_sites(hosts: &[String]) -> Vec<Site> {
    hosts.iter().filter_map(|host| Site::parse(host)).collect()
}

fn grant_for<'a>(
    ports: &BrowserPorts<'_>,
    turn: &'a BrowserTurn,
    tool: &str,
    host: &'a str,
    access: AgentAccess,
    allowed: &'a [Site],
    revision: u64,
) -> Result<crate::domain::BrowserBridgeGrant, BridgeRefusal> {
    let grant = open_browser_bridge(
        ports.policy,
        ports.rules,
        OpenBrowserBridge {
            facts: facts(turn, host, access, allowed, revision),
            tool,
            initiator: &turn.initiator,
        },
    )?;
    recheck_browser_send(
        &grant,
        ports.policy,
        ports.rules,
        BrowserSend {
            facts: facts(turn, host, access, allowed, revision),
        },
    )?;
    Ok(grant)
}

fn full_reads(ports: &BrowserPorts<'_>, turn: &BrowserTurn) -> bool {
    let Ok(decision) = ports.policy.skip_review(BrowserReview {
        principal: turn.principal,
        tool: BrowserTool::Tabs,
        mode: turn.mode,
    }) else {
        return false;
    };
    matches!(decision, super::BrowserDecision::Allow { .. })
}

fn read_json(site: &PublishedSite, body: &ReadResult) -> Value {
    json!({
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
        "site": site.as_str(),
    })
}

fn publication_json(publication: &WindowPublicationBrowserTabs) -> Value {
    json!({
        "tabs": publication.tabs().iter().map(|tab| json!({
            "id": tab.id().to_string(),
            "title": tab.title(),
            "site": tab.site().map(PublishedSite::as_str),
        })).collect::<Vec<_>>(),
        "omitted": publication.omitted(),
        "active": publication.active().map(|id| id.to_string()),
    })
}

async fn list_tabs(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
) -> Result<BrowserAnswer, &'static str> {
    let mut record = blank(turn, BrowserTool::Tabs.name(), None);
    note(ports.audit, record.clone()).await?;
    if turn.principal != RulePrincipal::Owner {
        return refuse(ports.audit, record, "browser_forbidden").await;
    }
    let request = describe_request(&turn.call).map_err(|_| "invalid_request")?;
    let line = ports
        .bridge
        .exchange(request)
        .await
        .map_err(|_| "browser_unavailable")?;
    let snapshot = match accept_describe(&line, &turn.call) {
        Ok(snapshot) => snapshot,
        Err(_) => return refuse(ports.audit, record, "browser_unavailable").await,
    };
    if agent_access(snapshot.access) == AgentAccess::Off {
        return refuse(ports.audit, record, "browser_off").await;
    }
    let allowed = allowed_sites(&snapshot.allowed_hosts);
    let access = agent_access(snapshot.access);
    let show_blank = full_reads(ports, turn);
    let mut visible = Vec::new();
    let mut hold = Hold { review: false };
    let mut policies = Vec::new();
    for tab in &snapshot.tabs {
        let Some(site) = tab.site.as_ref() else {
            if show_blank {
                if let Ok(summary) = TabSummary::new(tab.id, &tab.title, None) {
                    visible.push(summary);
                }
            }
            continue;
        };
        let Some(host) = site.grant_host() else {
            continue;
        };
        if !allowed.iter().any(|allowed| allowed.as_str() == host) {
            continue;
        }
        match grant_for(
            ports,
            turn,
            BrowserTool::Tabs.name(),
            host,
            access,
            &allowed,
            snapshot.revision,
        ) {
            Ok(grant) => {
                for rule in grant.record().use_rules() {
                    if !policies.contains(rule) && policies.len() < 8 {
                        policies.push(rule.clone());
                    }
                }
                if let Ok(summary) = TabSummary::new(tab.id, &tab.title, Some(site.clone())) {
                    visible.push(summary);
                }
            }
            Err(BridgeRefusal::AwaitingReview) => hold.review = true,
            Err(_) => {}
        }
    }
    if visible.is_empty() && hold.review {
        return refuse(ports.audit, record, "awaiting_review").await;
    }
    let extra = visible.len().saturating_sub(MAX_PUBLISHED_TABS);
    let unsent = if visible.len() >= MAX_PUBLISHED_TABS {
        snapshot.unsent
    } else {
        0
    };
    let shown: Vec<_> = visible.into_iter().take(MAX_PUBLISHED_TABS).collect();
    let active = snapshot
        .active
        .filter(|id| shown.iter().any(|tab| tab.id() == *id));
    let publication = WindowPublicationBrowserTabs::try_new(shown, extra + unsent, active)
        .map_err(|_| "browser_unavailable")?;
    let body = BrowserAnswer::Json(publication_json(&publication));
    record.policies = policies;
    record.outcome = BrowserReadAuditOutcome::Delivered;
    note(ports.audit, record).await?;
    Ok(body)
}

struct Asked {
    tab: TabId,
    site: PublishedSite,
    revision: u64,
    document: Option<DocumentToken>,
    shape: ReadShape,
    request: RequestId,
}

fn parse_read_args(
    arguments: &Value,
    call: &str,
) -> Result<(TabId, Option<DocumentToken>, ReadShape, RequestId), &'static str> {
    let tab = arguments
        .get("tab")
        .and_then(Value::as_str)
        .ok_or("invalid_request")?;
    let tab = TabId::parse(tab).map_err(|_| "invalid_request")?;
    let document = match arguments.get("document").and_then(Value::as_str) {
        Some(text) => Some(DocumentToken::parse(text).map_err(|_| "invalid_request")?),
        None => None,
    };
    let shape = match arguments.get("shape").and_then(Value::as_str) {
        None | Some("page") => ReadShape::Page,
        Some("diff") => ReadShape::Diff,
        Some(_) => return Err("invalid_request"),
    };
    let request = request_of(call, arguments.get("requestId").and_then(Value::as_str))?;
    Ok((tab, document, shape, request))
}

async fn prepare(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    tool: &str,
    arguments: &Value,
    _shot: bool,
) -> Result<(BrowserReadAuditRecord, Asked), &'static str> {
    let (tab, document, shape, request) = parse_read_args(arguments, &turn.call)?;
    let mut record = blank(turn, tool, Some(tab.to_string()));
    note(ports.audit, record.clone()).await?;
    if turn.principal != RulePrincipal::Owner {
        return Err(refuse(ports.audit, record, "browser_forbidden")
            .await
            .unwrap_err());
    }
    let request_line = describe_request(&turn.call).map_err(|_| "invalid_request")?;
    let line = match ports.bridge.exchange(request_line).await {
        Ok(line) => line,
        Err(()) => {
            return Err(refuse(ports.audit, record, "browser_unavailable")
                .await
                .unwrap_err())
        }
    };
    let snapshot = match accept_describe(&line, &turn.call) {
        Ok(snapshot) => snapshot,
        Err(_) => {
            return Err(refuse(ports.audit, record, "browser_unavailable")
                .await
                .unwrap_err())
        }
    };
    if agent_access(snapshot.access) == AgentAccess::Off {
        return Err(refuse(ports.audit, record, "browser_off")
            .await
            .unwrap_err());
    }
    let Some(found) = snapshot.tabs.iter().find(|candidate| candidate.id == tab) else {
        return Err(refuse(ports.audit, record, "unknown_tab")
            .await
            .unwrap_err());
    };
    let Some(site) = found.site.clone() else {
        return Err(refuse(ports.audit, record, "unknown_tab")
            .await
            .unwrap_err());
    };
    let Some(host) = site.grant_host().map(str::to_owned) else {
        return Err(refuse(ports.audit, record, "host_denied")
            .await
            .unwrap_err());
    };
    let allowed = allowed_sites(&snapshot.allowed_hosts);
    if !allowed.iter().any(|site| site.as_str() == host) {
        return Err(refuse(ports.audit, record, "host_denied")
            .await
            .unwrap_err());
    }
    let access = agent_access(snapshot.access);
    let grant = match grant_for(
        ports,
        turn,
        tool,
        &host,
        access,
        &allowed,
        snapshot.revision,
    ) {
        Ok(grant) => grant,
        Err(BridgeRefusal::AwaitingReview) => {
            return Err(refuse(ports.audit, record, "awaiting_review")
                .await
                .unwrap_err())
        }
        Err(BridgeRefusal::DeniedByRule { .. }) => {
            return Err(refuse(ports.audit, record, "host_denied")
                .await
                .unwrap_err())
        }
        Err(BridgeRefusal::UseRefused { .. }) => {
            return Err(refuse(ports.audit, record, "host_denied")
                .await
                .unwrap_err())
        }
        Err(_) => {
            return Err(refuse(ports.audit, record, "browser_forbidden")
                .await
                .unwrap_err())
        }
    };
    record.site = Some(site.as_str().to_owned());
    record.policies = grant.record().use_rules().to_vec();
    Ok((
        record,
        Asked {
            tab,
            site,
            revision: snapshot.revision,
            document,
            shape,
            request,
        },
    ))
}

fn ask_of(_turn: &BrowserTurn, asked: &Asked) -> Result<HostAsk, &'static str> {
    let (now_ns, deadline_ns) = moments();
    Ok(HostAsk {
        id: message_of(&asked.request)?,
        tab: asked.tab,
        document: asked.document,
        shape: asked.shape,
        request: asked.request.clone(),
        revision: asked.revision,
        now_ns,
        deadline_ns,
        site: asked.site.clone(),
    })
}

async fn read_page(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    arguments: &Value,
) -> Result<BrowserAnswer, &'static str> {
    let (mut record, asked) =
        prepare(ports, turn, BrowserTool::Read.name(), arguments, false).await?;
    let ask = match ask_of(turn, &asked) {
        Ok(ask) => ask,
        Err(code) => return refuse(ports.audit, record, code).await,
    };
    let request = match read_request(&ask) {
        Ok(request) => request,
        Err(_) => return refuse(ports.audit, record, "invalid_request").await,
    };
    let line = match ports.bridge.exchange(request).await {
        Ok(line) => line,
        Err(()) => return refuse(ports.audit, record, "browser_unavailable").await,
    };
    let accepted = match accept_read(&line, ask.id.as_str(), &asked.request) {
        Ok(accepted) => accepted,
        Err(_) => return refuse(ports.audit, record, "browser_unavailable").await,
    };
    let body = match accepted {
        nessa_browser_contracts::WireRead::Delivered { site, body, .. } => {
            let Some(site) = site else {
                return refuse(ports.audit, record, "site_changed").await;
            };
            if !site.same_origin(&asked.site) {
                return refuse(ports.audit, record, "site_changed").await;
            }
            BrowserAnswer::Json(read_json(&site, &body))
        }
        nessa_browser_contracts::WireRead::Refused { code, .. } => {
            return refuse(ports.audit, record, agent_code(&code)).await;
        }
        nessa_browser_contracts::WireRead::Unconfirmed { .. } => {
            record.outcome = BrowserReadAuditOutcome::Unconfirmed {
                code: "unconfirmed".to_owned(),
            };
            note(ports.audit, record).await?;
            return Err("unconfirmed");
        }
    };
    record.outcome = BrowserReadAuditOutcome::Delivered;
    note(ports.audit, record).await?;
    Ok(body)
}

async fn shoot(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    arguments: &Value,
) -> Result<BrowserAnswer, &'static str> {
    let (mut record, asked) =
        prepare(ports, turn, BrowserTool::Screenshot.name(), arguments, true).await?;
    let ask = match ask_of(turn, &asked) {
        Ok(ask) => ask,
        Err(code) => return refuse(ports.audit, record, code).await,
    };
    let request = match screenshot_request(&ask) {
        Ok(request) => request,
        Err(_) => return refuse(ports.audit, record, "invalid_request").await,
    };
    let line = match ports.bridge.exchange(request).await {
        Ok(line) => line,
        Err(()) => return refuse(ports.audit, record, "browser_unavailable").await,
    };
    let accepted = match accept_shot(&line, ask.id.as_str(), &asked.request) {
        Ok(accepted) => accepted,
        Err(_) => return refuse(ports.audit, record, "image_rejected").await,
    };
    let body = match accepted {
        nessa_browser_contracts::ShotWire::Delivered { image, .. } => BrowserAnswer::Image {
            mime: image.mime(),
            bytes: image.image().bytes().to_vec(),
        },
        nessa_browser_contracts::ShotWire::Refused { code, .. } => {
            return refuse(ports.audit, record, agent_code(&code)).await;
        }
        nessa_browser_contracts::ShotWire::Unconfirmed { .. } => {
            record.outcome = BrowserReadAuditOutcome::Unconfirmed {
                code: "unconfirmed".to_owned(),
            };
            note(ports.audit, record).await?;
            return Err("unconfirmed");
        }
    };
    record.outcome = BrowserReadAuditOutcome::Delivered;
    note(ports.audit, record).await?;
    Ok(body)
}

/// Run one browser read tool. `arguments` is the tool object. A URL argument is rejected.
pub async fn perform_browser_tool(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    tool: &str,
    arguments: Value,
) -> Result<BrowserAnswer, &'static str> {
    if arguments
        .as_object()
        .is_some_and(|object| object.contains_key("url"))
    {
        return Err("invalid_request");
    }
    match tool {
        name if name == BrowserTool::Tabs.name() => {
            if arguments
                .as_object()
                .is_some_and(|object| !object.is_empty())
            {
                return Err("invalid_request");
            }
            list_tabs(ports, turn).await
        }
        name if name == BrowserTool::Read.name() => read_page(ports, turn, &arguments).await,
        name if name == BrowserTool::Screenshot.name() => shoot(ports, turn, &arguments).await,
        _ => Err("unknown_tool"),
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/browser_reads.rs"]
mod tests;
