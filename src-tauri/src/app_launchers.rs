//! Each installed app as an app of its own: one launcher per app, run by its
//! own copy of `nessa-app-host` (`src/bin/nessa-app-host.rs`).
//!
//! ```text
//! macOS   ~/Applications/Nessa Apps/<app>.app
//!           Contents/Info.plist            its own name, bundle id and icon
//!           Contents/MacOS/<app>           a copy of nessa-app-host
//!           Contents/Resources/AppIcon.icns   from the package's PNG icon
//!           Contents/Resources/nessa-app/  app.json, host.sha256, running.lock,
//!                                          running.pid; a dynamic app's
//!                                          credential.json and server/
//! Linux   <config>/installed-apps/<app>/   app.json, <app>, icon.png, locks
//!         $XDG_DATA_HOME/applications/so.nessa.app[.<stage>].<app>.desktop
//! Windows <config>/installed-apps/<app>/   app.json, <app>.exe, locks
//! ```
//!
//! On macOS a process's Dock tile, name and icon come from the bundle its
//! executable sits in, so each app's bundle holds a copy of the host rather
//! than pointing at Nessa's. A copy also gives each app its own taskbar group
//! on Windows and its own window class on Linux.
//!
//! The gateway stays the authority on what is installed. A launcher is a copy
//! of one verified package that its host verifies again before drawing, so
//! the app opens from Finder, Launchpad or the menu with Nessa closed. Who is
//! running is the launcher's own running lock: held is running, and it goes
//! with the process however the app was opened or ended.
//!
//! A development Nessa's launchers carry its stage in their folder, bundle id
//! and menu entry, so they never take the shipped Nessa's apps' places.
// Not yet behind a process port: on the burn-down list in
// scripts/workspace-lints.test.mjs, which only shrinks.
#![allow(clippy::disallowed_types)]

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime};

use fs2::FileExt;
use nessa_app_package::{
    launcher_record, read_launcher_record, VerifiedPackage, APP_CREDENTIAL, DECISIONS, GRANTS,
    LAUNCHER_RECORD, MAX_APP_CREDENTIAL_BYTES, MAX_GRANTS_BYTES, MAX_LAUNCHER_RECORD_BYTES,
    RUNNING_LOCK, RUNNING_PID,
};
use sha2::{Digest, Sha256};

use crate::installed_apps::Launchers;

/// The host binary, beside Nessa's own executable in every build.
pub const APP_HOST: &str = "nessa-app-host";

/// The digest of the host a launcher's executable was copied from, beside
/// its record, so placing again need not read either binary.
const HOST_DIGEST: &str = "host.sha256";

/// How long Stop waits for an app's process to end.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// How long Open waits for an app to hold its running lock. The host holds
/// it before it draws, once it has verified the launcher.
const START_WAIT: Duration = Duration::from_secs(10);

/// How long Stop waits for a just-started app to name its process.
const NAME_WAIT: Duration = Duration::from_secs(2);

const POLL: Duration = Duration::from_millis(50);

/// How a launcher is laid out on this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A macOS app bundle, `<app>.app`.
    Bundle,
    /// A folder holding the record and the host, named `<app>`.
    Folder,
}

/// Where launchers go and what runs them.
pub struct AppLaunchers {
    layout: Layout,
    /// The folder every launcher sits in.
    root: PathBuf,
    /// Linux only: where desktop entries go, so the app is in the menu.
    menu: Option<PathBuf>,
    /// The `nessa-app-host` each launcher gets a copy of.
    host: PathBuf,
    /// A development stage, in bundle ids and menu entries; None when shipped.
    stage: Option<String>,
    /// The host's digest, for the size and time it was read at.
    host_digest: Mutex<Option<(u64, SystemTime, String)>>,
}

impl AppLaunchers {
    pub fn new(
        layout: Layout,
        root: PathBuf,
        menu: Option<PathBuf>,
        host: PathBuf,
        stage: Option<&str>,
    ) -> Self {
        Self {
            layout,
            root,
            menu,
            host,
            stage: stage.map(|stage| {
                stage
                    .chars()
                    .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
                    .collect()
            }),
            host_digest: Mutex::new(None),
        }
    }

    /// The launchers for this platform: `stage` keeps a development Nessa's
    /// apps apart from the shipped one's.
    pub fn native(
        home: &Path,
        config: &Path,
        data: &Path,
        stage: &str,
        gateway_home: Option<&str>,
        nessa_folder: &Path,
    ) -> io::Result<Self> {
        let host = nessa_folder.join(format!("{APP_HOST}{}", std::env::consts::EXE_SUFFIX));
        let scope = match gateway_home {
            None => (stage != "prod").then(|| stage.to_owned()),
            Some(home) => Some(format!("{stage}-{home}")),
        };
        let launchers = if cfg!(target_os = "macos") {
            let folder = match &scope {
                None => "Nessa Apps".to_owned(),
                Some(stage) => format!("Nessa Apps ({stage})"),
            };
            Self::new(
                Layout::Bundle,
                home.join("Applications").join(folder),
                None,
                host,
                scope.as_deref(),
            )
        } else {
            let folder = match gateway_home {
                None => "installed-apps".to_owned(),
                Some(home) => format!("installed-apps-{home}"),
            };
            Self::new(
                Layout::Folder,
                config.join(folder),
                cfg!(target_os = "linux").then(|| data.join("applications")),
                host,
                scope.as_deref(),
            )
        };
        Ok(launchers)
    }

