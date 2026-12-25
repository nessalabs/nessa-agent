use std::cell::{Cell, RefCell};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use super::cookie_helper::{CookieHelperSession, HELPER_TIMEOUT};
use super::infrastructure::helper_process::ProcessHelpers;

#[cfg(test)]
use nessa_browser_contracts::hooks::{
    AuthChallenge, AuthChallengeKind, AuthDecision, CertificateName, WryHooks,
};
use nessa_browser_policy::{
    audit_record, commit_tls, decide_tls, decode_enterprise_auth, decode_policy, encode_tls_audit,
    kerberos_plan, leaf_fingerprint, passkey_support, trust_anchors, wire_action, BrowserPolicy,
    DesktopOs, EnterpriseAuth, Fingerprint, PasskeySupport, TlsAction, TlsAuditRecord,
    TlsChallenge, TlsContext, TlsKind, WireAction, PASSKEY_FALLBACK_MESSAGE,
};
#[cfg(test)]
use nessa_browser_policy::{hook_answer, HookAnswer};
use tauri::{Emitter, WebviewWindow};
use wry::{
    AuthenticationChallenge, AuthenticationChallengeKind, AuthenticationChallengeResponse,
    ClientCertificate, WebViewBuilder,
};
use zeroize::Zeroizing;

const MAX_KEY_PEM_BYTES: usize = 64 * 1024;
const MAX_CERT_PEM_BYTES: usize = 64 * 1024;
const MAX_PKCS12_BYTES: usize = 256 * 1024;
const MIN_PKCS12_BYTES: usize = 64;
const MAX_PASSWORD_BYTES: usize = 1024;
const MAX_AUDIT_LINE_BYTES: usize = 4096;

pub(super) fn entitlement_value_grants(value: Option<bool>) -> bool {
    value == Some(true)
}

fn read_webauthn_entitlement() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        macos_webauthn_entitlement()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn webauthn_entitlement_held() -> bool {
    entitlement_value_grants(read_webauthn_entitlement())
}

#[cfg(target_os = "macos")]
fn macos_webauthn_entitlement() -> Option<bool> {
    use std::ffi::{c_void, CStr};
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecTaskCreateFromSelf(allocator: *const c_void) -> *mut c_void;
        fn SecTaskCopyValueForEntitlement(
            task: *mut c_void,
            entitlement: *const c_void,
            error: *mut *mut c_void,
        ) -> *const c_void;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: *const c_void);
        fn CFBooleanGetValue(boolean: *const c_void) -> u8;
        fn CFGetTypeID(value: *const c_void) -> usize;
        fn CFBooleanGetTypeID() -> usize;
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const i8,
            encoding: u32,
        ) -> *const c_void;
    }
    const UTF8: u32 = 0x0800_0100;
    let mut owned = b"com.apple.developer.web-browser.public-key-credential".to_vec();
    owned.push(0);
    let name = CStr::from_bytes_with_nul(&owned).ok()?;
    // SAFETY: the name is a static C string; null objects are not released, and each created object is released once.
    unsafe {
        let string = CFStringCreateWithCString(std::ptr::null(), name.as_ptr(), UTF8);
        if string.is_null() {
            return None;
        }
        let task = SecTaskCreateFromSelf(std::ptr::null());
        if task.is_null() {
            CFRelease(string);
            return None;
        }
        let value = SecTaskCopyValueForEntitlement(task, string, std::ptr::null_mut());
        let granted = if value.is_null() {
            None
        } else if CFGetTypeID(value) == CFBooleanGetTypeID() {
            Some(CFBooleanGetValue(value) != 0)
        } else {
            None
        };
        if !value.is_null() {
            CFRelease(value);
        }
        CFRelease(task);
        CFRelease(string);
        granted
    }
}

fn desktop_os() -> DesktopOs {
    if cfg!(target_os = "macos") {
        DesktopOs::Macos
    } else if cfg!(target_os = "windows") {
        DesktopOs::Windows
    } else if cfg!(target_os = "linux") {
        DesktopOs::Linux
    } else {
        DesktopOs::Other
    }
}

fn process_passkey() -> PasskeySupport {
    passkey_support(desktop_os(), webauthn_entitlement_held())
}

struct Material {
    fingerprint: Fingerprint,
    certificate_pem: String,
    private_key_pem: Option<Zeroizing<String>>,
    pkcs12: Option<Zeroizing<Vec<u8>>>,
    password: Option<Zeroizing<String>>,
}

