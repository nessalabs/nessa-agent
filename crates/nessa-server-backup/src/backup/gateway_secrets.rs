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
    "tokenid",
    "credentialid",
    "credentialkind",
    "purposecredential",
    "receivercredential",
    "agentcredential",
    "secretname",
    "secretid",
];

const EXACT_SECRET_KEYS: &[&str] = &[
    "secret",
    "secrets",
    "password",
    "passwd",
    "passphrase",
    "privatekey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "mackey",
    "apikey",
    "secretkey",
    "accesskey",
    "secretaccesskey",
    "verifier",
    "credential",
    "credentials",
    "cookie",
    "cookies",
    "authorization",
    "bearer",
    "token",
];

const SECRET_KEY_SUFFIXES: &[&str] = &[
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
    if holds_private_key_header(bytes) {
        return true;
    }
    if let Some(secret) = classify_json_or_jsonl(bytes) {
        return secret;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return has_raw_secret_marker(text);
    }
    has_raw_secret_bytes(bytes)
}

fn normalize_key(key: &str) -> String {
    key.bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

fn is_safe_key_name(normalized: &str) -> bool {
    SAFE_EXPORT_JSON_KEYS.contains(&normalized)
        || normalized.ends_with("tokens")
        || normalized.ends_with("tokencount")
}

fn is_secret_key_name(key: &str) -> bool {
    let normalized = normalize_key(key);
    if normalized.is_empty() || is_safe_key_name(&normalized) {
        return false;
    }
    EXACT_SECRET_KEYS.contains(&normalized.as_str())
        || SECRET_KEY_SUFFIXES
            .iter()
            .any(|suffix| normalized.ends_with(suffix))
}

fn value_looks_secret(text: &str) -> bool {
    if holds_private_key_header(text.as_bytes()) {
        return true;
    }
    let trimmed = text.trim();
    if trimmed.len() > 7 && trimmed.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
        return true;
    }
    SECRET_VALUE_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
}

fn classify_json_or_jsonl(bytes: &[u8]) -> Option<bool> {
    if let Ok(value) = serde_json::from_slice::<Value>(bytes) {
        return Some(secret_key(&value));
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut saw_line = false;
    let mut has_secret = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
            return None;
        }
        let value = serde_json::from_str::<Value>(trimmed).ok()?;
        saw_line = true;
        if secret_key(&value) {
            has_secret = true;
        }
    }
    saw_line.then_some(has_secret)
}

fn is_id_only_object(value: &Value) -> bool {
    let Value::Object(map) = value else {
        return false;
    };
    !map.is_empty()
        && map.iter().all(|(key, child)| {
            let normalized = normalize_key(key);
            let id_like = normalized == "id"
                || normalized.ends_with("id")
                || normalized.ends_with("kind")
                || normalized.ends_with("type")
                || normalized.ends_with("name");
            if !id_like || is_secret_key_name(key) {
                return false;
            }
            match child {
                Value::Null | Value::Bool(_) | Value::Number(_) => true,
                Value::String(text) => !value_looks_secret(text),
                Value::Array(_) | Value::Object(_) => false,
            }
        })
}

fn next_quoted_string(text: &str) -> Option<(&str, &str)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() {
                if bytes[j] == b'\\' {
                    j = (j + 2).min(bytes.len());
                    continue;
                }
                if bytes[j] == b'"' {
                    return Some((&text[start..j], &text[j + 1..]));
                }
                j += 1;
            }
            return None;
        }
        i += 1;
    }
    None
}

fn raw_value_is_null(after_sep: &str) -> bool {
    let trimmed = after_sep.trim_start();
    trimmed
        .strip_prefix("null")
        .is_some_and(|rest| rest.is_empty() || !rest.as_bytes()[0].is_ascii_alphanumeric())
}

fn has_raw_secret_marker(text: &str) -> bool {
    let mut rest = text;
    while let Some((candidate, after_quote)) = next_quoted_string(rest) {
        let trailing = after_quote.trim_start();
        if let Some(after_colon) = trailing.strip_prefix(':') {
            if is_secret_key_name(candidate) && !raw_value_is_null(after_colon) {
                return true;
            }
        }
        if value_looks_secret(candidate) {
            return true;
        }
        rest = after_quote;
    }
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if value_looks_secret(trimmed) {
            return true;
        }
        if let Some((name, value)) = trimmed.split_once(':').or_else(|| trimmed.split_once('=')) {
            let key = name.trim().trim_matches('"').trim_matches('\'');
            let val = value.trim().trim_matches('"').trim_matches('\'');
            if !key.contains(char::is_whitespace)
                && is_secret_key_name(key)
                && !val.is_empty()
                && !val.eq_ignore_ascii_case("null")
            {
                return true;
            }
            if value_looks_secret(val) {
                return true;
            }
        }
        if trimmed.split_whitespace().any(|token| {
            let cleaned = token.trim_matches(|c| matches!(c, '"' | '\'' | ',' | ';'));
            value_looks_secret(cleaned)
        }) {
            return true;
        }
    }
    false
}

