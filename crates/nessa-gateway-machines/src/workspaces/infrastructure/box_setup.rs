//! What a gateway runs in a Cloud Box over its machine's connection: this
//! build's installer once, then the box's own helper
//! (docs/state/services/gateway/cloud-box-install.md).
use super::box_release::{BoxRelease, BoxReleases};
use crate::workspaces::{
    application::{BoxSetup, SetUp},
    domain::{CloudBoxError, CloudBoxUrl},
};
use async_trait::async_trait;
use serde::Deserialize;
use std::{
    io::{Seek, SeekFrom, Write},
    sync::Arc,
    time::Duration,
};
use workspace_sdk::ports::{IConnection, ProcessEnd};
use zeroize::Zeroizing;

/// Where a box keeps what its gateway runs (`NESSA_BOX_DIR`'s default in the
/// helper): put there by the gateway that makes it, from this build.
const BOX_DIR: &str = "\"$HOME/.nessa-box\"";
/// Bootstrap command: starts headless `nessa-server` and prints `{url,
/// credential}`, the address the server's own `server.reach` reports and a
/// fresh credential the server issues. Run again on an admitted box, it
/// issues another credential.
const CREATE: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" create";
/// Status command: starts `nessa-server` after a wake and prints `{url}`, as
/// the server's `server.reach` reports it.
const STATUS: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" status";
/// Drain: closes the box's gateway to new work only if nothing runs on it,
/// and prints `{drained}`; anything it cannot read is not drained.
const DRAIN: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" drain";
/// Reopen: admits work again after a drain whose stop did not happen.
const REOPEN: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" reopen";
/// What a box's helper reads as `~/.nessa-box/gateway.env`: the one place
/// the box's gateway port is set.
const BOX_GATEWAY_ENV: &str =
    include_str!("../../../../../docs/guides/headless-gateway/gateway.env");
/// The helper every box runs its gateway through.
const BOX_HELPER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/nessa-gateway-bootstrap");
/// The installer a new box runs once, with this build's release.
const BOX_INSTALLER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/install-cloud-box");
/// The longest any one command may run.
const COMMAND_WAIT: Duration = Duration::from_secs(15 * 60);
/// Most lines of a command's standard error kept in the log.
const MAX_STDERR_LINES: usize = 32;

/// The loopback port a box's gateway listens on: `NESSA_PORT` in the
/// box's `gateway.env`. A cloud that serves a VM's port at an address of its
/// own is asked for this one.
pub(crate) fn box_gateway_port() -> Option<u16> {
    BOX_GATEWAY_ENV
        .lines()
        .find_map(|line| line.trim().strip_prefix("NESSA_PORT="))
        .and_then(|port| port.trim().parse().ok())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateOutput {
    url: String,
    #[serde(deserialize_with = "deserialize_zeroizing")]
    credential: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusOutput {
    url: String,
}

#[derive(Deserialize)]
struct DrainOutput {
    drained: bool,
}

fn deserialize_zeroizing<'de, D>(deserializer: D) -> Result<Zeroizing<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    String::deserialize(deserializer).map(Zeroizing::new)
}

fn failed(error: impl ToString) -> CloudBoxError {
    CloudBoxError::SetupFailed(error.to_string())
}

fn answered<'a, T: Deserialize<'a>>(output: &'a str) -> Result<T, CloudBoxError> {
    let line = output
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .ok_or_else(|| failed("the box's helper printed nothing"))?;
    serde_json::from_str(line).map_err(failed)
}

async fn run(
    machine: &dyn IConnection,
    command: &str,
    input: Option<std::fs::File>,
) -> Result<Zeroizing<String>, CloudBoxError> {
    let ran = machine
        .run(command, input, COMMAND_WAIT)
        .await
        .map_err(failed)?;
    for line in ran.stderr.lines().take(MAX_STDERR_LINES) {
        tracing::warn!(line, "cloud VM");
    }
    let output = Zeroizing::new(ran.output);
    match ran.end {
        ProcessEnd::Exited(0) => Ok(output),
        ProcessEnd::Exited(status) => Err(failed(format!("the command ended with {status}"))),
        ProcessEnd::Lost => Err(failed("the connection ended before the command did")),
    }
}

/// Write `contents` to `name` under the box's directory, beside it first
/// and then renamed into place, so a box never runs a half-written file.
async fn put_in_box(
    machine: &dyn IConnection,
    name: &str,
    mode: &str,
    contents: &str,
) -> Result<(), CloudBoxError> {
    let mut file = tempfile::tempfile().map_err(failed)?;
    file.write_all(contents.as_bytes()).map_err(failed)?;
    file.seek(SeekFrom::Start(0)).map_err(failed)?;
    let path = format!("{BOX_DIR}/{name}");
    let command = format!(
        "mkdir -p {BOX_DIR}/bin && cat > {path}.new && chmod {mode} {path}.new && mv -f {path}.new {path}"
    );
    run(machine, &command, Some(file)).await.map(|_| ())
}

pub struct HelperBoxSetup {
    releases: Arc<dyn BoxReleases>,
}

impl HelperBoxSetup {
    pub fn new(releases: Arc<dyn BoxReleases>) -> Self {
        Self { releases }
    }

    async fn release(&self) -> Result<BoxRelease, CloudBoxError> {
        self.releases.release().await
    }
}

#[async_trait]
impl BoxSetup for HelperBoxSetup {
    async fn check(&self) -> Result<(), CloudBoxError> {
        self.release().await.map(|_| ())
    }

    async fn install(&self, machine: &dyn IConnection) -> Result<(), CloudBoxError> {
        let release = self.release().await?;
        put_in_box(machine, "bin/nessa-gateway-bootstrap", "0755", BOX_HELPER).await?;
        put_in_box(machine, "gateway.env", "0644", BOX_GATEWAY_ENV).await?;
        put_in_box(machine, "install-cloud-box", "0755", BOX_INSTALLER).await?;
        let command = release.install_command(&format!("{BOX_DIR}/install-cloud-box"))?;
        run(machine, &command, None).await.map(|_| ())
    }

    async fn enroll(&self, machine: &dyn IConnection) -> Result<SetUp, CloudBoxError> {
        let output = run(machine, CREATE, None).await?;
        let answer: CreateOutput = answered(&output)?;
        let credential = Zeroizing::new(answer.credential.trim().to_owned());
        match CloudBoxUrl::new(answer.url) {
            Ok(url) if !credential.is_empty() => Ok(SetUp { url, credential }),
            _ => Err(failed("the box's helper named no address or credential")),
        }
    }

    async fn start(&self, machine: &dyn IConnection) -> Result<CloudBoxUrl, CloudBoxError> {
        let output = run(machine, STATUS, None).await?;
        let answer: StatusOutput = answered(&output)?;
        CloudBoxUrl::new(answer.url)
    }

    async fn drain(&self, machine: &dyn IConnection) -> Result<bool, CloudBoxError> {
        let output = run(machine, DRAIN, None).await?;
        let answer: DrainOutput = answered(&output)?;
        Ok(answer.drained)
    }

    async fn reopen(&self, machine: &dyn IConnection) -> Result<(), CloudBoxError> {
        run(machine, REOPEN, None).await.map(|_| ())
    }

    fn port(&self) -> Option<u16> {
        box_gateway_port()
    }
}

#[cfg(test)]
#[path = "../../../tests/workspaces/box_setup.rs"]
mod tests;
