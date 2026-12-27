use crate::env::{MissingNamespace, NamespaceLock};
use crate::host_install::application::wire::Wire;
use crate::host_install::application::{
    GatewayUnit, Held, HostAudit, HostDisk, HostFailure, HostService, Initiator, IssuedCredential,
    LockRefusal, Pause, Revoked, RunningGateway, StageFailure, UnitReadiness,
};
use crate::host_install::infrastructure::{FileHostDisk, HostPaths};
use nessa_gateway::server::listen_record::ListenRecord;
use nessa_host_core::install::{Data, HostState, Refusal, VersionName};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const REAL: &str = "schema-real";

static INITIATOR: std::sync::LazyLock<Initiator> = std::sync::LazyLock::new(|| Initiator {
    user: "operator".into(),
    uid: 1000,
    from: Some("192.0.2.7".into()),
});

fn rank(version: &VersionName) -> u32 {
    version.version().parse().unwrap()
}

fn real_schema(directory: &Path) -> Option<u32> {
    std::fs::read_to_string(directory.join(REAL))
        .ok()
        .map(|text| text.trim().parse().unwrap())
}

struct Machine {
    _serial: Serial,
    _home: tempfile::TempDir,
    paths: HostPaths,
    crash_after: Cell<Option<u32>>,
    crashed: Cell<bool>,
    fail_after: Cell<Option<u32>>,
    late: Cell<bool>,
    keeps_left: Cell<Option<u32>>,
    calls: Cell<u32>,
    receipts: RefCell<BTreeMap<String, Value>>,
    active: Cell<bool>,
    running: RefCell<Option<VersionName>>,
    drained: Cell<bool>,
    work_running: Cell<bool>,
    bad: BTreeSet<String>,
    clients: RefCell<BTreeMap<String, bool>>,
    issued: Cell<u32>,
    desktop: RefCell<Option<NamespaceLock>>,
}

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static HELD: Cell<u32> = const { Cell::new(0) };
}

struct Serial {
    _guard: Option<std::sync::MutexGuard<'static, ()>>,
}

impl Serial {
    fn take() -> Self {
        let first = HELD.with(|held| {
            held.set(held.get() + 1);
            held.get() == 1
        });
        Self {
            _guard: first.then(|| {
                SERIAL
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
            }),
        }
    }
}

impl Drop for Serial {
    fn drop(&mut self) {
        HELD.with(|held| held.set(held.get() - 1));
    }
}

impl Machine {
    fn new(bad: &[&str]) -> Self {
        let home = tempfile::tempdir().unwrap();
        let mut paths = HostPaths::for_home(home.path());
        paths.machine_id = home.path().join("machine-id");
        std::fs::write(&paths.machine_id, "m1\n").unwrap();
        Self {
            _serial: Serial::take(),
            _home: home,
            paths,
            crash_after: Cell::new(None),
            crashed: Cell::new(false),
            fail_after: Cell::new(None),
            late: Cell::new(false),
            keeps_left: Cell::new(None),
            calls: Cell::new(0),
            receipts: RefCell::new(BTreeMap::new()),
            active: Cell::new(false),
            running: RefCell::new(None),
            drained: Cell::new(false),
            work_running: Cell::new(false),
            bad: bad.iter().map(|version| version.to_string()).collect(),
            clients: RefCell::new(BTreeMap::new()),
            issued: Cell::new(0),
            desktop: RefCell::new(None),
        }
    }

    fn after<T>(&self, done: Result<T, HostFailure>) -> Result<T, HostFailure> {
        let value = done?;
        if self.late.get() {
            self.fail()?;
        }
        Ok(value)
    }

    fn fail(&self) -> Result<(), HostFailure> {
        if let Some(left) = self.fail_after.get() {
            self.fail_after.set(left.checked_sub(1));
            if left == 0 {
                return Err(HostFailure("failed".into()));
            }
        }
        Ok(())
    }

    fn step(&self) -> Result<(), HostFailure> {
        if self.crashed.get() {
            return Err(HostFailure("killed".into()));
        }
        if !self.late.get() {
            self.fail()?;
        }
        if let Some(left) = self.crash_after.get() {
            if left == 0 {
                self.crashed.set(true);
                return Err(HostFailure("killed".into()));
            }
            self.crash_after.set(Some(left - 1));
        }
        Ok(())
    }

    fn reboot(&self) {
        self.crashed.set(false);
        self.crash_after.set(None);
        self.active.set(false);
        *self.running.borrow_mut() = None;
        self.boot();
    }

