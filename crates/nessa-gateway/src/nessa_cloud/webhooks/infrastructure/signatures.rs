use base64::Engine as _;
use ring::{hmac, signature};
use serde_json::Value;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::nessa_cloud::domain::IssuerPublicKey;
use crate::nessa_cloud::webhooks::application::{
    EntropyUnavailable, ExtractedWebhookTurn, GithubEventRef, SignatureProblem, SignedWebhook,
    WebhookRequest, WebhookSignatures,
};
use crate::nessa_cloud::webhooks::domain::{
    HookProvider, HookSigningSecret, MAX_EXTRACTED_EVENT_BYTES,
};

const MAX_TIMESTAMP_SKEW_SECONDS: u64 = 300;
const MAX_EVENT_ID_LEN: usize = 96;
const MAX_GITHUB_REFS: usize = 16;
const CLOUD_GITHUB_APP_SIGNATURE_CONTEXT: &[u8] = b"nessa-github-app-v1\0";

pub struct SenderSignatures {
    issuer: Option<IssuerPublicKey>,
}

impl SenderSignatures {
    pub fn new(issuer: Option<IssuerPublicKey>) -> Self {
        Self { issuer }
    }
}

impl WebhookSignatures for SenderSignatures {
    fn new_secret(&self) -> Result<HookSigningSecret, EntropyUnavailable> {
        let mut bytes = Zeroizing::new([0_u8; 32]);
        getrandom::fill(bytes.as_mut()).map_err(|_| EntropyUnavailable)?;
        HookSigningSecret::new(hex::encode(bytes.as_ref())).map_err(|_| EntropyUnavailable)
    }

    fn verify_and_extract(
        &self,
        signed: SignedWebhook<'_>,
    ) -> Result<ExtractedWebhookTurn, SignatureProblem> {
        let SignedWebhook {
            provider,
            request,
            received_at_seconds: received,
            ..
        } = signed;
        if provider.is_signed_by_nessa_cloud() {
            verify_cloud_github_app(self.issuer, signed)?;
        } else {
            let secret = signed.secret.ok_or(SignatureProblem::NoSecret)?;
            verify_sender(provider, secret, request, received)?;
        }
        Ok(extract_bounded_turn(provider, signed.webhook, request))
    }
}

fn verify_sender(
    provider: HookProvider,
    secret: &HookSigningSecret,
    request: &WebhookRequest,
    received: u64,
) -> Result<(), SignatureProblem> {
    match provider {
        HookProvider::Github => verify_github(secret, request),
        HookProvider::GithubApp => Err(SignatureProblem::Invalid),
        HookProvider::Linear => verify_raw_hex_header(secret, request, "linear-signature"),
        HookProvider::Stripe => {
            verify_timestamped_v1(secret, request, "stripe-signature", received, false)
        }
        HookProvider::Sentry => verify_raw_hex_header(secret, request, "sentry-hook-signature"),
        HookProvider::Custom => verify_custom(secret, request, received),
    }
}

pub fn cloud_github_hook_id(url: &str) -> Option<String> {
    let secret = url.rsplit('/').next().filter(|secret| secret.len() == 43)?;
    let hash = ring::digest::digest(&ring::digest::SHA256, secret.as_bytes());
    Some(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash))
}

fn single_header_str<'a>(
    headers: &'a [(String, Vec<u8>)],
    expected_lower: &str,
) -> Result<&'a str, SignatureProblem> {
    let mut found: Option<&'a [u8]> = None;
    for (name, value) in headers {
        if name.eq_ignore_ascii_case(expected_lower) {
            if found.is_some() {
                return Err(SignatureProblem::Duplicate);
            }
            found = Some(value.as_slice());
        }
    }
    let bytes = found.ok_or(SignatureProblem::Missing)?;
    std::str::from_utf8(bytes)
        .map(str::trim)
        .map_err(|_| SignatureProblem::Invalid)
}

const MAX_V1_SIGNATURES: usize = 16;

