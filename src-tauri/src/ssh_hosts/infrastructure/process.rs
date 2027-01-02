#![allow(clippy::disallowed_types)]
use super::super::{CliPlace, ForwardWire, HeldHost};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const OPEN_WAIT: Duration = Duration::from_secs(5);
const DROPPED_WITHIN: Duration = Duration::from_secs(7);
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

type Forward = nessa_ssh_forward::infrastructure::HeldForward;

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
    forwards: Arc<Mutex<Forwards>>,
    running: Mutex<HashSet<String>>,
    opens: Mutex<Opens>,
    closing: AtomicUsize,
}

#[derive(Default)]
struct Opens {
    closed: bool,
    next: u64,
    children: HashMap<String, (u64, Child)>,
}

impl SshHosts {
    pub fn new(place: SshPlace) -> Self {
        Self::stopping_within(place, nessa_ssh_forward::domain::STOP_WITHIN)
    }

    fn stopping_within(place: SshPlace, stop_within: Duration) -> Self {
        Self {
            place,
            resolved_path: OnceLock::new(),
            syncing: Mutex::new(()),
            stop_within,
            forwards: Arc::new(Mutex::new(Forwards::default())),
            running: Mutex::new(HashSet::new()),
            opens: Mutex::new(Opens::default()),
            closing: AtomicUsize::new(0),
        }
    }

    fn path(&self) -> Option<OsString> {
        self.resolved_path
            .get_or_init(|| (self.place.login_path)())
            .clone()
    }

