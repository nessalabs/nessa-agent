use nessa_catalog::domain::{AgentRuntimeRules, Band, CliVersion, Platform};
use nessa_types::agents::runtimes::{
    AgentRuntimeStatus, InvalidReason, RuntimeNote, RuntimeState, RuntimeUpdateState, UpdateTrouble,
};
use nessa_types::agents::AgentId;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CandidateRank {
    Pin,
    LoginPath,
    ProcessPath,
    Fallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub device: u64,
    pub inode: u64,
    pub length: u64,
    pub modified_nanoseconds: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probed {
    Absent,
    Invalid(InvalidReason),
    Verified {
        executable: PathBuf,
        identity: FileIdentity,
        version: CliVersion,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbedCandidate {
    pub rank: CandidateRank,
    pub path: PathBuf,
    pub probed: Probed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureView {
    InFlight,
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    InBand,
    AboveTested,
    Below,
    Blocked,
    AboveEnforced,
}

impl Fit {
    pub fn of(band: &Band, version: &CliVersion) -> Self {
        if band.blocked_cli_versions.contains(version) {
            Self::Blocked
        } else if version < &band.min_cli_version {
            Self::Below
        } else if version > &band.max_tested_cli_version {
            if band.enforce_max_tested {
                Self::AboveEnforced
            } else {
                Self::AboveTested
            }
        } else {
            Self::InBand
        }
    }

    pub fn runs(self) -> bool {
        matches!(self, Self::InBand | Self::AboveTested)
    }

    pub fn state(self) -> RuntimeState {
        match self {
            Self::InBand | Self::AboveTested => RuntimeState::Ready,
            Self::Below => RuntimeState::Outdated,
            Self::Blocked | Self::AboveEnforced => RuntimeState::Blocked,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub state: RuntimeState,
    pub provisional: bool,
    pub chosen: Option<usize>,
    pub newer: Option<usize>,
    pub invalid_reason: Option<InvalidReason>,
}

impl Decision {
    fn of(state: RuntimeState) -> Self {
        Self {
            state,
            provisional: false,
            chosen: None,
            newer: None,
            invalid_reason: None,
        }
    }

    fn invalid(reason: InvalidReason, chosen: Option<usize>) -> Self {
        Self {
            invalid_reason: Some(reason),
            chosen,
            ..Self::of(RuntimeState::Invalid)
        }
    }

    pub fn admits(&self) -> bool {
        self.state == RuntimeState::Ready && !self.provisional
    }
}

pub fn decide(
    candidates: &[ProbedCandidate],
    pinned: bool,
    capture: CaptureView,
    band: Option<&Band>,
) -> Decision {
    let settled = settled(candidates, pinned, capture, band);
    if capture != CaptureView::InFlight {
        return settled;
    }
    if settled.state == RuntimeState::Ready {
        Decision {
            provisional: true,
            ..settled
        }
    } else {
        Decision::of(RuntimeState::Resolving)
    }
}

fn settled(
    candidates: &[ProbedCandidate],
    pinned: bool,
    capture: CaptureView,
    band: Option<&Band>,
) -> Decision {
    if pinned {
        let Some((index, pin)) = candidates
            .iter()
            .enumerate()
            .find(|(_, candidate)| candidate.rank == CandidateRank::Pin)
        else {
            return Decision::invalid(InvalidReason::PinnedMissing, None);
        };
        return match &pin.probed {
            Probed::Absent => Decision::invalid(InvalidReason::PinnedMissing, Some(index)),
            Probed::Invalid(reason) => Decision::invalid(*reason, Some(index)),
            Probed::Verified { version, .. } => fitted(band, version, Some(index)),
        };
    }
    let mut present = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| candidate.probed != Probed::Absent)
        .peekable();
    let Some(&(first_index, first)) = present.peek() else {
        return Decision::of(if capture == CaptureView::Failed {
            RuntimeState::Unresolved
        } else {
            RuntimeState::Missing
        });
    };
    let Some((index, version)) = candidates
        .iter()
        .enumerate()
        .find_map(|(index, candidate)| verified_version(candidate).map(|version| (index, version)))
    else {
        let reason = match &first.probed {
            Probed::Invalid(reason) => *reason,
            Probed::Absent | Probed::Verified { .. } => InvalidReason::VersionUnreadable,
        };
        return Decision::invalid(reason, Some(first_index));
    };
    let decision = fitted(band, version, Some(index));
    if decision.state == RuntimeState::Ready {
        return decision;
    }
    let newer = band.and_then(|band| {
        candidates
            .iter()
            .enumerate()
            .skip(index + 1)
            .find(|(_, candidate)| {
                verified_version(candidate)
                    .is_some_and(|later| later > version && Fit::of(band, later).runs())
            })
            .map(|(later, _)| later)
    });
    match newer {
        Some(newer) => Decision {
            newer: Some(newer),
            chosen: Some(index),
            ..Decision::of(RuntimeState::Shadowed)
        },
        None => decision,
    }
}

fn fitted(band: Option<&Band>, version: &CliVersion, chosen: Option<usize>) -> Decision {
    let state = band.map_or(RuntimeState::Blocked, |band| Fit::of(band, version).state());
    Decision {
        chosen,
        ..Decision::of(state)
    }
}

fn verified_version(candidate: &ProbedCandidate) -> Option<&CliVersion> {
    match &candidate.probed {
        Probed::Verified { version, .. } => Some(version),
        Probed::Absent | Probed::Invalid(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatePlan {
    pub program: PathBuf,
    pub identity: FileIdentity,
    pub version: CliVersion,
    pub arguments: Vec<String>,
}

pub fn update_plan(
    candidates: &[ProbedCandidate],
    decision: &Decision,
    rules: &AgentRuntimeRules,
    band: &Band,
) -> Option<UpdatePlan> {
    let updatable = matches!(
        decision.state,
        RuntimeState::Ready | RuntimeState::Outdated | RuntimeState::Blocked
    );
    if decision.provisional || !updatable {
        return None;
    }
    let chosen = candidates.get(decision.chosen?)?;
    let Probed::Verified {
        identity, version, ..
    } = &chosen.probed
    else {
        return None;
    };
    Some(UpdatePlan {
        program: chosen.path.clone(),
        identity: *identity,
        version: version.clone(),
        arguments: rules.update_arguments(band, Some(version))?,
    })
}

fn update_command(
    rules: &AgentRuntimeRules,
    band: &Band,
    version: Option<&CliVersion>,
) -> Option<String> {
    let arguments = rules.update_arguments(band, version)?;
    let name = rules.detection.names.first()?;
    Some(format!("{name} {}", arguments.join(" ")))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateMark {
    #[default]
    None,
    Running,
    Trouble(UpdateTrouble),
}

impl UpdateMark {
    pub fn after_another_look(self) -> Self {
        match self {
            Self::Running => self,
            Self::None | Self::Trouble(_) => Self::None,
        }
    }

    pub fn shown(self, possible: bool) -> Option<RuntimeUpdateState> {
        match self {
            Self::Running => Some(RuntimeUpdateState::Running),
            Self::None | Self::Trouble(_) => possible.then_some(RuntimeUpdateState::Possible),
        }
    }

    pub fn trouble(self) -> Option<UpdateTrouble> {
        match self {
            Self::Trouble(trouble) => Some(trouble),
            Self::None | Self::Running => None,
        }
    }
}

pub struct StatusInputs<'a> {
    pub agent: AgentId,
    pub generation: u64,
    pub candidates: &'a [ProbedCandidate],
    pub decision: &'a Decision,
    pub rules: Option<&'a AgentRuntimeRules>,
    pub band: Option<&'a Band>,
    pub platform: Platform,
    pub pinned: bool,
    pub notes: &'a [RuntimeNote],
    pub can_update: bool,
    pub mark: UpdateMark,
}

pub fn status(inputs: StatusInputs<'_>) -> AgentRuntimeStatus {
    let StatusInputs {
        agent,
        generation,
        candidates,
        decision,
        rules,
        band,
        platform,
        pinned,
        notes,
        can_update,
        mark,
    } = inputs;
    let chosen = decision.chosen.and_then(|index| candidates.get(index));
    let shown = |candidate: &ProbedCandidate| candidate.path.display().to_string();
    let version = chosen.and_then(verified_version);
    AgentRuntimeStatus {
        agent,
        state: decision.state,
        provisional: decision.provisional,
        pinned,
        path: chosen.map(shown),
        version: version.map(ToString::to_string),
        required: band.map(|band| band.min_cli_version.to_string()),
        newer_path: decision
            .newer
            .and_then(|index| candidates.get(index))
            .map(shown),
        invalid_reason: decision.invalid_reason,
        install_command: rules.map(|rules| rules.display.install_command.on(platform).to_owned()),
        update_command: rules
            .zip(band)
            .and_then(|(rules, band)| update_command(rules, band, version)),
        update: mark.shown(can_update),
        update_trouble: mark.trouble(),
        notes: notes.to_vec(),
        generation,
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/runtime_resolution.rs"]
mod tests;
