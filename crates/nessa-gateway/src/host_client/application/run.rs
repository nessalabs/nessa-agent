use super::ports::{
    Bundles, Claims, GatewayCheck, HostLink, LinkFailure, LocalBundle, NewRemote, Program,
    ReadyFailure, Registry, RegistryFailure, Target, Waits,
};
use super::Receipt;
use crate::host_install::application::wire::Wire;
use nessa_host_core::client::{
    newer, Cause, Event, GatewayId, Next, Operation, Phase, Platform, ProbeReading, Registered,
    StatusReading,
};
use nessa_host_core::install::{Refusal, VersionName};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Add,
    Update,
}

struct Run<'a> {
    link: &'a mut dyn HostLink,
    bundles: &'a dyn Bundles,
    check: &'a dyn GatewayCheck,
    registry: &'a mut dyn Registry,
    waits: &'a dyn Waits,
    claims: &'a dyn Claims,
    held: Vec<Box<dyn std::any::Any>>,
    alias: &'a str,
    client: String,
    target: Target,
    version_named: bool,
    platform: Option<Platform>,
    probed_current: Option<VersionName>,
    bundle: Option<LocalBundle>,
    upload: Option<String>,
    socket: Option<String>,
    forward: Option<std::net::SocketAddr>,
    detail: String,
    registered_row: Option<super::RemoteRow>,
}

fn reading_of(status: &Value) -> Result<ProbeReading, String> {
    let current = match &status["current"] {
        Value::Null => None,
        Value::String(name) => {
            Some(VersionName::parse(name).map_err(|_| format!("status names version {name:?}"))?)
        }
        _ => return Err("status has no current".into()),
    };
    Ok(ProbeReading {
        locked: status["locked"] == Value::Bool(true),
        needs_repair: current.is_some()
            && (status["needsRepair"] == Value::Bool(true)
                || status["serving"] != Value::Bool(true)),
        gateway_id: status["listening"]["gatewayId"]
            .as_str()
            .and_then(GatewayId::parse),
        current,
    })
}

