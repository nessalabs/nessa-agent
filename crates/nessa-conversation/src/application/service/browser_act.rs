use std::sync::{Arc, Mutex};
use std::time::Duration;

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
use nessa_sdk::application::agent_execution::permissions::{
    PermissionCaller, PermissionRules, RememberRequest,
};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;
use nessa_sdk::domain::agent_execution::executions::Initiator;
use nessa_sdk::domain::agent_execution::permissions::PermissionEffect;
use serde_json::{json, Value};
use tokio::sync::{broadcast, watch};

use super::browser_card::{ask_browser_card, BrowserCard};
use super::browser_reads::chat_access;
use super::running::running_turn;
use super::ConversationService;
use crate::application::app_reviews::{ReviewAsk, APP_REVIEW_DEADLINE};
use crate::application::RulePrincipal;
use crate::application::{
    load_conversation, open_browser_bridge, recheck_browser_send, BrowserFacts,
    BrowserPolicyEvaluator, BrowserSend, OpenBrowserBridge,
};
use crate::application::{BrowserCardAnswer, CardAnswerer};
use crate::domain::{AgentAccess, BrowserTool, ChatAccess, GrantBasis, GrantInitiator, Site};
use crate::timer::{clock, Moment};
use nessa_protocol::conversation::domain::ConversationId;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserActAudit {
    pub request_id: String,
    pub site: String,
    pub tool: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub ran: bool,
    pub principal_id: String,
    pub answered_by: Option<String>,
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
    audit: Mutex<Vec<BrowserActAudit>>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersonAnswer {
    Allow {
        by: CardAnswerer,
        keep: Option<KeepSite>,
    },
    Deny {
        by: CardAnswerer,
    },
    Stop,
    Unasked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeepSite {
    pub execution: ExecutionId,
    pub conversation: String,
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
    pub mode: ChatAccess,
    pub principal: RulePrincipal,
    pub workspace: String,
    pub source: String,
    pub initiator: GrantInitiator,
}

struct Flight {
    request: RequestId,
    kind: EffectKind,
    entered: bool,
    closed: bool,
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
            audit: Mutex::new(Vec::new()),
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
        link: Arc<dyn EffectLink>,
    ) -> Self {
        let mut host = Self::new(policy, rules, clock);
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

    #[cfg(test)]
    pub fn audits(&self) -> Vec<BrowserActAudit> {
        self.audit
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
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
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = PersonAnswer>,
    ) -> Result<Value, String> {
        let kind = kind_of(effect.tool).ok_or_else(|| "invalid_request".to_owned())?;
        if effect.tool == BrowserTool::Navigate && effect.url.is_none() {
            return Err("invalid_request".to_owned());
        }
        if effect.tool == BrowserTool::Act && effect.batch.is_none() {
            return Err("invalid_request".to_owned());
        }
        if effect.batch.as_ref().is_some_and(ActBatch::read_after) {
            return Err("read_unavailable".to_owned());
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
                },
            },
            Begin::Busy => return Err("request_in_flight".to_owned()),
            Begin::Navigate(outcome) => {
                self.note(&effect, "settled", "stored", self.ran(&effect.request));
                return Ok(navigate_json(&outcome));
            }
            Begin::Act(outcome) => {
                self.note(&effect, "settled", "stored", self.ran(&effect.request));
                return Ok(act_json(&outcome));
            }
            Begin::Conflict => {
                return Ok(json!({
                    "outcome": "refused",
                    "requestId": effect.request.as_str(),
                    "reason": "request_conflict",
                }));
            }
        };
        self.drive(&effect, &mut guard.flight, stop, ask).await
    }

    async fn drive(
        &self,
        effect: &BrowserEffect,
        flight: &mut Flight,
        stop: &mut watch::Receiver<bool>,
        ask: impl std::future::Future<Output = PersonAnswer>,
    ) -> Result<Value, String> {
        let budget = *self
            .budget
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let started = self.clock.now();
        let deadline = Deadline::at(started + budget);
        if *stop.borrow() || deadline.has_passed(self.clock.now()) {
            return Ok(self.expire(effect, flight, deadline));
        }
        if let Err(code) = self.prepare(effect) {
            self.release(flight);
            return Err(code);
        }
        let sites = self
            .sites
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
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
                    mode: effect.mode,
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
                return Err(refusal.code().to_owned());
            }
        };
        let (grant, sender) = if matches!(grant.basis(), GrantBasis::Review) {
            tokio::pin!(ask);
            let answer = tokio::select! {
                biased;
                _ = stop.wait_for(|stopped| *stopped) => PersonAnswer::Stop,
                answer = &mut ask => answer,
            };
            if deadline.has_passed(self.clock.now()) || matches!(answer, PersonAnswer::Stop) {
                return Ok(self.expire(effect, flight, deadline));
            }
            let (answerer, keep) = match answer {
                PersonAnswer::Allow { by, keep } => (by, keep),
                PersonAnswer::Deny { by } => {
                    self.note_answer(effect, "declined", &by);
                    self.release(flight);
                    return Ok(json!({
                        "outcome": "denied",
                        "requestId": effect.request.as_str(),
                    }));
                }
                PersonAnswer::Stop | PersonAnswer::Unasked => {
                    self.release(flight);
                    return Err("not_asked".to_owned());
                }
            };
            let Ok(grant) = grant.answer() else {
                self.release(flight);
                return Err("not_asked".to_owned());
            };
            match keep {
                Some(keep) => {
                    let kept = self.keep_site(effect, grant.site(), &answerer, &keep);
                    self.note_answer(
                        effect,
                        if kept {
                            "allowed_always"
                        } else {
                            "allowed_rule_refused"
                        },
                        &answerer,
                    );
                }
                None => self.note_answer(effect, "allowed", &answerer),
            }
            (grant, answerer.principal())
        } else {
            (grant, effect.principal)
        };
        let sites = match self.prepare(effect) {
            Ok(sites) => sites,
            Err(code) => {
                self.release(flight);
                return Err(code);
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
                    mode: effect.mode,
                    workspace: &effect.workspace,
                    source: &effect.source,
                },
            },
        ) {
            self.release(flight);
            return Err(refusal.code().to_owned());
        }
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
        Ok(outcome)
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
        self.note(effect, "pending", "started", false);
        let armed = self.armed(effect, request);
        let mut session = self
            .session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        session.page_mut().arm(armed);
        let (value, after, ran) = match (&effect.url, &effect.batch, effect.tool) {
            (Some(url), _, BrowserTool::Navigate) => {
                let outcome = session.finish_navigate(request, url);
                let ran = session.ran(&effect.request).unwrap_or(false);
                (navigate_json(&outcome), after_of_navigate(&outcome), ran)
            }
            (_, Some(batch), BrowserTool::Act) => {
                let outcome = session.finish_act(request, batch);
                let ran = session.ran(&effect.request).unwrap_or(false);
                (act_json(&outcome), after_of_act(&outcome), ran)
            }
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
        self.note(effect, "started", after, ran);
        value
    }

    fn release(&self, flight: &mut Flight) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .release(&flight.request);
        flight.closed = true;
    }

    fn ran(&self, request: &RequestId) -> bool {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .ran(request)
            .unwrap_or(false)
    }

    fn release_unreserved(&self, effect: &BrowserEffect) {
        self.session
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .release(&effect.request);
    }

    fn note(&self, effect: &BrowserEffect, before: &'static str, after: &'static str, ran: bool) {
        self.audit
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(BrowserActAudit {
                request_id: effect.request.as_str().to_owned(),
                site: audit_site(&effect.site),
                tool: effect.tool.name(),
                before,
                after,
                ran,
                principal_id: effect.initiator.principal_id().to_owned(),
                answered_by: None,
            });
    }

    fn note_answer(&self, effect: &BrowserEffect, after: &'static str, by: &CardAnswerer) {
        self.audit
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(BrowserActAudit {
                request_id: effect.request.as_str().to_owned(),
                site: audit_site(&effect.site),
                tool: effect.tool.name(),
                before: "pending",
                after,
                ran: false,
                principal_id: effect.initiator.principal_id().to_owned(),
                answered_by: Some(by.by.principal_id().to_owned()),
            });
    }

    fn keep_site(
        &self,
        effect: &BrowserEffect,
        site: &Site,
        by: &CardAnswerer,
        keep: &KeepSite,
    ) -> bool {
        self.rules
            .remember(RememberRequest {
                workspace: &effect.workspace,
                source: &effect.source,
                tool: effect.tool.rule_tool(),
                site: Some(site.as_str()),
                effect: PermissionEffect::Allow,
                granted_by: &by.by,
                caller: match by.principal() {
                    RulePrincipal::Owner => PermissionCaller::Owner,
                    RulePrincipal::Grant => PermissionCaller::Grant,
                },
                execution_id: &keep.execution,
                conversation_id: &keep.conversation,
            })
            .is_ok()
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

fn after_of_navigate(outcome: &EffectOutcome<Navigated>) -> &'static str {
    match outcome {
        EffectOutcome::Ok { .. } => "ok",
        EffectOutcome::Refused { .. } => "refused",
        EffectOutcome::Unconfirmed { .. } => "unconfirmed",
    }
}