    fn boot(&self) {
        self.drained.set(false);
        if !self.paths.data.is_dir() {
            return;
        }
        if NamespaceLock::acquire(&self.paths.data, MissingNamespace::Refuse).is_err() {
            return;
        }
        let Ok(Some(version)) = self.disk().link() else {
            return;
        };
        let real = real_schema(&self.paths.data).unwrap_or(0);
        if rank(&version) < real {
            return;
        }
        std::fs::write(self.paths.data.join(REAL), rank(&version).to_string()).unwrap();
        self.active.set(true);
        *self.running.borrow_mut() = Some(version);
    }

    fn disk(&self) -> FileHostDisk {
        FileHostDisk::new(self.paths.clone())
    }

    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(root: &Path, path: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
            let Ok(metadata) = std::fs::symlink_metadata(path) else {
                return;
            };
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if metadata.is_symlink() {
                into.insert(
                    relative,
                    std::fs::read_link(path)
                        .unwrap()
                        .into_os_string()
                        .into_encoded_bytes(),
                );
            } else if metadata.is_dir() {
                into.insert(relative, Vec::new());
                for entry in std::fs::read_dir(path).unwrap() {
                    walk(root, &entry.unwrap().path(), into);
                }
            } else {
                into.insert(relative, std::fs::read(path).unwrap());
            }
        }
        let mut found = BTreeMap::new();
        walk(&self.paths.root, &self.paths.root, &mut found);
        found
    }

    fn bundle(&self, version: &str) -> (PathBuf, String) {
        let (compressed, digest) = bundle_bytes(version);
        let uploads = self.paths.root.join("uploads");
        std::fs::create_dir_all(&uploads).unwrap();
        let path = uploads.join(format!("bundle-{version}.tar.zst"));
        std::fs::write(&path, &compressed).unwrap();
        (path, digest)
    }

    fn name(&self, version: &str) -> VersionName {
        VersionName::staged(version, &bundle_bytes(version).1).unwrap()
    }

    fn state(&self) -> HostState {
        self.disk().state().unwrap().unwrap()
    }
}

fn bundle_bytes(version: &str) -> (Vec<u8>, String) {
    {
        let mut builder = tar::Builder::new(Vec::new());
        let body = format!("nessa {version}\n");
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, "./nessa", body.as_bytes())
            .unwrap();
        let tar = builder.into_inner().unwrap();
        let compressed = ruzstd::encoding::compress_to_vec(
            &tar[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let digest = {
            use sha2::Digest;
            hex::encode(sha2::Sha256::digest(&compressed))
        };
        (compressed, digest)
    }
}

struct Disk<'a>(&'a Machine, FileHostDisk);

impl HostDisk for Disk<'_> {
    fn state(&self) -> Result<Option<HostState>, HostFailure> {
        self.1.state()
    }
    fn write_state(&self, state: &HostState) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.write_state(state))
    }
    fn link(&self) -> Result<Option<VersionName>, HostFailure> {
        self.1.link()
    }
    fn set_link(&self, target: Option<&VersionName>) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.set_link(target))
    }
    fn is_staged(&self, version: &VersionName) -> Result<bool, HostFailure> {
        self.1.is_staged(version)
    }
    fn stage(
        &self,
        archive: &Path,
        sha256: &str,
        version: &VersionName,
    ) -> Result<(), StageFailure> {
        self.0.step().map_err(StageFailure::Io)?;
        self.1
            .stage(archive, sha256, version)
            .and_then(|()| self.0.after(Ok(())).map_err(StageFailure::Io))
    }
    fn versions(&self) -> Result<Vec<VersionName>, HostFailure> {
        self.1.versions()
    }
    fn remove_version(&self, version: &VersionName) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.remove_version(version))
    }
    fn remove_leftovers(&self) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.remove_leftovers())
    }
    fn live(&self) -> Result<Data, HostFailure> {
        self.1.live()
    }
    fn copy(&self) -> Result<Data, HostFailure> {
        self.1.copy()
    }
    fn create_live(&self) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.create_live())
    }
    fn mark_live(&self, version: &VersionName) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.mark_live(version))
    }
    fn room_for_copy(&self) -> Result<bool, HostFailure> {
        self.0.step()?;
        self.1.room_for_copy()
    }
    fn copy_live(&self) -> Result<(), HostFailure> {
        self.0.step()?;
        assert!(
            !self.0.active.get(),
            "the copy is taken while a gateway runs"
        );
        self.0.after(self.1.copy_live())
    }
    fn set_live_aside(&self, failed: &str) -> Result<(), HostFailure> {
        self.0.step()?;
        assert!(
            !self.0.active.get(),
            "data is set aside while a gateway runs"
        );
        self.0.after(self.1.set_live_aside(failed))
    }
    fn copy_in(&self) -> Result<(), HostFailure> {
        self.0.step()?;
        assert!(
            !self.0.active.get(),
            "data is copied in while a gateway runs"
        );
        self.0.after(self.1.copy_in())
    }
    fn remove_install(&self) -> Result<(), HostFailure> {
        self.0.step()?;
        self.0.after(self.1.remove_install())
    }
    fn lock_host(&self) -> Result<Box<dyn Held>, LockRefusal> {
        self.1.lock_host()
    }
    fn host_locked(&self) -> Result<bool, HostFailure> {
        self.1.host_locked()
    }
    fn lock_namespace(&self, create: bool) -> Result<Box<dyn Held>, LockRefusal> {
        self.1.lock_namespace(create)
    }
    fn machine_id(&self) -> Result<String, HostFailure> {
        self.1.machine_id()
    }
    fn desktop_unit_present(&self) -> Result<bool, HostFailure> {
        self.1.desktop_unit_present()
    }
}

