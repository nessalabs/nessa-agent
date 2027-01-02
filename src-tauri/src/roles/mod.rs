mod nessa_side;
mod panel_side;

#[cfg(test)]
mod link_tests;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub use nessa_side::{NessaHost, NessaLink};
pub use panel_side::{PanelHost, PanelLink};

use crate::app_link::{
    Applied, Launch, LinkPorts, NessaState, PanelAnswer, PanelAsk, Peer, Role, StartedBy, ToNessa,
    ToPanel, TrayRect,
};
use crate::composition::{GatewayDeps, HostComposition, ShellDeps};
use crate::host::GatewayStartup;
use crate::settings::Settings;
use crate::updater::{Downloaded, Release};
use crate::{desktop_window, host, host_log, panel, platform, shortcut, shortcuts, startup, tray};
pub use nessa_side::Reach;

#[derive(Default)]
pub struct SetupOnScreen(AtomicBool);

#[derive(Default)]
pub struct SetupsRecorded(AtomicU64);

pub struct Links {
    pub ports: LinkPorts,
    pub own_executable: Option<std::path::PathBuf>,
}

struct TauriNessa(AppHandle);

impl NessaHost for TauriNessa {
    fn state(&self) -> NessaState {
        nessa_state(&self.0)
    }

    fn received(&self, message: ToNessa) {
        handle_to_nessa(&self.0, message);
    }
}

struct TauriPanel(AppHandle);

impl PanelHost for TauriPanel {
    fn applied(&self, applied: Applied) {
        crate::ask::infrastructure::settings_may_have_changed(&self.0);
        apply(&self.0, applied);
    }

    fn asked(&self, generation: u64, id: u64, ask: PanelAsk) {
        let handle = self.0.clone();
        let _ = self.0.run_on_main_thread(move || {
            let answer = match ask {
                PanelAsk::Show => PanelAnswer::Shown {
                    error: show_panel(&handle).err(),
                },
                PanelAsk::TrayRect => PanelAnswer::TrayRect {
                    rect: tray::tray_rect(&handle),
                },
            };
            if let Some(link) = handle.try_state::<PanelLink>() {
                link.tell_on(generation, ToNessa::Answer { id, answer });
            }
        });
    }

    fn progress(&self, progress: Downloaded) {
        let _ = self
            .0
            .emit_to(panel::MAIN_WINDOW, host::UPDATE_PROGRESS, progress);
    }

    fn update_failed(&self, reason: &str) {
        update_failed(&self.0, reason);
    }

    fn leave(&self) {
        self.0.exit(0);
    }

    fn start_itself_again(&self) {
        crate::startup::relaunch(&self.0);
    }

    fn is_showing(&self) -> bool {
        crate::panel_watch::will_show(&self.0).unwrap_or_else(|| {
            self.0
                .get_webview_window(panel::MAIN_WINDOW)
                .is_some_and(|window| window.is_visible().unwrap_or(false))
        })
    }

    fn is_asking(&self) -> bool {
        self.0
            .try_state::<crate::ask::infrastructure::AskDeps>()
            .is_some_and(|ask| ask.asks.is_busy())
    }

    fn started_by(&self) -> StartedBy {
        started_by()
    }
}

#[cfg(target_os = "macos")]
fn started_by() -> StartedBy {
    StartedBy::Process(std::os::unix::process::parent_id())
}

#[cfg(not(target_os = "macos"))]
fn started_by() -> StartedBy {
    StartedBy::Anyone
}

