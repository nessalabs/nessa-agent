#![allow(clippy::disallowed_types)]
use super::super::{CliPlace, ForwardWire, HeldHost};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const KILL_WAIT: Duration = Duration::from_secs(2);
const QUIT_WAIT: Duration = Duration::from_secs(5);
const OPEN_WAIT: Duration = Duration::from_secs(5);
const OPEN_READY_WAIT: Duration = Duration::from_secs(90);

pub type LoginPath = Arc<dyn Fn() -> Option<OsString> + Send + Sync>;
pub type Emit = Arc<dyn Fn(ForwardWire) + Send + Sync>;

#[derive(Clone)]
pub struct SshPlace {
    pub cli: Option<CliPlace>,
    pub ssh: OsString,
    pub home: Option<PathBuf>,
    pub login_path: LoginPath,
}

#[cfg(unix)]
type Forward = nessa_ssh_forward::infrastructure::HeldForward;

#[cfg(unix)]
#[derive(Default)]
struct Forwards {
    closed: bool,
    held: HashMap<String, (HeldHost, Arc<Forward>)>,
    stopping: HashMap<String, (u64, Arc<Forward>)>,
}

pub struct SshHosts {
    place: SshPlace,
    resolved_path: OnceLock<Option<OsString>>,
    syncing: Mutex<()>,
    stop_within: Duration,
    #[cfg(unix)]
    forwards: Arc<Mutex<Forwards>>,
    running: Mutex<HashSet<String>>,
    opens: Mutex<HashMap<String, Child>>,
}

impl SshHosts {
    pub fn new(place: SshPlace) -> Self {
        Self::stopping_within(place, nessa_ssh_forward::infrastructure::STOP_WITHIN)
    }

    fn stopping_within(place: SshPlace, stop_within: Duration) -> Self {
        Self {
            place,
            resolved_path: OnceLock::new(),
            syncing: Mutex::new(()),
            stop_within,
            #[cfg(unix)]
            forwards: Arc::new(Mutex::new(Forwards::default())),
            running: Mutex::new(HashSet::new()),
            opens: Mutex::new(HashMap::new()),
        }
    }

    fn path(&self) -> Option<OsString> {
        self.resolved_path
            .get_or_init(|| (self.place.login_path)())
            .clone()
    }