fn verify_github(
    secret: &HookSigningSecret,
    request: &WebhookRequest,
) -> Result<(), SignatureProblem> {
    let header = single_header_str(&request.headers, "x-hub-signature-256")?;
    let hex_sig = header
        .strip_prefix("sha256=")
        .ok_or(SignatureProblem::Invalid)?;
    verify_hmac_sha256_hex(secret.as_str().as_bytes(), &request.body, hex_sig)
}

fn verify_cloud_github_app(
    issuer_public_key: Option<IssuerPublicKey>,
    signed: SignedWebhook<'_>,
) -> Result<(), SignatureProblem> {
    let request = signed.request;
    let received_at_seconds = signed.received_at_seconds;
    let hook_id = cloud_github_hook_id(signed.url).ok_or(SignatureProblem::Invalid)?;
    let header = single_header_str(&request.headers, "x-nessa-cloud-signature")?;
    let issuer_key = issuer_public_key.ok_or(SignatureProblem::Invalid)?;

    let mut timestamp: Option<u64> = None;
    let mut v1_candidates: Vec<&str> = Vec::new();
    for part in header.split(',') {
        let trimmed = part.trim();
        if let Some(ts_str) = trimmed.strip_prefix("t=") {
            if timestamp.is_some() {
                return Err(SignatureProblem::Duplicate);
            }
            if ts_str.is_empty()
                || !ts_str.bytes().all(|b| b.is_ascii_digit())
                || (ts_str.len() > 1 && ts_str.starts_with('0'))
            {
                return Err(SignatureProblem::Invalid);
            }
            let parsed = ts_str
                .parse::<u64>()
                .map_err(|_| SignatureProblem::Invalid)?;
            timestamp = Some(parsed);
        } else if let Some(sig) = trimmed.strip_prefix("v1=") {
            if sig.is_empty() || v1_candidates.len() >= MAX_V1_SIGNATURES {
                return Err(SignatureProblem::Invalid);
            }
            v1_candidates.push(sig);
        } else {
            return Err(SignatureProblem::Invalid);
        }
    }

    let ts = timestamp.ok_or(SignatureProblem::Invalid)?;
    if v1_candidates.is_empty() {
        return Err(SignatureProblem::Invalid);
    }
    if ts.abs_diff(received_at_seconds) > MAX_TIMESTAMP_SKEW_SECONDS {
        return Err(SignatureProblem::StaleTimestamp);
    }

    let ts_text = ts.to_string();
    let hook_bytes = hook_id.as_bytes();
    let mut signed_payload = Vec::with_capacity(
        CLOUD_GITHUB_APP_SIGNATURE_CONTEXT.len()
            + hook_bytes.len()
            + 1
            + ts_text.len()
            + 1
            + request.body.len(),
    );
    signed_payload.extend_from_slice(CLOUD_GITHUB_APP_SIGNATURE_CONTEXT);
    signed_payload.extend_from_slice(hook_bytes);
    signed_payload.push(0);
    signed_payload.extend_from_slice(ts_text.as_bytes());
    signed_payload.push(0);
    signed_payload.extend_from_slice(&request.body);

    let verifier = signature::UnparsedPublicKey::new(&signature::ED25519, issuer_key.as_bytes());
    for candidate in v1_candidates {
        if let Ok(sig_bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(candidate) {
            if sig_bytes.len() == 64 && verifier.verify(&signed_payload, &sig_bytes).is_ok() {
                return Ok(());
            }
        }
    }
    Err(SignatureProblem::Invalid)
}

fn verify_raw_hex_header(
    secret: &HookSigningSecret,
    request: &WebhookRequest,
    header_name: &str,
) -> Result<(), SignatureProblem> {
    let header = single_header_str(&request.headers, header_name)?;
    let hex_sig = header.strip_prefix("sha256=").unwrap_or(header);
    verify_hmac_sha256_hex(secret.as_str().as_bytes(), &request.body, hex_sig)
}

fn verify_timestamped_v1(
    secret: &HookSigningSecret,
    request: &WebhookRequest,
    header_name: &str,
    received_at_seconds: u64,
    allow_sha256_fallback: bool,
) -> Result<(), SignatureProblem> {
    let header = single_header_str(&request.headers, header_name)?;
    if allow_sha256_fallback {
        if let Some(hex_sig) = header.strip_prefix("sha256=") {
            return verify_hmac_sha256_hex(secret.as_str().as_bytes(), &request.body, hex_sig);
        }
    }

    let mut timestamp: Option<u64> = None;
    let mut v1_candidates: Vec<&str> = Vec::new();
    for part in header.split(',') {
        let trimmed = part.trim();
        if let Some(ts_str) = trimmed.strip_prefix("t=") {
            if timestamp.is_some() {
                return Err(SignatureProblem::Duplicate);
            }
            if ts_str.is_empty()
                || !ts_str.bytes().all(|b| b.is_ascii_digit())
                || (ts_str.len() > 1 && ts_str.starts_with('0'))
            {
                return Err(SignatureProblem::Invalid);
            }
            let parsed = ts_str
                .parse::<u64>()
                .map_err(|_| SignatureProblem::Invalid)?;
            timestamp = Some(parsed);
        } else if let Some(sig) = trimmed.strip_prefix("v1=") {
            if sig.is_empty() || v1_candidates.len() >= MAX_V1_SIGNATURES {
                return Err(SignatureProblem::Invalid);
            }
            v1_candidates.push(sig);
        } else {
            return Err(SignatureProblem::Invalid);
        }
    }

    let ts = timestamp.ok_or(SignatureProblem::Invalid)?;
    if v1_candidates.is_empty() {
        return Err(SignatureProblem::Invalid);
    }
    if ts.abs_diff(received_at_seconds) > MAX_TIMESTAMP_SKEW_SECONDS {
        return Err(SignatureProblem::StaleTimestamp);
    }

    let prefix = format!("{ts}.");
    let mut signed_payload = Vec::with_capacity(prefix.len() + request.body.len());
    signed_payload.extend_from_slice(prefix.as_bytes());
    signed_payload.extend_from_slice(&request.body);

    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_str().as_bytes());
    let computed = hmac::sign(&key, &signed_payload);
    let mut matched = false;
    for candidate in v1_candidates {
        if let Ok(provided) = hex::decode(candidate) {
            if provided.len() == 32 && bool::from(computed.as_ref().ct_eq(&provided)) {
                matched = true;
            }
        }
    }
    if matched {
        Ok(())
    } else {
        Err(SignatureProblem::Invalid)
    }
}

