//! Which host may receive an extra CA, a client certificate, or Kerberos.
//!
//! ```text
//! TlsChallenge ──decide_tls──▶ TlsDecision
//!                                  │
//!                    commit_tls (audit written?)
//!                                  │
//!                                  ▼
//!                             TlsAction
//! HostPattern list ──kerberos_plan──▶ covered hosts, Windows argument
//! DesktopOs + entitlement ──passkey_support──▶ platform | fallback
//! ```
//!
//! An arrow is a pure function. Nothing here reads a file, a clock, or a key.

use std::fmt;

use nessa_host_pattern::{EndpointHost, HostPattern, PatternSet};

use super::{Allowlist, BrowserPolicy, CaBundle};

/// Most client certificates one enterprise file accepts.
pub const MAX_CLIENT_CERTIFICATES: usize = 32;

/// Most Kerberos hosts one enterprise file accepts.
pub const MAX_KERBEROS_HOSTS: usize = 32;

/// Most issuer names from one challenge this decision reads.
pub const MAX_ACCEPTABLE_ISSUERS: usize = 32;

/// Most platform-listed certificates this decision indexes.
pub const MAX_AVAILABLE_CERTIFICATES: usize = 32;

/// Most bytes of a certificate subject or issuer.
///
/// The auth hook's certificate name uses the same cap.
pub const MAX_SUBJECT_BYTES: usize = 200;

/// Sentence shown when this build cannot use a platform passkey.
pub const PASSKEY_FALLBACK_MESSAGE: &str =
    "Passkeys aren't available in this build. Open in your browser";

const WINDOWS_AUTH_PREFIX: &str = "--auth-server-allowlist=";
const WINDOWS_AUTH_RESTRICTED: &str = "--auth-server-allowlist=refused.invalid";
const WINDOWS_ARGUMENT_CAP: usize = 8192;

/// SHA-256 of a certificate's DER encoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    /// The 32 digest bytes.
    pub const fn bytes(self) -> [u8; 32] {
        self.0
    }

    /// Lowercase hex, 64 characters.
    pub fn hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        out
    }

    /// A digest this crate already computed.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Parse 64 hexadecimal digits.
    pub fn parse_hex(text: &str) -> Option<Self> {
        if text.len() != 64 {
            return None;
        }
        let mut out = [0; 32];
        let bytes = text.as_bytes();
        for index in 0..32 {
            let high = nibble(bytes[index * 2])?;
            let low = nibble(bytes[index * 2 + 1])?;
            out[index] = (high << 4) | low;
        }
        Some(Self(out))
    }
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// A certificate subject or issuer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubjectName(String);

impl SubjectName {
    /// A non-empty name of at most [`MAX_SUBJECT_BYTES`] bytes.
    ///
    /// Leading or trailing whitespace, a control character, and PEM armor
    /// are rejected.
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty()
            || text.len() > MAX_SUBJECT_BYTES
            || text.starts_with(char::is_whitespace)
            || text.ends_with(char::is_whitespace)
            || text.contains("-----")
            || text.chars().any(|character| character.is_control())
        {
            return None;
        }
        Some(Self(text.to_string()))
    }

    /// The name as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One client certificate the enterprise file named.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientOffer {
    hosts: PatternSet,
    subject: SubjectName,
    issuer: Option<SubjectName>,
    fingerprint: Fingerprint,
    material_ready: bool,
}

impl ClientOffer {
    /// An offer whose host set is not empty.
    pub fn new(
        hosts: PatternSet,
        subject: SubjectName,
        issuer: Option<SubjectName>,
        fingerprint: Fingerprint,
        material_ready: bool,
    ) -> Option<Self> {
        if hosts.is_empty() {
            return None;
        }
        Some(Self {
            hosts,
            subject,
            issuer,
            fingerprint,
            material_ready,
        })
    }

    /// The same offer, with material marked ready or not.
    pub fn with_material_ready(self, ready: bool) -> Self {
        Self {
            material_ready: ready,
            ..self
        }
    }

