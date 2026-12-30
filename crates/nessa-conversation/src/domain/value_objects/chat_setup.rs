#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupTrouble {
    ToolMissing,
    LockFileOld,
    NoNetwork,
    DiskFull,
    TookTooLong,
    NessaStopped,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupStands {
    Asks,
    Running {
        at: usize,
    },
    Done,
    Failed {
        at: usize,
        trouble: SetupTrouble,
        said: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatSetup {
    pub commands: Vec<String>,
    pub folder: Option<String>,
    pub is_closed: bool,
    pub stands: SetupStands,
}

pub const WAIT_FOR_SETUP: &str = "wait_for_setup";
const MOST_TOLD: usize = 1_500;
const MOST_NAMED: usize = 3;
const LONGEST_NAMED: usize = 300;

impl ChatSetup {
    pub fn told(&self) -> Option<String> {
        let all = self.listed();
        let there = self.folder.as_deref();
        let there = there.map_or_else(String::new, |folder| format!(" in `{folder}`"));
        match &self.stands {
            SetupStands::Asks => None,
            SetupStands::Running { .. } => Some(format!(
                "Nessa is getting this worktree ready. It runs {all}{there}. Don't run them yourself. When you need what they install, call `{WAIT_FOR_SETUP}` of the `nessa-background` server."
            )),
            SetupStands::Done => Some(format!("Nessa got this worktree ready: {all} went well{there}.")),
            SetupStands::Failed { at, trouble, said } => {
                let command = self.commands.get(*at).map_or_else(String::new, |one| named(one));
                let why = why(*trouble);
                let said = match the_end_of(said) {
                    "" => String::new(),
                    said => format!("\n\nThe end of what it said:\n{said}"),
                };
                Some(format!(
                    "Nessa could not get this worktree ready. {command} {why}{there}. Nothing after it ran.{said}"
                ))
            }
        }
    }

    fn listed(&self) -> String {
        let quoted = self.commands.iter().take(MOST_NAMED);
        let quoted: Vec<_> = quoted.map(|command| named(command)).collect();
        let more = match self.commands.len().saturating_sub(MOST_NAMED) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        format!("{}{more}", quoted.join(", then "))
    }
}

fn named(command: &str) -> String {
    match command.char_indices().nth(LONGEST_NAMED) {
        Some((end, _)) => format!("`{}…`", &command[..end]),
        None => format!("`{command}`"),
    }
}

fn why(trouble: SetupTrouble) -> &'static str {
    match trouble {
        SetupTrouble::ToolMissing => "names a tool that is not installed",
        SetupTrouble::LockFileOld => {
            "stopped because the lock file doesn't fit the packages the project asks for"
        }
        SetupTrouble::NoNetwork => "could not reach the network",
        SetupTrouble::DiskFull => "ran out of disk space",
        SetupTrouble::TookTooLong => "took too long and was stopped",
        SetupTrouble::NessaStopped => "was cut off because Nessa stopped",
        SetupTrouble::Unknown => "failed",
    }
}

fn the_end_of(said: &str) -> &str {
    let from = said.len().saturating_sub(MOST_TOLD);
    let from = (from..=said.len()).find(|at| said.is_char_boundary(*at));
    said[from.unwrap_or(said.len())..].trim()
}

#[cfg(test)]
#[path = "../../../tests/conversation/chat_setup.rs"]
mod tests;
