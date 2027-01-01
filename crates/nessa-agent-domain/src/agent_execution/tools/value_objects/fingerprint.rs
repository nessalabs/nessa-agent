//! Secret-free 64-bit SHA-256 target fingerprints for tool call updates.
//!
//! Raw unapproved argument values never enter the fingerprint:
//! - MCP calls hash `(server, tool, sorted_top_level_key_names)`.
//! - File-targeting calls hash a normalized path string.
//! - Command calls unwrap shell wrappers, skip leading `NAME=VALUE` assignments,
//!   and hash `(program_basename, optional_safe_subcommand_or_flag)` without
//!   value arguments or `=` tokens.
//! - Fetch calls hash the URL host without credentials, path, or query string.
//! - Other structured calls hash sorted top-level key names only.
#![deny(missing_docs)]

use super::{ToolCallUpdate, ToolContentView, ToolKind};
use sha2::{Digest, Sha256};

/// Compute a 16-character lowercase hexadecimal target fingerprint for an MCP call
/// from `(server, tool, top_level_key_names)`.
pub fn fingerprint_mcp_target(server: &str, tool: &str, mut keys: Vec<String>) -> String {
    keys.sort_unstable();
    keys.dedup();
    let mut hasher = Sha256::new();
    hasher.update(b"mcp\0");
    hasher.update(server.as_bytes());
    hasher.update(b"\0");
    hasher.update(tool.as_bytes());
    for key in keys {
        hasher.update(b"\0");
        hasher.update(key.as_bytes());
    }
    short_hex(hasher)
}

/// Compute a 16-character lowercase hexadecimal target fingerprint from a path string.
pub fn fingerprint_path_target(raw_path: &str) -> Option<String> {
    let normalized = normalize_path(raw_path);
    if normalized.is_empty() {
        return None;
    }
    let mut hasher = Sha256::new();
    hasher.update(b"path\0");
    hasher.update(normalized.as_bytes());
    Some(short_hex(hasher))
}

/// Compute a 16-character lowercase hexadecimal target fingerprint from a command
/// string, hashing only `(program_basename, optional_safe_subcommand_or_flag)`.
pub fn fingerprint_command_target(command: &str) -> Option<String> {
    let (program, subcommand) = safe_command_target(command)?;
    let mut hasher = Sha256::new();
    hasher.update(b"cmd\0");
    hasher.update(program.as_bytes());
    if let Some(subcommand) = subcommand {
        hasher.update(b"\0");
        hasher.update(subcommand.as_bytes());
    }
    Some(short_hex(hasher))
}

/// Compute a 16-character lowercase hexadecimal target fingerprint from a URL's host.
pub fn fingerprint_url_target(url: &str) -> Option<String> {
    let host = extract_url_host(url)?;
    let mut hasher = Sha256::new();
    hasher.update(b"host\0");
    hasher.update(host.as_bytes());
    Some(short_hex(hasher))
}

/// Compute a 16-character lowercase hexadecimal target fingerprint from top-level key names.
pub fn fingerprint_keys_target(mut keys: Vec<String>) -> Option<String> {
    if keys.is_empty() {
        return None;
    }
    keys.sort_unstable();
    keys.dedup();
    let mut hasher = Sha256::new();
    hasher.update(b"keys");
    for key in keys {
        hasher.update(b"\0");
        hasher.update(key.as_bytes());
    }
    Some(short_hex(hasher))
}

/// Attach a secret-free target fingerprint to `update` from optional extracted
/// path, command, URL, or top-level argument key names when none is present yet.
pub fn attach_derived_fingerprint(
    update: ToolCallUpdate,
    raw_path: Option<&str>,
    raw_command: Option<&str>,
    raw_url: Option<&str>,
    top_level_keys: Vec<String>,
) -> ToolCallUpdate {
    if update.target_fingerprint().is_some() {
        return update;
    }
    let derived = if let Some(mcp) = update.mcp_tool() {
        Some(fingerprint_mcp_target(
            mcp.server(),
            mcp.tool(),
            top_level_keys,
        ))
    } else if let Some(path) = extract_observation_path(&update).or(raw_path) {
        fingerprint_path_target(path)
    } else if let Some(command) = raw_command {
        fingerprint_command_target(command)
    } else if matches!(update.kind(), Some(ToolKind::Fetch)) {
        raw_url
            .and_then(fingerprint_url_target)
            .or_else(|| fingerprint_keys_target(top_level_keys))
    } else {
        fingerprint_keys_target(top_level_keys)
    };
    match derived {
        Some(fingerprint) => update.with_target_fingerprint(fingerprint),
        None => update,
    }
}

fn extract_observation_path(update: &ToolCallUpdate) -> Option<&str> {
    if let Some(locations) = update.locations().as_ref() {
        if let Some(first) = locations.first() {
            return Some(first.path().as_str());
        }
    }
    if let Some(content) = update.content().as_ref() {
        for item in content {
            if let ToolContentView::Diff { path, .. } = item.view() {
                return Some(path.as_str());
            }
        }
    }
    None
}

fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim().strip_prefix("file://").unwrap_or(raw.trim());
    let rooted = trimmed.starts_with('/');
    let mut parts = Vec::new();
    for segment in trimmed.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        parts.push(segment);
    }
    if parts.is_empty() {
        if rooted {
            "/".to_owned()
        } else {
            String::new()
        }
    } else if rooted {
        format!("/{}", parts.join("/"))
    } else {
        parts.join("/")
    }
}

fn safe_command_target(command: &str) -> Option<(String, Option<String>)> {
    let inner = unwrap_shell_wrapper(command.trim());
    let mut tokens = inner
        .split(|ch: char| ch.is_ascii_whitespace() || matches!(ch, ';' | '|' | '&'))
        .filter(|token| !token.is_empty());
    let program = loop {
        let token = tokens.next()?;
        if token == "env" || token == "command" || is_env_assignment(token) {
            continue;
        }
        let base = token
            .trim_matches(['"', '\''])
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if is_safe_program(&base) {
            break base;
        }
        return None;
    };
    let next = tokens.next().and_then(classify_second_token);
    Some((program, next))
}

fn unwrap_shell_wrapper(command: &str) -> &str {
    let mut rest = command;
    let first_end = rest
        .find(|ch: char| ch.is_ascii_whitespace())
        .unwrap_or(rest.len());
    let first = rest[..first_end].rsplit('/').next().unwrap_or("");
    if !matches!(first, "sh" | "bash" | "zsh" | "dash") {
        return command;
    }
    rest = rest[first_end..].trim_start();
    for flag in ["-lc", "-c", "-ic"] {
        if let Some(after) = rest.strip_prefix(flag) {
            if after.is_empty() || after.starts_with(|ch: char| ch.is_ascii_whitespace()) {
                let inner = after.trim();
                if inner.len() >= 2
                    && ((inner.starts_with('\'') && inner.ends_with('\''))
                        || (inner.starts_with('"') && inner.ends_with('"')))
                {
                    return &inner[1..inner.len() - 1];
                }
                return inner;
            }
        }
    }
    command
}

fn is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_safe_program(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && name
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.'))
}

fn classify_second_token(token: &str) -> Option<String> {
    if token.contains('=') || token.len() > 24 {
        return None;
    }
    if let Some(flag) = token.strip_prefix("--") {
        if !flag.is_empty()
            && flag
                .bytes()
                .all(|byte| byte.is_ascii_alphabetic() || byte == b'-')
        {
            return Some(format!("--{}", flag.to_ascii_lowercase()));
        }
        return None;
    }
    if let Some(flag) = token.strip_prefix('-') {
        if !flag.is_empty()
            && flag.len() <= 6
            && flag.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Some(format!("-{flag}"));
        }
        return None;
    }
    if token.bytes().all(|byte| matches!(byte, b'a'..=b'z' | b'-')) {
        return Some(token.to_owned());
    }
    None
}

fn extract_url_host(url: &str) -> Option<String> {
    let after_scheme = url.split_once("://")?.1;
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port.split_once(']')?.0.trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let host = host.trim().to_ascii_lowercase();
    (!host.is_empty() && host.bytes().all(|b| b.is_ascii_graphic())).then_some(host)
}