impl Run<'_> {
    fn host_refusal(&mut self, failure: LinkFailure) -> Event {
        self.detail = failure.detail().to_owned();
        match failure {
            LinkFailure::Ssh(cause, _) => Event::Dropped(cause),
            LinkFailure::Refused(Cause::Locked, _) => Event::Locked,
            other => Event::Refused(other.cause()),
        }
    }

    fn probe(&mut self) -> Event {
        let reading = match self.link.probe() {
            Ok(reading) => reading,
            Err(failure) => return self.host_refusal(failure),
        };
        self.platform = Some(reading.platform);
        let Some(status) = reading.status else {
            return Event::Probed(ProbeReading {
                locked: false,
                current: None,
                needs_repair: false,
                gateway_id: None,
            });
        };
        for (flag, refusal) in [
            ("sharedHome", Refusal::SharedHome),
            ("desktopManaged", Refusal::DesktopManaged),
        ] {
            if status[flag] == Value::Bool(true) {
                self.detail = format!("nessa service status reports {flag}");
                return Event::Refused(Cause::Host(refusal));
            }
        }
        match reading_of(&status) {
            Ok(reading) => {
                self.probed_current = reading.current.clone();
                Event::Probed(reading)
            }
            Err(detail) => {
                self.detail = detail;
                Event::Refused(Cause::Protocol)
            }
        }
    }

    fn fetch(&mut self) -> Event {
        if let Some(platform) = &self.platform {
            if let Err(refusal) = platform.runs(&self.target.bundle, self.target.glibc.as_deref()) {
                self.detail = refusal.0;
                return Event::Refused(Cause::UnsupportedPlatform);
            }
        }
        if let Some(current) = &self.probed_current {
            if !self.version_named && newer(current.version(), &self.target.version) {
                self.detail = format!(
                    "the host runs {}, newer than {}",
                    current.version(),
                    self.target.version
                );
                return Event::Refused(Cause::Downgrade);
            }
        }
        match self.bundles.fetch(&self.target) {
            Ok(bundle) => {
                self.bundle = Some(bundle);
                Event::Fetched
            }
            Err(detail) => {
                self.detail = detail;
                Event::Refused(Cause::BundleUnavailable)
            }
        }
    }

    fn upload(&mut self) -> Event {
        let Some(bundle) = self.bundle.clone() else {
            return Event::Refused(Cause::BundleUnavailable);
        };
        match self.link.upload(&bundle) {
            Ok(directory) => {
                self.upload = Some(directory);
                Event::Uploaded
            }
            Err(failure) => self.host_refusal(failure),
        }
    }

    fn installer(&self) -> Program {
        match &self.probed_current {
            Some(_) => Program::Current,
            None => Program::Uploaded(self.upload.clone().unwrap_or_default()),
        }
    }

    fn stage(&mut self) -> Event {
        let archive = format!("{}/bundle.tar.zst", self.upload.clone().unwrap_or_default());
        let (sha256, version) = (self.target.sha256.clone(), self.target.version.clone());
        let program = self.installer();
        match self.link.service(
            &program,
            &[
                "stage",
                "--archive",
                &archive,
                "--sha256",
                &sha256,
                "--version",
                &version,
            ],
        ) {
            Ok(_) => Event::Staged,
            Err(failure) => self.host_refusal(failure),
        }
    }

    fn activate(&mut self, target: &VersionName) -> Event {
        let program = self.installer();
        match self
            .link
            .service(&program, &["activate", "--version", target.as_str()])
        {
            Ok(_) => Event::Activated,
            Err(LinkFailure::Refused(Cause::Busy, detail)) => {
                self.detail = detail;
                Event::Busy
            }
            Err(LinkFailure::Refused(Cause::HealthFailedRolledBack, detail)) => {
                self.detail = detail;
                Event::RolledBack
            }
            Err(failure) => self.host_refusal(failure),
        }
    }

    fn status(&mut self) -> Event {
        let status = match self.link.service(&Program::Current, &["status"]) {
            Ok(status) => status,
            Err(failure) => return self.host_refusal(failure),
        };
        let serving =
            status["serving"] == Value::Bool(true) && status["needsRepair"] != Value::Bool(true);
        self.socket = status["listening"]["socket"].as_str().map(str::to_owned);
        Event::StatusRead(StatusReading {
            gateway_id: status["listening"]["gatewayId"]
                .as_str()
                .and_then(GatewayId::parse),
            running: status["current"]
                .as_str()
                .filter(|_| serving)
                .and_then(|name| VersionName::parse(name).ok()),
            build_version: status["listening"]["buildVersion"]
                .as_str()
                .map(str::to_owned),
        })
    }

    fn mint(&mut self, gateway: &GatewayId) -> Event {
        let client = self.client.clone();
        match self.link.service(
            &Program::Current,
            &[
                "credential",
                "--gateway",
                gateway.as_str(),
                "--client",
                &client,
            ],
        ) {
            Ok(answer) => match (
                answer["gatewayId"].as_str().and_then(GatewayId::parse),
                answer["credential"].as_str(),
            ) {
                (Some(gateway_id), Some(credential)) => Event::Minted {
                    gateway_id,
                    credential: credential.to_owned(),
                },
                _ => {
                    self.detail = "credential answered no gateway or credential".into();
                    Event::Refused(Cause::Protocol)
                }
            },
            Err(failure) => self.host_refusal(failure),
        }
    }

    fn ready(&mut self, credential: &str) -> Event {
        let address = match self.forward {
            Some(address) => address,
            None => {
                let Some(socket) = self.socket.clone() else {
                    self.detail = "the gateway published no unix socket".into();
                    return Event::Refused(Cause::Host(Refusal::DesktopGatewayNoSocket));
                };
                match self.link.forward(&socket) {
                    Ok(address) => {
                        self.forward = Some(address);
                        address
                    }
                    Err(failure) => return self.host_refusal(failure),
                }
            }
        };
        match self.check.ready(address, credential) {
            Ok((gateway_id, build_version)) => Event::ReadyAnswered {
                gateway_id,
                build_version,
            },
            Err(ReadyFailure::Refused) => Event::ReadyRefused,
            Err(ReadyFailure::Unreachable(detail)) => {
                self.detail = detail;
                Event::Dropped(Cause::SshFailed)
            }
        }
    }

    fn claim(&mut self, gateway_id: &GatewayId) -> Event {
        match self.claims.hold(gateway_id) {
            Ok(held) => self.held.push(held),
            Err(detail) => {
                self.detail = detail;
                return Event::Refused(Cause::Locked);
            }
        }
        match self.registry.list() {
            Ok(rows) => match rows
                .into_iter()
                .find(|row| row.gateway_id == gateway_id.as_str() && row.ssh_alias != self.alias)
            {
                Some(row) => {
                    self.detail = format!(
                        "{} reaches gateway {gateway_id}, already added as {}",
                        self.alias, row.ssh_alias
                    );
                    Event::AlreadyAdded
                }
                None => Event::Claimed,
            },
            Err(RegistryFailure::WrongGateway) => Event::Refused(Cause::WrongGateway),
            Err(RegistryFailure::Unavailable(detail)) => {
                self.detail = detail;
                Event::Refused(Cause::LaptopGateway)
            }
        }
    }

    fn register(&mut self, confirmed: &nessa_host_core::client::Confirmed) -> Event {
        match self.registry.add(NewRemote {
            ssh_alias: self.alias.to_owned(),
            gateway_id: confirmed.gateway_id.as_str().to_owned(),
            build_version: confirmed.build_version.clone(),
            credential: confirmed.credential.clone(),
        }) {
            Ok(row) => {
                self.registered_row = Some(row);
                Event::Registered
            }
            Err(RegistryFailure::WrongGateway) => {
                self.detail = format!("{} is registered for another gateway", self.alias);
                Event::Refused(Cause::WrongGateway)
            }
            Err(RegistryFailure::Unavailable(detail)) => {
                self.detail = detail;
                Event::Refused(Cause::LaptopGateway)
            }
        }
    }

    fn step(&mut self, operation: &Operation) -> Option<Event> {
        Some(match operation.next() {
            Next::Probe => self.probe(),
            Next::Claim { gateway_id } => self.claim(&gateway_id),
            Next::Wait => {
                if self.waits.wait() {
                    Event::FlockFree
                } else {
                    self.detail = "another nessa service call still holds the host".into();
                    Event::WaitRanOut
                }
            }
            Next::Repair => {
                let program = match operation_current(self) {
                    Some(version) => Program::Version(version),
                    None => Program::Current,
                };
                match self.link.service(&program, &["repair"]) {
                    Ok(_) => Event::Repaired,
                    Err(failure) => self.host_refusal(failure),
                }
            }
            Next::Fetch => self.fetch(),
            Next::Upload => self.upload(),
            Next::Stage => self.stage(),
            Next::Activate => self.activate(operation.target()),
            Next::Status => self.status(),
            Next::Mint { gateway_id } => self.mint(&gateway_id),
            Next::Ready { credential } => self.ready(&credential),
            Next::Register(confirmed) => self.register(&confirmed),
            Next::Finished => return None,
        })
    }
}

