use std::path::PathBuf;

use nessa_protocol::sandbox_runner_cli as contract;

use crate::domain::paths::RunnerPaths;

pub const EXIT_TOO_LARGE: i32 = contract::EXIT_TOO_LARGE as i32;
pub const EXIT_BUSY: i32 = contract::EXIT_BUSY as i32;
pub const EXIT_RESTORE_FAILED: i32 = contract::EXIT_RESTORE_FAILED as i32;
pub const EXIT_USAGE: i32 = contract::EXIT_USAGE as i32;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArchiveTarget {
    Upload(String),
    File(PathBuf),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Run {
        paths: RunnerPaths,
    },
    Archive {
        paths: RunnerPaths,
        max_bytes: u64,
        target: ArchiveTarget,
    },
    Digest {
        paths: RunnerPaths,
    },
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter().peekable();
    let verb = match arguments.peek().map(String::as_str) {
        Some(contract::RUN | contract::ARCHIVE | contract::DIGEST) => arguments.next(),
        _ => None,
    };
    let mut root = None;
    let mut max_bytes = None;
    let mut upload = None;
    let mut out = None;
    while let Some(flag) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            contract::ROOT_FLAG => root = Some(PathBuf::from(value()?)),
            contract::MAX_BYTES_FLAG => {
                max_bytes = Some(
                    value()?
                        .parse::<u64>()
                        .map_err(|_| "--max-bytes takes a whole number".to_owned())?,
                )
            }
            contract::UPLOAD_FLAG => upload = Some(value()?),
            contract::OUT_FLAG => out = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let paths = root.map_or_else(RunnerPaths::system, RunnerPaths::under);
    match verb.as_deref() {
        None | Some(contract::RUN) => Ok(Command::Run { paths }),
        Some(contract::DIGEST) => Ok(Command::Digest { paths }),
        Some(_) => {
            let max_bytes = max_bytes.ok_or("archive needs --max-bytes")?;
            let target = match (upload, out) {
                (Some(url), None) => ArchiveTarget::Upload(url),
                (None, Some(file)) => ArchiveTarget::File(file),
                _ => return Err("archive needs exactly one of --upload and --out".to_owned()),
            };
            Ok(Command::Archive {
                paths,
                max_bytes,
                target,
            })
        }
    }
}
