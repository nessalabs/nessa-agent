use super::*;
use crate::host_client::application::{HostReading, Receipt, RemoteRow};
use nessa_host_core::client::Platform;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::rc::Rc;

const SHA: &str = "bbbbbbbb00000000000000000000000000000000000000000000000000000000";

fn target_name() -> String {
    format!("0.2.2-{}", &SHA[..8])
}

#[derive(Default)]
pub(super) struct Host {
    pub current: Option<String>,
    pub gateway: String,
    pub serving: bool,
    pub credentials: Vec<String>,
    pub mints: u32,
    pub locked_probes: u32,
    pub activate: Option<Cause>,
    pub drop_on: Option<&'static str>,
    pub calls: Vec<String>,
    pub programs: Vec<Program>,
    pub machine: Option<String>,
}

impl Host {
    fn platform(&self) -> Platform {
        Platform {
            system: "Linux".into(),
            machine: self.machine.clone().unwrap_or_else(|| "x86_64".into()),
            libc: "glibc 2.35".into(),
        }
    }
}

pub(super) struct Link(pub Rc<RefCell<Host>>);

impl Link {
    pub fn fresh() -> Self {
        Self(Rc::new(RefCell::new(Host {
            gateway: "g1".into(),
            ..Host::default()
        })))
    }

    pub fn running(version: &str) -> Self {
        Self(Rc::new(RefCell::new(Host {
            current: Some(version.into()),
            gateway: "g1".into(),
            serving: true,
            credentials: vec!["held".into()],
            ..Host::default()
        })))
    }

    fn status(&self) -> Value {
        let host = self.0.borrow();
        json!({
            "locked": host.locked_probes > 0,
            "current": host.current,
            "serving": host.serving,
            "needsRepair": false,
            "sharedHome": false,
            "desktopManaged": false,
            "listening": host.current.as_ref().map(|current| json!({
                "gatewayId": host.gateway,
                "buildVersion": current.rsplit_once('-').map(|(v, _)| v).unwrap_or(current),
                "socket": "/run/user/1/nessa/abc/gateway.sock",
            })),
        })
    }
}

impl HostLink for Link {
    fn platform(&mut self) -> Result<Platform, LinkFailure> {
        if self.0.borrow().drop_on == Some("platform") {
            return Err(LinkFailure::Ssh(
                Cause::NeedsInteractiveAuth,
                "Permission denied".into(),
            ));
        }
        Ok(self.0.borrow().platform())
    }

    fn probe(&mut self) -> Result<HostReading, LinkFailure> {
        if self.0.borrow().drop_on == Some("probe") {
            return Err(LinkFailure::Ssh(
                Cause::NeedsInteractiveAuth,
                "Permission denied".into(),
            ));
        }
        let status = self.0.borrow().current.is_some().then(|| self.status());
        let mut host = self.0.borrow_mut();
        host.locked_probes = host.locked_probes.saturating_sub(1);
        Ok(HostReading {
            platform: host.platform(),
            status: status.or_else(|| (host.locked_probes > 0).then(|| json!({"locked": true}))),
        })
    }

    fn upload(&mut self, _: &LocalBundle) -> Result<String, LinkFailure> {
        self.0.borrow_mut().calls.push("upload".into());
        Ok("/home/u/.nessa/host/uploads/u.1".into())
    }

    fn service(&mut self, program: &Program, args: &[&str]) -> Result<Value, LinkFailure> {
        let verb = args[0];
        {
            let mut host = self.0.borrow_mut();
            host.calls.push(verb.to_owned());
            host.programs.push(program.clone());
            if host.drop_on == Some(verb) {
                return Err(LinkFailure::Ssh(
                    Cause::SshFailed,
                    "Connection closed".into(),
                ));
            }
        }
        match verb {
            "stage" => Ok(json!({"version": target_name()})),
            "activate" => {
                let outcome = self.0.borrow().activate;
                match outcome {
                    Some(cause) => Err(LinkFailure::Refused(cause, "said no".into())),
                    None => {
                        let mut host = self.0.borrow_mut();
                        host.current = Some(args[2].to_owned());
                        host.serving = true;
                        Ok(json!({"activated": args[2]}))
                    }
                }
            }
            "status" => Ok(self.status()),
            "credential" => {
                let mut host = self.0.borrow_mut();
                if args[2] != host.gateway {
                    return Err(LinkFailure::Refused(Cause::WrongGateway, "other".into()));
                }
                host.mints += 1;
                let credential = format!("minted-{}", host.mints);
                host.credentials = vec![credential.clone()];
                Ok(json!({"gatewayId": host.gateway, "credential": credential}))
            }
            "prune" => Ok(json!({})),
            "repair" => Ok(json!({})),
            other => panic!("unexpected call {other}"),
        }
    }

