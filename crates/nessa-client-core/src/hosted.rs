//! Signing the CLI in to a hosted organization gateway
//! (`docs/state/services/auth/auth-hosted-sign-in.md`), the same sign-in the
//! desktop and web windows run through `@nessa/client`'s `HostedSignIn`:
//!
//! ```text
//! sign_in ──▶ HostedHttp: gateway /.well-known/nessa-identity, provider openid-configuration
//!         ──▶ Console: the provider's address (PKCE S256, state)
//!         ──▶ ReturnAddress: the provider's answer on 127.0.0.1 (RFC 8252 §7.3)
//!         ──▶ HostedHttp: code + verifier for tokens ──▶ TokenStore (keyed by origin)
//! current_token ──▶ TokenStore::hold ──▶ refreshed first when near expiry, still held ──▶ the caller
//! ```
//!
//! Arrows are calls. Tokens are kept under the gateway's origin and handed
//! only to a connection to that origin: `current_token` takes the origin it is for.
pub mod http;
pub mod kept;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt;
use url::Url;
use zeroize::ZeroizeOnDrop;

/// Refresh this long before the presented token expires, or a quarter of its life if shorter.
pub const REFRESH_LEAD_SECONDS: u64 = 60;

/// The tokens one gateway's sign-in holds, in the shape `@nessa/client` keeps.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct HostedTokens {
    /// The token presented to the gateway.
    pub token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// The provider's refresh token, when it issued one.
    pub refresh_token: Option<String>,
    /// The token's `exp`, in seconds.
    pub expires_at: u64,
    /// The token's `iat`, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_at: Option<u64>,
}

impl fmt::Debug for HostedTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedTokens")
            .field("token", &"[REDACTED]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_at", &self.expires_at)
            .field("issued_at", &self.issued_at)
            .finish()
    }
}

impl HostedTokens {
    /// When these tokens are due a refresh, in seconds: their lead before
    /// `expires_at`. [`current_token`] refreshes from this moment on.
    pub fn refresh_due(&self) -> u64 {
        self.expires_at.saturating_sub(self.lead())
    }
    fn lead(&self) -> u64 {
        match self.issued_at {
            Some(issued) => REFRESH_LEAD_SECONDS.min(self.expires_at.saturating_sub(issued) / 4),
            None => REFRESH_LEAD_SECONDS,
        }
    }
}

/// Why a sign-in or a token could not be had. Holds no token and no provider text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedError {
    /// The address is not an https origin (or http on this machine).
    InvalidAddress,
    /// The gateway does not sign people in with an organization.
    NotHosted,
    /// The gateway or its provider did not answer.
    Unreachable,
    /// The gateway or provider described itself wrongly.
    Mismatch,
    /// The identity provider does not accept this app's return address.
    RedirectRefused,
    /// The answer came back for another sign-in.
    StateMismatch,
    /// The provider answered `invalid_grant`: the code or refresh token is dead.
    Refused,
    /// No sign-in is held, or the provider ended it.
    SignedOut,
    /// The tokens could not be kept.
    Store,
    /// The person did not finish in time.
    TimedOut,
    /// A sign-out or a newer sign-in replaced this sign-in while its code exchange was out.
    Superseded,
}

impl fmt::Display for HostedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidAddress => {
                "the gateway address must be https:// (or http:// to this machine)"
            }
            Self::NotHosted => "that gateway does not sign people in with an organization",
            Self::Unreachable => "the gateway or its identity provider could not be reached",
            Self::Mismatch => "the gateway or its identity provider described itself wrongly",
            Self::RedirectRefused => {
                "This organization's sign-in doesn't accept this app's return address."
            }
            Self::StateMismatch => "the sign-in came back for another request",
            Self::Refused => "the identity provider refused the sign-in",
            Self::Superseded => "a sign-out or a newer sign-in replaced this sign-in",
            Self::SignedOut => "sign in to this organization with nessa login URL",
            Self::Store => "the sign-in could not be kept in the private credential directory",
            Self::TimedOut => "sign-in was not finished in the browser in time",
        })
    }
}

