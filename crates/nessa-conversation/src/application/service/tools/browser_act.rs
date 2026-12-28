use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::permissions::PermissionRules;
use nessa_auth_ports::domain::PrincipalId;
use nessa_browser_contracts::bridge::{
    accept_navigate, accept_policy, accept_view, act_request, navigate_request, policy_request,
    view_request, ActAsk, ActBatch, ActReport, Begin, EffectKind, EffectOutcome, EffectPage,
    EffectRequest, EffectSession, NavigateAsk, NavigateReport, Navigated, PageFault, PolicyReport,
    RecordingPage, TabActivitySink,
};
use nessa_browser_contracts::identity::{
    Deadline, DocumentToken, PolicyRevision, RequestId, TabId,
};
use nessa_browser_contracts::lifecycle::TabResidency;
use nessa_browser_contracts::page::{PageUrl, PublishedSite};
use nessa_browser_contracts::AgentAccessMode;
use nessa_session_view::view::ConversationBrowserAsk;
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};

use super::super::sending::running::running_turn;
use super::super::ConversationService;
use super::browser_card::{ask_browser_card, browser_tool, shown_steps, BrowserCard};
use super::browser_reads::StoredChatAccess;
use crate::application::app_reviews::{ReviewAsk, APP_REVIEW_DEADLINE};
use crate::application::RulePrincipal;
use crate::application::{
    answer_word, audit_record, audited_answerer, remember_browser_site, with_asked, AuditedBasis,
    BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, BrowserCardAnswer, BrowserFailed,
    ChatAccessNow, ConversationCaller, ReviewChoice, RuleScope,
};
use crate::application::{
    load_conversation, open_browser_bridge, recheck_browser_send, BrowserFacts,
    BrowserPolicyEvaluator, BrowserSend, OpenBrowserBridge,
};
use crate::domain::{AgentAccess, BrowserTool, GrantBasis, GrantInitiator, Site};
use crate::timer::{clock, Moment};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserAgentSignal {
    pub tab: String,
    pub active: bool,
    pub reset: bool,
    pub tabs: Vec<String>,
}

pub struct BrowserAgentFeed {
    receiver: broadcast::Receiver<BrowserAgentSignal>,
    acts: Arc<BrowserActs>,
}

impl BrowserAgentFeed {
    pub async fn recv(&mut self) -> Result<BrowserAgentSignal, broadcast::error::RecvError> {
        self.receiver.recv().await
    }

    pub fn snapshot(&self) -> Vec<BrowserAgentSignal> {
        vec![BrowserAgentSignal {
            tab: String::new(),
            active: false,
            reset: true,
            tabs: self.acts.active_tabs(),
        }]
    }
}

#[derive(Clone, Debug)]
pub struct BrowserSiteSet {
    pub access: AgentAccess,
    pub gateway_local: bool,
    pub allowed: Vec<Site>,
    pub revision: u64,
}

impl Default for BrowserSiteSet {
    fn default() -> Self {
        Self {
            access: AgentAccess::On,
            gateway_local: true,
            allowed: Vec::new(),
            revision: 0,
        }
    }
}

struct SignalSink {
    events: broadcast::Sender<BrowserAgentSignal>,
}

impl TabActivitySink for SignalSink {
    fn set(&self, tab: TabId, active: bool) {
        let _ = self.events.send(BrowserAgentSignal {
            tab: tab.to_string(),
            active,
            reset: false,
            tabs: Vec::new(),
        });
    }
}

pub enum EffectLinkFault {
    Before,
    After,
}

pub trait EffectLink: Send + Sync {
    fn exchange(&self, request: String) -> Result<String, EffectLinkFault>;
}

enum HostPage {
    Record(RecordingPage),
    Desktop(Box<DesktopPage>),
}

struct DesktopPage {
    link: Arc<dyn EffectLink>,
    applied: std::cell::Cell<PolicyRevision>,
    runs: std::cell::Cell<u32>,
    site: std::cell::RefCell<Option<PublishedSite>>,
    armed: std::cell::RefCell<Option<ArmedEffect>>,
}

#[derive(Clone)]
struct ArmedEffect {
    id: String,
    request: RequestId,
    document: DocumentToken,
    revision: u64,
    site: PublishedSite,
}

pub struct BrowserActs {
    session: Arc<Mutex<EffectSession<HostPage>>>,
    policy: Arc<dyn BrowserPolicyEvaluator>,
    rules: Arc<dyn PermissionRules>,
    sites: Mutex<BrowserSiteSet>,
    audit: Arc<dyn BrowserAudit>,
    budget: Mutex<Duration>,
    clock: Arc<dyn ActClock>,
    events: broadcast::Sender<BrowserAgentSignal>,
    link: Option<Arc<dyn EffectLink>>,
}

pub trait ActClock: Send + Sync {
    fn now(&self) -> Moment;
}

pub struct RuntimeActClock {
    origin: clock::Instant,
}

impl RuntimeActClock {
    pub fn new() -> Self {
        Self {
            origin: clock::now(),
        }
    }
}

impl ActClock for RuntimeActClock {
    fn now(&self) -> Moment {
        Moment::from_origin(clock::now().saturating_duration_since(self.origin))
    }
}

pub struct BrowserRequest {
    pub tool: BrowserTool,
    pub site: String,
    pub tab: TabId,
    pub document: DocumentToken,
    pub request: RequestId,
    pub url: Option<PageUrl>,
    pub batch: Option<ActBatch>,
}

struct BrowserEffect {
    pub tool: BrowserTool,
    pub site: String,
    pub tab: TabId,
    pub document: DocumentToken,
    pub request: RequestId,
    pub url: Option<PageUrl>,
    pub batch: Option<ActBatch>,
    pub principal: RulePrincipal,
    pub workspace: String,
    pub source: String,
    pub initiator: GrantInitiator,
    pub caller: ConversationCaller,
    pub conversation: ConversationId,
    pub execution: String,
    pub call: String,
}

struct Flight {
    request: RequestId,
    kind: EffectKind,
    entered: bool,
    closed: bool,
    asked: Option<&'static str>,
}

struct FlightGuard {
    session: Arc<Mutex<EffectSession<HostPage>>>,
    flight: Flight,
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        if self.flight.closed {
            return;
        }
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .abandon(&self.flight.request, self.flight.kind, self.flight.entered);
    }
}

impl DesktopPage {
    fn new(link: Arc<dyn EffectLink>) -> Self {
        Self {
            link,
            applied: std::cell::Cell::new(PolicyRevision::new(0)),
            runs: std::cell::Cell::new(0),
            site: std::cell::RefCell::new(None),
            armed: std::cell::RefCell::new(None),
        }
    }
}

impl HostPage {
    fn set_applied(&mut self, revision: PolicyRevision) {
        match self {
            Self::Record(page) => page.set_applied(revision),
            Self::Desktop(page) => page.applied.set(revision),
        }
    }

    #[cfg(test)]
    fn insert(&mut self, tab: TabId, document: DocumentToken) {
        if let Self::Record(page) = self {
            page.insert(tab, document);
        }
    }

    #[cfg(test)]
    fn lose_next(&mut self, fault: PageFault) {
        if let Self::Record(page) = self {
            page.lose_next(fault);
        }
    }

    fn arm(&mut self, armed: ArmedEffect) {
        if let Self::Desktop(page) = self {
            *page.armed.borrow_mut() = Some(armed);
        }
    }

    fn last_site(&self) -> Option<PublishedSite> {
        match self {
            Self::Record(_) => None,
            Self::Desktop(page) => page.site.borrow().clone(),
        }
    }
}

impl EffectPage for HostPage {
    fn view(&self, tab: TabId) -> Option<nessa_browser_contracts::TabView> {
        match self {
            Self::Record(page) => page.view(tab),
            Self::Desktop(page) => page.view(tab),
        }
    }

    fn applied(&self) -> PolicyRevision {
        match self {
            Self::Record(page) => page.applied(),
            Self::Desktop(page) => page.applied.get(),
        }
    }

    fn navigate(&mut self, tab: TabId, url: &PageUrl) -> Result<Navigated, PageFault> {
        match self {
            Self::Record(page) => page.navigate(tab, url),
            Self::Desktop(page) => page.navigate(tab, url),
        }
    }

    fn act(
        &mut self,
        tab: TabId,
        batch: &ActBatch,
    ) -> Result<nessa_browser_contracts::Acted, PageFault> {
        match self {
            Self::Record(page) => page.act(tab, batch),
            Self::Desktop(page) => page.act(tab, batch),
        }
    }

    fn runs(&self) -> u32 {
        match self {
            Self::Record(page) => page.runs(),
            Self::Desktop(page) => page.runs.get(),
        }
    }
}