fn verify_custom(
    secret: &HookSigningSecret,
    request: &WebhookRequest,
    received_at_seconds: u64,
) -> Result<(), SignatureProblem> {
    let has_sig = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("x-nessa-signature"));
    let has_bearer = request
        .headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("x-nessa-webhook-secret"));
    if has_sig && has_bearer {
        return Err(SignatureProblem::Duplicate);
    }
    if has_sig {
        return verify_timestamped_v1(
            secret,
            request,
            "x-nessa-signature",
            received_at_seconds,
            true,
        );
    }
    if has_bearer {
        let provided = single_header_str(&request.headers, "x-nessa-webhook-secret")?;
        let expected = secret.as_str();
        if provided.len() == expected.len()
            && bool::from(provided.as_bytes().ct_eq(expected.as_bytes()))
        {
            return Ok(());
        }
        return Err(SignatureProblem::Invalid);
    }
    Err(SignatureProblem::Missing)
}

fn verify_hmac_sha256_hex(
    secret_bytes: &[u8],
    payload: &[u8],
    hex_signature: &str,
) -> Result<(), SignatureProblem> {
    let Ok(provided) = hex::decode(hex_signature) else {
        return Err(SignatureProblem::Invalid);
    };
    if provided.len() != 32 {
        return Err(SignatureProblem::Invalid);
    }
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret_bytes);
    let computed = hmac::sign(&key, payload);
    if bool::from(computed.as_ref().ct_eq(&provided)) {
        Ok(())
    } else {
        Err(SignatureProblem::Invalid)
    }
}