pub fn nessa_ready(app: &AppHandle, deps: &HostComposition, settings: &Settings, links: Links) {
    if let Some(gateway) = deps.gateway.gateway.clone() {
        tracing::info!(target: "nessa.launch", "gateway startup began");
        tauri::async_runtime::spawn(async move {
            if let Err(error) = gateway.start().await {
                tracing::error!(target: "nessa.launch", cause = %error, "gateway startup failed");
            }
        });
    } else {
        tracing::info!(target: "nessa.launch", "gateway startup skipped");
    }
    platform::current().configure_app(app, true);
    app.manage(SetupOnScreen::default());
    app.manage(SetupsRecorded::default());
    let session = crate::app_link::infrastructure::socket::new_session().unwrap_or_else(|error| {
        host_log::warn(format!(
            "Nessa has no random session for its panel link: {error}"
        ));
        0
    });
    let peer = Peer {
        version: app.package_info().version.to_string(),
        gateway_home: deps.gateway.gateway_home.as_deref().map(str::to_owned),
        session,
        process: std::process::id(),
    };
    app.manage(NessaLink::new(
        links.ports,
        Arc::new(TauriNessa(app.clone())),
        peer,
    ));
    if settings.onboarding.completed {
        desktop_window::open(app);
        ensure_panel(app);
    } else {
        panel::open_setup_window(app);
    }
    if let Some(link) = app.try_state::<NessaLink>() {
        link.watch();
    }
    #[cfg(desktop)]
    crate::updater::check_in_background(app, deps.update.releases.clone());
}

pub fn panel_ready(
    app: &AppHandle,
    deps: &HostComposition,
    settings: &Settings,
    links: Links,
    launch: Launch,
) {
    let link = PanelLink::new(links.ports, Arc::new(TauriPanel(app.clone())));
    if launch == Launch::Plain && !settings.onboarding.completed {
        link.launch_nessa();
        app.exit(0);
        return;
    }
    platform::current().configure_app(app, false);
    let own = link.own_build(links.own_executable.as_deref());
    app.manage(link);
    let tray_present = match tray::create(app, &deps.shell) {
        Ok(()) => true,
        Err(error) => {
            host_log::warn(format!("could not create the tray: {error}"));
            false
        }
    };
    app.manage(tray::Present(tray_present));
    if let Some(accelerator) = shortcuts::summon_accelerator(&deps.shell.shortcuts.load()) {
        shortcut::register(app, accelerator);
    }
    if let Some(window) = app.get_webview_window(panel::MAIN_WINDOW) {
        bind_panel(app, &window);
        if platform::current().opens_on_launch() {
            if let Err(error) = panel::show(&window, settings) {
                host_log::warn(format!("could not open the panel on launch: {error}"));
            }
        }
    }
    crate::panel_watch::start(app);
    if let Some(link) = app.try_state::<PanelLink>() {
        link.listen(own, deps.gateway.gateway_home.clone());
    }
    if let Some(ask) = &deps.ask {
        crate::ask::infrastructure::watch(app, ask.clone());
    }
}

pub fn bind_panel(app: &AppHandle, window: &WebviewWindow) {
    let settings = app
        .try_state::<ShellDeps>()
        .map(|shell| shell.settings.load())
        .unwrap_or_default();
    if app.try_state::<tray::Present>().is_none_or(|tray| !tray.0) {
        let _ = window.set_skip_taskbar(false);
    }
    if let Err(error) = panel::apply_configured_size(window, &settings) {
        host_log::warn(format!("could not size the panel: {error}"));
    }
    platform::bind_window(window, &settings);
}

pub fn ensure_panel(app: &AppHandle) {
    if let Some(link) = app.try_state::<NessaLink>() {
        link.ensure();
    }
}

pub fn received(app: &AppHandle, role: Role, arguments: Vec<String>) {
    match crate::app_link::read_arguments(role, &arguments) {
        Ok(Launch::ByNessa) => {}
        Ok(Launch::Plain) => reopened(app, role),
        Err(error) => host_log::warn(format!("ignored a second launch: {error}")),
    }
}

pub fn reopened(app: &AppHandle, role: Role) {
    match role {
        Role::Nessa => {
            let started = app.try_state::<startup::HostStartup>();
            startup::present_on_open(
                started.as_deref(),
                || startup::show_refusal(app),
                || {
                    desktop_window::open(app);
                    ensure_panel(app);
                },
            );
        }
        Role::Panel => {
            panel::toggle(app);
        }
    }
}