    /// The launcher itself: the bundle, or the folder.
    fn launcher(&self, app: &str) -> PathBuf {
        match self.layout {
            Layout::Bundle => self.root.join(format!("{app}.app")),
            Layout::Folder => self.root.join(file_stem(app, cfg!(windows))),
        }
    }

    /// The launcher's folder: its record and running lock.
    fn folder(&self, app: &str) -> PathBuf {
        self.folder_in(&self.launcher(app))
    }

    /// The folder inside a launcher laid out at `launcher`.
    fn folder_in(&self, launcher: &Path) -> PathBuf {
        match self.layout {
            Layout::Bundle => launcher
                .join("Contents")
                .join("Resources")
                .join("nessa-app"),
            Layout::Folder => launcher.to_owned(),
        }
    }

    /// Keep `record`, a dynamic app's credential, in its launcher: written
    /// whole, readable by this user alone, then swapped in.
    fn write_credential(&self, app: &str, record: &[u8]) -> Result<(), String> {
        let folder = self.folder(app);
        if !folder.join(LAUNCHER_RECORD).is_file() {
            return Err(format!("{app} has no launcher"));
        }
        let written = folder.join(format!(".{APP_CREDENTIAL}.{}", std::process::id()));
        let kept = private_file(&written, record)
            .and_then(|()| fs::rename(&written, folder.join(APP_CREDENTIAL)));
        if let Err(error) = kept {
            let _ = fs::remove_file(&written);
            return Err(format!("could not keep {app}'s credential: {error}"));
        }
        Ok(())
    }

    fn executable(&self, app: &str) -> PathBuf {
        match self.layout {
            Layout::Bundle => self.launcher(app).join("Contents").join("MacOS").join(app),
            Layout::Folder => self.launcher(app).join(format!(
                "{}{}",
                file_stem(app, cfg!(windows)),
                std::env::consts::EXE_SUFFIX
            )),
        }
    }

    /// `app` named with the stage, for ids the system keeps: the bundle id
    /// and the menu entry.
    fn scoped(&self, app: &str) -> String {
        match &self.stage {
            Some(stage) => format!("{stage}.{app}"),
            None => app.to_owned(),
        }
    }

    fn menu_entry(&self, app: &str) -> Option<PathBuf> {
        self.menu
            .as_ref()
            .map(|menu| menu.join(format!("so.nessa.app.{}.desktop", self.scoped(app))))
    }

    /// The host's digest, read again only when its size or time changed.
    fn host_digest(&self) -> io::Result<String> {
        let metadata = fs::metadata(&self.host)?;
        let stamp = (metadata.len(), metadata.modified()?);
        let mut cached = self
            .host_digest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((len, time, digest)) = cached.as_ref() {
            if (*len, *time) == stamp {
                return Ok(digest.clone());
            }
        }
        let mut hasher = Sha256::new();
        io::copy(&mut File::open(&self.host)?, &mut hasher)?;
        let digest: String = hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        *cached = Some((stamp.0, stamp.1, digest.clone()));
        Ok(digest)
    }

    /// The launchers placed now, by app, in name order.
    /// Where a removed launcher's decisions wait for the audit: beside the
    /// launchers, so setting them aside is a rename.
    fn aside(&self) -> PathBuf {
        self.root.join(".decisions")
    }

