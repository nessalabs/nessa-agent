#[cfg(debug_assertions)]
use std::env;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::composition::UpdateDeps;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub from: String,
    pub version: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    Newer(Release),
    Current,
    Installing,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    Announce(Release),
    Nothing,
}

pub fn offer(checked: &Checked, offered: Option<&Release>) -> Offer {
    match checked {
        Checked::Newer(release) if offered.is_none_or(|held| held.version != release.version) => {
            Offer::Announce(release.clone())
        }
        Checked::Newer(_) | Checked::Current | Checked::Installing | Checked::Failed(_) => {
            Offer::Nothing
        }
    }
}

pub trait ReleaseSource: Send + Sync {
    fn check(&self) -> Pin<Box<dyn Future<Output = Checked> + Send>>;
}

trait CheckOutcome {
    fn offered(&self) -> Option<Release>;

    fn announce(&self, release: &Release);

    fn report_failure(&self, reason: &str);
}

trait Installer {
    fn install(&self) -> impl Future<Output = Result<(), String>> + Send;
}

trait Restarter {
    fn restart(&self);
}

async fn carry_out<I: Installer, R: Restarter, F: FnOnce(&str)>(
    installer: I,
    restarter: &R,
    could_not: F,
) {
    match installer.install().await {
        Ok(()) => restarter.restart(),
        Err(reason) => could_not(&reason),
    }
}

const DOWNLOAD_BUDGET: Duration = Duration::from_secs(30 * 60);
const NOTHING_ARRIVES: Duration = Duration::from_secs(60);
const LOOKS_AT_THE_TIME: Duration = Duration::from_secs(5 * 60);
const AFTER_A_CHECK: Duration = Duration::from_secs(6 * 60 * 60);
const AFTER_FAILURES: [Duration; 4] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(30 * 60),
    Duration::from_secs(2 * 60 * 60),
];

fn next_check(failures_in_a_row: usize) -> Duration {
    match failures_in_a_row {
        0 => AFTER_A_CHECK,
        failures => AFTER_FAILURES[(failures - 1).min(AFTER_FAILURES.len() - 1)],
    }
}

fn gives_up_when_stuck(client: reqwest::ClientBuilder, after: Duration) -> reqwest::ClientBuilder {
    client.connect_timeout(after).read_timeout(after)
}

struct PluginReleases(AppHandle);

impl ReleaseSource for PluginReleases {
    fn check(&self) -> Pin<Box<dyn Future<Output = Checked> + Send>> {
        let app = self.0.clone();
        Box::pin(async move {
            if installing(&app) {
                return Checked::Installing;
            }
            let updater = app
                .updater_builder()
                .configure_client(|client| gives_up_when_stuck(client, NOTHING_ARRIVES))
                .build();
            let found = match updater {
                Ok(updater) => updater.check().await,
                Err(error) => Err(error),
            };

            match found {
                Ok(Some(mut update)) => {
                    let release = Release {
                        from: update.current_version.clone(),
                        version: update.version.clone(),
                        notes: published_notes(update.body.as_deref()),
                    };
                    update.timeout = Some(DOWNLOAD_BUDGET);
                    let held = app
                        .try_state::<UpdateDeps>()
                        .is_some_and(|deps| hold_offer(&deps.state.pending, update));
                    if held {
                        Checked::Newer(release)
                    } else {
                        Checked::Installing
                    }
                }
                Ok(None) => Checked::Current,
                Err(error) => Checked::Failed(error.to_string()),
            }
        })
    }
}

fn published_notes(body: Option<&str>) -> Option<String> {
    body.map(str::trim)
        .filter(|notes| !notes.is_empty())
        .map(str::to_string)
}

const SIMULATED_UPDATE: &str = "NESSA_FAKE_UPDATE";

#[cfg(debug_assertions)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum Simulated {
    Announce(String),
    Ignored(String),
    Off,
}

#[cfg(debug_assertions)]
fn simulated(requested: Option<&str>) -> Simulated {
    let Some(requested) = requested else {
        return Simulated::Off;
    };
    let version = requested.trim();
    if version.is_empty() {
        return Simulated::Off;
    }

    let parts: Vec<&str> = version.split('.').collect();
    let numbered = parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));

    match numbered {
        true => Simulated::Announce(version.to_string()),
        false => Simulated::Ignored(version.to_string()),
    }
}

#[cfg(debug_assertions)]
struct SimulatedReleases {
    app: AppHandle,
    version: String,
}