    #[cfg(unix)]
    fn forwards(&self) -> Result<std::sync::MutexGuard<'_, Forwards>, String> {
        self.forwards
            .lock()
            .map_err(|_| "SSH hosts are unavailable.".to_owned())
    }

    #[cfg(unix)]
    pub fn hold(&self, hosts: &[HeldHost], emit: Emit) -> Result<Vec<ForwardWire>, String> {
        use nessa_ssh_forward::domain::SshAlias;
        use nessa_ssh_forward::infrastructure::{
            socket_directory, ForwardSpec, HeldForward, SshProgram,
        };
        let _syncing = self
            .syncing
            .lock()
            .map_err(|_| "SSH hosts are unavailable.")?;
        let mut wanted: HashMap<&str, &HeldHost> = HashMap::new();
        for host in hosts {
            wanted.entry(host.gateway_id.as_str()).or_insert(host);
        }
        let (let_go, new) = {
            let mut forwards = self.forwards()?;
            if forwards.closed {
                return Err("The app is closing.".into());
            }
            let gone: Vec<String> = forwards
                .held
                .iter()
                .filter(|(id, (host, _))| wanted.get(id.as_str()) != Some(&host))
                .map(|(id, _)| id.clone())
                .collect();
            let mut let_go = Vec::new();
            for id in gone {
                if let Some((host, forward)) = forwards.held.remove(&id) {
                    forwards
                        .stopping
                        .insert(id, (forward.number(), forward.clone()));
                    let_go.push((host, forward));
                }
            }
            let mut new: Vec<&HeldHost> = wanted
                .values()
                .copied()
                .filter(|host| {
                    !forwards.held.contains_key(&host.gateway_id)
                        && !forwards.stopping.contains_key(&host.gateway_id)
                })
                .collect();
            new.sort_by(|a, b| a.gateway_id.cmp(&b.gateway_id));
            (let_go, new)
        };
        for (host, forward) in let_go {
            forward.remove();
            self.close_open(&host.ssh_alias);
        }
        if !new.is_empty() {
            let home = self.place.home.as_ref().ok_or("HOME is not set.")?;
            let sockets = socket_directory(home)?;
            let program = SshProgram {
                program: self.place.ssh.clone(),
                path: self.path(),
            };
            for host in new {
                let alias = SshAlias::parse(&host.ssh_alias)
                    .map_err(|_| format!("{} is not an ssh name.", host.ssh_alias))?;
                let (emit, owned, id) = (
                    emit.clone(),
                    Arc::downgrade(&self.forwards),
                    host.gateway_id.clone(),
                );
                let forward = Arc::new(
                    HeldForward::hold(
                        ForwardSpec {
                            program: program.clone(),
                            alias,
                            gateway_id: host.gateway_id.clone(),
                            port: Some(host.local_port),
                            socket_dir: sockets.clone(),
                            stop_within: self.stop_within,
                        },
                        Arc::new(move |view| {
                            if view.phase == nessa_ssh_forward::domain::Phase::Removed {
                                if let Some(owned) = owned.upgrade() {
                                    if let Ok(mut forwards) = owned.lock() {
                                        if forwards
                                            .stopping
                                            .get(&id)
                                            .is_some_and(|(number, _)| *number == view.forward)
                                        {
                                            forwards.stopping.remove(&id);
                                        }
                                    }
                                }
                            }
                            emit(super::super::wire(view));
                        }),
                    )
                    .map_err(|error| {
                        format!("Could not hold a port for {}: {error}", host.ssh_alias)
                    })?,
                );
                let mut forwards = self.forwards()?;
                if forwards.closed {
                    forwards
                        .stopping
                        .insert(host.gateway_id.clone(), (forward.number(), forward.clone()));
                    drop(forwards);
                    forward.remove();
                    return Err("The app is closing.".into());
                }
                forwards
                    .held
                    .insert(host.gateway_id.clone(), (host.clone(), forward));
            }
        }
        let held: Vec<Arc<Forward>> = self
            .forwards()?
            .held
            .values()
            .map(|(_, forward)| forward.clone())
            .collect();
        Ok(held
            .iter()
            .map(|forward| super::super::wire(&forward.view()))
            .collect())
    }

    #[cfg(unix)]
    pub fn retry(&self, gateway_id: &str) -> Result<(), String> {
        let forward = self
            .forwards()?
            .held
            .get(gateway_id)
            .map(|(_, forward)| forward.clone());
        if let Some(forward) = forward {
            forward.retry();
        }
        Ok(())
    }

    pub fn end(&self) {
        #[cfg(unix)]
        {
            let started = nessa_timer::clock::os::now();
            let forwards: Vec<Arc<Forward>> = match self.forwards.lock() {
                Ok(forwards) if forwards.closed => return,
                Ok(mut forwards) => {
                    forwards.closed = true;
                    forwards
                        .held
                        .values()
                        .map(|(_, forward)| forward.clone())
                        .chain(
                            forwards
                                .stopping
                                .values()
                                .map(|(_, forward)| forward.clone()),
                        )
                        .collect()
                }
                Err(_) => Vec::new(),
            };
            for forward in &forwards {
                forward.remove();
            }
            while self.syncing.try_lock().is_err()
                && nessa_timer::clock::os::now() - started < QUIT_WAIT
            {
                nessa_timer::clock::os::sleep(Duration::from_millis(20));
            }
            let forwards: Vec<Arc<Forward>> = self
                .forwards
                .lock()
                .map(|forwards| {
                    forwards
                        .held
                        .values()
                        .map(|(_, forward)| forward.clone())
                        .chain(
                            forwards
                                .stopping
                                .values()
                                .map(|(_, forward)| forward.clone()),
                        )
                        .collect()
                })
                .unwrap_or(forwards);
            for forward in &forwards {
                forward.remove();
            }
            let left = QUIT_WAIT.saturating_sub(nessa_timer::clock::os::now() - started);
            let deadline = nessa_timer::clock::os::now() + left;
            let mut stubborn = Vec::new();
            for forward in &forwards {
                let now = nessa_timer::clock::os::now();
                if !forward.wait_removed(deadline.saturating_duration_since(now)) {
                    stubborn.push(forward.clone());
                }
            }
            for forward in &stubborn {
                forward.kill();
            }
            for forward in &stubborn {
                forward.wait_removed(KILL_WAIT);
            }
        }
        let opens: Vec<Child> = self
            .opens
            .lock()
            .map(|mut opens| opens.drain().map(|(_, child)| child).collect())
            .unwrap_or_default();
        for child in opens {
            end_open(child);
        }
    }

    fn command(&self, args: &[&str]) -> Result<Command, String> {
        let place = self
            .place
            .cli
            .as_ref()
            .ok_or("This build has no nessa command to run.")?;
        let mut command = Command::new(&place.nessa);
        command.arg("host").args(args).arg("--json");
        command.env("NESSA_STAGE", &place.stage);
        match &place.data_dir {
            Some(dir) => command.env("NESSA_DATA_DIR", dir),
            None => command.env_remove("NESSA_DATA_DIR"),
        };
        match &place.instance {
            Some(instance) => command.env("NESSA_INSTANCE", instance),
            None => command.env_remove("NESSA_INSTANCE"),
        };
        if let Some(path) = self.path() {
            command.env("PATH", path);
        }
        command.stdin(Stdio::null());
        Ok(command)
    }

    pub fn run(&self, args: &[String], alias: Option<&str>) -> Result<Output, String> {
        let key = alias.map(str::to_owned);
        if let Some(key) = &key {
            let mut running = self
                .running
                .lock()
                .map_err(|_| "SSH hosts are unavailable.")?;
            if !running.insert(key.clone()) {
                return Err("Something is already running on this host.".into());
            }
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = self
            .command(&words)
            .and_then(|mut command| command.output().map_err(|error| error.to_string()));
        if let Some(key) = &key {
            if let Ok(mut running) = self.running.lock() {
                running.remove(key);
            }
        }
        output
    }

    pub fn open(&self, alias: &str) -> Result<(), String> {
        use std::io::{BufRead, Read};
        self.close_open(alias);
        let mut child = self
            .command(&["open", alias])?
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("nessa host open could not start: {error}"))?;
        let (ready, opened) = std::sync::mpsc::channel::<()>();
        if let Some(stderr) = child.stderr.take() {
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(stderr)
                    .lines()
                    .map_while(Result::ok)
                {
                    if line.contains(" is open at ") {
                        let _ = ready.send(());
                    }
                }
            });
        }
        let receipt = child.stdout.take().map(|mut stdout| {
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = stdout.read_to_string(&mut text);
                text
            })
        });
        let started = nessa_timer::clock::os::now();
        loop {
            if opened.try_recv().is_ok() {
                break;
            }
            if let Ok(Some(_)) = child.try_wait() {
                let text = receipt
                    .and_then(|reader| reader.join().ok())
                    .unwrap_or_default();
                return Err(open_refusal(&text));
            }
            if nessa_timer::clock::os::now() - started > OPEN_READY_WAIT {
                end_open(child);
                return Err("nessa host open did not open the browser in time.".into());
            }
            nessa_timer::clock::os::sleep(Duration::from_millis(50));
        }
        let earlier = self
            .opens
            .lock()
            .map_err(|_| "SSH hosts are unavailable.")?
            .insert(alias.to_owned(), child);
        if let Some(earlier) = earlier {
            end_open(earlier);
        }
        Ok(())
    }

    fn close_open(&self, alias: &str) {
        let open = self
            .opens
            .lock()
            .ok()
            .and_then(|mut opens| opens.remove(alias));
        if let Some(child) = open {
            end_open(child);
        }
    }
}