    fn names(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !name.starts_with('.'))
            .filter_map(|name| match self.layout {
                Layout::Bundle => name.strip_suffix(".app").map(str::to_owned),
                Layout::Folder => Some(app_of_stem(&name).to_owned()),
            })
            .collect();
        names.sort();
        names
    }

    /// Write `package`'s launcher, replacing one that holds anything else.
    /// One that already holds exactly this package and host is left as it is,
    /// so placing a running app again does not pull its files away.
    fn place_package(&self, package: &VerifiedPackage) -> Result<(), String> {
        let app = package.manifest().app_id().as_str();
        let record = launcher_record(package)
            .map_err(|refusal| format!("could not write {app}'s launcher: {refusal:?}"))?;
        let host = self.host_digest().map_err(|error| {
            format!(
                "could not write {app}'s launcher: {}: {error}",
                self.host.display()
            )
        })?;
        let (same_record, same_host) = self.holds(app, &record, &host);
        if same_record && (same_host || self.is_running(app)) {
            // A running app keeps its files; a new host waits for its next run.
            return Ok(());
        }
        if self.is_running(app) {
            return Err(format!("{app} is open with other files; stop it first"));
        }
        fs::create_dir_all(&self.root).map_err(|error| place_error(app, &error))?;
        let staging = self
            .root
            .join(format!(".{app}.placing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        let written = self
            .write_launcher(package, &record, &host, &staging)
            .and_then(|()| self.carry_kept(package, &staging));
        let swapped = written.and_then(|()| swap_in(&staging, &self.launcher(app)));
        if let Err(error) = swapped {
            let _ = fs::remove_dir_all(&staging);
            return Err(place_error(app, &error));
        }
        if let Some(entry) = self.menu_entry(app) {
            let written = entry
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| {
                    fs::write(
                        &entry,
                        desktop_entry(app, &self.executable(app), &self.folder(app)),
                    )
                });
            written.map_err(|error| place_error(app, &error))?;
        }
        Ok(())
    }

    /// A new launcher in `staging` keeps what Nessa keeps in the old one,
    /// so a new Nessa's host costs an app neither its grants nor, for a
    /// dynamic app, its sign-in. A static app has no server to use a
    /// credential, so none is kept for it. Grants name the digest they were
    /// made for, so ones kept for other bytes allow nothing.
    fn carry_kept(&self, package: &VerifiedPackage, staging: &Path) -> io::Result<()> {
        let app = package.manifest().app_id().as_str();
        let mut kept = vec![GRANTS, DECISIONS];
        if package.manifest().server().is_some() {
            kept.push(APP_CREDENTIAL);
        }
        for name in kept {
            match fs::read(self.folder(app).join(name)) {
                Ok(bytes) => private_file(&self.folder_in(staging).join(name), &bytes)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Whether `app`'s launcher holds exactly `record`, and a copy of the
    /// host whose digest is `host`.
    fn holds(&self, app: &str, record: &[u8], host: &str) -> (bool, bool) {
        let folder = self.folder(app);
        let same_record = fs::read(folder.join(LAUNCHER_RECORD)).is_ok_and(|held| held == record);
        let same_host = self.executable(app).is_file()
            && fs::read_to_string(folder.join(HOST_DIGEST)).is_ok_and(|held| held == host);
        (same_record, same_host)
    }

    /// Write the launcher whole into `staging`, laid out as it will be.
    fn write_launcher(
        &self,
        package: &VerifiedPackage,
        record: &[u8],
        host: &str,
        staging: &Path,
    ) -> io::Result<()> {
        let app = package.manifest().app_id().as_str();
        let icon = package
            .manifest()
            .icon()
            .filter(|path| path.ends_with(".png"))
            .and_then(|path| package.asset(path));
        let (folder, executable) = match self.layout {
            Layout::Bundle => {
                let contents = staging.join("Contents");
                let resources = contents.join("Resources");
                fs::create_dir_all(contents.join("MacOS"))?;
                fs::create_dir_all(&resources)?;
                let icns = icon.and_then(icns_from_png);
                if let Some(icns) = &icns {
                    fs::write(resources.join("AppIcon.icns"), icns)?;
                }
                fs::write(
                    contents.join("Info.plist"),
                    info_plist(
                        app,
                        &self.scoped(app),
                        package.manifest().package_version(),
                        icns.is_some(),
                    ),
                )?;
                (
                    resources.join("nessa-app"),
                    contents.join("MacOS").join(app),
                )
            }
            Layout::Folder => {
                if let Some(png) = icon {
                    fs::create_dir_all(staging)?;
                    fs::write(staging.join("icon.png"), png)?;
                }
                (
                    staging.to_owned(),
                    staging.join(format!(
                        "{}{}",
                        file_stem(app, cfg!(windows)),
                        std::env::consts::EXE_SUFFIX
                    )),
                )
            }
        };
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(LAUNCHER_RECORD), record)?;
        fs::copy(&self.host, &executable).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("copy {}: {error}", self.host.display()),
            )
        })?;
        not_quarantined(&executable)?;
        fs::write(folder.join(HOST_DIGEST), host)?;
        Ok(())
    }

    /// Remove `app`'s launcher and its menu entry; nothing when there is none.
    fn remove_launcher(&self, app: &str) -> Result<(), String> {
        if self.is_running(app) {
            return Err(format!("{app} is still open"));
        }
        if let Some(entry) = self.menu_entry(app) {
            remove_file(&entry).map_err(|error| remove_error(app, &error))?;
        }
        match fs::remove_dir_all(self.launcher(app)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(remove_error(app, &error)),
            _ => Ok(()),
        }
    }

    /// Open `app` as the system opens any app: through Launch Services on
    /// macOS, so a second Open brings the running one forward. Done once the
    /// app holds its running lock; an app that does not verify, or ends
    /// before it holds it, is an error.
    fn launch_app(&self, app: &str) -> Result<(), String> {
        let executable = self.executable(app);
        if !executable.is_file() {
            return Err(format!("{app} has no launcher"));
        }
        let quiet = |command: &mut Command| {
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        };
        let deadline = nessa_timer::clock::os::now() + START_WAIT;
        match self.layout {
            Layout::Bundle => {
                let mut open = Command::new("open");
                open.arg(self.launcher(app));
                quiet(&mut open);
                let status = open
                    .status()
                    .map_err(|error| format!("could not open {app}: {error}"))?;
                if !status.success() {
                    return Err(format!("could not open {app}: open ended {status}"));
                }
                while !self.is_running(app) {
                    if nessa_timer::clock::os::now() > deadline {
                        return Err(format!("{app} did not start"));
                    }
                    nessa_timer::clock::os::sleep(POLL);
                }
                Ok(())
            }
            Layout::Folder => {
                let mut host = Command::new(&executable);
                host.arg("--app").arg(self.folder(app));
                quiet(&mut host);
                let mut child = host
                    .spawn()
                    .map_err(|error| format!("could not open {app}: {error}"))?;
                loop {
                    if self.is_running(app) {
                        break;
                    }
                    match child.try_wait() {
                        // A second launch leaves at once with the first still
                        // open; any other end before the lock is a failure.
                        Ok(Some(status)) if status.success() => return Ok(()),
                        Ok(Some(status)) => {
                            return Err(format!("{app} did not start: it ended {status}"))
                        }
                        Ok(None) if nessa_timer::clock::os::now() > deadline => {
                            return Err(format!("{app} did not start"))
                        }
                        Ok(None) => nessa_timer::clock::os::sleep(POLL),
                        Err(error) => return Err(format!("could not open {app}: {error}")),
                    }
                }
                // Reap it, so an ended app leaves no zombie behind.
                thread::spawn(move || {
                    let _ = child.wait();
                });
                Ok(())
            }
        }
    }

    /// Whether `app`'s host holds its running lock now.
    pub fn is_running(&self, app: &str) -> bool {
        held(&self.folder(app).join(RUNNING_LOCK))
    }

    /// End `app`'s process, and wait for it to go. Nothing when it is not
    /// running. The id is read only while the lock is held, and signalled
    /// only when it names a process running this launcher's own executable,
    /// so a stale or reused id is never signalled.
    fn stop_app(&self, app: &str) -> Result<(), String> {
        if !self.is_running(app) {
            return Ok(());
        }
        let executable = self.executable(app);
        let named = nessa_timer::clock::os::now() + NAME_WAIT;
        let pid = loop {
            let pid = fs::read_to_string(self.folder(app).join(RUNNING_PID))
                .ok()
                .and_then(|pid| pid.trim().parse::<u32>().ok())
                .filter(|pid| runs(*pid, &executable));
            match pid {
                Some(pid) => break pid,
                None if !self.is_running(app) => return Ok(()),
                // A host that has just taken the lock is naming itself.
                None if nessa_timer::clock::os::now() < named => {
                    nessa_timer::clock::os::sleep(POLL)
                }
                None => {
                    return Err(format!(
                        "could not stop {app}: it named no process of its own"
                    ))
                }
            }
        };
        end_process(pid).map_err(|error| format!("could not stop {app}: {error}"))?;
        let deadline = nessa_timer::clock::os::now() + STOP_WAIT;
        while self.is_running(app) {
            if nessa_timer::clock::os::now() > deadline {
                return Err(format!("{app} did not stop"));
            }
            nessa_timer::clock::os::sleep(POLL);
        }
        Ok(())
    }
}

