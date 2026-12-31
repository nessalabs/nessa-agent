#![allow(clippy::disallowed_types)]

use crate::Refusal;
use nessa_databases_core::{Address, Place};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const FOLDERS: [&str; 5] = [
    "/usr/local/bin",
    "/opt/homebrew/bin",
    "/opt/homebrew/opt/libpq/bin",
    "/usr/local/opt/libpq/bin",
    "/usr/bin",
];
const FOLDERS_OF_VERSIONS: [(&str, &str, &str); 4] = [
    ("/opt/homebrew/opt", "postgresql@", "bin"),
    ("/usr/local/opt", "postgresql@", "bin"),
    ("/Applications/Postgres.app/Contents/Versions", "", "bin"),
    ("/usr/lib/postgresql", "", "bin"),
];
const DOCKERS: [&str; 4] = [
    "/usr/local/bin/docker",
    "/opt/homebrew/bin/docker",
    "/usr/bin/docker",
    "/Applications/Docker.app/Contents/Resources/bin/docker",
];

enum Tools {
    Local(PathBuf),
    Container { docker: PathBuf, id: String },
}

pub(super) async fn carried(
    address: &Address,
    to: &str,
    version: i64,
    most: Duration,
) -> Result<(), Refusal> {
    let mut all = local(version).await;
    let newer = all.split_off(all.iter().take_while(|(of, _)| *of == version).count());
    let same = all.into_iter().map(|(_, folder)| Tools::Local(folder));
    let newer = newer.into_iter().map(|(_, folder)| Tools::Local(folder));
    let docker = DOCKERS.iter().map(Path::new).find(|path| path.is_file());
    let container = match docker {
        Some(docker) => container(address, docker).await,
        None => None,
    };
    let tools = same.chain(container).chain(newer).next();
    tools
        .ok_or(Refusal::NoProgram)?
        .carry(address, to, most)
        .await
}

async fn local(version: i64) -> Vec<(i64, PathBuf)> {
    let of_versions = FOLDERS_OF_VERSIONS.iter().flat_map(|(all, begins, ends)| {
        let all = std::fs::read_dir(all).into_iter().flatten().flatten();
        let named = all.filter(move |one| one.file_name().to_string_lossy().starts_with(begins));
        named.map(move |one| one.path().join(ends))
    });
    let mut found = Vec::new();
    for folder in FOLDERS.iter().map(PathBuf::from).chain(of_versions) {
        let of = version_of(&folder.join("pg_dump")).await;
        if let Some(of) = of.filter(|of| *of >= version && folder.join("psql").is_file()) {
            found.push((of, folder));
        }
    }
    found.sort();
    found
}

async fn version_of(program: &Path) -> Option<i64> {
    let said = said(Command::new(program).arg("--version")).await?;
    let version = said.split(") ").nth(1).unwrap_or(&said);
    let digits = version.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let ends = digits.find(|letter: char| !letter.is_ascii_digit());
    digits[..ends.unwrap_or(digits.len())].parse().ok()
}

async fn container(address: &Address, docker: &Path) -> Option<Tools> {
    if !matches!(address.place, Place::Localhost | Place::Loopback(_)) {
        return None;
    }
    let mut asks = docker_command(docker);
    asks.args(["ps", "--format", "{{.ID}}", "--filter"])
        .arg(format!("publish={}", address.port));
    let id = said(&mut asks).await?.lines().next()?.trim().to_owned();
    (!id.is_empty()).then_some(Tools::Container {
        docker: docker.to_owned(),
        id,
    })
}

fn docker_command(docker: &Path) -> Command {
    let mut command = Command::new(docker);
    command.envs(std::env::home_dir().map(|home| ("HOME", home)));
    command
}

async fn said(command: &mut Command) -> Option<String> {
    command.stdin(Stdio::null()).kill_on_drop(true);
    let said = command.output().await.ok()?;
    let is_good = said.status.success();
    is_good.then(|| String::from_utf8_lossy(&said.stdout).into_owned())
}

impl Tools {
    fn command(&self, program: &str, address: &Address) -> Command {
        let mut command = match self {
            Self::Local(folder) => {
                let mut command = Command::new(folder.join(program));
                command
                    .env("PGHOST", address.place.host())
                    .env("PGPORT", address.port.to_string());
                command
            }
            Self::Container { docker, id } => {
                let mut command = docker_command(docker);
                command.args(["exec", "-i", "-e", "PGPASSWORD", "-e", "PGUSER"]);
                command.args([id, program]);
                command
            }
        };
        command
            .env("PGPASSWORD", address.password.as_deref().unwrap_or(""))
            .env("PGCONNECT_TIMEOUT", "3")
            .stderr(Stdio::null())
            .kill_on_drop(true);
        if let Some(user) = &address.user {
            command.env("PGUSER", user);
        }
        command
    }

    async fn carry(&self, address: &Address, to: &str, most: Duration) -> Result<(), Refusal> {
        let failed = || Refusal::query("The database can't be written out and read in again.");
        let mut reads = self.command("pg_dump", address);
        reads
            .args(["--no-password", "--no-publications", "--no-subscriptions"])
            .args(["--no-comments", "--dbname", &named(&address.name)])
            .arg(format!("--lock-wait-timeout={}", most.as_millis()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut reads = reads.spawn().map_err(|_| failed())?;
        let text = reads.stdout.take().ok_or_else(failed)?;
        let text: Stdio = text.try_into().map_err(|_| failed())?;
        let mut writes = self.command("psql", address);
        writes
            .args(["--no-password", "--no-psqlrc", "--quiet"])
            .args(["--single-transaction", "--set", "ON_ERROR_STOP=1"])
            .args(["--dbname", &named(to)])
            .stdin(text)
            .stdout(Stdio::null());
        let mut writes = writes.spawn().map_err(|_| failed())?;
        let (read, written) = tokio::join!(reads.wait(), writes.wait());
        let went_well = |ended: std::io::Result<std::process::ExitStatus>| {
            ended.is_ok_and(|status| status.success())
        };
        (went_well(read) && went_well(written))
            .then_some(())
            .ok_or_else(failed)
    }
}

fn named(name: &str) -> String {
    format!(
        "dbname='{}'",
        name.replace('\\', "\\\\").replace('\'', "\\'")
    )
}

#[cfg(test)]
#[path = "../../tests/inside/server_tools.rs"]
mod tests;
