use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use nessa_browser_contracts::lifecycle::TabResidency;
use nessa_browser_contracts::{
    accept_call, accept_described, act_line, act_world_script, admission_tab, clipped_element,
    describe_line, describe_world_script, fit_screenshot, navigate_line, plant_world_script,
    policy_line, read_line, read_world_script, refusal_name, screenshot_line, view_line, ActAsk,
    ActReport, BridgeCall, Deadline, DescribeTab, Described, DescribedElement, DocumentToken,
    EffectOutcome, ElementPrints, HostAsk, Moment, NavigateAsk, NavigateReport, PageCapture,
    PageUrl, PolicyAsk, PolicyReport, PolicyRevision, PublishedSite, ReadFinish, ReadMemory,
    ReadShape, Refusal, RequestId, ShotFinish, ShotMemory, ShotWire, TabId, TimedCall, ViewReport,
    WireRead, MAX_ACT_STEPS, READ_WORLD,
};
use nessa_browser_policy::{AgentAccess, BrowserPolicy};
use serde_json::Value;

const PROFILE: &str = "browser";
const MAX_SCRIPT_BYTES: usize = 256 * 1024;

mod effects;
mod reads;

use effects::shown_element;
pub use reads::read_world;

enum Stopped {
    Late,
    Refused(&'static str),
}

#[derive(Clone)]
pub struct TabFacts {
    pub live: bool,
    pub site: Option<PublishedSite>,
    pub private: bool,
}

#[derive(Clone, Copy)]
pub struct Arrival {
    pub waited: Duration,
    pub wall: SystemTime,
}

impl Arrival {
    fn too_late(self, allowed: Duration) -> bool {
        Deadline::at(Moment::from_origin(allowed)).has_passed(Moment::from_origin(self.waited))
    }