pub fn nessa_state(app: &AppHandle) -> NessaState {
    let gateway = app
        .try_state::<GatewayDeps>()
        .map(|deps| crate::gateway::infrastructure::current_startup(deps.gateway.as_deref()))
        .unwrap_or(GatewayStartup::Unmanaged { revision: 0 });
    NessaState {
        above_setup: app
            .try_state::<SetupOnScreen>()
            .is_some_and(|setup| setup.0.load(Ordering::SeqCst)),
        update: crate::updater::announced(app),
        gateway,
        setups_recorded: app
            .try_state::<SetupsRecorded>()
            .map_or(0, |recorded| recorded.0.load(Ordering::SeqCst)),
        installing: crate::updater::installing(app),
    }
}

pub fn publish_state(app: &AppHandle) {
    if let Some(link) = app.try_state::<NessaLink>() {
        link.publish();
    }
}

pub fn setup_on_screen(app: &AppHandle, on_screen: bool) {
    if let Some(setup) = app.try_state::<SetupOnScreen>() {
        setup.0.store(on_screen, Ordering::SeqCst);
    }
    publish_state(app);
}

pub fn setup_recorded(app: &AppHandle) {
    if let Some(recorded) = app.try_state::<SetupsRecorded>() {
        recorded.0.fetch_add(1, Ordering::SeqCst);
    }
    publish_state(app);
}

pub fn to_panel(app: &AppHandle, message: ToPanel) {
    if let Some(link) = app.try_state::<NessaLink>() {
        link.tell(message);
    }
}

const SHOW_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const TRAY_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

pub async fn show_panel_for_setup(app: &AppHandle) -> Result<(), String> {
    let link = app
        .try_state::<NessaLink>()
        .ok_or("Nessa has no link to Nessa Panel")?;
    match link.ask(Reach::Start, PanelAsk::Show, SHOW_WAIT).await? {
        PanelAnswer::Shown { error: None } => Ok(()),
        PanelAnswer::Shown { error: Some(error) } => {
            Err(format!("Nessa Panel could not show: {error}"))
        }
        other => Err(format!("Nessa Panel answered {other:?} to a show")),
    }
}

pub async fn panel_tray_rect(app: &AppHandle) -> Option<TrayRect> {
    let link = app.try_state::<NessaLink>()?;
    match link
        .ask(Reach::IfRunning, PanelAsk::TrayRect, TRAY_WAIT)
        .await
    {
        Ok(PanelAnswer::TrayRect { rect }) => rect,
        Ok(other) => {
            host_log::warn(format!("Nessa Panel answered {other:?} to a tray question"));
            None
        }
        Err(error) => {
            tracing::info!(target: "nessa.setup", %error, "no tray position from Nessa Panel");
            None
        }
    }
}

pub fn handle_to_nessa(app: &AppHandle, message: ToNessa) {
    match message {
        ToNessa::OpenWindow => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || reopened(&handle, Role::Nessa));
        }
        #[cfg(debug_assertions)]
        ToNessa::RestartSetup => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(shell) = handle.try_state::<ShellDeps>() {
                    panel::restart_onboarding(&handle, &*shell.settings);
                }
            });
        }
        #[cfg(not(debug_assertions))]
        ToNessa::RestartSetup => {}
        ToNessa::Summoned { showing } => {
            let _ = app.emit(host::SUMMONED, showing);
            if !showing {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || panel::refocus_setup(&handle));
            }
        }
        ToNessa::InstallUpdate { version } => crate::updater::install(app, &version),
        ToNessa::RetryGateway => {
            let gateway = app
                .try_state::<GatewayDeps>()
                .and_then(|deps| deps.gateway.clone());
            tauri::async_runtime::spawn(crate::gateway::infrastructure::retry_for_panel(gateway));
        }
        ToNessa::Relaunch { .. } | ToNessa::Stays | ToNessa::Answer { .. } => {}
    }
}