impl std::fmt::Debug for Material {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Material")
            .field("fingerprint", &self.fingerprint.hex())
            .field("certificate_pem", &self.certificate_pem)
            .field(
                "private_key_pem",
                &self.private_key_pem.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "pkcs12",
                &self
                    .pkcs12
                    .as_ref()
                    .map(|bytes| format!("<redacted {} bytes>", bytes.len())),
            )
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl Material {
    fn certificate(&self) -> ClientCertificate {
        ClientCertificate {
            certificate_pem: self.certificate_pem.clone(),
            private_key_pem: self.private_key_pem.as_ref().map(|key| key.to_string()),
            pkcs12_der: self.pkcs12.as_ref().map(|bytes| bytes.to_vec()),
            password: self.password.as_ref().map(|password| password.to_string()),
        }
    }
}

#[derive(Default)]
struct MaterialStore {
    items: Vec<Material>,
}

impl MaterialStore {
    fn get(&self, fingerprint: Fingerprint) -> Option<&Material> {
        self.items
            .iter()
            .find(|item| item.fingerprint == fingerprint)
    }
}

struct Loaded {
    root: Option<PathBuf>,
    policy: Option<BrowserPolicy>,
    auth: EnterpriseAuth,
    material: MaterialStore,
    #[cfg_attr(not(windows), allow(dead_code))]
    kerberos_argument: Option<String>,
    passkey: PasskeySupport,
    pkcs12_presented: bool,
    helpers: nessa_browser_policy::CookieHelpers,
}

impl Loaded {
    fn initial() -> Self {
        Self {
            root: None,
            policy: None,
            auth: EnterpriseAuth::empty(),
            material: MaterialStore::default(),
            kerberos_argument: None,
            passkey: process_passkey(),
            pkcs12_presented: false,
            helpers: nessa_browser_policy::CookieHelpers::empty(),
        }
    }

    fn read(root: &Path) -> Self {
        let policy = read_policy(root);
        let decoded = read_auth(root);
        let helpers = decoded.cookie_helpers().clone();
        let (auth, material) = load_material(root, decoded.auth().clone());
        let plan = kerberos_plan(
            decoded.kerberos(),
            policy.as_ref().map(|policy| policy.allowlist()),
        );
        Self {
            root: Some(root.to_path_buf()),
            policy,
            auth,
            material,
            kerberos_argument: plan.windows_argument().map(str::to_string),
            passkey: process_passkey(),
            pkcs12_presented: false,
            helpers,
        }
    }
}

fn read_policy(root: &Path) -> Option<BrowserPolicy> {
    let text = match std::fs::read_to_string(root.join("browser-policy.json")) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => {
            tracing::warn!("browser policy file was not read");
            return None;
        }
    };
    match decode_policy(&text) {
        Ok(decoded) => Some(decoded.policy().clone()),
        Err(error) => {
            tracing::warn!(fault = %error, "browser policy was not applied");
            None
        }
    }
}

fn read_auth(root: &Path) -> nessa_browser_policy::DecodedEnterpriseAuth {
    let text = match std::fs::read_to_string(root.join("enterprise-auth.json")) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return decode_enterprise_auth("{}");
        }
        Err(_) => {
            tracing::warn!("enterprise auth file was not read");
            return decode_enterprise_auth("{}");
        }
    };
    let decoded = decode_enterprise_auth(&text);
    if !decoded.faults().is_empty() {
        tracing::warn!(
            faults = decoded.faults().len(),
            "enterprise auth entries were skipped"
        );
    }
    decoded
}

fn load_material(root: &Path, auth: EnterpriseAuth) -> (EnterpriseAuth, MaterialStore) {
    let mut ready = Vec::new();
    let mut items = Vec::new();
    for offer in auth.offers() {
        let Some(material) = load_one(root, offer.fingerprint()) else {
            continue;
        };
        ready.push(material.fingerprint);
        items.push(material);
    }
    (auth.mark_ready(&ready), MaterialStore { items })
}

