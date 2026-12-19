use super::{Cause, GatewayId};
use crate::install::VersionName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Phase {
    Probing,
    Claiming,
    Waiting,
    Repairing,
    Fetching,
    Uploading,
    Staging,
    Activating,
    StatusChecking,
    Registering,
    ReadyChecking,
    Done,
    Refused(Cause),
    RolledBack,
}

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RegisteredCore<G = GatewayId, C = String> {
    pub gateway_id: G,
    pub credential: C,
}

pub type Registered = RegisteredCore<GatewayId, String>;

impl<G: std::fmt::Debug, C> std::fmt::Debug for RegisteredCore<G, C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Registered")
            .field("gateway_id", &self.gateway_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ProbeReadingCore<G = GatewayId, V = VersionName> {
    pub locked: bool,
    pub current: Option<V>,
    pub needs_repair: bool,
    pub gateway_id: Option<G>,
}

pub type ProbeReading = ProbeReadingCore<GatewayId, VersionName>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct StatusReadingCore<G = GatewayId, V = VersionName, B = String> {
    pub gateway_id: Option<G>,
    pub running: Option<V>,
    pub build_version: Option<B>,
}

pub type StatusReading = StatusReadingCore<GatewayId, VersionName, String>;

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ConfirmedCore<G = GatewayId, B = String, C = String> {
    pub gateway_id: G,
    pub build_version: B,
    pub credential: C,
}

pub type Confirmed = ConfirmedCore<GatewayId, String, String>;

impl<G: std::fmt::Debug, B: std::fmt::Debug, C> std::fmt::Debug for ConfirmedCore<G, B, C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Confirmed")
            .field("gateway_id", &self.gateway_id)
            .field("build_version", &self.build_version)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct Expected<B = String, C = String> {
    build_version: B,
    confirmed_credential: Option<C>,
}

impl<B: std::fmt::Debug, C> std::fmt::Debug for Expected<B, C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Expected")
            .field("build_version", &self.build_version)
            .field("confirmed", &self.confirmed_credential.is_some())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct Pinned<G = GatewayId, B = String, C = String> {
    gateway_id: G,
    minted: Option<C>,
    expected: Option<Expected<B, C>>,
}

impl<G: Clone, B: Clone, C: Clone> Pinned<G, B, C> {
    fn new(gateway_id: G) -> Self {
        Self {
            gateway_id,
            minted: None,
            expected: None,
        }
    }

    fn confirmed(&self) -> Option<ConfirmedCore<G, B, C>> {
        let expected = self.expected.as_ref()?;
        Some(ConfirmedCore {
            gateway_id: self.gateway_id.clone(),
            build_version: expected.build_version.clone(),
            credential: expected.confirmed_credential.clone()?,
        })
    }
}

impl<G: std::fmt::Debug, B: std::fmt::Debug, C> std::fmt::Debug for Pinned<G, B, C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Pinned")
            .field("gateway_id", &self.gateway_id)
            .field("minted", &self.minted.is_some())
            .field("expected", &self.expected)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum EventCore<G = GatewayId, V = VersionName, B = String, C = String> {
    Probed(ProbeReadingCore<G, V>),
    FlockFree,
    WaitRanOut,
    Locked,
    Dropped(Cause),
    Repaired,
    Fetched,
    Uploaded,
    Staged,
    Activated,
    Busy,
    RolledBack,
    StatusRead(StatusReadingCore<G, V, B>),
    Minted {
        gateway_id: G,
        credential: C,
    },
    ReadyAnswered {
        gateway_id: G,
        build_version: B,
    },
    ReadyRefused,
    Registered,
    Claimed,
    AlreadyAdded,
    Refused(Cause),
}

pub type Event = EventCore<GatewayId, VersionName, String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextCore<G = GatewayId, B = String, C = String> {
    Probe,
    Claim { gateway_id: G },
    Wait,
    Repair,
    Fetch,
    Upload,
    Stage,
    Activate,
    Status,
    Mint { gateway_id: G },
    Ready { credential: C },
    Register(ConfirmedCore<G, B, C>),
    Finished,
}

pub type Next = NextCore<GatewayId, String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unexpected<G = GatewayId, V = VersionName, B = String, C = String> {
    pub phase: Phase,
    pub event: EventCore<G, V, B, C>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct OperationCore<G = GatewayId, V = VersionName, B = String, C = String> {
    target: V,
    registered: Option<RegisteredCore<G, C>>,
    phase: Phase,
    pinned: Option<Pinned<G, B, C>>,
    seen_commit: bool,
    claimed: Option<G>,
    resume: Option<Phase>,
}

pub type Operation = OperationCore<GatewayId, VersionName, String, String>;

impl Operation {
    pub fn minted(&self) -> Option<&str> {
        self.pinned.as_ref()?.minted.as_deref()
    }
}

impl<G, V, B, C> OperationCore<G, V, B, C>
where
    G: Clone + Eq,
    V: PartialEq,
    B: Clone + Eq,
    C: Clone + Default,
{
    pub fn start(target: V, registered: Option<RegisteredCore<G, C>>) -> Self {
        Self {
            target,
            registered,
            phase: Phase::Probing,
            pinned: None,
            seen_commit: false,
            claimed: None,
            resume: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn target(&self) -> &V {
        &self.target
    }

    pub fn pin(&self) -> Option<&G> {
        self.pinned.as_ref().map(|pinned| &pinned.gateway_id)
    }

    pub fn confirmed(&self) -> Option<ConfirmedCore<G, B, C>> {
        self.pinned.as_ref().and_then(Pinned::confirmed)
    }

    pub fn seen_commit(&self) -> bool {
        self.seen_commit
    }

    fn credential(&self) -> C {
        self.pinned
            .as_ref()
            .and_then(|pinned| pinned.minted.clone())
            .or_else(|| self.registered.as_ref().map(|r| r.credential.clone()))
            .unwrap_or_default()
    }

    pub fn finished(&self) -> bool {
        matches!(
            self.phase,
            Phase::Done | Phase::Refused(_) | Phase::RolledBack
        )
    }

    pub fn next(&self) -> NextCore<G, B, C> {
        match self.phase {
            Phase::Probing => NextCore::Probe,
            Phase::Claiming => match self.pin() {
                Some(pin) => NextCore::Claim {
                    gateway_id: pin.clone(),
                },
                None => NextCore::Finished,
            },
            Phase::Waiting => NextCore::Wait,
            Phase::Repairing => NextCore::Repair,
            Phase::Fetching => NextCore::Fetch,
            Phase::Uploading => NextCore::Upload,
            Phase::Staging => NextCore::Stage,
            Phase::Activating => NextCore::Activate,
            Phase::StatusChecking => NextCore::Status,
            Phase::Registering => match (self.confirmed(), self.pin()) {
                (Some(confirmed), _) => NextCore::Register(confirmed),
                (None, Some(pin)) => NextCore::Mint {
                    gateway_id: pin.clone(),
                },
                (None, None) => NextCore::Finished,
            },
            Phase::ReadyChecking => NextCore::Ready {
                credential: self.credential(),
            },
            Phase::Done | Phase::Refused(_) | Phase::RolledBack => NextCore::Finished,
        }
    }

    fn refused(self, cause: Cause) -> Self {
        Self {
            phase: Phase::Refused(cause),
            ..self
        }
    }

    fn to(self, phase: Phase) -> Self {
        Self { phase, ..self }
    }

    pub fn apply(self, event: EventCore<G, V, B, C>) -> Result<Self, Unexpected<G, V, B, C>> {
        let calling = matches!(
            self.phase,
            Phase::Repairing | Phase::Staging | Phase::Activating | Phase::Registering
        );
        let remote = calling
            || matches!(
                self.phase,
                Phase::Probing | Phase::Uploading | Phase::StatusChecking | Phase::ReadyChecking
            );
        match (self.phase, event) {
            (_, EventCore::Dropped(cause)) if remote => Ok(self.refused(cause)),
            (_, EventCore::Locked) if calling => Ok(self.to(Phase::Waiting)),
            (phase, EventCore::Refused(cause))
                if !matches!(
                    phase,
                    Phase::Done | Phase::Refused(_) | Phase::RolledBack | Phase::Waiting
                ) =>
            {
                Ok(self.refused(cause))
            }
            (Phase::Probing, EventCore::Probed(reading)) => Ok(self.probed(reading)),
            (Phase::Claiming, EventCore::Claimed) => {
                let resume = self.resume.unwrap_or(Phase::Probing);
                Ok(Self {
                    claimed: self.pin().cloned(),
                    resume: None,
                    ..self.to(resume)
                })
            }
            (Phase::Claiming, EventCore::AlreadyAdded) => Ok(self.refused(Cause::AlreadyAdded)),
            (Phase::Waiting, EventCore::FlockFree) => Ok(self.to(Phase::Probing)),
            (Phase::Waiting, EventCore::WaitRanOut) => Ok(self.refused(Cause::Locked)),
            (Phase::Repairing, EventCore::Repaired) => Ok(self.to(Phase::Probing)),
            (Phase::Fetching, EventCore::Fetched) => Ok(self.to(Phase::Uploading)),
            (Phase::Uploading, EventCore::Uploaded) => Ok(self.to(Phase::Staging)),
            (Phase::Staging, EventCore::Staged) => Ok(self.to(Phase::Activating)),
            (Phase::Activating, EventCore::Activated) => Ok(Self {
                seen_commit: true,
                ..self.to(Phase::StatusChecking)
            }),
            (Phase::Activating, EventCore::Busy) => Ok(self.refused(Cause::Busy)),
            (Phase::Activating, EventCore::RolledBack) => Ok(self.to(Phase::RolledBack)),
            (Phase::StatusChecking, EventCore::StatusRead(reading)) => {
                Ok(self.status_read(reading))
            }
            (
                Phase::Registering,
                EventCore::Minted {
                    gateway_id,
                    credential,
                },
            ) if self.confirmed().is_none() && self.registered.is_none() => match self.pinned {
                Some(ref pinned) if pinned.gateway_id == gateway_id => {
                    let pinned = Pinned {
                        minted: Some(credential),
                        ..pinned.clone()
                    };
                    Ok(Self {
                        pinned: Some(pinned),
                        ..self.to(Phase::ReadyChecking)
                    })
                }
                _ => Ok(self.refused(Cause::WrongGateway)),
            },
            (Phase::ReadyChecking, EventCore::ReadyRefused) => {
                Ok(self.refused(Cause::AuthRefused))
            }
            (
                Phase::ReadyChecking,
                EventCore::ReadyAnswered {
                    gateway_id,
                    build_version,
                },
            ) => Ok(self.ready_answered(gateway_id, build_version)),
            (Phase::Registering, EventCore::Registered) if self.confirmed().is_some() => {
                Ok(self.to(Phase::Done))
            }
            (Phase::Registering, EventCore::Registered) => Err(Unexpected {
                phase: Phase::Registering,
                event: EventCore::Registered,
            }),
            (phase, event) => Err(Unexpected { phase, event }),
        }
    }

    fn probed(self, reading: ProbeReadingCore<G, V>) -> Self {
        if let Some(registered) = &self.registered {
            let elsewhere = reading
                .gateway_id
                .as_ref()
                .is_some_and(|seen| *seen != registered.gateway_id);
            if elsewhere || reading.current.is_none() {
                return self.repin(reading.gateway_id).refused(Cause::WrongGateway);
            }
        }
        let pin = match &self.registered {
            Some(registered) => Some(registered.gateway_id.clone()),
            None => reading.gateway_id.clone(),
        };
        let next = self.repin(pin);
        let after = if reading.locked {
            Phase::Waiting
        } else if reading.needs_repair {
            Phase::Repairing
        } else if reading.current.as_ref() == Some(&next.target) {
            Phase::StatusChecking
        } else {
            Phase::Fetching
        };
        let next = Self {
            seen_commit: next.seen_commit || after == Phase::StatusChecking,
            ..next
        };
        next.claim_then(after)
    }

    fn repin(self, pin: Option<G>) -> Self {
        if pin.as_ref() == self.pin() {
            return self;
        }
        Self {
            pinned: pin.map(Pinned::new),
            ..self
        }
    }

    fn claim_then(self, after: Phase) -> Self {
        if self.registered.is_none() && self.pin().is_some() && self.claimed.as_ref() != self.pin()
        {
            Self {
                resume: Some(after),
                ..self.to(Phase::Claiming)
            }
        } else {
            self.to(after)
        }
    }

    fn status_read(self, reading: StatusReadingCore<G, V, B>) -> Self {
        let pin = self.pin().cloned().or_else(|| reading.gateway_id.clone());
        let next = self.repin(pin);
        let Some(mut pinned) = next.pinned.clone() else {
            return next.refused(Cause::WrongGateway);
        };
        if reading.gateway_id.as_ref() != Some(&pinned.gateway_id) {
            return next.refused(Cause::WrongGateway);
        }
        let Some(build_version) = reading.build_version else {
            return next.refused(Cause::HealthMismatch);
        };
        if reading.running.as_ref() != Some(&next.target) {
            return next.refused(Cause::HealthMismatch);
        }
        let phase = if next.registered.is_some() || pinned.minted.is_some() {
            Phase::ReadyChecking
        } else {
            Phase::Registering
        };
        let kept = pinned
            .expected
            .take()
            .filter(|expected| expected.build_version == build_version);
        pinned.expected = Some(kept.unwrap_or(Expected {
            build_version,
            confirmed_credential: None,
        }));
        Self {
            pinned: Some(pinned),
            ..next
        }
        .claim_then(phase)
    }

    fn ready_answered(self, gateway_id: G, build_version: B) -> Self {
        let credential = self.credential();
        let Some(mut pinned) = self.pinned.clone() else {
            return self.refused(Cause::WrongGateway);
        };
        if gateway_id != pinned.gateway_id {
            return self.refused(Cause::WrongGateway);
        }
        let Some(expected) = pinned.expected.as_mut() else {
            return self.refused(Cause::HealthMismatch);
        };
        if expected.build_version != build_version {
            return self.refused(Cause::HealthMismatch);
        }
        expected.confirmed_credential = Some(credential);
        Self {
            pinned: Some(pinned),
            ..self.to(Phase::Registering)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/client/operation.rs"]
mod tests;

#[cfg(kani)]
#[path = "operation_proofs.rs"]
mod operation_proofs;