    fn forward(&mut self, socket: &str) -> Result<SocketAddr, LinkFailure> {
        self.0.borrow_mut().calls.push(format!("forward {socket}"));
        Ok("127.0.0.1:40000".parse().unwrap())
    }

    fn unforward(&mut self) {}

    fn discard(&mut self, _: &str) {}
}

pub(super) struct Check(pub Rc<RefCell<Host>>);

impl GatewayCheck for Check {
    fn ready(&self, _: SocketAddr, credential: &str) -> Result<(GatewayId, String), ReadyFailure> {
        let host = self.0.borrow();
        if !host.credentials.iter().any(|held| held == credential) {
            return Err(ReadyFailure::Refused);
        }
        let build = host
            .current
            .as_ref()
            .and_then(|current| current.rsplit_once('-').map(|(v, _)| v.to_owned()))
            .unwrap_or_default();
        Ok((GatewayId::parse(&host.gateway).unwrap(), build))
    }
}

pub(super) struct Bundle;

impl Bundles for Bundle {
    fn target(&self, platform: &Platform) -> Result<Target, String> {
        Ok(Target {
            bundle: platform
                .bundle_target()
                .map_err(|refusal| refusal.0)?
                .into(),
            version: "0.2.2".into(),
            sha256: SHA.into(),
            glibc: Some("2.28".into()),
        })
    }
    fn fetch(&self, _: &Target) -> Result<LocalBundle, String> {
        Ok(LocalBundle {
            archive: "/tmp/b.tar.zst".into(),
            program: "/tmp/nessa".into(),
        })
    }
}

#[derive(Default)]
pub(super) struct Laptop {
    pub rows: Vec<RemoteRow>,
    pub credentials: Vec<(String, String)>,
    pub down: bool,
}

impl Registry for Laptop {
    fn list(&mut self) -> Result<Vec<RemoteRow>, RegistryFailure> {
        if self.down {
            return Err(RegistryFailure::Unavailable("connection refused".into()));
        }
        Ok(self.rows.clone())
    }
    fn credential(&mut self, id: &str) -> Result<String, RegistryFailure> {
        Ok(self
            .credentials
            .iter()
            .find(|(row, _)| row == id)
            .map(|(_, credential)| credential.clone())
            .unwrap_or_default())
    }
    fn add(&mut self, remote: NewRemote) -> Result<RemoteRow, RegistryFailure> {
        if let Some(row) = self
            .rows
            .iter()
            .find(|row| row.ssh_alias == remote.ssh_alias)
        {
            if row.gateway_id != remote.gateway_id {
                return Err(RegistryFailure::WrongGateway);
            }
        }
        self.rows.retain(|row| row.ssh_alias != remote.ssh_alias);
        let row = RemoteRow {
            id: format!("r-{}", remote.ssh_alias),
            ssh_alias: remote.ssh_alias,
            gateway_id: remote.gateway_id,
            build_version: remote.build_version,
            local_port: 51234,
            added_at: 1,
        };
        self.credentials.retain(|(id, _)| id != &row.id);
        self.credentials.push((row.id.clone(), remote.credential));
        self.rows.push(row.clone());
        Ok(row)
    }
    fn remove(&mut self, id: &str) -> Result<(), RegistryFailure> {
        self.rows.retain(|row| row.id != id);
        Ok(())
    }
    fn client_key(&mut self) -> Result<String, RegistryFailure> {
        Ok("laptop-1".into())
    }
}

pub(super) struct Patience(pub RefCell<VecDeque<bool>>);

impl Waits for Patience {
    fn wait(&self) -> bool {
        self.0.borrow_mut().pop_front().unwrap_or(true)
    }
}

#[derive(Default)]
pub(super) struct Claimed(pub RefCell<Vec<String>>);

impl Claims for Claimed {
    fn hold(&self, gateway_id: &GatewayId) -> Result<Box<dyn std::any::Any>, String> {
        self.0.borrow_mut().push(gateway_id.as_str().to_owned());
        Ok(Box::new(()))
    }
}

fn run_as(
    alias: &str,
    kind: Kind,
    link: &mut Link,
    laptop: &mut Laptop,
    waits: &[bool],
) -> Receipt {
    let patience = Patience(RefCell::new(waits.iter().copied().collect()));
    let check = Check(link.0.clone());
    install(
        kind,
        alias,
        false,
        link,
        &Bundle,
        &check,
        laptop,
        &patience,
        &Claimed::default(),
    )
}

