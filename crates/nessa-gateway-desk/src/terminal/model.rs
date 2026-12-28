use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_TERMINALS_PER_OWNER: usize = 32;
pub const MAX_VIEWS_PER_TERMINAL: usize = 16;
pub const CONNECTION_QUEUE: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TerminalOwner {
    pub organization: String,
    pub principal: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSize {
    pub cols: u16,
    pub rows: u16,
}

impl GridSize {
    pub fn new(cols: u64, rows: u64) -> Option<Self> {
        let cols = u16::try_from(cols)
            .ok()
            .filter(|c| (2..=1000).contains(c))?;
        let rows = u16::try_from(rows)
            .ok()
            .filter(|r| (1..=1000).contains(r))?;
        (u32::from(cols) * u32::from(rows) <= 1_048_576).then_some(Self { cols, rows })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerminalKind {
    Shell,
    Run { command: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionIdentity {
    pub organization: String,
    pub principal: String,
    pub request_id: String,
    pub title: String,
    pub channel_id: Option<String>,
    pub conversation_id: Option<String>,
    pub runs_on: String,
    pub started_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartSpec {
    pub folder: PathBuf,
    pub shell: PathBuf,
    pub kind: TerminalKind,
    pub size: GridSize,
    pub resume_token: Option<String>,
    pub resume: Option<ResumeStart>,
    #[serde(default)]
    pub identity: Option<SessionIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeStart {
    pub argv: Vec<String>,
    pub cwd: PathBuf,
}

impl ResumeStart {
    pub fn shell_arguments(&self, shell: &std::path::Path) -> Option<Vec<String>> {
        let program = self.argv.first()?;
        if self.argv.len() > 122 {
            return None;
        }
        if program.is_empty() || program.contains('=') || program.starts_with('-') {
            return None;
        }
        let name = shell.file_name()?.to_str()?;
        if !RESUMABLE_SHELLS.contains(&name) {
            return None;
        }
        let script = r#"shell=$1; shift; printf '\033[2m%s\033[0m\n' 'Resumed after Nessa restarted'; /usr/bin/env -- "$@"; exec "$shell" -l"#;
        let mut arguments = vec![
            "-l".to_owned(),
            "-i".to_owned(),
            "-c".to_owned(),
            script.to_owned(),
            "nessa-resume".to_owned(),
            shell.to_string_lossy().into_owned(),
        ];
        arguments.extend(self.argv.iter().cloned());
        Some(arguments)
    }
}

const RESUMABLE_SHELLS: [&str; 10] = [
    "sh", "bash", "zsh", "dash", "ksh", "ksh93", "mksh", "oksh", "yash", "ash",
];

#[derive(Clone, Debug)]
pub struct Reopened {
    pub id: String,
    pub title: String,
    pub start: ResumeStart,
    pub saved: crate::terminal::SavedRecord,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalEntry {
    pub id: String,
    pub request_id: String,
    pub title: String,
    pub kind: TerminalKind,
    pub channel_id: Option<String>,
    pub conversation_id: Option<String>,
    pub folder: String,
    pub shell: String,
    pub runs_on: String,
    pub started_at_ms: u64,
    pub ended: Option<TerminalEnd>,
    pub program_status: Option<StampedProgramStatus>,
    pub resume_command: Option<String>,
    pub resumed_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StampedProgramStatus {
    pub status: super::ProgramStatus,
    pub updated_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalEnd {
    pub status: Option<i32>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalError {
    Unavailable,
    NotFound,
    Limit,
    Invalid,
    Spawn(String),
    StartUnsure(String),
    Storage(String),
    Refused,
    Closing,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalSignal {
    Output {
        terminal_id: String,
        view_id: String,
        message: String,
    },
    Listed,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ViewKey {
    pub connection: u64,
    pub view: String,
}

pub enum EngineCommand {
    Attach {
        key: ViewKey,
        out: super::ViewSender,
    },
    Detach {
        key: ViewKey,
    },
    Input(Vec<u8>),
    Resize(GridSize),
    History {
        key: ViewKey,
        start: u64,
        count: u16,
    },
    Close,
    #[cfg(test)]
    Fault,
    #[cfg(test)]
    Fail,
}