impl std::error::Error for HostedError {}

/// What a gateway's `/.well-known/nessa-identity` names.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    /// The provider's exact issuer URL.
    pub issuer: String,
    /// This gateway's client at the provider.
    pub client_id: String,
    /// The audience the gateway accepts.
    pub audience: String,
    /// Scopes to ask for.
    pub scopes: Vec<String>,
    #[serde(default)]
    /// Extra parameters the provider's authorize request needs.
    pub authorize_parameters: Vec<AuthorizeParameter>,
    /// `id_token` or `access_token`: the field of the token answer to keep.
    pub presented_token: PresentedToken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
/// Which of the provider's tokens the gateway takes.
pub enum PresentedToken {
    /// The OpenID Connect ID token.
    IdToken,
    /// The OAuth access token.
    AccessToken,
}

impl PresentedToken {
    fn as_str(self) -> &'static str {
        match self {
            Self::IdToken => "id_token",
            Self::AccessToken => "access_token",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
/// One extra authorize parameter.
pub struct AuthorizeParameter {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// An HTTP answer: status and JSON body (`Value::Null` when it was not JSON).
pub struct Answer {
    /// HTTP status.
    pub status: u16,
    /// JSON body.
    pub body: Value,
}

impl Answer {
    /// The answer to `bytes`. A body that is not JSON, or that repeats a key
    /// in any object, is `Value::Null`: an ambiguous answer means nothing.
    pub fn from_bytes(status: u16, bytes: &[u8]) -> Self {
        let body = std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| nessa_protocol::protocol::unique_value(text).ok())
            .unwrap_or_default();
        Self { status, body }
    }
}

/// Plain HTTP to the gateway and its provider. Redirects are not followed.
pub trait HostedHttp {
    /// GET `url`.
    fn get(&self, url: &str) -> Result<Answer, HostedError>;
    /// POST `form` to `url`, form-encoded.
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, HostedError>;
}

/// Where tokens are kept, by gateway origin. Never names the person.
pub trait TokenStore {
    /// Take `origin`'s tokens, waiting while any other holder (in this or
    /// another process) has them. Nobody else reads or writes them until the
    /// answer is dropped.
    fn hold<'a>(&'a self, origin: &'a str) -> Result<Box<dyn HeldTokens + 'a>, HostedError>;
}

/// One gateway's tokens, held.
pub trait HeldTokens {
    /// The tokens held, if any.
    fn tokens(&self) -> Option<&HostedTokens>;
    /// Moves on with every sign-in and sign-out, and never with a refresh.
    fn generation(&self) -> u64;
    /// Keep a refresh's answer (`None` forgets the sign-in), in the same generation.
    fn replace(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError>;
    /// Keep a sign-in's tokens, or forget them on a sign-out, in a new generation.
    fn renew(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError>;
}

/// The provider's way back to this process.
pub trait ReturnAddress {
    /// Where the provider sends the browser back.
    fn redirect_uri(&self) -> String;
    /// The address the provider sent the browser to for `expected_state`.
    fn wait(&mut self, expected_state: &str) -> Result<String, HostedError>;
}

/// The gateway's origin (`scheme://host[:port]`) for a typed address, which
/// may be a bare host name (taken as https) or a ws/wss gateway URL.
pub fn gateway_origin(typed: &str) -> Result<String, HostedError> {
    let typed = typed.trim();
    let text = if typed.contains("://") {
        typed.to_owned()
    } else {
        format!("https://{typed}")
    };
    let mut url = Url::parse(&text).map_err(|_| HostedError::InvalidAddress)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(HostedError::InvalidAddress);
    }
    let scheme = match url.scheme() {
        "wss" => "https",
        "ws" => "http",
        other => other,
    }
    .to_owned();
    url.set_scheme(&scheme)
        .map_err(|_| HostedError::InvalidAddress)?;
    allowed(url.as_str())?;
    Ok(url.origin().ascii_serialization())
}

/// Only https, or http to this machine.
fn allowed(value: &str) -> Result<Url, HostedError> {
    let url = Url::parse(value).map_err(|_| HostedError::Mismatch)?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    match url.scheme() {
        "https" => Ok(url),
        "http" if loopback => Ok(url),
        _ => Err(HostedError::InvalidAddress),
    }
}

fn json_ok(answer: Answer) -> Result<Value, HostedError> {
    match answer.status {
        200..=299 => Ok(answer.body),
        _ => Err(HostedError::Unreachable),
    }
}

/// What the gateway at `origin` names as its provider, or `NotHosted`.
pub fn discover(http: &dyn HostedHttp, origin: &str) -> Result<Discovery, HostedError> {
    let answer = http.get(&format!("{origin}/.well-known/nessa-identity"))?;
    if answer.status == 404 {
        return Err(HostedError::NotHosted);
    }
    let discovery: Discovery =
        serde_json::from_value(json_ok(answer)?).map_err(|_| HostedError::Mismatch)?;
    allowed(&discovery.issuer)?;
    Ok(discovery)
}

/// The provider's endpoints, from its own description of the exact issuer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    /// Where the person signs in.
    pub authorization_endpoint: Url,
    /// Where codes and refresh tokens become tokens.
    pub token_endpoint: Url,
}

/// Check the provider the discovery names, and find its endpoints.
pub fn provider(http: &dyn HostedHttp, discovery: &Discovery) -> Result<Provider, HostedError> {
    let issuer = discovery.issuer.trim_end_matches('/');
    let body = json_ok(http.get(&format!("{issuer}/.well-known/openid-configuration"))?)?;
    if body["issuer"].as_str() != Some(discovery.issuer.as_str()) {
        return Err(HostedError::Mismatch);
    }
    let endpoint = |name: &str| {
        body[name]
            .as_str()
            .ok_or(HostedError::Mismatch)
            .and_then(allowed)
    };
    Ok(Provider {
        authorization_endpoint: endpoint("authorization_endpoint")?,
        token_endpoint: endpoint("token_endpoint")?,
    })
}

/// What a sign-in keeps while the person is at the provider: no token.
#[derive(Clone, PartialEq, Eq, ZeroizeOnDrop)]
pub struct AuthorizationRequest {
    /// The value the answer must carry back.
    pub state: String,
    /// The PKCE verifier.
    pub verifier: String,
    /// The redirect URI the request named.
    pub redirect_uri: String,
}

impl fmt::Debug for AuthorizationRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthorizationRequest")
            .field("state", &"[REDACTED]")
            .field("verifier", &"[REDACTED]")
            .field("redirect_uri", &self.redirect_uri)
            .finish()
    }
}