fn after_of_act(outcome: &EffectOutcome<nessa_browser_contracts::bridge::Acted>) -> &'static str {
    match outcome {
        EffectOutcome::Ok { .. } => "ok",
        EffectOutcome::Refused { .. } => "refused",
        EffectOutcome::Unconfirmed { .. } => "unconfirmed",
    }
}

fn reason_code(reason: nessa_browser_contracts::bridge::Refusal) -> &'static str {
    use nessa_browser_contracts::bridge::Refusal;
    match reason {
        Refusal::DocumentMismatch => "document_mismatch",
        Refusal::TabNotLive => "tab_not_live",
        Refusal::RevisionNotApplied => "revision_not_applied",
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
        link: Arc<dyn EffectLink>,
    ) {
        let _ = self.inner.browser_acts.set(Arc::new(BrowserActs::connected(
            policy,
            rules,
            Arc::new(RuntimeActClock::new()),
            link,
        )));
    }

    pub fn subscribe_browser_agent(&self) -> Option<BrowserAgentFeed> {
        self.inner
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
    ) -> Result<Value, String> {
        let acts = self
            .inner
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
            .session_manager()
            .snapshot()
            .await
            .ok_or_else(|| "browser_unavailable".to_owned())?;
        let (_, execution, actor, initiation) =
            running_turn(&snapshot, call).ok_or_else(|| "browser_unavailable".to_owned())?;
        let mut effect = BrowserEffect {
            tool: request.tool,
            site: request.site,
            tab: request.tab,
            document: request.document,
            request: request.request,
            url: request.url,
            batch: request.batch,
            mode: ChatAccess::Ask,
            principal: RulePrincipal::Owner,
            workspace: String::new(),
            source: String::new(),
            initiator: GrantInitiator::new("pending", "pending", call)
                .ok_or_else(|| "invalid_request".to_owned())?,
        };
        let record = load_conversation(self.inner.metadata.as_ref(), source)
            .await
            .map_err(|_| "browser_unavailable".to_owned())?
            .ok_or_else(|| "not_found".to_owned())?;
        if record.deletion().is_some() {
            return Err("browser_forbidden".to_owned());
        }
        effect.mode = chat_access(record.approval_mode());
        effect.principal = match initiation.initiator() {
            Initiator::Owner => RulePrincipal::Owner,
            Initiator::Grant(_) | Initiator::Shared(_) => RulePrincipal::Grant,
            Initiator::Agent(_) => return Err("not_owner".to_owned()),
        };
        (effect.workspace, effect.source) = self.rule_scope(&record).await;
        effect.initiator = GrantInitiator::new(actor.principal_id(), actor.surface_id(), call)
            .ok_or_else(|| "invalid_request".to_owned())?;
        let review_effect = effect.site.clone();
        let tool_name = effect.tool.name();
        let execution_id = execution.as_str().to_owned();
        let call_id = call.to_owned();
        let shown = json!({
            "tool": tool_name,
            "site": audit_site(&review_effect),
            "tab": effect.tab.to_string(),
            "url": effect.url.as_ref().map(|url| PublishedSite::from_page(url).as_str().to_owned()),
        })
        .to_string();
        let card = ask_browser_card(
            Arc::clone(&live.app_reviews),
            live.app_epoch,
            BrowserCard {
                ask: ReviewAsk::BrowserEffect,
                execution: execution_id,
                call: call_id,
                tool: tool_name,
                arguments: shown,
            },
            stop.clone(),
        );
        let conversation = source.to_string();
        let execution = execution.clone();
        let ask = async move {
            match card.await {
                BrowserCardAnswer::Allow { by } => PersonAnswer::Allow { by, keep: None },
                BrowserCardAnswer::AllowSite { by } => PersonAnswer::Allow {
                    by,
                    keep: Some(KeepSite {
                        execution,
                        conversation,
                    }),
                },
                BrowserCardAnswer::Deny { by } => PersonAnswer::Deny { by },
                BrowserCardAnswer::Ended { .. } => PersonAnswer::Stop,
                BrowserCardAnswer::NotShown { .. } => PersonAnswer::Unasked,
            }
        };
        acts.perform(effect, stop, ask).await
    }
}