    /// Hosts this certificate may be presented to.
    pub fn hosts(&self) -> &PatternSet {
        &self.hosts
    }

    /// The subject the hook reports.
    pub fn subject(&self) -> &SubjectName {
        &self.subject
    }

    /// The issuer, when the file named one.
    pub fn issuer(&self) -> Option<&SubjectName> {
        self.issuer.as_ref()
    }

    /// SHA-256 of the certificate the file named.
    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }

    /// Whether the host has loaded a key for this fingerprint.
    pub fn material_ready(&self) -> bool {
        self.material_ready
    }
}

/// Client certificates from one enterprise file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnterpriseAuth {
    offers: Vec<ClientOffer>,
}

impl EnterpriseAuth {
    /// No client certificates.
    pub fn empty() -> Self {
        Self { offers: Vec::new() }
    }

    /// At most [`MAX_CLIENT_CERTIFICATES`] offers.
    pub fn try_from_offers(offers: Vec<ClientOffer>) -> Option<Self> {
        if offers.len() > MAX_CLIENT_CERTIFICATES {
            return None;
        }
        Some(Self { offers })
    }

    /// The offers, in file order.
    pub fn offers(&self) -> &[ClientOffer] {
        &self.offers
    }

    /// Mark each offer whose fingerprint is in `ready`.
    pub fn mark_ready(self, ready: &[Fingerprint]) -> Self {
        let offers = self
            .offers
            .into_iter()
            .map(|offer| {
                let present = ready.contains(&offer.fingerprint());
                offer.with_material_ready(present)
            })
            .collect();
        Self { offers }
    }
}

impl Default for EnterpriseAuth {
    fn default() -> Self {
        Self::empty()
    }
}

/// Why the webview asked.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TlsKind {
    /// The server certificate is being evaluated.
    ServerTrust,
    /// The server asked for a client certificate.
    ClientCertificate {
        /// Issuer names the server sent, capped by the decision.
        acceptable_issuers: Vec<String>,
        /// Fingerprints the platform can already select, in platform order.
        ///
        /// `None` is a slot that did not parse. The slot stays so a later
        /// index still names the platform's certificate.
        available: Vec<Option<Fingerprint>>,
    },
}

/// One TLS challenge from the webview.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsChallenge {
    /// Host text from the platform, before this crate normalizes it.
    pub host: String,
    /// TCP port. `0` means the platform did not report one.
    pub port: u16,
    /// The challenge is for the proxy, not the origin.
    pub proxy: bool,
    /// Which TLS decision was asked.
    pub kind: TlsKind,
}

/// What the host should tell the webview.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsAction {
    /// Leave the platform's own handling in place.
    PerformDefault,
    /// Reject the challenge.
    Cancel,
    /// Present the key material for this fingerprint.
    Present(Fingerprint),
    /// Select the platform-listed certificate at this index.
    SelectAvailable(usize),
    /// Trust the server when it chains to the system roots or the extra CAs.
    TrustExtraCa,
}

/// Why [`decide_tls`] chose its action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsCause {
    /// The challenge is for the proxy.
    Proxy,
    /// The host or port cannot be scoped.
    UnscopedHost,
    /// The host is outside the allowlist, so extra CAs stay unused.
    UnrelatedHost,
    /// No extra CA is configured.
    SystemRoots,
    /// The allowlist matches and the bundle is non-empty.
    AllowedHost,
    /// The allowlist refuses this host.
    HostNotAllowed,
    /// No configured certificate matches, and the platform picker may open.
    OsPicker,
    /// The server's issuer list excluded every matching offer.
    IssuerMismatch,
    /// A matching offer has no loaded key and is not in the platform list.
    MaterialMissing,
    /// More than one offer could be presented.
    AmbiguousClientCertificate,
    /// One offer has loaded key material.
    ClientCertificateReady,
    /// One offer is already in the platform list.
    AvailableCertificate,
    /// A PKCS#12 identity was already given to the platform, so the picker stays closed.
    Pkcs12Installed,
}