impl HostAudit for Machine {
    fn open(&self, nonce: &str, record: &Value) -> Result<(), HostFailure> {
        if self.receipts.borrow().contains_key(nonce) {
            return Err(HostFailure(format!("nonce {nonce} was already used")));
        }
        self.close(nonce, record)
    }
    fn close(&self, nonce: &str, record: &Value) -> Result<(), HostFailure> {
        self.step()?;
        if let Some(left) = self.keeps_left.get() {
            if left == 0 {
                return Err(HostFailure("disk full".into()));
            }
            self.keeps_left.set(Some(left - 1));
        }
        self.receipts
            .borrow_mut()
            .insert(nonce.to_owned(), record.clone());
        Ok(())
    }
    fn latest(&self) -> Result<Option<Value>, HostFailure> {
        Ok(self
            .receipts
            .borrow()
            .iter()
            .max_by_key(|(nonce, _)| nonce[1..].parse::<u32>().unwrap_or(0))
            .map(|(_, record)| record.clone()))
    }
}

impl GatewayUnit for Machine {
    fn readiness(&self) -> Result<UnitReadiness, HostFailure> {
        Ok(UnitReadiness::Ready)
    }
    fn install(&self) -> Result<(), HostFailure> {
        self.step()
    }
    fn start(&self) -> Result<(), HostFailure> {
        self.step()?;
        if !self.active.get() {
            self.boot();
        }
        Ok(())
    }
    fn stop(&self) -> Result<(), HostFailure> {
        self.step()?;
        self.active.set(false);
        *self.running.borrow_mut() = None;
        Ok(())
    }
    fn is_active(&self) -> Result<bool, HostFailure> {
        Ok(self.active.get())
    }
    fn uninstall(&self) -> Result<(), HostFailure> {
        self.stop()
    }
}

impl RunningGateway for Machine {
    fn listening(&self) -> Result<Option<ListenRecord>, HostFailure> {
        Ok(self
            .running
            .borrow()
            .as_ref()
            .filter(|_| self.active.get())
            .map(|version| ListenRecord {
                gateway_id: "gateway-1".into(),
                build_version: version.version().into(),
                socket: None,
                tcp: "127.0.0.1:1".into(),
                pid: 1,
                executable: None,
                started_at: 0,
            }))
    }
    fn serves(&self, _: &ListenRecord, version: &VersionName) -> bool {
        self.active.get()
            && self.running.borrow().as_ref() == Some(version)
            && !self.bad.contains(version.version())
    }
    fn drain(&self, _: &ListenRecord) -> Result<bool, HostFailure> {
        if self.work_running.get() {
            return Ok(false);
        }
        self.drained.set(true);
        Ok(true)
    }
    fn reopen(&self, _: &ListenRecord) -> Result<(), HostFailure> {
        self.drained.set(false);
        Ok(())
    }
    fn issue_credential(&self, _: &ListenRecord, _: &str) -> Result<IssuedCredential, HostFailure> {
        self.step()?;
        self.issued.set(self.issued.get() + 1);
        let id = format!("credential-{}", self.issued.get());
        self.clients.borrow_mut().insert(id.clone(), true);
        Ok(IssuedCredential {
            credential_id: id,
            secret: "secret".into(),
        })
    }
    fn revoke_credential(&self, _: &ListenRecord, id: &str) -> Result<Revoked, HostFailure> {
        self.step()?;
        Ok(
            match self.clients.borrow_mut().insert(id.to_owned(), false) {
                Some(_) => Revoked::Revoked,
                None => Revoked::NeverIssued,
            },
        )
    }
    fn client_credentials(&self, _: &ListenRecord, _: &str) -> Result<Vec<String>, HostFailure> {
        self.step()?;
        Ok(self
            .clients
            .borrow()
            .iter()
            .filter(|(_, valid)| **valid)
            .map(|(id, _)| id.clone())
            .collect())
    }
    fn login_code(&self, _: &ListenRecord) -> Result<Value, HostFailure> {
        self.step()?;
        Ok(json!({"code": "c0de", "credentialId": "browser-1", "expiresAtSeconds": 120}))
    }
}