#[cfg(debug_assertions)]
impl ReleaseSource for SimulatedReleases {
    fn check(&self) -> Pin<Box<dyn Future<Output = Checked> + Send>> {
        let app = self.app.clone();
        let version = self.version.clone();
        Box::pin(async move {
            if let Some(deps) = app.try_state::<UpdateDeps>() {
                if let Ok(mut held) = deps.state.simulated.lock() {
                    *held = Some(version.clone());
                }
            }
            crate::host_log::info(format!(
                "{SIMULATED_UPDATE}={version}: offering a simulated update. \
                 The release endpoint was not asked and nothing was downloaded."
            ));
            Checked::Newer(Release {
                from: app.package_info().version.to_string(),
                version,
                notes: None,
            })
        })
    }
}

struct PanelOutcome(AppHandle);

impl CheckOutcome for PanelOutcome {
    fn offered(&self) -> Option<Release> {
        announced(&self.0)
    }

    fn announce(&self, release: &Release) {
        if let Some(deps) = self.0.try_state::<UpdateDeps>() {
            if let Ok(mut held) = deps.state.announced.lock() {
                *held = Some(release.clone());
            }
        }
        crate::roles::publish_state(&self.0);
    }

    fn report_failure(&self, reason: &str) {
        crate::host_log::warn(format!("could not check for an update: {reason}"));
    }
}

type PendingSlot = Arc<Mutex<Option<Update>>>;

#[derive(Default)]
pub struct UpdateState {
    announced: Mutex<Option<Release>>,
    pending: Mutex<Option<PendingSlot>>,
    #[cfg(debug_assertions)]
    simulated: Mutex<Option<String>>,
}

fn retain(app: &AppHandle, update: Update) {
    let Some(deps) = app.try_state::<UpdateDeps>() else {
        return;
    };
    let Ok(mut slot) = deps.state.pending.lock() else {
        return;
    };
    if let Some(pending) = slot.as_ref() {
        refill(pending, update);
        return;
    }
    *slot = Some(Arc::new(Mutex::new(Some(update))));
}

fn hold_offer<T>(offer: &Mutex<Option<Arc<Mutex<Option<T>>>>>, update: T) -> bool {
    let Ok(mut slot) = offer.lock() else {
        return false;
    };
    match slot.as_ref() {
        Some(pending) => replace_unless_taken(pending, update),
        None => {
            *slot = Some(Arc::new(Mutex::new(Some(update))));
            true
        }
    }
}

fn replace_unless_taken<T>(slot: &Mutex<Option<T>>, value: T) -> bool {
    let Ok(mut held) = slot.lock() else {
        return false;
    };
    let waits = held.is_some();
    if waits {
        *held = Some(value);
    }
    waits
}

fn refill<T>(slot: &Mutex<Option<T>>, value: T) {
    if let Ok(mut held) = slot.lock() {
        *held = Some(value);
    }
}

pub fn release_source(app: &AppHandle) -> Arc<dyn ReleaseSource> {
    #[cfg(debug_assertions)]
    match simulated(env::var(SIMULATED_UPDATE).ok().as_deref()) {
        Simulated::Announce(version) => {
            return Arc::new(SimulatedReleases {
                app: app.clone(),
                version,
            })
        }
        Simulated::Ignored(value) => crate::host_log::warn(format!(
            "ignoring {SIMULATED_UPDATE}={value}: not a version like 9.9.9. \
             Checking the real release endpoint instead."
        )),
        Simulated::Off => {}
    }

    Arc::new(PluginReleases(app.clone()))
}

pub fn check_in_background(app: &AppHandle, source: Arc<dyn ReleaseSource>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        keep_checking(&*source, &PanelOutcome(app)).await;
    });
}

async fn keep_checking(source: &dyn ReleaseSource, outcome: &impl CheckOutcome) {
    let mut failures = 0;
    loop {
        failures = match run_check(source, outcome).await {
            Checked::Failed(_) => failures + 1,
            Checked::Newer(_) | Checked::Current | Checked::Installing => 0,
        };
        rest(next_check(failures)).await;
    }
}

async fn rest(period: Duration) {
    let (awake, real) = (nessa_timer::clock::now(), nessa_timer::clock::wall_now());
    loop {
        let slept_too = nessa_timer::clock::wall_now()
            .duration_since(real)
            .unwrap_or_default();
        let passed = slept_too.max(nessa_timer::clock::now() - awake);
        let left = period.saturating_sub(passed);
        if left.is_zero() {
            return;
        }
        nessa_timer::clock::sleep(left.min(LOOKS_AT_THE_TIME)).await;
    }
}

async fn run_check(source: &dyn ReleaseSource, outcome: &impl CheckOutcome) -> Checked {
    let checked = source.check().await;

    if let Checked::Failed(reason) = &checked {
        outcome.report_failure(reason);
    }

    if let Offer::Announce(release) = offer(&checked, outcome.offered().as_ref()) {
        outcome.announce(&release);
    }
    checked
}

