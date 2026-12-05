use std::{io, net::SocketAddr, process::Stdio};

use nessa_protocol::sandbox_runner_cli::AllowLine;
use tokio::{io::AsyncWriteExt, net::lookup_host};

use crate::domain::firewall::Ruleset;

pub async fn resolve(rules: &[AllowLine]) -> Vec<SocketAddr> {
    let mut targets = Vec::new();
    for rule in rules {
        if rule.host.starts_with("*.") {
            eprintln!(
                "nessa-sandbox-runner: firewall: {} names no address",
                rule.host
            );
            continue;
        }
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
