// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// The release build is a menu bar app with no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_credentials;
mod app_grant_audit;
mod app_launchers;
#[cfg(any(target_os = "macos", test))]
mod app_menu;
mod app_sandbox;
mod attachments;
mod call_pill;
mod channel_paths;
mod composition;
mod desktop_window;
mod diagnostics;
mod gateway;
mod gateway_config;
mod gateway_endpoint;
mod host;
mod host_log;
mod host_refusal;
mod hosted_sign_in;
mod installed_apps;
mod launch;
#[path = "launch/location.rs"]
mod launch_location;
mod linger;
mod links;
mod local_data;
mod page_load;
mod panel;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod permission_grant;
mod platform;
mod preview_forward;
mod preview_pane;
mod provider_authentication;
mod review_notices;
mod saving;
mod settings;
mod shortcut;
mod shortcuts;
mod ssh_hosts;
mod vault;
// Read by the launchd registration alone, which is the macOS gateway adapter:
// the table it consults says which loopback port a stage's background service
// gets, and no other platform registers one yet. Gated to match that adapter
// rather than carried everywhere and unused, which `-D warnings` calls dead on
// the platforms that never reach it.
mod stage_port;
mod startup;
mod surface_credential;
#[cfg(all(test, unix))]
mod test_executable;
mod tray;
mod updater;

use composition::HostDependencies;
use gateway::application::Gateway;
use settings::SettingsStore;
use std::{sync::Mutex, time::Duration};

use tauri::{Manager, WindowEvent};

