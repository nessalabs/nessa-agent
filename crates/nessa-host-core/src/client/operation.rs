use super::{Cause, GatewayId};
use crate::install::VersionName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
pub struct Registered {
    pub gateway_id: GatewayId,
    pub credential: String,
}

impl std::fmt::Debug for Registered {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Registered")
            .field("gateway_id", &self.gateway_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReading {
    pub locked: bool,
    pub current: Option<VersionName>,
    pub needs_repair: bool,
    pub gateway_id: Option<GatewayId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReading {
    pub gateway_id: Option<GatewayId>,
    pub running: Option<VersionName>,
    pub build_version: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Confirmed {
    pub gateway_id: GatewayId,
    pub build_version: String,
    pub credential: String,
}

impl std::fmt::Debug for Confirmed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Confirmed")
            .field("gateway_id", &self.gateway_id)
            .field("build_version", &self.build_version)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Probed(ProbeReading),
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
    StatusRead(StatusReading),
    Minted {
        gateway_id: GatewayId,
        credential: String,
    },
    ReadyAnswered {
        gateway_id: GatewayId,
        build_version: String,
    },
    ReadyRefused,
    Registered,
    Claimed,
    AlreadyAdded,
    Refused(Cause),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Probe,
    Claim { gateway_id: GatewayId },
    Wait,
    Repair,
    Fetch,
    Upload,
    Stage,
    Activate,
    Status,
    Mint { gateway_id: GatewayId },
    Ready { credential: String },
    Register(Confirmed),
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unexpected {
    pub phase: Phase,
    pub event: Event,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    target: VersionName,
    registered: Option<Registered>,
    phase: Phase,
    pin: Option<GatewayId>,
    seen_commit: bool,
    minted: Option<String>,
    expected_build: Option<String>,
    confirmed: Option<Confirmed>,
    claimed: Option<GatewayId>,
    resume: Option<Phase>,
}

impl Operation {
    pub fn start(target: VersionName, registered: Option<Registered>) -> Self {
        Self {
            target,
            registered,
            phase: Phase::Probing,
            pin: None,
            seen_commit: false,
            minted: None,
            expected_build: None,
            confirmed: None,
            claimed: None,
            resume: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn target(&self) -> &VersionName {
        &self.target
    }

    pub fn pin(&self) -> Option<&GatewayId> {
        self.pin.as_ref()
    }

    pub fn confirmed(&self) -> Option<&Confirmed> {
        self.confirmed.as_ref()
    }

    pub fn seen_commit(&self) -> bool {
        self.seen_commit
    }

    pub fn minted(&self) -> Option<&str> {
        self.minted.as_deref()
    }

    pub fn finished(&self) -> bool {
        matches!(
            self.phase,
            Phase::Done | Phase::Refused(_) | Phase::RolledBack
        )
    }

    pub fn next(&self) -> Next {
        match self.phase {
            Phase::Probing => Next::Probe,
            Phase::Claiming => match &self.pin {
                Some(pin) => Next::Claim {
                    gateway_id: pin.clone(),
                },
                None => Next::Finished,
            },
            Phase::Waiting => Next::Wait,
            Phase::Repairing => Next::Repair,
            Phase::Fetching => Next::Fetch,
            Phase::Uploading => Next::Upload,
            Phase::Staging => Next::Stage,
            Phase::Activating => Next::Activate,
            Phase::StatusChecking => Next::Status,
            Phase::Registering => match (&self.confirmed, &self.pin) {
                (Some(confirmed), _) => Next::Register(confirmed.clone()),
                (None, Some(pin)) => Next::Mint {
                    gateway_id: pin.clone(),
                },
                (None, None) => Next::Finished,
            },
            Phase::ReadyChecking => Next::Ready {
                credential: self
                    .minted
                    .clone()
                    .or_else(|| self.registered.as_ref().map(|r| r.credential.clone()))
                    .unwrap_or_default(),
            },
            Phase::Done | Phase::Refused(_) | Phase::RolledBack => Next::Finished,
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

    pub fn apply(self, event: Event) -> Result<Self, Unexpected> {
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
            (_, Event::Dropped(cause)) if remote => Ok(self.refused(cause)),
            (_, Event::Locked) if calling => Ok(self.to(Phase::Waiting)),
            (phase, Event::Refused(cause))
                if !matches!(
                    phase,
                    Phase::Done | Phase::Refused(_) | Phase::RolledBack | Phase::Waiting
                ) =>
            {
                Ok(self.refused(cause))
            }
            (Phase::Probing, Event::Probed(reading)) => Ok(self.probed(reading)),
            (Phase::Claiming, Event::Claimed) => {
                let resume = self.resume.unwrap_or(Phase::Probing);
                Ok(Self {
                    claimed: self.pin.clone(),
                    resume: None,
                    ..self.to(resume)
                })
            }
            (Phase::Claiming, Event::AlreadyAdded) => Ok(self.refused(Cause::AlreadyAdded)),
            (Phase::Waiting, Event::FlockFree) => Ok(self.to(Phase::Probing)),
            (Phase::Waiting, Event::WaitRanOut) => Ok(self.refused(Cause::Locked)),
            (Phase::Repairing, Event::Repaired) => Ok(self.to(Phase::Probing)),
            (Phase::Fetching, Event::Fetched) => Ok(self.to(Phase::Uploading)),
            (Phase::Uploading, Event::Uploaded) => Ok(self.to(Phase::Staging)),
            (Phase::Staging, Event::Staged) => Ok(self.to(Phase::Activating)),
            (Phase::Activating, Event::Activated) => Ok(Self {
                seen_commit: true,
                ..self.to(Phase::StatusChecking)
            }),
            (Phase::Activating, Event::Busy) => Ok(self.refused(Cause::Busy)),
            (Phase::Activating, Event::RolledBack) => Ok(self.to(Phase::RolledBack)),
            (Phase::StatusChecking, Event::StatusRead(reading)) => Ok(self.status_read(reading)),
            (
                Phase::Registering,
                Event::Minted {
                    gateway_id,
                    credential,
                },
            ) if self.confirmed.is_none() && self.registered.is_none() => {
                if Some(&gateway_id) != self.pin.as_ref() {
                    return Ok(self.refused(Cause::WrongGateway));
                }
                Ok(Self {
                    minted: Some(credential),
                    ..self.to(Phase::ReadyChecking)
                })
            }
            (Phase::ReadyChecking, Event::ReadyRefused) => Ok(self.refused(Cause::AuthRefused)),
            (
                Phase::ReadyChecking,
                Event::ReadyAnswered {
                    gateway_id,
                    build_version,
                },
            ) => Ok(self.ready_answered(gateway_id, build_version)),
            (Phase::Registering, Event::Registered) if self.confirmed.is_some() => {
                Ok(self.to(Phase::Done))
            }
            (Phase::Registering, Event::Registered) => Err(Unexpected {
                phase: Phase::Registering,
                event: Event::Registered,
            }),
            (phase, event) => Err(Unexpected { phase, event }),
        }
    }

    fn probed(self, reading: ProbeReading) -> Self {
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

    fn repin(self, pin: Option<GatewayId>) -> Self {
        if pin == self.pin {
            return self;
        }
        Self {
            pin,
            minted: None,
            expected_build: None,
            confirmed: None,
            ..self
        }
    }

    fn claim_then(self, after: Phase) -> Self {
        if self.registered.is_none() && self.pin.is_some() && self.claimed != self.pin {
            Self {
                resume: Some(after),
                ..self.to(Phase::Claiming)
            }
        } else {
            self.to(after)
        }
    }

    fn status_read(self, reading: StatusReading) -> Self {
        let pin = self.pin.clone().or_else(|| reading.gateway_id.clone());
        let next = Self { pin, ..self };
        if reading.gateway_id.is_none() || reading.gateway_id != next.pin {
            return next.refused(Cause::WrongGateway);
        }
        if reading.running.as_ref() != Some(&next.target) || reading.build_version.is_none() {
            return next.refused(Cause::HealthMismatch);
        }
        let phase = if next.registered.is_some() {
            Phase::ReadyChecking
        } else {
            Phase::Registering
        };
        Self {
            expected_build: reading.build_version,
            ..next
        }
        .claim_then(phase)
    }

    fn ready_answered(self, gateway_id: GatewayId, build_version: String) -> Self {
        if Some(&gateway_id) != self.pin.as_ref() {
            return self.refused(Cause::WrongGateway);
        }
        if Some(&build_version) != self.expected_build.as_ref() {
            return self.refused(Cause::HealthMismatch);
        }
        let credential = self
            .minted
            .clone()
            .or_else(|| self.registered.as_ref().map(|r| r.credential.clone()))
            .unwrap_or_default();
        Self {
            confirmed: Some(Confirmed {
                gateway_id,
                build_version,
                credential,
            }),
            ..self.to(Phase::Registering)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/client/operation.rs"]
mod tests;

#[cfg(kani)]
#[path = "operation_proofs.rs"]
mod proofs;
