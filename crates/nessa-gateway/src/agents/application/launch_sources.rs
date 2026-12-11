//! Which program each agent starts from: its own, or its mock.
//!
//! ```text
//! config.json "mock" ──seeds once──▶ launch-sources.json ──read at start──▶ provider build
//!                 agents.setLaunchSource ──writes──┘        (applies after a restart)
//! ```
//!
//! The stored choice is the only authority on whether an agent runs its
//! mock. A gateway reads it once, when it builds its providers, so a change
//! applies from the next start; `agents.list` shows both the source the
//! running gateway started with and the choice stored now.

use nessa_protocol::agents::MAX_EXECUTABLE_PATH_BYTES;
use nessa_types::agents::{vendors, AgentId, AgentRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExecutablePin(PathBuf);

impl ExecutablePin {
    pub fn new(path: &Path) -> Option<Self> {
        let text = path.to_str()?;
        (!text.is_empty()
            && text.len() <= MAX_EXECUTABLE_PATH_BYTES
            && text.starts_with('/')
            && !text.chars().any(char::is_control))
        .then(|| Self(path.to_owned()))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        self.0.to_str().expect("a pin is UTF-8")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LaunchSourceSetting {
    Source(LaunchSourceChoice),
    Pin(Option<ExecutablePin>),
}

impl LaunchSourceSetting {
    pub fn current(&self, selection: &LaunchSourceSelection, agent: AgentId) -> Self {
        match self {
            Self::Source(_) => Self::Source(selection.get(agent)),
            Self::Pin(_) => Self::Pin(selection.pin(agent).cloned()),
        }
    }
}

impl From<LaunchSourceChoice> for LaunchSourceSetting {
    fn from(choice: LaunchSourceChoice) -> Self {
        Self::Source(choice)
    }
}

/// The program a person chose for an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaunchSourceChoice {
    /// The agent's own program, however Nessa finds it.
    Default,
    /// The agent's mock, its descriptor's `mock_command`.
    Mock,
}

impl LaunchSourceChoice {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "default" => Some(Self::Default),
            "mock" => Some(Self::Mock),
            _ => None,
        }
    }
    /// Whether `agent` can be given this choice: every agent can run its own
    /// program, and only an agent with a mock can run its mock.
    pub fn offered_for(self, agent: AgentId) -> bool {
        match self {
            Self::Default => true,
            Self::Mock => {
                vendors::compiled(agent).is_some_and(|descriptor| descriptor.mock_command.is_some())
            }
        }
    }
}

/// The stored choice for every agent; an agent not named runs its own program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchSourceSelection {
    mocked: BTreeSet<AgentId>,
    pins: BTreeMap<AgentId, ExecutablePin>,
}

impl LaunchSourceSelection {
    /// The choice for `agent`.
    pub fn get(&self, agent: AgentId) -> LaunchSourceChoice {
        if self.mocked.contains(&agent) {
            LaunchSourceChoice::Mock
        } else {
            LaunchSourceChoice::Default
        }
    }

    /// This selection with `agent` set to `choice`, or nothing when the agent
    /// is not offered that choice.
    pub fn with(&self, agent: AgentId, choice: LaunchSourceChoice) -> Option<Self> {
        choice
            .offered_for(agent)
            .then(|| self.with_stored(agent, choice))
    }

    pub fn with_stored(&self, agent: AgentId, choice: LaunchSourceChoice) -> Self {
        let mut next = self.clone();
        if choice == LaunchSourceChoice::Mock {
            next.mocked.insert(agent);
        } else {
            next.mocked.remove(&agent);
        }
        next
    }