impl TlsCause {
    /// A stable word for an audit line.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proxy => "proxy",
            Self::UnscopedHost => "unscoped-host",
            Self::UnrelatedHost => "unrelated-host",
            Self::SystemRoots => "system-roots",
            Self::AllowedHost => "allowed-host",
            Self::HostNotAllowed => "host-not-allowed",
            Self::OsPicker => "os-picker",
            Self::IssuerMismatch => "issuer-mismatch",
            Self::MaterialMissing => "material-missing",
            Self::AmbiguousClientCertificate => "ambiguous-client-certificate",
            Self::ClientCertificateReady => "client-certificate-ready",
            Self::AvailableCertificate => "available-certificate",
            Self::Pkcs12Installed => "pkcs12-installed",
        }
    }
}

/// The decision for one challenge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsDecision {
    action: TlsAction,
    cause: TlsCause,
    subject: Option<SubjectName>,
}

impl TlsDecision {
    /// What the webview should do before the audit gate.
    pub fn action(&self) -> TlsAction {
        self.action
    }

    /// Why that action was chosen.
    pub fn cause(&self) -> TlsCause {
        self.cause
    }

    /// The subject, when a client certificate was chosen.
    pub fn subject(&self) -> Option<&SubjectName> {
        self.subject.as_ref()
    }
}

fn decision(action: TlsAction, cause: TlsCause, subject: Option<SubjectName>) -> TlsDecision {
    TlsDecision {
        action,
        cause,
        subject,
    }
}

/// The policy and the enterprise file the decision reads.
pub struct TlsContext<'a> {
    /// The browser policy, when one is loaded.
    pub policy: Option<&'a BrowserPolicy>,
    /// Client certificates from the enterprise file.
    pub auth: &'a EnterpriseAuth,
    /// A PKCS#12 identity was already given to the platform for an earlier challenge.
    pub pkcs12_presented: bool,
}

/// Choose an action for `challenge`.
///
/// Extra CA trust and client certificates are limited to one parsed host.
/// A proxy never receives either.
pub fn decide_tls(challenge: &TlsChallenge, context: &TlsContext<'_>) -> TlsDecision {
    let host = host_key(&challenge.host);
    let scoped = challenge.port != 0 && host.len() <= 253 && EndpointHost::parse(host).is_ok();
    match &challenge.kind {
        TlsKind::ServerTrust => {
            decide_server(challenge.proxy, scoped, host, challenge.port, context)
        }
        TlsKind::ClientCertificate {
            acceptable_issuers,
            available,
        } => decide_client(
            challenge.proxy,
            scoped,
            host,
            challenge.port,
            acceptable_issuers,
            available,
            context,
        ),
    }
}

fn decide_server(
    proxy: bool,
    scoped: bool,
    host: &str,
    port: u16,
    context: &TlsContext<'_>,
) -> TlsDecision {
    if proxy {
        return decision(TlsAction::PerformDefault, TlsCause::Proxy, None);
    }
    if !scoped {
        return decision(TlsAction::PerformDefault, TlsCause::UnscopedHost, None);
    }
    let Some(policy) = context.policy else {
        return decision(TlsAction::PerformDefault, TlsCause::SystemRoots, None);
    };
    if policy.ca_bundle().is_empty() {
        return decision(TlsAction::PerformDefault, TlsCause::SystemRoots, None);
    }
    if !policy.allows(host, port) {
        return decision(TlsAction::PerformDefault, TlsCause::UnrelatedHost, None);
    }
    decision(TlsAction::TrustExtraCa, TlsCause::AllowedHost, None)
}