impl Launchers for AppLaunchers {
    fn place(&self, package: &VerifiedPackage) -> Result<(), String> {
        self.place_package(package)
    }

    fn launch(&self, app: &str) -> Result<(), String> {
        self.launch_app(app)
    }

    fn stop(&self, app: &str) -> Result<(), String> {
        self.stop_app(app)
    }

    fn remove(&self, app: &str) -> Result<(), String> {
        self.remove_launcher(app)
    }

    fn placed(&self) -> Vec<String> {
        self.names()
    }

    fn running(&self) -> Vec<String> {
        self.names()
            .into_iter()
            .filter(|app| self.is_running(app))
            .collect()
    }

    fn keep_credential(&self, app: &str, record: &[u8]) -> Result<(), String> {
        self.write_credential(app, record)
    }

    fn record(&self, app: &str) -> Option<VerifiedPackage> {
        let bytes = read_capped(
            &self.folder(app).join(LAUNCHER_RECORD),
            MAX_LAUNCHER_RECORD_BYTES,
        )?;
        read_launcher_record(&bytes)
            .ok()
            .filter(|package| package.manifest().app_id().as_str() == app)
    }

    fn forget_credential(&self, app: &str) -> Result<(), String> {
        remove_file(&self.folder(app).join(APP_CREDENTIAL))
            .map_err(|error| format!("could not remove {app}'s credential: {error}"))
    }

    fn keep_grants(&self, app: &str, grants: &[u8]) -> Result<(), String> {
        let folder = self.folder(app);
        if !folder.join(LAUNCHER_RECORD).is_file() {
            return Err(format!("{app} has no launcher"));
        }
        // Written whole and swapped in, so the app's host never reads half.
        let written = folder.join(format!(".{GRANTS}.{}", std::process::id()));
        let kept =
            fs::write(&written, grants).and_then(|()| fs::rename(&written, folder.join(GRANTS)));
        if let Err(error) = kept {
            let _ = fs::remove_file(&written);
            return Err(format!("could not keep {app}'s grants: {error}"));
        }
        Ok(())
    }

    fn grants(&self, app: &str) -> Option<Vec<u8>> {
        read_capped(&self.folder(app).join(GRANTS), MAX_GRANTS_BYTES)
    }

