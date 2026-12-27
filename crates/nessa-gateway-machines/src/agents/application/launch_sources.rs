use nessa_protocol::agents::MAX_EXECUTABLE_PATH_BYTES;
use nessa_types::agents::{vendors, AgentId};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaunchSourceChoice {
    Default,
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
    pub fn offered_for(self, agent: AgentId) -> bool {
        match self {
            Self::Default => true,
            Self::Mock => {
                vendors::compiled(agent).is_some_and(|descriptor| descriptor.mock_command.is_some())
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchSourceSelection {
    mocked: BTreeSet<AgentId>,
    pins: BTreeMap<AgentId, ExecutablePin>,
}

impl LaunchSourceSelection {
    pub fn get(&self, agent: AgentId) -> LaunchSourceChoice {
        if self.mocked.contains(&agent) {
            LaunchSourceChoice::Mock
        } else {
            LaunchSourceChoice::Default
        }
    }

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

    pub fn choices(&self) -> impl Iterator<Item = (AgentId, LaunchSourceChoice)> + '_ {
        let stored: Vec<AgentId> = self
            .mocked
            .iter()
            .copied()
            .filter(|agent| vendors::compiled(*agent).is_none())
            .collect();
        vendors::ids()
            .chain(stored)
            .map(|agent| (agent, self.get(agent)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartedSource {
    Default,
    Mock,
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

    pub fn agrees_with(self, choice: LaunchSourceChoice) -> bool {
        self == Self::at_start(choice, self == Self::Mock)
    }

    pub fn at_start(choice: LaunchSourceChoice, mock_found: bool) -> Self {
        match (choice, mock_found) {
            (LaunchSourceChoice::Default, _) => Self::Default,
            (LaunchSourceChoice::Mock, true) => Self::Mock,
            (LaunchSourceChoice::Mock, false) => Self::MockMissing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourcePhase {
    Requested,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceChange {
    pub agent: AgentId,
    pub setting: LaunchSourceSetting,
    pub asked: Option<String>,
    pub request_id: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub caller_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceEvidence {
    pub change: LaunchSourceChange,
    pub phase: LaunchSourcePhase,
    pub before: LaunchSourceSetting,
    pub after: Option<LaunchSourceSetting>,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSourceRestart {
    pub request_id: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub caller_kind: String,
    pub owed: Vec<(AgentId, StartedSource, LaunchSourceChoice)>,
}

impl LaunchSourceSelection {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchSourceRestartPhase {
    Requested,
    Exec,
    ExecFailed,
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

pub trait LaunchSourceAudit: Send + Sync {
    fn requested(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed>;
    fn finished(&self, change: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed>;
    fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed>;
    fn record_restart(
        &self,
        restart: &LaunchSourceRestart,
        phase: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceAuditFailed>;
}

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
                        assert_eq!(!selection.owed(started).is_empty(), owed);
                        assert!(selection.owed([]).is_empty());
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