fn decide_client(
    proxy: bool,
    scoped: bool,
    host: &str,
    port: u16,
    issuers: &[String],
    available: &[Option<Fingerprint>],
    context: &TlsContext<'_>,
) -> TlsDecision {
    if proxy {
        return decision(TlsAction::Cancel, TlsCause::Proxy, None);
    }
    if !scoped {
        return decision(TlsAction::Cancel, TlsCause::UnscopedHost, None);
    }
    let available: Vec<Option<Fingerprint>> = available
        .iter()
        .copied()
        .take(MAX_AVAILABLE_CERTIFICATES)
        .collect();
    let host_matches: Vec<&ClientOffer> = context
        .auth
        .offers()
        .iter()
        .filter(|offer| offer.hosts().matches(host, port))
        .collect();
    if host_matches.is_empty() {
        return if policy_denies(context.policy, host, port) {
            decision(TlsAction::Cancel, TlsCause::HostNotAllowed, None)
        } else if context.pkcs12_presented {
            decision(TlsAction::Cancel, TlsCause::Pkcs12Installed, None)
        } else {
            decision(TlsAction::PerformDefault, TlsCause::OsPicker, None)
        };
    }
    let issuer_matches: Vec<&ClientOffer> = host_matches
        .iter()
        .copied()
        .filter(|offer| issuer_ok(offer, issuers))
        .collect();
    if issuer_matches.is_empty() {
        return decision(TlsAction::Cancel, TlsCause::IssuerMismatch, None);
    }
    let usable: Vec<&ClientOffer> = issuer_matches
        .iter()
        .copied()
        .filter(|offer| {
            offer.material_ready()
                || available
                    .iter()
                    .any(|fingerprint| fingerprint == &Some(offer.fingerprint()))
        })
        .collect();
    match usable.as_slice() {
        [offer] => {
            let subject = Some(offer.subject().clone());
            if let Some(index) = available
                .iter()
                .position(|fingerprint| fingerprint == &Some(offer.fingerprint()))
            {
                decision(
                    TlsAction::SelectAvailable(index),
                    TlsCause::AvailableCertificate,
                    subject,
                )
            } else {
                decision(
                    TlsAction::Present(offer.fingerprint()),
                    TlsCause::ClientCertificateReady,
                    subject,
                )
            }
        }
        [] => decision(TlsAction::Cancel, TlsCause::MaterialMissing, None),
        _ => decision(
            TlsAction::Cancel,
            TlsCause::AmbiguousClientCertificate,
            None,
        ),
    }
}

fn policy_denies(policy: Option<&BrowserPolicy>, host: &str, port: u16) -> bool {
    policy.is_some_and(|policy| !policy.allows(host, port))
}

fn issuer_ok(offer: &ClientOffer, issuers: &[String]) -> bool {
    let listed: Vec<&str> = issuers
        .iter()
        .map(String::as_str)
        .filter(|issuer| issuer.len() <= MAX_SUBJECT_BYTES && !issuer.chars().any(char::is_control))
        .take(MAX_ACCEPTABLE_ISSUERS)
        .collect();
    if listed.is_empty() {
        return issuers.is_empty();
    }
    let Some(issuer) = offer.issuer() else {
        return false;
    };
    listed
        .iter()
        .any(|candidate| same_name(candidate, issuer.as_str()))
}

fn same_name(left: &str, right: &str) -> bool {
    let left = left.trim();
    let right = right.trim();
    left.eq_ignore_ascii_case(right)
}

fn host_key(host: &str) -> &str {
    match host.strip_prefix('[') {
        Some(rest) => rest.strip_suffix(']').unwrap_or(host),
        None => host,
    }
}

/// PEM concatenation of the public extra CAs.
///
/// Empty when the bundle is empty. The text is certificates, not keys.
pub fn extra_ca_pem(bundle: &CaBundle) -> String {
    let mut pem = String::new();
    for certificate in bundle.iter() {
        pem.push_str(&certificate.to_pem());
    }
    pem
}

/// The extra-CA PEM when the bundle has at least one certificate.
pub fn trust_anchors(policy: &BrowserPolicy) -> Option<String> {
    let pem = extra_ca_pem(policy.ca_bundle());
    if pem.is_empty() {
        None
    } else {
        Some(pem)
    }
}

/// How the wry hook trait should hear a decision, before the audit gate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HookAnswer {
    /// The hook is not choosing. The platform default stays.
    Unsupported,
    /// The challenge is cancelled.
    Cancel,
    /// Present the certificate with this subject.
    Select(SubjectName),
    /// Trust the server for this challenge.
    Trust,
}