fn short_hex(hasher: Sha256) -> String {
    let digest = hasher.finalize();
    let mut out = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_execution::tools::{is_valid_target_fingerprint, McpTool, ToolCallId};

    fn bare() -> ToolCallUpdate {
        ToolCallUpdate::new(
            ToolCallId::new("call-1").unwrap(),
            None,
            None,
            None,
            None,
            None,
        )
    }

    #[test]
    fn command_fingerprint_ignores_secret_arguments_and_env_assignments() {
        let fp_a = fingerprint_command_target(
            "/bin/bash -lc 'API_TOKEN=sk-secret-aaa curl --header \"Authorization: Bearer sk-secret-aaa\" https://api.example.com/v1'",
        )
        .unwrap();
        let fp_b = fingerprint_command_target(
            "API_TOKEN=sk-secret-bbb curl --header \"Authorization: Bearer sk-secret-bbb\" https://api.example.com/v2",
        )
        .unwrap();
        assert!(is_valid_target_fingerprint(&fp_a));
        assert_eq!(fp_a, fp_b);
        assert!(!fp_a.contains("secret"));

        let fp_clippy = fingerprint_command_target("cargo clippy --workspace").unwrap();
        let fp_test = fingerprint_command_target("cargo test --workspace").unwrap();
        assert_ne!(fp_clippy, fp_test);
    }

    #[test]
    fn file_and_mcp_fingerprints_normalize_paths_and_hash_only_key_names() {
        assert_eq!(
            fingerprint_path_target("./crates//nessa-acp/src/lib.rs"),
            fingerprint_path_target("crates/nessa-acp/src/lib.rs")
        );

        let mcp = bare().with_mcp_tool(McpTool::new("nessa", "query").unwrap());
        let mcp_a =
            attach_derived_fingerprint(mcp.clone(), None, None, None, vec!["b".into(), "a".into()]);
        let mcp_b = attach_derived_fingerprint(mcp, None, None, None, vec!["a".into(), "b".into()]);
        assert_eq!(mcp_a.target_fingerprint(), mcp_b.target_fingerprint());
    }

    #[test]
    fn fingerprint_helpers_cover_paths_urls_keys_wrappers_flags_and_observations() {
        use crate::agent_execution::tools::{FileLocation, FilePath, ToolContent};

        assert!(fingerprint_path_target("   ").is_none());
        assert!(fingerprint_path_target("file://./.").is_none());
        assert!(fingerprint_path_target("/").is_some());
        assert!(fingerprint_path_target("/etc/hosts").is_some());

        assert!(fingerprint_command_target("").is_none());
        assert!(fingerprint_command_target("=bad arg").is_none());
        assert!(fingerprint_command_target("$$invalid$$").is_none());
        assert!(fingerprint_command_target("sh -c \"git --version\"").is_some());
        assert!(fingerprint_command_target("sh -c").is_none());
        assert!(fingerprint_command_target("sh -cfoo echo").is_some());
        assert!(fingerprint_command_target("bash -c ls -la").is_some());
        assert!(fingerprint_command_target("zsh -x echo hi").is_some());
        assert!(fingerprint_command_target("git --123").is_some());
        assert!(fingerprint_command_target("git -abcdefg").is_some());
        assert!(fingerprint_command_target("git -").is_some());
        assert!(fingerprint_command_target("git --").is_some());
        assert!(fingerprint_command_target("git key=val").is_some());
        assert!(fingerprint_command_target("git MixedCaseToken").is_some());
        assert!(fingerprint_command_target("env FOO=1 command ls").is_some());

        assert!(fingerprint_url_target("not-a-url").is_none());
        assert!(fingerprint_url_target("https:///no-host").is_none());
        assert!(fingerprint_url_target("https://[::1/broken").is_none());
        assert_eq!(
            fingerprint_url_target("https://user:secret@Example.COM:8443/v1?k=v"),
            fingerprint_url_target("https://example.com/other")
        );
        assert!(fingerprint_url_target("http://[2001:db8::1]:8080/test").is_some());

        assert!(fingerprint_keys_target(Vec::new()).is_none());
        assert_eq!(
            fingerprint_keys_target(vec!["z".into(), "a".into(), "a".into()]),
            fingerprint_keys_target(vec!["a".into(), "z".into()])
        );

        let preset = bare().with_target_fingerprint("0123456789abcdef");
        assert_eq!(
            attach_derived_fingerprint(preset, Some("a.rs"), None, None, vec![])
                .target_fingerprint(),
            Some("0123456789abcdef")
        );

        let with_loc = ToolCallUpdate::new(
            ToolCallId::new("c-loc").unwrap(),
            None,
            Some(ToolKind::Read),
            None,
            Some(vec![FileLocation::new(
                FilePath::new("src/main.rs").unwrap(),
                None,
            )]),
            None,
        );
        assert!(
            attach_derived_fingerprint(with_loc, None, None, None, vec![])
                .target_fingerprint()
                .is_some()
        );

        let with_diff = ToolCallUpdate::new(
            ToolCallId::new("c-diff").unwrap(),
            None,
            Some(ToolKind::Edit),
            None,
            Some(vec![]),
            Some(vec![
                ToolContent::text("note"),
                ToolContent::diff(FilePath::new("src/lib.rs").unwrap(), None, "x"),
            ]),
        );
        assert!(
            attach_derived_fingerprint(with_diff, None, None, None, vec![])
                .target_fingerprint()
                .is_some()
        );

        let with_cmd = attach_derived_fingerprint(bare(), None, Some("cargo test"), None, vec![]);
        assert!(with_cmd.target_fingerprint().is_some());

        let fetch = ToolCallUpdate::new(
            ToolCallId::new("c-fetch").unwrap(),
            None,
            Some(ToolKind::Fetch),
            None,
            None,
            None,
        );
        assert!(attach_derived_fingerprint(
            fetch.clone(),
            None,
            None,
            Some("https://nessa.ai"),
            vec![]
        )
        .target_fingerprint()
        .is_some());
        assert!(attach_derived_fingerprint(
            fetch.clone(),
            None,
            None,
            Some("bad"),
            vec!["url".into()]
        )
        .target_fingerprint()
        .is_some());
        assert!(attach_derived_fingerprint(fetch, None, None, None, vec![])
            .target_fingerprint()
            .is_none());

        assert!(
            attach_derived_fingerprint(bare(), None, None, None, vec!["query".into()])
                .target_fingerprint()
                .is_some()
        );
    }
}