impl DesktopPage {
    fn view(&self, tab: TabId) -> Option<nessa_browser_contracts::TabView> {
        let id = effect_message("view", &tab.to_string());
        let request = view_request(&id, tab).ok()?;
        let line = self.link.exchange(request).ok()?;
        let report = accept_view(&line, &id).ok()?;
        self.applied.set(PolicyRevision::new(report.revision));
        *self.site.borrow_mut() = report.site;
        report
            .view
            .filter(|view| view.residency == TabResidency::Live)
    }

    fn navigate(&self, tab: TabId, url: &PageUrl) -> Result<Navigated, PageFault> {
        let armed = self.armed.borrow().clone().ok_or(PageFault::Before)?;
        let ask = NavigateAsk {
            id: armed.id.clone(),
            tab,
            url: url.clone(),
            request: armed.request.clone(),
            document: armed.document,
            revision: armed.revision,
        };
        let request = navigate_request(&ask).map_err(|_| PageFault::Before)?;
        let line = self.link.exchange(request)?;
        let report =
            accept_navigate(&line, &armed.id, &armed.request).map_err(|_| PageFault::After)?;
        match report {
            NavigateReport::Loaded {
                tab,
                document,
                site,
            } => {
                self.runs.set(self.runs.get().saturating_add(1));
                Ok(Navigated::new(tab, document, site))
            }
            NavigateReport::Refused { .. } => Err(PageFault::Before),
            NavigateReport::Unconfirmed { ran: false } => Err(PageFault::Before),
            NavigateReport::Unconfirmed { ran: true } => Err(PageFault::After),
        }
    }

    fn act(
        &self,
        tab: TabId,
        batch: &ActBatch,
    ) -> Result<nessa_browser_contracts::Acted, PageFault> {
        let _ = tab;
        let armed = self.armed.borrow().clone().ok_or(PageFault::Before)?;
        let ask = ActAsk {
            id: armed.id,
            tab,
            request: armed.request.clone(),
            document: armed.document,
            revision: armed.revision,
            site: armed.site,
            batch: batch.clone(),
        };
        let request = act_request(&ask).map_err(|_| PageFault::Before)?;
        let line = self.link.exchange(request)?;
        let report = nessa_browser_contracts::accept_act(&line, &ask.id, &armed.request)
            .map_err(|_| PageFault::After)?;
        match report {
            ActReport::Done { steps } => {
                self.runs.set(self.runs.get().saturating_add(1));
                Ok(nessa_browser_contracts::Acted::new(steps, None))
            }
            ActReport::Refused { .. } => Err(PageFault::Before),
            ActReport::Unconfirmed { ran: false } => Err(PageFault::Before),
            ActReport::Unconfirmed { ran: true } => Err(PageFault::After),
        }
    }
}

impl From<EffectLinkFault> for PageFault {
    fn from(fault: EffectLinkFault) -> Self {
        match fault {
            EffectLinkFault::Before => PageFault::Before,
            EffectLinkFault::After => PageFault::After,
        }
    }
}

fn effect_message(prefix: &str, rest: &str) -> String {
    let mut text = format!("{prefix}-{rest}");
    text.retain(|character| character.is_ascii_graphic() && character != '"' && character != '\\');
    if text.is_empty() {
        text = prefix.to_owned();
    }
    text.truncate(64);
    text
}

impl BrowserActs {
    pub fn new(
        policy: Arc<dyn BrowserPolicyEvaluator>,
        rules: Arc<dyn PermissionRules>,
        clock: Arc<dyn ActClock>,
        audit: Arc<dyn BrowserAudit>,
    ) -> Self {
        let (events, _) = broadcast::channel(64);
        let sink = Arc::new(SignalSink {
            events: events.clone(),
        });
        Self {
            session: Arc::new(Mutex::new(EffectSession::new(
                HostPage::Record(RecordingPage::new(PolicyRevision::new(0))),
                sink,
            ))),
            policy,
            rules,
            sites: Mutex::new(BrowserSiteSet::default()),
            audit,
            budget: Mutex::new(APP_REVIEW_DEADLINE),
            clock,
            events,
            link: None,
        }
    }

    pub fn connected(
        policy: Arc<dyn BrowserPolicyEvaluator>,
        rules: Arc<dyn PermissionRules>,
        clock: Arc<dyn ActClock>,
        audit: Arc<dyn BrowserAudit>,
        link: Arc<dyn EffectLink>,
    ) -> Self {
        let mut host = Self::new(policy, rules, clock, audit);
        let (events, _) = broadcast::channel(64);
        let sink = Arc::new(SignalSink {
            events: events.clone(),
        });
        host.events = events;
        host.session = Arc::new(Mutex::new(EffectSession::new(
            HostPage::Desktop(Box::new(DesktopPage::new(Arc::clone(&link)))),
            sink,
        )));
        host.link = Some(link);
        host
    }

    #[cfg(test)]
    pub fn set_sites(&self, sites: BrowserSiteSet) {
        let revision = PolicyRevision::new(sites.revision);
        *self
            .sites
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = sites;
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .set_applied(revision);
    }