impl Drop for SshHosts {
    fn drop(&mut self) {
        self.end();
    }
}

fn open_refusal(text: &str) -> String {
    let body = text
        .trim()
        .lines()
        .rev()
        .find(|line| line.starts_with('{'))
        .and_then(|line| serde_json::from_str::<serde_json::Value>(line).ok());
    let said = |key: &str| {
        body.as_ref()
            .and_then(|body| body.get(key))
            .and_then(serde_json::Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    said("detail")
        .or_else(|| said("advice"))
        .or_else(|| said("refusal"))
        .unwrap_or_else(|| "nessa host open ended without opening the browser.".into())
}

fn end_open(mut child: Child) {
    #[cfg(unix)]
    {
        // SAFETY: the child is not reaped yet, so its pid is still ours, and SIGINT is a valid signal.
        let _ = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
        let started = nessa_timer::clock::os::now();
        while matches!(child.try_wait(), Ok(None))
            && nessa_timer::clock::os::now() - started < OPEN_WAIT
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(50));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_failed_open_names_its_receipt_s_reason() {
        assert_eq!(
            open_refusal(
                "{\"ok\":false,\"refusal\":\"needs_auth\",\"detail\":\"Permission denied\"}\n"
            ),
            "Permission denied"
        );
        assert_eq!(
            open_refusal("{\"ok\":false,\"refusal\":\"not_added\"}"),
            "not_added"
        );
        assert_eq!(
            open_refusal(""),
            "nessa host open ended without opening the browser."
        );
    }
    use std::os::unix::fs::PermissionsExt;

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .map(|address| address.port())
            .unwrap()
    }

    fn host(id: &str, port: u16) -> HeldHost {
        HeldHost {
            gateway_id: id.into(),
            ssh_alias: "lab".into(),
            local_port: port,
        }
    }

    fn alive(pid: &str) -> bool {
        let pid: libc::pid_t = pid.trim().parse().unwrap();
        // SAFETY: signal 0 only asks whether the pid exists.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    fn masters(log: &std::path::Path) -> Vec<String> {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_changed_host_waits_for_its_stubborn_master_to_end_and_quit_ends_every_master() {
        let home = tempfile::tempdir().unwrap();
        let log = home.path().join("masters");
        let ssh = home.path().join("ssh");
        std::fs::write(
            &ssh,
            format!(
                "#!/bin/sh\ncase \"$*\" in *-O*) exit 1;; esac\ntrap '' TERM\necho $$ >> {}\nexec sleep 600\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let hosts = SshHosts::stopping_within(
            SshPlace {
                cli: None,
                ssh: ssh.into_os_string(),
                home: Some(home.path().to_path_buf()),
                login_path: Arc::new(|| None),
            },
            Duration::from_millis(300),
        );
        let reports = Arc::new(Mutex::new(Vec::<ForwardWire>::new()));
        let emit: Emit = {
            let reports = reports.clone();
            Arc::new(move |wire| reports.lock().unwrap().push(wire))
        };
        let within = |test: &dyn Fn() -> bool| {
            let started = nessa_timer::clock::os::now();
            while !test() && nessa_timer::clock::os::now() - started < Duration::from_secs(10) {
                nessa_timer::clock::os::sleep(Duration::from_millis(20));
            }
            test()
        };
        let (first, second) = (free_port(), free_port());
        let held = hosts
            .hold(
                &[host("gw-lab", first), host("gw-lab", second)],
                emit.clone(),
            )
            .unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].port, first);
        assert!(within(&|| masters(&log).len() == 1));
        let old = masters(&log);
        let pending = hosts.hold(&[host("gw-lab", second)], emit.clone()).unwrap();
        assert!(
            pending.is_empty(),
            "a new forward started beside a stopping one"
        );
        assert!(within(&|| reports
            .lock()
            .unwrap()
            .iter()
            .any(
                |wire| wire.forward == held[0].forward && wire.phase == "removed"
            )));
        assert!(!alive(&old[0]), "the old master outlived its Remove");
        assert!(std::net::TcpListener::bind(("127.0.0.1", first)).is_ok());
        let moved = hosts.hold(&[host("gw-lab", second)], emit.clone()).unwrap();
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].port, second);
        assert!(moved[0].forward > held[0].forward);
        assert!(within(&|| masters(&log).len() == 2));
        hosts.end();
        assert!(
            masters(&log).iter().all(|pid| !alive(pid)),
            "quit left a master"
        );
        assert!(std::net::TcpListener::bind(("127.0.0.1", second)).is_ok());
        assert!(hosts.hold(&[host("gw-lab", second)], emit).is_err());
    }
}