fn apply(app: &AppHandle, applied: Applied) {
    if applied.above_setup.is_some() {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let above = handle
                .try_state::<PanelLink>()
                .is_some_and(|link| link.above_setup());
            if let Some(window) = handle.get_webview_window(panel::MAIN_WINDOW) {
                platform::current().set_above_overlay(&window, above);
            }
        });
    }
    if applied.withdrawn {
        let _ = app.emit_to(panel::MAIN_WINDOW, host::UPDATE_WITHDRAWN, ());
    }
    if let Some(release) = applied.offered {
        let _ = app.emit_to(panel::MAIN_WINDOW, host::UPDATE_AVAILABLE, release);
    }
    if let Some(startup) = applied.gateway {
        let _ = app.emit_to(panel::MAIN_WINDOW, host::GATEWAY_STARTUP, startup);
    }
    if applied.recorded {
        let _ = app.emit(host::SETUP_RECORDED, ());
    }
}

fn update_failed(app: &AppHandle, reason: &str) {
    let _ = app.emit_to(panel::MAIN_WINDOW, host::UPDATE_FAILED, reason);
}

pub fn panel_above_setup(app: &AppHandle) -> bool {
    app.try_state::<PanelLink>()
        .is_some_and(|link| link.above_setup())
}

pub fn show_panel(app: &AppHandle) -> Result<(), String> {
    if crate::panel_watch::summoned(app) {
        return Ok(());
    }
    let window = app
        .get_webview_window(panel::MAIN_WINDOW)
        .ok_or("Nessa Panel has no window")?;
    let settings = app
        .try_state::<ShellDeps>()
        .map(|shell| shell.settings.load())
        .unwrap_or_default();
    panel::show(&window, &settings).map_err(|error| {
        host_log::warn(format!("could not show the panel: {error}"));
        error.to_string()
    })
}

pub fn summoned(app: &AppHandle, showing: bool) {
    let _ = app.emit(host::SUMMONED, showing);
    if let Some(link) = app.try_state::<PanelLink>() {
        link.tell(ToNessa::Summoned { showing });
    }
}

pub fn open_nessa(app: &AppHandle) {
    if let Some(link) = app.try_state::<PanelLink>() {
        link.open_nessa();
    }
}

pub fn tell_nessa(app: &AppHandle, message: ToNessa) {
    if let Some(link) = app.try_state::<PanelLink>() {
        link.tell(message);
    }
}

pub fn relaunched_by_nessa(app: &AppHandle) -> bool {
    cfg!(target_os = "macos")
        && app
            .try_state::<PanelLink>()
            .is_some_and(|link| link.relaunch())
}

pub fn ask_ended(app: &AppHandle) {
    if let Some(link) = app.try_state::<PanelLink>() {
        link.start_again_when_free();
    }
}

#[tauri::command]
pub fn panel_use_changed(link: tauri::State<'_, PanelLink>, in_use: bool) {
    link.use_changed(in_use);
}

#[tauri::command]
pub fn available_update(
    window: tauri::WebviewWindow,
    link: tauri::State<'_, PanelLink>,
) -> Result<Option<Release>, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    Ok(link.update())
}

#[tauri::command]
pub fn install_update(
    window: tauri::WebviewWindow,
    app: AppHandle,
    link: tauri::State<'_, PanelLink>,
    version: String,
) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    if !link.install(version) {
        update_failed(
            &app,
            "Nessa is not running, so it cannot install the update.",
        );
    }
    Ok(())
}

pub fn mirrored_gateway(app: &AppHandle) -> Option<GatewayStartup> {
    app.try_state::<PanelLink>().map(|link| link.gateway())
}

pub fn retry_through_nessa(app: &AppHandle) -> Option<Result<(), String>> {
    let link = app.try_state::<PanelLink>()?;
    Some(if link.tell(ToNessa::RetryGateway) {
        Ok(())
    } else {
        Err("Nessa Panel is not connected to Nessa. Open Nessa and try again.".to_owned())
    })
}
