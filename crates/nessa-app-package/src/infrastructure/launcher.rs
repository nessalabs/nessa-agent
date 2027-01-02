use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{encode_inline_package, verify_inline_package, InlineAsset, InlinePackage};
use crate::{InlineRefusal, VerifiedPackage};

pub const LAUNCHER_RECORD: &str = "app.json";

pub const RUNNING_LOCK: &str = "running.lock";

pub const RUNNING_PID: &str = "running.pid";

pub const MAX_LAUNCHER_RECORD_BYTES: usize = crate::MAX_ENCODED_BYTES + 64 * 1024;

pub const APP_CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
    script-src 'self' nessa-app:; \
    style-src 'self' nessa-app: 'unsafe-inline'; \
    img-src 'self' nessa-app: data: blob:; \
    font-src 'self' nessa-app: data:; \
    media-src 'self' nessa-app: data: blob:; \
    connect-src 'self' nessa-app:; \
    frame-src 'none'; object-src 'none'; worker-src 'none'; \
    form-action 'none'; base-uri 'none'";

const RECORD_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    record_version: u32,
    app_id: String,
    digest: String,
    manifest: String,
    assets: Vec<RecordAsset>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordAsset {
    path: String,
    bytes: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LauncherRefusal {
    TooLarge,
    Malformed,
    Package(InlineRefusal),
    NotThePackageNamed,
}

pub fn launcher_record(package: &VerifiedPackage) -> Result<Vec<u8>, InlineRefusal> {
    let inline = encode_inline_package(package)?;
    let record = Record {
        record_version: RECORD_VERSION,
        app_id: package.manifest().app_id().as_str().to_owned(),
        digest: package.digest(),
        manifest: inline.manifest_base64,
        assets: inline
            .assets
            .into_iter()
            .map(|asset| RecordAsset {
                path: asset.path,
                bytes: asset.bytes_base64,
            })
            .collect(),
    };
    serde_json::to_vec_pretty(&record).map_err(|_| InlineRefusal::ManifestInvalid)
}

pub fn read_launcher_record(bytes: &[u8]) -> Result<VerifiedPackage, LauncherRefusal> {
    if bytes.len() > MAX_LAUNCHER_RECORD_BYTES {
        return Err(LauncherRefusal::TooLarge);
    }
    let record: Record = serde_json::from_slice(bytes).map_err(|_| LauncherRefusal::Malformed)?;
    if record.record_version != RECORD_VERSION {
        return Err(LauncherRefusal::Malformed);
    }
    let package = verify_inline_package(&InlinePackage {
        manifest_base64: record.manifest,
        assets: record
            .assets
            .into_iter()
            .map(|asset| InlineAsset {
                path: asset.path,
                bytes_base64: asset.bytes,
            })
            .collect(),
    })
    .map_err(LauncherRefusal::Package)?;
    if package.manifest().app_id().as_str() != record.app_id || package.digest() != record.digest {
        return Err(LauncherRefusal::NotThePackageNamed);
    }
    Ok(package)
}

pub fn content_type(path: &str) -> &'static str {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or_default();
    match extension {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "txt" | "md" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

pub fn content_security_policy_for_html(base_policy: &str, html: &[u8]) -> String {
    let hashes = inline_script_hashes(html);
    if hashes.is_empty() {
        return base_policy.to_owned();
    }
    const SCRIPT_SRC: &str = "script-src 'self' nessa-app:";
    if base_policy.contains(SCRIPT_SRC) {
        base_policy.replacen(SCRIPT_SRC, &format!("{SCRIPT_SRC} {}", hashes.join(" ")), 1)
    } else {
        base_policy.to_owned()
    }
}

fn inline_script_hashes(html: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(html);
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut hashes = Vec::new();
    let mut cursor = 0;
    while cursor < bytes.len() {
        let next_comment = lower[cursor..].find("<!--");
        let Some(script_offset) = lower[cursor..].find("<script") else {
            break;
        };
        if let Some(comment_offset) = next_comment {
            if comment_offset < script_offset {
                let comment_start = cursor + comment_offset + 4;
                match lower[comment_start..].find("-->") {
                    Some(end) => {
                        cursor = comment_start + end + 3;
                        continue;
                    }
                    None => break,
                }
            }
        }
        let tag_start = cursor + script_offset;
        let after_name = tag_start + "<script".len();
        if after_name >= bytes.len() {
            break;
        }
        let next = bytes[after_name];
        if !matches!(next, b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n' | b'\x0c') {
            cursor = after_name;
            continue;
        }
        let Some(gt_offset) = lower[after_name..].find('>') else {
            break;
        };
        let attrs = &lower[after_name..after_name + gt_offset];
        let content_start = after_name + gt_offset + 1;
        let Some(close_offset) = lower[content_start..].find("</script") else {
            break;
        };
        let content_end = content_start + close_offset;
        cursor = content_end + "</script".len();
        if let Some(close_gt) = lower[cursor..].find('>') {
            cursor += close_gt + 1;
        }
        if has_src_attribute(attrs) {
            continue;
        }
        let body = &text[content_start..content_end];
        if body.is_empty() {
            continue;
        }
        let digest = Sha256::digest(body.as_bytes());
        let encoded = base64::engine::general_purpose::STANDARD.encode(digest);
        let token = format!("'sha256-{encoded}'");
        if !hashes.contains(&token) {
            hashes.push(token);
        }
    }
    hashes
}

fn has_src_attribute(attrs: &str) -> bool {
    let bytes = attrs.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'/'
        {
            index += 1;
        }
        let name = &attrs[name_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut has_value = false;
        if index < bytes.len() && bytes[index] == b'=' {
            has_value = true;
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && matches!(bytes[index], b'"' | b'\'') {
                let quote = bytes[index];
                index += 1;
                while index < bytes.len() && bytes[index] != quote {
                    index += 1;
                }
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
                    index += 1;
                }
            }
        }
        if name == "src" && has_value {
            return true;
        }
        if index == name_start {
            index += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scaffold_package;

    fn starter(app: &str) -> VerifiedPackage {
        scaffold_package(app.to_owned(), "1.0.0".to_owned(), None).unwrap()
    }

    #[test]
    fn a_record_reads_back_as_the_package_it_was_written_for() {
        let package = starter("notes");
        let record = launcher_record(&package).unwrap();
        let read = read_launcher_record(&record).unwrap();
        assert_eq!(read.digest(), package.digest());
        assert_eq!(read.manifest().app_id().as_str(), "notes");
        assert_eq!(
            read.assets().collect::<Vec<_>>(),
            package.assets().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_changed_record_opens_nothing() {
        let record = launcher_record(&starter("notes")).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&record).unwrap();

        let mut renamed = value.clone();
        renamed["appId"] = "calendar".into();
        assert_eq!(
            read_launcher_record(&serde_json::to_vec(&renamed).unwrap()).err(),
            Some(LauncherRefusal::NotThePackageNamed)
        );

        let mut redigested = value.clone();
        redigested["digest"] = "0".repeat(64).into();
        assert_eq!(
            read_launcher_record(&serde_json::to_vec(&redigested).unwrap()).err(),
            Some(LauncherRefusal::NotThePackageNamed)
        );

        value["assets"][0]["bytes"] = "PGgxPmhpPC9oMT4=".into();
        assert!(matches!(
            read_launcher_record(&serde_json::to_vec(&value).unwrap()),
            Err(LauncherRefusal::Package(_))
        ));

        assert_eq!(
            read_launcher_record(&record[..record.len() / 2]).err(),
            Some(LauncherRefusal::Malformed)
        );
        assert_eq!(
            read_launcher_record(br#"{"recordVersion":2}"#).err(),
            Some(LauncherRefusal::Malformed)
        );
        assert_eq!(
            read_launcher_record(&vec![b' '; MAX_LAUNCHER_RECORD_BYTES + 1]).err(),
            Some(LauncherRefusal::TooLarge)
        );
    }

    #[test]
    fn files_are_served_as_their_kind_and_unknown_ones_as_bytes() {
        assert_eq!(content_type("index.html"), "text/html; charset=utf-8");
        assert_eq!(
            content_type("static/app.mjs"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(content_type("icon.png"), "image/png");
        assert_eq!(content_type("notes"), "application/octet-stream");
        assert_eq!(content_type("run.exe"), "application/octet-stream");
    }

    #[test]
    fn the_policy_reaches_no_network() {
        assert!(APP_CONTENT_SECURITY_POLICY.starts_with("default-src 'none'"));
        for source in ["http:", "https:", "ws:", "wss:", "*"] {
            assert!(
                !APP_CONTENT_SECURITY_POLICY.contains(source),
                "the policy names {source}"
            );
        }
    }

    #[test]
    fn script_src_excludes_unsafe_inline() {
        let script_src = APP_CONTENT_SECURITY_POLICY
            .split(';')
            .map(str::trim)
            .find(|directive| directive.starts_with("script-src "))
            .expect("script-src directive");
        assert!(
            !script_src.contains("'unsafe-inline'"),
            "script-src must not allow unsafe-inline: {script_src}"
        );
    }

    #[test]
    fn html_inline_scripts_receive_sha256_hashes_without_unsafe_inline() {
        let body = "console.log('hi')";
        let html = format!(
            "<!doctype html><!-- <script>ignored()</script> --><script src=\"app.js\"></script><script type=\"module\">{body}</script>"
        );
        let expected_hash = format!(
            "'sha256-{}'",
            base64::engine::general_purpose::STANDARD.encode(Sha256::digest(body.as_bytes()))
        );
        let policy = content_security_policy_for_html(APP_CONTENT_SECURITY_POLICY, html.as_bytes());
        assert!(
            policy.contains(&format!("script-src 'self' nessa-app: {expected_hash};")),
            "unexpected policy: {policy}"
        );
        let script_src = policy
            .split(';')
            .map(str::trim)
            .find(|directive| directive.starts_with("script-src "))
            .expect("script-src directive");
        assert!(!script_src.contains("'unsafe-inline'"));

        let no_inline = b"<!doctype html><script src=\"app.js\"></script><h1>ok</h1>";
        assert_eq!(
            content_security_policy_for_html(APP_CONTENT_SECURITY_POLICY, no_inline),
            APP_CONTENT_SECURITY_POLICY
        );

        let starter_html = include_bytes!("server-starter/index.html");
        let starter_policy =
            content_security_policy_for_html(APP_CONTENT_SECURITY_POLICY, starter_html);
        assert!(starter_policy.contains("'sha256-"));
        let starter_script_src = starter_policy
            .split(';')
            .map(str::trim)
            .find(|directive| directive.starts_with("script-src "))
            .expect("script-src directive");
        assert!(!starter_script_src.contains("'unsafe-inline'"));
    }
}