fn operation_current(run: &Run<'_>) -> Option<String> {
    run.probed_current
        .as_ref()
        .map(|version| version.as_str().to_owned())
}

fn refused(operation: &str, alias: &str, cause: Cause, detail: String) -> Receipt {
    Receipt::refused(operation, alias, cause, detail)
}

#[allow(clippy::too_many_arguments)]
pub fn install(
    kind: Kind,
    alias: &str,
    version_named: bool,
    link: &mut dyn HostLink,
    bundles: &dyn Bundles,
    check: &dyn GatewayCheck,
    registry: &mut dyn Registry,
    waits: &dyn Waits,
    claims: &dyn Claims,
) -> Receipt {
    let operation_name = match kind {
        Kind::Add => "add",
        Kind::Update => "update",
    };
    let fail = |failure: RegistryFailure| match failure {
        RegistryFailure::WrongGateway => (Cause::WrongGateway, String::new()),
        RegistryFailure::Unavailable(detail) => (Cause::LaptopGateway, detail),
    };
    let rows = match registry.list() {
        Ok(rows) => rows,
        Err(failure) => {
            let (cause, detail) = fail(failure);
            return refused(operation_name, alias, cause, detail);
        }
    };
    let row = rows.into_iter().find(|row| row.ssh_alias == alias);
    if kind == Kind::Update && row.is_none() {
        return refused(operation_name, alias, Cause::NotAdded, String::new());
    }
    let registered = match &row {
        Some(row) => match (
            registry.credential(&row.id),
            GatewayId::parse(&row.gateway_id),
        ) {
            (Ok(credential), Some(gateway_id)) => Some(Registered {
                gateway_id,
                credential,
            }),
            (Err(failure), _) => {
                let (cause, detail) = fail(failure);
                return refused(operation_name, alias, cause, detail);
            }
            (Ok(_), None) => {
                return refused(
                    operation_name,
                    alias,
                    Cause::LaptopGateway,
                    "the registry names no gateway id".into(),
                )
            }
        },
        None => None,
    };
    let client = match registry.client_key() {
        Ok(client) => client,
        Err(failure) => {
            let (cause, detail) = fail(failure);
            return refused(operation_name, alias, cause, detail);
        }
    };
    let platform = match link.platform() {
        Ok(platform) => platform,
        Err(failure) => {
            return refused(
                operation_name,
                alias,
                failure.cause(),
                failure.detail().to_owned(),
            )
        }
    };
    if let Err(refusal) = platform.bundle_target() {
        return refused(operation_name, alias, Cause::UnsupportedPlatform, refusal.0);
    }
    let target = match bundles.target(&platform) {
        Ok(target) => target,
        Err(detail) => return refused(operation_name, alias, Cause::BundleUnavailable, detail),
    };
    let name = match VersionName::staged(&target.version, &target.sha256) {
        Ok(name) => name,
        Err(error) => {
            return refused(
                operation_name,
                alias,
                Cause::BundleUnavailable,
                error.to_string(),
            )
        }
    };
    let mut run = Run {
        link,
        bundles,
        check,
        registry,
        waits,
        claims,
        held: Vec::new(),
        alias,
        client,
        target,
        version_named,
        platform: None,
        probed_current: None,
        bundle: None,
        upload: None,
        socket: None,
        forward: None,
        detail: String::new(),
        registered_row: row,
    };
    let mut operation = Operation::start(name.clone(), registered);
    while let Some(event) = run.step(&operation) {
        operation = match operation.apply(event) {
            Ok(next) => next,
            Err(unexpected) => {
                return refused(
                    operation_name,
                    alias,
                    Cause::Protocol,
                    format!("{unexpected:?}"),
                )
            }
        };
    }
    if let Some(upload) = run.upload.clone() {
        run.link.discard(&upload);
        if operation.phase() == Phase::Done {
            let _ = run.link.service(&Program::Current, &["prune"]);
        }
    }
    match operation.phase() {
        Phase::Done => {
            let row = run.registered_row.as_ref();
            Receipt::ok(
                operation_name,
                alias,
                json!({
                    "outcome": "done",
                    "version": name.version(),
                    "installed": name.wire(),
                    "gatewayId": operation.pin().map(GatewayId::as_str),
                    "buildVersion": operation.confirmed().map(|c| c.build_version.clone()),
                    "id": row.map(|row| row.id.clone()),
                    "localPort": row.map(|row| row.local_port),
                }),
            )
        }
        Phase::RolledBack => refused(
            operation_name,
            alias,
            Cause::HealthFailedRolledBack,
            run.detail,
        ),
        Phase::Refused(cause) => refused(operation_name, alias, cause, run.detail),
        other => refused(
            operation_name,
            alias,
            Cause::Protocol,
            format!("the run stopped in {other:?}"),
        ),
    }
}

#[cfg(test)]
#[path = "../../../tests/host_client/run.rs"]
mod tests;