    pub fn pin(&self, agent: AgentId) -> Option<&ExecutablePin> {
        self.pins.get(&agent)
    }
    pub fn with_pin(&self, agent: AgentId, pin: Option<ExecutablePin>) -> Self {
        let mut next = self.clone();
        match pin {
            Some(pin) => next.pins.insert(agent, pin),
            None => next.pins.remove(&agent),
        };
        next
    }
    pub fn with_setting(&self, agent: AgentId, setting: &LaunchSourceSetting) -> Option<Self> {
        match setting {
            LaunchSourceSetting::Source(choice) => self.with(agent, *choice),
            LaunchSourceSetting::Pin(pin) => Some(self.with_pin(agent, pin.clone())),
        }
    }
    pub fn pins(&self) -> impl Iterator<Item = (AgentId, &ExecutablePin)> + '_ {
        self.pins.iter().map(|(agent, pin)| (*agent, pin))
    }

    /// Whether some agent this run started from another source than the
    /// one stored now: the next start would build it differently.
    pub fn owes_restart(
        &self,
        started: impl IntoIterator<Item = (AgentId, StartedSource)>,
    ) -> bool {
        !self.owed(started).is_empty()
    }

    pub fn choices(&self) -> impl Iterator<Item = (AgentId, LaunchSourceChoice)> + '_ {
        let compiled = AgentRegistry::compiled();
        let stored: Vec<AgentId> = self
            .mocked
            .iter()
            .copied()
            .filter(|agent| compiled.get(*agent).is_none())
            .collect();
        compiled
            .ids()
            .collect::<Vec<_>>()
            .into_iter()
            .chain(stored)
            .map(|agent| (agent, self.get(agent)))
    }
}

/// The source an agent's providers were built from at this gateway's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartedSource {
    /// Its own program.
    Default,
    /// Its mock.
    Mock,
    /// The mock was chosen, but its command was not on the agent's search
    /// path at start; the agent is refused, never started on its own program.
    MockMissing,
}

impl StartedSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
            Self::MockMissing => "mockMissing",
        }
    }

    /// Whether a start could have made this of `choice`: a missing mock was
    /// still started from the mock choice, so it owes no restart.
    pub fn agrees_with(self, choice: LaunchSourceChoice) -> bool {
        self == Self::at_start(choice, self == Self::Mock)
    }

    /// What a start makes of a stored `choice`, given whether the mock's
    /// command was found.
    pub fn at_start(choice: LaunchSourceChoice, mock_found: bool) -> Self {
        match (choice, mock_found) {
            (LaunchSourceChoice::Default, _) => Self::Default,
            (LaunchSourceChoice::Mock, true) => Self::Mock,
            (LaunchSourceChoice::Mock, false) => Self::MockMissing,
        }
    }
}

/// Requested before the stored choice moves, outcome once it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourcePhase {
    /// Written before the file is touched: names the caller, the choice in
    /// effect, and the choice asked for.
    Requested,
    /// Written once the stored choice is the one asked for.
    Outcome,
}

impl LaunchSourcePhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Outcome => "outcome",
        }
    }
}

/// One `agents.setLaunchSource` command, with who sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceChange {
    /// The agent to change.
    pub agent: AgentId,
    /// The choice asked for.
    pub setting: LaunchSourceSetting,
    pub asked: Option<String>,
    /// Stable id for this command. A retry reuses it.
    pub request_id: String,
    /// Organization of the caller.
    pub organization_id: String,
    /// Principal of the caller.
    pub principal_id: String,
    /// Credential id of the caller. This is the surface.
    pub surface_id: String,
    /// `person`, `agent`, `integration`, `gateway`, or `unknown`.
    pub caller_kind: String,
}

/// One audit record of a launch source change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceEvidence {
    pub change: LaunchSourceChange,
    pub phase: LaunchSourcePhase,
    /// The stored choice before this command.
    pub before: LaunchSourceSetting,
    /// The stored choice when the outcome record is written.
    pub after: Option<LaunchSourceSetting>,
    /// The stored revision when the command's requested record was written.
    /// Each change moves it by one, so a retry can tell whether anything
    /// else changed the stored choice since its first attempt.
    pub revision: u64,
}

impl LaunchSourceChange {
    pub fn evidence(
        &self,
        phase: LaunchSourcePhase,
        before: LaunchSourceSetting,
        after: Option<LaunchSourceSetting>,
        revision: u64,
    ) -> LaunchSourceEvidence {
        LaunchSourceEvidence {
            change: self.clone(),
            phase,
            before,
            after,
            revision,
        }
    }
}