    #[cfg(test)]
    pub fn insert_tab(&self, tab: TabId, document: DocumentToken) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .insert(tab, document);
    }

    #[cfg(test)]
    pub fn lose_next(&self, fault: nessa_browser_contracts::bridge::PageFault) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .lose_next(fault);
    }

    #[cfg(test)]
    pub fn set_budget(&self, budget: Duration) {
        *self
            .budget
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = budget;
    }

    #[cfg(test)]
    pub fn runs(&self) -> u32 {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .runs()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BrowserAgentSignal> {
        self.events.subscribe()
    }

    pub fn active_tabs(&self) -> Vec<String> {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .active_tabs()
            .into_iter()
            .map(|tab| tab.to_string())
            .collect()
    }

    async fn perform(
        &self,
        effect: BrowserEffect,
        access: &dyn ChatAccessNow,
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = BrowserCardAnswer>,
    ) -> Result<Value, BrowserFailed> {
        let Some(kind) = kind_of(effect.tool) else {
            return Err(self
                .refuse_unreserved(&effect, "invalid_request")
                .await
                .into());
        };
        if (effect.tool == BrowserTool::Navigate && effect.url.is_none())
            || (effect.tool == BrowserTool::Act && effect.batch.is_none())
        {
            return Err(self
                .refuse_unreserved(&effect, "invalid_request")
                .await
                .into());
        }
        if effect.batch.as_ref().is_some_and(ActBatch::read_after) {
            return Err(self
                .refuse_unreserved(&effect, "read_unavailable")
                .await
                .into());
        }
        let begun = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .begin(&effect.request, kind);
        let mut guard = match begun {
            Begin::Ready => FlightGuard {
                session: Arc::clone(&self.session),
                flight: Flight {
                    request: effect.request.clone(),
                    kind,
                    entered: false,
                    closed: false,
                    asked: None,
                },
            },
            Begin::Busy => {
                return Err(self
                    .refuse_unreserved(&effect, "request_in_flight")
                    .await
                    .into());
            }
            Begin::Navigate(outcome) => {
                return Ok(self.replay(&effect, navigate_json(&outcome)).await?);
            }
            Begin::Act(outcome) => {
                return Ok(self.replay(&effect, act_json(&outcome)).await?);
            }
            Begin::Conflict => {
                let value = json!({
                    "outcome": "refused",
                    "requestId": effect.request.as_str(),
                    "reason": "request_conflict",
                });
                return match self.not_started(&effect, "request_conflict").await {
                    Ok(()) => Ok(value),
                    Err(_) => Ok(unrecorded(value)),
                };
            }
        };
        let driven = self
            .drive(&effect, &mut guard.flight, access, stop, ask)
            .await;
        let asked = guard.flight.asked;
        let site = asked.and(Site::parse(&effect.site).map(|site| site.as_str().to_owned()));
        match driven {
            Ok(value) => Ok(with_site(with_asked(value, asked), site)),
            Err(code) => Err(BrowserFailed { code, asked, site }),
        }
    }

    async fn replay(&self, effect: &BrowserEffect, value: Value) -> Result<Value, String> {
        let record = self.record_of(effect);
        self.write(&record, BrowserAuditOutcome::Requested).await?;
        let stored = match value.get("outcome").and_then(Value::as_str) {
            Some("ok") => "delivered",
            Some("unconfirmed") => "unconfirmed",
            _ => value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("refused"),
        };
        let replayed = BrowserAuditOutcome::Replayed {
            stored: stored.to_owned(),
        };
        Ok(match self.write(&record, replayed).await {
            Ok(()) => value,
            Err(_) => unrecorded(value),
        })
    }

    async fn refuse_unreserved(&self, effect: &BrowserEffect, code: &str) -> String {
        match self.not_started(effect, code).await {
            Ok(()) => code.to_owned(),
            Err(failed) => failed,
        }
    }

    async fn not_started(&self, effect: &BrowserEffect, code: &str) -> Result<(), String> {
        let record = self.record_of(effect);
        self.write(&record, BrowserAuditOutcome::Requested).await?;
        let refused = BrowserAuditOutcome::NotStarted {
            code: code.to_owned(),
        };
        self.write(&record, refused).await
    }

    async fn drive(
        &self,
        effect: &BrowserEffect,
        flight: &mut Flight,
        access: &dyn ChatAccessNow,
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = BrowserCardAnswer>,
    ) -> Result<Value, String> {
        let budget = *self
            .budget
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let started = self.clock.now();
        let deadline = Deadline::at(started + budget);
        let mut record = self.record_of(effect);
        if let Err(code) = self.write(&record, BrowserAuditOutcome::Requested).await {
            self.release(flight);
            return Err(code);
        }
        if *stop.borrow() {
            return Ok(self
                .expired(record, effect, flight, deadline, "stopped")
                .await);
        }
        if deadline.has_passed(self.clock.now()) {
            return Ok(self
                .expired(record, effect, flight, deadline, "deadline")
                .await);
        }
        if let Err(code) = self.prepare(effect) {
            self.release(flight);
            return Err(self.refuse(record, code).await);
        }
        let sites = self
            .sites
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        let Ok(mode) = access.mode().await else {
            self.release(flight);
            return Err(self.refuse(record, "browser_unavailable".to_owned()).await);
        };
        let grant = open_browser_bridge(
            self.policy.as_ref(),
            self.rules.as_ref(),
            OpenBrowserBridge {
                facts: BrowserFacts {
                    principal: effect.principal,
                    site: &effect.site,
                    agent_access: sites.access,
                    gateway_local: sites.gateway_local,
                    allowed_sites: &sites.allowed,
                    policy_revision: sites.revision,
                    mode,
                    workspace: &effect.workspace,
                    source: &effect.source,
                },
                tool: effect.tool.name(),
                initiator: &effect.initiator,
            },
        );
        let grant = match grant {
            Ok(grant) => grant,
            Err(refusal) => {
                self.release(flight);
                record.policies = refusal.rules();
                return Err(self.refuse(record, refusal.code().to_owned()).await);
            }
        };
        let stamped = mode;
        let (grant, sender) = if matches!(grant.basis(), GrantBasis::Review) {
            let asked = BrowserAuditOutcome::ReviewAsked {
                sites: vec![audit_site(&effect.site)],
            };
            if let Err(code) = self.write(&record, asked).await {
                self.release(flight);
                return Err(code);
            }
            tokio::pin!(ask);
            let answer = tokio::select! {
                biased;
                _ = stop.wait_for(|stopped| *stopped) => BrowserCardAnswer::Ended { cause: "stopped" },
                answer = &mut ask => answer,
            };
            let late = deadline.has_passed(self.clock.now());
            let (choice, cause, by, rule) = match &answer {
                BrowserCardAnswer::Allow { by } => (ReviewChoice::Allowed, None, Some(by), None),
                BrowserCardAnswer::AllowSite { by } if late => (
                    ReviewChoice::AllowedAlways,
                    None,
                    Some(by),
                    Some(Err("late")),
                ),
                BrowserCardAnswer::AllowSite { by } => (
                    ReviewChoice::AllowedAlways,
                    None,
                    Some(by),
                    Some(remember_browser_site(
                        self.rules.as_ref(),
                        &RuleScope {
                            workspace: &effect.workspace,
                            source: &effect.source,
                            execution: &effect.execution,
                            conversation: &effect.conversation.to_string(),
                        },
                        effect.tool,
                        grant.site().as_str(),
                        by,
                    )),
                ),
                BrowserCardAnswer::Deny { by } => (ReviewChoice::Denied, None, Some(by), None),
                BrowserCardAnswer::Ended { cause } => {
                    (ReviewChoice::Ended, Some(*cause), None, None)
                }
                BrowserCardAnswer::NotShown { cause } => {
                    (ReviewChoice::NotShown, Some(*cause), None, None)
                }
            };
            flight.asked = if late {
                ReviewChoice::Ended.asked()
            } else {
                answer_word(choice, rule)
            };
            let reviewed = BrowserAuditOutcome::Reviewed {
                choice,
                cause,
                answerer: by.map(audited_answerer),
                rule,
            };
            if let Err(code) = self.write(&record, reviewed).await {
                self.release(flight);
                return Err(code);
            }
            if let Some(cause) = cause.filter(|_| choice == ReviewChoice::Ended) {
                return Ok(self.expired(record, effect, flight, deadline, cause).await);
            }
            if late {
                return Ok(self
                    .expired(record, effect, flight, deadline, "deadline")
                    .await);
            }
            let sender = match (choice, by) {
                (ReviewChoice::Allowed | ReviewChoice::AllowedAlways, Some(by)) => by.principal(),
                (ReviewChoice::Denied, _) => {
                    self.release(flight);
                    let value = json!({
                        "outcome": "denied",
                        "requestId": effect.request.as_str(),
                    });
                    return Ok(self.close(record, value).await);
                }
                _ => {
                    self.release(flight);
                    return Err(self.refuse(record, "review_unavailable".to_owned()).await);
                }
            };
            let Ok(grant) = grant.answer() else {
                self.release(flight);
                return Err(self.refuse(record, "review_unavailable".to_owned()).await);
            };
            (grant, sender)
        } else {
            (grant, effect.principal)
        };
        record.policies = grant.record().use_rules().to_vec();
        record.basis = Some(AuditedBasis::of(grant.basis(), stamped));
        if let Err(code) = self.write(&record, BrowserAuditOutcome::Granted).await {
            self.release(flight);
            return Err(code);
        }
        let Ok(mode) = access.mode().await else {
            self.release(flight);
            return Err(self.refuse(record, "browser_unavailable".to_owned()).await);
        };
        if *stop.borrow() {
            return Ok(self
                .expired(record, effect, flight, deadline, "stopped")
                .await);
        }
        let sites = match self.prepare(effect) {
            Ok(sites) => sites,
            Err(code) => {
                self.release(flight);
                return Err(self.refuse(record, code).await);
            }
        };
        if let Err(refusal) = recheck_browser_send(
            &grant,
            self.policy.as_ref(),
            self.rules.as_ref(),
            BrowserSend {
                facts: BrowserFacts {
                    principal: sender,
                    site: &effect.site,
                    agent_access: sites.access,
                    gateway_local: sites.gateway_local,
                    allowed_sites: &sites.allowed,
                    policy_revision: sites.revision,
                    mode,
                    workspace: &effect.workspace,
                    source: &effect.source,
                },
            },
        ) {
            self.release(flight);
            record.policies = refusal.rules();
            return Err(self.refuse(record, refusal.code().to_owned()).await);
        }
        record.basis = Some(AuditedBasis::of(grant.basis(), mode));
        flight.entered = true;
        let request = EffectRequest {
            request: effect.request.clone(),
            grant_revision: PolicyRevision::new(grant.policy_revision()),
            deadline,
            now: self.clock.now(),
            tab: effect.tab,
            approved_document: effect.document,
        };
        let outcome = self.finish(effect, &request);
        flight.closed = true;
        Ok(self.close(record, outcome).await)
    }

    fn record_of(&self, effect: &BrowserEffect) -> BrowserAuditRecord {
        let mut record = audit_record(
            &effect.caller,
            &effect.conversation,
            &effect.execution,
            &effect.call,
            effect.tool.name(),
            Some(effect.tab.to_string()),
        );
        record.site = Some(audit_site(&effect.site));
        record
    }

    async fn write(
        &self,
        record: &BrowserAuditRecord,
        outcome: BrowserAuditOutcome,
    ) -> Result<(), String> {
        let mut row = record.clone();
        row.outcome = outcome;
        self.audit
            .record(row)
            .await
            .map_err(|_| "audit_failed".to_owned())
    }

    async fn expired(
        &self,
        record: BrowserAuditRecord,
        effect: &BrowserEffect,
        flight: &mut Flight,
        deadline: Deadline,
        cause: &str,
    ) -> Value {
        let value = self.expire(effect, flight, deadline);
        let ran = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .ran(&effect.request)
            .unwrap_or(false);
        if ran {
            return self.close(record, value).await;
        }
        let refused = BrowserAuditOutcome::Refused {
            code: cause.to_owned(),
        };
        match self.write(&record, refused).await {
            Ok(()) => value,
            Err(_) => unrecorded(value),
        }
    }

    async fn refuse(&self, record: BrowserAuditRecord, code: String) -> String {
        let refused = BrowserAuditOutcome::Refused { code: code.clone() };
        match self.write(&record, refused).await {
            Ok(()) => code,
            Err(failed) => failed,
        }
    }

    async fn close(&self, record: BrowserAuditRecord, value: Value) -> Value {
        let outcome = match value.get("outcome").and_then(Value::as_str) {
            Some("ok") => BrowserAuditOutcome::Delivered,
            Some("unconfirmed") => BrowserAuditOutcome::Unconfirmed {
                code: "unconfirmed".to_owned(),
            },
            Some(other) => BrowserAuditOutcome::Refused {
                code: value
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or(other)
                    .to_owned(),
            },
            None => BrowserAuditOutcome::Refused {
                code: "browser_refused".to_owned(),
            },
        };
        match self.write(&record, outcome).await {
            Ok(()) => value,
            Err(_) => unrecorded(value),
        }
    }

    fn prepare(&self, effect: &BrowserEffect) -> Result<BrowserSiteSet, String> {
        if self.link.is_none() {
            return Ok(self
                .sites
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .clone());
        }
        self.require_live(effect.tab)?;
        let (host, port) = self.probe_target(effect)?;
        let report = self.probe(&host, port)?;
        self.store_report(&host, &report)
    }

    fn require_live(&self, tab: TabId) -> Result<(), String> {
        let live = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .view(tab)
            .is_some_and(|view| view.residency == TabResidency::Live);
        if live {
            Ok(())
        } else {
            Err("unknown_tab".to_owned())
        }
    }

    fn probe_target(&self, effect: &BrowserEffect) -> Result<(String, u16), String> {
        if let Some(url) = &effect.url {
            let site = PublishedSite::from_page(url);
            if site.grant_host() != Some(effect.site.as_str()) {
                return Err("host_denied".to_owned());
            }
            return Ok((site.host().to_owned(), probe_port(&site)));
        }
        let site = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .last_site();
        let Some(site) = site else {
            return Ok((effect.site.clone(), 443));
        };
        if site.grant_host() != Some(effect.site.as_str()) && site.host() != effect.site {
            return Err("host_denied".to_owned());
        }
        Ok((site.host().to_owned(), probe_port(&site)))
    }

    fn probe(&self, host: &str, port: u16) -> Result<PolicyReport, String> {
        let link = self.link.as_ref().ok_or("browser_unavailable")?;
        let request =
            policy_request("policy", host, port).map_err(|_| "browser_unavailable".to_owned())?;
        let line = link
            .exchange(request)
            .map_err(|_| "browser_unavailable".to_owned())?;
        accept_policy(&line, "policy").map_err(|_| "browser_unavailable".to_owned())
    }

    fn store_report(&self, host: &str, report: &PolicyReport) -> Result<BrowserSiteSet, String> {
        let access = match report.access {
            AgentAccessMode::Off => AgentAccess::Off,
            AgentAccessMode::LocalGatewayOnly => AgentAccess::LocalGatewayOnly,
            AgentAccessMode::On => AgentAccess::On,
        };
        if access == AgentAccess::Off {
            return Err("browser_off".to_owned());
        }
        if !report.allowed {
            return Err("host_denied".to_owned());
        }
        let Some(site) = Site::parse(host) else {
            return Err("host_denied".to_owned());
        };
        let set = BrowserSiteSet {
            access,
            gateway_local: true,
            allowed: vec![site],
            revision: report.revision,
        };
        *self
            .sites
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = set.clone();
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .set_applied(PolicyRevision::new(report.revision));
        Ok(set)
    }

    fn effect_site(&self, effect: &BrowserEffect) -> PublishedSite {
        if let Some(url) = &effect.url {
            return PublishedSite::from_page(url);
        }
        if let Some(site) = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .page_mut()
            .last_site()
        {
            return site;
        }
        PublishedSite::parse(&format!("https://{}/", effect.site)).unwrap_or_else(|_| {
            PublishedSite::parse("https://invalid.example/").expect("published site")
        })
    }

    fn armed(&self, effect: &BrowserEffect, request: &EffectRequest) -> ArmedEffect {
        ArmedEffect {
            id: message_of(&request.request),
            request: request.request.clone(),
            document: request.approved_document,
            revision: request.grant_revision.get(),
            site: self.effect_site(effect),
        }
    }

    fn expire(&self, effect: &BrowserEffect, flight: &mut Flight, deadline: Deadline) -> Value {
        let request = EffectRequest {
            request: effect.request.clone(),
            grant_revision: PolicyRevision::new(0),
            deadline,
            now: deadline.moment(),
            tab: effect.tab,
            approved_document: effect.document,
        };
        let outcome = self.finish(effect, &request);
        flight.closed = true;
        outcome
    }

    fn finish(&self, effect: &BrowserEffect, request: &EffectRequest) -> Value {
        let armed = self.armed(effect, request);
        let mut session = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        session.page_mut().arm(armed);
        let value = match (&effect.url, &effect.batch, effect.tool) {
            (Some(url), _, BrowserTool::Navigate) => {
                navigate_json(&session.finish_navigate(request, url))
            }
            (_, Some(batch), BrowserTool::Act) => act_json(&session.finish_act(request, batch)),
            _ => {
                drop(session);
                self.release_unreserved(effect);
                return json!({
                    "outcome": "refused",
                    "requestId": effect.request.as_str(),
                    "reason": "empty_act",
                });
            }
        };
        drop(session);
        value
    }

    fn release(&self, flight: &mut Flight) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .release(&flight.request);
        flight.closed = true;
    }

    fn release_unreserved(&self, effect: &BrowserEffect) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .release(&effect.request);
    }
}