    fn page_clock_until(self, allowed: Duration) -> u64 {
        let until = self.wall + allowed.saturating_sub(self.waited);
        until
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()
            .and_then(|since| u64::try_from(since.as_millis()).ok())
            .unwrap_or(0)
    }
}

pub enum Decision {
    Line(String),
    Extract {
        key: String,
        script: String,
        ticket: u64,
    },
    Shoot {
        key: String,
        ticket: u64,
    },
    Navigate {
        key: String,
        url: String,
        ticket: u64,
    },
    Act {
        key: String,
        script: String,
        ticket: u64,
    },
}

struct Noted {
    id: TabId,
    title: String,
    site: Option<PublishedSite>,
    front: bool,
    private: bool,
}

struct PendingRead {
    id: String,
    request: RequestId,
    tab: TabId,
    shape: ReadShape,
    site: PublishedSite,
    document: DocumentToken,
    bound: bool,
}

enum Commit {
    Read {
        pending: PendingRead,
        attempt: Attempt,
    },
    Shot {
        id: String,
        request: RequestId,
        tab: TabId,
        site: PublishedSite,
        image: Option<nessa_browser_contracts::ScreenshotResult>,
    },
    Navigate {
        id: String,
        request: RequestId,
        tab: TabId,
        document: DocumentToken,
        site: PublishedSite,
        search: String,
        fragment: String,
    },
    Act {
        id: String,
        request: RequestId,
        tab: TabId,
        site: PublishedSite,
    },
}

enum Attempt {
    Page {
        document: DocumentToken,
        capture: PageCapture,
    },
    Refused(Refusal),
    Code(&'static str),
    Unconfirmed,
}

pub struct AgentDesk {
    policy: Option<BrowserPolicy>,
    scopes: HashMap<String, Vec<Noted>>,
    keys: HashMap<TabId, String>,
    reads: ReadMemory,
    shots: ShotMemory,
    next_document: u64,
    next_ticket: u64,
    inflight: HashMap<String, u64>,
    commits: HashMap<u64, Commit>,
    documents: HashMap<TabId, DocumentToken>,
    shown: HashMap<RequestId, Shown>,
}

struct Shown {
    tab: TabId,
    document: DocumentToken,
    prints: ElementPrints,
    answer: DescribeAnswer,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DescribeQuery {
    pub tab: String,
    pub document: String,
    pub request: String,
    pub elements: Vec<u32>,
}

pub enum DescribeStep {
    Run(DescribeRun),
    Replay(DescribeAnswer),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DescribeAnswer {
    Elements { elements: Vec<ShownElement> },
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownElement {
    pub element: u32,
    pub role: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labelled: Option<String>,
    pub hidden: bool,
}

pub struct DescribeRun {
    pub key: String,
    pub script: String,
    pub tab: TabId,
    pub document: DocumentToken,
    pub request: RequestId,
}

const MAX_SHOWN: usize = 64;

impl Default for AgentDesk {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentDesk {
    pub fn new() -> Self {
        Self {
            policy: None,
            scopes: HashMap::new(),
            keys: HashMap::new(),
            reads: ReadMemory::new(),
            shots: ShotMemory::new(),
            next_document: 1,
            next_ticket: 1,
            inflight: HashMap::new(),
            commits: HashMap::new(),
            documents: HashMap::new(),
            shown: HashMap::new(),
        }
    }

    pub fn describe_run(&self, query: &DescribeQuery) -> Option<DescribeStep> {
        let tab = TabId::parse(&query.tab).ok()?;
        let document = DocumentToken::parse(&query.document).ok()?;
        let request = RequestId::parse(&query.request).ok()?;
        if self.documents.get(&tab) != Some(&document) || query.elements.len() > MAX_ACT_STEPS {
            return None;
        }
        if let Some(shown) = self.shown.get(&request) {
            return (shown.tab == tab && shown.document == document)
                .then(|| DescribeStep::Replay(shown.answer.clone()));
        }
        let key = self.keys.get(&tab)?.clone();
        let mut wanted: Vec<u32> = query.elements.iter().copied().filter(|n| *n > 0).collect();
        wanted.sort_unstable();
        wanted.dedup();
        Some(DescribeStep::Run(DescribeRun {
            key,
            script: describe_world_script(document, &wanted),
            tab,
            document,
            request,
        }))
    }

    pub fn described(&mut self, run: &DescribeRun, raw: &str) -> DescribeAnswer {
        let Some(Described::Elements { found, .. }) = accept_described(raw) else {
            return DescribeAnswer::Unavailable;
        };
        if self.documents.get(&run.tab) != Some(&run.document) {
            return DescribeAnswer::Unavailable;
        }
        if let Some(shown) = self.shown.get(&run.request) {
            return if shown.tab == run.tab && shown.document == run.document {
                shown.answer.clone()
            } else {
                DescribeAnswer::Unavailable
            };
        }
        if self.shown.len() >= MAX_SHOWN {
            let documents = &self.documents;
            self.shown
                .retain(|_, shown| documents.get(&shown.tab) == Some(&shown.document));
            if self.shown.len() >= MAX_SHOWN {
                return DescribeAnswer::Unavailable;
            }
        }
        let prints = found
            .iter()
            .map(|element| (element.element, element.print.clone()))
            .collect();
        let answer = DescribeAnswer::Elements {
            elements: found.into_iter().map(shown_element).collect(),
        };
        self.shown.insert(
            run.request.clone(),
            Shown {
                tab: run.tab,
                document: run.document,
                prints,
                answer: answer.clone(),
            },
        );
        answer
    }

    fn prints_for(&mut self, ask: &ActAsk) -> ElementPrints {
        match self.shown.remove(&ask.request) {
            Some(shown) if shown.tab == ask.tab && shown.document == ask.document => shown.prints,
            _ => ElementPrints::new(),
        }
    }

    pub fn set_policy(&mut self, policy: Option<BrowserPolicy>) {
        self.policy = policy;
    }

    pub fn note_show(&mut self, key: &str, tab: &str) {
        let Ok(tab) = TabId::parse(tab) else {
            return;
        };
        self.keys.retain(|_, existing| existing != key);
        self.keys.insert(tab, key.to_owned());
    }

    pub fn key_of(&self, tab: TabId) -> Option<&str> {
        self.keys.get(&tab).map(String::as_str)
    }

    pub fn ticket_tab(&self, ticket: u64) -> Option<TabId> {
        match self.commits.get(&ticket) {
            Some(Commit::Read { pending, .. }) => Some(pending.tab),
            Some(Commit::Shot { tab, .. })
            | Some(Commit::Navigate { tab, .. })
            | Some(Commit::Act { tab, .. }) => Some(*tab),
            None => None,
        }
    }

    pub fn bindings(&self) -> Vec<(TabId, String)> {
        self.keys
            .iter()
            .map(|(tab, key)| (*tab, key.clone()))
            .collect()
    }

    pub fn abandon_ticket(&mut self, ticket: u64) {
        if let Some(id) = self
            .inflight
            .iter()
            .find(|(_, existing)| **existing == ticket)
            .map(|(id, _)| id.clone())
        {
            self.abandon(&serde_json::json!({"id": id}).to_string());
        }
    }

    pub fn note_close(&mut self, key: &str) {
        self.keys.retain(|_, existing| existing != key);
        let keys = &self.keys;
        self.shown.retain(|_, shown| keys.contains_key(&shown.tab));
    }

    pub fn publish(&mut self, scope: &str, tabs: Vec<Value>) {
        let mut noted = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for tab in tabs {
            let Some(id) = tab.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Ok(id) = TabId::parse(id) else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let title = clean_title(tab.get("title").and_then(Value::as_str).unwrap_or(""));
            let url = tab.get("url").and_then(Value::as_str).unwrap_or("");
            let site = if url.is_empty() {
                None
            } else {
                let Some(site) = publish_url(url) else {
                    continue;
                };
                Some(site)
            };
            let front = tab.get("front").and_then(Value::as_bool).unwrap_or(false);
            let private = tab.get("private").and_then(Value::as_bool).unwrap_or(false);
            noted.push(Noted {
                id,
                title,
                site,
                front,
                private,
            });
        }
        if noted.is_empty() {
            self.scopes.remove(scope);
        } else {
            self.scopes.insert(scope.to_owned(), noted);
        }
    }

    pub fn handle(
        &mut self,
        line: &str,
        arrival: Arrival,
        facts: impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        let call = match accept_call(line) {
            Ok(call) => call,
            Err(_) => return Decision::Line(String::new()),
        };
        match call {
            BridgeCall::Describe { id } => Decision::Line(self.describe(&id, &facts)),
            BridgeCall::Read(ask) => self.read(ask, arrival, &facts),
            BridgeCall::Screenshot(ask) => self.shot(ask, arrival, &facts),
            BridgeCall::Policy(ask) => Decision::Line(self.policy_answer(&ask)),
            BridgeCall::View { id, tab } => Decision::Line(self.view_answer(&id, tab, &facts)),
            BridgeCall::Navigate(ask) => self.begin_navigate(ask, arrival, &facts),
            BridgeCall::Act(ask) => self.begin_act(ask, arrival, &facts),
        }
    }

    pub fn message_ticket(&self, message: &str) -> Option<u64> {
        let id = serde_json::from_str::<Value>(message)
            .ok()
            .and_then(|value| value.get("id").and_then(Value::as_str).map(str::to_owned))?;
        self.inflight.get(&id).copied()
    }

    pub fn abandon(&mut self, message: &str) {
        let Some(ticket) = self.message_ticket(message) else {
            return;
        };
        self.store(ticket, false);
    }

    pub fn ack(&mut self, message: &str) {
        let Some(ticket) = self.message_ticket(message) else {
            return;
        };
        self.store(ticket, true);
    }

    fn store(&mut self, ticket: u64, sent: bool) {
        let Some(commit) = self.commits.remove(&ticket) else {
            return;
        };
        match commit {
            Commit::Read { pending, attempt } => {
                self.inflight.remove(&pending.id);
                let attempt = if sent { attempt } else { Attempt::Unconfirmed };
                match attempt {
                    Attempt::Page { document, capture } => {
                        let _ = self.reads.finish(
                            &pending.request,
                            pending.tab,
                            document,
                            pending.shape,
                            ReadFinish::Page(&capture),
                        );
                    }
                    Attempt::Refused(reason) => {
                        let _ = self.reads.finish(
                            &pending.request,
                            pending.tab,
                            pending.document,
                            pending.shape,
                            ReadFinish::Refused(reason),
                        );
                    }
                    Attempt::Code(_) | Attempt::Unconfirmed => {
                        let _ = self.reads.finish(
                            &pending.request,
                            pending.tab,
                            pending.document,
                            pending.shape,
                            ReadFinish::Unconfirmed,
                        );
                    }
                }
            }
            Commit::Shot {
                id, request, image, ..
            } => {
                self.inflight.remove(&id);
                let finish = match (sent, image) {
                    (true, Some(image)) => ShotFinish::Image(image),
                    _ => ShotFinish::Unconfirmed,
                };
                let _ = self.shots.finish(&request, finish);
            }
            Commit::Navigate { id, .. } | Commit::Act { id, .. } => {
                self.inflight.remove(&id);
            }
        }
    }

    fn describe(&self, id: &str, facts: &impl Fn(TabId) -> TabFacts) -> String {
        let (access, revision) = self.access();
        let mut tabs = Vec::new();
        let mut allowed = Vec::new();
        let mut active = None;
        let mut seen = std::collections::HashSet::new();
        for noted in self.scopes.values().flatten() {
            if !seen.insert(noted.id) {
                continue;
            }
            let fact = facts(noted.id);
            if noted.private || fact.private {
                continue;
            }
            let site = fact.site.clone().or_else(|| noted.site.clone());
            if let Some(site) = site.as_ref() {
                if !self.permits(site) {
                    continue;
                }
                if let Some(host) = site.grant_host() {
                    if !allowed.iter().any(|kept: &String| kept == host) {
                        allowed.push(host.to_owned());
                    }
                }
            }
            if noted.front && active.is_none() {
                active = Some(noted.id);
            }
            tabs.push(DescribeTab {
                id: noted.id,
                title: noted.title.clone(),
                site,
                incognito: false,
                profile: PROFILE.to_owned(),
                live: fact.live && self.keys.contains_key(&noted.id),
            });
        }
        let unsent = tabs.len().saturating_sub(64);
        let tabs: Vec<_> = tabs.into_iter().take(64).collect();
        if active.is_some_and(|id| !tabs.iter().any(|tab| tab.id == id)) {
            active = None;
        }
        describe_line(id, access, revision, &allowed, &tabs, unsent, active)
    }

    fn gate(&self, ask: &HostAsk, arrival: Arrival, live: bool) -> Result<(), Stopped> {
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Err(Stopped::Refused("browser_off"));
        }
        let timed = TimedCall::new(
            ask.request.clone(),
            PolicyRevision::new(ask.revision),
            PolicyRevision::new(revision),
            Deadline::at(Moment::from_origin(ask.allowed)),
            Moment::from_origin(arrival.waited),
        );
        let view = nessa_browser_contracts::TabView {
            residency: if live && self.keys.contains_key(&ask.tab) {
                TabResidency::Live
            } else if self.listed(ask.tab) {
                TabResidency::Parked
            } else {
                TabResidency::Closed
            },
            document: ask
                .document
                .unwrap_or_else(|| DocumentToken::from_number(0)),
        };
        let known = self.listed(ask.tab).then_some(view);
        match admission_tab(&timed, known.as_ref(), false) {
            nessa_browser_contracts::Admission::Proceed => {}
            nessa_browser_contracts::Admission::Expired => return Err(Stopped::Late),
            nessa_browser_contracts::Admission::Refuse(reason) => {
                return Err(Stopped::Refused(refusal_name(reason)));
            }
        }
        if !self.permits(&ask.site) {
            return Err(Stopped::Refused("host_denied"));
        }
        Ok(())
    }

    fn listed(&self, tab: TabId) -> bool {
        self.scopes.values().flatten().any(|noted| noted.id == tab)
    }

    fn access(&self) -> (nessa_browser_contracts::AgentAccessMode, u64) {
        match &self.policy {
            Some(policy) => (
                match policy.agent_access() {
                    AgentAccess::On => nessa_browser_contracts::AgentAccessMode::On,
                    AgentAccess::LocalGatewayOnly => {
                        nessa_browser_contracts::AgentAccessMode::LocalGatewayOnly
                    }
                    AgentAccess::Off => nessa_browser_contracts::AgentAccessMode::Off,
                },
                policy.revision().get(),
            ),
            None => (nessa_browser_contracts::AgentAccessMode::Off, 0),
        }
    }

    fn permits(&self, site: &PublishedSite) -> bool {
        let Some(policy) = &self.policy else {
            return false;
        };
        if policy.agent_access() == AgentAccess::Off {
            return false;
        }
        let Some(host) = site.grant_host() else {
            return false;
        };
        let port = if site.scheme() == "http" { 80 } else { 443 };
        policy.allows(host, port)
    }

    fn mint(&mut self) -> DocumentToken {
        let number = self.next_document;
        self.next_document = self.next_document.saturating_add(1);
        DocumentToken::from_number(number)
    }

    fn ticket(&mut self) -> u64 {
        let ticket = self.next_ticket;
        self.next_ticket = self.next_ticket.saturating_add(1);
        ticket
    }
}

pub fn published_address(text: &str) -> Option<PublishedSite> {
    publish_url(text)
}

fn publish_url(text: &str) -> Option<PublishedSite> {
    let site = PublishedSite::from_page(&PageUrl::parse(text).ok()?);
    let host = site.grant_host()?;
    if host.eq_ignore_ascii_case("localhost") || !host.contains('.') {
        return None;
    }
    Some(site)
}

fn clean_title(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control())
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests;