    fn set_aside_decisions(&self, app: &str) -> Result<(), String> {
        let from = self.folder(app).join(DECISIONS);
        if !from.exists() {
            return Ok(());
        }
        let aside = self.aside();
        let to = aside.join(format!("{app}.jsonl"));
        let moved = fs::create_dir_all(&aside).and_then(|()| {
            if !to.exists() {
                return fs::rename(&from, &to);
            }
            let mut lines = Vec::new();
            if fs::read(&to)?.last().is_some_and(|last| *last != b'\n') {
                lines.push(b'\n');
            }
            lines.extend(fs::read(&from)?);
            let mut held = fs::OpenOptions::new().append(true).open(&to)?;
            io::Write::write_all(&mut held, &lines)?;
            held.sync_data()?;
            fs::remove_file(&from)
        });
        moved.map_err(|error| format!("could not set {app}'s decisions aside: {error}"))
    }

    fn aside_decisions(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let aside = self.aside();
        let entries = match fs::read_dir(&aside) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(format!("could not read {}: {error}", aside.display())),
        };
        let mut held = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Some(app) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".jsonl"))
                .filter(|app| !app.starts_with('.'))
            else {
                continue;
            };
            let lines = fs::read(&path)
                .map_err(|error| format!("could not read {}: {error}", path.display()))?;
            held.push((app.to_owned(), lines));
        }
        held.sort();
        Ok(held)
    }

    fn forget_aside_decisions(&self, app: &str) -> Result<(), String> {
        remove_file(&self.aside().join(format!("{app}.jsonl")))
            .map_err(|error| format!("could not drop {app}'s kept decisions: {error}"))
    }

    fn credential(&self, app: &str) -> Option<Vec<u8>> {
        let file = File::open(self.folder(app).join(APP_CREDENTIAL)).ok()?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(file, MAX_APP_CREDENTIAL_BYTES as u64 + 1),
            &mut bytes,
        )
        .ok()?;
        Some(bytes)
    }
}

/// The file at `path`, when it holds at most `cap` bytes.
fn read_capped(path: &Path, cap: usize) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(file, cap as u64 + 1), &mut bytes).ok()?;
    (bytes.len() <= cap).then_some(bytes)
}

/// Write `bytes` to a new file at `path` only this user can read.
fn private_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Whether a host holds `lock`. The host holds it exclusively; a probe takes
/// it shared for an instant, so probes never refuse each other, and a host
/// starting just then retries (`nessa-app-host`'s `LOCK_TRIES`).
fn held(lock: &Path) -> bool {
    let Ok(file) = File::open(lock) else {
        return false;
    };
    match FileExt::try_lock_shared(&file) {
        Ok(()) => {
            let _ = FileExt::unlock(&file);
            false
        }
        Err(error) => error.kind() == fs2::lock_contended_error().kind(),
    }
}

/// Whether process `pid` runs `executable`. Windows is not asked: there
/// Stop asks the window to close (`taskkill` without /F), not the process.
#[cfg(target_os = "linux")]
fn runs(pid: u32, executable: &Path) -> bool {
    match (
        fs::read_link(format!("/proc/{pid}/exe")),
        fs::canonicalize(executable),
    ) {
        (Ok(running), Ok(ours)) => running == ours,
        _ => false,
    }
}