fn first_clean_header(headers: &[(String, Vec<u8>)], name_lower: &str) -> Option<String> {
    for (name, value) in headers {
        if name.eq_ignore_ascii_case(name_lower) {
            if let Ok(text) = std::str::from_utf8(value) {
                let cleaned = sanitize_token(text);
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
        }
    }
    None
}

fn sanitize_token(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .take(MAX_EVENT_ID_LEN)
        .collect()
}

fn extract_bounded_turn(
    provider: HookProvider,
    webhook: &str,
    request: &WebhookRequest,
) -> ExtractedWebhookTurn {
    let parsed_json: Option<Value> = serde_json::from_slice(&request.body).ok();
    let fallback_event_id = sanitize_token(webhook);

    let (raw_event_id, header_line, details) = match provider {
        HookProvider::Github | HookProvider::GithubApp => {
            extract_github(request, parsed_json.as_ref(), &fallback_event_id)
        }
        HookProvider::Linear => extract_linear(request, parsed_json.as_ref(), &fallback_event_id),
        HookProvider::Stripe => extract_stripe(parsed_json.as_ref(), &fallback_event_id),
        HookProvider::Sentry => extract_sentry(request, parsed_json.as_ref(), &fallback_event_id),
        HookProvider::Custom => {
            extract_custom(parsed_json.as_ref(), &request.body, &fallback_event_id)
        }
    };

    let event_id = {
        let cleaned = sanitize_token(&raw_event_id);
        if cleaned.is_empty() {
            fallback_event_id
        } else {
            cleaned
        }
    };

    let mut message = format!(
        "[Incoming webhook · {} · {}]\n{}\n",
        provider_display_name(provider),
        webhook,
        header_line
    );
    if !details.is_empty() {
        message.push('\n');
        message.push_str(&details);
    }

    let github_refs = match provider {
        HookProvider::Github | HookProvider::GithubApp => extract_github_refs(parsed_json.as_ref()),
        _ => Vec::new(),
    };

    let truncated = truncate_utf8(&message, MAX_EXTRACTED_EVENT_BYTES);
    ExtractedWebhookTurn {
        event_id,
        formatted_text: truncated,
        github_refs,
    }
}

fn extract_github_refs(json: Option<&Value>) -> Vec<GithubEventRef> {
    let Some(doc) = json else {
        return Vec::new();
    };
    let Some(repo_raw) = json_str(doc, "/repository/full_name") else {
        return Vec::new();
    };
    let repo = clean_single_line(repo_raw, 120).to_ascii_lowercase();
    if repo.is_empty() || !repo.contains('/') {
        return Vec::new();
    }
    let mut numbers = Vec::new();
    for pointer in ["/pull_request/number", "/issue/number"] {
        if numbers.len() >= MAX_GITHUB_REFS {
            break;
        }
        if let Some(num) = doc.pointer(pointer).and_then(Value::as_u64) {
            if num > 0 && !numbers.contains(&num) {
                numbers.push(num);
            }
        }
    }
    'arrays: for array_pointer in [
        "/workflow_run/pull_requests",
        "/check_run/pull_requests",
        "/check_suite/pull_requests",
    ] {
        if let Some(items) = doc.pointer(array_pointer).and_then(Value::as_array) {
            for item in items {
                if numbers.len() >= MAX_GITHUB_REFS {
                    break 'arrays;
                }
                if let Some(num) = item.get("number").and_then(Value::as_u64) {
                    if num > 0 && !numbers.contains(&num) {
                        numbers.push(num);
                    }
                }
            }
        }
    }
    numbers
        .into_iter()
        .map(|number| GithubEventRef {
            repository: repo.clone(),
            number,
        })
        .collect()
}

fn provider_display_name(provider: HookProvider) -> &'static str {
    match provider {
        HookProvider::Github => "GitHub",
        HookProvider::GithubApp => "GitHub App",
        HookProvider::Linear => "Linear",
        HookProvider::Stripe => "Stripe",
        HookProvider::Sentry => "Sentry",
        HookProvider::Custom => "Custom HTTP",
    }
}

fn json_str<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

