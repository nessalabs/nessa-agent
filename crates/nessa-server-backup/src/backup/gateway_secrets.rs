use serde_json::Value;

const SAFE_EXPORT_JSON_KEYS: &[&str] = &[
    "publickey",
    "keyid",
    "idempotencykey",
    "partitionkey",
    "sortkey",
    "cachekey",
    "tokencount",
    "inputtokens",
    "outputtokens",
    "totaltokens",
    "maxtokens",
    "cachedtokens",
    "reasoningtokens",
    "tokenusage",
    "tokenlimit",
    "tokentype",
    "tokenbudget",
];

const SECRET_KEY_SUBSTRINGS: &[&str] = &[
    "secret",
    "password",
    "passwd",
    "passphrase",
    "privatekey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "mackey",
    "apikey",
    "verifier",
    "credential",
    "cookie",
    "authorization",
    "bearer",
    "token",
];

const SECRET_VALUE_PREFIXES: &[&str] = &[
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "sk-",
    "xoxb-",
    "xoxp-",
    "AKIA",
];

const PEM_BEGIN: &[u8] = b"-----BEGIN";
const PRIVATE_KEY_LABEL: &[u8] = b"PRIVATE KEY";
const PEM_HEADER_LIMIT: usize = 256;

pub fn content_is_secret(bytes: &[u8]) -> bool {
    bytes_hold_secret(bytes) || json_has_secret(bytes)
}

fn normalize_key(key: &str) -> String {
    key.bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

fn is_secret_key_name(key: &str) -> bool {
    let normalized = normalize_key(key);
    if normalized.is_empty() || SAFE_EXPORT_JSON_KEYS.contains(&normalized.as_str()) {
        return false;
    }
    SECRET_KEY_SUBSTRINGS
        .iter()
        .any(|needle| normalized.contains(needle))
}

fn value_looks_secret(text: &str) -> bool {
    if holds_private_key_header(text.as_bytes()) {
        return true;
    }
    let trimmed = text.trim_start();
    if trimmed.len() > 7 && trimmed.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
        return true;
    }
    SECRET_VALUE_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
}

fn json_has_secret(bytes: &[u8]) -> bool {
    if let Ok(value) = serde_json::from_slice::<Value>(bytes) {
        return secret_key(&value);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                    if secret_key(&value) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn bytes_hold_secret(bytes: &[u8]) -> bool {
    if holds_private_key_header(bytes) {
        return true;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        if has_raw_secret_marker(text) {
            return true;
        }
    }
    false
}

fn has_raw_secret_marker(text: &str) -> bool {
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else {
            break;
        };
        let candidate = &after[..end];
        let trailing = after[end + 1..].trim_start();
        if trailing.starts_with(':') && is_secret_key_name(candidate) {
            return true;
        }
        rest = &after[end + 1..];
    }
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((name, _)) = trimmed.split_once(':').or_else(|| trimmed.split_once('=')) {
            let key = name.trim().trim_matches('"');
            if !key.contains(char::is_whitespace) && is_secret_key_name(key) {
                return true;
            }
        }
    }
    false
}

fn holds_private_key_header(bytes: &[u8]) -> bool {
    let mut rest = bytes;
    while let Some(at) = find_bytes(rest, PEM_BEGIN) {
        let after = at + PEM_BEGIN.len();
        let line = &rest[after..];
        let end = line
            .iter()
            .position(|byte| *byte == b'\n' || *byte == b'\r')
            .unwrap_or(line.len())
            .min(PEM_HEADER_LIMIT);
        if find_bytes(&line[..end], PRIVATE_KEY_LABEL).is_some() {
            return true;
        }
        rest = &rest[after..];
    }
    false
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn secret_key(value: &Value) -> bool {
    match value {
        Value::Object(map) => map
            .iter()
            .any(|(key, child)| is_secret_key_name(key) || secret_key(child)),
        Value::Array(items) => items.iter().any(secret_key),
        Value::String(text) => value_looks_secret(text),
        _ => false,
    }
}
