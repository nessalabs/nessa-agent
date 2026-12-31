use super::programs::{Programs, Run};
use crate::Refusal;
use nessa_databases_core::{Address, Place};
use std::path::{Path, PathBuf};
use std::time::Duration;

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
    programs: &impl Programs,
    address: &Address,
    to: &str,
    version: i64,
    most: Duration,
) -> Result<(), Refusal> {
    let mut all = local(programs, version).await;
    let newer = all.split_off(all.iter().take_while(|(of, _)| *of == version).count());
    let same = all.into_iter().map(|(_, folder)| Tools::Local(folder));
    let newer = newer.into_iter().map(|(_, folder)| Tools::Local(folder));
    let docker = DOCKERS.iter().map(Path::new);
    let container = match docker.into_iter().find(|path| programs.is_there(path)) {
        Some(docker) => container(programs, address, docker).await,
        None => None,
    };
    let tools = same.chain(container).chain(newer).next();
    let tools = tools.ok_or(Refusal::NoProgram)?;
    let (reads, writes) = tools.carry(address, to, most);
    programs
        .pipes(reads, writes)
        .await
        .then_some(())
        .ok_or_else(|| Refusal::query("The database can't be written out and read in again."))
}

async fn local(programs: &impl Programs, version: i64) -> Vec<(i64, PathBuf)> {
    let of_versions = FOLDERS_OF_VERSIONS.iter().flat_map(|(all, begins, ends)| {
        let names = programs.names_in(Path::new(all)).into_iter();
        let named = names.filter(move |name| name.starts_with(begins));
        named.map(move |name| Path::new(all).join(name).join(ends))
    });
    let mut found = Vec::new();
    for folder in FOLDERS.iter().map(PathBuf::from).chain(of_versions) {
        let program = folder.join("pg_dump");
        if !programs.is_there(&program) || !programs.is_there(&folder.join("psql")) {
            continue;
        }
        let said = programs.said(Run::new(program).arg("--version")).await;
        if let Some(of) = said.and_then(version_of).filter(|of| *of >= version) {
            found.push((of, folder));
        }
    }
    found.sort();
    found
}

fn version_of(said: String) -> Option<i64> {
    let version = said.split(") ").nth(1).unwrap_or(&said);
    let digits = version.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let ends = digits.find(|letter: char| !letter.is_ascii_digit());
    digits[..ends.unwrap_or(digits.len())].parse().ok()
}

async fn container(programs: &impl Programs, address: &Address, docker: &Path) -> Option<Tools> {
    if !matches!(address.place, Place::Localhost | Place::Loopback(_)) {
        return None;
    }
    let asks = Run::new(docker)
        .args(["ps", "--format", "{{.ID}}", "--filter"])
        .arg(format!("publish={}", address.port));
    let id = programs.said(asks.at_home()).await?;
    let id = id.lines().next()?.trim().to_owned();
    (!id.is_empty()).then_some(Tools::Container {
        docker: docker.to_owned(),
        id,
    })
}

impl Tools {
    fn runs(&self, program: &str, address: &Address) -> Run {
        let run = match self {
            Self::Local(folder) => Run::new(folder.join(program))
                .env("PGHOST", address.place.host())
                .env("PGPORT", address.port.to_string()),
            Self::Container { docker, id } => Run::new(docker)
                .at_home()
                .args(["exec", "-i", "-e", "PGPASSWORD", "-e", "PGUSER"])
                .args([id, program]),
        };
        let run = run
            .env("PGPASSWORD", address.password.as_deref().unwrap_or(""))
            .env("PGCONNECT_TIMEOUT", "3");
        match &address.user {
            Some(user) => run.env("PGUSER", user),
            None => run,
        }
    }

    fn carry(&self, address: &Address, to: &str, most: Duration) -> (Run, Run) {
        let reads = self
            .runs("pg_dump", address)
            .args(["--no-password", "--no-publications", "--no-subscriptions"])
            .args(["--no-comments", "--dbname", &named(&address.name)])
            .arg(format!("--lock-wait-timeout={}", most.as_millis()));
        let writes = self
            .runs("psql", address)
            .args(["--no-password", "--no-psqlrc", "--quiet"])
            .args(["--single-transaction", "--set", "ON_ERROR_STOP=1"])
            .args(["--dbname", &named(to)]);
        (reads, writes)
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
