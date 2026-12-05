use serde::Deserialize;

use crate::{
    application::SandboxError,
    domain::{EgressRule, HostName, SandboxSpec},
    infrastructure::labels::{hex, unhex32},
};

pub const RESTORE_URL: &str = "NESSA_RESTORE_URL";
pub const RESTORE_SHA256: &str = "NESSA_RESTORE_SHA256";
pub const EGRESS: &str = "NESSA_RUNNER_EGRESS";
pub const RESTORED: &str = "/var/lib/nessa-runner/restored";
pub const RESERVED: [&str; 3] = [RESTORE_URL, RESTORE_SHA256, EGRESS];

pub const ARCHIVE: &str = "archive";
pub const DIGEST: &str = "digest";
pub const EXIT_TOO_LARGE: u8 = 3;
pub const EXIT_BUSY: u8 = 4;
pub const EXIT_RESTORE_FAILED: u8 = 5;

pub enum ArchiveTarget<'a> {
    Upload(&'a str),
    Out(&'a str),
}

pub fn archive_arguments(max_bytes: u64, target: ArchiveTarget<'_>) -> Vec<String> {
    let (flag, value) = match target {
        ArchiveTarget::Upload(url) => ("--upload", url),
        ArchiveTarget::Out(path) => ("--out", path),
    };
    vec![
        ARCHIVE.to_owned(),
        "--max-bytes".to_owned(),
        max_bytes.to_string(),
        flag.to_owned(),
        value.to_owned(),
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Archived {
    pub bytes: u64,
    pub sha256: [u8; 32],
    pub tree: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchiveLine {
    Archived(Archived),
    TooLarge { max_bytes: u64 },
    Busy,
}

impl ArchiveLine {
    pub fn line(&self) -> String {
        match self {
            Self::Archived(archived) => serde_json::json!({
                "bytes": archived.bytes,
                "sha256": hex(&archived.sha256),
                "tree": hex(&archived.tree),
            }),
            Self::TooLarge { max_bytes } => {
                serde_json::json!({ "tooLarge": true, "maxBytes": max_bytes })
            }
            Self::Busy => serde_json::json!({ "busy": true }),
        }
        .to_string()
    }
}

pub fn digest_line(tree: &[u8; 32]) -> String {
    serde_json::json!({ "tree": hex(tree) }).to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArchivedLine {
    bytes: u64,
    sha256: String,
    tree: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TooLargeLine {
    too_large: bool,
    #[allow(
        dead_code,
        reason = "the runner names its limit; the provider reports its own"
    )]
    max_bytes: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BusyLine {
    busy: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DigestLine {
    tree: String,
}

pub fn archive_answer(stdout: &str, limit: u64) -> Result<Archived, SandboxError> {
    let line = last_line(stdout);
    if let Ok(archived) = serde_json::from_str::<ArchivedLine>(line) {
        return match (unhex32(&archived.sha256), unhex32(&archived.tree)) {
            (Some(sha256), Some(tree)) if archived.bytes <= limit => Ok(Archived {
                bytes: archived.bytes,
                sha256,
                tree,
            }),
            (Some(_), Some(_)) => Err(SandboxError::SnapshotTooLarge { max_bytes: limit }),
            _ => Err(unreadable("archive", line)),
        };
    }
    if let Ok(TooLargeLine {
        too_large: true, ..
    }) = serde_json::from_str::<TooLargeLine>(line)
    {
        return Err(SandboxError::SnapshotTooLarge { max_bytes: limit });
    }
    if let Ok(BusyLine { busy: true }) = serde_json::from_str::<BusyLine>(line) {
        return Err(SandboxError::Unavailable(
            "the runner is busy with a run or task and will not snapshot".to_owned(),
        ));
    }
    Err(unreadable("archive", line))
}

pub fn digest_answer(stdout: &str) -> Result<[u8; 32], SandboxError> {
    let line = last_line(stdout);
    serde_json::from_str::<DigestLine>(line)
        .ok()
        .and_then(|digest| unhex32(&digest.tree))
        .ok_or_else(|| unreadable("digest", line))
}

fn restore_environment(url: &str, sha256: &[u8; 32]) -> [(String, String); 2] {
    [
        (RESTORE_URL.to_owned(), url.to_owned()),
        (RESTORE_SHA256.to_owned(), hex(sha256)),
    ]
}

pub fn provider_environment(
    spec: &SandboxSpec,
    restore: Option<(&str, &[u8; 32])>,
) -> Result<Vec<(String, String)>, SandboxError> {
    if let Some(name) = spec
        .environment
        .keys()
        .find(|name| RESERVED.contains(&name.as_str()))
    {
        return Err(SandboxError::InvalidSpec(format!(
            "{} is set by the provider",
            name.as_str()
        )));
    }
    let mut environment = vec![(EGRESS.to_owned(), egress_value(&spec.egress))];
    if let Some((url, sha256)) = restore {
        environment.extend(restore_environment(url, sha256));
    }
    Ok(environment)
}

#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AllowLine {
    host: String,
    port: u16,
}

pub fn egress_value(rules: &[EgressRule]) -> String {
    let mut lines: Vec<AllowLine> = rules
        .iter()
        .map(|EgressRule::Allow { host, port }| AllowLine {
            host: host.as_str().to_owned(),
            port: *port,
        })
        .collect();
    lines.sort_by(|a, b| (&a.host, a.port).cmp(&(&b.host, b.port)));
    lines.dedup_by(|a, b| a.host == b.host && a.port == b.port);
    serde_json::to_string(&lines).unwrap_or_else(|_| "[]".to_owned())
}

pub fn egress_rules(value: &str) -> Result<Vec<EgressRule>, String> {
    let lines: Vec<AllowLine> = serde_json::from_str(value).map_err(|error| error.to_string())?;
    lines
        .into_iter()
        .map(|line| {
            HostName::new(line.host)
                .map(|host| EgressRule::Allow {
                    host,
                    port: line.port,
                })
                .map_err(|error| format!("{error:?}"))
        })
        .collect()
}

fn last_line(stdout: &str) -> &str {
    stdout
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim()
}

fn unreadable(command: &str, line: &str) -> SandboxError {
    let shown: String = line.chars().take(120).collect();
    SandboxError::Unavailable(format!(
        "the runner's {command} answer is unreadable: {shown}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "abababababababababababababababababababababababababababababababab";

    #[test]
    fn the_egress_rules_read_back_sorted_and_once() {
        let rule = |host: &str, port| EgressRule::Allow {
            host: HostName::new(host).unwrap(),
            port,
        };
        let rules = vec![
            rule("b.example", 443),
            rule("a.example", 8443),
            rule("a.example", 443),
            rule("b.example", 443),
        ];
        let value = egress_value(&rules);
        assert_eq!(
            egress_rules(&value).unwrap(),
            vec![
                rule("a.example", 443),
                rule("a.example", 8443),
                rule("b.example", 443)
            ]
        );
        assert_eq!(egress_value(&[]), "[]");
        assert!(egress_rules(r#"[{"host":"Not A Host","port":1}]"#).is_err());
        assert!(egress_rules(r#"[{"host":"a.example","port":1,"extra":1}]"#).is_err());
    }

    #[test]
    fn every_line_the_runner_prints_reads_back() {
        let archived = Archived {
            bytes: 9,
            sha256: [1; 32],
            tree: [2; 32],
        };
        assert_eq!(
            archive_answer(&ArchiveLine::Archived(archived).line(), 64),
            Ok(archived)
        );
        assert_eq!(
            archive_answer(&ArchiveLine::TooLarge { max_bytes: 9 }.line(), 64),
            Err(SandboxError::SnapshotTooLarge { max_bytes: 64 })
        );
        assert!(matches!(
            archive_answer(&ArchiveLine::Busy.line(), 64),
            Err(SandboxError::Unavailable(_))
        ));
        assert_eq!(digest_answer(&digest_line(&[3; 32])), Ok([3; 32]));
    }

    #[test]
    fn every_archive_answer_is_read() {
        let archived = format!(r#"{{"bytes":10,"sha256":"{SHA}","tree":"{SHA}"}}"#);
        assert_eq!(
            archive_answer(&format!("log line\n{archived}\n"), 64),
            Ok(Archived {
                bytes: 10,
                sha256: [0xab; 32],
                tree: [0xab; 32]
            })
        );
        assert_eq!(
            archive_answer(r#"{"tooLarge":true,"maxBytes":64}"#, 64),
            Err(SandboxError::SnapshotTooLarge { max_bytes: 64 })
        );
        assert!(matches!(
            archive_answer(r#"{"busy":true}"#, 64),
            Err(SandboxError::Unavailable(_))
        ));
    }

    #[test]
    fn an_archive_above_the_providers_limit_is_too_large_whatever_the_runner_said() {
        let archived = format!(r#"{{"bytes":65,"sha256":"{SHA}","tree":"{SHA}"}}"#);
        assert_eq!(
            archive_answer(&archived, 64),
            Err(SandboxError::SnapshotTooLarge { max_bytes: 64 })
        );
    }

    #[test]
    fn a_malformed_answer_is_unavailable_not_a_snapshot() {
        for line in [
            "",
            "{}",
            r#"{"bytes":1,"sha256":"zz","tree":"zz"}"#,
            r#"{"bytes":1,"sha256":"ab","tree":"ab","extra":1}"#,
            r#"{"tooLarge":false,"maxBytes":1}"#,
            r#"{"busy":false}"#,
        ] {
            assert!(
                matches!(archive_answer(line, 64), Err(SandboxError::Unavailable(_))),
                "{line}"
            );
        }
        assert!(digest_answer("{\"tree\":\"ab\"}").is_err());
        assert_eq!(
            digest_answer(&format!("{{\"tree\":\"{SHA}\"}}")),
            Ok([0xab; 32])
        );
    }
}