/// Who asked for a gateway restart onto the stored launch sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceRestart {
    /// Stable id for this command. A retry reuses it.
    pub request_id: String,
    /// Organization of the caller.
    pub organization_id: String,
    /// Principal of the caller.
    pub principal_id: String,
    /// Credential id of the caller. This is the surface.
    pub surface_id: String,
    /// `person`, `agent`, `integration`, `gateway`, or `unknown`.
    pub caller_kind: String,
    /// Each agent whose started source disagrees with its stored choice.
    pub owed: Vec<(AgentId, StartedSource, LaunchSourceChoice)>,
}

impl LaunchSourceSelection {
    /// The agents among `started` that a restart would build differently.
    pub fn owed(
        &self,
        started: impl IntoIterator<Item = (AgentId, StartedSource)>,
    ) -> Vec<(AgentId, StartedSource, LaunchSourceChoice)> {
        started
            .into_iter()
            .filter(|(agent, source)| !source.agrees_with(self.get(*agent)))
            .map(|(agent, source)| (agent, source, self.get(agent)))
            .collect()
    }
}

/// Where a restart onto the stored launch sources got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourceRestartPhase {
    /// Written before the restart is scheduled: no record, no restart.
    Requested,
    /// The drain finished and the process is replacing itself.
    Exec,
    /// The process could not replace itself; the run ends as a failure.
    ExecFailed,
    /// The run ended without starting again: a stop won, or the drain failed.
    Cancelled,
}

impl LaunchSourceRestartPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Exec => "exec",
            Self::ExecFailed => "execFailed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// The port a launch source change records through. A requested record that