    fn forwards(&self) -> Result<std::sync::MutexGuard<'_, Forwards>, String> {
        self.forwards
            .lock()
            .map_err(|_| "SSH hosts are unavailable.".to_owned())
    }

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

    pub fn end(&self, until: Instant) {
        let closing: Vec<Child> = self
            .opens
            .lock()
            .map(|mut opens| {
                opens.closed = true;
                opens
                    .children
                    .drain()
                    .map(|(_, (_, child))| child)
                    .collect()
            })
            .unwrap_or_default();
        let now = nessa_timer::clock::os::now();
        let asked_until = now + until.saturating_duration_since(now).mul_f32(0.6);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                end_opens(closing, asked_until, || false);
                while self.closing.load(Ordering::SeqCst) > 0
                    && nessa_timer::clock::os::now() < until
                {
                    nessa_timer::clock::os::sleep(Duration::from_millis(20));
                }
            });
            self.end_forwards(asked_until, until);
        });
    }

    fn end_forwards(&self, asked_until: Instant, until: Instant) {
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
        while self.syncing.try_lock().is_err() && nessa_timer::clock::os::now() < asked_until {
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
        let mut stubborn = Vec::new();
        for forward in &forwards {
            let now = nessa_timer::clock::os::now();
            if !forward.wait_removed(asked_until.saturating_duration_since(now)) {
                stubborn.push(forward.clone());
            }
        }
        for forward in &stubborn {
            forward.kill();
        }
        for forward in &stubborn {
            forward.wait_removed(until.saturating_duration_since(nessa_timer::clock::os::now()));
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
        let mut command = self.command(&["open", alias])?;
        let (number, stdout, stderr, earlier) = {
            let mut opens = self
                .opens
                .lock()
                .map_err(|_| "SSH hosts are unavailable.")?;
            if opens.closed {
                return Err("The app is quitting.".into());
            }
            let mut child = command
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| format!("nessa host open could not start: {error}"))?;
            opens.next += 1;
            let number = opens.next;
            let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
            let earlier = opens.children.insert(alias.to_owned(), (number, child));
            self.closing
                .fetch_add(usize::from(earlier.is_some()), Ordering::SeqCst);
            (number, stdout, stderr, earlier)
        };
        if let Some((_, earlier)) = earlier {
            self.end_open(earlier);
        }
        let (ready, opened) = std::sync::mpsc::channel::<()>();
        if let Some(stderr) = stderr {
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
        let receipt = stdout.map(|mut stdout| {
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = stdout.read_to_string(&mut text);
                text
            })
        });
        let started = nessa_timer::clock::os::now();
        loop {
            let state = self.open_state(alias, number, opened.try_recv().is_ok())?;
            match state {
                OpenState::Ready => return Ok(()),
                OpenState::Ended => {
                    let text = receipt
                        .and_then(|reader| reader.join().ok())
                        .unwrap_or_default();
                    return Err(open_refusal(&text));
                }
                OpenState::Waiting => {}
            }
            if nessa_timer::clock::os::now() - started > OPEN_READY_WAIT {
                self.close_numbered(alias, number);
                return Err("nessa host open did not open the browser in time.".into());
            }
            nessa_timer::clock::os::sleep(Duration::from_millis(50));
        }
    }

    fn open_state(&self, alias: &str, number: u64, ready: bool) -> Result<OpenState, String> {
        let mut opens = self
            .opens
            .lock()
            .map_err(|_| "SSH hosts are unavailable.")?;
        let Some((held, child)) = opens.children.get_mut(alias) else {
            return Err("Open was stopped.".into());
        };
        if *held != number {
            return Err("Open was stopped.".into());
        }
        if ready {
            return Ok(OpenState::Ready);
        }
        if let Ok(Some(_)) = child.try_wait() {
            opens.children.remove(alias);
            return Ok(OpenState::Ended);
        }
        Ok(OpenState::Waiting)
    }

    fn take_open(&self, opens: &mut Opens, alias: &str) -> Option<(u64, Child)> {
        let taken = opens.children.remove(alias);
        self.closing
            .fetch_add(usize::from(taken.is_some()), Ordering::SeqCst);
        taken
    }

    fn end_open(&self, child: Child) {
        end_opens(
            vec![child],
            nessa_timer::clock::os::now() + OPEN_WAIT,
            || self.opens.lock().is_ok_and(|opens| opens.closed),
        );
        self.closing.fetch_sub(1, Ordering::SeqCst);
    }

    fn close_numbered(&self, alias: &str, number: u64) {
        let open = self
            .opens
            .lock()
            .ok()
            .and_then(|mut opens| match opens.children.get(alias) {
                Some((held, _)) if *held == number => self.take_open(&mut opens, alias),
                _ => None,
            });
        if let Some((_, child)) = open {
            self.end_open(child);
        }
    }

    fn close_open(&self, alias: &str) {
        let open = self
            .opens
            .lock()
            .ok()
            .and_then(|mut opens| self.take_open(&mut opens, alias));
        if let Some((_, child)) = open {
            self.end_open(child);
        }
    }
}

enum OpenState {
    Waiting,
    Ready,
    Ended,
}

impl Drop for SshHosts {
    fn drop(&mut self) {
        self.end(nessa_timer::clock::os::now() + DROPPED_WITHIN);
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

fn end_opens(mut children: Vec<Child>, until: Instant, hurry: impl Fn() -> bool) {
    for child in &children {
        // SAFETY: the child is not reaped yet, so its pid is still ours, and SIGINT is a valid signal.
        let _ = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    }
    while children
        .iter_mut()
        .any(|child| matches!(child.try_wait(), Ok(None)))
        && nessa_timer::clock::os::now() < until
        && !hurry()
    {
        nessa_timer::clock::os::sleep(Duration::from_millis(50));
    }
    for mut child in children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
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

    fn opening(log: &std::path::Path) -> (tempfile::TempDir, Arc<SshHosts>) {
        let home = tempfile::tempdir().unwrap();
        let nessa = home.path().join("nessa");
        std::fs::write(
            &nessa,
            format!("#!/bin/sh\necho $$ >> {}\nexec sleep 600\n", log.display()),
        )
        .unwrap();
        std::fs::set_permissions(&nessa, std::fs::Permissions::from_mode(0o755)).unwrap();
        let hosts = Arc::new(SshHosts::new(SshPlace {
            cli: Some(CliPlace {
                nessa,
                stage: "prod".into(),
                data_dir: None,
                instance: None,
            }),
            ssh: "ssh".into(),
            home: Some(home.path().to_path_buf()),
            login_path: Arc::new(|| None),
        }));
        (home, hosts)
    }

    fn waiting_open(
        hosts: &Arc<SshHosts>,
        log: &std::path::Path,
    ) -> (std::thread::JoinHandle<Result<(), String>>, String) {
        let opener = {
            let hosts = hosts.clone();
            std::thread::spawn(move || hosts.open("box"))
        };
        let started = nessa_timer::clock::os::now();
        while masters(log).is_empty()
            && nessa_timer::clock::os::now() - started < Duration::from_secs(10)
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(20));
        }
        let pid = masters(log).pop().expect("nessa host open started");
        (opener, pid)
    }