#[cfg(unix)]
pub fn site_host(url: &PageUrl) -> Option<String> {
    let parsed = url::Url::parse(url.as_str()).ok()?;
    let host = parsed.host_str()?.to_owned();
    Site::parse(&host).map(|_| host)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use nessa_browser_contracts::bridge::PageFault;
    use nessa_browser_contracts::identity::{DocumentToken, RequestId, TabId};
    use nessa_browser_contracts::page::PageUrl;
    use nessa_sdk::application::agent_execution::permissions::{
        ActionContext, ApprovalRuleReference, IdlePermissionRules, PermissionCaller,
        PermissionRules, RememberError, RememberRequest, SettledRule,
    };
    use nessa_sdk::domain::agent_execution::executions::ExecutionId;
    use nessa_sdk::domain::agent_execution::permissions::PermissionEffect;
    use nessa_timer::Moment;
    use tokio::sync::watch;

    use super::{
        ActClock, BrowserActs, BrowserEffect, BrowserSiteSet, BrowserTool, CardAnswerer,
        ChatAccess, GrantInitiator, KeepSite, PersonAnswer, RulePrincipal, Site,
    };
    use crate::application::{
        BrowserDecision, BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview,
        BrowserUse,
    };
    use crate::domain::AgentAccess;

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
                rules: vec!["browser.skip_review.full_read".to_owned()],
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

    fn allow(principal: RulePrincipal) -> PersonAnswer {
        PersonAnswer::Allow {
            by: answerer(principal),
            keep: None,
        }
    }

    fn deny() -> PersonAnswer {
        PersonAnswer::Deny {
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
            mode: ChatAccess::Full,
            principal: RulePrincipal::Owner,
            workspace: "/work".to_owned(),
            source: "claude".to_owned(),
            initiator: GrantInitiator::new("owner", "surface", "request").unwrap(),
        }
    }

    fn host(
        policy: Arc<dyn BrowserPolicyEvaluator>,
        rules: Arc<dyn PermissionRules>,
    ) -> BrowserActs {
        let clock = Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        });
        let host = BrowserActs::new(policy, rules, clock);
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
        host: &BrowserActs,
        effect: BrowserEffect,
        answer: PersonAnswer,
    ) -> Result<serde_json::Value, String> {
        let (_tx, mut stop) = watch::channel(false);
        host.perform(effect, &mut stop, async move { answer }).await
    }

    #[tokio::test]
    async fn a_reconnect_snapshot_starts_with_a_reset() {
        let acts = Arc::new(host(ask_review(), Arc::new(IdlePermissionRules)));
        let feed = super::BrowserAgentFeed {
            receiver: acts.subscribe(),
            acts: Arc::clone(&acts),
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
            .any(|row| row.after == "ok" && row.ran));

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
        assert_eq!(asked_host.runs(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 2);

        let again = run(&asked_host, effect("full", 1), allow(RulePrincipal::Owner))
            .await
            .unwrap();
        assert_eq!(again["outcome"], "ok");
        assert_eq!(asked_host.runs(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 2);

        for skipping in [
            host(Arc::new(AllowSkip), Arc::new(IdlePermissionRules)),
            host(ask_review(), Arc::new(AllowRules)),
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
            assert!(skipping
                .audits()
                .iter()
                .all(|row| row.answered_by.is_none()));
        }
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
            PersonAnswer::Allow {
                by: answerer(RulePrincipal::Owner),
                keep: Some(KeepSite {
                    execution: ExecutionId::new("turn-1").unwrap(),
                    conversation: "conversation".to_owned(),
                }),
            },
        )
        .await
        .unwrap();
        assert_eq!(ran["outcome"], "ok");
        let kept = rules.kept.lock().unwrap().clone();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "browser_navigate");
        assert_eq!(kept[0].2, "/work");
        assert_eq!(kept[0].3, "claude");
        assert_eq!(kept[0].1.as_deref(), Some("wiki.corp.example"));
        let answered = acts
            .audits()
            .into_iter()
            .find(|row| row.answered_by.is_some())
            .unwrap();
        assert_eq!(answered.after, "allowed_always");
        assert_eq!(answered.answered_by.as_deref(), Some("owner"));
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
            .any(|row| row.after == "unconfirmed" && row.ran));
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
                rules: vec!["browser.skip_review.full_read".to_owned()],
            })
        }
    }

    fn wired(scripted: Scripted) -> BrowserActs {
        let clock = Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        });
        BrowserActs::connected(
            Arc::new(OwnerOnly),
            Arc::new(IdlePermissionRules),
            clock,
            Arc::new(scripted),
        )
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
        let clock = Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        });
        let host = BrowserActs::connected(
            ask_review(),
            Arc::new(IdlePermissionRules),
            clock,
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
        assert!(host.audits().iter().all(|row| !row.site.contains('?')));
    }

    #[tokio::test]
    async fn a_wired_act_runs_and_a_lost_answer_clears_the_tint() {
        let link = Arc::new(scripted(
            nessa_browser_contracts::AgentAccessMode::On,
            true,
            true,
        ));
        let clock = Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        });
        let host = BrowserActs::connected(
            ask_review(),
            Arc::new(IdlePermissionRules),
            clock,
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
        let clock = Arc::new(Manual {
            now: std::sync::Mutex::new(Moment::from_origin(Duration::ZERO)),
        });
        let shared = BrowserActs::connected(
            Arc::new(OwnerOnly),
            Arc::new(IdlePermissionRules),
            clock,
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
