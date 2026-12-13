use std::io;
use std::sync::OnceLock;

use nessa_browser_contracts::identity::PolicyRevision as SnapshotRevision;
use nessa_browser_contracts::page::ConcreteHost;
use nessa_browser_contracts::policy::{
    AgentAccessMode, BrowserPolicyProvider, ManagedBy, OrgLabel, PolicySnapshot,
};
use url::Url;

use crate::domain::{AgentAccess, BrowserAccess, BrowserPolicy, PolicySource};
use crate::infrastructure::decode_policy;

/// How many enforcement records the gate keeps.
pub const AUDIT_CAP: usize = 4096;

/// Sentence shown when a page or a frame is refused.
pub const BLOCKED_SITE: &str = "This site is blocked.";

/// Sentence shown when a pop-up is refused.
pub const BLOCKED_WINDOW: &str = "This window is blocked.";

/// Sentence shown when a download is refused.
pub const BLOCKED_DOWNLOAD: &str = "This download is blocked.";

/// The document the webview loads after a navigation is refused.
pub fn blocked_document() -> &'static str {
    "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Blocked</title></head><body><h1>Blocked</h1><p>This site is blocked.</p></body></html>"
}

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

/// Which browser surface asked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface {
    /// Top-level navigation, including a redirect.
    Navigate,
    /// A frame that is not the top frame.
    Frame,
    /// A pop-up window.
    Popup,
    /// A download the page started.
    Download,
    /// Publishing a policy document.
    Publish,
}

/// Why the gate allowed or refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cause {
    /// The surface may proceed.
    Allowed,
    /// The URL is not `http` or `https`.
    Scheme,
    /// The URL carries a username or a password.
    Userinfo,
    /// The host or port is not on the allowlist.
    Host,
    /// Browser access refuses this surface.
    Mode,
    /// No valid policy is published, and the gate is closed.
    Closed,
    /// The revision is not strictly later for this source.
    StaleRevision,
    /// The document did not decode.
    InvalidDocument,
    /// The file could not be read.
    Unreadable,
    /// The history could not take another record.
    AuditFull,
}

/// One enforcement record. It names the host and port, not the URL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnforcementRecord {
    surface: Surface,
    host: String,
    port: u16,
    revision: u64,
    allowed: bool,
    cause: Cause,
}

impl EnforcementRecord {
    /// The surface that was judged.
    pub fn surface(&self) -> Surface {
        self.surface
    }

    /// The host, when the URL had one. Empty when it did not.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port, or zero when the URL had none.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The published revision, or zero when none is published.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the surface was allowed.
    pub fn allowed(&self) -> bool {
        self.allowed
    }

    /// Why the gate decided as it did.
    pub fn cause(&self) -> Cause {
        self.cause
    }
}

/// The answer a surface applies. Dropping it drops the decision.
#[derive(Clone, Debug, Eq, PartialEq)]
#[must_use = "apply the decision; the history already holds the record when recorded is true"]
pub struct Decision {
    allowed: bool,
    message: &'static str,
    recorded: bool,
}

impl Decision {
    /// Whether the surface may proceed.
    pub fn allowed(&self) -> bool {
        self.allowed
    }

    /// The blocked sentence, or empty when the surface may proceed.
    pub fn message(&self) -> &'static str {
        self.message
    }

    /// Whether the history accepted the record.
    pub fn recorded(&self) -> bool {
        self.recorded
    }
}