fn load_one(root: &Path, fingerprint: Fingerprint) -> Option<Material> {
    let certificate = read_capped(
        &material_path(root, fingerprint, "crt")?,
        MAX_CERT_PEM_BYTES,
    )
    .and_then(|bytes| certificate_text(&bytes, fingerprint));
    let key = read_capped(&material_path(root, fingerprint, "key")?, MAX_KEY_PEM_BYTES)
        .and_then(|bytes| private_key_text(&bytes));
    let pkcs12 = read_capped(&material_path(root, fingerprint, "p12")?, MAX_PKCS12_BYTES)
        .and_then(|bytes| pkcs12_der(&bytes));
    let password = password_file(&material_path(root, fingerprint, "pass")?)?;
    let pem_ready = certificate.is_some() && key.is_some();
    let p12_ready = pkcs12.is_some();
    let ready = if cfg!(target_os = "linux") {
        pem_ready
    } else {
        p12_ready || pem_ready
    };
    if !ready {
        return None;
    }
    Some(Material {
        fingerprint,
        certificate_pem: certificate.unwrap_or_default(),
        private_key_pem: key,
        pkcs12,
        password,
    })
}

fn material_path(root: &Path, fingerprint: Fingerprint, suffix: &str) -> Option<PathBuf> {
    let name = fingerprint.hex();
    if name.len() != 64 || !name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(root.join("client-certs").join(format!("{name}.{suffix}")))
}

fn password_file(path: &Path) -> Option<Option<Zeroizing<String>>> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(None),
        Err(_) => None,
        Ok(_) => {
            let bytes = read_capped(path, MAX_PASSWORD_BYTES)?;
            Some(Some(password_text(&bytes)?))
        }
    }
}

fn read_capped(path: &Path, max: usize) -> Option<Zeroizing<Vec<u8>>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > max as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > max {
        return None;
    }
    Some(Zeroizing::new(bytes))
}

fn contains_ascii(bytes: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && bytes.windows(needle.len()).any(|window| window == needle)
}

