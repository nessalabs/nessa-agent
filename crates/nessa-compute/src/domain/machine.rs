use std::{fmt, time::Duration};

use zeroize::Zeroizing;

use super::{AskMark, ComputeError, GroupName, MachineId, Refusal};

pub const MOST_INPUT_BYTES: usize = 8 * 1024 * 1024;
pub const MOST_OUTPUT_BYTES: usize = 1024 * 1024;
pub const LONGEST_COMMAND: Duration = Duration::from_secs(10 * 60);
const LONGEST_SCRIPT: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ComputeCloud {
    Boat,
    Modal,
    Lambda,
}

impl ComputeCloud {
    pub const ALL: [Self; 3] = [Self::Boat, Self::Modal, Self::Lambda];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|cloud| cloud.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Modal => "modal",
            Self::Lambda => "lambda",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MachineState {
    Starting,
    Ready,
    Stopping,
    Broken,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Machine {
    pub id: MachineId,
    pub group: GroupName,
    pub index: u16,
    pub shape: String,
    pub region: Option<String>,
    pub ask: AskMark,
    pub state: MachineState,
    pub until: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct MachineTags<'a> {
    pub group: &'a str,
    pub index: Option<&'a str>,
    pub ask: Option<&'a str>,
    pub until: Option<&'a str>,
}

impl MachineTags<'_> {
    fn whole(&self) -> Option<(GroupName, u16, AskMark, u64)> {
        Some((
            GroupName::parse(self.group).ok()?,
            self.index?.parse().ok()?,
            AskMark::parse(self.ask?).ok()?,
            self.until?.parse().ok()?,
        ))
    }

    pub fn machine(
        &self,
        id: MachineId,
        shape: &str,
        region: Option<&str>,
        state: MachineState,
    ) -> Machine {
        let (group, index, ask, until, state) = match self.whole() {
            Some((group, index, ask, until)) => (group, index, ask, until, state),
            None => (
                GroupName::parse(self.group).unwrap_or_else(|_| GroupName::unreadable()),
                u16::MAX,
                AskMark::unreadable(),
                0,
                match state {
                    MachineState::Stopping => state,
                    _ => MachineState::Broken,
                },
            ),
        };
        Machine {
            id,
            group,
            index,
            shape: shape.to_owned(),
            region: region.map(str::to_owned),
            ask,
            state,
            until,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MachineSpec {
    pub group: GroupName,
    pub index: u16,
    pub shape: String,
    pub region: Option<String>,
    pub image: Option<String>,
    pub ask: AskMark,
    pub time: Duration,
    pub until: u64,
    pub reachable_by_group: bool,
}

#[derive(Clone)]
pub struct Command {
    script: String,
    input: Zeroizing<Vec<u8>>,
    time: Duration,
}

impl Command {
    pub fn new(script: &str, input: Vec<u8>, time: Duration) -> Result<Self, ComputeError> {
        let input = Zeroizing::new(input);
        if script.len() > LONGEST_SCRIPT || input.len() > MOST_INPUT_BYTES {
            return Err(Refusal::TooLarge.into());
        }
        if script.contains('\0') {
            return Err(Refusal::Rejected("the script holds a zero byte".to_owned()).into());
        }
        if time.is_zero() || time > LONGEST_COMMAND {
            return Err(Refusal::Time.into());
        }
        Ok(Self {
            script: script.to_owned(),
            input,
            time,
        })
    }

    pub fn script(&self) -> &str {
        &self.script
    }

    pub fn input(&self) -> &[u8] {
        &self.input
    }

    pub fn time(&self) -> Duration {
        self.time
    }
}

impl fmt::Debug for Command {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Command")
            .field("script", &"<hidden>")
            .field("input_bytes", &self.input.len())
            .field("time", &self.time)
            .finish()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Kept {
    pub bytes: Vec<u8>,
    pub cut: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandEnd {
    pub code: i32,
    pub stdout: Kept,
    pub stderr: Kept,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_bounded_and_never_shows_what_it_carries() {
        let time = Duration::from_secs(1);
        let ok = Command::new("echo secret", b"token".to_vec(), LONGEST_COMMAND).unwrap();
        let shown = format!("{ok:?}");
        assert!(!shown.contains("secret") && !shown.contains("token"));
        assert!(Command::new(&"a".repeat(LONGEST_SCRIPT), vec![0; MOST_INPUT_BYTES], time).is_ok());
        let refused = |command: Result<Command, ComputeError>| command.unwrap_err();
        assert_eq!(
            refused(Command::new(&"a".repeat(LONGEST_SCRIPT + 1), vec![], time)),
            Refusal::TooLarge.into()
        );
        assert_eq!(
            refused(Command::new("a", vec![0; MOST_INPUT_BYTES + 1], time)),
            Refusal::TooLarge.into()
        );
        for time in [Duration::ZERO, LONGEST_COMMAND + Duration::from_millis(1)] {
            assert_eq!(
                refused(Command::new("a", vec![], time)),
                Refusal::Time.into()
            );
        }
        assert!(Command::new("a\0b", vec![], time).is_err());
    }
}