fn main() {
    host_log::install(startup_log_directory().as_deref());
    log_process_started();

    if let Err(error) = launch::accept(std::env::args_os().skip(1)) {
        tracing::error!(target: "nessa.launch", cause = %error, "launch refused");
        host_log::flush();
        std::process::exit(2);
    }

    let stage = match local_data::process_stage() {
        Ok(stage) => stage,
        Err(error) => {
            tracing::error!(target: "nessa.launch", cause = %error, "stage refused");
            host_log::flush();
            std::process::exit(1);
        }
    };

    // Before Tauri (and GTK) start. Linux uses this to disable WebKit's
    // DMA-BUF renderer when there is no DRM device.
    platform::current().prepare();

    let (browser_commands, mut browser_loop) = preview_pane::compose(platform::current());
    let bridge_commands = browser_commands.clone();
    let loads = page_load::Loads::new();
    let observed = loads.clone();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(diagnostics::init());
    #[cfg(target_os = "macos")]
    let builder = builder.menu(app_menu::build);
    builder
        .on_menu_event(|app, event| {
            let browser_menu = preview_pane::take_browser_menu(app, event.id().as_ref());
            #[cfg(target_os = "macos")]
            if !browser_menu {
                app_menu::handle(app, event);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = browser_menu;
        })
        // Before any window exists, so it covers the panel `tauri.conf.json`
        // declares as well as the setup window built later: a link clicked in
        // a Nessa window goes to the person's browser, and never turns the
        // floating bar into a web page.
        .plugin(links::init())
        // The origin MCP Apps are drawn behind (ADR 344): the sandbox proxy,
        // and nothing else, on a scheme that is never the window's.
        .register_uri_scheme_protocol(app_sandbox::SCHEME, |_context, request| {
            app_sandbox::respond(request.method(), request.uri().path())
        })
        .register_uri_scheme_protocol(page_load::SCHEME, |_context, request| {
            page_load::respond(
                request.method(),
                request.uri().path(),
                request.uri().query(),
            )
        })
        .on_page_load(move |webview, payload| match payload.event() {
            tauri::webview::PageLoadEvent::Started => {
                observed.observe(webview.label(), payload.url().as_str());
                // The call lives in the desktop window's page: a page loading
                // again has no call, so a pill left from the last one goes.
                if webview.label() == desktop_window::DESKTOP_WINDOW {
                    let app = webview.app_handle();
                    if let Some(deps) = app.try_state::<HostDependencies>() {
                        deps.browser_commands.clear();
                        if let Some(forwards) = app.try_state::<preview_forward::Forwards>() {
                            forwards.clear();
                        }
                        deps.call_pill.desktop_page_reloading();
                    }
                }
            }
            tauri::webview::PageLoadEvent::Finished => {
                tracing::info!(
                    target: "nessa.window",
                    label = webview.label(),
                    url = %payload.url(),
                    since_process_start_ms = host_log::since_process_start_ms(),
                    "page load finished"
                );
            }
        })
        .manage(preview_forward::Forwards::default())
        .manage(hosted_sign_in::default_redirect_probe())
        .invoke_handler(tauri::generate_handler![
            platform::set_frosted,
            platform::panel_size,
            platform::flush_compositor,
            desktop_window::desktop_zoom,
            diagnostics::record_window_failure,
            preview_pane::preview_pane,
            preview_pane::browser_profile,
            preview_pane::browser_everyday,
            preview_forward::start_forward,
            preview_forward::stop_forward,
            ssh_hosts::ssh_forwards_hold,
            ssh_hosts::ssh_forward_retry,
            ssh_hosts::ssh_host_run,
            ssh_hosts::ssh_host_open,
            panel::finish_setup,
            panel::retry_setup_record,
            panel::chosen_agent,
            panel::reveal_setup_window,
            panel::replay_onboarding,
            tray::setup_tray_point,
            agent_credentials::infrastructure::save_agent_api_key,
            provider_authentication::commands::sign_in_to_provider,
            hosted_sign_in::hosted_sign_in_listen,
            hosted_sign_in::hosted_sign_in_wait,
            hosted_sign_in::hosted_sign_in_cancel,
            hosted_sign_in::hosted_sign_in_probe_redirect,
            provider_authentication::commands::provider_login_available,
            gateway::infrastructure::gateway_startup,
            gateway::infrastructure::retry_gateway_startup,
            gateway::infrastructure::runtime_copy,
            surface_credential::load_surface_credential,
            gateway_endpoint::entrypoint::command::load_gateway_endpoint,
            shortcuts::load_shortcuts,
            shortcuts::apply_shortcuts,
            updater::available_update,
            updater::install_update,
            attachments::choose_attachment_files,
            attachments::read_attachment_bytes,
            channel_paths::choose_channel_folder,
            channel_paths::choose_channel_resources,
            channel_paths::choose_agent_program,
            channel_paths::home_folder,
            gateway_config::open_gateway_config,
            saving::save_file_begin,
            saving::save_file_part,
            saving::save_file_finish,
            saving::save_file_abort,
            vault::infrastructure::vault_command,
            vault::infrastructure::vault_biometrics,
            startup::host_startup,
            #[cfg(target_os = "macos")]
            startup::copy_nessa_to_applications,
            #[cfg(target_os = "macos")]
            startup::observe_nessa_install,
            startup::restart_nessa,
            startup::quit_nessa,
            linger::infrastructure::linger_status,
            linger::infrastructure::linger_accept,
            permission_grant::infrastructure::commands::permission_grant_status,
            permission_grant::infrastructure::commands::permission_grant_open,
            permission_grant::infrastructure::commands::permission_grant_close,
            permission_grant::infrastructure::commands::permission_guide_drag,
            permission_grant::infrastructure::commands::permission_guide_view,
            review_notices::infrastructure::review_notice_access,
            review_notices::infrastructure::review_notice_ask,
            review_notices::infrastructure::review_notice_sync,
            call_pill::call_pill_set,
            call_pill::call_pill_read,
            call_pill::call_pill_press,
            call_pill::call_pill_drag,
            installed_apps::installed_app_confirm,
            installed_apps::installed_app_place,
            installed_apps::installed_app_credential,
            installed_apps::installed_app_has_credential,
            installed_apps::installed_app_open,
            installed_apps::installed_app_stop,
            installed_apps::installed_app_remove,
            installed_apps::installed_app_running,
            installed_apps::installed_app_grants,
            installed_apps::installed_app_set_grant,
            installed_apps::installed_app_keep_only,
        ])
        .setup(move |app| {
            if let Some(pill) = app.get_webview_window(call_pill::CALL_WINDOW) {
                platform::current().float_beside_fullscreen(&pill);
            }
            page_load::watch(
                app.handle().clone(),
                loads,
                &[
                    panel::MAIN_WINDOW,
                    panel::SETUP_WINDOW,
                    desktop_window::DESKTOP_WINDOW,
                ],
            );
            // Nothing below returns an error to Tauri (ADR 221). Tauri panics on
            // one, inside a macOS callback that cannot unwind, and the process
            // aborts with no word to the person. What setup cannot build is a
            // refusal the panel shows instead.
            //
            // The composition root. Every outside thing the host talks to is
            // built here, once, and handed down from here: the settings file,
            // the shortcut cache, the surface credential, the background
            // service, and the release endpoint. Managed as one value so the
            // commands below can declare `State<HostDependencies>` and be given
            // it, and kept here so the rest of `setup` can pass it by hand.
            let compose = || assemble_host(app.handle(), &stage, browser_commands.clone());
            #[cfg(target_os = "macos")]
            let executable = std::env::current_exe().ok();
            #[cfg(target_os = "macos")]
            let composed = launch::compose_macos_launch(
                executable.as_deref(),
                !cfg!(debug_assertions),
                startup::StartupRefusal::InstallRequired,
                compose,
            );
            #[cfg(not(target_os = "macos"))]
            let composed = compose();
            let deps = match composed {
                Ok(deps) => deps,
                Err(refusal) => {
                    tracing::error!(
                        target: "nessa.launch",
                        cause = %refusal,
                        "Nessa could not start"
                    );
                    #[cfg(target_os = "macos")]
                    if matches!(refusal, startup::StartupRefusal::InstallRequired) {
                        startup::offer_install(app.handle(), &stage, executable.as_deref());
                    }
                    app.manage(startup::HostStartup::Refused(refusal));
                    startup::show_refusal(app.handle());
                    return Ok(());
                }
            };
            app.manage(startup::HostStartup::Ready);
            app.manage(deps.clone());

            // The host owns packaged gateway startup. Start it independently of
            // either webview so setup can subscribe to progress before a
            // credential request, and keep setup/window presentation unblocked.
            if let Some(gateway) = deps.gateway.clone() {
                tracing::info!(target: "nessa.launch", "gateway startup began");
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = gateway.start().await {
                        tracing::error!(
                            target: "nessa.launch",
                            cause = %error,
                            "gateway startup failed"
                        );
                    }
                });
            } else {
                tracing::info!(target: "nessa.launch", "gateway startup skipped");
            }

            platform::current().configure_app(app.handle());

            // A missing tray is survivable. On Linux especially, GNOME without
            // an app-indicator extension has no tray at all; the panel then
            // has to be reachable from the taskbar.
            let tray_present = match tray::create(app.handle(), &deps) {
                Ok(()) => true,
                Err(error) => {
                    host_log::warn(format!("could not create the tray: {error}"));
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.set_skip_taskbar(false);
                    }
                    false
                }
            };
            app.manage(tray::Present(tray_present));

            let settings = deps.settings.load();
            let shortcut_doc = deps.shortcuts.load();
            let summon = shortcuts::SummonRegistration(Mutex::new(None));
            shortcut::reregister_summon(
                app.handle(),
                &summon,
                shortcuts::summon_accelerator(&shortcut_doc),
            );
            app.manage(summon);

            if let Some(window) = app.get_webview_window("main") {
                if let Err(error) = panel::apply_configured_size(&window, &settings) {
                    host_log::warn(format!("could not size the panel: {error}"));
                }
                platform::bind_window(&window, &settings);
            }

            // First run only: setup records that it finished, and a launch that
            // reads that record opens straight into the panel. The settings
            // loaded above are the same ones the panel is sized from — the file
            // is read once per launch, not once per question.
            //
            // Setup is a takeover: it covers the screen, menu bar included, and
            // is the active window when it does. A release page reveals it once
            // it has a frame to show; a debug host reveals its static loading
            // fallback too, so broken JavaScript cannot leave first run hidden.
            // See `panel::open_setup_window` and `panel::reveal_setup_window`.
            if !settings.onboarding.completed {
                panel::open_setup_window(app.handle());
            } else {
                // A launch after setup opens the desktop window, as an app
                // launch should; the panel stays one click away in the menu bar.
                desktop_window::open(app.handle());

                // A debug executable is also a supported way to exercise the
                // real embedded desktop without `tauri dev`. Reveal it after
                // setup has sized and bound the configured panel. The static
                // document remains visible if the application bundle cannot
                // replace its loading fallback.
                #[cfg(all(debug_assertions, feature = "custom-protocol"))]
                if let Some(window) = app.get_webview_window(panel::MAIN_WINDOW) {
                    if let Err(error) = panel::show(&window, &settings) {
                        host_log::warn(format!("could not reveal the debug panel: {error}"));
                    }
                }
            }

            // Last, and on purpose. It must not delay anything above it, so it
            // is spawned rather than awaited and every window on screen is
            // already placed before it starts. It is safe next to first-run
            // setup for the same reason it is quiet in general: finding an
            // update puts a notice inside the panel and nothing else — no
            // window, no focus change, no prompt — and setup is a different
            // window, so setup keeps the screen it took whether the check
            // succeeds, finds nothing, or fails. A panel that is closed, or
            // whose page has not loaded yet, is not a missed announcement
            // either: the host keeps it and the panel asks on mount.
            #[cfg(desktop)]
            updater::check_in_background(app.handle(), deps.releases.clone());

            // The panel reads these on every show, to re-fit the frame.
            app.manage(settings);

            Ok(())
        })
        .on_window_event(|window, event| {
            // Close-to-dismiss is the panel's policy alone. Setup closes its own
            // window to finish, and a hidden, undestroyed setup window would
            // leave the panel lifted over the menu bar for the rest of the
            // session — the cleanup below only runs on an actual destroy.
            if window.label() == panel::MAIN_WINDOW {
                // The drag belongs to the host now: `dragDropEnabled` is on, so
                // the webview receives no drop of any kind and the paths only
                // exist here. See `attachments::dropping` for what that buys
                // and what it costs.
                if let WindowEvent::DragDrop(drag) = event {
                    attachments::dropped_on_panel(window.app_handle(), drag);
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // With a tray, close dismisses the panel. Without one — Linux
                    // with no StatusNotifierItem — close has to end the process,
                    // or there is no quit path at all.
                    let tray = window
                        .app_handle()
                        .try_state::<tray::Present>()
                        .map(|state| state.0)
                        .unwrap_or(false);
                    if tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
            // The pill has no close control, but the system can still ask
            // (Cmd-W with it focused): it is hidden, never destroyed, so the
            // next call finds it.
            if window.label() == call_pill::CALL_WINDOW {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            // Closing the desktop window never destroys it while the app runs
            // on: `desktop_window::on_close` says whether it is dismissed (a
            // menu bar item opens it again), hidden with its Dock icon kept
            // (the Dock reopens it), or the app quits (nothing could).
            if window.label() == desktop_window::DESKTOP_WINDOW {
                // Files and folders dragged onto the window: only the host
                // learns their paths (`channel_paths::dropped_on_desktop`).
                if let WindowEvent::DragDrop(drag) = event {
                    channel_paths::dropped_on_desktop(window.app_handle(), drag);
                }
                // Whether this window is in front is half of whether a call's pill floats.
                if let WindowEvent::Focused(in_front) = event {
                    let app = window.app_handle();
                    if let Some(deps) = app.try_state::<HostDependencies>() {
                        deps.call_pill.desktop_front_changed(*in_front);
                    }
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let tray = window
                        .app_handle()
                        .try_state::<tray::Present>()
                        .map(|state| state.0)
                        .unwrap_or(false);
                    match desktop_window::on_close(tray, cfg!(target_os = "macos")) {
                        desktop_window::OnClose::Dismiss => {
                            api.prevent_close();
                            desktop_window::dismiss(window);
                        }
                        desktop_window::OnClose::Hide => {
                            api.prevent_close();
                            if let Err(error) = window.hide() {
                                host_log::warn(format!(
                                    "could not hide the desktop window: {error}"
                                ));
                            }
                        }
                        desktop_window::OnClose::Quit => window.app_handle().exit(0),
                    }
                }
            }
            // The panel is lifted over setup while setup is on screen. If it is
            // still showing when setup goes, it would be left floating above
            // the menu bar for the rest of the session.
            //
            // A safety net, not the handoff's cleanup path: `panel::finish_setup`
            // owns the finishing order and closes setup itself. This catches the
            // ways setup can go that nothing coordinates — a dismissal, a
            // crashed webview — and is idempotent with the handoff's own close.
            if matches!(event, WindowEvent::Destroyed) && window.label() == panel::SETUP_WINDOW {
                panel::setup_window_gone();
                if let Some(panel) = window.app_handle().get_webview_window(panel::MAIN_WINDOW) {
                    platform::current().set_above_overlay(&panel, false);
                }
            }
            if matches!(event, WindowEvent::Destroyed)
                && window.label() == desktop_window::DESKTOP_WINDOW
            {
                if let Some(deps) = window.try_state::<HostDependencies>() {
                    deps.browser_commands.clear();
                    if let Some(forwards) = window.try_state::<preview_forward::Forwards>() {
                        forwards.clear();
                    }
                }
            }
            platform::current().on_window_event(window, event);
        })
        .build(tauri::generate_context!())
        .expect("error while building Nessa")
        .run(move |app, event| {
            static BRIDGE_STARTED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if BRIDGE_STARTED
                .compare_exchange(
                    false,
                    true,
                    std::sync::atomic::Ordering::SeqCst,
                    std::sync::atomic::Ordering::SeqCst,
                )
                .is_ok()
            {
                preview_pane::listen(app.clone(), bridge_commands.clone());
            }
            if matches!(event, tauri::RunEvent::MainEventsCleared) {
                browser_loop.drain();
            }
            // Dock, Finder and deep links bring the current startup surface
            // forward. A link carries no other action.
            #[cfg(target_os = "macos")]
            if matches!(
                event,
                tauri::RunEvent::Reopen { .. } | tauri::RunEvent::Opened { .. }
            ) {
                let startup = app.try_state::<startup::HostStartup>();
                startup::present_on_open(
                    startup.as_deref(),
                    || startup::show_refusal(app),
                    || desktop_window::open(app),
                );
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::ExitRequested { ref api, .. } = event {
                if !startup::allow_exit(app) {
                    api.prevent_exit();
                }
            }
            if matches!(event, tauri::RunEvent::Exit) {
                browser_loop.clear();
                // One resolution, at the entry point. The decision itself takes
                // what it needs as parameters and lives below.
                if let Some(deps) = composition::resolve(app) {
                    deps.vault.close();
                    deps.ssh_hosts.end();
                    // A notice outliving the app would name a review nobody
                    // is told has settled.
                    review_notices::infrastructure::leave_before_exit(app);
                    stop_agents_if_asked(&*deps.settings, deps.gateway.as_deref());
                }
            }
        });
}

/// The default data directory's `logs` folder, before settings can name another.
fn startup_log_directory() -> Option<std::path::PathBuf> {
    let home = host_log::absolute_home(
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).as_deref(),
    )?;
    surface_credential::service_namespace(
        Some(home.join(".nessa")),
        env!("NESSA_BUNDLE_STAGE"),
        None,
    )
    .map(|namespace| namespace.log_directory())
}

/// Process start, with the build facts that do not need a subprocess.
fn log_process_started() {
    let executable = std::env::current_exe().ok();
    let signing = executable
        .as_deref()
        .map(host_log::signing_facts)
        .unwrap_or(host_log::SigningFacts {
            app_bundle: false,
            app_translocated: false,
        });
    let executable = executable
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let log = host_log::current_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "not open".to_string());
    tracing::info!(
        target: "nessa.launch",
        version = env!("CARGO_PKG_VERSION"),
        profile = if cfg!(debug_assertions) { "debug" } else { "release" },
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        stage = env!("NESSA_BUNDLE_STAGE"),
        packaged = !cfg!(debug_assertions),
        exe = %executable,
        app_bundle = signing.app_bundle,
        app_translocated = signing.app_translocated,
        log = %log,
        "process started"
    );
}

/// The plugins `setup` registers and the dependency bundle, or why not.
fn assemble_host(
    app: &tauri::AppHandle,
    stage: &str,
    browser_commands: crate::preview_pane::BrowserCommands,
) -> Result<HostDependencies, startup::StartupRefusal> {
    // Registered here rather than in the builder chain because there is
    // nothing to update on a phone: an installed iOS or Android app is
    // replaced by its store, not by itself. This is the plugin's own
    // documented placement for that reason.
    #[cfg(desktop)]
    app.plugin(tauri_plugin_updater::Builder::new().build())
        .map_err(|error| startup::StartupRefusal::Plugin {
            plugin: "updater",
            detail: error.to_string(),
        })?;

    // Registered here for the same reason, and with the same shape: a
    // phone hands an app a document through its own share sheet rather
    // than a path somebody browsed to, so attaching a file by path is a
    // desktop question. Registered before the bundle is assembled,
    // because the picker composition builds asks this plugin to put the
    // dialog on screen. The webview is granted nothing by this — it calls
    // `choose_attachment_files`, which is Nessa's own command, and the
    // host calls the plugin.
    #[cfg(desktop)]
    app.plugin(tauri_plugin_dialog::init())
        .map_err(|error| startup::StartupRefusal::Plugin {
            plugin: "dialog",
            detail: error.to_string(),
        })?;

    if let Some(root) = crate::local_data::config_root(app, stage) {
        browser_commands.use_profile(root.join("browser-profile"));
    }
    HostDependencies::assemble(app, stage.to_owned(), browser_commands)
}

/// The quit policy, on the way out.
///
/// Agents keep running after the desktop quits unless the settings file says
/// otherwise, and there is nothing to ask when this build has no registered
/// gateway — a development build, which never had one. The gateway is checked
/// first, so a launch with no service does not read the file to decide nothing.
///
/// A refused stop is survivable and reported: the app is already leaving, and
/// launchd owns the gateway's lifetime either way.
fn stop_agents_if_asked(settings: &dyn SettingsStore, gateway: Option<&Gateway>) {
    let Some(gateway) = gateway else {
        return;
    };
    if !settings.load().stop_agents_on_quit {
        return;
    }
    if let Err(error) = gateway.stop_agents(nessa_timer::clock::os::now() + Duration::from_secs(5))
    {
        eprintln!("[nessa] could not request agent shutdown: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway::application::{
        GatewayError, GatewayHost, GatewayReconciliationAttempt, GatewayReconciliationIntent,
        GatewayReconciliationJournalSession, GatewayReconciliationProgress, GatewayStopSession,
        ReconciledGateway, ReconciliationHistoryFact,
    };
    use gateway::domain::value_objects::{
        AuditDeliveryReceipt, LifecycleCommandResult, LifecycleObservation,
        LifecycleObservationSource,
    };
    use settings::testing::in_memory;
    use std::path::Path;
    use std::sync::Arc;

    /// A background service host that records what it was asked to do, without
    /// launchd or a staged runtime anywhere near it.
    #[derive(Default)]
    struct FakeHost {
        calls: Mutex<Vec<&'static str>>,
        stop: Mutex<Option<GatewayError>>,
    }

    impl GatewayHost for FakeHost {
        fn register(
            &self,
            _: &Path,
            _: &str,
            attempt: &GatewayReconciliationAttempt,
            progress: &dyn GatewayReconciliationProgress,
        ) -> Result<ReconciledGateway, GatewayError> {
            self.calls.lock().unwrap().push("register");
            let gateway = ReconciledGateway::new(
                "com.nessa.gateway".into(),
                "a".repeat(64),
                "550e8400-e29b-41d4-a716-446655440000".into(),
                "b".repeat(64),
                7,
                7420,
            );
            let target = gateway.audit_identity()?.target().clone();
            progress.intent_admitted(
                GatewayReconciliationIntent::new(attempt.clone(), target, None).expect("intent"),
            )?;
            for fact in [
                ReconciliationHistoryFact::ServiceDefinitionPublished,
                ReconciliationHistoryFact::ServiceDefinitionDurable,
                ReconciliationHistoryFact::BootstrapCommandRequested,
                ReconciliationHistoryFact::BootstrapCommandCompleted,
                ReconciliationHistoryFact::BootstrapCommandSucceeded,
            ] {
                progress.history_observed(fact);
            }
            Ok(gateway)
        }

        fn stop_agents(
            &self,
            session: &GatewayStopSession,
            journal: &dyn GatewayReconciliationJournalSession,
            plan: &AuditDeliveryReceipt,
        ) -> Result<LifecycleObservation, GatewayError> {
            self.calls.lock().unwrap().push("stop");
            if let Some(error) = self.stop.lock().unwrap().clone() {
                return Err(error);
            }
            let intended = session.request().intended().audit_identity()?;
            let proof_token = session.begin_proof()?;
            session.prove(&proof_token, intended.clone(), 1)?;
            session.claim(proof_token, plan, &intended, 1)?;
            let command = LifecycleCommandResult::Accepted;
            session.command_result(command.clone())?;
            journal.effect_completion("stop-agents-on-desktop-quit", "signal-agents", &command)?;
            let observation = LifecycleObservation::new(2, Some(intended), true);
            journal.observation(
                &LifecycleObservationSource::Effect {
                    plan_id: "stop-agents-on-desktop-quit".into(),
                    step_id: "signal-agents".into(),
                },
                &observation,
            )?;
            session.fresh_observation(observation.clone())?;
            Ok(observation)
        }
    }

    impl FakeHost {
        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }
    }

    /// A gateway that has already reconciled, so a stop has somewhere to go.
    fn reconciled_gateway(host: Arc<FakeHost>) -> Gateway {
        let gateway = Gateway::bootstrap(
            host,
            gateway::application::testing::discard_startup_events(),
            gateway::application::testing::sequential_reconciliation_ids(),
            gateway::application::testing::discard_reconciliation_audit(),
            "/runtime".into(),
            "ci".into(),
        );
        tauri::async_runtime::block_on(gateway.start()).expect("the fake host registers");
        gateway
    }

    #[test]
    fn agents_are_asked_to_stop_only_when_the_settings_file_says_so() {
        let host = Arc::new(FakeHost::default());
        let gateway = reconciled_gateway(host.clone());
        let settings = in_memory();

        // The default is to leave background agents running.
        stop_agents_if_asked(&settings.store, Some(&gateway));
        assert_eq!(host.calls(), ["register"]);

        settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");
        stop_agents_if_asked(&settings.store, Some(&gateway));
        assert_eq!(host.calls(), ["register", "stop"]);
    }

    /// A development build has no registered service, and the file is not even
    /// read to decide that: there is nothing the answer could change.
    #[test]
    fn a_build_without_a_gateway_asks_nothing_and_reads_nothing() {
        let settings = in_memory();
        settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");
        // Any read from here on fails, which would turn into the defaults and
        // hide a file that was consulted when it should not have been.
        *settings.storage.read_error.lock().unwrap() = Some(std::io::ErrorKind::PermissionDenied);

        stop_agents_if_asked(&settings.store, None);

        assert_eq!(
            *settings.storage.read_error.lock().unwrap(),
            Some(std::io::ErrorKind::PermissionDenied),
            "the settings file was read on a launch with no gateway to stop"
        );
    }

    /// The app is already leaving. A refused stop is reported and nothing else:
    /// launchd owns the gateway's lifetime either way.
    #[test]
    fn a_refused_stop_does_not_hold_up_the_exit() {
        let host = Arc::new(FakeHost::default());
        *host.stop.lock().unwrap() = Some(GatewayError::Stop("delivery failed".into()));
        let gateway = reconciled_gateway(host.clone());
        let settings = in_memory();
        settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");

        stop_agents_if_asked(&settings.store, Some(&gateway));

        assert_eq!(host.calls(), ["register", "stop"]);
    }

    /// A settings file this build cannot parse must not read as "stop the
    /// agents": the defaults a failed load falls back to say to leave them
    /// running, which is the survivable answer on the way out.
    #[test]
    fn an_unreadable_settings_file_leaves_agents_running() {
        let host = Arc::new(FakeHost::default());
        let gateway = reconciled_gateway(host.clone());
        let settings = in_memory();
        settings.storage.put(&settings.path, b"{");

        stop_agents_if_asked(&settings.store, Some(&gateway));

        assert_eq!(host.calls(), ["register"]);
    }
}
