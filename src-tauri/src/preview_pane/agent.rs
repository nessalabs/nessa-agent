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

#[derive(Clone)]
pub(super) struct TabFacts {
    pub live: bool,
    pub site: Option<PublishedSite>,
    pub private: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Arrival {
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

pub(super) enum Decision {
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

pub(super) struct AgentDesk {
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

pub(super) struct DescribeRun {
    pub key: String,
    pub script: String,
    pub tab: TabId,
    pub document: DocumentToken,
    pub request: RequestId,
}

const MAX_SHOWN: usize = 64;

impl AgentDesk {
    pub(super) fn new() -> Self {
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

    pub(super) fn describe_run(&self, query: &DescribeQuery) -> Option<DescribeStep> {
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

    pub(super) fn described(&mut self, run: &DescribeRun, raw: &str) -> DescribeAnswer {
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

    pub(super) fn set_policy(&mut self, policy: Option<BrowserPolicy>) {
        self.policy = policy;
    }

    pub(super) fn note_show(&mut self, key: &str, tab: &str) {
        let Ok(tab) = TabId::parse(tab) else {
            return;
        };
        self.keys.retain(|_, existing| existing != key);
        self.keys.insert(tab, key.to_owned());
    }

    pub(super) fn key_of(&self, tab: TabId) -> Option<&str> {
        self.keys.get(&tab).map(String::as_str)
    }

    pub(super) fn ticket_tab(&self, ticket: u64) -> Option<TabId> {
        match self.commits.get(&ticket) {
            Some(Commit::Read { pending, .. }) => Some(pending.tab),
            Some(Commit::Shot { tab, .. })
            | Some(Commit::Navigate { tab, .. })
            | Some(Commit::Act { tab, .. }) => Some(*tab),
            None => None,
        }
    }

    pub(super) fn bindings(&self) -> Vec<(TabId, String)> {
        self.keys
            .iter()
            .map(|(tab, key)| (*tab, key.clone()))
            .collect()
    }

    pub(super) fn abandon_ticket(&mut self, ticket: u64) {
        if let Some(id) = self
            .inflight
            .iter()
            .find(|(_, existing)| **existing == ticket)
            .map(|(id, _)| id.clone())
        {
            self.abandon(&serde_json::json!({"id": id}).to_string());
        }
    }

    pub(super) fn note_close(&mut self, key: &str) {
        self.keys.retain(|_, existing| existing != key);
        let keys = &self.keys;
        self.shown.retain(|_, shown| keys.contains_key(&shown.tab));
    }

    pub(super) fn publish(&mut self, scope: &str, tabs: Vec<Value>) {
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

    pub(super) fn handle(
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

    pub(super) fn complete_read(
        &mut self,
        ticket: u64,
        raw: &str,
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(expected) = self.commits.get(&ticket).and_then(|commit| match commit {
            Commit::Read { pending, .. } => Some(pending.site.clone()),
            Commit::Shot { .. } | Commit::Navigate { .. } | Commit::Act { .. } => None,
        }) else {
            return String::new();
        };
        if !raw.is_empty() && !current.is_some_and(|site| site.same_origin(&expected)) {
            return self.refuse_read_ticket(ticket, "site_changed");
        }
        let Some(Commit::Read { pending, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        let bound = pending.bound;
        let expected = pending.document;
        let parsed = parse_capture(raw, expected, bound);
        let remembered =
            if let Some(Commit::Read { pending, attempt }) = self.commits.get_mut(&ticket) {
                *attempt = match parsed {
                    Ok((document, capture)) => Attempt::Page { document, capture },
                    Err("unconfirmed") => Attempt::Unconfirmed,
                    Err("document_mismatch") => Attempt::Refused(Refusal::DocumentMismatch),
                    Err(code) => Attempt::Code(code),
                };
                match attempt {
                    Attempt::Page { document, .. } => Some((pending.tab, *document)),
                    _ => None,
                }
            } else {
                None
            };
        if let Some((tab, document)) = remembered {
            self.documents.insert(tab, document);
        }
        match self.commits.get(&ticket) {
            Some(Commit::Read { pending, attempt }) => match attempt {
                Attempt::Page { document, capture } => {
                    let body = nessa_browser_contracts::present_against(
                        *document,
                        pending.shape,
                        capture,
                        self.reads.baseline(pending.tab),
                    );
                    read_line(
                        &pending.id,
                        &WireRead::Delivered {
                            request: pending.request.clone(),
                            site: Some(pending.site.clone()),
                            body,
                        },
                    )
                }
                Attempt::Refused(reason) => {
                    refused_read(&pending.id, &pending.request, refusal_name(*reason))
                }
                Attempt::Code(code) => refused_read(&pending.id, &pending.request, code),
                Attempt::Unconfirmed => read_line(
                    &pending.id,
                    &WireRead::Unconfirmed {
                        request: pending.request.clone(),
                    },
                ),
            },
            _ => String::new(),
        }
    }

    pub(super) fn shot_site(&self, ticket: u64) -> Option<PublishedSite> {
        match self.commits.get(&ticket) {
            Some(Commit::Shot { site, .. }) => Some(site.clone()),
            _ => None,
        }
    }

    pub(super) fn complete_shot(
        &mut self,
        ticket: u64,
        bytes: &[u8],
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(expected) = self.shot_site(ticket) else {
            return String::new();
        };
        if !current.is_some_and(|site| site.same_origin(&expected)) {
            return self.refuse_shot_ticket(ticket);
        }
        let Some(Commit::Shot { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let fitted = fit_screenshot(bytes).ok();
        let line = match &fitted {
            Some(image) => screenshot_line(
                &id,
                &ShotWire::Delivered {
                    request: request.clone(),
                    image: image.clone(),
                },
            ),
            None => screenshot_line(
                &id,
                &ShotWire::Refused {
                    request,
                    code: "image_rejected".to_owned(),
                },
            ),
        };
        if let Some(Commit::Shot { image, .. }) = self.commits.get_mut(&ticket) {
            *image = fitted.as_ref().map(|fitted| fitted.image().clone());
        }
        line
    }

    pub(super) fn message_ticket(&self, message: &str) -> Option<u64> {
        let id = serde_json::from_str::<Value>(message)
            .ok()
            .and_then(|value| value.get("id").and_then(Value::as_str).map(str::to_owned))?;
        self.inflight.get(&id).copied()
    }

    pub(super) fn abandon(&mut self, message: &str) {
        let Some(ticket) = self.message_ticket(message) else {
            return;
        };
        self.store(ticket, false);
    }

    pub(super) fn ack(&mut self, message: &str) {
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

    fn read(
        &mut self,
        ask: HostAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if let Some(outcome) = self.reads.outcome(&ask.request) {
            return Decision::Line(read_from_outcome(&ask.id, &ask.site, outcome));
        }
        if self.inflight.contains_key(&ask.id) {
            return Decision::Line(read_line(
                &ask.id,
                &WireRead::Unconfirmed {
                    request: ask.request,
                },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(refused_read(&ask.id, &ask.request, "incognito"));
        }
        if let Some(line) = self.gate(&ask, arrival, fact.live) {
            return Decision::Line(line);
        }
        let Some(site) = fact.site else {
            return Decision::Line(refused_read(&ask.id, &ask.request, "site_changed"));
        };
        if !site.same_origin(&ask.site) {
            return Decision::Line(refused_read(&ask.id, &ask.request, "site_changed"));
        }
        let bound = ask.document.is_some();
        let document = match ask.document {
            Some(token) => token,
            None => self.mint(),
        };
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(refused_read(&ask.id, &ask.request, "tab_not_live"));
        };
        let script = read_world_script(ask.document, document);
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Read {
                pending: PendingRead {
                    id: ask.id,
                    request: ask.request,
                    tab: ask.tab,
                    shape: ask.shape,
                    site,
                    document,
                    bound,
                },
                attempt: Attempt::Unconfirmed,
            },
        );
        Decision::Extract {
            key,
            script,
            ticket,
        }
    }

    fn shot(
        &mut self,
        ask: HostAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if let Some(outcome) = self.shots.outcome(&ask.request) {
            return Decision::Line(shot_from_outcome(&ask.id, outcome));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(shot_refused(&ask, "incognito"));
        }
        if let Some(line) = self.gate(&ask, arrival, fact.live) {
            return Decision::Line(shot_refused(&ask, line_code(&line)));
        }
        let Some(site) = fact.site.filter(|site| site.same_origin(&ask.site)) else {
            return Decision::Line(shot_refused(&ask, "site_changed"));
        };
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(shot_refused(&ask, "tab_not_live"));
        };
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Shot {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                site,
                image: None,
            },
        );
        Decision::Shoot { key, ticket }
    }

    fn gate(&self, ask: &HostAsk, arrival: Arrival, live: bool) -> Option<String> {
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Some(refused_read(&ask.id, &ask.request, "browser_off"));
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
            nessa_browser_contracts::Admission::Expired => {
                return Some(read_line(
                    &ask.id,
                    &WireRead::Unconfirmed {
                        request: ask.request.clone(),
                    },
                ));
            }
            nessa_browser_contracts::Admission::Refuse(reason) => {
                return Some(refused_read(&ask.id, &ask.request, refusal_name(reason)));
            }
        }
        if !self.permits(&ask.site) {
            return Some(refused_read(&ask.id, &ask.request, "host_denied"));
        }
        None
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

pub(super) fn published_address(text: &str) -> Option<PublishedSite> {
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

fn parse_capture(
    raw: &str,
    expected: DocumentToken,
    bound: bool,
) -> Result<(DocumentToken, PageCapture), &'static str> {
    if raw.is_empty() || raw.len() > MAX_SCRIPT_BYTES {
        return Err("unconfirmed");
    }
    let value: Value = serde_json::from_str(raw).map_err(|_| "unconfirmed")?;
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return Err("document_mismatch");
    }
    let token = value
        .get("token")
        .and_then(Value::as_str)
        .ok_or("document_mismatch")?;
    let token = DocumentToken::parse(token).map_err(|_| "document_mismatch")?;
    if bound && token != expected {
        return Err("document_mismatch");
    }
    let text = value.get("text").and_then(Value::as_str).unwrap_or("");
    let text_omitted = value
        .get("textOmitted")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(1_000_000) as usize;
    let elements_omitted = value
        .get("elementsOmitted")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(1_000_000) as usize;
    let mut elements = Vec::new();
    if let Some(list) = value.get("elements").and_then(Value::as_array) {
        for item in list.iter().take(200) {
            let role = item
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("generic");
            let name = item.get("name").and_then(Value::as_str).unwrap_or("");
            elements.push(clipped_element(role, name));
        }
    }
    Ok((
        token,
        PageCapture {
            text: text.to_owned(),
            elements,
            text_omitted,
            elements_omitted,
        },
    ))
}

impl AgentDesk {
    fn refuse_read_ticket(&mut self, ticket: u64, code: &'static str) -> String {
        let Some(Commit::Read { pending, attempt }) = self.commits.get_mut(&ticket) else {
            return String::new();
        };
        *attempt = Attempt::Code(code);
        refused_read(&pending.id, &pending.request, code)
    }

    fn refuse_shot_ticket(&mut self, ticket: u64) -> String {
        let Some(Commit::Shot {
            id, request, image, ..
        }) = self.commits.get_mut(&ticket)
        else {
            return String::new();
        };
        *image = None;
        screenshot_line(
            id,
            &ShotWire::Refused {
                request: request.clone(),
                code: "site_changed".to_owned(),
            },
        )
    }
}

fn refused_read(id: &str, request: &RequestId, code: &'static str) -> String {
    read_line(
        id,
        &WireRead::Refused {
            request: request.clone(),
            code: code.to_owned(),
        },
    )
}

fn shot_refused(ask: &HostAsk, code: &str) -> String {
    screenshot_line(
        &ask.id,
        &ShotWire::Refused {
            request: ask.request.clone(),
            code: code.to_owned(),
        },
    )
}

fn line_code(line: &str) -> &'static str {
    let value: Value = serde_json::from_str(line).unwrap_or(Value::Null);
    match value.get("reason").and_then(Value::as_str) {
        Some("browser_off") => "browser_off",
        Some("host_denied") => "host_denied",
        Some("document_mismatch") => "document_mismatch",
        Some("tab_not_live") => "tab_not_live",
        Some("revision_not_applied") => "revision_not_applied",
        Some("unknown_tab") => "unknown_tab",
        Some("site_changed") => "site_changed",
        Some("incognito") => "incognito",
        _ => {
            if value.get("outcome").and_then(Value::as_str) == Some("unconfirmed") {
                "unconfirmed"
            } else {
                "browser_refused"
            }
        }
    }
}

fn read_from_outcome(
    id: &str,
    site: &PublishedSite,
    outcome: EffectOutcome<nessa_browser_contracts::ReadResult>,
) -> String {
    match outcome {
        EffectOutcome::Ok { request, body } => read_line(
            id,
            &WireRead::Delivered {
                request,
                site: Some(site.clone()),
                body,
            },
        ),
        EffectOutcome::Refused { request, reason } => {
            refused_read(id, &request, refusal_name(reason))
        }
        EffectOutcome::Unconfirmed { request } => read_line(id, &WireRead::Unconfirmed { request }),
    }
}

fn shot_from_outcome(
    id: &str,
    outcome: EffectOutcome<nessa_browser_contracts::ScreenshotResult>,
) -> String {
    match outcome {
        EffectOutcome::Ok { request, body } => {
            let Some(image) = fit_screenshot(body.bytes()).ok() else {
                return screenshot_line(
                    id,
                    &ShotWire::Refused {
                        request,
                        code: "image_rejected".to_owned(),
                    },
                );
            };
            screenshot_line(id, &ShotWire::Delivered { request, image })
        }
        EffectOutcome::Refused { request, reason } => screenshot_line(
            id,
            &ShotWire::Refused {
                request,
                code: refusal_name(reason).to_owned(),
            },
        ),
        EffectOutcome::Unconfirmed { request } => {
            screenshot_line(id, &ShotWire::Unconfirmed { request })
        }
    }
}

pub(super) fn read_world() -> &'static str {
    READ_WORLD
}

impl AgentDesk {
    fn noted_private(&self, tab: TabId) -> bool {
        self.scopes
            .values()
            .flatten()
            .any(|noted| noted.id == tab && noted.private)
    }

    fn policy_answer(&self, ask: &PolicyAsk) -> String {
        let (access, revision) = self.access();
        let allowed = self.policy.as_ref().is_some_and(|policy| {
            policy.agent_access() != AgentAccess::Off && policy.allows(&ask.host, ask.port)
        });
        policy_line(
            &ask.id,
            &PolicyReport {
                access,
                revision,
                allowed,
            },
        )
    }

    fn view_answer(&self, id: &str, tab: TabId, facts: &impl Fn(TabId) -> TabFacts) -> String {
        let (_, revision) = self.access();
        let fact = facts(tab);
        let private = fact.private || self.noted_private(tab);
        let known = self.listed(tab);
        let document = self.documents.get(&tab).copied();
        let view = if private || !known || document.is_none() {
            None
        } else {
            Some(nessa_browser_contracts::TabView {
                residency: if fact.live && self.keys.contains_key(&tab) {
                    TabResidency::Live
                } else {
                    TabResidency::Parked
                },
                document: document.unwrap_or_else(|| DocumentToken::from_number(0)),
            })
        };
        let site = if private {
            None
        } else {
            fact.site.or_else(|| self.listed_site(tab))
        };
        view_line(
            id,
            &ViewReport {
                revision,
                view,
                site,
            },
        )
    }

    fn listed_site(&self, tab: TabId) -> Option<PublishedSite> {
        self.scopes
            .values()
            .flatten()
            .find(|noted| noted.id == tab)
            .and_then(|noted| noted.site.clone())
    }

    fn begin_navigate(
        &mut self,
        ask: NavigateAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if arrival.too_late(ask.allowed) {
            return Decision::Line(navigate_line(
                &ask.id,
                &ask.request,
                &NavigateReport::Unconfirmed { ran: false },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(self.navigate_refused(&ask, "incognito"));
        }
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Decision::Line(self.navigate_refused(&ask, "browser_off"));
        }
        if ask.revision != revision {
            return Decision::Line(self.navigate_refused(&ask, "revision_not_applied"));
        }
        let Some(stored) = self.documents.get(&ask.tab).copied() else {
            return Decision::Line(self.navigate_refused(&ask, "unknown_tab"));
        };
        if stored != ask.document {
            return Decision::Line(self.navigate_refused(&ask, "document_mismatch"));
        }
        if !fact.live || !self.listed(ask.tab) || !self.keys.contains_key(&ask.tab) {
            return Decision::Line(self.navigate_refused(&ask, "tab_not_live"));
        }
        let site = PublishedSite::from_page(&ask.url);
        if !self.permits(&site) {
            return Decision::Line(self.navigate_refused(&ask, "host_denied"));
        }
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(self.navigate_refused(&ask, "tab_not_live"));
        };
        let document = self.mint();
        let ticket = self.ticket();
        let (search, fragment) = page_query(&ask.url);
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Navigate {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                document,
                site,
                search,
                fragment,
            },
        );
        Decision::Navigate {
            key,
            url: ask.url.as_str().to_owned(),
            ticket,
        }
    }

    fn begin_act(
        &mut self,
        ask: ActAsk,
        arrival: Arrival,
        facts: &impl Fn(TabId) -> TabFacts,
    ) -> Decision {
        if arrival.too_late(ask.allowed) {
            return Decision::Line(act_line(
                &ask.id,
                &ask.request,
                &ActReport::Unconfirmed { ran: false },
            ));
        }
        let fact = facts(ask.tab);
        if fact.private || self.noted_private(ask.tab) {
            return Decision::Line(self.act_refused(&ask, "incognito"));
        }
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Decision::Line(self.act_refused(&ask, "browser_off"));
        }
        if ask.revision != revision {
            return Decision::Line(self.act_refused(&ask, "revision_not_applied"));
        }
        let Some(stored) = self.documents.get(&ask.tab).copied() else {
            return Decision::Line(self.act_refused(&ask, "unknown_tab"));
        };
        if stored != ask.document {
            return Decision::Line(self.act_refused(&ask, "document_mismatch"));
        }
        if !fact.live || !self.listed(ask.tab) || !self.keys.contains_key(&ask.tab) {
            return Decision::Line(self.act_refused(&ask, "tab_not_live"));
        }
        let Some(site) = fact.site.clone().filter(|site| site.same_origin(&ask.site)) else {
            return Decision::Line(self.act_refused(&ask, "site_changed"));
        };
        if !self.permits(&site) {
            return Decision::Line(self.act_refused(&ask, "host_denied"));
        }
        let Some(key) = self.keys.get(&ask.tab).cloned() else {
            return Decision::Line(self.act_refused(&ask, "tab_not_live"));
        };
        let prints = self.prints_for(&ask);
        let script = act_world_script(
            ask.document,
            &ask.batch,
            &prints,
            arrival.page_clock_until(ask.allowed),
        );
        let ticket = self.ticket();
        self.inflight.insert(ask.id.clone(), ticket);
        self.commits.insert(
            ticket,
            Commit::Act {
                id: ask.id,
                request: ask.request,
                tab: ask.tab,
                site,
            },
        );
        Decision::Act {
            key,
            script,
            ticket,
        }
    }

    pub(super) fn plant_script(&self, ticket: u64) -> String {
        let Some(Commit::Navigate {
            document,
            site,
            search,
            fragment,
            ..
        }) = self.commits.get(&ticket)
        else {
            return plant_world_script(
                DocumentToken::from_number(0),
                "https://invalid.example",
                "/",
                "",
                "",
            );
        };
        plant_world_script(
            *document,
            &site_origin(site),
            &site_path(site),
            search,
            fragment,
        )
    }

    pub(super) fn complete_navigate(&mut self, ticket: u64, raw: &str) -> String {
        let Some(Commit::Navigate {
            id,
            request,
            tab,
            document,
            site,
            ..
        }) = self.commits.get(&ticket)
        else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let tab = *tab;
        let document = *document;
        let site = site.clone();
        let report = navigate_result(raw, tab, document, &site);
        if let NavigateReport::Loaded { document, .. } = &report {
            self.documents.insert(tab, *document);
        }
        navigate_line(&id, &request, &report)
    }

    pub(super) fn refuse_navigate(&mut self, ticket: u64, code: &str) -> String {
        let Some(Commit::Navigate { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        navigate_line(
            id,
            request,
            &NavigateReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    pub(super) fn lose_navigate(&mut self, ticket: u64, ran: bool) -> String {
        let Some(Commit::Navigate { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        navigate_line(id, request, &NavigateReport::Unconfirmed { ran })
    }

    pub(super) fn refuse_act(&mut self, ticket: u64, code: &str) -> String {
        let Some(Commit::Act { id, request, .. }) = self.commits.get(&ticket) else {
            return String::new();
        };
        act_line(
            id,
            request,
            &ActReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    pub(super) fn complete_act(
        &mut self,
        ticket: u64,
        raw: &str,
        current: Option<&PublishedSite>,
    ) -> String {
        let Some(Commit::Act {
            id, request, site, ..
        }) = self.commits.get(&ticket)
        else {
            return String::new();
        };
        let id = id.clone();
        let request = request.clone();
        let site = site.clone();
        if current.is_some_and(|live| !live.same_origin(&site)) {
            return act_line(
                &id,
                &request,
                &ActReport::Refused {
                    code: "site_changed".to_owned(),
                },
            );
        }
        act_line(&id, &request, &act_result(raw))
    }

    fn navigate_refused(&self, ask: &NavigateAsk, code: &str) -> String {
        navigate_line(
            &ask.id,
            &ask.request,
            &NavigateReport::Refused {
                code: code.to_owned(),
            },
        )
    }

    fn act_refused(&self, ask: &ActAsk, code: &str) -> String {
        act_line(
            &ask.id,
            &ask.request,
            &ActReport::Refused {
                code: code.to_owned(),
            },
        )
    }
}

fn shown_element(element: DescribedElement) -> ShownElement {
    ShownElement {
        element: element.element,
        role: element.role,
        name: element.name,
        labelled: element.labelled,
        hidden: element.hidden,
    }
}

fn site_origin(site: &PublishedSite) -> String {
    let text = site.as_str();
    let (scheme, rest) = text.split_once("://").unwrap_or(("https", text));
    let host = rest.split('/').next().unwrap_or("");
    format!("{scheme}://{host}")
}

fn site_path(site: &PublishedSite) -> String {
    let text = site.as_str();
    let rest = text.split("://").nth(1).unwrap_or("");
    match rest.find('/') {
        Some(index) => rest[index..].to_owned(),
        None => "/".to_owned(),
    }
}

fn page_query(url: &PageUrl) -> (String, String) {
    let text = url.as_str();
    let after = text.split("://").nth(1).unwrap_or("");
    let rest = after.split_once('/').map(|(_, path)| path).unwrap_or("");
    let (before_hash, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let search = before_hash
        .split_once('?')
        .map(|(_, query)| format!("?{query}"))
        .unwrap_or_default();
    let fragment = if fragment.is_empty() {
        String::new()
    } else {
        format!("#{fragment}")
    };
    (search, fragment)
}

fn navigate_result(
    raw: &str,
    tab: TabId,
    document: DocumentToken,
    site: &PublishedSite,
) -> NavigateReport {
    let value: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return NavigateReport::Unconfirmed { ran: true };
    }
    let token = value.get("token").and_then(Value::as_str).unwrap_or("");
    if DocumentToken::parse(token).ok() == Some(document) {
        return NavigateReport::Loaded {
            tab,
            document,
            site: site.clone(),
        };
    }
    NavigateReport::Unconfirmed { ran: true }
}

fn act_result(raw: &str) -> ActReport {
    if raw.is_empty() {
        return ActReport::Unconfirmed { ran: false };
    }
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return ActReport::Unconfirmed { ran: false };
    };
    if value.get("mismatch").and_then(Value::as_bool) == Some(true) {
        return ActReport::Refused {
            code: "document_mismatch".to_owned(),
        };
    }
    if value.get("changed").and_then(Value::as_bool) == Some(true) {
        return ActReport::Refused {
            code: "element_changed".to_owned(),
        };
    }
    if let Some(fault) = value.get("fault").and_then(Value::as_str) {
        return ActReport::Unconfirmed {
            ran: fault != "before",
        };
    }
    let steps = value.get("steps").and_then(Value::as_u64).unwrap_or(0);
    ActReport::Done {
        steps: u32::try_from(steps).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_browser_contracts::{describe_request, BRIDGE_ALLOWANCE};

    fn after(waited: Duration) -> Arrival {
        Arrival {
            waited,
            wall: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
        }
    }

    fn fresh() -> Arrival {
        after(Duration::ZERO)
    }

    fn quiet(_: TabId) -> TabFacts {
        TabFacts {
            live: false,
            site: None,
            private: false,
        }
    }

    fn allow_wiki(desk: &mut AgentDesk) {
        let decoded = nessa_browser_policy::decode_policy(
            r#"{"agentAccess":"on","allowlist":["wiki.example"],"revision":1,"source":{"kind":"local"}}"#,
        )
        .expect("policy");
        desk.set_policy(Some(decoded.policy().clone()));
    }

    #[test]
    fn a_published_tab_drops_the_query_and_the_fragment() {
        let mut desk = AgentDesk::new();
        allow_wiki(&mut desk);
        desk.publish(
            "project",
            vec![serde_json::json!({
                "id": "web:1",
                "title": "Docs",
                "url": "https://wiki.example/docs?token=supersecretvalue#frag",
                "front": true,
            })],
        );
        let Decision::Line(line) =
            desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
        else {
            panic!("describe answers a line");
        };
        assert!(!line.contains("supersecretvalue"), "{line}");
        assert!(!line.contains('?'), "{line}");
        assert!(!line.contains('#'), "{line}");
        assert!(line.contains("https://wiki.example/docs"), "{line}");
    }

    #[test]
    fn off_refuses_a_read_without_the_page_text() {
        let mut desk = AgentDesk::new();
        desk.note_show("native", "web:1");
        desk.publish(
            "project",
            vec![serde_json::json!({
                "id": "web:1",
                "title": "Secret title",
                "url": "https://wiki.example/docs",
                "front": true,
            })],
        );
        let ask = nessa_browser_contracts::read_request(&HostAsk {
            id: "call-1".to_owned(),
            tab: TabId::from_number(1),
            document: None,
            shape: ReadShape::Page,
            request: RequestId::parse("call-1").unwrap(),
            revision: 0,
            allowed: BRIDGE_ALLOWANCE,
            site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
        })
        .unwrap();
        let Decision::Line(line) = desk.handle(&ask, fresh(), |tab| TabFacts {
            live: tab == TabId::from_number(1),
            site: PublishedSite::parse("https://wiki.example/docs").ok(),
            private: false,
        }) else {
            panic!("off answers a line");
        };
        assert!(line.contains("browser_off"), "{line}");
        assert!(!line.contains("Secret title"), "{line}");
        assert!(!line.contains("page-secret"), "{line}");
    }

    fn open_wiki(desk: &mut AgentDesk) {
        let decoded = nessa_browser_policy::decode_policy(
            r#"{"agentAccess":"on","allowlist":["wiki.example"],"revision":1,"source":{"kind":"local"}}"#,
        )
        .expect("policy");
        desk.set_policy(Some(decoded.policy().clone()));
        desk.note_show("native", "web:1");
        desk.publish(
            "project",
            vec![serde_json::json!({
                "id": "web:1",
                "title": "Docs",
                "url": "https://wiki.example/docs",
                "front": true,
            })],
        );
    }

    fn live_wiki(tab: TabId) -> TabFacts {
        TabFacts {
            live: tab == TabId::from_number(1),
            site: PublishedSite::parse("https://wiki.example/docs").ok(),
            private: false,
        }
    }

    fn read_ask(document: Option<DocumentToken>, request: &str) -> String {
        nessa_browser_contracts::read_request(&HostAsk {
            id: request.to_owned(),
            tab: TabId::from_number(1),
            document,
            shape: ReadShape::Page,
            request: RequestId::parse(request).unwrap(),
            revision: 1,
            allowed: BRIDGE_ALLOWANCE,
            site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
        })
        .unwrap()
    }

    #[test]
    fn a_preexisting_world_token_is_reported_and_a_mismatch_hides_the_text() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let Decision::Extract { ticket, .. } =
            desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
        else {
            panic!("the first read extracts");
        };
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:9","text":"visible page","elements":[]}"#,
            Some(&site),
        );
        assert!(line.contains("doc:9"), "{line}");
        assert!(!line.contains("doc:1"), "{line}");
        desk.ack(&line);
        let Decision::Extract { ticket, .. } = desk.handle(
            &read_ask(Some(DocumentToken::from_number(1)), "call-2"),
            fresh(),
            live_wiki,
        ) else {
            panic!("a bound read still extracts");
        };
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:9","text":"hidden-page-text","elements":[]}"#,
            Some(&site),
        );
        assert!(line.contains("document_mismatch"), "{line}");
        assert!(!line.contains("hidden-page-text"), "{line}");
    }

    #[test]
    fn an_unpublished_address_does_not_keep_its_title() {
        let mut desk = AgentDesk::new();
        allow_wiki(&mut desk);
        desk.publish(
            "project",
            vec![
                serde_json::json!({
                    "id": "web:1",
                    "title": "payroll-secret",
                    "url": "http://localhost/payroll",
                    "front": false,
                }),
                serde_json::json!({
                    "id": "web:2",
                    "title": "Docs",
                    "url": "https://wiki.example/docs",
                    "front": true,
                }),
                serde_json::json!({
                    "id": "web:3",
                    "title": "userinfo-secret",
                    "url": "https://user:token@evil.example/secret",
                    "front": false,
                }),
            ],
        );
        let Decision::Line(line) =
            desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
        else {
            panic!("describe answers a line");
        };
        assert!(!line.contains("payroll-secret"), "{line}");
        assert!(!line.contains("userinfo-secret"), "{line}");
        assert!(!line.contains("localhost"), "{line}");
        assert!(line.contains("https://wiki.example/docs"), "{line}");
    }

    #[test]
    fn denied_tabs_do_not_crowd_out_allowed_ones() {
        let mut desk = AgentDesk::new();
        allow_wiki(&mut desk);
        let mut tabs = Vec::new();
        for number in 1..=40 {
            tabs.push(serde_json::json!({
                "id": format!("web:{number}"),
                "title": format!("denied-{number}"),
                "url": "https://other.example/hidden",
                "front": false,
            }));
        }
        for number in 41..=50 {
            tabs.push(serde_json::json!({
                "id": format!("web:{number}"),
                "title": format!("wiki-{number}"),
                "url": "https://wiki.example/docs",
                "front": number == 41,
            }));
        }
        desk.publish("project", tabs);
        let Decision::Line(line) =
            desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
        else {
            panic!("describe answers a line");
        };
        assert!(!line.contains("denied-"), "{line}");
        assert!(line.contains("wiki-50"), "{line}");
        assert!(line.contains("\"unsent\":0"), "{line}");
    }

    #[test]
    fn a_changed_origin_hides_the_capture_and_keeps_the_baseline() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let Decision::Extract { ticket, .. } =
            desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
        else {
            panic!("the read extracts");
        };
        let elsewhere = PublishedSite::parse("https://other.example/").unwrap();
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:1","text":"hidden-cross-origin","elements":[]}"#,
            Some(&elsewhere),
        );
        assert!(line.contains("site_changed"), "{line}");
        assert!(!line.contains("hidden-cross-origin"), "{line}");
        desk.ack(&line);
        assert!(desk.reads.baseline(TabId::from_number(1)).is_none());
    }

    #[test]
    fn a_clipped_capture_reports_the_remainder_and_does_not_collapse_a_diff() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let Decision::Extract { ticket, .. } =
            desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
        else {
            panic!("the read extracts");
        };
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:1","text":"hello","textOmitted":80,"elements":[],"elementsOmitted":0}"#,
            Some(&site),
        );
        assert!(line.contains("\"textOmittedBytes\":80"), "{line}");
        desk.ack(&line);
        let second = nessa_browser_contracts::read_request(&HostAsk {
            id: "call-2".to_owned(),
            tab: TabId::from_number(1),
            document: Some(DocumentToken::from_number(1)),
            shape: ReadShape::Diff,
            request: RequestId::parse("call-2").unwrap(),
            revision: 1,
            allowed: BRIDGE_ALLOWANCE,
            site: site.clone(),
        })
        .unwrap();
        let Decision::Extract { ticket, .. } = desk.handle(&second, fresh(), live_wiki) else {
            panic!("the diff extracts");
        };
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:1","text":"hello","textOmitted":80,"elements":[],"elementsOmitted":0}"#,
            Some(&site),
        );
        assert!(line.contains("hello"), "{line}");
        assert!(line.contains("\"textOmittedBytes\":80"), "{line}");
    }

    #[test]
    fn a_full_element_list_keeps_the_remainder() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let Decision::Extract { ticket, .. } =
            desk.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
        else {
            panic!("the read extracts");
        };
        let elements: Vec<_> = (0..200)
            .map(|_| serde_json::json!({"role": "link", "name": "a"}))
            .collect();
        let raw = serde_json::json!({
            "mismatch": false,
            "token": "doc:1",
            "text": "hello",
            "textOmitted": 0,
            "elements": elements,
            "elementsOmitted": 4,
        })
        .to_string();
        let line = desk.complete_read(ticket, &raw, Some(&site));
        assert!(line.contains("\"elementsOmitted\":4"), "{line}");
    }

    #[test]
    fn a_private_tab_is_omitted_and_navigation_does_not_publish_a_query() {
        let mut desk = AgentDesk::new();
        allow_wiki(&mut desk);
        desk.note_show("native", "web:1");
        desk.publish(
            "project",
            vec![serde_json::json!({
                "id": "web:1",
                "title": "Hidden title",
                "url": "https://wiki.example/docs?token=secret",
                "front": true,
                "private": true,
            })],
        );
        let Decision::Line(described) =
            desk.handle(&describe_request("call-1").unwrap(), fresh(), quiet)
        else {
            panic!("describe answers a line");
        };
        assert!(!described.contains("Hidden title"), "{described}");
        let policy =
            nessa_browser_contracts::policy_request("policy", "wiki.example", 443).unwrap();
        let Decision::Line(allowed) = desk.handle(&policy, fresh(), quiet) else {
            panic!("policy answers a line");
        };
        assert!(allowed.contains("\"allowed\":true"), "{allowed}");
        assert!(!allowed.contains("wiki.example"), "{allowed}");
        let denied =
            nessa_browser_contracts::policy_request("policy", "other.example", 443).unwrap();
        let Decision::Line(denied) = desk.handle(&denied, fresh(), quiet) else {
            panic!("policy answers a line");
        };
        assert!(denied.contains("\"allowed\":false"), "{denied}");
        let mut ordinary = AgentDesk::new();
        open_wiki(&mut ordinary);
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let Decision::Extract { ticket, .. } =
            ordinary.handle(&read_ask(None, "call-1"), fresh(), live_wiki)
        else {
            panic!("the read extracts");
        };
        ordinary.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:1","text":"visible","elements":[]}"#,
            Some(&site),
        );
        let shot = nessa_browser_contracts::screenshot_request(&HostAsk {
            id: "shot-1".to_owned(),
            tab: TabId::from_number(1),
            document: Some(DocumentToken::from_number(1)),
            shape: ReadShape::Page,
            request: RequestId::parse("shot-1").unwrap(),
            revision: 1,
            allowed: BRIDGE_ALLOWANCE,
            site: site.clone(),
        })
        .unwrap();
        assert!(matches!(
            ordinary.handle(&shot, fresh(), live_wiki),
            Decision::Shoot { .. }
        ));
        let url = PageUrl::parse("https://wiki.example/docs?token=secret#frag").unwrap();
        let ask =
            nessa_browser_contracts::navigate_request(&nessa_browser_contracts::NavigateAsk {
                id: "nav-1".to_owned(),
                tab: TabId::from_number(1),
                url,
                request: RequestId::parse("nav-1").unwrap(),
                document: DocumentToken::from_number(1),
                revision: 1,
                allowed: BRIDGE_ALLOWANCE,
            })
            .unwrap();
        let Decision::Navigate { ticket, .. } = ordinary.handle(&ask, fresh(), live_wiki) else {
            panic!("an allowed tab navigates");
        };
        let script = ordinary.plant_script(ticket);
        let token = script
            .split("var expected=")
            .nth(1)
            .and_then(|rest| rest.split(';').next())
            .unwrap();
        let batch = nessa_browser_contracts::ActBatch::try_new(
            vec![nessa_browser_contracts::ActStep::click(1).unwrap()],
            false,
        )
        .unwrap();
        let act = nessa_browser_contracts::act_request(&nessa_browser_contracts::ActAsk {
            id: "act-1".to_owned(),
            tab: TabId::from_number(1),
            request: RequestId::parse("act-1").unwrap(),
            document: DocumentToken::from_number(1),
            revision: 1,
            site: site.clone(),
            batch,
            allowed: BRIDGE_ALLOWANCE,
        })
        .unwrap();
        let Decision::Act {
            ticket: act_ticket, ..
        } = ordinary.handle(&act, fresh(), live_wiki)
        else {
            panic!("an allowed tab acts");
        };
        let acted = ordinary.complete_act(
            act_ticket,
            r#"{"mismatch":true,"steps":0,"text":"page-secret"}"#,
            Some(&site),
        );
        assert!(acted.contains("document_mismatch"), "{acted}");
        assert!(!acted.contains("page-secret"), "{acted}");
        let line = ordinary.complete_navigate(ticket, &format!(r#"{{"token":{token}}}"#));
        assert!(!line.contains('?'), "{line}");
        assert!(!line.contains('#'), "{line}");
        assert!(!line.contains("secret"), "{line}");
        assert!(line.contains("https://wiki.example/docs"), "{line}");
        let private_nav = ordinary.handle(&ask, fresh(), |tab| TabFacts {
            live: tab == TabId::from_number(1),
            site: Some(site.clone()),
            private: true,
        });
        let Decision::Line(refused) = private_nav else {
            panic!("a private tab does not navigate");
        };
        assert!(refused.contains("incognito"), "{refused}");
    }

    fn read_bound(desk: &mut AgentDesk) -> DocumentToken {
        let Decision::Extract { ticket, .. } =
            desk.handle(&read_ask(None, "read-1"), fresh(), live_wiki)
        else {
            panic!("the first read extracts");
        };
        let site = PublishedSite::parse("https://wiki.example/docs").unwrap();
        let line = desk.complete_read(
            ticket,
            r#"{"mismatch":false,"token":"doc:7","text":"page","elements":[]}"#,
            Some(&site),
        );
        desk.ack(&line);
        DocumentToken::parse("doc:7").unwrap()
    }

    fn act_on(document: DocumentToken, request: &str) -> String {
        let batch = nessa_browser_contracts::ActBatch::try_new(
            vec![nessa_browser_contracts::ActStep::click(3).unwrap()],
            false,
        )
        .unwrap();
        nessa_browser_contracts::act_request(&nessa_browser_contracts::ActAsk {
            id: request.to_owned(),
            tab: TabId::from_number(1),
            request: RequestId::parse(request).unwrap(),
            document,
            revision: 1,
            site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
            batch,
            allowed: BRIDGE_ALLOWANCE,
        })
        .unwrap()
    }

    fn open_on(document: DocumentToken, request: &str) -> String {
        nessa_browser_contracts::navigate_request(&NavigateAsk {
            id: request.to_owned(),
            tab: TabId::from_number(1),
            url: PageUrl::parse("https://wiki.example/next").unwrap(),
            request: RequestId::parse(request).unwrap(),
            document,
            revision: 1,
            allowed: BRIDGE_ALLOWANCE,
        })
        .unwrap()
    }

    #[test]
    fn spec_browser_024_a_request_whose_time_has_passed_is_not_run() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let document = read_bound(&mut desk);
        let in_time = after(BRIDGE_ALLOWANCE - Duration::from_millis(1));
        let late = after(BRIDGE_ALLOWANCE);

        assert!(matches!(
            desk.handle(&act_on(document, "act-in-time"), in_time, live_wiki),
            Decision::Act { .. }
        ));
        assert!(matches!(
            desk.handle(&open_on(document, "open-in-time"), in_time, live_wiki),
            Decision::Navigate { .. }
        ));
        assert!(matches!(
            desk.handle(&read_ask(None, "read-in-time"), in_time, live_wiki),
            Decision::Extract { .. }
        ));

        let other = DocumentToken::from_number(99);
        for request in [
            act_on(document, "act-late"),
            act_on(other, "act-late-elsewhere"),
            open_on(document, "open-late"),
            open_on(other, "open-late-elsewhere"),
        ] {
            let Decision::Line(line) = desk.handle(&request, late, live_wiki) else {
                panic!("a late request runs nothing: {request}");
            };
            assert!(line.contains(r#""outcome":"unconfirmed""#), "{line}");
            assert!(line.contains(r#""ran":false"#), "{line}");
        }
        let Decision::Line(line) = desk.handle(&read_ask(None, "read-late"), late, live_wiki)
        else {
            panic!("a late read reads nothing");
        };
        assert!(line.contains("unconfirmed"), "{line}");
    }

    #[test]
    fn spec_browser_024_the_page_is_given_only_the_time_that_is_left() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let document = read_bound(&mut desk);
        for (request, waited, until) in [("act-1", 0, 1_002_000), ("act-2", 500, 1_001_500)] {
            let Decision::Act { script, .. } = desk.handle(
                &act_on(document, request),
                after(Duration::from_millis(waited)),
                live_wiki,
            ) else {
                panic!("the act runs");
            };
            assert!(script.contains(&format!("var until={until};")), "{script}");
        }
    }

    #[test]
    fn a_live_tab_that_is_no_longer_published_takes_no_act() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let document = read_bound(&mut desk);
        desk.publish("project", Vec::new());
        let Decision::Line(line) = desk.handle(&act_on(document, "act-1"), fresh(), live_wiki)
        else {
            panic!("an unpublished tab refuses");
        };
        assert!(line.contains("tab_not_live"), "{line}");
        open_wiki(&mut desk);
        assert!(matches!(
            desk.handle(&act_on(document, "act-2"), fresh(), live_wiki),
            Decision::Act { .. }
        ));
    }

    #[test]
    fn spec_browser_039_the_act_the_card_was_about_checks_what_the_card_showed() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let document = read_bound(&mut desk);
        let query = |document: &str, request: &str| DescribeQuery {
            tab: "web:1".into(),
            document: document.into(),
            request: request.into(),
            elements: vec![3, 3, 0],
        };
        assert!(
            desk.describe_run(&query("doc:8", "act-1")).is_none(),
            "a card about another document is not described"
        );
        let Some(DescribeStep::Run(run)) = desk.describe_run(&query("doc:7", "act-1")) else {
            panic!("described");
        };
        assert_eq!(run.key, "native");
        assert!(
            run.script.contains("[3]"),
            "numbers are deduplicated and checked"
        );
        let shown = desk.described(
            &run,
            r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Submit","labelled":"Cancel","hidden":false,"print":"PRINT-OF-SUBMIT"}]}"#,
        );
        let DescribeAnswer::Elements { elements } = &shown else {
            panic!("elements: {shown:?}");
        };
        assert_eq!(elements[0].name, "Submit");
        assert_eq!(elements[0].labelled.as_deref(), Some("Cancel"));
        assert!(
            !serde_json::to_string(&shown)
                .unwrap()
                .contains("PRINT-OF-SUBMIT"),
            "the print never leaves the host"
        );
        assert_eq!(
            desk.described(
                &run,
                r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Delete","hidden":false,"print":"PRINT-OF-DELETE"}]}"#,
            ),
            shown,
            "a later describe of the same card keeps what was shown first"
        );
        let Some(DescribeStep::Replay(again)) = desk.describe_run(&query("doc:7", "act-1")) else {
            panic!("the bar replays the card's answer");
        };
        assert_eq!(again, shown);
        let Decision::Act { script, .. } =
            desk.handle(&act_on(document, "act-2"), fresh(), live_wiki)
        else {
            panic!("another act runs");
        };
        assert!(
            !script.contains("PRINT-OF-SUBMIT"),
            "another request has no prints"
        );
        let Decision::Act { script, .. } =
            desk.handle(&act_on(document, "act-1"), fresh(), live_wiki)
        else {
            panic!("the card's act runs");
        };
        assert!(
            script.contains("PRINT-OF-SUBMIT"),
            "the card's act checks its prints"
        );
        for n in 0..MAX_SHOWN {
            let Some(DescribeStep::Run(run)) =
                desk.describe_run(&query("doc:7", &format!("open-{n}")))
            else {
                break;
            };
            desk.described(
                &run,
                r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Go","hidden":false,"print":"P"}]}"#,
            );
        }
        let Some(DescribeStep::Run(full)) = desk.describe_run(&query("doc:7", "one-more")) else {
            panic!("a new request is described");
        };
        assert_eq!(
            desk.described(
                &full,
                r#"{"mismatch":false,"elements":[{"element":3,"role":"BUTTON","name":"Go","hidden":false,"print":"P"}]}"#,
            ),
            DescribeAnswer::Unavailable,
            "a full store names nothing rather than drop an open card's check"
        );
        assert!(
            matches!(
                desk.describe_run(&query("doc:7", "open-0")),
                Some(DescribeStep::Replay(DescribeAnswer::Elements { .. }))
            ),
            "an open card keeps what it showed"
        );
        assert_eq!(
            act_result(r#"{"mismatch":false,"steps":0,"fault":"before","changed":true}"#),
            ActReport::Refused {
                code: "element_changed".to_owned()
            }
        );
        assert_eq!(
            desk.described(&run, r#"{"mismatch":true}"#),
            DescribeAnswer::Unavailable
        );
    }
}