impl Pause for Machine {
    fn health_attempts(&self) -> u32 {
        2
    }
    fn pause(&self) {}
}

fn with_service<T>(machine: &Machine, call: impl FnOnce(&HostService<'_>) -> T) -> T {
    machine.calls.set(machine.calls.get() + 1);
    let nonce = format!("n{}", machine.calls.get());
    with_nonce(machine, &nonce, call)
}

fn with_nonce<T>(machine: &Machine, nonce: &str, call: impl FnOnce(&HostService<'_>) -> T) -> T {
    let disk = Disk(machine, machine.disk());
    let service = HostService {
        disk: &disk,
        unit: machine,
        gateway: machine,
        pause: machine,
        audit: machine,
        nonce,
        initiator: &INITIATOR,
    };
    call(&service)
}

fn stage(machine: &Machine, version: &str) -> Result<Value, (Refusal, String)> {
    let (archive, digest) = machine.bundle(version);
    with_service(machine, |service| service.stage(&archive, &digest, version))
}

fn activate(machine: &Machine, version: &str) -> Result<Value, (Refusal, String)> {
    let name = machine.name(version);
    with_service(machine, |service| service.activate(name.as_str()))
}

fn last_receipt(machine: &Machine) -> Option<Value> {
    machine
        .receipts
        .borrow()
        .get(&format!("n{}", machine.calls.get()))
        .cloned()
}

fn installed(bad: &[&str]) -> Machine {
    let machine = Machine::new(bad);
    stage(&machine, "1").unwrap();
    activate(&machine, "1").unwrap();
    machine
}

fn check_invariants(machine: &Machine) {
    let disk = machine.disk();
    let Some(state) = disk.state().unwrap() else {
        return;
    };
    for version in [&state.current, &state.previous, &state.pending]
        .into_iter()
        .flatten()
    {
        assert!(
            disk.is_staged(version).unwrap(),
            "{version} is named but not staged"
        );
    }
    if let Some(link) = disk.link().unwrap() {
        assert!(
            disk.is_staged(&link).unwrap(),
            "the link names unstaged {link}"
        );
    }
    if machine.active.get() {
        let running = machine.running.borrow().clone().unwrap();
        assert_eq!(
            real_schema(&machine.paths.data),
            Some(rank(&running)),
            "a gateway runs on data at another schema"
        );
    }
    if let Some(current) = &state.current {
        let live = real_schema(&machine.paths.data) == Some(rank(current));
        let copied = real_schema(&machine.paths.root.join("data.before")) == Some(rank(current));
        assert!(live || copied, "the committed current's data is gone");
    }
}

fn settled(machine: &Machine) {
    let state = machine.state();
    let current = state.current.clone().unwrap();
    assert_eq!(machine.disk().link().unwrap().as_ref(), Some(&current));
    assert_eq!(machine.running.borrow().as_ref(), Some(&current));
    assert!(machine.active.get() && !machine.drained.get());
    assert_eq!(real_schema(&machine.paths.data), Some(rank(&current)));
    assert_eq!(machine.disk().live().unwrap(), Data::At(current));
}

#[test]
fn a_first_install_stages_activates_and_commits() {
    let machine = installed(&[]);
    let state = machine.state();
    assert_eq!(state.current, Some(machine.name("1")));
    assert_eq!(state.pending, None);
    settled(&machine);
}

#[test]
fn an_update_copies_the_data_cold_and_commits_the_new_version() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    let answer = activate(&machine, "2").unwrap();
    assert_eq!(answer["activated"], machine.name("2").as_str());
    let state = machine.state();
    assert_eq!(state.current, Some(machine.name("2")));
    assert_eq!(state.previous, Some(machine.name("1")));
    settled(&machine);
    assert_eq!(machine.disk().copy().unwrap(), Data::At(machine.name("1")));
}

#[test]
fn an_unhealthy_version_rolls_code_and_data_back_exactly() {
    let machine = installed(&["2"]);
    stage(&machine, "2").unwrap();
    let before = machine.state();
    let refused = activate(&machine, "2").unwrap_err();
    assert_eq!(refused.0, Refusal::HealthFailedRolledBack);
    assert_eq!(machine.state(), before);
    settled(&machine);
    let aside = std::fs::read_dir(&machine.paths.root)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("data.failed-")
        })
        .count();
    assert_eq!(aside, 1);
}

#[test]
fn spec_follow_027_a_rollback_renames_the_stores() {
    let machine = installed(&["2"]);
    stage(&machine, "2").unwrap();
    crate::env::write_fresh_incarnation(&machine.paths.data).unwrap();
    activate(&machine, "2").unwrap_err();
    settled(&machine);
    let named = crate::env::incarnation_file(&machine.paths.data);
    assert!(!named.exists(), "the next start names them");

    std::fs::create_dir(&named).unwrap();
    activate(&machine, "2").unwrap_err();
    assert!(
        !machine.paths.data.exists(),
        "named as before, not put back"
    );
}

