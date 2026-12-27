use super::audit::{HostAudit, Initiator, Transition};
use super::ports::{
    GatewayUnit, Held, HostDisk, HostFailure, LockRefusal, Pause, Revoked, RunningGateway,
    StageFailure, UnitReadiness,
};
use super::wire::Wire;
use nessa_gateway::server::listen_record::ListenRecord;
use nessa_host_core::install::{
    activate_start, repair_plan, retained_versions, ActivateStart, Data, HostState, Refusal,
    VersionName,
};
use serde_json::{json, Value};
use std::path::Path;

pub type Outcome = Result<Value, (Refusal, String)>;

pub struct HostService<'a> {
    pub disk: &'a dyn HostDisk,
    pub unit: &'a dyn GatewayUnit,
    pub gateway: &'a dyn RunningGateway,
    pub pause: &'a dyn Pause,
    pub audit: &'a dyn HostAudit,
    pub nonce: &'a str,
    pub initiator: &'a Initiator,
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

    pub fn stage(&self, archive: &Path, sha256: &str, version: &str) -> Outcome {
        self.audited(
            "stage",
            json!({"archive": archive.display().to_string(), "sha256": sha256, "version": version}),
            |call| self.stage_in(call, archive, sha256, version),
        )
    }

    pub fn activate(&self, target: &str) -> Outcome {
        self.audited("activate", json!({"version": target}), |call| {
            self.activate_in(call, target)
        })
    }

    pub fn repair(&self) -> Outcome {
        self.audited("repair", json!({}), |call| self.repair_in(call))
    }

    pub fn drain(&self) -> Outcome {
        self.audited("drain", json!({}), |call| self.drain_in(call))
    }

    pub fn reopen(&self) -> Outcome {
        self.audited("reopen", json!({}), |call| self.reopen_in(call))
    }

    pub fn prune(&self) -> Outcome {
        self.audited("prune", json!({}), |call| self.prune_in(call))
    }

    pub fn uninstall(&self, purge: bool, gateway: Option<&str>) -> Outcome {
        self.audited(
            "uninstall",
            json!({"purge": purge, "gateway": gateway}),
            |call| {
                if let Some(expected) = gateway {
                    self.expect_gateway(expected)?;
                }
                self.uninstall_in(call, purge)
            },
        )
    }

    fn expect_gateway(&self, expected: &str) -> Result<(), (Refusal, String)> {
        match self.gateway.listening().map_err(io)? {
            Some(record) if record.gateway_id == expected => Ok(()),
            Some(record) => Err(refused(
                Refusal::WrongGateway,
                format!("this host's gateway is {}", record.gateway_id),
            )),
            None => Err(refused(
                Refusal::WrongGateway,
                "this host shows no gateway id; remove the host without --uninstall",
            )),
        }
    }

    pub fn login_code(&self) -> Outcome {
        self.audited("login-code", json!({}), |call| self.login_code_in(call))
    }

    pub fn revoke(&self, credential_id: &str) -> Outcome {
        self.audited("revoke", json!({"credential": credential_id}), |call| {
            self.revoke_in(call, credential_id)
        })
    }

    pub fn credential(&self, gateway_id: &str, client: &str) -> Outcome {
        self.audited(
            "credential",
            json!({"gateway": gateway_id, "client": client}),
            |call| self.credential_in(call, gateway_id, client),
        )
    }

    fn audited(
        &self,
        operation: &str,
        arguments: Value,
        body: impl FnOnce(&Call) -> Outcome,
    ) -> Outcome {
        let mut transition = Transition::new(self.nonce, operation, arguments, self.initiator);
        let call = match self.begin() {
            Ok(call) => call,
            Err(refusal) => {
                let outcome = Err(refusal);
                transition.outcome(&outcome);
                return self.kept(self.audit.open(self.nonce, &transition.record()), outcome);
            }
        };
        transition.before(self.snapshot());
        if let Err(failure) = self.audit.open(self.nonce, &transition.record()) {
            return Err(refused(
                Refusal::ReceiptNotKept,
                format!(
                    "nothing was changed; the receipt could not be written: {}",
                    failure.0
                ),
            ));
        }
        let outcome = body(&call);
        transition.after(self.snapshot());
        transition.outcome(&outcome);
        let outcome = self.kept(self.audit.close(self.nonce, &transition.record()), outcome);
        drop(call);
        outcome
    }

    fn kept(&self, written: Result<(), HostFailure>, outcome: Outcome) -> Outcome {
        match written {
            Ok(()) => outcome,
            Err(failure) => {
                let what = match &outcome {
                    Ok(_) => "the call finished".to_owned(),
                    Err((refusal, detail)) => {
                        format!("the call was refused ({}: {detail})", refusal.code())
                    }
                };
                Err(refused(
                    Refusal::ReceiptNotKept,
                    format!(
                        "{what}, but its receipt could not be written: {}",
                        failure.0
                    ),
                ))
            }
        }
    }

    fn snapshot(&self) -> Value {
        fn read(value: Result<Value, HostFailure>) -> Value {
            value.unwrap_or_else(|failure| json!({"unreadable": failure.0}))
        }
        json!({
            "state": read(self.disk.state().map(|state| state.map_or(Value::Null, |state| json!({
                "current": state.current.wire(),
                "previous": state.previous.wire(),
                "pending": state.pending.wire(),
            })))),
            "link": read(self.disk.link().map(|link| link.wire())),
            "data": read(self.disk.live().map(|data| data_json(&data))),
            "copy": read(self.disk.copy().map(|data| data_json(&data))),
            "versions": read(self.disk.versions().map(|versions| versions.wire())),
        })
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

    fn stage_in(&self, call: &Call, archive: &Path, sha256: &str, version: &str) -> Outcome {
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
        Ok(json!({"version": name.wire(), "alreadyStaged": already}))
    }

    fn activate_in(&self, call: &Call, target: &str) -> Outcome {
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
        if let Err(failure) = self.stop_for(&start) {
            if let Some(record) = &running {
                self.gateway.reopen(record).map_err(io)?;
            }
            return Err(failure);
        }
        match self.switch(call, &target, &start) {
            Err((Refusal::IoFailed, detail)) => Err(self.recovered(call, detail)),
            outcome => outcome,
        }
    }

    fn recovered(&self, call: &Call, detail: String) -> (Refusal, String) {
        match self.repair_in(call) {
            Ok(_) => (
                Refusal::IoFailed,
                format!("{detail}; repair put the committed version back"),
            ),
            Err((_, repair)) => (
                Refusal::IoFailed,
                format!("{detail}; repair also failed: {repair}"),
            ),
        }
    }

    fn switch(&self, call: &Call, target: &VersionName, start: &ActivateStart) -> Outcome {
        let target = target.clone();
        let namespace = self.take_namespace(*start == ActivateStart::FirstInstall)?;
        match *start {
            ActivateStart::Update => self.disk.copy_live().map_err(io)?,
            ActivateStart::FirstInstall => self.disk.create_live().map_err(io)?,
        }
        self.disk.mark_live(&target).map_err(io)?;
        self.disk.set_link(Some(&target)).map_err(io)?;
        drop(namespace);
        self.unit.start().map_err(io)?;
        if let Some(listening) = self.healthy(&target)? {
            let committed = call.state.committing(target.clone());
            self.disk.write_state(&committed).map_err(io)?;
            return Ok(json!({
                "activated": target.wire(),
                "previous": committed.previous.wire(),
                "listening": listening,
            }));
        }
        self.unit.stop().map_err(io)?;
        let namespace = self.take_namespace(false)?;
        self.disk.set_live_aside(target.as_str()).map_err(io)?;
        let current = call.state.current.clone();
        self.disk.set_link(current.as_ref()).map_err(io)?;
        if current.is_some() {
            self.disk.copy_in().map_err(io)?;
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

    fn stop_for(&self, start: &ActivateStart) -> Result<(), (Refusal, String)> {
        if *start == ActivateStart::Update && !self.disk.room_for_copy().map_err(io)? {
            return Err(refused(
                Refusal::InsufficientSpace,
                "no room to copy the data before the update",
            ));
        }
        self.unit.install().map_err(io)?;
        self.unit.stop().map_err(io)
    }

    fn repair_in(&self, call: &Call) -> Outcome {
        let state = self
            .disk
            .state()
            .map_err(io)?
            .unwrap_or_else(|| call.state.clone());
        let link = self.disk.link().map_err(io)?;
        let live = self.disk.live().map_err(io)?;
        let copy_holds_current = self.disk.copy().map_err(io)?.is_at(state.current.as_ref());
        let plan = repair_plan(&state, link.as_ref(), &live, copy_holds_current)
            .map_err(|refusal| refused(refusal, "the live data matches no committed version"))?;
        if plan.changes_anything() || state.current.is_none() {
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
                self.disk.set_link(state.current.as_ref()).map_err(io)?;
            }
            if plan.copy_in {
                self.disk.copy_in().map_err(io)?;
            }
            drop(namespace);
        }
        let Some(current) = &state.current else {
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
                "running": current.wire(),
                "listening": listening,
            })),
            None => Err(refused(
                Refusal::HealthFailed,
                format!("{current} did not answer health"),
            )),
        }
    }

    fn drain_in(&self, _call: &Call) -> Outcome {
        match self.gateway.listening().map_err(io)? {
            Some(record) if self.unit.is_active().map_err(io)? => {
                Ok(json!({"drained": self.gateway.drain(&record).map_err(io)?}))
            }
            _ => Ok(json!({"drained": true})),
        }
    }

    fn reopen_in(&self, _call: &Call) -> Outcome {
        if let Some(record) = self.gateway.listening().map_err(io)? {
            if self.unit.is_active().map_err(io)? {
                self.gateway.reopen(&record).map_err(io)?;
            }
        }
        Ok(json!({"reopened": true}))
    }

    fn prune_in(&self, call: &Call) -> Outcome {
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
        Ok(json!({"kept": kept.wire(), "removed": removed.wire()}))
    }

    fn uninstall_in(&self, call: &Call, purge: bool) -> Outcome {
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
            return Ok(json!({"uninstalled": true, "purged": false, "kept": kept.current.wire()}));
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

    fn login_code_in(&self, call: &Call) -> Outcome {
        let record = self.serving(call)?;
        let answer = self.gateway.login_code(&record).map_err(io)?;
        Ok(json!({
            "gatewayId": record.gateway_id,
            "code": answer["code"],
            "credentialId": answer["credentialId"],
            "expiresAtSeconds": answer["expiresAtSeconds"],
        }))
    }

    fn revoke_in(&self, call: &Call, credential_id: &str) -> Outcome {
        let record = self.serving(call)?;
        let revoked = self
            .gateway
            .revoke_credential(&record, credential_id)
            .map_err(io)?;
        Ok(json!({
            "gatewayId": record.gateway_id,
            "revoked": credential_id,
            "issued": revoked == Revoked::Revoked,
        }))
    }

    fn credential_in(&self, call: &Call, gateway_id: &str, client: &str) -> Outcome {
        let record = self.serving(call)?;
        if record.gateway_id != gateway_id {
            return Err(refused(
                Refusal::WrongGateway,
                format!("this host's gateway is {}", record.gateway_id),
            ));
        }
        let issued = self.gateway.issue_credential(&record, client).map_err(io)?;
        let mut revoked = Vec::new();
        for earlier in self
            .gateway
            .client_credentials(&record, client)
            .map_err(io)?
            .into_iter()
            .filter(|id| *id != issued.credential_id)
        {
            self.gateway
                .revoke_credential(&record, &earlier)
                .map_err(io)?;
            revoked.push(earlier);
        }
        Ok(json!({
            "gatewayId": record.gateway_id,
            "credentialId": issued.credential_id,
            "credential": issued.secret,
            "revoked": revoked,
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
            "locked": self.disk.host_locked().map_err(io)?,
            "machine": machine,
            "sharedHome": state.as_ref().is_some_and(|state| state.machine != machine),
            "desktopManaged": self.disk.desktop_unit_present().map_err(io)?,
            "systemd": match readiness {
                UnitReadiness::Ready => "ready",
                UnitReadiness::NoSystemd => "no_systemd",
                UnitReadiness::LingerDisabled => "linger_disabled",
            },
            "current": current.wire(),
            "previous": state.as_ref().and_then(|state| state.previous.as_ref()).wire(),
            "pending": state.as_ref().and_then(|state| state.pending.as_ref()).wire(),
            "link": link.wire(),
            "data": data_json(&live),
            "needsRepair": !settled,
            "active": active,
            "serving": serving,
            "listening": record.as_ref().map(listening_json),
            "lastReceipt": self.audit.latest().map_err(io)?,
        }))
    }
}

fn data_json(data: &Data) -> Value {
    match data {
        Data::Absent => Value::Null,
        Data::Unmarked => json!("unmarked"),
        Data::At(version) => version.wire(),
    }
}

fn listening_json(record: &nessa_gateway::server::listen_record::ListenRecord) -> Value {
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
