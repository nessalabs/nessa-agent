use super::ports::{
    GatewayUnit, Held, HostDisk, HostFailure, LockRefusal, Pause, RunningGateway, StageFailure,
    UnitReadiness,
};
use crate::host_install::domain::{
    activate_start, repair_plan, retained_versions, ActivateStart, Data, HostState, Refusal,
    VersionName,
};
use crate::server::listen_record::ListenRecord;
use serde_json::{json, Value};
use std::path::Path;

pub type Outcome = Result<Value, (Refusal, String)>;

pub struct HostService<'a> {
    pub disk: &'a dyn HostDisk,
    pub unit: &'a dyn GatewayUnit,
    pub gateway: &'a dyn RunningGateway,
    pub pause: &'a dyn Pause,
}

fn io(failure: HostFailure) -> (Refusal, String) {
    (Refusal::IoFailed, failure.0)
}

fn refused(refusal: Refusal, detail: impl Into<String>) -> (Refusal, String) {
    (refusal, detail.into())
}

struct Call {
    state: HostState,
    _lock: Box<dyn Held>,
}

impl HostService<'_> {
    fn begin(&self) -> Result<Call, (Refusal, String)> {
        let machine = self.disk.machine_id().map_err(io)?;
        let state = self
            .disk
            .state()
            .map_err(io)?
            .unwrap_or_else(|| HostState::empty(machine.clone()));
        if state.machine != machine {
            return Err(refused(
                Refusal::SharedHome,
                format!("this install belongs to machine {}", state.machine),
            ));
        }
        if self.disk.desktop_unit_present().map_err(io)? {
            return Err(refused(
                Refusal::DesktopManaged,
                "the Nessa desktop app manages the gateway on this machine",
            ));
        }
        let lock = self.disk.lock_host().map_err(|refusal| match refusal {
            LockRefusal::Held => refused(Refusal::Locked, "another nessa service call is running"),
            _ => refused(Refusal::IoFailed, "host.lock could not be opened"),
        })?;
        let state = self
            .disk
            .state()
            .map_err(io)?
            .unwrap_or_else(|| HostState::empty(machine));
        Ok(Call { state, _lock: lock })
    }

    fn take_namespace(&self, create: bool) -> Result<Box<dyn Held>, (Refusal, String)> {
        self.disk
            .lock_namespace(create)
            .map_err(|refusal| match refusal {
                LockRefusal::Held => refused(
                    Refusal::NamespaceInUse,
                    "another gateway holds the namespace",
                ),
                LockRefusal::Missing => {
                    refused(Refusal::DataUnknown, "the data directory is missing")
                }
                LockRefusal::Failed => {
                    refused(Refusal::IoFailed, "gateway.lock could not be opened")
                }
            })
    }

    fn healthy(&self, version: &VersionName) -> Result<Option<Value>, (Refusal, String)> {
        for attempt in 0..self.pause.health_attempts() {
            if attempt > 0 {
                self.pause.pause();
            }
            if let Some(record) = self.gateway.listening().map_err(io)? {
                if self.gateway.serves(&record, version) {
                    return Ok(Some(listening_json(&record)));
                }
            }
        }
        Ok(None)
    }

    pub fn stage(&self, archive: &Path, sha256: &str, version: &str) -> Outcome {
        let call = self.begin()?;
        let name = VersionName::staged(version, sha256)
            .map_err(|error| refused(Refusal::BadBundle, error.to_string()))?;
        let already = self.disk.is_staged(&name).map_err(io)?;
        if !already {
            self.disk
                .stage(archive, sha256, &name)
                .map_err(|failure| match failure {
                    StageFailure::DigestMismatch => refused(
                        Refusal::DigestMismatch,
                        "the bundle's sha256 does not match",
                    ),
                    StageFailure::BadBundle(detail) => refused(Refusal::BadBundle, detail),
                    StageFailure::Io(failure) => io(failure),
                })?;
        }
        self.disk
            .write_state(&call.state.reserving(name.clone()))
            .map_err(io)?;
        Ok(json!({"version": name, "alreadyStaged": already}))
    }

    pub fn activate(&self, target: &str) -> Outcome {
        let call = self.begin()?;
        let target = VersionName::parse(target)
            .map_err(|error| refused(Refusal::NotReserved, error.to_string()))?;
        let staged = self.disk.is_staged(&target).map_err(io)?;
        let link = self.disk.link().map_err(io)?;
        let live = self.disk.live().map_err(io)?;
        let start = activate_start(&call.state, &target, staged, link.as_ref(), &live).map_err(
            |refusal| {
                refused(
                    refusal,
                    "activate needs the reserved version on settled data",
                )
            },
        )?;
        match self.unit.readiness().map_err(io)? {
            UnitReadiness::Ready => {}
            UnitReadiness::NoSystemd => {
                return Err(refused(
                    Refusal::NoSystemd,
                    "systemctl --user is not available",
                ))
            }
            UnitReadiness::LingerDisabled => {
                return Err(refused(
                    Refusal::LingerDisabled,
                    "run: sudo loginctl enable-linger $USER",
                ))
            }
        }
        let running = if self.unit.is_active().map_err(io)? {
            self.gateway.listening().map_err(io)?
        } else {
            None
        };
        if let Some(record) = &running {
            if !self.gateway.drain(record).map_err(io)? {
                return Err(refused(Refusal::Busy, "work is running on the gateway"));
            }
        }
        if start == ActivateStart::Update && !self.disk.room_for_copy().map_err(io)? {
            if let Some(record) = &running {
                self.gateway.reopen(record).map_err(io)?;
            }
            return Err(refused(
                Refusal::InsufficientSpace,
                "no room to copy the data before the update",
            ));
        }
        self.unit.install().map_err(io)?;
        self.unit.stop().map_err(io)?;
        let namespace = self.take_namespace(start == ActivateStart::FirstInstall)?;
        match start {
            ActivateStart::Update => self.disk.copy_live(&target).map_err(io)?,
            ActivateStart::FirstInstall => self.disk.create_live().map_err(io)?,
        }
        self.disk.mark_live(&target).map_err(io)?;
        self.disk.set_link(Some(&target)).map_err(io)?;
        drop(namespace);
        self.unit.start().map_err(io)?;
        if let Some(listening) = self.healthy(&target)? {
            let committed = call.state.committing(target.clone());
            self.disk.write_state(&committed).map_err(io)?;
            self.disk.drop_copies_except(&target).map_err(io)?;
            return Ok(json!({
                "activated": target,
                "previous": committed.previous,
                "listening": listening,
            }));
        }
        self.unit.stop().map_err(io)?;
        let namespace = self.take_namespace(false)?;
        self.disk.set_live_aside(target.as_str()).map_err(io)?;
        let current = call.state.current.clone();
        self.disk.set_link(current.as_ref()).map_err(io)?;
        if current.is_some() {
            self.disk.copy_in(&target).map_err(io)?;
        }
        drop(namespace);
        if let Some(current) = &current {
            self.unit.start().map_err(io)?;
            if self.healthy(current)?.is_none() {
                return Err(refused(
                    Refusal::NamespaceInUse,
                    "rolled back, but the previous version did not answer health",
                ));
            }
        }
        Err(refused(
            Refusal::HealthFailedRolledBack,
            format!("{target} did not answer health; the host is back as it was"),
        ))
    }

    pub fn repair(&self) -> Outcome {
        let call = self.begin()?;
        let link = self.disk.link().map_err(io)?;
        let live = self.disk.live().map_err(io)?;
        let copy = match &call.state.current {
            Some(current) => self
                .disk
                .copies()
                .map_err(io)?
                .into_iter()
                .find(|(_, data)| data.is_at(Some(current)))
                .map(|(name, _)| name),
            None => None,
        };
        let plan = repair_plan(&call.state, link.as_ref(), &live, copy)
            .map_err(|refusal| refused(refusal, "the live data matches no committed version"))?;
        if plan.changes_anything() || call.state.current.is_none() {
            self.unit.stop().map_err(io)?;
            let namespace = if plan.touches_data() && live != Data::Absent {
                Some(self.take_namespace(false)?)
            } else {
                None
            };
            if plan.set_aside {
                let name = match &live {
                    Data::At(at) => at.as_str().to_owned(),
                    _ => "unknown".to_owned(),
                };
                self.disk.set_live_aside(&name).map_err(io)?;
            }
            if plan.relink {
                self.disk
                    .set_link(call.state.current.as_ref())
                    .map_err(io)?;
            }
            if let Some(copy) = &plan.copy_in {
                self.disk.copy_in(copy).map_err(io)?;
            }
            drop(namespace);
        }
        let Some(current) = &call.state.current else {
            return Ok(json!({"repaired": plan.changes_anything(), "running": Value::Null}));
        };
        if self.unit.is_active().map_err(io)? {
            if let Some(record) = self.gateway.listening().map_err(io)? {
                self.gateway.reopen(&record).map_err(io)?;
            }
        } else {
            self.unit.install().map_err(io)?;
            self.unit.start().map_err(io)?;
        }
        match self.healthy(current)? {
            Some(listening) => Ok(json!({
                "repaired": plan.changes_anything(),
                "running": current,
                "listening": listening,
            })),
            None => Err(refused(
                Refusal::HealthFailed,
                format!("{current} did not answer health"),
            )),
        }
    }

    pub fn drain(&self) -> Outcome {
        let _call = self.begin()?;
        match self.gateway.listening().map_err(io)? {
            Some(record) if self.unit.is_active().map_err(io)? => {
                Ok(json!({"drained": self.gateway.drain(&record).map_err(io)?}))
            }
            _ => Ok(json!({"drained": true})),
        }
    }

    pub fn reopen(&self) -> Outcome {
        let _call = self.begin()?;
        if let Some(record) = self.gateway.listening().map_err(io)? {
            if self.unit.is_active().map_err(io)? {
                self.gateway.reopen(&record).map_err(io)?;
            }
        }
        Ok(json!({"reopened": true}))
    }

    pub fn prune(&self) -> Outcome {
        let call = self.begin()?;
        let link = self.disk.link().map_err(io)?;
        let kept = retained_versions(&call.state, link.as_ref());
        let mut removed = Vec::new();
        for version in self.disk.versions().map_err(io)? {
            if !kept.contains(&version) {
                self.disk.remove_version(&version).map_err(io)?;
                removed.push(version);
            }
        }
        self.disk.remove_leftovers().map_err(io)?;
        Ok(json!({"kept": kept, "removed": removed}))
    }

    pub fn uninstall(&self, purge: bool) -> Outcome {
        let call = self.begin()?;
        self.unit.uninstall().map_err(io)?;
        if !purge {
            let kept = call.state.unreserved();
            self.disk.write_state(&kept).map_err(io)?;
            let link = self.disk.link().map_err(io)?;
            let retained = retained_versions(&kept, link.as_ref());
            for version in self.disk.versions().map_err(io)? {
                if !retained.contains(&version) {
                    self.disk.remove_version(&version).map_err(io)?;
                }
            }
            self.disk.remove_leftovers().map_err(io)?;
            return Ok(json!({"uninstalled": true, "purged": false, "kept": kept.current}));
        }
        let _namespace = {
            match self.disk.lock_namespace(false) {
                Ok(held) => Some(held),
                Err(LockRefusal::Missing) => None,
                Err(LockRefusal::Held) => {
                    return Err(refused(
                        Refusal::NamespaceInUse,
                        "another gateway holds the namespace",
                    ))
                }
                Err(LockRefusal::Failed) => {
                    return Err(refused(
                        Refusal::IoFailed,
                        "gateway.lock could not be opened",
                    ))
                }
            }
        };
        self.disk.remove_install().map_err(io)?;
        Ok(json!({"uninstalled": true, "purged": true}))
    }

    fn serving(&self, call: &Call) -> Result<ListenRecord, (Refusal, String)> {
        let Some(current) = &call.state.current else {
            return Err(refused(Refusal::NotInstalled, "no version is installed"));
        };
        self.gateway
            .listening()
            .map_err(io)?
            .filter(|record| self.gateway.serves(record, current))
            .ok_or_else(|| refused(Refusal::GatewayNotRunning, "the gateway is not answering"))
    }

    pub fn login_code(&self) -> Outcome {
        let call = self.begin()?;
        let record = self.serving(&call)?;
        let answer = self.gateway.login_code(&record).map_err(io)?;
        Ok(json!({
            "gatewayId": record.gateway_id,
            "code": answer["code"],
            "credentialId": answer["credentialId"],
            "expiresAt": answer["expiresAt"],
        }))
    }

    pub fn credential(&self, gateway_id: &str, client: &str) -> Outcome {
        let call = self.begin()?;
        let record = self.serving(&call)?;
        if record.gateway_id != gateway_id {
            return Err(refused(
                Refusal::WrongGateway,
                format!("this host's gateway is {}", record.gateway_id),
            ));
        }
        let earlier = self.disk.client_credential(client).map_err(io)?;
        let issued = self.gateway.issue_credential(&record, client).map_err(io)?;
        self.disk
            .set_client_credential(client, &issued.credential_id)
            .map_err(io)?;
        if let Some(earlier) = earlier {
            self.gateway
                .revoke_credential(&record, &earlier)
                .map_err(io)?;
        }
        Ok(json!({
            "gatewayId": record.gateway_id,
            "credentialId": issued.credential_id,
            "credential": issued.secret,
        }))
    }

    pub fn identity(&self) -> Outcome {
        let record = self.gateway.listening().map_err(io)?;
        Ok(json!({
            "gatewayId": record.as_ref().map(|record| record.gateway_id.clone()),
            "buildVersion": record.as_ref().map(|record| record.build_version.clone()),
        }))
    }

    pub fn status(&self) -> Outcome {
        let machine = self.disk.machine_id().map_err(io)?;
        let state = self.disk.state().map_err(io)?;
        let link = self.disk.link().map_err(io)?;
        let live = self.disk.live().map_err(io)?;
        let current = state.as_ref().and_then(|state| state.current.clone());
        let active = self.unit.is_active().map_err(io)?;
        let readiness = self.unit.readiness().map_err(io)?;
        let record = self.gateway.listening().map_err(io)?;
        let serving = match (&record, &current) {
            (Some(record), Some(current)) if active => self.gateway.serves(record, current),
            _ => false,
        };
        let settled = link == current && live.is_at(current.as_ref());
        Ok(json!({
            "machine": machine,
            "sharedHome": state.as_ref().is_some_and(|state| state.machine != machine),
            "desktopManaged": self.disk.desktop_unit_present().map_err(io)?,
            "systemd": match readiness {
                UnitReadiness::Ready => "ready",
                UnitReadiness::NoSystemd => "no_systemd",
                UnitReadiness::LingerDisabled => "linger_disabled",
            },
            "current": current,
            "previous": state.as_ref().and_then(|state| state.previous.clone()),
            "pending": state.as_ref().and_then(|state| state.pending.clone()),
            "link": link,
            "data": data_json(&live),
            "needsRepair": !settled,
            "active": active,
            "serving": serving,
            "listening": record.as_ref().map(listening_json),
            "lastReceipt": self.disk.latest_receipt().map_err(io)?,
        }))
    }
}

fn data_json(data: &Data) -> Value {
    match data {
        Data::Absent => Value::Null,
        Data::Unmarked => json!("unmarked"),
        Data::At(version) => json!(version),
    }
}

fn listening_json(record: &crate::server::listen_record::ListenRecord) -> Value {
    json!({
        "gatewayId": record.gateway_id,
        "buildVersion": record.build_version,
        "socket": record.socket,
        "tcp": record.tcp,
        "pid": record.pid,
    })
}

#[cfg(all(test, target_os = "linux"))]
#[path = "../../../tests/host_install/service.rs"]
mod tests;