/// The request's own authorize parameters, which a gateway cannot replace.
const RESERVED: [&str; 7] = [
    "response_type",
    "client_id",
    "redirect_uri",
    "scope",
    "state",
    "code_challenge",
    "code_challenge_method",
];

/// The provider's address for a PKCE S256 sign-in. `entropy` is 72 random
/// bytes: 48 for the verifier, 24 for the state.
pub fn authorization(
    discovery: &Discovery,
    provider: &Provider,
    redirect_uri: &str,
    entropy: &[u8; 72],
) -> (Url, AuthorizationRequest) {
    let verifier = URL_SAFE_NO_PAD.encode(&entropy[..48]);
    let state = URL_SAFE_NO_PAD.encode(&entropy[48..]);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = provider.authorization_endpoint.clone();
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("response_type", "code")
            .append_pair("client_id", &discovery.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("scope", &discovery.scopes.join(" "))
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        for each in &discovery.authorize_parameters {
            if !RESERVED.contains(&each.name.as_str()) {
                query.append_pair(&each.name, &each.value);
            }
        }
    }
    (
        url,
        AuthorizationRequest {
            state,
            verifier,
            redirect_uri: redirect_uri.to_owned(),
        },
    )
}

const RETURN_JSON: &str = include_str!("../../../protocol/defaults/hosted-sign-in-return.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReturnDefaults {
    redirect_refusal: RedirectRefusalRules,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RedirectRefusalRules {
    direct_errors: Vec<String>,
    compatible_errors: Vec<String>,
    nouns: Vec<String>,
    phrases: Vec<String>,
    html_block_tags: Vec<String>,
}

fn redirect_refusal_rules() -> RedirectRefusalRules {
    let value = nessa_protocol::protocol::unique_value(RETURN_JSON)
        .expect("bundled hosted-sign-in-return.json must parse");
    serde_json::from_value::<ReturnDefaults>(value)
        .expect("bundled hosted-sign-in-return.json must match ReturnDefaults")
        .redirect_refusal
}

fn matches_redirect_refusal_text_with(rules: &RedirectRefusalRules, text: &str) -> bool {
    let detail = text.to_ascii_lowercase();
    rules.nouns.iter().any(|needle| detail.contains(needle))
        && rules.phrases.iter().any(|needle| detail.contains(needle))
}

fn matches_redirect_refusal_text(text: &str) -> bool {
    matches_redirect_refusal_text_with(&redirect_refusal_rules(), text)
}

fn strip_request_urls(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for token in segment.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let is_request_url = (lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with('/'))
            && token.contains('?');
        if !is_request_url {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(token);
        }
    }
    out
}