#[test]
fn a_stale_activate_is_refused_and_changes_nothing() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    stage(&machine, "3").unwrap();
    let before = machine.snapshot();
    assert_eq!(activate(&machine, "2").unwrap_err().0, Refusal::NotReserved);
    assert_eq!(machine.snapshot(), before);
}

#[test]
fn work_running_answers_busy_and_no_room_reopens() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    machine.work_running.set(true);
    assert_eq!(activate(&machine, "2").unwrap_err().0, Refusal::Busy);
    settled(&machine);
}

#[test]
fn an_ordinary_failure_at_any_step_of_an_update_leaves_the_host_serving() {
    for late in [false, true] {
        for fail_at in 0.. {
            let machine = installed(&[]);
            stage(&machine, "2").unwrap();
            machine.late.set(late);
            machine.fail_after.set(Some(fail_at));
            let answer = activate(&machine, "2");
            let failed = machine.fail_after.get().is_none();
            machine.fail_after.set(None);
            assert!(
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| settled(&machine)))
                    .is_ok(),
                "late {late}, fail at {fail_at}: {answer:?}"
            );
            check_invariants(&machine);
            let again = with_service(&machine, |service| service.repair());
            assert!(again.is_ok(), "late {late}, fail at {fail_at}: {again:?}");
            settled(&machine);
            if !failed {
                assert!(answer.is_ok());
                break;
            }
        }
    }
}

#[test]
fn a_second_call_is_locked_out_and_a_shared_home_is_refused() {
    let machine = installed(&[]);
    let held = machine.disk().lock_host().unwrap();
    assert_eq!(stage(&machine, "2").unwrap_err().0, Refusal::Locked);
    drop(held);
    std::fs::write(&machine.paths.machine_id, "m2\n").unwrap();
    assert_eq!(stage(&machine, "2").unwrap_err().0, Refusal::SharedHome);
    assert!(
        with_service(&machine, |service| service.status()).unwrap()["sharedHome"]
            .as_bool()
            .unwrap()
    );
}

#[test]
fn a_desktop_managed_namespace_refuses_every_change() {
    let machine = installed(&[]);
    std::fs::create_dir_all(&machine.paths.desktop_units).unwrap();
    std::fs::write(
        machine
            .paths
            .desktop_units
            .join("nessa-gateway-prod.service"),
        "",
    )
    .unwrap();
    assert_eq!(stage(&machine, "2").unwrap_err().0, Refusal::DesktopManaged);
    assert_eq!(
        with_service(&machine, |service| service.repair())
            .unwrap_err()
            .0,
        Refusal::DesktopManaged
    );
}

#[test]
fn a_desktop_gateway_that_takes_the_namespace_stops_the_copy() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    machine.desktop.replace(None);
    let machine_ref = &machine;
    let disk = Disk(machine_ref, machine.disk());
    struct Racing<'a>(&'a Machine);
    impl GatewayUnit for Racing<'_> {
        fn readiness(&self) -> Result<UnitReadiness, HostFailure> {
            Ok(UnitReadiness::Ready)
        }
        fn install(&self) -> Result<(), HostFailure> {
            Ok(())
        }
        fn start(&self) -> Result<(), HostFailure> {
            self.0.start()
        }
        fn stop(&self) -> Result<(), HostFailure> {
            self.0.stop()?;
            self.0.desktop.replace(Some(
                NamespaceLock::acquire(&self.0.paths.data, MissingNamespace::Refuse).unwrap(),
            ));
            Ok(())
        }
        fn is_active(&self) -> Result<bool, HostFailure> {
            self.0.is_active()
        }
        fn uninstall(&self) -> Result<(), HostFailure> {
            Ok(())
        }
    }
    let racing = Racing(&machine);
    let service = HostService {
        disk: &disk,
        unit: &racing,
        gateway: &machine,
        pause: &machine,
        audit: &machine,
        nonce: "racing",
        initiator: &INITIATOR,
    };
    let name = machine.name("2");
    assert_eq!(
        service.activate(name.as_str()).unwrap_err().0,
        Refusal::NamespaceInUse
    );
    assert_eq!(machine.disk().copy().unwrap(), Data::Absent);
    assert_eq!(machine.disk().link().unwrap(), Some(machine.name("1")));
    machine.desktop.replace(None);
}

#[test]
fn status_changes_nothing() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    let before = machine.snapshot();
    let status = with_service(&machine, |service| service.status()).unwrap();
    assert_eq!(machine.snapshot(), before);
    assert_eq!(status["needsRepair"], false);
    assert_eq!(status["pending"], machine.name("2").as_str());
}