fn certificate_text(bytes: &[u8], expected: Fingerprint) -> Option<String> {
    if bytes.len() > MAX_CERT_PEM_BYTES {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let digest = leaf_fingerprint(text).ok()?;
    if Fingerprint::from_bytes(digest) != expected {
        return None;
    }
    Some(text.to_string())
}

fn private_key_text(bytes: &[u8]) -> Option<Zeroizing<String>> {
    if bytes.len() > MAX_KEY_PEM_BYTES || contains_ascii(bytes, b"\0") {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    if !text.contains("-----BEGIN") || !text.contains("PRIVATE KEY") {
        return None;
    }
    Some(Zeroizing::new(text.to_string()))
}

fn pkcs12_der(bytes: &Zeroizing<Vec<u8>>) -> Option<Zeroizing<Vec<u8>>> {
    if bytes.len() < MIN_PKCS12_BYTES
        || bytes.len() > MAX_PKCS12_BYTES
        || bytes.first() != Some(&0x30)
        || contains_ascii(bytes, b"PRIVATE KEY")
        || contains_ascii(bytes, b"-----BEGIN")
    {
        return None;
    }
    Some(Zeroizing::new(bytes.to_vec()))
}

fn password_text(bytes: &[u8]) -> Option<Zeroizing<String>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    let text = text.strip_suffix('\r').unwrap_or(text);
    if text.len() > MAX_PASSWORD_BYTES
        || text
            .chars()
            .any(|character| character == '\0' || character == '\n' || character == '\r')
    {
        return None;
    }
    Some(Zeroizing::new(text.to_string()))
}

fn observed_millis() -> u128 {
    nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

fn write_audit(root: Option<&Path>, record: &TlsAuditRecord) -> bool {
    let line = encode_tls_audit(record);
    if line.contains("PRIVATE KEY") || line.contains("-----BEGIN") {
        return false;
    }
    append_audit_line(root, "enterprise-tls-audit.jsonl", &line)
}

pub(super) fn append_audit_line(root: Option<&Path>, file: &str, line: &str) -> bool {
    let Some(root) = root else {
        return false;
    };
    if line.len() > MAX_AUDIT_LINE_BYTES {
        return false;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(root.join(file)) {
        Ok(file) => file,
        Err(_) => return false,
    };
    let text = format!(
        "{{\"observedAt\":{},\"record\":{line}}}\n",
        observed_millis()
    );
    file.write_all(text.as_bytes()).is_ok() && file.sync_all().is_ok()
}

fn from_wry(challenge: &AuthenticationChallenge) -> Option<TlsChallenge> {
    let kind = match &challenge.kind {
        AuthenticationChallengeKind::ServerTrust { .. } => TlsKind::ServerTrust,
        AuthenticationChallengeKind::ClientCertificate {
            acceptable_issuers,
            available,
        } => TlsKind::ClientCertificate {
            acceptable_issuers: acceptable_issuers
                .iter()
                .take(nessa_browser_policy::MAX_ACCEPTABLE_ISSUERS)
                .cloned()
                .collect(),
            available: available
                .iter()
                .take(nessa_browser_policy::MAX_AVAILABLE_CERTIFICATES)
                .map(|certificate| {
                    leaf_fingerprint(&certificate.pem)
                        .ok()
                        .map(Fingerprint::from_bytes)
                })
                .collect(),
        },
        _ => return None,
    };
    Some(TlsChallenge {
        host: challenge.host.clone(),
        port: challenge.port,
        proxy: challenge.is_proxy,
        kind,
    })
}

fn locked_challenge(challenge: &AuthenticationChallenge) -> AuthenticationChallengeResponse {
    match &challenge.kind {
        AuthenticationChallengeKind::ClientCertificate { .. } => {
            AuthenticationChallengeResponse::Cancel
        }
        _ => AuthenticationChallengeResponse::PerformDefault,
    }
}

fn respond(
    loaded: &Loaded,
    challenge: &AuthenticationChallenge,
) -> AuthenticationChallengeResponse {
    let Some(tls) = from_wry(challenge) else {
        return AuthenticationChallengeResponse::PerformDefault;
    };
    let decision = decide_tls(
        &tls,
        &TlsContext {
            policy: loaded.policy.as_ref(),
            auth: &loaded.auth,
            pkcs12_presented: loaded.pkcs12_presented,
        },
    );
    let record = audit_record(&tls, &decision, decision.action());
    let recorded = write_audit(loaded.root.as_deref(), &record);
    answer(loaded, commit_tls(decision.action(), recorded))
}

fn remember_pkcs12(loaded: &mut Loaded, response: &AuthenticationChallengeResponse) {
    match response {
        AuthenticationChallengeResponse::UseClientCertificate(certificate)
            if certificate
                .pkcs12_der
                .as_ref()
                .is_some_and(|der| !der.is_empty()) =>
        {
            loaded.pkcs12_presented = true;
        }
        _ => {}
    }
}

fn answer(loaded: &Loaded, action: TlsAction) -> AuthenticationChallengeResponse {
    match wire_action(action) {
        WireAction::Default => AuthenticationChallengeResponse::PerformDefault,
        WireAction::Cancel => AuthenticationChallengeResponse::Cancel,
        WireAction::Trust => match loaded.policy.as_ref().and_then(trust_anchors) {
            Some(pem) if !pem.is_empty() => {
                AuthenticationChallengeResponse::TrustWithExtraAnchors { extra_ca_pem: pem }
            }
            _ => AuthenticationChallengeResponse::PerformDefault,
        },
        WireAction::Present(fingerprint) => match loaded.material.get(fingerprint) {
            Some(material) => {
                AuthenticationChallengeResponse::UseClientCertificate(material.certificate())
            }
            None => AuthenticationChallengeResponse::Cancel,
        },
        WireAction::Select(index) => {
            AuthenticationChallengeResponse::SelectAvailableClientCertificate(index)
        }
    }
}

#[cfg(test)]
pub(super) struct EnterpriseHooks {
    policy: Option<BrowserPolicy>,
    auth: EnterpriseAuth,
}

#[cfg(test)]
impl EnterpriseHooks {
    pub(super) fn new(policy: Option<BrowserPolicy>, auth: EnterpriseAuth) -> Self {
        Self { policy, auth }
    }
}

#[cfg(test)]
impl WryHooks for EnterpriseHooks {
    fn on_auth_challenge(&mut self, challenge: &AuthChallenge) -> AuthDecision {
        let kind = match challenge.kind() {
            AuthChallengeKind::ClientCertificate => TlsKind::ClientCertificate {
                acceptable_issuers: Vec::new(),
                available: Vec::new(),
            },
            AuthChallengeKind::ServerTrust => TlsKind::ServerTrust,
        };
        let tls = TlsChallenge {
            host: challenge.host().host().to_string(),
            port: challenge.host().port(),
            proxy: false,
            kind,
        };
        let decision = decide_tls(
            &tls,
            &TlsContext {
                policy: self.policy.as_ref(),
                auth: &self.auth,
                pkcs12_presented: false,
            },
        );
        match hook_answer(&decision) {
            HookAnswer::Unsupported => AuthDecision::Unsupported,
            HookAnswer::Cancel => AuthDecision::Cancel,
            HookAnswer::Trust => AuthDecision::TrustServer,
            HookAnswer::Select(subject) => match CertificateName::parse(subject.as_str()) {
                Ok(name) => AuthDecision::SelectClientCertificate(name),
                Err(_) => AuthDecision::Cancel,
            },
        }
    }
}

#[derive(Clone)]
pub(super) struct EnterpriseSession {
    config: Rc<RefCell<Loaded>>,
    helpers: CookieHelperSession,
}

impl EnterpriseSession {
    pub(super) fn new() -> Self {
        Self {
            config: Rc::new(RefCell::new(Loaded::initial())),
            helpers: CookieHelperSession::new(Arc::new(ProcessHelpers {
                timeout: HELPER_TIMEOUT,
            })),
        }
    }

    pub(super) fn reload(&self, root: &Path) {
        let mut next = Loaded::read(root);
        let helpers = next.helpers.clone();
        if let Ok(mut slot) = self.config.try_borrow_mut() {
            next.pkcs12_presented = slot.pkcs12_presented;
            *slot = next;
            self.helpers.reload(root, helpers);
        }
    }

    pub(super) fn helpers(&self) -> &CookieHelperSession {
        &self.helpers
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn argument(&self) -> Option<String> {
        self.config
            .try_borrow()
            .ok()
            .and_then(|loaded| loaded.kerberos_argument.clone())
    }
}

pub(super) fn passkey_fallback_script() -> String {
    let message =
        serde_json::to_string(PASSKEY_FALLBACK_MESSAGE).unwrap_or_else(|_| "\"\"".to_string());
    let mut script = String::from(
        "(function(){var credentials=navigator.credentials;if(!credentials)return;var message=",
    );
    script.push_str(&message);
    script.push_str(
        ";function wrap(name){var original=credentials[name];if(typeof original!==\"function\")return;credentials[name]=function(options){if(!options||!options.publicKey)return original.apply(this,arguments);if(options.mediation!==\"conditional\")try{if(window.ipc&&typeof window.ipc.postMessage===\"function\")window.ipc.postMessage(\"passkey\");}catch(error){}return Promise.reject(new DOMException(message,\"NotAllowedError\"));};}wrap(\"get\");wrap(\"create\");var kind=window.PublicKeyCredential;if(!kind)return;[\"isConditionalMediationAvailable\",\"isUserVerifyingPlatformAuthenticatorAvailable\"].forEach(function(name){if(typeof kind[name]===\"function\")kind[name]=function(){return Promise.resolve(false);};});})();",
    );
    script
}

fn passkey_notice(body: &str) -> bool {
    body == "passkey" || body == "\"passkey\""
}

#[derive(Clone, serde::Serialize)]
struct PasskeyNotice<'a> {
    key: &'a str,
}

pub(super) fn secure<'a>(
    builder: WebViewBuilder<'a>,
    session: &EnterpriseSession,
    passkey: &Rc<Cell<bool>>,
    window: &WebviewWindow,
    key: &str,
    on_page: impl Fn(wry::http::Request<String>) + 'static,
) -> WebViewBuilder<'a> {
    let config = Rc::clone(&session.config);
    let builder = builder.with_authentication_challenge_handler(move |challenge| {
        let Ok(mut loaded) = config.try_borrow_mut() else {
            return locked_challenge(&challenge);
        };
        let response = respond(&loaded, &challenge);
        remember_pkcs12(&mut loaded, &response);
        response
    });
    let fallback = session
        .config
        .try_borrow()
        .map(|loaded| loaded.passkey)
        .unwrap_or(PasskeySupport::Fallback)
        == PasskeySupport::Fallback;
    let flag = Rc::clone(passkey);
    let window = window.clone();
    let key = key.to_owned();
    let builder = if fallback {
        builder.with_initialization_script(passkey_fallback_script())
    } else {
        builder
    };
    builder.with_ipc_handler(move |request| {
        if fallback && passkey_notice(request.body()) {
            flag.set(true);
            let _ = window.emit(crate::host::BROWSER_PASSKEY, PasskeyNotice { key: &key });
            return;
        }
        on_page(request);
    })
}

#[cfg(windows)]
pub(super) fn with_negotiate<'a>(
    builder: WebViewBuilder<'a>,
    session: &EnterpriseSession,
) -> WebViewBuilder<'a> {
    use wry::WebViewBuilderExtWindows;
    match session.argument() {
        Some(argument) => builder.with_additional_browser_args(argument),
        None => builder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_browser_contracts::page::ConcreteHost;
    use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose};

    const PASSWORD: &str = "s3cret-passphrase";
    const PRIVATE_KEY: &str = "-----BEGIN PRIVATE KEY-----\nnot-a-key\n-----END PRIVATE KEY-----\n";

    fn ca_pem() -> String {
        let key = KeyPair::generate().expect("key");
        let mut params = CertificateParams::default();
        params
            .distinguished_name
            .push(DnType::CommonName, "Enterprise CA");
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        params.self_signed(&key).expect("certificate").pem()
    }

    fn leaf_pem() -> String {
        let key = KeyPair::generate().expect("key");
        let mut params = CertificateParams::default();
        params.distinguished_name.push(DnType::CommonName, "Client");
        params.self_signed(&key).expect("certificate").pem()
    }

    fn policy_text() -> String {
        serde_json::json!({
            "agentAccess": "off",
            "allowlist": ["vpn.example"],
            "caBundle": [ca_pem()],
            "proxy": null,
            "revision": 1,
            "source": { "kind": "local" }
        })
        .to_string()
    }

    fn is_default(response: AuthenticationChallengeResponse) -> bool {
        matches!(response, AuthenticationChallengeResponse::PerformDefault)
    }

    fn is_cancel(response: AuthenticationChallengeResponse) -> bool {
        matches!(response, AuthenticationChallengeResponse::Cancel)
    }

    fn server(host: &str, proxy: bool) -> AuthenticationChallenge {
        AuthenticationChallenge {
            host: host.to_string(),
            port: 443,
            is_proxy: proxy,
            kind: AuthenticationChallengeKind::ServerTrust {
                server_certificate_pem: None,
                error: None,
            },
        }
    }

    fn client(
        host: &str,
        proxy: bool,
        issuers: &[&str],
        available: Vec<String>,
    ) -> AuthenticationChallenge {
        AuthenticationChallenge {
            host: host.to_string(),
            port: 443,
            is_proxy: proxy,
            kind: AuthenticationChallengeKind::ClientCertificate {
                acceptable_issuers: issuers.iter().map(|issuer| (*issuer).to_string()).collect(),
                available: available
                    .into_iter()
                    .map(|pem| wry::AvailableClientCertificate {
                        pem,
                        display_name: String::new(),
                    })
                    .collect(),
            },
        }
    }

    #[test]
    fn spec_brent_003_unreadable_config_does_not_panic() {
        let root = tempfile::tempdir().expect("temp");
        std::fs::write(
            root.path().join("enterprise-auth.json"),
            format!(r#"{{"password":"{PASSWORD}","trustAll":true}}"#),
        )
        .expect("write");
        std::fs::write(root.path().join("browser-policy.json"), "not-json").expect("write");
        let loaded = Loaded::read(root.path());
        assert!(loaded.auth.offers().is_empty());
        assert!(loaded.policy.is_none());
        assert!(loaded.kerberos_argument.is_none());
        let rendered = format!("{:?}", loaded.auth);
        assert!(!rendered.contains(PASSWORD));
        assert!(!rendered.contains("PRIVATE KEY"));
        assert!(is_default(respond(&loaded, &server("vpn.example", false))));
        assert!(is_cancel(locked_challenge(&client(
            "vpn.example",
            false,
            &[],
            vec![],
        ))));
        assert!(is_default(locked_challenge(&server("vpn.example", false))));
    }

    #[test]
    fn spec_brent_002_pkcs12_closes_other_hosts() {
        let root = tempfile::tempdir().expect("temp");
        let leaf = leaf_pem();
        let digest = Fingerprint::from_bytes(leaf_fingerprint(&leaf).expect("leaf"));
        let name = digest.hex();
        let auth = serde_json::json!({
            "clientCertificates": [{
                "fingerprint": name,
                "hosts": ["vpn.example"],
                "subject": "Client",
                "issuer": "Enterprise CA"
            }]
        });
        std::fs::write(
            root.path().join("enterprise-auth.json"),
            serde_json::to_string(&auth).expect("json"),
        )
        .expect("write");
        let directory = root.path().join("client-certs");
        std::fs::create_dir_all(&directory).expect("dir");
        std::fs::write(directory.join(format!("{name}.crt")), &leaf).expect("crt");
        std::fs::write(directory.join(format!("{name}.key")), PRIVATE_KEY).expect("key");
        std::fs::write(directory.join(format!("{name}.p12")), vec![0x30; 64]).expect("p12");
        let mut loaded = Loaded::read(root.path());
        let other = client("other.example", false, &[], vec![]);
        assert!(is_default(respond(&loaded, &other)));
        let presented = respond(&loaded, &client("vpn.example", false, &[], vec![]));
        remember_pkcs12(&mut loaded, &presented);
        assert!(loaded.pkcs12_presented);
        assert!(is_cancel(respond(&loaded, &other)));
        let session = EnterpriseSession::new();
        session.reload(root.path());
        {
            let mut slot = session.config.borrow_mut();
            slot.pkcs12_presented = true;
        }
        session.reload(root.path());
        let held = session.config.borrow();
        assert!(held.pkcs12_presented);
        assert!(is_cancel(respond(&held, &other)));
    }

    #[test]
    fn spec_brent_002_host_material() {
        let root = tempfile::tempdir().expect("temp");
        let leaf = leaf_pem();
        let digest = Fingerprint::from_bytes(leaf_fingerprint(&leaf).expect("leaf"));
        let name = digest.hex();
        let auth = serde_json::json!({
            "clientCertificates": [{
                "fingerprint": name,
                "hosts": ["vpn.example"],
                "subject": "Client",
                "issuer": "Enterprise CA"
            }],
            "kerberosHosts": ["vpn.example", "other.example"]
        });
        std::fs::write(
            root.path().join("enterprise-auth.json"),
            serde_json::to_string(&auth).expect("json"),
        )
        .expect("write");
        std::fs::write(root.path().join("browser-policy.json"), policy_text()).expect("write");
        let directory = root.path().join("client-certs");
        std::fs::create_dir_all(&directory).expect("dir");
        std::fs::write(directory.join(format!("{name}.crt")), &leaf).expect("crt");
        std::fs::write(directory.join(format!("{name}.key")), PRIVATE_KEY).expect("key");
        std::fs::write(
            directory.join(format!("{name}.pass")),
            format!("{PASSWORD}\n"),
        )
        .expect("pass");
        std::fs::write(
            directory.join(format!("{name}.p12")),
            b"-----BEGIN PRIVATE KEY-----\np12-secret-marker\n",
        )
        .expect("p12");
        let loaded = Loaded::read(root.path());
        assert_eq!(
            loaded.kerberos_argument.as_deref(),
            Some("--auth-server-allowlist=vpn.example")
        );
        let rendered = format!("{:?}", loaded.material.items);
        assert!(!rendered.contains(PASSWORD));
        assert!(!rendered.contains("PRIVATE KEY"));
        assert!(!rendered.contains("p12-secret-marker"));
        assert!(is_default(respond(&loaded, &server("vpn.example", true))));
        assert!(is_default(respond(
            &loaded,
            &server("other.example", false)
        )));
        match respond(&loaded, &server("vpn.example", false)) {
            AuthenticationChallengeResponse::TrustWithExtraAnchors { extra_ca_pem } => {
                assert!(extra_ca_pem.contains("BEGIN CERTIFICATE"));
                assert!(!extra_ca_pem.contains("PRIVATE KEY"));
            }
            other => panic!("expected extra anchors, got {other:?}"),
        }
        assert!(is_cancel(respond(
            &loaded,
            &client("vpn.example", true, &[], vec![])
        )));
        assert!(is_cancel(respond(
            &loaded,
            &client("other.example", false, &[], vec![])
        )));
        assert!(is_cancel(respond(
            &loaded,
            &client("vpn.example", false, &["Other CA"], vec![])
        )));
        match respond(
            &loaded,
            &client(
                "vpn.example",
                false,
                &[],
                vec!["not-a-certificate".to_string(), leaf.clone()],
            ),
        ) {
            AuthenticationChallengeResponse::SelectAvailableClientCertificate(1) => {}
            other => panic!("expected certificate 1, got {other:?}"),
        }
        match respond(&loaded, &client("vpn.example", false, &[], vec![])) {
            AuthenticationChallengeResponse::UseClientCertificate(certificate) => {
                assert_eq!(certificate.password.as_deref(), Some(PASSWORD));
                assert!(certificate.private_key_pem.is_some());
                assert!(certificate.pkcs12_der.is_none());
                let debug = format!("{certificate:?}");
                assert!(!debug.contains(PASSWORD));
                assert!(!debug.contains("PRIVATE KEY"));
                assert!(!debug.contains("p12-secret-marker"));
            }
            other => panic!("expected a client certificate, got {other:?}"),
        }
        let audit =
            std::fs::read_to_string(root.path().join("enterprise-tls-audit.jsonl")).expect("audit");
        assert!(audit.contains("trust-extra-ca"));
        assert!(audit.contains("present:"));
        assert!(audit.contains("\"initiator\":\"webview\""));
        assert!(!audit.contains(PASSWORD));
        assert!(!audit.contains("PRIVATE KEY"));
        assert!(!audit.contains("p12-secret-marker"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let audit_path = root.path().join("enterprise-tls-audit.jsonl");
            let before = audit.lines().count();
            std::fs::set_permissions(&audit_path, std::fs::Permissions::from_mode(0o400))
                .expect("lock");
            assert!(is_default(respond(&loaded, &server("vpn.example", false))));
            assert!(is_cancel(respond(
                &loaded,
                &client("vpn.example", false, &[], vec![])
            )));
            let after = std::fs::read_to_string(&audit_path)
                .expect("audit")
                .lines()
                .count();
            assert_eq!(before, after);
            std::fs::set_permissions(&audit_path, std::fs::Permissions::from_mode(0o600))
                .expect("unlock");
        }
        let mut hooks = EnterpriseHooks::new(loaded.policy.clone(), loaded.auth.clone());
        let host = ConcreteHost::new("vpn.example", 443).expect("host");
        assert_eq!(
            hooks.on_auth_challenge(&AuthChallenge::new(
                AuthChallengeKind::ServerTrust,
                host.clone()
            )),
            AuthDecision::TrustServer
        );
        let name = CertificateName::parse("Client").expect("name");
        assert_eq!(
            hooks.on_auth_challenge(&AuthChallenge::new(
                AuthChallengeKind::ClientCertificate,
                host
            )),
            AuthDecision::SelectClientCertificate(name)
        );
    }

    #[test]
    fn spec_brent_002_passphrase_symlink_is_not_loaded() {
        let root = tempfile::tempdir().expect("temp");
        let leaf = leaf_pem();
        let digest = Fingerprint::from_bytes(leaf_fingerprint(&leaf).expect("leaf"));
        let name = digest.hex();
        let auth = serde_json::json!({
            "clientCertificates": [{
                "fingerprint": name,
                "hosts": ["vpn.example"],
                "subject": "Client"
            }]
        });
        std::fs::write(
            root.path().join("enterprise-auth.json"),
            serde_json::to_string(&auth).expect("json"),
        )
        .expect("write");
        let directory = root.path().join("client-certs");
        std::fs::create_dir_all(&directory).expect("dir");
        std::fs::write(directory.join(format!("{name}.crt")), &leaf).expect("crt");
        std::fs::write(directory.join(format!("{name}.key")), PRIVATE_KEY).expect("key");
        let outside = root.path().join("outside.pass");
        std::fs::write(&outside, PASSWORD).expect("outside");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, directory.join(format!("{name}.pass"))).expect("link");
        #[cfg(not(unix))]
        std::fs::write(directory.join(format!("{name}.pass")), "line\nbreak").expect("pass");
        let loaded = Loaded::read(root.path());
        assert!(loaded.material.items.is_empty());
        assert!(is_cancel(respond(
            &loaded,
            &client("vpn.example", false, &[], vec![])
        )));
        let rendered = format!("{:?}", loaded.material.items);
        assert!(!rendered.contains(PASSWORD));
    }

    #[test]
    fn spec_brent_005_passkey_script() {
        assert!(entitlement_value_grants(Some(true)));
        assert!(!entitlement_value_grants(Some(false)));
        assert!(!entitlement_value_grants(None));
        #[cfg(not(target_os = "macos"))]
        assert!(!webauthn_entitlement_held());
        assert_eq!(
            passkey_support(DesktopOs::Macos, false),
            PasskeySupport::Fallback
        );
        assert_eq!(
            passkey_support(DesktopOs::Windows, false),
            PasskeySupport::Platform
        );
        let script = passkey_fallback_script();
        assert!(script.contains(PASSKEY_FALLBACK_MESSAGE));
        assert!(script.contains("postMessage(\"passkey\")"));
        assert!(script.contains("mediation!==\"conditional\""));
        assert!(script.contains("isConditionalMediationAvailable"));
        assert!(!script.contains("eval("));
        assert!(passkey_notice("passkey"));
        assert!(passkey_notice("\"passkey\""));
        assert!(!passkey_notice("passkey "));
        assert!(!passkey_notice("{\"url\":\"https://evil.example\"}"));
    }
}
