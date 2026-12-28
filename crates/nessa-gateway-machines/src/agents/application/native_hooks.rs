#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NativeHooksAgent(nessa_types::agents::AgentId);

impl NativeHooksAgent {
    pub fn of(agent: nessa_types::agents::AgentId) -> Option<Self> {
        nessa_types::agents::vendors::compiled(agent)?
            .native_hooks
            .then_some(Self(agent))
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::of(nessa_types::agents::AgentId::parse(name)?)
    }

    pub fn all() -> impl Iterator<Item = Self> {
        nessa_types::agents::vendors::ids().filter_map(Self::of)
    }

    pub fn agent(self) -> nessa_types::agents::AgentId {
        self.0
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeHooksSelection {
    allowed: u32,
}

impl NativeHooksSelection {
    pub fn off() -> Self {
        Self { allowed: 0 }
    }

    pub fn first_start() -> Self {
        NativeHooksAgent::all().fold(Self::off(), |selection, agent| selection.with(agent, true))
    }

    pub fn get(self, agent: NativeHooksAgent) -> bool {
        self.allowed & agent.bit() != 0
    }

    pub fn with(self, agent: NativeHooksAgent, enabled: bool) -> Self {
        let allowed = if enabled {
            self.allowed | agent.bit()
        } else {
            self.allowed & !agent.bit()
        };
        Self { allowed }
    }

    pub fn choices(self) -> impl Iterator<Item = (NativeHooksAgent, bool)> {
        NativeHooksAgent::all().map(move |agent| (agent, self.get(agent)))
    }
}

pub trait CallerKindSource: Send + Sync {
    fn caller_kind(&self, principal_id: &str) -> &'static str;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeHooksPhase {
    Requested,
    Outcome,
}

impl NativeHooksPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::Outcome => "outcome",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeHooksEvidence {
    pub agent: NativeHooksAgent,
    pub phase: NativeHooksPhase,
    pub before: bool,
    pub requested: bool,
    pub after: Option<bool>,
    pub request_id: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub caller_kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeHooksChange {
    pub agent: NativeHooksAgent,
    pub enabled: bool,
    pub request_id: String,
    pub organization_id: String,
    pub principal_id: String,
    pub surface_id: String,
    pub caller_kind: String,
}

impl NativeHooksChange {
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

pub trait NativeHooksAudit: Send + Sync {
    fn record(&self, evidence: &NativeHooksEvidence) -> Result<(), NativeHooksError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeHooksError {
    Audit,
    Storage,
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