#[test]
fn prune_keeps_current_previous_pending_and_the_link() {
    let machine = installed(&[]);
    for version in ["2", "3"] {
        stage(&machine, version).unwrap();
        activate(&machine, version).unwrap();
    }
    stage(&machine, "4").unwrap();
    let answer = with_service(&machine, |service| service.prune()).unwrap();
    assert_eq!(
        answer["removed"],
        serde_json::json!([machine.name("1").as_str()])
    );
    let kept: Vec<_> = machine.disk().versions().unwrap();
    assert_eq!(
        kept,
        [machine.name("2"), machine.name("3"), machine.name("4")]
    );
}

#[test]
fn a_client_key_minted_again_revokes_its_earlier_credential() {
    let machine = installed(&[]);
    let first = with_service(&machine, |service| {
        service.credential("gateway-1", "laptop")
    })
    .unwrap();
    let second = with_service(&machine, |service| {
        service.credential("gateway-1", "laptop")
    })
    .unwrap();
    assert_ne!(first["credentialId"], second["credentialId"]);
    let clients = machine.clients.borrow();
    assert!(!clients[first["credentialId"].as_str().unwrap()]);
    assert!(clients[second["credentialId"].as_str().unwrap()]);
    drop(clients);
    assert_eq!(
        with_service(&machine, |service| service
            .credential("someone-else", "laptop"))
        .unwrap_err()
        .0,
        Refusal::WrongGateway
    );
}

#[test]
fn a_mint_cut_short_at_any_step_never_leaves_an_earlier_credential_valid() {
    for crash_at in 0.. {
        let machine = installed(&[]);
        let first = with_service(&machine, |service| {
            service.credential("gateway-1", "laptop")
        })
        .unwrap();
        machine.crash_after.set(Some(crash_at));
        let cut = with_service(&machine, |service| {
            service.credential("gateway-1", "laptop")
        });
        let crashed = machine.crashed.get();
        machine.crashed.set(false);
        machine.crash_after.set(None);
        let last = with_service(&machine, |service| {
            service.credential("gateway-1", "laptop")
        })
        .unwrap();
        let keep = last["credentialId"].as_str().unwrap();
        let clients = machine.clients.borrow();
        assert!(
            !clients[first["credentialId"].as_str().unwrap()],
            "crash at {crash_at}"
        );
        for (id, valid) in clients.iter() {
            assert_eq!(*valid, id == keep, "crash at {crash_at}: {id}");
        }
        drop(clients);
        if !crashed {
            assert!(cut.is_ok());
            break;
        }
    }
}

#[test]
fn a_login_code_comes_only_from_the_serving_gateway() {
    let machine = Machine::new(&[]);
    assert_eq!(
        with_service(&machine, |service| service.login_code())
            .unwrap_err()
            .0,
        Refusal::NotInstalled
    );
    drop(machine);
    let machine = installed(&[]);
    let code = with_service(&machine, |service| service.login_code()).unwrap();
    assert_eq!(code["gatewayId"], "gateway-1");
    assert_eq!(code["code"], "c0de");
    assert_eq!(code["credentialId"], "browser-1");
}

#[test]
fn a_crash_at_every_durable_step_of_an_update_is_repaired() {
    for healthy in [true, false] {
        let bad: &[&str] = if healthy { &[] } else { &["2"] };
        for reboot in [false, true] {
            for crash_at in 0.. {
                let machine = installed(bad);
                stage(&machine, "2").unwrap();
                machine.crash_after.set(Some(crash_at));
                let answer = activate(&machine, "2");
                let crashed = machine.crashed.get();
                if reboot {
                    machine.reboot();
                } else {
                    machine.crashed.set(false);
                    machine.crash_after.set(None);
                }
                check_invariants(&machine);
                let repaired = with_service(&machine, |service| service.repair());
                assert!(
                    repaired.is_ok(),
                    "healthy {healthy}, crash at {crash_at}, reboot {reboot}: {repaired:?}"
                );
                check_invariants(&machine);
                settled(&machine);
                if !crashed {
                    assert!(answer.is_ok() == healthy, "{answer:?}");
                    break;
                }
            }
        }
    }
}