const BINARY_SECRET_KEYS: &[&str] = &[
    "privatekey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "mackey",
    "verifier",
    "refreshtoken",
    "accesstoken",
    "clientsecret",
    "apikey",
    "password",
    "passwd",
    "passphrase",
    "sessionsecret",
    "secretkey",
    "accesskey",
    "secretaccesskey",
];

fn is_binary_secret_key_name(key: &str) -> bool {
    let normalized = normalize_key(key);
    BINARY_SECRET_KEYS.contains(&normalized.as_str())
}

fn has_raw_secret_bytes(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            let mut ascii_ok = true;
            while j < bytes.len() && j - start <= 128 {
                let b = bytes[j];
                if b == b'\\' {
                    j = (j + 2).min(bytes.len());
                    ascii_ok = false;
                    continue;
                }
                if b == b'"' {
                    if ascii_ok && j > start {
                        if let Ok(candidate) = std::str::from_utf8(&bytes[start..j]) {
                            let mut k = j + 1;
                            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                                k += 1;
                            }
                            if k < bytes.len() && bytes[k] == b':' {
                                let after_colon = &bytes[k + 1..];
                                let mut m = 0;
                                while m < after_colon.len() && after_colon[m].is_ascii_whitespace()
                                {
                                    m += 1;
                                }
                                let is_null =
                                    after_colon[m..].strip_prefix(b"null").is_some_and(|rest| {
                                        rest.is_empty() || !rest[0].is_ascii_alphanumeric()
                                    });
                                if is_binary_secret_key_name(candidate) && !is_null {
                                    return true;
                                }
                            }
                            if value_looks_secret(candidate) {
                                return true;
                            }
                        }
                    }
                    i = j + 1;
                    break;
                }
                if !b.is_ascii_graphic() && b != b' ' {
                    ascii_ok = false;
                    break;
                }
                j += 1;
            }
            if j >= bytes.len() || j - start > 128 || !ascii_ok {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    has_raw_secret_token_prefix(bytes)
}

const MIN_RAW_TOKEN_TAIL: usize = 16;

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

fn has_raw_secret_token_prefix(bytes: &[u8]) -> bool {
    for prefix in SECRET_VALUE_PREFIXES {
        let needle = prefix.as_bytes();
        let mut offset = 0;
        while offset < bytes.len() {
            let Some(rel) = find_bytes(&bytes[offset..], needle) else {
                break;
            };
            let start = offset + rel;
            let left_ok = start == 0 || !is_token_char(bytes[start - 1]);
            let tail = &bytes[start + needle.len()..];
            let tail_len = tail.iter().take_while(|&&b| is_token_char(b)).count();
            if left_ok && tail_len >= MIN_RAW_TOKEN_TAIL {
                return true;
            }
            offset = start + 1;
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
        Value::Object(map) => map.iter().any(|(key, child)| {
            if child.is_null() {
                return false;
            }
            if is_secret_key_name(key) {
                if is_id_only_object(child) {
                    return false;
                }
                return true;
            }
            secret_key(child)
        }),
        Value::Array(items) => items.iter().any(secret_key),
        Value::String(text) => value_looks_secret(text),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_token_prefix_scan_requires_boundary_and_token_length() {
        assert!(!has_raw_secret_bytes(
            b"SQLite format 3\0task-123 completed"
        ));
        assert!(!has_raw_secret_bytes(
            b"SQLite format 3\0task-12345678901234567890 completed"
        ));
        assert!(!has_raw_secret_bytes(b"SQLite format 3\0sk-123 short"));
        assert!(has_raw_secret_bytes(
            b"SQLite format 3\0sk-ant-api03-secretvalue1234567890\0"
        ));
        assert!(has_raw_secret_bytes(
            b"SQLite format 3\0\"ghp_1234567890abcdef1234567890abcdef\"\0"
        ));
    }
}