fn run(kind: Kind, link: &mut Link, laptop: &mut Laptop, waits: &[bool]) -> Receipt {
    run_as("box", kind, link, laptop, waits)
}

#[test]
fn a_second_name_for_a_host_already_added_is_refused_and_mints_nothing() {
    let mut link = Link::fresh();
    let mut laptop = Laptop::default();
    assert!(run(Kind::Add, &mut link, &mut laptop, &[]).is_ok());
    let credential = laptop.credentials[0].1.clone();
    link.0.borrow_mut().calls.clear();
    let receipt = run_as("box-alt", Kind::Add, &mut link, &mut laptop, &[]);
    assert_eq!(receipt.refusal(), Some("already_added"), "{receipt:?}");
    let host = link.0.borrow();
    assert!(host.calls.is_empty(), "{:?}", host.calls);
    assert_eq!(host.mints, 1);
    assert_eq!(laptop.rows.len(), 1);
    assert_eq!(laptop.credentials[0].1, credential);
}

#[test]
fn a_fresh_install_claims_the_gateway_status_names_before_it_mints() {
    let mut link = Link::fresh();
    let mut laptop = Laptop::default();
    let patience = Patience(RefCell::new(VecDeque::new()));
    let check = Check(link.0.clone());
    let claims = Claimed::default();
    let receipt = install(
        Kind::Add,
        "box",
        false,
        &mut link,
        &Bundle,
        &check,
        &mut laptop,
        &patience,
        &claims,
    );
    assert!(receipt.is_ok(), "{receipt:?}");
    assert_eq!(*claims.0.borrow(), ["g1"]);
}

#[test]
fn add_on_a_fresh_host_installs_mints_checks_and_registers() {
    let mut link = Link::fresh();
    let mut laptop = Laptop::default();
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
    assert!(receipt.is_ok(), "{receipt:?}");
    assert_eq!(receipt.body()["gatewayId"], "g1");
    assert_eq!(receipt.body()["localPort"], 51234);
    let host = link.0.borrow();
    assert_eq!(
        host.calls,
        [
            "upload",
            "stage",
            "activate",
            "status",
            "credential",
            "forward /run/user/1/nessa/abc/gateway.sock",
            "prune"
        ]
    );
    assert_eq!(
        host.programs[0],
        Program::Uploaded("/home/u/.nessa/host/uploads/u.1".into())
    );
    assert_eq!(laptop.rows.len(), 1);
    assert_eq!(laptop.credentials[0].1, "minted-1");
}

#[test]
fn add_on_a_host_already_added_and_current_only_reports_it() {
    let mut link = Link::running(&target_name());
    let mut laptop = Laptop::default();
    laptop.rows.push(RemoteRow {
        id: "r-box".into(),
        ssh_alias: "box".into(),
        gateway_id: "g1".into(),
        build_version: "0.2.2".into(),
        local_port: 51234,
        added_at: 1,
    });
    laptop.credentials.push(("r-box".into(), "held".into()));
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
    assert!(receipt.is_ok(), "{receipt:?}");
    let host = link.0.borrow();
    assert_eq!(
        host.calls,
        ["status", "forward /run/user/1/nessa/abc/gateway.sock"]
    );
    assert_eq!(host.mints, 0);
}

#[test]
fn update_keeps_the_credential_and_refuses_a_host_never_added() {
    let mut laptop = Laptop::default();
    let receipt = run(
        Kind::Update,
        &mut Link::running("0.2.1-aaaaaaaa"),
        &mut laptop,
        &[],
    );
    assert_eq!(receipt.refusal(), Some("not_added"));
    laptop.rows.push(RemoteRow {
        id: "r-box".into(),
        ssh_alias: "box".into(),
        gateway_id: "g1".into(),
        build_version: "0.2.1".into(),
        local_port: 51234,
        added_at: 1,
    });
    laptop.credentials.push(("r-box".into(), "held".into()));
    let mut link = Link::running("0.2.1-aaaaaaaa");
    let receipt = run(Kind::Update, &mut link, &mut laptop, &[]);
    assert!(receipt.is_ok(), "{receipt:?}");
    assert_eq!(link.0.borrow().mints, 0);
    assert_eq!(laptop.rows[0].build_version, "0.2.2");
    assert_eq!(laptop.credentials[0].1, "held");
}