#[cfg(target_os = "macos")]
fn runs(pid: u32, executable: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(pid) = libc::c_int::try_from(pid) else {
        return false;
    };
    let mut buffer = vec![0u8; 4096];
    // SAFETY: the buffer is as long as the size passed, and is only read up
    // to the length written.
    let written =
        unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    let Ok(written) = usize::try_from(written) else {
        return false;
    };
    let running = Path::new(std::ffi::OsStr::from_bytes(&buffer[..written]));
    match (fs::canonicalize(running), fs::canonicalize(executable)) {
        (Ok(running), Ok(ours)) => running == ours,
        _ => false,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn runs(_pid: u32, _executable: &Path) -> bool {
    true
}

/// A copied executable keeps no download quarantine, which would stop it
/// opening as an app the person chose (macOS only).
#[cfg(target_os = "macos")]
fn not_quarantined(executable: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let path =
        std::ffi::CString::new(executable.as_os_str().as_bytes()).map_err(io::Error::other)?;
    // SAFETY: both are NUL-terminated strings that outlive the call.
    let removed = unsafe { libc::removexattr(path.as_ptr(), c"com.apple.quarantine".as_ptr(), 0) };
    if removed == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ENOATTR) {
        Ok(())
    } else {
        Err(error)
    }
}

#[cfg(not(target_os = "macos"))]
fn not_quarantined(_executable: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn end_process(pid: u32) -> io::Result<()> {
    let pid = libc::pid_t::try_from(pid).map_err(io::Error::other)?;
    // SAFETY: `kill` only sends a signal; the id was read while its owner
    // held the running lock, and names a process running this launcher.
    if unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn end_process(pid: u32) -> io::Result<()> {
    // Without /F, taskkill asks the window to close, as its close button does.
    let status = Command::new("taskkill")
        .args(["/PID", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("taskkill ended {status}")))
    }
}

/// The name `app`'s folder and executable take. Windows keeps device names
/// such as `con`, `nul` or `com1` for itself, whatever follows them, so
/// there such an app's files are named `_<app>`: no app id starts with `_`,
/// so the name still reads back as exactly one app.
fn file_stem(app: &str, windows: bool) -> String {
    let reserved = matches!(app, "con" | "prn" | "aux" | "nul")
        || ((app.starts_with("com") || app.starts_with("lpt"))
            && app.len() == 4
            && app.as_bytes()[3].is_ascii_digit());
    if windows && reserved {
        format!("_{app}")
    } else {
        app.to_owned()
    }
}

/// The app a launcher folder named `stem` is for.
fn app_of_stem(stem: &str) -> &str {
    stem.strip_prefix('_').unwrap_or(stem)
}

/// Put `staging` where `launcher` is, keeping the old one until the new one
/// is in place.
fn swap_in(staging: &Path, launcher: &Path) -> io::Result<()> {
    let parent = launcher.parent().unwrap_or(Path::new("."));
    let name = launcher
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let old = parent.join(format!(".{name}.old-{}", std::process::id()));
    let _ = fs::remove_dir_all(&old);
    let had = match fs::rename(launcher, &old) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    if let Err(error) = fs::rename(staging, launcher) {
        if had {
            let _ = fs::rename(&old, launcher);
        }
        return Err(error);
    }
    if had {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(())
}

fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn place_error(app: &str, error: &io::Error) -> String {
    format!("could not write {app}'s launcher: {error}")
}

fn remove_error(app: &str, error: &io::Error) -> String {
    format!("could not remove {app}'s launcher: {error}")
}

fn xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The bundle's Info.plist: its own identity, so the Dock and Finder treat it
/// as an app of its own.
fn info_plist(app: &str, scoped: &str, version: &str, icon: bool) -> String {
    let app = xml_text(app);
    let scoped = xml_text(scoped);
    let version = xml_text(version);
    let icon = if icon {
        "  <key>CFBundleIconFile</key>\n  <string>AppIcon</string>\n"
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>{app}</string>
  <key>CFBundleExecutable</key>
  <string>{app}</string>
{icon}  <key>CFBundleIdentifier</key>
  <string>so.nessa.installed.{scoped}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>{app}</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
  <key>CFBundleVersion</key>
  <string>{version}</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
"#
    )
}

/// An `.icns` holding the PNG as is, when it is a square of a size the
/// format names. Any other image leaves the bundle with the system's icon.
fn icns_from_png(png: &[u8]) -> Option<Vec<u8>> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 24 || !png.starts_with(SIGNATURE) || &png[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(png[20..24].try_into().ok()?);
    let kind: &[u8; 4] = match (width == height).then_some(width)? {
        16 => b"icp4",
        32 => b"icp5",
        64 => b"icp6",
        128 => b"ic07",
        256 => b"ic08",
        512 => b"ic09",
        1024 => b"ic10",
        _ => return None,
    };
    let entry = u32::try_from(png.len() + 8).ok()?;
    let total = entry.checked_add(8)?;
    let mut icns = Vec::with_capacity(total as usize);
    icns.extend_from_slice(b"icns");
    icns.extend_from_slice(&total.to_be_bytes());
    icns.extend_from_slice(kind);
    icns.extend_from_slice(&entry.to_be_bytes());
    icns.extend_from_slice(png);
    Some(icns)
}

/// A freedesktop menu entry for the app. Paths are quoted as the
/// specification asks, so a space in the user's folder survives.
fn desktop_entry(app: &str, executable: &Path, folder: &Path) -> String {
    let quote = |path: &Path| {
        let text = path.to_string_lossy();
        let mut quoted = String::from("\"");
        for character in text.chars() {
            if matches!(character, '"' | '`' | '$' | '\\') {
                quoted.push('\\');
            }
            quoted.push(character);
        }
        quoted.push('"');
        // A literal `%` is doubled; `\` was escaped above and is escaped
        // again by the string level of the format.
        quoted.replace('%', "%%").replace('\\', "\\\\")
    };
    let icon = folder.join("icon.png");
    let icon = if icon.is_file() {
        format!("Icon={}\n", icon.to_string_lossy())
    } else {
        String::new()
    };
    format!(
        "[Desktop Entry]\nType=Application\nName={app}\nComment=An app installed by Nessa\nExec={} --app {}\n{icon}Terminal=false\nCategories=Utility;\nStartupWMClass={app}\n",
        quote(executable),
        quote(folder),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_app_package::{read_launcher_record, scaffold_package};

    #[test]
    fn spec_gwhome_004_a_gateway_home_keeps_its_launchers_in_a_folder_of_its_own() {
        let native = |home| {
            AppLaunchers::native(
                Path::new("/home"),
                Path::new("/config"),
                Path::new("/data"),
                "dev",
                home,
                Path::new("/nessa"),
            )
            .unwrap()
        };
        let (plain, main, other) = (native(None), native(Some("main")), native(Some("other")));
        assert_eq!(plain.stage.as_deref(), Some("dev"));
        assert_eq!(main.stage.as_deref(), Some("dev-main"));
        assert_ne!(plain.root, main.root);
        assert_ne!(main.root, other.root);
        let usual = if cfg!(target_os = "macos") {
            "/home/Applications/Nessa Apps (dev)"
        } else {
            "/config/installed-apps"
        };
        assert_eq!(plain.root, Path::new(usual));
    }

    fn starter(app: &str) -> VerifiedPackage {
        scaffold_package(app.to_owned(), "1.0.0".to_owned(), None).unwrap()
    }

    fn launchers(layout: Layout) -> (tempfile::TempDir, AppLaunchers) {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("nessa-app-host");
        fs::write(&host, b"host build 1").unwrap();
        let menu = (layout == Layout::Folder).then(|| dir.path().join("applications"));
        let launchers = AppLaunchers::new(layout, dir.path().join("apps"), menu, host, None);
        (dir, launchers)
    }

    #[test]
    fn decisions_set_aside_outlive_the_launcher_and_gather_by_app() {
        for layout in [Layout::Bundle, Layout::Folder] {
            let (_dir, launchers) = launchers(layout);
            launchers.place(&starter("notes")).unwrap();
            launchers.set_aside_decisions("notes").unwrap();
            assert!(launchers.aside_decisions().unwrap().is_empty());
            fs::write(launchers.folder("notes").join(DECISIONS), b"a").unwrap();
            launchers.set_aside_decisions("notes").unwrap();
            launchers.remove("notes").unwrap();
            assert!(launchers.placed().is_empty());
            launchers.place(&starter("notes")).unwrap();
            fs::write(launchers.folder("notes").join(DECISIONS), b"b\n").unwrap();
            launchers.set_aside_decisions("notes").unwrap();
            assert!(!launchers.folder("notes").join(DECISIONS).exists());
            assert_eq!(
                launchers.aside_decisions().unwrap(),
                [("notes".to_owned(), b"a\nb\n".to_vec())]
            );
            launchers.forget_aside_decisions("notes").unwrap();
            assert!(launchers.aside_decisions().unwrap().is_empty());
        }
    }

    #[test]
    fn a_bundle_is_an_app_of_its_own_with_the_verified_package_inside() {
        let (dir, launchers) = launchers(Layout::Bundle);
        let package = starter("notes");
        launchers.place(&package).unwrap();
        let bundle = dir.path().join("apps").join("notes.app").join("Contents");
        let plist = fs::read_to_string(bundle.join("Info.plist")).unwrap();
        assert!(plist.contains("<string>so.nessa.installed.notes</string>"));
        assert!(plist.contains("<key>CFBundleExecutable</key>\n  <string>notes</string>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>"));
        assert_eq!(
            fs::read(bundle.join("MacOS").join("notes")).unwrap(),
            b"host build 1"
        );
        let icns = fs::read(bundle.join("Resources").join("AppIcon.icns")).unwrap();
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(&icns[8..12], b"ic08", "the starter's icon is 256 px");
        let record = fs::read(
            bundle
                .join("Resources")
                .join("nessa-app")
                .join(LAUNCHER_RECORD),
        )
        .unwrap();
        assert_eq!(
            read_launcher_record(&record).unwrap().digest(),
            package.digest()
        );
        assert!(launchers.running().is_empty());
    }

    #[test]
    fn a_folder_launcher_is_in_the_menu_and_goes_with_its_entry() {
        let (dir, launchers) = launchers(Layout::Folder);
        launchers.place(&starter("notes")).unwrap();
        launchers.place(&starter("calendar")).unwrap();
        let folder = dir.path().join("apps").join("notes");
        assert!(folder.join(LAUNCHER_RECORD).is_file());
        assert!(folder.join("icon.png").is_file());
        let entry = dir
            .path()
            .join("applications")
            .join("so.nessa.app.notes.desktop");
        let text = fs::read_to_string(&entry).unwrap();
        assert!(text.contains("Name=notes\n"));
        assert!(text.contains(" --app \""));
        assert!(text.contains("StartupWMClass=notes\n"));

        launchers.remove("notes").unwrap();
        assert!(!folder.exists());
        assert!(!entry.exists());
        assert!(dir.path().join("apps").join("calendar").is_dir());
        // Removing again is nothing.
        launchers.remove("notes").unwrap();
    }

    #[test]
    fn placing_the_same_package_again_leaves_the_launcher_alone() {
        let (dir, launchers) = launchers(Layout::Folder);
        let package = starter("notes");
        launchers.place(&package).unwrap();
        let record = dir.path().join("apps").join("notes").join(LAUNCHER_RECORD);
        let before = fs::metadata(&record).unwrap().modified().unwrap();
        launchers.place(&package).unwrap();
        assert_eq!(fs::metadata(&record).unwrap().modified().unwrap(), before);

        // A new Nessa brings a new host: the launcher takes it.
        fs::write(dir.path().join("nessa-app-host"), b"host build two").unwrap();
        launchers.place(&package).unwrap();
        assert_eq!(
            fs::read(
                dir.path()
                    .join("apps")
                    .join("notes")
                    .join(format!("notes{}", std::env::consts::EXE_SUFFIX))
            )
            .unwrap(),
            b"host build two"
        );
        // Nothing is left half-written beside it.
        let names: Vec<_> = fs::read_dir(dir.path().join("apps"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["notes"]);
    }

    #[test]
    fn running_is_whoever_holds_the_lock() {
        let (dir, launchers) = launchers(Layout::Folder);
        launchers.place(&starter("notes")).unwrap();
        launchers.place(&starter("calendar")).unwrap();
        assert!(launchers.running().is_empty());

        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.path().join("apps").join("notes").join(RUNNING_LOCK))
            .unwrap();
        lock.lock_exclusive().unwrap();
        // Probing from here is another open file description, as another
        // process's would be.
        assert_eq!(launchers.running(), ["notes"]);
        assert!(launchers.remove("notes").is_err(), "an open app stays");
        assert!(
            launchers.place(&starter("notes")).is_ok(),
            "the same package placed again is nothing"
        );
        FileExt::unlock(&lock).unwrap();
        assert!(launchers.running().is_empty());
        // Stop of an app that is not running is nothing.
        launchers.stop("calendar").unwrap();
    }

    #[test]
    fn an_app_without_a_launcher_does_not_open() {
        let (_dir, launchers) = launchers(Layout::Folder);
        assert!(launchers.launch("notes").is_err());
    }

    #[cfg(unix)]
    fn host_script(dir: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let host = dir.join("nessa-app-host");
        fs::write(&host, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&host, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn open_is_an_error_when_the_app_ends_before_it_runs() {
        let (dir, launchers) = launchers(Layout::Folder);
        host_script(dir.path(), "exit 1");
        launchers.place(&starter("notes")).unwrap();
        let refused = launchers.launch("notes").unwrap_err();
        assert!(refused.contains("did not start"), "{refused}");

        // A launch that leaves at once with nothing wrong is the second
        // launch of an app already open.
        host_script(dir.path(), "exit 0");
        launchers.place(&starter("notes")).unwrap();
        launchers.launch("notes").unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn stop_signals_only_a_process_running_the_launcher() {
        let (dir, launchers) = launchers(Layout::Folder);
        launchers.place(&starter("notes")).unwrap();
        let folder = dir.path().join("apps").join("notes");
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(RUNNING_LOCK))
            .unwrap();
        lock.lock_exclusive().unwrap();
        // This test's own id, which is not the launcher's executable: a
        // stale or reused id is never signalled.
        fs::write(folder.join(RUNNING_PID), std::process::id().to_string()).unwrap();
        let refused = launchers.stop("notes").unwrap_err();
        assert!(refused.contains("no process of its own"), "{refused}");
        FileExt::unlock(&lock).unwrap();
    }

    #[test]
    fn a_development_stage_keeps_its_own_ids_and_the_host_digest() {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("nessa-app-host");
        fs::write(&host, b"host build 1").unwrap();
        let launchers = AppLaunchers::new(
            Layout::Folder,
            dir.path().join("apps"),
            Some(dir.path().join("applications")),
            host,
            Some("dev"),
        );
        launchers.place(&starter("notes")).unwrap();
        assert!(dir
            .path()
            .join("applications")
            .join("so.nessa.app.dev.notes.desktop")
            .is_file());
        assert_eq!(
            fs::read_to_string(dir.path().join("apps").join("notes").join(HOST_DIGEST)).unwrap(),
            launchers.host_digest().unwrap()
        );
        assert_eq!(launchers.placed(), ["notes"]);
    }

    #[test]
    fn an_icon_becomes_an_icns_only_when_it_is_a_named_square() {
        let png = |width: u32, height: u32| {
            let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            bytes.extend_from_slice(&width.to_be_bytes());
            bytes.extend_from_slice(&height.to_be_bytes());
            bytes
        };
        let icns = icns_from_png(&png(512, 512)).unwrap();
        assert_eq!(&icns[8..12], b"ic09");
        assert_eq!(
            u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize,
            icns.len()
        );
        assert!(icns_from_png(&png(512, 256)).is_none());
        assert!(icns_from_png(&png(300, 300)).is_none());
        assert!(icns_from_png(b"GIF89a").is_none());
    }

    #[test]
    fn a_windows_device_name_is_never_a_launcher_name() {
        for app in ["con", "nul", "aux", "prn", "com1", "lpt9"] {
            assert_eq!(file_stem(app, true), format!("_{app}"));
            assert_eq!(file_stem(app, false), app);
            assert_eq!(app_of_stem(&file_stem(app, true)), app);
        }
        for app in ["notes", "console", "com", "com10", "nullable"] {
            assert_eq!(file_stem(app, true), app);
        }
    }

    #[test]
    fn names_reach_the_plist_and_menu_as_text() {
        let plist = info_plist("notes", "dev.notes", "1.0 <beta> & \"rc\"", false);
        assert!(plist.contains("<string>so.nessa.installed.dev.notes</string>"));
        assert!(plist.contains("1.0 &lt;beta&gt; &amp; &quot;rc&quot;"));
        assert!(!plist.contains("CFBundleIconFile"));
        let entry = desktop_entry(
            "notes",
            Path::new("/home/a b/apps/notes/notes"),
            Path::new("/home/a b/apps/notes"),
        );
        assert!(
            entry.contains("Exec=\"/home/a b/apps/notes/notes\" --app \"/home/a b/apps/notes\"\n")
        );
        let odd = desktop_entry("notes", Path::new("/x/$HOME%u"), Path::new("/x"));
        assert!(odd.contains(r#"Exec="/x/\\$HOME%%u""#));
    }
}