impl Drop for BrowserActs {
    fn drop(&mut self) {
        let _ = self.events.send(BrowserAgentSignal {
            tab: String::new(),
            active: false,
            reset: true,
            tabs: Vec::new(),
        });
    }
}

fn unrecorded(mut value: Value) -> Value {
    value["auditRecorded"] = json!(false);
    value
}

fn audit_site(site: &str) -> String {
    site.split(['?', '#']).next().unwrap_or(site).to_owned()
}

fn probe_port(site: &PublishedSite) -> u16 {
    let text = site.as_str();
    let after = text.split("://").nth(1).unwrap_or("");
    let host = after.split('/').next().unwrap_or("");
    if let Some((_, port)) = host.rsplit_once(':') {
        if let Ok(port) = port.parse::<u16>() {
            if port != 0 {
                return port;
            }
        }
    }
    if site.scheme() == "http" {
        80
    } else {
        443
    }
}

fn message_of(request: &RequestId) -> String {
    let text = request.as_str();
    if !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
    {
        text.to_owned()
    } else {
        "effect".to_owned()
    }
}

fn kind_of(tool: BrowserTool) -> Option<EffectKind> {
    match tool {
        BrowserTool::Navigate => Some(EffectKind::Navigate),
        BrowserTool::Act => Some(EffectKind::Act),
        BrowserTool::Tabs | BrowserTool::Read | BrowserTool::Screenshot => None,
    }
}

fn reason_code(reason: nessa_browser_contracts::bridge::Refusal) -> &'static str {
    use nessa_browser_contracts::bridge::Refusal;
    match reason {
        Refusal::DocumentMismatch => "document_mismatch",
        Refusal::TabNotLive => "tab_not_live",
        Refusal::RevisionNotApplied => "stale_revision",
        Refusal::UnknownTab => "unknown_tab",
        Refusal::RequestConflict => "request_conflict",
        Refusal::EmptyAct => "empty_act",
    }
}

fn navigate_json(outcome: &EffectOutcome<Navigated>) -> Value {
    match outcome {
        EffectOutcome::Ok { request, body } => json!({
            "outcome": "ok",
            "requestId": request.as_str(),
            "tab": body.tab().to_string(),
            "document": body.document().to_string(),
            "site": body.site().as_str(),
        }),
        EffectOutcome::Refused { request, reason } => json!({
            "outcome": "refused",
            "requestId": request.as_str(),
            "reason": reason_code(*reason),
        }),
        EffectOutcome::Unconfirmed { request } => json!({
            "outcome": "unconfirmed",
            "requestId": request.as_str(),
        }),
    }
}

fn act_json(outcome: &EffectOutcome<nessa_browser_contracts::bridge::Acted>) -> Value {
    match outcome {
        EffectOutcome::Ok { request, body } => json!({
            "outcome": "ok",
            "requestId": request.as_str(),
            "steps": body.steps(),
        }),
        EffectOutcome::Refused { request, reason } => json!({
            "outcome": "refused",
            "requestId": request.as_str(),
            "reason": reason_code(*reason),
        }),
        EffectOutcome::Unconfirmed { request } => json!({
            "outcome": "unconfirmed",
            "requestId": request.as_str(),
        }),
    }
}