#[derive(Debug, PartialEq, Eq)]
enum Replaceable {
    Bundle,
    Loose,
}

fn under_cargo_target(executable: &Path) -> bool {
    let mut components = executable.components().peekable();
    while let Some(component) = components.next() {
        if component.as_os_str() != "target" {
            continue;
        }
        if components
            .peek()
            .is_some_and(|next| matches!(next.as_os_str().to_str(), Some("debug" | "release")))
        {
            return true;
        }
    }
    false
}

fn admits_install(executable: std::io::Result<PathBuf>) -> Result<(), String> {
    match executable.map(|path| replaceable(&path)) {
        Ok(Replaceable::Bundle) => Ok(()),
        Ok(Replaceable::Loose) => Err(
            "this build is not an installed one. The updater replaces the directory the \
             running executable is in, which here is the build directory — so nothing was \
             downloaded. Install a packaged build, or exercise the download with \
             verification/eval/desktop/native-app/update-harness.ts."
                .to_string(),
        ),
        Err(error) => Err(format!("cannot tell what is running ({error})")),
    }
}

fn replaceable(executable: &Path) -> Replaceable {
    if under_cargo_target(executable) {
        return Replaceable::Loose;
    }
    if cfg!(target_os = "macos") {
        let bundled = executable
            .parent()
            .is_some_and(|parent| parent.ends_with("Contents/MacOS"));
        return match bundled {
            true => Replaceable::Bundle,
            false => Replaceable::Loose,
        };
    }
    Replaceable::Bundle
}

pub fn announced(app: &AppHandle) -> Option<Release> {
    app.try_state::<UpdateDeps>().and_then(|deps| {
        deps.state
            .announced
            .lock()
            .ok()
            .and_then(|held| held.clone())
    })
}

