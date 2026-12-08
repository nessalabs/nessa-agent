#![allow(clippy::disallowed_types)]
use super::profile_keys::KeyExport;
use async_trait::async_trait;
use std::ffi::OsString;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const EXPORT_WAIT: Duration = Duration::from_secs(60);
const MAX_REASON: usize = 300;

pub struct AwsCli {
    program: OsString,
}

impl AwsCli {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

#[async_trait]
impl KeyExport for AwsCli {
    async fn export(&self, profile: &str) -> Result<Option<String>, String> {
        let mut command = Command::new(&self.program);
        command
            .arg("configure")
            .arg("export-credentials")
            .arg(format!("--profile={profile}"))
            .arg("--format=process")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("the AWS CLI did not start: {error}")),
        };
        let output = nessa_timer::clock::timeout(EXPORT_WAIT, child.wait_with_output())
            .await
            .map_err(|_| "the AWS CLI did not answer in time".to_owned())?
            .map_err(|error| format!("the AWS CLI did not finish: {error}"))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            let reason: String = said
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("the AWS CLI gave no credentials")
                .chars()
                .take(MAX_REASON)
                .collect();
            return Err(reason);
        }
        String::from_utf8(output.stdout)
            .map(Some)
            .map_err(|_| "the AWS CLI answered something unreadable".to_owned())
    }
}
