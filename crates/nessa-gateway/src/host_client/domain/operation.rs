//! One `nessa host add` or `nessa host update` run, as the chart in
//! docs/state/services/host/remote/remote-operation.md draws it and
//! RemoteOperation.tla checks it. The run is a value: [`Operation::next`]
//! says which step to take, and [`Operation::apply`] takes what that step
//! found. Nothing here talks to the host; `application::run` does, and a
//! property test replays the model's host against this machine.
use super::{Cause, GatewayId};
use crate::host_install::domain::VersionName;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Probing,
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

/// What this laptop's gateway already holds for the host: the gateway id it
/// pinned when the host was added, and that gateway's credential.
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

/// What the probe (`nessa service status`) read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReading {
    /// A call holds the host's flock.
    pub locked: bool,
    /// The committed current version.
    pub current: Option<VersionName>,
    /// The service is not running the committed current (a reboot cut an
    /// activate short); `repair` puts it back.
    pub needs_repair: bool,
    pub gateway_id: Option<GatewayId>,
}

/// What `nessa service status` read after the activate, before any
/// credential exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReading {
    pub gateway_id: Option<GatewayId>,
    /// The version running and answering health: the committed current,
    /// when the service serves it and nothing needs repair.
    pub running: Option<VersionName>,
    /// The build the running gateway reports.
    pub build_version: Option<String>,
}

/// The gateway's ready reply through the CLI's own forward, after the
/// credential was accepted.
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

/// What a step found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Probed(ProbeReading),
    /// The flock was free again after a wait.
    FlockFree,
    /// The wait for the flock ran out.
    WaitRanOut,
    /// A call found the flock held and changed nothing.
    Locked,
    /// The connection dropped, or could not be made, during a step.
    Dropped(Cause),
    Repaired,
    Fetched,
    Uploaded,
    Staged,
    Activated,
    Busy,
    RolledBack,
    StatusRead(StatusReading),
    /// `nessa service credential` minted for the pinned gateway.
    Minted {
        gateway_id: GatewayId,
        credential: String,
    },
    /// The host's gateway accepted the credential; its ready reply.
    ReadyAnswered {
        gateway_id: GatewayId,
        build_version: String,
    },
    /// The host's gateway refused the credential.
    ReadyRefused,
    Registered,
    /// Any other typed refusal (the host's own, a platform the bundle does
    /// not run on, the laptop's gateway unreachable).
    Refused(Cause),
}

/// The step to take next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Probe,
    /// Wait for the flock, then probe again.
    Wait,
    Repair,
    Fetch,
    Upload,
    Stage,
    Activate,
    Status,
    /// Mint a credential on the pinned gateway.
    Mint {
        gateway_id: GatewayId,
    },
    /// Send the credential through the forward, read the ready reply.
    Ready {
        credential: String,
    },
    /// Register the gateway under the pinned id with the confirmed reply.
    Register(Confirmed),
    Finished,
}

/// A step's answer that does not fit the phase the run is in.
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
}

impl Operation {
    /// A run that puts `target` on the host. `registered` is what the
    /// laptop's gateway holds for it: `None` on a host never added.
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

    /// The run saw the target committed: in activate's answer, or in the
    /// probe before it skipped to the status check.
    pub fn seen_commit(&self) -> bool {
        self.seen_commit
    }

    /// The credential this run minted, if any. Never registered unless the
    /// ready reply accepted it.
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

    /// Take what the current step found. An answer that does not fit the
    /// phase is a fault in whoever sent it, never a transition.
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
        let pin = match &self.registered {
            Some(registered) => Some(registered.gateway_id.clone()),
            None => reading.gateway_id.clone(),
        };
        let next = Self { pin, ..self };
        if reading.locked {
            next.to(Phase::Waiting)
        } else if reading.needs_repair {
            next.to(Phase::Repairing)
        } else if reading.current.as_ref() == Some(&next.target) {
            Self {
                seen_commit: true,
                ..next.to(Phase::StatusChecking)
            }
        } else {
            next.to(Phase::Fetching)
        }
    }

    fn status_read(self, reading: StatusReading) -> Self {
        // A fresh install has no gateway before its activate; the first id
        // seen is pinned then, and kept for the rest of the run.
        let pin = self.pin.clone().or_else(|| reading.gateway_id.clone());
        let next = Self { pin, ..self };
        if reading.gateway_id.is_none() || reading.gateway_id != next.pin {
            return next.refused(Cause::WrongGateway);
        }
        if reading.running.as_ref() != Some(&next.target) || reading.build_version.is_none() {
            return next.refused(Cause::HealthMismatch);
        }
        // An update keeps the credential the laptop already holds and goes
        // straight to the ready check (the model's Keeps); only a host never
        // added mints one.
        let phase = if next.registered.is_some() {
            Phase::ReadyChecking
        } else {
            Phase::Registering
        };
        Self {
            expected_build: reading.build_version,
            ..next.to(phase)
        }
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
#[path = "../../../tests/host_client/operation.rs"]
mod tests;