#[test]
fn a_reinstalled_host_is_refused_before_any_mint() {
    let mut laptop = Laptop::default();
    laptop.rows.push(RemoteRow {
        id: "r-box".into(),
        ssh_alias: "box".into(),
        gateway_id: "g1".into(),
        build_version: "0.2.1".into(),
        local_port: 51234,
        added_at: 1,
    });
    laptop.credentials.push(("r-box".into(), "held".into()));
    let mut link = Link::running(&target_name());
    link.0.borrow_mut().gateway = "g2".into();
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
    assert_eq!(receipt.refusal(), Some("wrong_gateway"));
    assert_eq!(link.0.borrow().mints, 0);
    assert_eq!(laptop.rows[0].gateway_id, "g1");
}

#[test]
fn activate_refusals_end_the_run_with_their_cause() {
    for (cause, code) in [
        (Cause::Busy, "busy"),
        (Cause::HealthFailedRolledBack, "health_failed_rolled_back"),
        (
            Cause::Host(nessa_host_core::install::Refusal::LingerDisabled),
            "linger_disabled",
        ),
    ] {
        let mut link = Link::fresh();
        link.0.borrow_mut().activate = Some(cause);
        let mut laptop = Laptop::default();
        let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
        assert_eq!(receipt.refusal(), Some(code));
        assert!(laptop.rows.is_empty());
        assert!(!link.0.borrow().calls.contains(&"credential".to_owned()));
    }
}

#[test]
fn a_held_flock_is_waited_for_and_a_wait_that_runs_out_is_locked() {
    let mut link = Link::running("0.2.1-aaaaaaaa");
    link.0.borrow_mut().locked_probes = 2;
    let mut laptop = Laptop::default();
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[true, true]);
    assert!(receipt.is_ok(), "{receipt:?}");
    let mut link = Link::running("0.2.1-aaaaaaaa");
    link.0.borrow_mut().locked_probes = 5;
    let receipt = run(Kind::Add, &mut link, &mut Laptop::default(), &[true, false]);
    assert_eq!(receipt.refusal(), Some("locked"));
    assert!(link.0.borrow().calls.is_empty());
}

#[test]
fn ssh_failures_keep_their_cause_and_nothing_is_registered() {
    let mut link = Link::fresh();
    link.0.borrow_mut().drop_on = Some("probe");
    let receipt = run(Kind::Add, &mut link, &mut Laptop::default(), &[]);
    assert_eq!(receipt.refusal(), Some("needs_interactive_auth"));
    let mut link = Link::fresh();
    link.0.borrow_mut().drop_on = Some("activate");
    let mut laptop = Laptop::default();
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
    assert_eq!(receipt.refusal(), Some("ssh_failed"));
    assert!(laptop.rows.is_empty());
}

#[test]
fn a_laptop_gateway_that_is_down_stops_the_run_before_the_host() {
    let mut link = Link::fresh();
    let mut laptop = Laptop {
        down: true,
        ..Laptop::default()
    };
    let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
    assert_eq!(receipt.refusal(), Some("laptop_gateway"));
    assert!(link.0.borrow().calls.is_empty());
}

#[test]
fn a_newer_host_is_not_downgraded_unless_the_version_is_named() {
    let mut link = Link::running("0.3.0-cccccccc");
    let receipt = run(Kind::Add, &mut link, &mut Laptop::default(), &[]);
    assert_eq!(receipt.refusal(), Some("downgrade"));
    assert!(link.0.borrow().calls.is_empty());
}

#[test]
fn the_bundle_is_picked_for_the_host_machine_before_anything_runs_there() {
    let mut link = Link::fresh();
    link.0.borrow_mut().machine = Some("aarch64".into());
    let receipt = run(Kind::Add, &mut link, &mut Laptop::default(), &[]);
    assert!(receipt.is_ok(), "{}", receipt.sentence());
    assert_eq!(link.0.borrow().calls[0], "upload");

    for machine in ["armv7l", "riscv64"] {
        let mut link = Link::fresh();
        link.0.borrow_mut().machine = Some(machine.into());
        let mut laptop = Laptop::default();
        let receipt = run(Kind::Add, &mut link, &mut laptop, &[]);
        assert_eq!(receipt.refusal(), Some("unsupported_platform"));
        assert!(link.0.borrow().calls.is_empty());
        assert!(laptop.rows.is_empty());
    }

    let mut link = Link::fresh();
    link.0.borrow_mut().drop_on = Some("platform");
    let receipt = run(Kind::Add, &mut link, &mut Laptop::default(), &[]);
    assert_eq!(receipt.refusal(), Some("needs_interactive_auth"));
    assert!(link.0.borrow().calls.is_empty());
}
