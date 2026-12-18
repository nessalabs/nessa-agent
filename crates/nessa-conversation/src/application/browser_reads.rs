use async_trait::async_trait;
use nessa_browser_contracts::{
    accept_describe, accept_read, accept_shot, describe_request, read_request, screenshot_request,
    AcceptedDescribe, AgentAccessMode, DocumentToken, HostAsk, PublishedSite, ReadResult,
    ReadShape, RequestId, TabId, TabSummary, WindowPublicationBrowserTabs, MAX_PUBLISHED_TABS,
};
use nessa_sdk::application::agent_execution::permissions::{
    ActionContext, PermissionCaller, PermissionRules, RememberError, RememberRequest,
};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;
use nessa_sdk::domain::agent_execution::permissions::PermissionEffect;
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

pub struct BrowserTurn {
    pub principal: RulePrincipal,
    pub mode: ChatAccess,
    pub workspace: String,
    pub source: String,
    pub gateway_local: bool,
    pub initiator: GrantInitiator,
    pub caller: ConversationCaller,
    pub conversation: ConversationId,
    pub execution: String,
    pub call: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BrowserAnswer {
    Json(Value),
    Image { mime: &'static str, bytes: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserReadAuditOutcome {
    Requested,
    ReviewAsked {
        sites: Vec<String>,
    },
    Reviewed {
        choice: ReviewChoice,
        cause: Option<&'static str>,
        answerer: Option<AuditedAnswerer>,
        rule: Option<Result<(), &'static str>>,
    },
    Delivered,
    Refused {
        code: String,
    },
    Unconfirmed {
        code: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewChoice {
    Allowed,
    AllowedAlways,
    Denied,
    Ended,
    NotShown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditedAnswerer {
    pub principal: String,
    pub surface: String,
    pub request: String,
    pub owner: bool,
}

impl ReviewChoice {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::AllowedAlways => "allowed_always",
            Self::Denied => "denied",
            Self::Ended => "ended",
            Self::NotShown => "not_shown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserReadAuditRecord {
    pub operation_id: String,
    pub caller: ConversationCaller,
    pub conversation: ConversationId,
    pub execution: String,
    pub call: String,
    pub tool: String,
    pub tab: Option<String>,
    pub site: Option<String>,
    pub policies: Vec<String>,
    pub outcome: BrowserReadAuditOutcome,
}

pub trait BrowserReadAudit: Send + Sync {
    fn record(&self, record: BrowserReadAuditRecord) -> ConversationFuture<'_, ()>;
}

#[async_trait]
pub trait BrowserReadBridge: Send + Sync {
    async fn exchange(&self, request: String) -> Result<String, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadReviewShown {
    pub tool: &'static str,
    pub tab: Option<String>,
    pub sites: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardAnswerer {
    pub by: ActionContext,
    pub owner: bool,
}

impl CardAnswerer {
    pub fn principal(&self) -> RulePrincipal {
        if self.owner {
            RulePrincipal::Owner
        } else {
            RulePrincipal::Grant
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserCardAnswer {
    Allow { by: CardAnswerer },
    AllowSite { by: CardAnswerer },
    Deny { by: CardAnswerer },
    Ended { cause: &'static str },
    NotShown { cause: &'static str },
}

#[async_trait]
pub trait BrowserReadReview: Send + Sync {
    async fn ask(&self, turn: &BrowserTurn, shown: ReadReviewShown) -> BrowserCardAnswer;

    fn stopped(&self) -> bool;
}

pub struct BrowserPorts<'a> {
    pub bridge: &'a dyn BrowserReadBridge,
    pub audit: &'a dyn BrowserReadAudit,
    pub policy: &'a dyn BrowserPolicyEvaluator,
    pub rules: &'a dyn PermissionRules,
    pub review: &'a dyn BrowserReadReview,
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
        "incognito" => "incognito",
        _ => "browser_refused",
    }
}

fn facts<'a>(
    turn: &'a BrowserTurn,
    principal: RulePrincipal,
    host: &'a str,
    access: AgentAccess,
    allowed: &'a [Site],
    revision: u64,
) -> BrowserFacts<'a> {
    BrowserFacts {
        principal,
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

struct Located {
    site: PublishedSite,
    host: String,
    allowed: Vec<Site>,
    access: AgentAccess,
    revision: u64,
}

fn stamp(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    tool: &str,
    at: &Located,
) -> Result<crate::domain::BrowserBridgeGrant, BridgeRefusal> {
    open_browser_bridge(
        ports.policy,
        ports.rules,
        OpenBrowserBridge {
            facts: facts(
                turn,
                turn.principal,
                &at.host,
                at.access,
                &at.allowed,
                at.revision,
            ),
            tool,
            initiator: &turn.initiator,
        },
    )
}

fn recheck(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    principal: RulePrincipal,
    grant: &crate::domain::BrowserBridgeGrant,
    at: &Located,
) -> Result<(), BridgeRefusal> {
    recheck_browser_send(
        grant,
        ports.policy,
        ports.rules,
        BrowserSend {
            facts: facts(
                turn,
                principal,
                &at.host,
                at.access,
                &at.allowed,
                at.revision,
            ),
        },
    )
}

fn grant_code(refusal: &BridgeRefusal) -> &'static str {
    match refusal {
        BridgeRefusal::AwaitingReview => "awaiting_review",
        BridgeRefusal::DeniedByRule { .. } | BridgeRefusal::UseRefused { .. } => "host_denied",
        BridgeRefusal::StaleRevision => "stale_revision",
        BridgeRefusal::OtherSite => "site_changed",
        BridgeRefusal::ModeNoLongerFull => "mode_changed",
        BridgeRefusal::RuleNoLongerMatches => "rule_revoked",
        BridgeRefusal::Unavailable => "browser_unavailable",
        BridgeRefusal::InvalidSite | BridgeRefusal::NotABrowserTool => "browser_forbidden",
    }
}

fn remember_site(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    host: &str,
    answerer: &CardAnswerer,
) -> Result<(), &'static str> {
    let execution = ExecutionId::new(turn.execution.clone()).map_err(|_| "no_execution")?;
    let conversation = turn.conversation.to_string();
    ports
        .rules
        .remember(RememberRequest {
            workspace: &turn.workspace,
            source: &turn.source,
            tool: BrowserTool::Read.rule_tool(),
            site: Some(host),
            effect: PermissionEffect::Allow,
            granted_by: &answerer.by,
            caller: match answerer.principal() {
                RulePrincipal::Owner => PermissionCaller::Owner,
                RulePrincipal::Grant => PermissionCaller::Grant,
            },
            execution_id: &execution,
            conversation_id: &conversation,
        })
        .map(|_| ())
        .map_err(|error| match error {
            RememberError::Refused => "refused",
            RememberError::Unavailable => "unavailable",
        })
}

async fn review(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    record: &BrowserReadAuditRecord,
    shown: ReadReviewShown,
    host: Option<&str>,
) -> Result<RulePrincipal, &'static str> {
    let mut asked = record.clone();
    asked.outcome = BrowserReadAuditOutcome::ReviewAsked {
        sites: shown.sites.clone(),
    };
    note(ports.audit, asked).await?;
    let answer = ports.review.ask(turn, shown).await;
    let (choice, cause, by, rule) = match &answer {
        BrowserCardAnswer::Allow { by } => (ReviewChoice::Allowed, None, Some(by), None),
        BrowserCardAnswer::AllowSite { by } => match host {
            Some(host) => (
                ReviewChoice::AllowedAlways,
                None,
                Some(by),
                Some(remember_site(ports, turn, host, by)),
            ),
            None => (ReviewChoice::Allowed, None, Some(by), None),
        },
        BrowserCardAnswer::Deny { by } => (ReviewChoice::Denied, None, Some(by), None),
        BrowserCardAnswer::Ended { cause } => (ReviewChoice::Ended, Some(*cause), None, None),
        BrowserCardAnswer::NotShown { cause } => (ReviewChoice::NotShown, Some(*cause), None, None),
    };
    let mut answered = record.clone();
    answered.outcome = BrowserReadAuditOutcome::Reviewed {
        choice,
        cause,
        answerer: by.map(|by| AuditedAnswerer {
            principal: by.by.principal_id().to_owned(),
            surface: by.by.surface_id().to_owned(),
            request: by.by.request_id().to_owned(),
            owner: by.owner,
        }),
        rule,
    };
    note(ports.audit, answered).await?;
    if ports.review.stopped() {
        return Err("stopped");
    }
    match choice {
        ReviewChoice::Allowed | ReviewChoice::AllowedAlways => {
            by.map(CardAnswerer::principal).ok_or("review_ended")
        }
        ReviewChoice::Denied => Err("denied"),
        ReviewChoice::Ended => Err("review_ended"),
        ReviewChoice::NotShown => Err("review_unavailable"),
    }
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

struct Listing {
    visible: Vec<TabSummary>,
    policies: Vec<String>,
    pending: Vec<(String, crate::domain::BrowserBridgeGrant)>,
    held_refusal: Option<&'static str>,
}

fn listing(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    snapshot: &AcceptedDescribe,
    held: &[(String, crate::domain::BrowserBridgeGrant)],
    answerer: RulePrincipal,
) -> Listing {
    let allowed = allowed_sites(&snapshot.allowed_hosts);
    let access = agent_access(snapshot.access);
    let show_blank = full_reads(ports, turn);
    let mut out = Listing {
        visible: Vec::new(),
        policies: Vec::new(),
        pending: Vec::new(),
        held_refusal: None,
    };
    for tab in &snapshot.tabs {
        let Some(site) = tab.site.as_ref() else {
            if show_blank {
                if let Ok(summary) = TabSummary::new(tab.id, &tab.title, None) {
                    out.visible.push(summary);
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
        let at = Located {
            site: site.clone(),
            host: host.to_owned(),
            allowed: allowed.clone(),
            access,
            revision: snapshot.revision,
        };
        let Ok(mut grant) = stamp(ports, turn, BrowserTool::Tabs.name(), &at) else {
            continue;
        };
        let mut principal = turn.principal;
        let answered_here = matches!(grant.basis(), crate::domain::GrantBasis::Review);
        if answered_here {
            principal = answerer;
            match held.iter().find(|(answered, _)| answered == host) {
                Some((_, answered)) => grant = answered.clone(),
                None => {
                    if !out.pending.iter().any(|(pending, _)| pending == host) {
                        out.pending.push((host.to_owned(), grant));
                    }
                    continue;
                }
            }
        }
        if let Err(refusal) = recheck(ports, turn, principal, &grant, &at) {
            if answered_here && out.held_refusal.is_none() {
                out.held_refusal = Some(grant_code(&refusal));
            }
            continue;
        }
        for rule in grant.record().use_rules() {
            if !out.policies.contains(rule) && out.policies.len() < 8 {
                out.policies.push(rule.clone());
            }
        }
        if let Ok(summary) = TabSummary::new(tab.id, &tab.title, Some(site.clone())) {
            out.visible.push(summary);
        }
    }
    out
}

async fn describe(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
) -> Result<AcceptedDescribe, &'static str> {
    let request = describe_request(&turn.call).map_err(|_| "invalid_request")?;
    let line = ports
        .bridge
        .exchange(request)
        .await
        .map_err(|()| "browser_unavailable")?;
    let snapshot = accept_describe(&line, &turn.call).map_err(|_| "browser_unavailable")?;
    if agent_access(snapshot.access) == AgentAccess::Off {
        return Err("browser_off");
    }
    Ok(snapshot)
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
    let mut snapshot = match describe(ports, turn).await {
        Ok(snapshot) => snapshot,
        Err(code) => return refuse(ports.audit, record, code).await,
    };
    let mut found = listing(ports, turn, &snapshot, &[], turn.principal);
    if !found.pending.is_empty() {
        let shown = ReadReviewShown {
            tool: BrowserTool::Tabs.name(),
            tab: None,
            sites: found.pending.iter().map(|(host, _)| host.clone()).collect(),
        };
        let answered = review(ports, turn, &record, shown, None).await;
        if answered == Err("audit_failed") {
            return Err("audit_failed");
        }
        let held: Vec<_> = match answered {
            Ok(_) => std::mem::take(&mut found.pending)
                .into_iter()
                .filter_map(|(host, grant)| grant.answer().ok().map(|grant| (host, grant)))
                .collect(),
            Err(_) => Vec::new(),
        };
        snapshot = match describe(ports, turn).await {
            Ok(snapshot) => snapshot,
            Err(code) => return refuse(ports.audit, record, code).await,
        };
        let answerer = answered.as_ref().copied().unwrap_or(turn.principal);
        found = listing(ports, turn, &snapshot, &held, answerer);
        let failed = answered.err().or(found.held_refusal);
        if let Some(code) = failed {
            if found.visible.is_empty() {
                return refuse(ports.audit, record, code).await;
            }
        }
    }
    if ports.review.stopped() {
        return refuse(ports.audit, record, "stopped").await;
    }
    let visible = found.visible;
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
    record.policies = found.policies;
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

async fn locate(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    tab: TabId,
) -> Result<Located, &'static str> {
    let snapshot = describe(ports, turn).await?;
    let access = agent_access(snapshot.access);
    let found = snapshot
        .tabs
        .iter()
        .find(|candidate| candidate.id == tab)
        .ok_or("unknown_tab")?;
    let site = found.site.clone().ok_or("unknown_tab")?;
    let host = site.grant_host().map(str::to_owned).ok_or("host_denied")?;
    let allowed = allowed_sites(&snapshot.allowed_hosts);
    if !allowed.iter().any(|site| site.as_str() == host) {
        return Err("host_denied");
    }
    Ok(Located {
        site,
        host,
        allowed,
        access,
        revision: snapshot.revision,
    })
}

async fn prepare(
    ports: &BrowserPorts<'_>,
    turn: &BrowserTurn,
    tool: &'static str,
    arguments: &Value,
) -> Result<(BrowserReadAuditRecord, Asked), &'static str> {
    let (tab, document, shape, request) = parse_read_args(arguments, &turn.call)?;
    let mut record = blank(turn, tool, Some(tab.to_string()));
    note(ports.audit, record.clone()).await?;
    if turn.principal != RulePrincipal::Owner {
        return Err(refuse(ports.audit, record, "browser_forbidden")
            .await
            .unwrap_err());
    }
    let at = match locate(ports, turn, tab).await {
        Ok(at) => at,
        Err(code) => return Err(refuse(ports.audit, record, code).await.unwrap_err()),
    };
    let grant = match stamp(ports, turn, tool, &at) {
        Ok(grant) => grant,
        Err(refusal) => {
            return Err(refuse(ports.audit, record, grant_code(&refusal))
                .await
                .unwrap_err())
        }
    };
    record.site = Some(at.site.as_str().to_owned());
    let (grant, at, principal) = if matches!(grant.basis(), crate::domain::GrantBasis::Review) {
        let shown = ReadReviewShown {
            tool,
            tab: Some(tab.to_string()),
            sites: vec![at.host.clone()],
        };
        let answerer = match review(ports, turn, &record, shown, Some(&at.host)).await {
            Ok(answerer) => answerer,
            Err(code) => return Err(refuse(ports.audit, record, code).await.unwrap_err()),
        };
        let Ok(answered) = grant.answer() else {
            return Err(refuse(ports.audit, record, "browser_forbidden")
                .await
                .unwrap_err());
        };
        let fresh = match locate(ports, turn, tab).await {
            Ok(fresh) => fresh,
            Err(code) => return Err(refuse(ports.audit, record, code).await.unwrap_err()),
        };
        (answered, fresh, answerer)
    } else {
        (grant, at, turn.principal)
    };
    if let Err(refusal) = recheck(ports, turn, principal, &grant, &at) {
        return Err(refuse(ports.audit, record, grant_code(&refusal))
            .await
            .unwrap_err());
    }
    if ports.review.stopped() {
        return Err(refuse(ports.audit, record, "stopped").await.unwrap_err());
    }
    record.site = Some(at.site.as_str().to_owned());
    record.policies = grant.record().use_rules().to_vec();
    Ok((
        record,
        Asked {
            tab,
            site: at.site,
            revision: at.revision,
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
    let (mut record, asked) = prepare(ports, turn, BrowserTool::Read.name(), arguments).await?;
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
        prepare(ports, turn, BrowserTool::Screenshot.name(), arguments).await?;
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