#[test]
fn a_crash_at_every_durable_step_of_a_first_install_leaves_it_resumable() {
    for healthy in [true, false] {
        let bad: &[&str] = if healthy { &[] } else { &["1"] };
        for reboot in [false, true] {
            for crash_at in 0.. {
                let machine = Machine::new(bad);
                stage(&machine, "1").unwrap();
                machine.crash_after.set(Some(crash_at));
                let answer = activate(&machine, "1");
                let crashed = machine.crashed.get();
                if reboot {
                    machine.reboot();
                } else {
                    machine.crashed.set(false);
                    machine.crash_after.set(None);
                }
                check_invariants(&machine);
                let context = format!("healthy {healthy}, crash at {crash_at}, reboot {reboot}");
                if machine.state().current.is_none() {
                    let repaired = with_service(&machine, |service| service.repair());
                    assert!(repaired.is_ok(), "{context}: {repaired:?}");
                    check_invariants(&machine);
                    assert!(!machine.active.get(), "{context}: uncommitted version runs");
                    assert_eq!(machine.disk().link().unwrap(), None, "{context}");
                    assert_eq!(machine.disk().live().unwrap(), Data::Absent, "{context}");
                    let again = activate(&machine, "1");
                    assert_eq!(again.is_ok(), healthy, "{context}: {again:?}");
                }
                if healthy {
                    settled(&machine);
                }
                if !crashed {
                    assert!(answer.is_ok() == healthy, "{answer:?}");
                    break;
                }
            }
        }
    }
}

#[test]
fn uninstall_keeps_the_committed_install_so_an_update_can_follow() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    with_service(&machine, |service| service.uninstall(false, None)).unwrap();
    assert!(!machine.active.get());
    let state = machine.state();
    assert_eq!(state.current, Some(machine.name("1")));
    assert_eq!(state.pending, None);
    check_invariants(&machine);
    stage(&machine, "2").unwrap();
    activate(&machine, "2").unwrap();
    settled(&machine);
    assert_eq!(machine.state().previous, Some(machine.name("1")));
    drop(machine);

    let machine = installed(&[]);
    with_service(&machine, |service| service.uninstall(false, None)).unwrap();
    with_service(&machine, |service| service.repair()).unwrap();
    settled(&machine);
}

