//! The desktop side of a browser read.
//!
//! ```text
//! line ──policy / live / origin──▶ refusal line
//!                    │
//!                    ▼
//!              extract or shot ──ack──▶ baseline, only when the line was received
//! ```
//!
//! A query or a fragment is removed before a site is kept. Page text is not
//! put on a refusal.

use std::collections::HashMap;
use std::time::Duration;

use nessa_browser_contracts::lifecycle::TabResidency;
use nessa_browser_contracts::{
    accept_call, admission_tab, clipped_element, describe_line, fit_screenshot, read_line,
    read_world_script, refusal_name, screenshot_line, BridgeCall, Deadline, DescribeTab,
    DocumentToken, EffectOutcome, HostAsk, Moment, PageCapture, PageUrl, PolicyRevision,
    PublishedSite, ReadFinish, ReadMemory, ReadShape, Refusal, RequestId, ShotFinish, ShotMemory,
    ShotWire, TabId, TimedCall, WireRead, READ_WORLD,
};
use nessa_browser_policy::{AgentAccess, BrowserPolicy};
use serde_json::Value;

const PROFILE: &str = "browser";
const MAX_SCRIPT_BYTES: usize = 256 * 1024;

/// What the loop knows about a tab's native view.
#[derive(Clone)]
pub(super) struct TabFacts {
    /// The native child is on screen.
    pub live: bool,
    /// The address the webview has now, already published.
    pub site: Option<PublishedSite>,
}

/// What handling one line asks the loop to do.
pub(super) enum Decision {
    /// Send this line. Nothing further is stored.
    Line(String),
    /// Run `script` in [`READ_WORLD`] on `key`.
    Extract {
        /// The native child.
        key: String,
        /// The isolated-world script.
        script: String,
        /// Correlates the callback.
        ticket: u64,
    },
    /// Capture `key` and fit the image.
    Shoot {
        /// The native child.
        key: String,
        /// Correlates the picture.
        ticket: u64,
    },
}

struct Noted {
    id: TabId,
    title: String,
    site: Option<PublishedSite>,
    front: bool,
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
}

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
        }
    }

    #[cfg(test)]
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
            Some(Commit::Shot { tab, .. }) => Some(*tab),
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
            noted.push(Noted {
                id,
                title,
                site,
                front,
            });
        }
        if noted.is_empty() {
            self.scopes.remove(scope);
        } else {
            self.scopes.insert(scope.to_owned(), noted);
        }
    }

    pub(super) fn handle(&mut self, line: &str, facts: impl Fn(TabId) -> TabFacts) -> Decision {
        let call = match accept_call(line) {
            Ok(call) => call,
            Err(_) => return Decision::Line(String::new()),
        };
        match call {
            BridgeCall::Describe { id } => Decision::Line(self.describe(&id, &facts)),
            BridgeCall::Read(ask) => self.read(ask, &facts),
            BridgeCall::Screenshot(ask) => self.shot(ask, &facts),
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
            Commit::Shot { .. } => None,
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
        if let Some(Commit::Read { attempt, .. }) = self.commits.get_mut(&ticket) {
            *attempt = match parsed {
                Ok((document, capture)) => Attempt::Page { document, capture },
                Err("unconfirmed") => Attempt::Unconfirmed,
                Err("document_mismatch") => Attempt::Refused(Refusal::DocumentMismatch),
                Err(code) => Attempt::Code(code),
            };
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

    fn read(&mut self, ask: HostAsk, facts: &impl Fn(TabId) -> TabFacts) -> Decision {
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
        if let Some(line) = self.gate(&ask, fact.live) {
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

    fn shot(&mut self, ask: HostAsk, facts: &impl Fn(TabId) -> TabFacts) -> Decision {
        if let Some(outcome) = self.shots.outcome(&ask.request) {
            return Decision::Line(shot_from_outcome(&ask.id, outcome));
        }
        let fact = facts(ask.tab);
        if let Some(line) = self.gate(&ask, fact.live) {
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

    fn gate(&self, ask: &HostAsk, live: bool) -> Option<String> {
        let (access, revision) = self.access();
        if access == nessa_browser_contracts::AgentAccessMode::Off {
            return Some(refused_read(&ask.id, &ask.request, "browser_off"));
        }
        let timed = TimedCall::new(
            ask.request.clone(),
            PolicyRevision::new(ask.revision),
            PolicyRevision::new(revision),
            Deadline::at(Moment::from_origin(Duration::from_nanos(ask.deadline_ns))),
            Moment::from_origin(Duration::from_nanos(ask.now_ns)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_browser_contracts::describe_request;

    fn quiet(_: TabId) -> TabFacts {
        TabFacts {
            live: false,
            site: None,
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
        let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), quiet) else {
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
            now_ns: 0,
            deadline_ns: 1,
            site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
        })
        .unwrap();
        let Decision::Line(line) = desk.handle(&ask, |tab| TabFacts {
            live: tab == TabId::from_number(1),
            site: PublishedSite::parse("https://wiki.example/docs").ok(),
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
            now_ns: 0,
            deadline_ns: 5_000_000_000,
            site: PublishedSite::parse("https://wiki.example/docs").unwrap(),
        })
        .unwrap()
    }

    #[test]
    fn a_preexisting_world_token_is_reported_and_a_mismatch_hides_the_text() {
        let mut desk = AgentDesk::new();
        open_wiki(&mut desk);
        let Decision::Extract { ticket, .. } = desk.handle(&read_ask(None, "call-1"), live_wiki)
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
        let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), quiet) else {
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
        let Decision::Line(line) = desk.handle(&describe_request("call-1").unwrap(), quiet) else {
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
        let Decision::Extract { ticket, .. } = desk.handle(&read_ask(None, "call-1"), live_wiki)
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
        let Decision::Extract { ticket, .. } = desk.handle(&read_ask(None, "call-1"), live_wiki)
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
            now_ns: 0,
            deadline_ns: 5_000_000_000,
            site: site.clone(),
        })
        .unwrap();
        let Decision::Extract { ticket, .. } = desk.handle(&second, live_wiki) else {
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
        let Decision::Extract { ticket, .. } = desk.handle(&read_ask(None, "call-1"), live_wiki)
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
}
