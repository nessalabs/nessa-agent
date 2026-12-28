//! The identities and words the catalog, the runtime resolver and the wire
//! share about each agent's program on the gateway's computer
//! (docs/state/services/gateway/agent-runtimes/).

use super::AgentId;

/// One catalog snapshot within one gateway process: grows with every publish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(u64);

impl SnapshotId {
    /// The id of the first snapshot a process publishes.
    pub const FIRST: Self = Self(1);

    /// The id the next publish takes.
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }

    /// The number the wire carries.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// The published revision of a catalog: a watermark against rollback only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CatalogRevision(u64);

impl CatalogRevision {
    /// A revision, refused when zero.
    pub fn new(revision: u64) -> Option<Self> {
        (revision > 0).then_some(Self(revision))
    }

    /// The number the wire carries.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Random identity of one gateway process start. Snapshot ids and generations
/// start again under a new epoch, so a client resets what it held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GatewayEpoch([u8; 16]);

impl GatewayEpoch {
    /// The epoch named by these random bytes.
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The 32 lowercase hexadecimal digits the wire carries.
    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// What the gateway knows about one agent's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeState {
    /// Still looking: the capture or a probe has not finished.
    Resolving,
    /// Found at a version the current snapshot allows.
    Ready,
    /// No candidate exists anywhere it looked.
    Missing,
    /// The search could not finish.
    Unresolved,
    /// Below the current snapshot's minimum version.
    Outdated,
    /// At a version the current snapshot blocks.
    Blocked,
    /// A later candidate is newer and allowed.
    Shadowed,
    /// The chosen candidate cannot be run safely.
    Invalid,
    /// The program comes with a team sandbox or hosted image.
    Managed,
}

impl RuntimeState {
    /// Every state, in wire order.
    pub const ALL: [Self; 9] = [
        Self::Resolving,
        Self::Ready,
        Self::Missing,
        Self::Unresolved,
        Self::Outdated,
        Self::Blocked,
        Self::Shadowed,
        Self::Invalid,
        Self::Managed,
    ];

    /// Why a spawn is refused in this state; nothing when it is `Ready`.
    pub fn refusal(self) -> Option<RuntimeRefusal> {
        match self {
            Self::Ready => None,
            Self::Resolving => Some(RuntimeRefusal::Resolving),
            Self::Missing => Some(RuntimeRefusal::Missing),
            Self::Unresolved => Some(RuntimeRefusal::Unresolved),
            Self::Outdated => Some(RuntimeRefusal::Outdated),
            Self::Blocked => Some(RuntimeRefusal::Blocked),
            Self::Shadowed => Some(RuntimeRefusal::Shadowed),
            Self::Invalid => Some(RuntimeRefusal::Invalid),
            Self::Managed => Some(RuntimeRefusal::Managed),
        }
    }
}

/// Why a candidate program cannot be run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InvalidReason {
    /// The pinned file is gone; a pin never falls through to another copy.
    PinnedMissing,
    /// Not a regular file.
    NotRegularFile,
    /// Not executable by the gateway's user.
    NotExecutable,
    /// A folder above it is writable by others or owned by someone else.
    UnsafeFolder,
    /// It lives in a temporary folder.
    TemporaryFolder,
    /// A version-manager shim that does not resolve to one program.
    UnsupportedShim,
    /// Its version answer could not be read.
    VersionUnreadable,
}

/// Where updating one agent's program stands (RUNUPD-023).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeUpdateState {
    /// The program can be updated.
    Possible,
    /// An update of it has started and has not been settled.
    Running,
}

/// Why the last update of an agent's program did not make it ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UpdateTrouble {
    /// The updater could not start or reported a failure.
    Failed,
    /// The updater took too long and was stopped.
    TimedOut,
    /// The updater ended well and the program found afterwards is not ready.
    NotEnough,
    /// The update's record could not be written.
    NotRecorded,
}

impl UpdateTrouble {
    /// The word its record and its telemetry carry.
    pub fn name(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::NotEnough => "not_enough",
            Self::NotRecorded => "not_recorded",
        }
    }
}

/// Why a spawn was refused: the state it found, or a program that changed
/// between its check and the spawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuntimeRefusal {
    /// Still looking.
    Resolving,
    /// No program found.
    Missing,
    /// The search could not finish.
    Unresolved,
    /// Below the minimum version.
    Outdated,
    /// A blocked version.
    Blocked,
    /// An older copy hides a newer one.
    Shadowed,
    /// The candidate cannot be run safely.
    Invalid,
    /// The file is not the one that was verified.
    Changed,
    /// The program belongs to the image, not to this gateway.
    Managed,
}

impl RuntimeRefusal {
    /// Every refusal, in wire order.
    pub const ALL: [Self; 9] = [
        Self::Resolving,
        Self::Missing,
        Self::Unresolved,
        Self::Outdated,
        Self::Blocked,
        Self::Shadowed,
        Self::Invalid,
        Self::Changed,
        Self::Managed,
    ];