fn extract_github(
    request: &WebhookRequest,
    json: Option<&Value>,
    fallback_id: &str,
) -> (String, String, String) {
    let delivery = first_clean_header(&request.headers, "x-github-delivery")
        .unwrap_or_else(|| fallback_id.to_owned());
    let event = first_clean_header(&request.headers, "x-github-event")
        .unwrap_or_else(|| "webhook".to_owned());
    let Some(doc) = json else {
        return (
            delivery,
            format!("Event: {event}"),
            raw_body_excerpt(&request.body, 8_192),
        );
    };
    let action = clean_single_line(json_str(doc, "/action").unwrap_or(""), 120);
    let repo = clean_single_line(
        json_str(doc, "/repository/full_name").unwrap_or("repository"),
        120,
    );
    let sender = clean_single_line(json_str(doc, "/sender/login").unwrap_or("unknown"), 120);
    let headline = if action.is_empty() {
        format!("Event: {event} on {repo} (by {sender})")
    } else {
        format!("Event: {event}.{action} on {repo} (by {sender})")
    };

    let mut lines = Vec::new();
    if let Some(title) = json_str(doc, "/pull_request/title")
        .or_else(|| json_str(doc, "/issue/title"))
        .or_else(|| json_str(doc, "/check_run/name"))
        .or_else(|| json_str(doc, "/workflow_run/name"))
    {
        lines.push(format!("Title: {}", clean_single_line(title, 300)));
    }
    if let Some(conclusion) = json_str(doc, "/workflow_run/conclusion")
        .or_else(|| json_str(doc, "/check_run/conclusion"))
        .or_else(|| json_str(doc, "/check_suite/conclusion"))
    {
        lines.push(format!("Conclusion: {}", clean_single_line(conclusion, 64)));
    }
    if let Some(branch) = json_str(doc, "/workflow_run/head_branch")
        .or_else(|| json_str(doc, "/check_suite/head_branch"))
        .or_else(|| json_str(doc, "/pull_request/head/ref"))
    {
        lines.push(format!("Branch: {}", clean_single_line(branch, 200)));
    }
    if let Some(url) = json_str(doc, "/pull_request/html_url")
        .or_else(|| json_str(doc, "/issue/html_url"))
        .or_else(|| json_str(doc, "/comment/html_url"))
        .or_else(|| json_str(doc, "/workflow_run/html_url"))
        .or_else(|| json_str(doc, "/check_run/html_url"))
        .or_else(|| json_str(doc, "/check_run/details_url"))
        .or_else(|| json_str(doc, "/compare"))
    {
        lines.push(format!("URL: {}", clean_single_line(url, 500)));
    }
    if let Some(body) = json_str(doc, "/comment/body")
        .or_else(|| json_str(doc, "/pull_request/body"))
        .or_else(|| json_str(doc, "/issue/body"))
        .or_else(|| json_str(doc, "/check_run/output/summary"))
        .or_else(|| json_str(doc, "/check_run/output/title"))
        .or_else(|| json_str(doc, "/head_commit/message"))
    {
        let trimmed = body.trim();
        if !trimmed.is_empty() {
            lines.push(format!("Body:\n{}", truncate_utf8(trimmed, 8_192)));
        }
    }
    if lines.is_empty() {
        lines.push(compact_json_excerpt(doc, 8_192));
    }
    (delivery, headline, lines.join("\n"))
}

fn extract_linear(
    request: &WebhookRequest,
    json: Option<&Value>,
    fallback_id: &str,
) -> (String, String, String) {
    let delivery = first_clean_header(&request.headers, "linear-delivery")
        .unwrap_or_else(|| fallback_id.to_owned());
    let Some(doc) = json else {
        return (
            delivery,
            "Event: linear".to_owned(),
            raw_body_excerpt(&request.body, 8_192),
        );
    };
    let action = clean_single_line(json_str(doc, "/action").unwrap_or("event"), 120);
    let kind = clean_single_line(json_str(doc, "/type").unwrap_or("Entity"), 120);
    let headline = format!("Event: {kind} {action}");
    let mut lines = Vec::new();
    if let Some(identifier) = json_str(doc, "/data/identifier") {
        lines.push(format!("Identifier: {}", clean_single_line(identifier, 64)));
    }
    if let Some(title) = json_str(doc, "/data/title").or_else(|| json_str(doc, "/data/body")) {
        lines.push(format!("Summary: {}", clean_single_line(title, 400)));
    }
    if let Some(url) = json_str(doc, "/url") {
        lines.push(format!("URL: {}", clean_single_line(url, 500)));
    }
    if lines.is_empty() {
        lines.push(compact_json_excerpt(doc, 8_192));
    }
    (delivery, headline, lines.join("\n"))
}