fn html_tag_name(tag: &str) -> String {
    let inner = tag.trim_start_matches('/').trim_start();
    inner
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn is_html_or_text_redirect_refusal(raw: &str) -> bool {
    let rules = redirect_refusal_rules();
    let mut segment = String::new();
    let check_segment = |seg: &mut String| -> bool {
        let cleaned = strip_request_urls(seg);
        seg.clear();
        !cleaned.is_empty() && matches_redirect_refusal_text_with(&rules, &cleaned)
    };
    let mut rest = raw;
    while let Some(ch) = rest.chars().next() {
        if ch == '<' {
            if let Some(end) = rest.find('>') {
                let name = html_tag_name(&rest[1..end]);
                if rules.html_block_tags.iter().any(|block| block == &name)
                    && check_segment(&mut segment)
                {
                    return true;
                }
                rest = &rest[end + 1..];
                continue;
            }
        }
        if matches!(ch, '\r' | '\n') {
            if check_segment(&mut segment) {
                return true;
            }
        } else {
            segment.push(ch);
        }
        rest = &rest[ch.len_utf8()..];
    }
    check_segment(&mut segment)
}

/// Whether an OAuth error code and description indicate the provider rejected the redirect URI.
#[must_use]
pub fn is_redirect_refusal(error: Option<&str>, description: Option<&str>) -> bool {
    let rules = redirect_refusal_rules();
    let code = error.unwrap_or("").trim().to_ascii_lowercase();
    if rules.direct_errors.iter().any(|direct| direct == &code) {
        return true;
    }
    if !code.is_empty()
        && !rules
            .compatible_errors
            .iter()
            .any(|compatible| compatible == &code)
    {
        return false;
    }
    description.is_some_and(matches_redirect_refusal_text)
}

/// Whether an authorize endpoint probe response indicates the provider rejected the redirect URI.
#[must_use]
pub fn authorize_probe_refused(
    status: u16,
    location: Option<&str>,
    content_type: Option<&str>,
    raw: Option<&str>,
) -> bool {
    if (300..400).contains(&status) {
        let Some(location) = location else {
            return false;
        };
        let Ok(base) = Url::parse("https://probe.invalid/") else {
            return false;
        };
        let Ok(target) = base.join(location) else {
            return false;
        };
        let value = |name: &str| {
            target
                .query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        return is_redirect_refusal(
            value("error").as_deref(),
            value("error_description").as_deref(),
        );
    }
    if status == 400 {
        let raw = raw.unwrap_or("");
        let trimmed = raw.trim_start();
        let is_json = content_type.is_some_and(|ct| ct.to_ascii_lowercase().contains("json"))
            || trimmed.starts_with('{')
            || trimmed.starts_with('[');
        if is_json {
            let Ok(value) = nessa_protocol::protocol::unique_value(raw) else {
                return false;
            };
            return is_redirect_refusal(
                value["error"].as_str(),
                value["error_description"].as_str(),
            );
        }
        return is_html_or_text_redirect_refusal(raw);
    }
    false
}

/// The code in the provider's answer, once its state is this request's.
pub fn callback_code(
    request: &AuthorizationRequest,
    redirected_to: &str,
) -> Result<String, HostedError> {
    let url = Url::parse(redirected_to).map_err(|_| HostedError::Refused)?;
    let value = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    if value("state").as_deref() != Some(request.state.as_str()) {
        return Err(HostedError::StateMismatch);
    }
    if let Some(code) = value("code").filter(|code| !code.is_empty()) {
        return Ok(code);
    }
    if is_redirect_refusal(
        value("error").as_deref(),
        value("error_description").as_deref(),
    ) {
        return Err(HostedError::RedirectRefused);
    }
    Err(HostedError::Refused)
}

/// The `exp` and `iat` of a JWT, read without verifying it: the gateway
/// verifies; this only schedules the refresh.
pub fn token_times(token: &str) -> Result<(u64, Option<u64>), HostedError> {
    let payload = token.split('.').nth(1).ok_or(HostedError::Mismatch)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .map_err(|_| HostedError::Mismatch)?;
    let claims = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| nessa_protocol::protocol::unique_value(text).ok())
        .ok_or(HostedError::Mismatch)?;
    let expires = claims["exp"].as_u64().ok_or(HostedError::Mismatch)?;
    let issued = claims["iat"].as_u64().filter(|issued| *issued < expires);
    Ok((expires, issued))
}

fn exchange(
    http: &dyn HostedHttp,
    discovery: &Discovery,
    provider: &Provider,
    form: &[(&str, &str)],
) -> Result<HostedTokens, HostedError> {
    let is_code_grant = form
        .iter()
        .any(|(key, value)| *key == "grant_type" && *value == "authorization_code");
    let mut form = form.to_vec();
    form.push(("client_id", discovery.client_id.as_str()));
    let answer = http.post_form(provider.token_endpoint.as_str(), &form)?;
    match answer.status {
        200..=299 => {}
        429 | 500.. => {
            if answer.body["error"] == "invalid_grant" {
                return Err(HostedError::Refused);
            }
            return Err(HostedError::Unreachable);
        }
        _ if is_code_grant
            && is_redirect_refusal(
                answer.body["error"].as_str(),
                answer.body["error_description"].as_str(),
            ) =>
        {
            return Err(HostedError::RedirectRefused);
        }
        _ if answer.body["error"] == "invalid_grant" => return Err(HostedError::Refused),
        _ => return Err(HostedError::Mismatch),
    }
    let token = answer.body[discovery.presented_token.as_str()]
        .as_str()
        .ok_or(HostedError::Mismatch)?
        .to_owned();
    let (expires_at, issued_at) = token_times(&token)?;
    Ok(HostedTokens {
        token,
        refresh_token: answer.body["refresh_token"].as_str().map(str::to_owned),
        expires_at,
        issued_at,
    })
}

/// Sign in to the gateway at `origin`: show the provider's address, wait
/// for its answer, exchange the code, and keep the tokens under `origin`.
pub fn sign_in(
    http: &dyn HostedHttp,
    store: &dyn TokenStore,
    back: &mut dyn ReturnAddress,
    origin: &str,
    entropy: &[u8; 72],
    show: &mut dyn FnMut(&str),
) -> Result<HostedTokens, HostedError> {
    let began = store.hold(origin)?.generation();
    let discovery = discover(http, origin)?;
    let provider = provider(http, &discovery)?;
    let (url, request) = authorization(&discovery, &provider, &back.redirect_uri(), entropy);
    show(url.as_str());
    let code = callback_code(&request, &back.wait(&request.state)?)?;
    let tokens = exchange(
        http,
        &discovery,
        &provider,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &request.redirect_uri),
            ("code_verifier", &request.verifier),
        ],
    )?;
    let mut held = store.hold(origin)?;
    if held.generation() != began {
        return Err(HostedError::Superseded);
    }
    held.renew(Some(tokens.clone()))?;
    Ok(tokens)
}