    /// The error code the wire carries.
    pub fn code(self) -> &'static str {
        match self {
            Self::Resolving => "agent_runtime_resolving",
            Self::Missing => "agent_runtime_missing",
            Self::Unresolved => "agent_runtime_unresolved",
            Self::Outdated => "agent_runtime_outdated",
            Self::Blocked => "agent_runtime_blocked",
            Self::Shadowed => "agent_runtime_shadowed",
            Self::Invalid => "agent_runtime_invalid",
            Self::Changed => "agent_runtime_changed",
            Self::Managed => "agent_runtime_managed",
        }
    }
}

/// One agent's published runtime status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentRuntimeStatus {
    /// The agent.
    pub agent: AgentId,
    /// What is known.
    pub state: RuntimeState,
    /// Ready from the gateway's own environment while the capture runs:
    /// shown only, never admits.
    pub provisional: bool,
    /// The program comes from an admin's pin.
    pub pinned: bool,
    /// The chosen program's absolute path.
    pub path: Option<String>,
    /// The version the chosen program reported.
    pub version: Option<String>,
    /// The minimum version the current snapshot requires.
    pub required: Option<String>,
    /// A later candidate that is newer and allowed, when shadowed.
    pub newer_path: Option<String>,
    /// Why the candidate cannot be run, when invalid.
    pub invalid_reason: Option<InvalidReason>,
    /// The catalog's install command for this platform; display only.
    pub install_command: Option<String>,
    /// The command that updates the program in a terminal, when one leads to
    /// a supported version; display only.
    pub update_command: Option<String>,
    /// Whether this gateway can update the program or is updating it; nothing
    /// when it cannot.
    pub update: Option<RuntimeUpdateState>,
    /// Why the last update did not end well, until the program is looked for
    /// again or updated.
    pub update_trouble: Option<UpdateTrouble>,
    /// What in the person's own setup the launch does not use.
    pub notes: Vec<RuntimeNote>,
    /// Grows with every input that can change this status.
    pub generation: u64,
}

/// What a runtime note is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeNoteKind {
    /// The account's settings `env` names the model variable, which a launch
    /// replaces with the chat's own model (HOSTRT-027).
    ModelInSettings,
    /// Credential variables are set only in the login shell, and a launch
    /// never passes their values on (HOSTRT-030).
    CredentialsInShell,
}

/// One thing in the person's own setup that a launch does not use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeNote {
    /// What the note is about.
    pub kind: RuntimeNoteKind,
    /// The variable names it is about, never their values.
    pub names: Vec<String>,
}

impl AgentRuntimeStatus {
    /// The status of an agent nothing has been found out about yet.
    pub fn resolving(agent: AgentId, generation: u64) -> Self {
        Self {
            agent,
            state: RuntimeState::Resolving,
            provisional: false,
            pinned: false,
            path: None,
            version: None,
            required: None,
            newer_path: None,
            invalid_reason: None,
            install_command: None,
            update_command: None,
            update: None,
            update_trouble: None,
            notes: Vec::new(),
            generation,
        }
    }

    /// Whether a spawn may run on this status: ready and not provisional.
    pub fn admits(&self) -> Result<(), RuntimeRefusal> {
        match self.state.refusal() {
            Some(refusal) => Err(refusal),
            None if self.provisional => Err(RuntimeRefusal::Resolving),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_settled_ready_status_admits() {
        let agent = AgentId::CLAUDE;
        for state in RuntimeState::ALL {
            let status = AgentRuntimeStatus {
                state,
                ..AgentRuntimeStatus::resolving(agent, 1)
            };
            assert_eq!(status.admits().is_ok(), state == RuntimeState::Ready);
            let provisional = AgentRuntimeStatus {
                provisional: true,
                ..status
            };
            assert!(provisional.admits().is_err());
        }
    }

    #[test]
    fn every_refusal_code_names_the_agent_runtime() {
        let codes: std::collections::HashSet<_> = RuntimeRefusal::ALL
            .iter()
            .map(|refusal| refusal.code())
            .collect();
        assert_eq!(codes.len(), RuntimeRefusal::ALL.len());
        assert!(codes.iter().all(|code| code.starts_with("agent_runtime_")));
    }

    #[test]
    fn an_epoch_is_thirty_two_hex_digits() {
        let epoch = GatewayEpoch::from_bytes([0xab; 16]);
        assert_eq!(epoch.hex(), "ab".repeat(16));
    }

    #[test]
    fn snapshot_ids_grow_and_revisions_are_never_zero() {
        assert!(SnapshotId::FIRST.next() > SnapshotId::FIRST);
        assert_eq!(CatalogRevision::new(0), None);
        assert_eq!(CatalogRevision::new(3).map(CatalogRevision::get), Some(3));
    }
}