/// Why a document was not published.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InstallFault {
    /// Same source, and the revision is not strictly later.
    StaleRevision {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The text is not a policy document.
    InvalidDocument {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The file could not be read.
    Unreadable {
        /// Whether the refusal was appended.
        recorded: bool,
    },
    /// The history is full, so the document was not published.
    AuditFull,
}

enum Posture {
    Open,
    Closed,
    Published(BrowserPolicy),
}

/// The policy snapshot the host is enforcing.
pub struct EnforcementGate {
    posture: Posture,
    generation: u64,
    history: Vec<EnforcementRecord>,
    audit_cap: usize,
}

impl EnforcementGate {
    /// No enterprise policy. `http` and `https` pages are still judged.
    pub fn open() -> Self {
        Self::with_audit_cap(AUDIT_CAP)
    }

    /// A gate that keeps at most `audit_cap` records.
    pub fn with_audit_cap(audit_cap: usize) -> Self {
        Self {
            posture: Posture::Open,
            generation: 0,
            history: Vec::new(),
            audit_cap,
        }
    }

    /// Records already appended, in order. Reading does not remove them.
    pub fn history(&self) -> &[EnforcementRecord] {
        &self.history
    }

    /// Publish `text` when it decodes and its revision may follow.
    pub fn install_document(&mut self, text: &str) -> Result<PolicySnapshot, InstallFault> {
        let decoded = match decode_policy(text) {
            Ok(decoded) => decoded,
            Err(_) => return self.refuse_unpublished(Cause::InvalidDocument),
        };
        self.install_policy(decoded.policy().clone())
    }

    /// Apply a file the host already read.
    ///
    /// `NotFound` leaves the gate as it is. Any other read error is unreadable.
    pub fn apply_file(
        &mut self,
        read: io::Result<String>,
    ) -> Result<Option<PolicySnapshot>, InstallFault> {
        match read {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => self.note_unreadable().map(|()| None),
            Ok(text) => self.install_document(&text).map(Some),
        }
    }

    /// The file could not be read. A published policy stays. Otherwise the gate closes.
    pub fn note_unreadable(&mut self) -> Result<(), InstallFault> {
        self.refuse_unpublished(Cause::Unreadable).map(|_| ())
    }

    /// Judge `url` for `surface`. The blocked page URL is allowed only as a navigation or a frame.
    pub fn navigation_allowed(&mut self, surface: Surface, url: &str) -> Decision {
        if url == blocked_page_url() && matches!(surface, Surface::Navigate | Surface::Frame) {
            return Decision {
                allowed: true,
                message: "",
                recorded: false,
            };
        }
        self.decide(surface, url)
    }

    /// Judge `url` and append the record when this posture requires one.
    pub fn decide(&mut self, surface: Surface, url: &str) -> Decision {
        let judged = self.judge(surface, url);
        if matches!(self.posture, Posture::Open) && judged.allowed {
            return Decision {
                allowed: true,
                message: "",
                recorded: false,
            };
        }
        let record = EnforcementRecord {
            surface,
            host: judged.host,
            port: judged.port,
            revision: judged.revision,
            allowed: judged.allowed,
            cause: judged.cause,
        };
        let recorded = self.push(record);
        let allowed = judged.allowed && recorded;
        Decision {
            allowed,
            message: if allowed {
                ""
            } else {
                surface_message(surface)
            },
            recorded,
        }
    }

    fn install_policy(&mut self, next: BrowserPolicy) -> Result<PolicySnapshot, InstallFault> {
        if let Posture::Published(current) = &self.posture {
            if current.source() == next.source() && !next.revision_follows(current) {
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
        EnforcementRecord {
            surface: Surface::Publish,
            host: String::new(),
            port: 0,
            revision,
            allowed,
            cause,
        }
    }

    fn published_revision(&self) -> u64 {
        match &self.posture {
            Posture::Published(policy) => policy.revision().get(),
            Posture::Open | Posture::Closed => 0,
        }
    }

    fn push(&mut self, record: EnforcementRecord) -> bool {
        if self.history.len() >= self.audit_cap {
            return false;
        }
        self.history.push(record);
        true
    }

    fn judge(&self, surface: Surface, url: &str) -> Judged {
        let revision = self.published_revision();
        if matches!(self.posture, Posture::Closed) {
            return Judged::deny(Cause::Closed, revision);
        }
        let target = match Target::parse(url) {
            Ok(target) => target,
            Err(cause) => return Judged::deny(cause, revision),
        };
        let Posture::Published(policy) = &self.posture else {
            return Judged::allow(target, 0);
        };
        if policy.browser_access() == BrowserAccess::Off {
            return Judged::deny_host(Cause::Mode, target, revision);
        }
        if !policy.allows(&target.host, target.port) {
            return Judged::deny_host(Cause::Host, target, revision);
        }
        if surface == Surface::Download && policy.browser_access() != BrowserAccess::Full {
            return Judged::deny_host(Cause::Mode, target, revision);
        }
        Judged::allow(target, revision)
    }
}

struct Judged {
    allowed: bool,
    cause: Cause,
    host: String,
    port: u16,
    revision: u64,
}

impl Judged {
    fn allow(target: Target, revision: u64) -> Self {
        Self {
            allowed: true,
            cause: Cause::Allowed,
            host: target.host,
            port: target.port,
            revision,
        }
    }

    fn deny(cause: Cause, revision: u64) -> Self {
        Self {
            allowed: false,
            cause,
            host: String::new(),
            port: 0,
            revision,
        }
    }

    fn deny_host(cause: Cause, target: Target, revision: u64) -> Self {
        Self {
            allowed: false,
            cause,
            host: target.host,
            port: target.port,
            revision,
        }
    }
}

struct Target {
    host: String,
    port: u16,
}

impl Target {
    fn parse(url: &str) -> Result<Self, Cause> {
        let parsed = Url::parse(url).map_err(|_| Cause::Scheme)?;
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
        Ok(Self {
            host: host.to_string(),
            port,
        })
    }
}

fn surface_message(surface: Surface) -> &'static str {
    match surface {
        Surface::Navigate | Surface::Frame => BLOCKED_SITE,
        Surface::Popup => BLOCKED_WINDOW,
        Surface::Download => BLOCKED_DOWNLOAD,
        Surface::Publish => BLOCKED_SITE,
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