impl ConversationService {
    pub fn bind_browser_acts(
        &self,
        policy: Arc<dyn BrowserPolicyEvaluator>,
        rules: Arc<dyn PermissionRules>,
        audit: Arc<dyn BrowserAudit>,
        link: Arc<dyn EffectLink>,
    ) {
        let _ = self
            .inner
            .tools
            .browser_acts
            .set(Arc::new(BrowserActs::connected(
                policy,
                rules,
                Arc::new(RuntimeActClock::new()),
                audit,
                link,
            )));
    }

    pub fn subscribe_browser_agent(&self) -> Option<BrowserAgentFeed> {
        self.inner
            .tools
            .browser_acts
            .get()
            .cloned()
            .map(|acts| BrowserAgentFeed {
                receiver: acts.subscribe(),
                acts,
            })
    }

    pub async fn browser_effect(
        &self,
        source: &ConversationId,
        call: &str,
        request: BrowserRequest,
        stop: &mut watch::Receiver<bool>,
    ) -> Result<Value, BrowserFailed> {
        let acts = self
            .inner
            .tools
            .browser_acts
            .get()
            .cloned()
            .ok_or_else(|| "browser_unavailable".to_owned())?;
        let live = self
            .live(source)
            .await
            .ok_or_else(|| "browser_unavailable".to_owned())?;
        let snapshot = live
            .agent
            .session()
            .snapshot()
            .await
            .ok_or_else(|| "browser_unavailable".to_owned())?;
        let (_, execution, actor, initiation) =
            running_turn(&snapshot, call).ok_or_else(|| "browser_unavailable".to_owned())?;
        let record = load_conversation(self.inner.metadata.as_ref(), source)
            .await
            .map_err(|_| "browser_unavailable".to_owned())?
            .ok_or_else(|| "not_found".to_owned())?;
        if record.deletion().is_some() {
            return Err("browser_forbidden".into());
        }
        let principal = match initiation.initiator() {
            Initiator::Owner => RulePrincipal::Owner,
            Initiator::Grant(_) | Initiator::Shared(_) => RulePrincipal::Grant,
            Initiator::Agent(_) => return Err("not_owner".into()),
        };
        let (workspace, rule_source) = self.rule_scope(&record).await;
        let caller = ConversationCaller {
            organization_id: record.organization().clone(),
            principal_id: PrincipalId::new(actor.principal_id())
                .map_err(|_| "invalid_request".to_owned())?,
            surface_id: actor.surface_id().to_owned(),
            action_id: call.to_owned(),
            person: None,
        };
        let effect = BrowserEffect {
            tool: request.tool,
            site: request.site,
            tab: request.tab,
            document: request.document,
            request: request.request,
            url: request.url,
            batch: request.batch,
            principal,
            workspace,
            source: rule_source,
            initiator: GrantInitiator::new(actor.principal_id(), actor.surface_id(), call)
                .ok_or_else(|| "invalid_request".to_owned())?,
            caller,
            conversation: source.clone(),
            execution: execution.as_str().to_owned(),
            call: call.to_owned(),
        };
        let Some(tool) = browser_tool(effect.tool.name()) else {
            return Err("invalid_request".into());
        };
        let shown = ConversationBrowserAsk {
            tool,
            site: Site::parse(&effect.site).map(|site| site.as_str().to_owned()),
            sites: Vec::new(),
            tabs: Vec::new(),
            tabs_omitted: 0,
            tab: Some(effect.tab.to_string()),
            document: Some(effect.document.to_string()),
            request: Some(effect.request.as_str().to_owned()),
            url: effect
                .url
                .as_ref()
                .map(|url| PublishedSite::from_page(url).as_str().to_owned()),
            steps: effect
                .batch
                .as_ref()
                .map(|batch| shown_steps(batch.steps()))
                .unwrap_or_default(),
        };
        let ask = ask_browser_card(
            Arc::clone(&live.app_reviews),
            live.app_epoch,
            BrowserCard {
                ask: ReviewAsk::BrowserEffect,
                execution: effect.execution.clone(),
                call: effect.call.clone(),
                shown,
            },
            stop.clone(),
        );
        let access = StoredChatAccess {
            repository: Arc::clone(&self.inner.metadata),
            conversation: source.clone(),
        };
        acts.perform(effect, &access, stop, ask).await
    }
}

#[cfg(unix)]
pub fn site_host(url: &PageUrl) -> Option<String> {
    let parsed = url::Url::parse(url.as_str()).ok()?;
    let host = parsed.host_str()?.to_owned();
    Site::parse(&host).map(|_| host)
}

