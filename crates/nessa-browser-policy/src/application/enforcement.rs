use std::sync::OnceLock;

use nessa_browser_contracts::identity::PolicyRevision as SnapshotRevision;
use nessa_browser_contracts::page::ConcreteHost;
use nessa_browser_contracts::policy::{
    AgentAccessMode, BrowserPolicyProvider, ManagedBy, OrgLabel, PolicySnapshot,
};
pub use nessa_browser_policy_core::{
    blocked_document, Cause, Decision, EnforcementRecord, InstallFault, Surface, AUDIT_CAP,
    BLOCKED_DOWNLOAD, BLOCKED_LINK, BLOCKED_SITE, BLOCKED_WINDOW,
};
use nessa_browser_policy_core::{
    can_install_revision, finalize_decision, judge_surface, GatePosture,
};
use url::Url;

use crate::domain::{AgentAccess, BrowserAccess, BrowserPolicy, PolicySource};

/// The one data URL the navigation hook allows through.
pub fn blocked_page_url() -> &'static str {
    static PAGE: OnceLock<String> = OnceLock::new();
    PAGE.get_or_init(|| {
        let mut encoded = String::from("data:text/html;charset=utf-8,");
        for byte in blocked_document().bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    encoded.push(char::from(byte));
                }
                _ => encoded.push_str(&format!("%{byte:02X}")),
            }
        }
        encoded
    })
}

enum Posture {
    Open,
    Closed,
    Published(BrowserPolicy),
}

impl Posture {
    fn as_gate_posture(&self) -> GatePosture {
        match self {
            Self::Open => GatePosture::Open,
            Self::Closed => GatePosture::Closed,
            Self::Published(policy) => GatePosture::Published {
                browser_access: policy.browser_access(),
                revision: policy.revision(),
            },
        }
    }
}

/// The policy snapshot the host is enforcing.
pub struct EnforcementGate {
    posture: Posture,
    generation: u64,
    history: Vec<EnforcementRecord>,
    audit_cap: usize,
    dropped_records: u64,
}

impl EnforcementGate {
    /// No enterprise policy. `http` and `https` pages are still judged.
    pub fn open() -> Self {
        Self::with_audit_cap(AUDIT_CAP)
    }

    /// A gate that keeps at most `audit_cap` records in memory.
    pub fn with_audit_cap(audit_cap: usize) -> Self {
        Self {
            posture: Posture::Open,
            generation: 0,
            history: Vec::new(),
            audit_cap,
            dropped_records: 0,
        }
    }

    /// Records already appended, in order. Reading does not remove them.
    pub fn history(&self) -> &[EnforcementRecord] {
        &self.history
    }

    /// Drain buffered audit records in order so callers can persist them without overflow.
    pub fn drain_history(&mut self) -> Vec<EnforcementRecord> {
        std::mem::take(&mut self.history)
    }

    /// Count of oldest audit records evicted because `history` reached `audit_cap`.
    pub fn dropped_records(&self) -> u64 {
        self.dropped_records
    }

    /// The text did not decode. A published policy stays. Otherwise the gate closes.
    pub fn note_invalid(&mut self) -> Result<PolicySnapshot, InstallFault> {
        self.refuse_unpublished(Cause::InvalidDocument)
    }

    /// The file could not be read. A published policy stays. Otherwise the gate closes.
    pub fn note_unreadable(&mut self) -> Result<(), InstallFault> {
        self.refuse_unpublished(Cause::Unreadable).map(|_| ())
    }

    /// Judge `url` for `surface`. The blocked page URL is allowed only as a navigation or a frame.
    pub fn navigation_allowed(&mut self, surface: Surface, url: &str) -> Decision {
        if url == blocked_page_url() && matches!(surface, Surface::Navigate | Surface::Frame) {
            return Decision::new(true, "", false);
        }
        self.decide(surface, url)
    }

    /// Judge `url` and append the record when this posture requires one.
    pub fn decide(&mut self, surface: Surface, url: &str) -> Decision {
        let gate_posture = self.posture.as_gate_posture();
        let (target_match, host, port) = if matches!(self.posture, Posture::Closed) {
            (Err(Cause::Closed), String::new(), 0)
        } else {
            match Target::parse(surface, url) {
                Ok(Target::OwnPage) => (Ok(true), String::new(), 0),
                Ok(Target::Site { host, port }) => {
                    let matched = match &self.posture {
                        Posture::Published(policy) => policy.allows(&host, port),
                        Posture::Open => true,
                        Posture::Closed => false,
                    };
                    (Ok(matched), host, port)
                }
                Err(cause) => (Err(cause), String::new(), 0),
            }
        };
        let verdict = judge_surface(gate_posture, surface, target_match);
        let audit_has_room = if verdict.needs_record {
            let record = EnforcementRecord::new(
                surface,
                host,
                port,
                verdict.revision,
                verdict.allowed,
                verdict.cause,
            );
            self.push(record)
        } else {
            false
        };
        finalize_decision(surface, verdict, audit_has_room)
    }

