use super::box_release::{BoxRelease, BoxReleases};
use crate::workspaces::{
    application::{BoxSetup, SetUp},
    domain::{CloudBoxError, CloudBoxUrl, MadeFor},
};
use async_trait::async_trait;
use nessa_contract_machines::THREAD_MACHINE;
use serde::Deserialize;
use std::{
    io::{Seek, SeekFrom, Write},
    sync::Arc,
    time::Duration,
};
use workspace_sdk::ports::{IConnection, ProcessEnd};
use zeroize::Zeroizing;

pub const HELPER_IN_HOME: &str = ".nessa-box/bin/nessa-gateway-bootstrap";
const BOX_DIR: &str = "\"$HOME/.nessa-box\"";
const CREATE: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" create";
const STATUS: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" status";
const DRAIN: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" drain";
const REOPEN: &str = "\"$HOME/.nessa-box/bin/nessa-gateway-bootstrap\" reopen";
const BOX_GATEWAY_ENV: &str =
    include_str!("../../../../../docs/guides/headless-gateway/gateway.env");
const BOX_HELPER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/nessa-gateway-bootstrap");
const BOX_INSTALLER: &str =
    include_str!("../../../../../docs/guides/headless-gateway/install-cloud-box");
const COMMAND_WAIT: Duration = Duration::from_secs(15 * 60);
const MAX_STDERR_LINES: usize = 32;

fn gateway_env(made_for: MadeFor) -> String {
    match made_for {
        MadeFor::Person => BOX_GATEWAY_ENV.to_owned(),
        MadeFor::Thread => format!("{BOX_GATEWAY_ENV}{THREAD_MACHINE}=yes\n"),
    }
}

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

pub async fn renew_helper(machine: &dyn IConnection) -> Result<(), CloudBoxError> {
    put_in_box(machine, "bin/nessa-gateway-bootstrap", "0755", BOX_HELPER).await
}

async fn carried(
    machine: &dyn IConnection,
    release: BoxRelease,
) -> Result<BoxRelease, CloudBoxError> {
    let Some(here) = release.bundle_url.strip_prefix("file://") else {
        return Ok(release);
    };
    let bundle = std::fs::File::open(here).map_err(failed)?;
    let there = format!("{BOX_DIR}/bundle");
    let command =
        format!("cat > {there}.new && mv -f {there}.new {there} && printf 'file://%s' {there}");
    let bundle_url = run(machine, &command, Some(bundle))
        .await?
        .trim()
        .to_owned();
    Ok(BoxRelease {
        bundle_url,
        ..release
    })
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

    async fn install(
        &self,
        machine: &dyn IConnection,
        made_for: MadeFor,
    ) -> Result<(), CloudBoxError> {
        let release = self.release().await.map_err(failed)?;
        renew_helper(machine).await?;
        put_in_box(machine, "gateway.env", "0644", &gateway_env(made_for)).await?;
        put_in_box(machine, "install-cloud-box", "0755", BOX_INSTALLER).await?;
        let release = carried(machine, release).await?;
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
