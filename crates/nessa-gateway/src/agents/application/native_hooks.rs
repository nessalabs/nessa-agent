//! The choice to let an agent run its own hooks, and the evidence of
//! changing it.
//!
//! ```text
//! change -> requested evidence -> file -> outcome evidence
//! ```
//!
//! The arrow is the write. An agent whose descriptor says no is not a choice
//! here. The file, how it is
//! stored, and the audit adapter live in infrastructure; this module owns the
//! selection and the evidence the adapter is given.

/// A harness whose own hooks the caller can allow: an agent whose
/// descriptor says a person may.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NativeHooksAgent(nessa_types::agents::AgentId);

impl NativeHooksAgent {
    /// The choice for `agent`, or nothing when its hooks always stay off.
    pub fn of(agent: nessa_types::agents::AgentId) -> Option<Self> {
        nessa_types::agents::vendors::compiled(agent)?
            .native_hooks
            .then_some(Self(agent))
    }

    /// The choice for the agent known by `name`, or nothing.
    pub fn named(name: &str) -> Option<Self> {
        Self::of(nessa_types::agents::AgentId::parse(name)?)
    }

    /// Every agent a person may let run its own hooks, in listing order.
    pub fn all() -> impl Iterator<Item = Self> {
        nessa_types::agents::vendors::ids().filter_map(Self::of)
    }

    /// The agent this choice is about.
    pub fn agent(self) -> nessa_types::agents::AgentId {
        self.0
    }

    /// The agent name on the wire and in the stored file.
    pub fn name(&self) -> &str {
        self.0.name()
    }

    fn bit(self) -> u32 {
        let position = nessa_types::agents::vendors::ids()
            .position(|agent| agent == self.0)
            .unwrap_or_default();
        1 << position
    }
}

/// What the next launch of each opted-in harness will do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeHooksSelection {
    allowed: u32,
}

impl NativeHooksSelection {
    /// Every harness keeps Nessa's suppression request.
    pub fn off() -> Self {
        Self { allowed: 0 }
    }

    /// The choice before anyone has made one: every harness a person may
    /// let run its own hooks runs them.
    pub fn first_start() -> Self {
        NativeHooksAgent::all().fold(Self::off(), |selection, agent| selection.with(agent, true))
    }

    /// The choice for one harness. True omits that harness's suppression
    /// request.
    pub fn get(self, agent: NativeHooksAgent) -> bool {
        self.allowed & agent.bit() != 0
    }

    /// A selection with one harness changed.
    pub fn with(self, agent: NativeHooksAgent, enabled: bool) -> Self {
        let allowed = if enabled {
            self.allowed | agent.bit()
        } else {
            self.allowed & !agent.bit()
        };
        Self { allowed }
    }

    /// Each harness and its choice, in listing order.
    pub fn choices(self) -> impl Iterator<Item = (NativeHooksAgent, bool)> {
        NativeHooksAgent::all().map(move |agent| (agent, self.get(agent)))
    }
}

/// Where a settings change learns whether the caller is a person, an agent,
/// an integration, or a gateway. Missing and unreadable principals are not a
/// kind this port invents.
pub trait CallerKindSource: Send + Sync {
    /// The audit word for `principal_id`, or `"unknown"` when this source
    /// cannot say.
    fn caller_kind(&self, principal_id: &str) -> &'static str;
}

/// Which evidence record this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeHooksPhase {
    /// Written before the file changes.
    Requested,
    /// Written after the file matches the request, or after a no-op.
    Outcome,
}

impl NativeHooksPhase {
    /// The phase name stored in the record.
    pub fn name(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Outcome => "outcome",
        }
    }
}

/// What a caller asked, and what was true before the ask.
///
/// The durable adapter assigns the record id and the observation time. `after`
/// is present only on an outcome record, and it is the value in effect once
/// that record is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeHooksEvidence {
    /// The harness this record is about.
    pub agent: NativeHooksAgent,
    /// Requested, then outcome.
    pub phase: NativeHooksPhase,
    /// The choice in effect before this command.
    pub before: bool,
    /// The choice the caller asked for.
    pub requested: bool,
    /// The choice in effect when the outcome record is written.
    pub after: Option<bool>,
    /// The caller's stable id for this command. A retry uses the same id.
    pub request_id: String,
    /// The caller's organization.
    pub organization_id: String,
    /// The caller's principal.
    pub principal_id: String,
    /// The credential the caller presented. This is the surface.
    pub surface_id: String,
    /// `person`, `agent`, `integration`, `gateway`, or `unknown`.
    pub caller_kind: String,
}

/// One command to change one harness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeHooksChange {
    /// The harness to change.
    pub agent: NativeHooksAgent,
    /// True omits suppression on the next launch.
    pub enabled: bool,
    /// Stable id for this command. A retry reuses it.
    pub request_id: String,
    /// Organization of the caller.
    pub organization_id: String,
    /// Principal of the caller.
    pub principal_id: String,
    /// Credential id of the caller.
    pub surface_id: String,
    /// `person`, `agent`, `integration`, `gateway`, or `unknown`.
    pub caller_kind: String,
}

impl NativeHooksChange {
    /// The evidence for one phase of this command.
    pub fn evidence(
        &self,
        phase: NativeHooksPhase,
        before: bool,
        after: Option<bool>,
    ) -> NativeHooksEvidence {
        NativeHooksEvidence {
            agent: self.agent,
            phase,
            before,
            requested: self.enabled,
            after,
            request_id: self.request_id.clone(),
            organization_id: self.organization_id.clone(),
            principal_id: self.principal_id.clone(),
            surface_id: self.surface_id.clone(),
            caller_kind: self.caller_kind.clone(),
        }
    }
}

/// The port a settings change records through before it reports success.
pub trait NativeHooksAudit: Send + Sync {
    /// Record one phase. Failure must stop the command from reporting success.
    fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError>;
}

/// Why a change was not committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeHooksError {
    /// The audit record was not written. The choice was not left changed
    /// unless reverting the file also failed; either way the command fails.
    Audit,
    /// The choice file could not be written. The running switch is unchanged
    /// when this is returned from the write that would have applied it.
    Storage,
    /// The blocking save did not finish: its task panicked or was cancelled.
    /// That is not an audit failure, and it is not a failed write of the
    /// choice file. Whether the switch moved is whatever the task did before
    /// it stopped.
    Interrupted,
}

impl std::fmt::Display for NativeHooksError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Audit => "native hooks audit failed",
            Self::Storage => "native hooks choice could not be stored",
            Self::Interrupted => "native hooks save did not finish",
        })
    }
}
