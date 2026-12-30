use std::path::PathBuf;

pub const MOST_COMMANDS: usize = 8;
pub const LONGEST_COMMAND: usize = 1_000;

const KINDS: &[&[(&str, &str)]] = &[
    &[
        ("pnpm-lock.yaml", "pnpm install --frozen-lockfile"),
        ("package-lock.json", "npm ci"),
        ("npm-shrinkwrap.json", "npm ci"),
        ("yarn.lock", "yarn install --frozen-lockfile"),
        ("bun.lock", "bun install --frozen-lockfile"),
        ("bun.lockb", "bun install --frozen-lockfile"),
    ],
    &[
        ("uv.lock", "uv sync --frozen"),
        ("poetry.lock", "poetry install"),
        ("Pipfile.lock", "pipenv sync"),
    ],
    &[("Gemfile.lock", "bundle install")],
    &[("composer.lock", "composer install")],
];
const NEWER_YARN: (&str, &str) = (".yarnrc.yml", "yarn install --immutable");

pub fn files_that_say() -> impl Iterator<Item = &'static str> {
    let locks = KINDS
        .iter()
        .flat_map(|kind| kind.iter().map(|(file, _)| *file));
    locks.chain([NEWER_YARN.0])
}

pub fn commands_for(files: &[&str]) -> Vec<String> {
    let of_kind = |kind: &&[(&str, &'static str)]| {
        let mut commands: Vec<_> = kind
            .iter()
            .filter(|(file, _)| files.contains(file))
            .map(|(_, command)| *command)
            .collect();
        commands.dedup();
        match commands[..] {
            ["yarn install --frozen-lockfile"] if files.contains(&NEWER_YARN.0) => {
                Some(NEWER_YARN.1.to_owned())
            }
            [command] => Some(command.to_owned()),
            _ => None,
        }
    };
    KINDS.iter().filter_map(of_kind).collect()
}

pub fn can_be_commands(commands: &[String]) -> bool {
    let is_one = |command: &String| {
        !command.trim().is_empty()
            && command.len() <= LONGEST_COMMAND
            && !command.contains(['\0', '\n', '\r'])
    };
    (1..=MOST_COMMANDS).contains(&commands.len()) && commands.iter().all(is_one)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupAnswer {
    pub folder: PathBuf,
    pub commands: Vec<String>,
    pub others: Vec<Vec<String>>,
    pub is_on: bool,
    pub is_own: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub chat: String,
    pub folder: PathBuf,
    pub commands: Vec<String>,
    pub stands: SetupStands,
    pub is_noted: bool,
    pub is_closed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupStands {
    Running { at: usize },
    Done,
    Failed(SetupFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupFailure {
    pub at: usize,
    pub cause: SetupCause,
    pub said: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupCause {
    ToolMissing,
    LockFileOld,
    NoNetwork,
    DiskFull,
    TookTooLong,
    NessaStopped,
    Unknown,
}

const COMMAND_NOT_FOUND: i32 = 127;
const SAYS: &[(SetupCause, &[&str])] = &[
    (
        SetupCause::DiskFull,
        &["ENOSPC", "No space left on device", "ERR_PNPM_ENOSPC"],
    ),
    (
        SetupCause::LockFileOld,
        &[
            "ERR_PNPM_OUTDATED_LOCKFILE",
            "can only install packages when your package.json and package-lock.json",
            "Your lockfile needs to be updated",
            "The lockfile would have been modified by this install",
            "lockfile had changes, but lockfile is frozen",
        ],
    ),
    (
        SetupCause::NoNetwork,
        &[
            "ENOTFOUND",
            "EAI_AGAIN",
            "ENETUNREACH",
            "Could not resolve host",
            "Temporary failure in name resolution",
        ],
    ),
];

const NOT_FOUND: &[&str] = &[": command not found", ": not found"];

fn is_missing(tool: &str, said: &str) -> bool {
    said.lines().any(|line| {
        let missing = NOT_FOUND
            .iter()
            .find_map(|words| line.trim_end().strip_suffix(words));
        missing.is_some_and(|before| before.rsplit(": ").next() == Some(tool))
    })
}

pub fn cause_of(command: &str, exit_code: Option<i32>, said: &str) -> SetupCause {
    let tool = command.split_whitespace().next().unwrap_or_default();
    if exit_code == Some(COMMAND_NOT_FOUND) && is_missing(tool, said) {
        return SetupCause::ToolMissing;
    }
    let known = SAYS
        .iter()
        .find(|(_, words)| words.iter().any(|word| said.contains(word)));
    known.map_or(SetupCause::Unknown, |(cause, _)| *cause)
}
