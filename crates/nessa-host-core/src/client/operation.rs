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

#[derive(Clone, PartialEq, Eq)]
struct Expected {
    build_version: String,
    confirmed_credential: Option<String>,
}

impl std::fmt::Debug for Expected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Expected")
            .field("build_version", &self.build_version)
            .field("confirmed", &self.confirmed_credential.is_some())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Pinned {
    gateway_id: GatewayId,
    minted: Option<String>,
    expected: Option<Expected>,
}

impl Pinned {
    fn new(gateway_id: GatewayId) -> Self {
        Self {
            gateway_id,
            minted: None,
            expected: None,
        }
    }

    fn confirmed(&self) -> Option<Confirmed> {
        let expected = self.expected.as_ref()?;
        Some(Confirmed {
            gateway_id: self.gateway_id.clone(),
            build_version: expected.build_version.clone(),
            credential: expected.confirmed_credential.clone()?,
        })
    }
}

impl std::fmt::Debug for Pinned {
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
    pinned: Option<Pinned>,
    seen_commit: bool,
    claimed: Option<GatewayId>,
    resume: Option<Phase>,
}

impl Operation {
    pub fn start(target: VersionName, registered: Option<Registered>) -> Self {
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

    pub fn target(&self) -> &VersionName {
        &self.target
    }

    pub fn pin(&self) -> Option<&GatewayId> {
        self.pinned.as_ref().map(|pinned| &pinned.gateway_id)
    }

    pub fn confirmed(&self) -> Option<Confirmed> {
        self.pinned.as_ref().and_then(Pinned::confirmed)
    }

    pub fn seen_commit(&self) -> bool {
        self.seen_commit
    }

    pub fn minted(&self) -> Option<&str> {
        self.pinned.as_ref()?.minted.as_deref()
    }

    fn credential(&self) -> String {
        self.minted()
            .map(str::to_owned)
            .or_else(|| self.registered.as_ref().map(|r| r.credential.clone()))
            .unwrap_or_default()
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
            Phase::Claiming => match self.pin() {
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
            Phase::Registering => match (self.confirmed(), self.pin()) {
                (Some(confirmed), _) => Next::Register(confirmed),
                (None, Some(pin)) => Next::Mint {
                    gateway_id: pin.clone(),
                },
                (None, None) => Next::Finished,
            },
            Phase::ReadyChecking => Next::Ready {
                credential: self.credential(),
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
                    claimed: self.pin().cloned(),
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
            (Phase::ReadyChecking, Event::ReadyRefused) => Ok(self.refused(Cause::AuthRefused)),
            (
                Phase::ReadyChecking,
                Event::ReadyAnswered {
                    gateway_id,
                    build_version,
                },
            ) => Ok(self.ready_answered(gateway_id, build_version)),
            (Phase::Registering, Event::Registered) if self.confirmed().is_some() => {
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

    fn status_read(self, reading: StatusReading) -> Self {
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

    fn ready_answered(self, gateway_id: GatewayId, build_version: String) -> Self {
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