/// Forget the sign-in kept for `origin`, so no exchange that began before it writes it back.
pub fn sign_out(store: &dyn TokenStore, origin: &str) -> Result<(), HostedError> {
    store.hold(origin)?.renew(None)
}

/// A current token (the one the gateway's discovery names) for a
/// connection to `origin`, refreshed first when it
/// is near its expiry (`now` in seconds). The tokens are held from the read
/// through the provider's answer to the write
/// (`docs/state/services/auth/auth-hosted-token-holder.md`).
pub fn current_token(
    http: &dyn HostedHttp,
    store: &dyn TokenStore,
    origin: &str,
    now: u64,
) -> Result<String, HostedError> {
    let mut held = store.hold(origin)?;
    let tokens = held.tokens().cloned().ok_or(HostedError::SignedOut)?;
    if now < tokens.refresh_due() {
        return Ok(tokens.token.clone());
    }
    let Some(refresh_token) = tokens.refresh_token.clone() else {
        return if tokens.expires_at > now {
            Ok(tokens.token.clone())
        } else {
            Err(HostedError::SignedOut)
        };
    };
    let discovery = discover(http, origin)?;
    let provider = provider(http, &discovery)?;
    match exchange(
        http,
        &discovery,
        &provider,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh_token),
        ],
    ) {
        Ok(mut next) => {
            next.refresh_token.get_or_insert(refresh_token);
            let token = next.token.clone();
            held.replace(Some(next))?;
            Ok(token)
        }
        Err(HostedError::Refused) => {
            held.replace(None)?;
            Err(HostedError::SignedOut)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::ZeroizeOnDrop;

    fn assert_zeroize_on_drop<T: ZeroizeOnDrop>() {}

    #[test]
    fn hosted_tokens_debug_redacts_secrets_and_zeroizes_on_drop() {
        assert_zeroize_on_drop::<HostedTokens>();
        let tokens = HostedTokens {
            token: "secret-access-token-value".to_owned(),
            refresh_token: Some("secret-refresh-token-value".to_owned()),
            expires_at: 1_700_000_100,
            issued_at: Some(1_700_000_000),
        };
        let rendered = format!("{tokens:?}");
        assert!(!rendered.contains("secret-access-token-value"));
        assert!(!rendered.contains("secret-refresh-token-value"));
        assert!(rendered.contains("[REDACTED]"));
        assert!(rendered.contains("1700000100"));
    }

    #[test]
    fn authorization_request_debug_redacts_secrets_and_zeroizes_on_drop() {
        assert_zeroize_on_drop::<AuthorizationRequest>();
        let request = AuthorizationRequest {
            state: "secret-oauth-state".to_owned(),
            verifier: "secret-pkce-verifier".to_owned(),
            redirect_uri: "http://127.0.0.1:4321/callback".to_owned(),
        };
        let rendered = format!("{request:?}");
        assert!(!rendered.contains("secret-oauth-state"));
        assert!(!rendered.contains("secret-pkce-verifier"));
        assert!(rendered.contains("[REDACTED]"));
        assert!(rendered.contains("http://127.0.0.1:4321/callback"));
    }
}