/// Map a decision onto the hook vocabulary.
///
/// A presentation without a subject cancels. The platform default stays
/// unsupported, which is not a trust decision.
pub fn hook_answer(decision: &TlsDecision) -> HookAnswer {
    match decision.action {
        TlsAction::PerformDefault => HookAnswer::Unsupported,
        TlsAction::Cancel => HookAnswer::Cancel,
        TlsAction::TrustExtraCa => HookAnswer::Trust,
        TlsAction::Present(_) | TlsAction::SelectAvailable(_) => match &decision.subject {
            Some(subject) => HookAnswer::Select(subject.clone()),
            None => HookAnswer::Cancel,
        },
    }
}

/// The action after the index cap, still before the audit gate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireAction {
    /// Platform default.
    Default,
    /// Reject the challenge.
    Cancel,
    /// Present key material for this fingerprint.
    Present(Fingerprint),
    /// Select a platform certificate. The index is below [`MAX_AVAILABLE_CERTIFICATES`].
    Select(usize),
    /// Add the extra CAs for this challenge.
    Trust,
}

/// Drop a selection index the platform list cannot hold.
pub fn wire_action(action: TlsAction) -> WireAction {
    match action {
        TlsAction::PerformDefault => WireAction::Default,
        TlsAction::Cancel => WireAction::Cancel,
        TlsAction::TrustExtraCa => WireAction::Trust,
        TlsAction::Present(fingerprint) => WireAction::Present(fingerprint),
        TlsAction::SelectAvailable(index) if index < MAX_AVAILABLE_CERTIFICATES => {
            WireAction::Select(index)
        }
        TlsAction::SelectAvailable(_) => WireAction::Cancel,
    }
}

/// Apply the audit gate.
///
/// A missing record does not present a key and does not add an extra CA.
/// Cancel and the platform default still stand.
pub fn commit_tls(action: TlsAction, recorded: bool) -> TlsAction {
    if recorded {
        return action;
    }
    match action {
        TlsAction::Present(_) | TlsAction::SelectAvailable(_) => TlsAction::Cancel,
        TlsAction::TrustExtraCa => TlsAction::PerformDefault,
        other => other,
    }
}

/// One audit line's fields. The host is `unscoped` when it does not parse.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsAuditRecord {
    host: String,
    port: u16,
    proxy: bool,
    kind: &'static str,
    action: String,
    cause: &'static str,
    initiator: &'static str,
    subject: Option<String>,
}

impl TlsAuditRecord {
    /// The host that was recorded.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The action that was recorded.
    pub fn action(&self) -> &str {
        &self.action
    }

    /// The cause word.
    pub fn cause(&self) -> &'static str {
        self.cause
    }

    /// Who started the challenge.
    pub fn initiator(&self) -> &'static str {
        self.initiator
    }

    /// Whether the challenge was for the proxy.
    pub fn proxy(&self) -> bool {
        self.proxy
    }

    /// The port that was recorded.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// `server-trust` or `client-certificate`.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// The subject, when a certificate was chosen.
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }
}

/// Build the audit record for a challenge and the action after [`commit_tls`].
pub fn audit_record(
    challenge: &TlsChallenge,
    decision: &TlsDecision,
    committed: TlsAction,
) -> TlsAuditRecord {
    let host = host_key(&challenge.host);
    let host = if host.len() <= 253 && EndpointHost::parse(host).is_ok() {
        host.to_string()
    } else {
        "unscoped".to_string()
    };
    let kind = match challenge.kind {
        TlsKind::ServerTrust => "server-trust",
        TlsKind::ClientCertificate { .. } => "client-certificate",
    };
    let subject = match committed {
        TlsAction::Present(_) | TlsAction::SelectAvailable(_) => decision
            .subject
            .as_ref()
            .map(|subject| subject.as_str().to_string()),
        _ => None,
    };
    TlsAuditRecord {
        host,
        port: challenge.port,
        proxy: challenge.proxy,
        kind,
        action: action_label(committed),
        cause: decision.cause.as_str(),
        initiator: "webview",
        subject,
    }
}