/// is not written stops the change; an outcome record that is not written
/// fails the command, and the requested record still says who asked.
pub trait LaunchSourceAudit: Send + Sync {
    /// The requested record an earlier attempt of this command (same agent,
    /// principal and request id) wrote, if any. A retry keeps its before
    /// value; a reuse of the id for another choice is refused.
    fn requested(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed>;
    /// Whether this command already wrote its outcome record, made durable
    /// before it answers yes. A command with an outcome is finished: a retry
    /// of it changes nothing.
    fn finished(&self, change: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed>;
    /// Write one record. A record already written for this command must
    /// agree with it, or the write fails.
    fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed>;
    /// Write one record of a restart onto the stored launch sources.
    fn record_restart(
        &self,
        restart: &LaunchSourceRestart,
        phase: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceAuditFailed>;
}

/// The audit record was not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchSourceAuditFailed;

#[cfg(test)]
mod tests {
    use super::*;

    const CHOICES: [LaunchSourceChoice; 2] =
        [LaunchSourceChoice::Default, LaunchSourceChoice::Mock];

    const STARTED: [StartedSource; 3] = [
        StartedSource::Default,
        StartedSource::Mock,
        StartedSource::MockMissing,
    ];

    #[test]
    fn a_started_source_agrees_with_exactly_the_choice_a_start_makes_it_from() {
        for started in STARTED {
            for choice in CHOICES {
                let made = [true, false]
                    .into_iter()
                    .any(|found| StartedSource::at_start(choice, found) == started);
                assert_eq!(started.agrees_with(choice), made, "{started:?} {choice:?}");
            }
        }
    }

    #[test]
    fn a_restart_is_owed_only_when_one_started_agent_disagrees_with_its_choice() {
        let agents: Vec<AgentId> = nessa_types::agents::vendors::ids()
            .filter(|agent| LaunchSourceChoice::Mock.offered_for(*agent))
            .take(2)
            .collect();
        for first in CHOICES {
            for second in CHOICES {
                let selection = LaunchSourceSelection::default()
                    .with(agents[0], first)
                    .and_then(|selection| selection.with(agents[1], second))
                    .expect("both agents offer a mock");
                for one in STARTED {
                    for two in STARTED {
                        let started = [(agents[0], one), (agents[1], two)];
                        let owed = !one.agrees_with(first) || !two.agrees_with(second);
                        assert_eq!(selection.owes_restart(started), owed);
                        assert!(!selection.owes_restart([]));
                    }
                }
            }
        }
    }

    #[test]
    fn every_agent_has_its_own_program_and_only_agents_with_a_mock_have_a_mock() {
        for agent in nessa_types::agents::vendors::ids() {
            assert!(LaunchSourceChoice::Default.offered_for(agent));
            assert_eq!(
                LaunchSourceChoice::Mock.offered_for(agent),
                nessa_types::agents::vendors::compiled(agent)
                    .expect("compiled")
                    .mock_command
                    .is_some(),
                "{}",
                agent.name()
            );
        }
    }

    #[test]
    fn setting_one_agent_changes_only_that_agent_for_every_start_and_choice() {
        let mut selections = vec![LaunchSourceSelection::default()];
        for agent in nessa_types::agents::vendors::ids() {
            let mut next = Vec::new();
            for selection in &selections {
                for choice in CHOICES {
                    if let Some(changed) = selection.with(agent, choice) {
                        next.push(changed);
                    }
                }
            }
            selections.extend(next);
        }
        for selection in &selections {
            for agent in nessa_types::agents::vendors::ids() {
                for choice in CHOICES {
                    let Some(changed) = selection.with(agent, choice) else {
                        assert!(!choice.offered_for(agent));
                        assert_eq!(selection.get(agent), LaunchSourceChoice::Default);
                        continue;
                    };
                    assert_eq!(changed.get(agent), choice);
                    for other in nessa_types::agents::vendors::ids().filter(|other| *other != agent)
                    {
                        assert_eq!(changed.get(other), selection.get(other));
                    }
                }
            }
        }
    }

    #[test]
    fn a_start_never_runs_the_agents_own_program_when_its_mock_was_chosen() {
        for choice in CHOICES {
            for found in [false, true] {
                let started = StartedSource::at_start(choice, found);
                assert_eq!(
                    started == StartedSource::Default,
                    choice == LaunchSourceChoice::Default
                );
            }
        }
    }

    #[test]
    fn a_pin_is_absolute_bounded_utf8_without_nul() {
        assert!(ExecutablePin::new(Path::new("/usr/local/bin/claude")).is_some());
        assert!(ExecutablePin::new(Path::new("bin/claude")).is_none());
        assert!(ExecutablePin::new(Path::new("")).is_none());
        assert!(ExecutablePin::new(Path::new("/a\0b")).is_none());
        assert!(ExecutablePin::new(Path::new("/a\nb")).is_none());
        assert!(ExecutablePin::new(Path::new("/a\u{1b}b")).is_none());
        let longest = format!("/{}", "a".repeat(MAX_EXECUTABLE_PATH_BYTES - 1));
        assert!(ExecutablePin::new(Path::new(&longest)).is_some());
        assert!(ExecutablePin::new(Path::new(&format!("{longest}a"))).is_none());
    }

    #[test]
    fn a_pin_changes_only_its_agent_and_leaves_every_mock_choice() {
        let pin = ExecutablePin::new(Path::new("/opt/claude")).unwrap();
        let mocked = LaunchSourceSelection::default()
            .with(AgentId::CLAUDE, LaunchSourceChoice::Mock)
            .unwrap();
        let pinned = mocked.with_pin(AgentId::CLAUDE, Some(pin.clone()));
        assert_eq!(pinned.pin(AgentId::CLAUDE), Some(&pin));
        assert_eq!(pinned.get(AgentId::CLAUDE), LaunchSourceChoice::Mock);
        for other in nessa_types::agents::vendors::ids().filter(|other| *other != AgentId::CLAUDE) {
            assert_eq!(pinned.pin(other), None);
        }
        assert_eq!(pinned.with_pin(AgentId::CLAUDE, None), mocked);
        let unmocked = pinned
            .with_setting(AgentId::CLAUDE, &LaunchSourceChoice::Default.into())
            .unwrap();
        assert_eq!(unmocked.pin(AgentId::CLAUDE), Some(&pin));
    }

    #[test]
    fn names_round_trip() {
        for choice in CHOICES {
            assert_eq!(LaunchSourceChoice::named(choice.name()), Some(choice));
        }
        assert_eq!(LaunchSourceChoice::named("installed"), None);
    }
}