    #[test]
    fn quitting_while_open_waits_ends_it_and_refuses_new_opens() {
        let scratch = tempfile::tempdir().unwrap();
        let log = scratch.path().join("opens");
        let (_home, hosts) = opening(&log);
        let (opener, pid) = waiting_open(&hosts, &log);
        hosts.end(nessa_timer::clock::os::now() + Duration::from_secs(5));
        assert!(opener.join().unwrap().is_err());
        assert!(!alive(&pid));
        assert_eq!(hosts.open("box"), Err("The app is quitting.".into()));
        assert_eq!(masters(&log).len(), 1);
    }

    fn stubborn(script: &std::path::Path, log: &std::path::Path) {
        std::fs::write(
            script,
            format!(
                "#!/bin/sh\ncase \"$*\" in *-O*) exit 1;; esac\ntrap '' TERM INT\necho $$ >> {}\nexec sleep 600\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn spec_hostquit_001_processes_that_ignore_the_ask_are_ended_within_the_limit() {
        let scratch = tempfile::tempdir().unwrap();
        let (opens, forwards) = (scratch.path().join("opens"), scratch.path().join("masters"));
        let (nessa, ssh) = (scratch.path().join("nessa"), scratch.path().join("ssh"));
        stubborn(&nessa, &opens);
        stubborn(&ssh, &forwards);
        let hosts = Arc::new(SshHosts::new(SshPlace {
            cli: Some(CliPlace {
                nessa,
                stage: "prod".into(),
                data_dir: None,
                instance: None,
            }),
            ssh: ssh.into_os_string(),
            home: Some(scratch.path().to_path_buf()),
            login_path: Arc::new(|| None),
        }));
        let (opener, open) = waiting_open(&hosts, &opens);
        hosts
            .hold(&[host("gw-lab", free_port())], Arc::new(|_| {}))
            .unwrap();
        let waited = nessa_timer::clock::os::now();
        while masters(&forwards).is_empty()
            && nessa_timer::clock::os::now() - waited < Duration::from_secs(10)
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(20));
        }
        let master = masters(&forwards).pop().expect("ssh started");

        let started = nessa_timer::clock::os::now();
        hosts.end(started + Duration::from_secs(2));

        assert!(nessa_timer::clock::os::now() - started < Duration::from_millis(2500));
        assert!(!alive(&open), "the open was left running");
        assert!(!alive(&master), "the ssh connection was left running");
        assert!(opener.join().unwrap().is_err());
    }

    #[test]
    fn removing_a_host_while_open_waits_ends_it() {
        let scratch = tempfile::tempdir().unwrap();
        let log = scratch.path().join("opens");
        let (_home, hosts) = opening(&log);
        let (opener, pid) = waiting_open(&hosts, &log);
        hosts.close_open("box");
        assert_eq!(opener.join().unwrap(), Err("Open was stopped.".into()));
        assert!(!alive(&pid));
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
        hosts.end(nessa_timer::clock::os::now() + Duration::from_secs(5));
        assert!(
            masters(&log).iter().all(|pid| !alive(pid)),
            "quit left a master"
        );
        assert!(std::net::TcpListener::bind(("127.0.0.1", second)).is_ok());
        assert!(hosts.hold(&[host("gw-lab", second)], emit).is_err());
    }
}