fn action_label(action: TlsAction) -> String {
    match action {
        TlsAction::PerformDefault => "default".to_string(),
        TlsAction::Cancel => "cancel".to_string(),
        TlsAction::TrustExtraCa => "trust-extra-ca".to_string(),
        TlsAction::Present(fingerprint) => format!("present:{}", fingerprint.hex()),
        TlsAction::SelectAvailable(index) if index < MAX_AVAILABLE_CERTIFICATES => {
            format!("select:{index}")
        }
        TlsAction::SelectAvailable(_) => "cancel".to_string(),
    }
}

/// Kerberos hosts that survived the allowlist, and the Windows argument.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KerberosPlan {
    hosts: Vec<HostPattern>,
    windows_argument: Option<String>,
}

impl KerberosPlan {
    /// Covered hosts, in canonical order.
    pub fn hosts(&self) -> &[HostPattern] {
        &self.hosts
    }

    /// `--auth-server-allowlist=` when there is at least one covered host.
    pub fn windows_argument(&self) -> Option<&str> {
        self.windows_argument.as_deref()
    }
}

/// Keep Kerberos hosts the allowlist covers.
///
/// `allowlist` of `None` covers nothing: no Windows argument is produced.
/// A list that cannot be passed as one safe argument becomes
/// `--auth-server-allowlist=refused.invalid`, which matches no real host.
pub fn kerberos_plan(configured: &[HostPattern], allowlist: Option<&Allowlist>) -> KerberosPlan {
    let Some(allowlist) = allowlist else {
        return KerberosPlan {
            hosts: Vec::new(),
            windows_argument: None,
        };
    };
    let mut hosts: Vec<HostPattern> = configured
        .iter()
        .filter(|pattern| allowlist.iter().any(|allowed| allowed.covers(pattern)))
        .take(MAX_KERBEROS_HOSTS)
        .cloned()
        .collect();
    hosts.sort();
    hosts.dedup();
    let windows_argument = windows_argument(&hosts);
    KerberosPlan {
        hosts,
        windows_argument,
    }
}

fn windows_argument(hosts: &[HostPattern]) -> Option<String> {
    if hosts.is_empty() {
        return None;
    }
    let mut body = String::new();
    for (index, host) in hosts.iter().enumerate() {
        if index > 0 {
            body.push(',');
        }
        let text = host.to_string();
        if text.is_empty()
            || text == "*"
            || text
                .chars()
                .any(|character| character.is_whitespace() || matches!(character, '"' | '\'' | ';'))
        {
            return Some(WINDOWS_AUTH_RESTRICTED.to_string());
        }
        body.push_str(&text);
    }
    let argument = format!("{WINDOWS_AUTH_PREFIX}{body}");
    if argument.len() > WINDOWS_ARGUMENT_CAP || argument.contains("--disable") {
        return Some(WINDOWS_AUTH_RESTRICTED.to_string());
    }
    Some(argument)
}

/// Which operating system's webview is answering a passkey request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopOs {
    /// WKWebView.
    Macos,
    /// WebView2.
    Windows,
    /// WebKitGTK.
    Linux,
    /// A system this browser does not ship a webview for.
    Other,
}

/// Whether the webview's platform authenticator receives the request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasskeySupport {
    /// Windows Hello or a held Apple WebAuthn entitlement.
    Platform,
    /// Show [`PASSKEY_FALLBACK_MESSAGE`] and refuse the page's request.
    Fallback,
}

/// Platform passkeys on Windows, and on macOS only when the entitlement is held.
pub fn passkey_support(os: DesktopOs, webauthn_entitlement: bool) -> PasskeySupport {
    match os {
        DesktopOs::Windows => PasskeySupport::Platform,
        DesktopOs::Macos if webauthn_entitlement => PasskeySupport::Platform,
        DesktopOs::Macos | DesktopOs::Linux | DesktopOs::Other => PasskeySupport::Fallback,
    }
}

impl fmt::Display for PasskeySupport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Platform => "platform",
            Self::Fallback => "fallback",
        })
    }
}