#[test]
fn uninstall_naming_another_gateway_changes_nothing() {
    let machine = installed(&[]);
    let refused = with_service(&machine, |service| {
        service.uninstall(true, Some("gateway-2"))
    })
    .unwrap_err();
    assert_eq!(refused.0, Refusal::WrongGateway);
    assert!(machine.active.get());
    assert_eq!(machine.state().current, Some(machine.name("1")));
    with_service(&machine, |service| {
        service.uninstall(false, Some("gateway-1"))
    })
    .unwrap();
    assert!(!machine.active.get());
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

#[test]
fn random_calls_with_crashes_and_reboots_keep_the_model_rules() {
    for seed in 1..=120u64 {
        let machine = installed(&["2"]);
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..14 {
            if rng.next(4) == 0 {
                machine.crash_after.set(Some(rng.next(9) as u32));
            }
            let before = machine.state();
            let before_tree = machine.snapshot();
            let result = match rng.next(7) {
                0 => stage(&machine, "2"),
                1 => stage(&machine, "3"),
                2 => activate(&machine, "2"),
                3 => activate(&machine, "3"),
                4 => with_service(&machine, |service| service.repair()),
                5 => with_service(&machine, |service| service.prune()),
                _ => {
                    let status = with_service(&machine, |service| service.status());
                    assert_eq!(machine.snapshot(), before_tree, "seed {seed}: status wrote");
                    status
                }
            };
            let killed = machine.crashed.get();
            match &result {
                Ok(answer) if answer.get("activated").is_some() => {
                    let state = machine.state();
                    assert_eq!(answer["activated"], state.current.wire());
                    settled(&machine);
                }
                Err((Refusal::HealthFailedRolledBack, _)) if !killed => {
                    assert_eq!(machine.state(), before, "seed {seed}: rollback moved state");
                    settled(&machine);
                }
                Ok(answer) if answer.get("repaired").is_some() => settled(&machine),
                _ => {}
            }
            if killed {
                if rng.next(2) == 0 {
                    machine.reboot();
                } else {
                    machine.crashed.set(false);
                    machine.crash_after.set(None);
                }
            }
            machine.crash_after.set(None);
            check_invariants(&machine);
        }
        let repaired = with_service(&machine, |service| service.repair());
        assert!(repaired.is_ok(), "seed {seed}: {repaired:?}");
        settled(&machine);
    }
}

#[test]
fn every_change_is_recorded_before_it_starts_and_when_it_ends() {
    for crash_at in 0.. {
        let machine = installed(&[]);
        stage(&machine, "2").unwrap();
        let before = machine.snapshot();
        machine.crash_after.set(Some(crash_at));
        let answer = activate(&machine, "2");
        let crashed = machine.crashed.get();
        let receipt = last_receipt(&machine);
        if crash_at == 0 {
            assert!(receipt.is_none());
            assert_eq!(machine.snapshot(), before);
            continue;
        }
        let receipt = receipt.unwrap_or_else(|| panic!("crash at {crash_at}: no intent kept"));
        assert_eq!(receipt["operation"], "activate");
        assert_eq!(receipt["arguments"]["version"], machine.name("2").as_str());
        assert_eq!(receipt["initiator"]["user"], "operator");
        assert_eq!(receipt["initiator"]["from"], "192.0.2.7");
        assert_eq!(
            receipt["before"]["state"]["current"],
            machine.name("1").as_str()
        );
        assert_eq!(
            receipt["before"]["state"]["pending"],
            machine.name("2").as_str()
        );
        if !crashed {
            assert!(answer.is_ok(), "{answer:?}");
            assert_eq!(receipt["outcome"]["ok"], true);
            assert_eq!(
                receipt["after"]["state"]["current"],
                machine.name("2").as_str()
            );
            assert_eq!(receipt["after"]["data"], machine.name("2").as_str());
            break;
        }
    }
}

#[test]
fn a_refused_call_is_recorded_with_what_was_asked() {
    let machine = installed(&[]);
    let held = machine.disk().lock_host().unwrap();
    assert_eq!(stage(&machine, "2").unwrap_err().0, Refusal::Locked);
    drop(held);
    let receipt = last_receipt(&machine).unwrap();
    assert_eq!(receipt["operation"], "stage");
    assert_eq!(receipt["arguments"]["version"], "2");
    assert_eq!(receipt["outcome"]["refusal"], "locked");
    assert_eq!(receipt["initiator"]["uid"], 1000);
}

#[test]
fn a_purge_records_the_install_it_removed() {
    let machine = installed(&[]);
    let current = machine.name("1");
    with_service(&machine, |service| service.uninstall(true, None)).unwrap();
    let receipt = last_receipt(&machine).unwrap();
    assert_eq!(receipt["operation"], "uninstall");
    assert_eq!(receipt["arguments"]["purge"], true);
    assert_eq!(receipt["before"]["state"]["current"], current.as_str());
    assert_eq!(receipt["before"]["versions"], json!([current.as_str()]));
    assert_eq!(receipt["before"]["data"], current.as_str());
    assert_eq!(receipt["after"]["state"], Value::Null);
    assert_eq!(receipt["after"]["data"], Value::Null);
    assert_eq!(receipt["outcome"]["purged"], true);
}

#[test]
fn a_minted_credential_is_recorded_without_its_secret() {
    let machine = installed(&[]);
    let first = with_service(&machine, |service| {
        service.credential("gateway-1", "laptop")
    })
    .unwrap();
    with_service(&machine, |service| {
        service.credential("gateway-1", "laptop")
    })
    .unwrap();
    let receipt = last_receipt(&machine).unwrap();
    assert_eq!(receipt["arguments"]["client"], "laptop");
    assert!(receipt["outcome"].get("credential").is_none());
    assert_eq!(
        receipt["outcome"]["revoked"],
        json!([first["credentialId"]])
    );
}

#[test]
fn a_receipt_that_cannot_be_kept_fails_the_call() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    let before = machine.snapshot();
    machine.keeps_left.set(Some(0));
    let refused = activate(&machine, "2").unwrap_err();
    assert_eq!(refused.0, Refusal::ReceiptNotKept);
    assert!(refused.1.starts_with("nothing was changed"));
    assert_eq!(machine.snapshot(), before);
    machine.keeps_left.set(Some(1));
    let refused = activate(&machine, "2").unwrap_err();
    assert_eq!(refused.0, Refusal::ReceiptNotKept);
    assert!(refused.1.starts_with("the call finished"), "{}", refused.1);
    machine.keeps_left.set(None);
    settled(&machine);
}

#[test]
fn a_reused_nonce_never_replaces_the_receipt_it_names() {
    let machine = installed(&[]);
    stage(&machine, "2").unwrap();
    let name = machine.name("2");
    with_nonce(&machine, "lost", |service| service.activate(name.as_str())).unwrap();
    let kept = machine.receipts.borrow()["lost"].clone();
    let before = machine.snapshot();
    let retried = with_nonce(&machine, "lost", |service| service.activate(name.as_str()));
    assert_eq!(retried.unwrap_err().0, Refusal::ReceiptNotKept);
    assert_eq!(machine.receipts.borrow()["lost"], kept);
    assert_eq!(kept["outcome"]["ok"], true);
    assert_eq!(machine.snapshot(), before);

    let running = json!({"operation": "activate", "outcome": null});
    machine
        .receipts
        .borrow_mut()
        .insert("running".into(), running.clone());
    let held = machine.disk().lock_host().unwrap();
    let raced = with_nonce(&machine, "running", |service| service.prune());
    drop(held);
    let raced = raced.unwrap_err();
    assert_eq!(raced.0, Refusal::ReceiptNotKept);
    assert!(raced.1.contains("locked"), "{}", raced.1);
    assert_eq!(machine.receipts.borrow()["running"], running);
}