pub fn installing(app: &AppHandle) -> bool {
    app.try_state::<UpdateDeps>().is_some_and(|deps| {
        deps.state.pending.lock().is_ok_and(|slot| {
            slot.as_ref()
                .is_some_and(|pending| pending.lock().is_ok_and(|held| held.is_none()))
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Downloaded {
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Reported {
    percent: Option<u64>,
    bytes: u64,
    said: bool,
}

const UNMEASURED_STEP: u64 = 256 * 1024;

fn worth_reporting(received: u64, total: Option<u64>, reported: Reported) -> Option<Reported> {
    let percent = total
        .filter(|total| *total > 0)
        .map(|total| (received.min(total).saturating_mul(100)) / total);

    let first = !reported.said;
    let moved = match percent {
        Some(percent) => reported.percent != Some(percent),
        None => received.saturating_sub(reported.bytes) >= UNMEASURED_STEP,
    };

    match first || moved {
        true => Some(Reported {
            percent,
            bytes: received,
            said: true,
        }),
        false => None,
    }
}

fn begin_install<T>(
    simulated: Option<String>,
    executable: std::io::Result<PathBuf>,
    slot: Option<&Mutex<Option<T>>>,
    asked: &str,
    version: impl Fn(&T) -> &str,
) -> Result<T, NotInstalling> {
    if let Some(version) = simulated {
        return Err(NotInstalling::Tell(format!(
            "the offer of {version} came from {SIMULATED_UPDATE}: there is no release to \
             install. Nothing was downloaded and the app is not restarting. Use the local \
             endpoint recipe to exercise a real download."
        )));
    }
    admits_install(executable).map_err(NotInstalling::Tell)?;
    let slot =
        slot.ok_or_else(|| NotInstalling::Tell("there is no update to install".to_string()))?;
    claim_offered(slot, asked, version)
}

fn claim_offered<T>(
    slot: &Mutex<Option<T>>,
    asked: &str,
    version: impl Fn(&T) -> &str,
) -> Result<T, NotInstalling> {
    let mut held = slot.lock().map_err(|_| NotInstalling::AlreadyRunning)?;
    match held.as_ref().map(&version) {
        None => Err(NotInstalling::AlreadyRunning),
        Some(offered) if offered != asked => Err(NotInstalling::Tell(format!(
            "{asked} is no longer the release on offer; {offered} is. Nothing was downloaded."
        ))),
        Some(_) => held.take().ok_or(NotInstalling::AlreadyRunning),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum NotInstalling {
    Tell(String),
    AlreadyRunning,
}

#[cfg(test)]
impl NotInstalling {
    fn told(&self) -> &str {
        match self {
            Self::Tell(reason) => reason,
            Self::AlreadyRunning => "",
        }
    }
}

pub fn install(app: &AppHandle, asked: &str) {
    let update_deps = app.try_state::<UpdateDeps>();
    #[cfg(debug_assertions)]
    let simulated = update_deps.as_ref().and_then(|deps| {
        deps.state
            .simulated
            .lock()
            .ok()
            .and_then(|held| held.clone())
    });
    #[cfg(not(debug_assertions))]
    let simulated: Option<String> = None;

    let pending = update_deps
        .as_ref()
        .and_then(|deps| deps.state.pending.lock().ok().and_then(|slot| slot.clone()));
    let update = match begin_install(
        simulated,
        std::env::current_exe(),
        pending.as_deref(),
        asked,
        |update| update.version.as_str(),
    ) {
        Ok(update) => update,
        Err(NotInstalling::Tell(reason)) => {
            refuse(app, &reason);
            return;
        }
        Err(NotInstalling::AlreadyRunning) => {
            tracing::info!(
                target: "nessa.retry",
                command = "updater_install",
                outcome = "already_running",
                "outcome"
            );
            return;
        }
    };

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let restarter = RestartsTheApp(app.clone());
        let retained = app.clone();
        let refused = app.clone();
        let for_retry = update.clone();
        let update = PluginInstall {
            update,
            app: app.clone(),
        };
        carry_out(&update, &restarter, |reason| {
            retain(&retained, for_retry);
            refuse(&refused, reason);
        })
        .await;
    });
}

fn refuse(app: &AppHandle, reason: &str) {
    tracing::warn!(
        target: "nessa.retry",
        command = "updater_install",
        outcome = "failed",
        cause = %reason,
        "outcome"
    );
    crate::roles::to_panel(
        app,
        crate::app_link::ToPanel::UpdateFailed {
            reason: reason.to_owned(),
        },
    );
}

struct PluginInstall {
    update: Update,
    app: AppHandle,
}

impl Installer for &PluginInstall {
    fn install(&self) -> impl Future<Output = Result<(), String>> + Send {
        let update = self.update.clone();
        let reporter = self.app.clone();
        async move {
            let mut received: u64 = 0;
            let mut reported = Reported::default();
            let on_chunk = move |chunk: usize, total: Option<u64>| {
                received = received.saturating_add(chunk as u64);
                let Some(next) = worth_reporting(received, total, reported) else {
                    return;
                };
                reported = next;
                crate::roles::to_panel(
                    &reporter,
                    crate::app_link::ToPanel::UpdateProgress {
                        progress: Downloaded {
                            downloaded: received,
                            total,
                        },
                    },
                );
            };

            update
                .download_and_install(on_chunk, || {})
                .await
                .map_err(|error| error.to_string())
        }
    }
}

struct RestartsTheApp(AppHandle);

impl Restarter for RestartsTheApp {
    fn restart(&self) {
        tracing::info!(target: "nessa.retry", command = "updater_restart", "attempt");
        crate::host_log::flush();
        tracing::info!(
            target: "nessa.retry",
            command = "updater_restart",
            outcome = "restarting",
            "outcome"
        );
        crate::host_log::flush();
        crate::startup::relaunch(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn release(version: &str) -> Release {
        Release {
            from: "0.1.0".to_string(),
            version: version.to_string(),
            notes: None,
        }
    }

    struct FakeReleases(Checked);

    impl ReleaseSource for FakeReleases {
        fn check(&self) -> Pin<Box<dyn Future<Output = Checked> + Send>> {
            let checked = self.0.clone();
            Box::pin(async move { checked })
        }
    }

    #[derive(Default)]
    struct RecordedOutcome {
        announced: Mutex<Vec<Release>>,
        failures: Mutex<Vec<String>>,
    }

    impl RecordedOutcome {
        fn announced(&self) -> Vec<Release> {
            self.announced.lock().expect("announcements").clone()
        }

        fn versions(&self) -> Vec<String> {
            self.announced()
                .into_iter()
                .map(|release| release.version)
                .collect()
        }

        fn failures(&self) -> Vec<String> {
            self.failures.lock().expect("failures").clone()
        }
    }

    impl CheckOutcome for RecordedOutcome {
        fn offered(&self) -> Option<Release> {
            self.announced().pop()
        }

        fn announce(&self, release: &Release) {
            self.announced
                .lock()
                .expect("announcements")
                .push(release.clone());
        }

        fn report_failure(&self, reason: &str) {
            self.failures
                .lock()
                .expect("failures")
                .push(reason.to_string());
        }
    }

    struct FakeInstall {
        outcome: Result<(), String>,
        attempts: Cell<usize>,
    }

    impl FakeInstall {
        fn that(outcome: Result<(), String>) -> Self {
            Self {
                outcome,
                attempts: Cell::new(0),
            }
        }
    }

    impl Installer for &FakeInstall {
        fn install(&self) -> impl Future<Output = Result<(), String>> + Send {
            self.attempts.set(self.attempts.get() + 1);
            let outcome = self.outcome.clone();
            async move { outcome }
        }
    }

    #[derive(Default)]
    struct CountedRestarts(Cell<usize>);

    impl Restarter for CountedRestarts {
        fn restart(&self) {
            self.0.set(self.0.get() + 1);
        }
    }

    fn install(outcome: Result<(), String>) -> (usize, usize, Option<String>) {
        let installer = FakeInstall::that(outcome);
        let restarter = CountedRestarts::default();
        let refused = RefCell::new(None);
        tauri::async_runtime::block_on(carry_out(&installer, &restarter, |reason| {
            *refused.borrow_mut() = Some(reason.to_string())
        }));
        (
            installer.attempts.get(),
            restarter.0.get(),
            refused.into_inner(),
        )
    }

    #[test]
    fn a_finished_install_comes_back_up_once_and_says_nothing_went_wrong() {
        let (attempts, restarts, refused) = install(Ok(()));

        assert_eq!(attempts, 1);
        assert_eq!(restarts, 1, "the new version is what runs after this");
        assert_eq!(
            refused, None,
            "there is nothing to retry and nothing to say"
        );
    }

    #[test]
    fn a_failed_install_does_not_restart_and_leaves_the_update_to_retry() {
        let (attempts, restarts, refused) = install(Err("signature did not verify".to_string()));

        assert_eq!(attempts, 1);
        assert_eq!(restarts, 0);
        assert_eq!(refused.as_deref(), Some("signature did not verify"));
    }

    #[test]
    fn a_second_request_while_installing_claims_nothing() {
        let pending = Mutex::new(Some(RELEASE));

        assert_eq!(claim_offered(&pending, RELEASE, offered), Ok(RELEASE));
        assert_eq!(
            claim_offered(&pending, RELEASE, offered),
            Err(NotInstalling::AlreadyRunning),
            "the download is not started twice"
        );
    }

    #[test]
    fn a_retry_after_a_failure_finds_the_same_release() {
        let pending = Mutex::new(Some(RELEASE));

        let taken = claim_offered(&pending, RELEASE, offered).expect("the first request takes it");
        refill(&pending, taken);

        assert_eq!(claim_offered(&pending, RELEASE, offered), Ok(RELEASE));
    }

    #[test]
    fn refilling_an_occupied_slot_replaces_what_is_in_it() {
        let pending = Mutex::new(Some("the old release"));

        refill(&pending, "the new release");

        assert_eq!(claim(&pending), Some("the new release"));
    }

    fn check(found: Checked) -> RecordedOutcome {
        let outcome = RecordedOutcome::default();
        tauri::async_runtime::block_on(run_check(&FakeReleases(found), &outcome));
        outcome
    }

    #[test]
    fn a_newer_release_is_announced_whole() {
        let found = Release {
            from: "0.1.0".to_string(),
            version: "0.2.0".to_string(),
            notes: Some("Setup stops running every launch".to_string()),
        };

        assert_eq!(
            offer(&Checked::Newer(found.clone()), None),
            Offer::Announce(found)
        );
    }

    #[test]
    fn the_latest_build_says_nothing() {
        assert_eq!(offer(&Checked::Current, None), Offer::Nothing);
    }

    #[test]
    fn a_check_that_did_not_complete_says_nothing() {
        assert_eq!(
            offer(
                &Checked::Failed(
                    "error sending request for url (https://github.com/...)".to_string()
                ),
                None
            ),
            Offer::Nothing
        );
        assert_eq!(
            offer(
                &Checked::Failed("Updater does not have any endpoints set.".to_string()),
                None
            ),
            Offer::Nothing
        );
    }

    #[test]
    fn a_build_directory_is_never_something_to_install_over() {
        for loose in [
            ["/Users/dev/nessa-agent", "target", "debug", "nessa-app"],
            ["/Users/dev/nessa-agent", "target", "release", "nessa-app"],
        ] {
            let path: PathBuf = loose.iter().collect();
            assert_eq!(
                replaceable(&path),
                Replaceable::Loose,
                "{} would have been installed over",
                path.display(),
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_build_directory_is_never_something_to_install_over() {
        let path = Path::new(r"C:\dev\nessa-agent\target\debug\nessa-app.exe");

        assert_eq!(replaceable(path), Replaceable::Loose);
    }

    fn claim<T>(slot: &Mutex<Option<T>>) -> Option<T> {
        slot.lock().ok().and_then(|mut held| held.take())
    }

    fn holding(release: &'static str) -> Mutex<Option<&'static str>> {
        Mutex::new(Some(release))
    }

    const RELEASE: &str = "the release";

    fn offered<'a>(release: &'a &str) -> &'a str {
        release
    }

    #[test]
    fn an_install_asked_for_another_release_is_refused_and_keeps_the_offer() {
        let slot = holding("1.3.0");

        let refused = begin_install(None, installed(), Some(&slot), "1.2.0", offered)
            .expect_err("an older offer is not installed in place of the current one");

        assert!(refused.told().contains("1.3.0"));
        assert_eq!(claim(&slot), Some("1.3.0"));
    }

    fn installed() -> std::io::Result<PathBuf> {
        Ok(PathBuf::from(
            "/Applications/Nessa.app/Contents/MacOS/nessa-app",
        ))
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_install_from_an_installed_app_takes_the_release_once() {
        let slot = holding(RELEASE);

        assert_eq!(
            begin_install(None, installed(), Some(&slot), RELEASE, offered),
            Ok("the release")
        );
        assert!(begin_install(None, installed(), Some(&slot), RELEASE, offered).is_err());
    }

    #[test]
    fn a_refused_install_leaves_the_release_where_it_was() {
        let build_tree: PathBuf = ["/Users/dev/nessa-agent", "target", "debug", "nessa-app"]
            .iter()
            .collect();

        for (simulated, executable) in [
            (Some("9.9.9".to_string()), installed()),
            (None, Ok(build_tree)),
            (
                None,
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
            ),
        ] {
            let slot = holding(RELEASE);

            assert!(begin_install(simulated, executable, Some(&slot), RELEASE, offered).is_err());
            assert_eq!(
                claim(&slot),
                Some("the release"),
                "a refusal took the release out of the slot and dropped it",
            );
        }
    }

    #[test]
    fn a_second_request_is_silent_rather_than_a_failure_on_screen() {
        let slot = holding(RELEASE);
        begin_install(None, installed(), Some(&slot), RELEASE, offered)
            .expect("the first request takes it");

        let refused = begin_install(None, installed(), Some(&slot), RELEASE, offered)
            .expect_err("the second finds nothing");

        assert_eq!(refused, NotInstalling::AlreadyRunning);
    }

    #[test]
    fn a_simulated_offer_is_refused_and_says_where_it_came_from() {
        let slot = holding(RELEASE);

        let refused = begin_install(
            Some("9.9.9".to_string()),
            installed(),
            Some(&slot),
            RELEASE,
            offered,
        )
        .expect_err("a simulated offer has nothing to install");

        assert!(refused.told().contains(SIMULATED_UPDATE), "{refused:?}");
        assert!(refused.told().contains("9.9.9"), "{refused:?}");
    }

    #[test]
    fn an_install_with_nothing_found_says_so() {
        let refused = begin_install(
            None,
            installed(),
            None::<&Mutex<Option<&str>>>,
            RELEASE,
            offered,
        )
        .expect_err("there is nothing to install");

        assert!(
            refused.told().contains("no update to install"),
            "{refused:?}"
        );
    }

    #[test]
    fn an_install_is_admitted_only_from_somewhere_it_may_replace() {
        let installed = PathBuf::from("/Applications/Nessa.app/Contents/MacOS/nessa-app");
        let build_tree: PathBuf = ["/Users/dev/nessa-agent", "target", "debug", "nessa-app"]
            .iter()
            .collect();

        if cfg!(target_os = "macos") {
            assert_eq!(admits_install(Ok(installed)), Ok(()));
        }

        let refused = admits_install(Ok(build_tree)).expect_err("a build tree is refused");
        assert!(refused.contains("not an installed one"), "{refused}");
        assert!(refused.contains("nothing was downloaded"), "{refused}");

        let unknown = admits_install(Err(std::io::Error::from(
            std::io::ErrorKind::PermissionDenied,
        )))
        .expect_err("an unanswerable question is refused");
        assert!(unknown.contains("cannot tell what is running"), "{unknown}");
        assert!(!unknown.contains("not an installed one"), "{unknown}");
    }

    #[test]
    fn an_installed_application_is_still_installable() {
        let installed = Path::new("/Applications/Nessa.app/Contents/MacOS/nessa-app");

        assert_eq!(replaceable(installed), Replaceable::Bundle);
    }

    #[test]
    fn a_directory_merely_called_target_is_not_a_build_tree() {
        assert!(!under_cargo_target(Path::new("/Applications/target/Nessa")));
        assert!(!under_cargo_target(Path::new("/Users/dev/target")));
        assert!(under_cargo_target(Path::new("/Users/dev/target/debug/app")));
    }

    #[test]
    fn a_found_release_reaches_the_panel_once() {
        let outcome = check(Checked::Newer(release("0.3.1")));

        assert_eq!(outcome.versions(), vec!["0.3.1".to_string()]);
        assert!(outcome.failures().is_empty());
    }

    #[test]
    fn a_current_build_leaves_the_panel_alone() {
        let outcome = check(Checked::Current);

        assert!(outcome.announced().is_empty());
        assert!(outcome.failures().is_empty());
    }

    #[test]
    fn a_refused_check_announces_nothing_and_is_still_reported() {
        let outcome = check(Checked::Failed("connection refused".to_string()));

        assert!(outcome.announced().is_empty());
        assert_eq!(outcome.failures(), vec!["connection refused".to_string()]);
    }

    struct Answers {
        answers: Mutex<Vec<Checked>>,
        asked: Mutex<Vec<nessa_timer::clock::Instant>>,
    }

    impl ReleaseSource for Answers {
        fn check(&self) -> Pin<Box<dyn Future<Output = Checked> + Send>> {
            self.asked.lock().unwrap().push(nessa_timer::clock::now());
            let mut answers = self.answers.lock().unwrap();
            let answer = match answers.len() {
                0 => Checked::Current,
                _ => answers.remove(0),
            };
            Box::pin(async move { answer })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn spec_updates_001_a_failed_check_is_tried_again_and_a_newer_release_follows() {
        let failed = || Checked::Failed("offline".to_string());
        let source = Answers {
            answers: Mutex::new(vec![
                failed(),
                failed(),
                Checked::Newer(release("0.3.1")),
                Checked::Newer(release("0.3.1")),
                Checked::Newer(release("0.3.2")),
            ]),
            asked: Mutex::default(),
        };
        let outcome = RecordedOutcome::default();
        let whole = AFTER_FAILURES[0] + AFTER_FAILURES[1] + AFTER_A_CHECK * 2;

        let stopped = nessa_timer::clock::timeout(
            whole + Duration::from_secs(1),
            keep_checking(&source, &outcome),
        )
        .await;

        assert!(stopped.is_err(), "it goes on checking");
        assert_eq!(source.asked.lock().unwrap().len(), 5);
        assert_eq!(outcome.versions(), ["0.3.1", "0.3.2"]);
        assert_eq!(outcome.failures().len(), 2);
    }

    #[test]
    fn spec_updates_001_checks_wait_longer_after_each_failure() {
        let waits: Vec<_> = (1..7).map(next_check).collect();
        assert!(waits.is_sorted());
        assert_eq!(waits[5], AFTER_FAILURES[3]);
        assert_eq!(next_check(0), AFTER_A_CHECK);
    }

    #[test]
    fn spec_updates_002_a_check_leaves_an_install_that_runs_alone() {
        let offer = Mutex::new(None);
        assert!(hold_offer(&offer, "1.3.0"));
        assert!(hold_offer(&offer, "1.4.0"));
        let slot = offer.lock().unwrap().clone().expect("an offer");
        assert_eq!(claim(&slot), Some("1.4.0"));
        assert!(!hold_offer(&offer, "1.5.0"));
        assert_eq!(claim(&slot), None);
    }

    #[tokio::test]
    async fn spec_updates_003_a_download_that_gets_no_more_data_is_given_up() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let _ = rustls::crypto::ring::default_provider().install_default();
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = server.local_addr().unwrap();
        let serving = tokio::spawn(async move {
            let (mut stream, _) = server.accept().await.unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request).await;
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nhalf")
                .await
                .unwrap();
            std::future::pending::<()>().await;
        });

        let client = reqwest::Client::builder().no_proxy();
        let response = gives_up_when_stuck(client, Duration::from_millis(200))
            .build()
            .unwrap()
            .get(format!("http://{address}/"))
            .send()
            .await
            .unwrap();
        let body = nessa_timer::clock::timeout(Duration::from_secs(10), response.bytes()).await;

        serving.abort();
        assert!(body.expect("it ends by itself").unwrap_err().is_timeout());
    }

    #[test]
    fn a_manifest_with_no_usable_notes_announces_none() {
        assert_eq!(published_notes(None), None);
        assert_eq!(published_notes(Some("")), None);
        assert_eq!(published_notes(Some("  \n\t ")), None);
    }

    #[test]
    fn published_notes_are_carried_without_their_surrounding_blank_lines() {
        assert_eq!(
            published_notes(Some("\nSetup stops running every launch\n\n")),
            Some("Setup stops running every launch".to_string())
        );
    }

    #[cfg(debug_assertions)]
    mod simulation {
        use super::*;

        #[test]
        fn a_version_is_announced_without_asking_the_endpoint() {
            assert_eq!(
                simulated(Some("9.9.9")),
                Simulated::Announce("9.9.9".to_string())
            );
            assert_eq!(
                simulated(Some("  0.2.0  ")),
                Simulated::Announce("0.2.0".to_string())
            );
        }

        #[test]
        fn an_unset_or_empty_variable_is_an_ordinary_run() {
            assert_eq!(simulated(None), Simulated::Off);
            assert_eq!(simulated(Some("")), Simulated::Off);
            assert_eq!(simulated(Some("   ")), Simulated::Off);
        }

        #[test]
        fn a_value_that_is_not_a_version_falls_through_to_the_real_source() {
            for garbage in ["banana", "9.9", "9.9.9.9", "v9.9.9", "9.9.x", "9..9"] {
                assert_eq!(
                    simulated(Some(garbage)),
                    Simulated::Ignored(garbage.to_string()),
                    "{garbage} should not be announced as a version"
                );
            }
        }

        #[test]
        fn an_announced_version_drives_the_same_offer_the_real_source_would() {
            let Simulated::Announce(version) = simulated(Some("9.9.9")) else {
                panic!("9.9.9 is a version");
            };
            let outcome = check(Checked::Newer(release(&version)));

            assert_eq!(outcome.versions(), vec![version]);
            assert!(outcome.failures().is_empty());
        }
    }

    #[test]
    fn a_second_check_does_not_announce_the_same_release_again() {
        let outcome = RecordedOutcome::default();
        let found = FakeReleases(Checked::Newer(release("0.3.1")));

        tauri::async_runtime::block_on(async {
            run_check(&found, &outcome).await;
            run_check(&found, &outcome).await;
        });

        assert_eq!(outcome.versions(), vec!["0.3.1".to_string()]);
    }

    #[test]
    fn the_first_chunk_is_always_worth_drawing() {
        assert_eq!(
            worth_reporting(1, Some(10_000_000), Reported::default()),
            Some(Reported {
                percent: Some(0),
                bytes: 1,
                said: true
            })
        );
        assert_eq!(
            worth_reporting(1, None, Reported::default()),
            Some(Reported {
                percent: None,
                bytes: 1,
                said: true
            })
        );
    }

    #[test]
    fn a_report_that_carried_no_bytes_still_counts_as_having_been_made() {
        let said_nothing_yet = Reported::default();

        let after_empty_chunk =
            worth_reporting(0, Some(1_000), said_nothing_yet).expect("the first chunk reports");
        assert_eq!(after_empty_chunk.bytes, 0);
        assert!(after_empty_chunk.said);

        assert_eq!(worth_reporting(1, Some(1_000), after_empty_chunk), None);
        assert_eq!(worth_reporting(2, Some(1_000), after_empty_chunk), None);
    }

    #[test]
    fn a_measured_download_reports_each_whole_percent_and_no_more() {
        let at_one_percent = Reported {
            percent: Some(1),
            bytes: 100_000,
            said: true,
        };

        assert_eq!(
            worth_reporting(100_001, Some(10_000_000), at_one_percent),
            None
        );
        assert_eq!(
            worth_reporting(199_999, Some(10_000_000), at_one_percent),
            None
        );
        assert_eq!(
            worth_reporting(200_000, Some(10_000_000), at_one_percent),
            Some(Reported {
                percent: Some(2),
                bytes: 200_000,
                said: true
            })
        );
    }

    #[test]
    fn a_download_that_overruns_its_declared_length_stays_at_a_hundred() {
        assert_eq!(
            worth_reporting(
                1_100,
                Some(1_000),
                Reported {
                    percent: Some(99),
                    bytes: 990,
                    said: true
                }
            ),
            Some(Reported {
                percent: Some(100),
                bytes: 1_100,
                said: true
            })
        );
    }

    #[test]
    fn an_unmeasured_download_reports_by_the_byte_step() {
        let started = Reported {
            percent: None,
            bytes: UNMEASURED_STEP,
            said: true,
        };

        assert_eq!(worth_reporting(UNMEASURED_STEP + 1, None, started), None);
        assert_eq!(
            worth_reporting(UNMEASURED_STEP * 2, None, started),
            Some(Reported {
                percent: None,
                bytes: UNMEASURED_STEP * 2,
                said: true
            })
        );
    }

    #[test]
    fn a_declared_length_of_nothing_is_treated_as_no_length_at_all() {
        assert_eq!(
            worth_reporting(
                UNMEASURED_STEP + 1,
                Some(0),
                Reported {
                    percent: None,
                    bytes: 1,
                    said: true
                }
            ),
            Some(Reported {
                percent: None,
                bytes: UNMEASURED_STEP + 1,
                said: true
            })
        );
    }
}