fn extract_stripe(json: Option<&Value>, fallback_id: &str) -> (String, String, String) {
    let Some(doc) = json else {
        return (
            fallback_id.to_owned(),
            "Event: stripe".to_owned(),
            String::new(),
        );
    };
    let id = clean_single_line(json_str(doc, "/id").unwrap_or(fallback_id), 120);
    let event_type = clean_single_line(json_str(doc, "/type").unwrap_or("event"), 120);
    let headline = format!("Event: {event_type} ({id})");
    let details = doc
        .pointer("/data/object")
        .map(|obj| compact_json_excerpt(obj, 8_192))
        .unwrap_or_else(|| compact_json_excerpt(doc, 8_192));
    (id, headline, details)
}

fn extract_sentry(
    request: &WebhookRequest,
    json: Option<&Value>,
    fallback_id: &str,
) -> (String, String, String) {
    let resource = first_clean_header(&request.headers, "sentry-hook-resource")
        .unwrap_or_else(|| "event".to_owned());
    let delivery = first_clean_header(&request.headers, "request-id")
        .unwrap_or_else(|| fallback_id.to_owned());
    let Some(doc) = json else {
        return (
            delivery,
            format!("Resource: {resource}"),
            raw_body_excerpt(&request.body, 8_192),
        );
    };
    let action = clean_single_line(json_str(doc, "/action").unwrap_or("triggered"), 120);
    let headline = format!("Event: {resource}.{action}");
    let mut lines = Vec::new();
    if let Some(title) =
        json_str(doc, "/data/issue/title").or_else(|| json_str(doc, "/data/error/title"))
    {
        lines.push(format!("Issue: {}", clean_single_line(title, 300)));
    }
    if let Some(url) =
        json_str(doc, "/data/issue/web_url").or_else(|| json_str(doc, "/data/error/web_url"))
    {
        lines.push(format!("URL: {}", clean_single_line(url, 500)));
    }
    if lines.is_empty() {
        lines.push(compact_json_excerpt(doc, 8_192));
    }
    (delivery, headline, lines.join("\n"))
}

fn extract_custom(
    json: Option<&Value>,
    raw_body: &[u8],
    fallback_id: &str,
) -> (String, String, String) {
    if let Some(doc) = json {
        let id = json_str(doc, "/id")
            .or_else(|| json_str(doc, "/eventId"))
            .unwrap_or(fallback_id)
            .to_owned();
        let title = json_str(doc, "/title")
            .or_else(|| json_str(doc, "/event"))
            .unwrap_or("custom.webhook");
        let headline = format!("Event: {}", clean_single_line(title, 200));
        let mut lines = Vec::new();
        if let Some(summary) = json_str(doc, "/summary").or_else(|| json_str(doc, "/body")) {
            lines.push(truncate_utf8(summary.trim(), 10_240));
        }
        if let Some(url) = json_str(doc, "/url") {
            lines.push(format!("URL: {}", clean_single_line(url, 500)));
        }
        if lines.is_empty() {
            lines.push(compact_json_excerpt(doc, 10_240));
        }
        return (id, headline, lines.join("\n"));
    }
    (
        fallback_id.to_owned(),
        "Event: custom.webhook".to_owned(),
        raw_body_excerpt(raw_body, 10_240),
    )
}

fn clean_single_line(text: &str, max_bytes: usize) -> String {
    let single: String = text
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    truncate_utf8(single.trim(), max_bytes)
}

fn compact_json_excerpt(value: &Value, max_bytes: usize) -> String {
    let serialized = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    truncate_utf8(&serialized, max_bytes)
}

fn raw_body_excerpt(bytes: &[u8], max_bytes: usize) -> String {
    let lossy = String::from_utf8_lossy(bytes);
    truncate_utf8(lossy.trim(), max_bytes)
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let suffix = "\n…[truncated]";
    let budget = max_bytes.saturating_sub(suffix.len());
    let mut end = budget.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + suffix.len());
    out.push_str(&text[..end]);
    out.push_str(suffix);
    out
}