fn with_site(mut value: Value, site: Option<String>) -> Value {
    if let (Some(site), Some(object)) = (site, value.as_object_mut()) {
        object
            .entry("site".to_owned())
            .or_insert_with(|| Value::from(site));
    }
    value
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use nessa_agent_domain::agent_execution::executions::ExecutionId;
    use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
    use nessa_agent_ports::agent_execution::permissions::{
        ActionContext, ApprovalRuleReference, IdlePermissionRules, PermissionCaller,
        PermissionRules, RememberError, RememberRequest, SettledRule,
    };
    use nessa_browser_contracts::bridge::PageFault;
    use nessa_browser_contracts::identity::{DocumentToken, RequestId, TabId};
    use nessa_browser_contracts::page::PageUrl;
    use nessa_timer::Moment;
    use tokio::sync::watch;

    use super::{
        ActClock, BrowserActs, BrowserEffect, BrowserSiteSet, BrowserTool, GrantInitiator,
        RulePrincipal, Site,
    };
    use crate::application::{
        AuditedBasis, BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, BrowserCardAnswer,
        BrowserDecision, BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview,
        BrowserUse, CardAnswerer, ChatAccessNow, ConversationCaller, ConversationFuture,
        ReviewChoice,
    };
    use crate::domain::{AgentAccess, ChatAccess};
    use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
    use nessa_conversation_core::ConversationId;

    #[derive(Default)]
    struct RecordingAudit {
        rows: std::sync::Mutex<Vec<BrowserAuditRecord>>,
        fail_granted: std::sync::atomic::AtomicBool,
    }

    impl BrowserAudit for RecordingAudit {
        fn record(&self, record: BrowserAuditRecord) -> ConversationFuture<'_, ()> {
            if record.outcome == BrowserAuditOutcome::Granted
                && self.fail_granted.load(Ordering::SeqCst)
            {
                return Box::pin(async { Err(crate::application::ConversationError::Audit) });
            }
            self.rows.lock().unwrap().push(record);
            Box::pin(async { Ok(()) })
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

    struct Host {
        acts: Arc<BrowserActs>,
        audit: Arc<RecordingAudit>,
        access: Modes,
    }

    impl std::ops::Deref for Host {
        type Target = BrowserActs;
        fn deref(&self) -> &BrowserActs {
            &self.acts
        }
    }

    impl Host {
        fn of(acts: impl FnOnce(Arc<dyn BrowserAudit>) -> BrowserActs) -> Self {
            let audit = Arc::new(RecordingAudit::default());
            Self {
                acts: Arc::new(acts(Arc::clone(&audit) as Arc<dyn BrowserAudit>)),
                audit,
                access: Modes {
                    modes: std::sync::Mutex::new(vec![ChatAccess::Full]),
                },
            }
        }

        fn with_modes(self, modes: Vec<ChatAccess>) -> Self {
            *self.access.modes.lock().unwrap() = modes;
            self
        }

        async fn perform(
            &self,
            effect: BrowserEffect,
            stop: &mut watch::Receiver<bool>,
            ask: impl std::future::Future<Output = BrowserCardAnswer>,
        ) -> Result<serde_json::Value, String> {
            self.failing(effect, stop, ask)
                .await
                .map_err(|failure| failure.code)
        }

        async fn failing(
            &self,
            effect: BrowserEffect,
            stop: &mut watch::Receiver<bool>,
            ask: impl std::future::Future<Output = BrowserCardAnswer>,
        ) -> Result<serde_json::Value, super::BrowserFailed> {
            self.acts.perform(effect, &self.access, stop, ask).await
        }

        fn audits(&self) -> Vec<BrowserAuditRecord> {
            self.audit.rows.lock().unwrap().clone()
        }
    }

    fn manual() -> Arc<Manual> {
        Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        })
    }

    fn connect(policy: Arc<dyn BrowserPolicyEvaluator>, link: Arc<dyn super::EffectLink>) -> Host {
        Host::of(|audit| {
            BrowserActs::connected(policy, Arc::new(IdlePermissionRules), manual(), audit, link)
        })
    }

    struct Manual {
        now: std::sync::Mutex<Moment>,
    }

    impl ActClock for Manual {
        fn now(&self) -> Moment {
            *self.now.lock().unwrap()
        }
    }

    struct AllowRules;

    impl PermissionRules for AllowRules {
        fn settle(
            &self,
            _: PermissionCaller,
            _: &str,
            _: &str,
            _: &str,
            _: Option<&str>,
        ) -> Option<SettledRule> {
            let granted = ActionContext::new("owner", "surface", "request").unwrap();
            let reference = ApprovalRuleReference::new("rule-1", "1", granted).unwrap();
            Some(SettledRule::new(reference, PermissionEffect::Allow))
        }
        fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
            false
        }
        fn arm(&self, _: &str, _: &ExecutionId, _: bool) {}
        fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
            Err(RememberError::Refused)
        }
    }

    struct AskReview;

    impl BrowserPolicyEvaluator for AskReview {
        fn use_browser(
            &self,
            _: BrowserUse<'_>,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Allow {
                rules: vec!["browser.use.on".to_owned()],
            })
        }
        fn skip_review(
            &self,
            _: BrowserReview,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Refuse {
                rules: vec!["browser.skip_review.full".to_owned()],
            })
        }
    }

    struct FullSkips;

    impl BrowserPolicyEvaluator for FullSkips {
        fn use_browser(
            &self,
            _: BrowserUse<'_>,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Allow {
                rules: vec!["browser.use.on".to_owned()],
            })
        }
        fn skip_review(
            &self,
            ask: BrowserReview,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            let rules = vec!["browser.skip_review.full".to_owned()];
            Ok(if ask.mode == ChatAccess::Full {
                BrowserDecision::Allow { rules }
            } else {
                BrowserDecision::Refuse { rules }
            })
        }
    }

    struct AllowSkip;

    impl BrowserPolicyEvaluator for AllowSkip {
        fn use_browser(
            &self,
            _: BrowserUse<'_>,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Allow {
                rules: vec!["fake.use".to_owned()],
            })
        }
        fn skip_review(
            &self,
            _: BrowserReview,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Allow {
                rules: vec!["fake.skip".to_owned()],
            })
        }
    }

    fn answerer(principal: RulePrincipal) -> CardAnswerer {
        CardAnswerer {
            by: ActionContext::new("owner", "surface", "request").unwrap(),
            owner: principal == RulePrincipal::Owner,
        }
    }

    fn allow(principal: RulePrincipal) -> BrowserCardAnswer {
        BrowserCardAnswer::Allow {
            by: answerer(principal),
        }
    }

    fn deny() -> BrowserCardAnswer {
        BrowserCardAnswer::Deny {
            by: answerer(RulePrincipal::Owner),
        }
    }

    fn effect(id: &str, document: u64) -> BrowserEffect {
        BrowserEffect {
            tool: BrowserTool::Navigate,
            site: "wiki.corp.example".to_owned(),
            tab: TabId::from_number(1),
            document: DocumentToken::from_number(document),
            request: RequestId::parse(id).unwrap(),
            url: Some(PageUrl::parse("https://wiki.corp.example/a").unwrap()),
            batch: None,
            principal: RulePrincipal::Owner,
            workspace: "/work".to_owned(),
            source: "claude".to_owned(),
            initiator: GrantInitiator::new("owner", "surface", "request").unwrap(),
            caller: ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("owner").unwrap(),
                surface_id: "surface".to_owned(),
                action_id: id.to_owned(),
                person: None,
            },
            conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            execution: "turn-1".to_owned(),
            call: id.to_owned(),
        }
    }

    fn host(policy: Arc<dyn BrowserPolicyEvaluator>, rules: Arc<dyn PermissionRules>) -> Host {
        let host = Host::of(|audit| BrowserActs::new(policy, rules, manual(), audit));
        host.set_sites(BrowserSiteSet {
            access: AgentAccess::On,
            gateway_local: true,
            allowed: vec![Site::parse("wiki.corp.example").unwrap()],
            revision: 4,
        });
        host.insert_tab(TabId::from_number(1), DocumentToken::from_number(1));
        host
    }

    fn ask_review() -> Arc<dyn BrowserPolicyEvaluator> {
        Arc::new(AskReview)
    }

    async fn run(
        host: &Host,
        effect: BrowserEffect,
        answer: BrowserCardAnswer,
    ) -> Result<serde_json::Value, String> {
        let (_tx, mut stop) = watch::channel(false);
        host.perform(effect, &mut stop, async move { answer }).await
    }

    #[tokio::test]
    async fn a_reconnect_snapshot_starts_with_a_reset() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        let feed = super::BrowserAgentFeed {
            receiver: host.subscribe(),
            acts: Arc::clone(&host.acts),
        };
        let frame = feed.snapshot();
        assert_eq!(frame.len(), 1);
        assert!(frame[0].reset);
        assert!(!frame[0].active);
        assert!(frame[0].tabs.is_empty());
    }

    #[tokio::test]
    async fn spec_bact_005_the_card_asks_and_a_skip_or_rule_runs_without_it() {
        let asked = Arc::new(AtomicUsize::new(0));
        let asked_host = host(ask_review(), Arc::new(IdlePermissionRules));
        let count = Arc::clone(&asked);
        let (_tx, mut stop) = watch::channel(false);
        let allowed = asked_host
            .perform(effect("full", 1), &mut stop, async move {
                count.fetch_add(1, Ordering::SeqCst);
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap();
        assert_eq!(allowed["outcome"], "ok");
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(asked_host.runs(), 1);
        assert!(asked_host
            .audits()
            .iter()
            .any(|row| row.outcome == BrowserAuditOutcome::Delivered
                && row.basis == Some(AuditedBasis::Card)));

        let count = Arc::clone(&asked);
        let (_tx, mut stop) = watch::channel(false);
        let denied = asked_host
            .perform(effect("deny", 1), &mut stop, async move {
                count.fetch_add(1, Ordering::SeqCst);
                deny()
            })
            .await
            .unwrap();
        assert_eq!(denied["outcome"], "denied");
        assert_eq!(denied["asked"], "denied");
        assert_eq!(asked_host.runs(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 2);

        let again = run(&asked_host, effect("full", 1), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(again["outcome"], "ok");
        assert_eq!(asked_host.runs(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        assert!(asked_host.audits().iter().any(|row| row.outcome
            == BrowserAuditOutcome::Replayed {
                stored: "delivered".to_owned()
            }));

        for (skipping, basis) in [
            (
                host(Arc::new(AllowSkip), Arc::new(IdlePermissionRules)),
                AuditedBasis::AccessLevel {
                    mode: ChatAccess::Full,
                },
            ),
            (
                host(ask_review(), Arc::new(AllowRules)),
                AuditedBasis::Rule {
                    rule_id: "rule-1".to_owned(),
                },
            ),
        ] {
            let count = Arc::new(AtomicUsize::new(0));
            let seen = Arc::clone(&count);
            let (_tx, mut stop) = watch::channel(false);
            let ran = skipping
                .perform(effect("skip", 1), &mut stop, async move {
                    seen.fetch_add(1, Ordering::SeqCst);
                    deny()
                })
                .await
                .unwrap();
            assert_eq!(ran["outcome"], "ok");
            assert_eq!(count.load(Ordering::SeqCst), 0);
            assert_eq!(skipping.runs(), 1);
            let rows = skipping.audits();
            assert!(rows
                .iter()
                .all(|row| !matches!(row.outcome, BrowserAuditOutcome::Reviewed { .. })));
            let granted = rows
                .iter()
                .find(|row| row.outcome == BrowserAuditOutcome::Granted)
                .unwrap();
            assert_eq!(granted.basis, Some(basis));
        }
    }

    #[tokio::test]
    async fn spec_bridge_002_an_action_that_skipped_its_card_stops_when_the_chat_moves_to_ask() {
        let host = host(Arc::new(FullSkips), Arc::new(IdlePermissionRules))
            .with_modes(vec![ChatAccess::Full, ChatAccess::Ask]);
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let (_tx, mut stop) = watch::channel(false);
        let refused = host
            .perform(effect("moved", 1), &mut stop, async move {
                count.fetch_add(1, Ordering::SeqCst);
                allow(RulePrincipal::Owner)
            })
            .await;
        assert_eq!(refused.unwrap_err(), "mode_changed");
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        assert_eq!(host.runs(), 0);
        assert!(host.audits().iter().any(|row| row.outcome
            == BrowserAuditOutcome::Refused {
                code: "mode_changed".to_owned()
            }));
        let phases: Vec<_> = host.audits().into_iter().map(|row| row.outcome).collect();
        let granted = phases
            .iter()
            .position(|outcome| *outcome == BrowserAuditOutcome::Granted)
            .unwrap();
        assert!(matches!(
            phases.get(granted + 1),
            Some(BrowserAuditOutcome::Refused { .. })
        ));
    }

    #[tokio::test]
    async fn a_stop_after_the_person_allowed_does_not_run() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        let (tx, mut stop) = watch::channel(false);
        let outcome = host
            .perform(effect("late-stop", 1), &mut stop, async move {
                tx.send(true).unwrap();
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(host.runs(), 0);
        assert!(host.audits().iter().any(|row| row.outcome
            == BrowserAuditOutcome::Refused {
                code: "stopped".to_owned()
            }));
    }

    #[tokio::test]
    async fn spec_bridge_003_an_action_whose_basis_cannot_be_recorded_does_not_run() {
        let host = host(Arc::new(AllowSkip), Arc::new(IdlePermissionRules));
        host.audit.fail_granted.store(true, Ordering::SeqCst);
        let refused = run(&host, effect("unrecorded", 1), deny()).await;
        assert_eq!(refused.unwrap_err(), "audit_failed");
        assert_eq!(host.runs(), 0);
        let again = run(&host, effect("unrecorded", 1), deny()).await;
        assert_eq!(again.unwrap_err(), "audit_failed");
        assert_eq!(host.runs(), 0);
    }

    #[tokio::test]
    async fn spec_browser_038_an_always_allow_that_was_not_kept_folds_as_once() {
        let acts = host(ask_review(), Arc::new(IdlePermissionRules));
        let ran = run(
            &acts,
            effect("unkept", 1),
            BrowserCardAnswer::AllowSite {
                by: answerer(RulePrincipal::Owner),
            },
        )
        .await
        .unwrap();
        assert_eq!(ran["outcome"], "ok");
        assert_eq!(
            ran["asked"], "allowed_once",
            "the next call asks again, so the result must not say always"
        );
    }

    #[tokio::test]
    async fn spec_browser_038_a_failure_after_the_answer_keeps_the_answer() {
        let acts = host(ask_review(), Arc::new(IdlePermissionRules));
        let (_tx, mut stop) = watch::channel(false);
        let failed = acts
            .failing(effect("revoked", 1), &mut stop, async {
                acts.set_sites(BrowserSiteSet {
                    access: AgentAccess::Off,
                    gateway_local: true,
                    allowed: Vec::new(),
                    revision: 5,
                });
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap_err();
        assert_eq!(acts.runs(), 0);
        assert_eq!(failed.asked, Some("allowed_once"));
        assert_eq!(failed.site.as_deref(), Some("wiki.corp.example"));
    }

    type Kept = (String, Option<String>, String, String);

    struct KeepRules {
        kept: std::sync::Mutex<Vec<Kept>>,
    }

    impl PermissionRules for KeepRules {
        fn settle(
            &self,
            _: PermissionCaller,
            _: &str,
            _: &str,
            _: &str,
            _: Option<&str>,
        ) -> Option<SettledRule> {
            None
        }
        fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
            true
        }
        fn arm(&self, _: &str, _: &ExecutionId, _: bool) {}
        fn remember(&self, ask: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
            self.kept.lock().unwrap().push((
                ask.tool.to_owned(),
                ask.site.map(str::to_owned),
                ask.workspace.to_owned(),
                ask.source.to_owned(),
            ));
            let reference =
                ApprovalRuleReference::new("rule-2", "1", ask.granted_by.clone()).unwrap();
            Ok(SettledRule::new(reference, PermissionEffect::Allow))
        }
    }

    #[tokio::test]
    async fn spec_bact_006_always_allow_keeps_this_tool_on_this_site() {
        let rules = Arc::new(KeepRules {
            kept: std::sync::Mutex::new(Vec::new()),
        });
        let acts = host(ask_review(), Arc::clone(&rules) as Arc<dyn PermissionRules>);
        let ran = run(
            &acts,
            effect("keep", 1),
            BrowserCardAnswer::AllowSite {
                by: answerer(RulePrincipal::Owner),
            },
        )
        .await
        .unwrap();
        assert_eq!(ran["outcome"], "ok");
        assert_eq!(
            ran["asked"], "allowed_always",
            "the result says how the card was answered"
        );
        let kept = rules.kept.lock().unwrap().clone();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "browser_navigate");
        assert_eq!(kept[0].2, "/work");
        assert_eq!(kept[0].3, "claude");
        assert_eq!(kept[0].1.as_deref(), Some("wiki.corp.example"));
        let answered = acts
            .audits()
            .into_iter()
            .find_map(|row| match row.outcome {
                BrowserAuditOutcome::Reviewed {
                    choice,
                    answerer,
                    rule,
                    ..
                } => Some((choice, answerer, rule)),
                _ => None,
            })
            .unwrap();
        assert_eq!(answered.0, ReviewChoice::AllowedAlways);
        assert_eq!(answered.1.unwrap().principal, "owner");
        assert_eq!(answered.2, Some(Ok(())));
    }

    #[tokio::test]
    async fn spec_bact_001_a_passed_deadline_does_not_run_a_wrong_document() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        host.set_budget(Duration::ZERO);
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let (_tx, mut stop) = watch::channel(false);
        let outcome = host
            .perform(effect("late", 9), &mut stop, async move {
                count.fetch_add(1, Ordering::SeqCst);
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        assert_eq!(host.runs(), 0);
        let again = run(&host, effect("late", 9), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(again["outcome"], "unconfirmed");
        assert_eq!(host.runs(), 0);
    }

    #[tokio::test]
    async fn spec_browser_038_an_answer_after_the_deadline_folds_as_ended() {
        let clock = manual();
        let moved = Arc::clone(&clock);
        let host = Host::of(|audit| {
            BrowserActs::new(ask_review(), Arc::new(IdlePermissionRules), clock, audit)
        });
        host.set_sites(BrowserSiteSet {
            access: AgentAccess::On,
            gateway_local: true,
            allowed: vec![Site::parse("wiki.corp.example").unwrap()],
            revision: 4,
        });
        host.insert_tab(TabId::from_number(1), DocumentToken::from_number(1));
        let (_tx, mut stop) = watch::channel(false);
        let outcome = host
            .perform(effect("late-answer", 1), &mut stop, async move {
                *moved.now.lock().unwrap() =
                    Moment::from_origin(super::APP_REVIEW_DEADLINE + Duration::from_secs(1));
                BrowserCardAnswer::AllowSite {
                    by: answerer(RulePrincipal::Owner),
                }
            })
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(
            outcome["asked"], "ended",
            "no rule was saved and nothing ran"
        );
        assert_eq!(host.runs(), 0);
    }

    #[tokio::test]
    async fn spec_bact_002_a_document_mismatch_is_refused() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        let outcome = run(&host, effect("stale", 9), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "refused");
        assert_eq!(outcome["reason"], "document_mismatch");
        assert_eq!(host.runs(), 0);
        let again = run(&host, effect("stale", 9), deny()).await.unwrap();
        assert_eq!(again["reason"], "document_mismatch");
        assert_eq!(host.runs(), 0);
    }

    #[tokio::test]
    async fn spec_bact_004_a_lost_effect_is_unconfirmed() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        host.lose_next(PageFault::After);
        let outcome = run(&host, effect("lost", 1), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(host.runs(), 1);
        assert!(host
            .audits()
            .iter()
            .any(|row| matches!(row.outcome, BrowserAuditOutcome::Unconfirmed { .. })));
        let again = run(&host, effect("lost", 1), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(again["outcome"], "unconfirmed");
        assert_eq!(host.runs(), 1);
    }

    #[tokio::test]
    async fn a_second_call_with_the_same_request_does_not_run() {
        let host = Arc::new(host(ask_review(), Arc::new(IdlePermissionRules)));
        let other = Arc::clone(&host);
        let (_tx, mut stop) = watch::channel(false);
        let outcome = host
            .perform(effect("race", 1), &mut stop, async move {
                let (_tx, mut stop) = watch::channel(false);
                let again = other
                    .perform(effect("race", 1), &mut stop, async {
                        allow(RulePrincipal::Owner)
                    })
                    .await;
                assert_eq!(again.unwrap_err(), "request_in_flight");
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "ok");
        assert_eq!(host.runs(), 1);
        let rows = host.audits();
        assert!(rows.iter().any(|row| row.outcome
            == BrowserAuditOutcome::NotStarted {
                code: "request_in_flight".to_owned()
            }));
        assert!(rows
            .iter()
            .any(|row| row.outcome == BrowserAuditOutcome::Delivered));
    }

    #[tokio::test]
    async fn a_stop_before_the_page_is_unconfirmed() {
        let host = host(ask_review(), Arc::new(IdlePermissionRules));
        let (tx, mut stop) = watch::channel(true);
        let _ = tx;
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let outcome = host
            .perform(effect("stop", 9), &mut stop, async move {
                count.fetch_add(1, Ordering::SeqCst);
                allow(RulePrincipal::Owner)
            })
            .await
            .unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(asked.load(Ordering::SeqCst), 0);
        assert_eq!(host.runs(), 0);
    }

    struct Scripted {
        access: nessa_browser_contracts::AgentAccessMode,
        allowed: bool,
        live: bool,
        fail: std::sync::Mutex<Option<super::EffectLinkFault>>,
        ops: std::sync::Mutex<Vec<String>>,
    }

    impl super::EffectLink for Scripted {
        fn exchange(&self, request: String) -> Result<String, super::EffectLinkFault> {
            let value: serde_json::Value = serde_json::from_str(&request).unwrap();
            let op = value["op"].as_str().unwrap().to_owned();
            let id = value["id"].as_str().unwrap();
            self.ops.lock().unwrap().push(op.clone());
            if op == "navigate" || op == "act" {
                if let Some(fault) = self.fail.lock().unwrap().take() {
                    return Err(fault);
                }
            }
            let site = nessa_browser_contracts::PublishedSite::parse("https://wiki.corp.example/a")
                .unwrap();
            let document = DocumentToken::from_number(1);
            match op.as_str() {
                "policy" => Ok(nessa_browser_contracts::policy_line(
                    id,
                    &nessa_browser_contracts::PolicyReport {
                        access: self.access,
                        revision: 4,
                        allowed: self.allowed,
                    },
                )),
                "view" => Ok(nessa_browser_contracts::view_line(
                    id,
                    &nessa_browser_contracts::ViewReport {
                        revision: 4,
                        view: self.live.then_some(nessa_browser_contracts::TabView {
                            residency: nessa_browser_contracts::lifecycle::TabResidency::Live,
                            document,
                        }),
                        site: self.live.then_some(site.clone()),
                    },
                )),
                "navigate" => {
                    let request = RequestId::parse(value["request"].as_str().unwrap()).unwrap();
                    Ok(nessa_browser_contracts::navigate_line(
                        id,
                        &request,
                        &nessa_browser_contracts::NavigateReport::Loaded {
                            tab: TabId::from_number(1),
                            document: DocumentToken::from_number(2),
                            site,
                        },
                    ))
                }
                "act" => {
                    let request = RequestId::parse(value["request"].as_str().unwrap()).unwrap();
                    Ok(nessa_browser_contracts::act_line(
                        id,
                        &request,
                        &nessa_browser_contracts::ActReport::Done { steps: 1 },
                    ))
                }
                _ => Err(super::EffectLinkFault::Before),
            }
        }
    }

    struct OwnerOnly;

    impl BrowserPolicyEvaluator for OwnerOnly {
        fn use_browser(
            &self,
            ask: crate::application::BrowserUse<'_>,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            if ask.principal == RulePrincipal::Grant
                || !ask
                    .allowed_sites
                    .iter()
                    .any(|site| site.as_str() == ask.site.as_str())
            {
                return Ok(BrowserDecision::Refuse {
                    rules: vec!["browser.use.shared_chat".to_owned()],
                });
            }
            Ok(BrowserDecision::Allow {
                rules: vec!["browser.use.on".to_owned()],
            })
        }

        fn skip_review(
            &self,
            _: crate::application::BrowserReview,
        ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
            Ok(BrowserDecision::Refuse {
                rules: vec!["browser.skip_review.full".to_owned()],
            })
        }
    }

    fn wired(scripted: Scripted) -> Host {
        connect(Arc::new(OwnerOnly), Arc::new(scripted))
    }

    fn scripted(
        access: nessa_browser_contracts::AgentAccessMode,
        allowed: bool,
        live: bool,
    ) -> Scripted {
        Scripted {
            access,
            allowed,
            live,
            fail: std::sync::Mutex::new(None),
            ops: std::sync::Mutex::new(Vec::new()),
        }
    }

    #[tokio::test]
    async fn a_wired_navigation_strips_the_query_and_clears_the_tint() {
        let link = Arc::new(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            true,
            true,
        ));
        let host = connect(
            ask_review(),
            Arc::clone(&link) as Arc<dyn super::EffectLink>,
        );
        let mut call = effect("wired", 1);
        call.url = Some(PageUrl::parse("https://wiki.corp.example/a?token=secret#frag").unwrap());
        let mut signals = host.subscribe();
        let outcome = run(&host, call, allow(RulePrincipal::Owner)).await.unwrap();
        assert_eq!(outcome["outcome"], "ok");
        assert!(!outcome.to_string().contains("secret"), "{outcome}");
        assert!(!outcome.to_string().contains('?'), "{outcome}");
        assert_eq!(host.runs(), 1);
        assert!(host.active_tabs().is_empty());
        let first = signals.try_recv().unwrap();
        let second = signals.try_recv().unwrap();
        assert!(first.active);
        assert!(!second.active);
        assert!(link.ops.lock().unwrap().iter().any(|op| op == "navigate"));
        assert!(host
            .audits()
            .iter()
            .all(|row| !row.site.as_deref().unwrap_or("").contains('?')));
    }

    #[tokio::test]
    async fn a_wired_act_runs_and_a_lost_answer_clears_the_tint() {
        let link = Arc::new(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            true,
            true,
        ));
        let host = connect(
            ask_review(),
            Arc::clone(&link) as Arc<dyn super::EffectLink>,
        );
        let mut call = effect("act-1", 1);
        call.tool = BrowserTool::Act;
        call.url = None;
        call.batch = Some(
            nessa_browser_contracts::ActBatch::try_new(
                vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
                false,
            )
            .unwrap(),
        );
        let mut signals = host.subscribe();
        let outcome = run(&host, call, allow(RulePrincipal::Owner)).await.unwrap();
        assert_eq!(outcome["outcome"], "ok");
        assert_eq!(outcome["steps"], 1);
        assert_eq!(host.runs(), 1);
        let _ = signals.try_recv();
        let _ = signals.try_recv();
        assert!(host.active_tabs().is_empty());
        *link.fail.lock().unwrap() = Some(super::EffectLinkFault::After);
        let mut lost = effect("act-2", 1);
        lost.tool = BrowserTool::Act;
        lost.url = None;
        lost.batch = Some(
            nessa_browser_contracts::ActBatch::try_new(
                vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
                false,
            )
            .unwrap(),
        );
        let mut signals = host.subscribe();
        let outcome = run(&host, lost, allow(RulePrincipal::Owner)).await.unwrap();
        assert_eq!(outcome["outcome"], "unconfirmed");
        assert_eq!(host.runs(), 1);
        assert!(host.active_tabs().is_empty());
        assert!(signals.try_recv().unwrap().active);
        assert!(!signals.try_recv().unwrap().active);
    }

    #[tokio::test]
    async fn a_wired_host_refuses_off_denied_private_and_shared_without_running() {
        let off = wired(scripted(
            nessa_browser_contracts::AgentAccessMode::Off,
            true,
            true,
        ));
        let refused = run(&off, effect("off", 1), allow(RulePrincipal::Owner)).await;
        assert_eq!(refused.unwrap_err(), "browser_off");
        assert_eq!(off.runs(), 0);
        let denied = wired(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            false,
            true,
        ));
        let refused = run(&denied, effect("denied", 1), allow(RulePrincipal::Owner)).await;
        assert_eq!(refused.unwrap_err(), "host_denied");
        assert_eq!(denied.runs(), 0);
        let private = wired(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            true,
            false,
        ));
        let refused = run(&private, effect("private", 1), allow(RulePrincipal::Owner)).await;
        assert_eq!(refused.unwrap_err(), "unknown_tab");
        assert_eq!(private.runs(), 0);
        let shared_link = Arc::new(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            true,
            true,
        ));
        let shared = connect(
            Arc::new(OwnerOnly),
            Arc::clone(&shared_link) as Arc<dyn super::EffectLink>,
        );
        let mut call = effect("shared", 1);
        call.principal = RulePrincipal::Grant;
        let refused = run(&shared, call, allow(RulePrincipal::Owner)).await;
        assert_eq!(refused.unwrap_err(), "host_denied");
        assert_eq!(shared.runs(), 0);
        assert!(shared_link
            .ops
            .lock()
            .unwrap()
            .iter()
            .all(|op| op != "navigate" && op != "act"));
        let refused = run(&shared, effect("guest", 1), allow(RulePrincipal::Grant)).await;
        assert_eq!(refused.unwrap_err(), "host_denied");
        assert_eq!(shared.runs(), 0);
    }
}