    /// Publish `next` when its revision may follow the policy already in effect.
    pub fn install(&mut self, next: BrowserPolicy) -> Result<PolicySnapshot, InstallFault> {
        if let Posture::Published(current) = &self.posture {
            if !can_install_revision(
                Some((current.source(), current.revision())),
                next.source(),
                next.revision(),
            ) {
                let revision = current.revision().get();
                let recorded =
                    self.push(self.publish_record(false, Cause::StaleRevision, revision));
                return Err(InstallFault::StaleRevision { recorded });
            }
        }
        if snapshot_of(&next).is_err() {
            return self.refuse_unpublished(Cause::InvalidDocument);
        }
        let revision = next.revision().get();
        if !self.push(self.publish_record(true, Cause::Allowed, revision)) {
            return Err(InstallFault::AuditFull);
        }
        self.posture = Posture::Published(next);
        self.generation = self.generation.saturating_add(1);
        Ok(self.snapshot())
    }

    fn refuse_unpublished(&mut self, cause: Cause) -> Result<PolicySnapshot, InstallFault> {
        let revision = self.published_revision();
        let recorded = self.push(self.publish_record(false, cause, revision));
        if !matches!(self.posture, Posture::Published(_)) {
            let opened = matches!(self.posture, Posture::Open);
            self.posture = Posture::Closed;
            if opened {
                self.generation = self.generation.saturating_add(1);
            }
        }
        let fault = match cause {
            Cause::Unreadable => InstallFault::Unreadable { recorded },
            _ => InstallFault::InvalidDocument { recorded },
        };
        Err(fault)
    }

    fn publish_record(&self, allowed: bool, cause: Cause, revision: u64) -> EnforcementRecord {
        EnforcementRecord::new(Surface::Publish, String::new(), 0, revision, allowed, cause)
    }

    fn published_revision(&self) -> u64 {
        self.posture.as_gate_posture().revision()
    }

    fn push(&mut self, record: EnforcementRecord) -> bool {
        if self.audit_cap == 0 {
            return false;
        }
        if self.history.len() >= self.audit_cap {
            let overflow = self.history.len() - self.audit_cap + 1;
            self.history.drain(..overflow);
            self.dropped_records = self.dropped_records.saturating_add(overflow as u64);
        }
        self.history.push(record);
        true
    }
}

enum Target {
    OwnPage,
    Site { host: String, port: u16 },
}

impl Target {
    fn parse(surface: Surface, url: &str) -> Result<Self, Cause> {
        let parsed = Url::parse(url).map_err(|_| Cause::Scheme)?;
        if matches!(surface, Surface::Navigate | Surface::Frame) {
            match parsed.scheme() {
                "about" if matches!(parsed.path(), "blank" | "srcdoc") => {
                    return Ok(Self::OwnPage);
                }
                "blob" => {
                    let maker = Url::parse(parsed.path()).map_err(|_| Cause::Scheme)?;
                    return Self::site(&maker);
                }
                _ => {}
            }
        }
        Self::site(&parsed)
    }

    fn site(parsed: &Url) -> Result<Self, Cause> {
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(Cause::Scheme);
        }
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(Cause::Userinfo);
        }
        let host = parsed
            .host_str()
            .filter(|host| !host.is_empty())
            .ok_or(Cause::Host)?;
        let port = parsed
            .port_or_known_default()
            .filter(|port| *port != 0)
            .ok_or(Cause::Host)?;
        if host.len() > 253 || host.chars().any(|character| character.is_control()) {
            return Err(Cause::Host);
        }
        Ok(Self::Site {
            host: host.to_string(),
            port,
        })
    }
}

fn snapshot_of(policy: &BrowserPolicy) -> Result<PolicySnapshot, ()> {
    let managed_by = match policy.source() {
        PolicySource::Local => ManagedBy::Local,
        PolicySource::OrgManaged { org_name } => OrgLabel::parse(org_name.as_str())
            .map(ManagedBy::Organization)
            .map_err(|_| ())?,
    };
    let access = match policy.agent_access() {
        AgentAccess::Off => AgentAccessMode::Off,
        AgentAccess::LocalGatewayOnly => AgentAccessMode::LocalGatewayOnly,
        AgentAccess::On => AgentAccessMode::On,
    };
    Ok(PolicySnapshot::new(
        SnapshotRevision::new(policy.revision().get()),
        access,
        policy.proxy().is_some(),
        !policy.ca_bundle().is_empty(),
        managed_by,
    ))
}

impl BrowserPolicyProvider for EnforcementGate {
    fn snapshot(&self) -> PolicySnapshot {
        match &self.posture {
            Posture::Published(policy) => snapshot_of(policy).unwrap_or_else(|_| {
                PolicySnapshot::new(
                    SnapshotRevision::new(policy.revision().get()),
                    AgentAccessMode::Off,
                    policy.proxy().is_some(),
                    !policy.ca_bundle().is_empty(),
                    ManagedBy::Local,
                )
            }),
            Posture::Open | Posture::Closed => PolicySnapshot::new(
                SnapshotRevision::new(0),
                AgentAccessMode::Off,
                false,
                false,
                ManagedBy::Local,
            ),
        }
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn allows(&self, host: &ConcreteHost) -> bool {
        match &self.posture {
            Posture::Open => true,
            Posture::Closed => false,
            Posture::Published(policy) => {
                policy.browser_access() != BrowserAccess::Off
                    && policy.allows(host.host(), host.port())
            }
        }
    }
}
