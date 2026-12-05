use std::{io, net::SocketAddr, process::Stdio};

use serde::Deserialize;
use tokio::{io::AsyncWriteExt, net::lookup_host};

use crate::domain::firewall::Ruleset;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(deny_unknown_fields)]
pub struct EgressRule {
    pub host: String,
    pub port: u16,
}

pub fn egress_rules(value: &str) -> Result<Vec<EgressRule>, serde_json::Error> {
    let mut rules: Vec<EgressRule> = serde_json::from_str(value)?;
    rules.sort();
    rules.dedup();
    Ok(rules)
}

pub async fn resolve(rules: &[EgressRule]) -> Vec<SocketAddr> {
    let mut targets = Vec::new();
    for rule in rules {
        if let Ok(found) = lookup_host((rule.host.as_str(), rule.port)).await {
            targets.extend(found);
        }
    }
    targets.sort();
    targets.dedup();
    targets
}

#[allow(clippy::disallowed_types, reason = "the firewall adapter runs nft")]
pub async fn apply(ruleset: &Ruleset, check_only: bool) -> io::Result<()> {
    let mut command = tokio::process::Command::new("nft");
    if check_only {
        command.arg("-c");
    }
    let mut child = command
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(ruleset.render().as_bytes()).await?;
    }
    let output = child.wait_with_output().await?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "nft: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egress_rules_parse_sorted() {
        let rules = egress_rules(
            r#"[{"host":"b","port":443},{"host":"a","port":443},{"host":"a","port":443}]"#,
        )
        .unwrap();
        assert_eq!(
            rules
                .iter()
                .map(|rule| rule.host.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(egress_rules(r#"[{"host":"a","port":443,"x":1}]"#).is_err());
    }
}
