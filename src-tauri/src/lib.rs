#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![cfg_attr(not(test), deny(clippy::print_stderr, clippy::print_stdout))]

mod agent_credentials;
mod app_folder;
mod app_grant_audit;
mod app_launchers;
pub mod app_link;
#[cfg(any(target_os = "macos", test))]
mod app_menu;
mod app_sandbox;
mod ask;
mod attachments;
mod call_pill;
mod card;
mod channel_paths;
mod clicking;
mod composition;
mod desktop_window;
mod diagnostics;
mod doc_keys;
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
mod leaving;
mod linger;
mod links;
mod local_data;
mod page_load;
mod panel;
mod panel_watch;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod permission_grant;
mod platform;
mod preview_forward;
mod preview_pane;
mod provider_authentication;
mod review_notices;
mod roles;
mod saving;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod screen_limits;
mod settings;
mod shortcut;
mod shortcuts;
mod speech;
mod ssh_hosts;
mod stage_port;
mod startup;
mod surface_credential;
#[cfg(all(test, unix))]
mod test_executable;
mod tray;
mod typing;
mod updater;
mod vault;
mod window_policy;

use composition::{BrowserDeps, GatewayDeps, HostComposition, ShellDeps, VaultDeps};
use gateway::application::Gateway;
use settings::SettingsStore;
use speech::infrastructure::SpeechDeps;
use std::time::Duration;

use tauri::{Manager, WindowEvent};

#[cfg(target_os = "macos")]
pub fn run_if_asked_for_messages() -> Option<std::process::ExitCode> {
    permission_grant::infrastructure::run_if_asked_for_messages()
}

pub fn run(role: app_link::Role, context: tauri::Context<tauri::Wry>) {
    host_log::install(startup_log_directory().as_deref(), role.name());
    log_process_started();

    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let launch = match app_link::read_arguments(role, &arguments) {
        Ok(launch) => launch,
        Err(error) => {
            tracing::error!(target: "nessa.launch", cause = %error, "launch refused");
            host_log::flush();
            std::process::exit(2);
        }
    };
    let own_executable = std::env::current_exe().ok();
    let launcher: std::sync::Arc<dyn app_link::AppLauncher> = std::sync::Arc::new(
        app_link::infrastructure::process::SpawnedApp::new(own_executable.clone(), role),
    );

    let relauncher = launcher.clone();
    let opens_through_macos = role == app_link::Role::Nessa
        && own_executable
            .as_deref()
            .is_some_and(|own| app_link::nessa_bundle(own, role).is_some());

    #[cfg(target_os = "macos")]
    if opens_through_macos
        && startup::opens_again_through_macos(
            launcher.as_ref(),
            app_link::infrastructure::process::macos_counts_children_as_own,
        )
    {
        host_log::flush();
        return;
    }

    let stage = match local_data::process_stage() {
        Ok(stage) => stage,
        Err(error) => {
            tracing::error!(target: "nessa.launch", cause = %error, "stage refused");
            host_log::flush();
            std::process::exit(1);
        }
    };

    platform::current().prepare();

    let (browser_commands, mut browser_loop) = preview_pane::compose(platform::current());
    let bridge_commands = browser_commands.clone();
    let loads = page_load::Loads::new();
    let observed = loads.clone();

    let commands: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = match role {
        app_link::Role::Nessa => Box::new(tauri::generate_handler![
            platform::set_frosted,
            platform::panel_size,
            platform::flush_compositor,
            desktop_window::desktop_zoom,
            diagnostics::record_window_failure,
            preview_pane::preview_pane,
            preview_pane::browser_profile,
            preview_pane::browser_everyday,
            preview_pane::browser_describe,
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
            surface_credential::load_surface_credential,
            gateway_endpoint::entrypoint::command::load_gateway_endpoint,
            shortcuts::load_shortcuts,
            attachments::choose_attachment_files,
            attachments::read_attachment_bytes,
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
            doc_keys::infrastructure::person_key,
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
            ask::infrastructure::commands::ask_keys,
            ask::infrastructure::commands::set_ask_keys,
            card::infrastructure::commands::card_text_size,
            card::infrastructure::commands::set_card_text_size,
            speech::infrastructure::commands::speech_model_read,
            speech::infrastructure::commands::speech_model_get,
            speech::infrastructure::commands::speech_model_cancel,
            speech::infrastructure::commands::speech_open,
            speech::infrastructure::commands::speech_hear,
            speech::infrastructure::commands::speech_finish,
            speech::infrastructure::commands::speech_stop,
            call_pill::call_pill_set,
            call_pill::call_pill_read,
            call_pill::call_pill_press,
            call_pill::call_pill_drag,
            app_folder::installed_app_from_folder,
            installed_apps::installed_app_accept,
            installed_apps::installed_app_place,
            installed_apps::installed_app_credential,
            installed_apps::installed_app_open,
            installed_apps::installed_app_stop,
            installed_apps::installed_app_remove,
            installed_apps::installed_app_running,
            installed_apps::installed_app_grants,
            installed_apps::installed_app_set_grant,
            installed_apps::installed_app_keep_only,
        ]),
        app_link::Role::Panel => Box::new(tauri::generate_handler![
            platform::set_frosted,
            platform::panel_size,
            platform::flush_compositor,
            desktop_window::open_nessa_app,
            diagnostics::record_window_failure,
            panel::chosen_agent,
            panel_watch::panel_watch_begin,
            panel_watch::panel_page_draw,
            panel_watch::panel_page_gone,
            panel_watch::panel_watch_put_back,
            panel_watch::panel_page_keep,
            panel_watch::panel_page_answer,
            panel_watch::panel_page_try,
            agent_credentials::infrastructure::save_agent_api_key,
            provider_authentication::commands::sign_in_to_provider,
            provider_authentication::commands::provider_login_available,
            surface_credential::load_surface_credential,
            gateway_endpoint::entrypoint::command::load_gateway_endpoint,
            shortcuts::load_shortcuts,
            ask::infrastructure::commands::ask_said,
            ask::infrastructure::commands::ask_bar_done,
            ask::infrastructure::commands::ask_next,
            ask::infrastructure::commands::ask_picture,
            ask::infrastructure::commands::ask_taken,
            ask::infrastructure::commands::screen_open,
            ask::infrastructure::commands::screen_look,
            ask::infrastructure::commands::ask_panel_open,
            ask::infrastructure::commands::ask_not_sent,
            typing::infrastructure::commands::screen_begin,
            typing::infrastructure::commands::screen_carry,
            typing::infrastructure::commands::screen_over,
            typing::infrastructure::commands::screen_read,
            typing::infrastructure::commands::screen_type,
            clicking::infrastructure::commands::screen_click,
            clicking::infrastructure::commands::screen_click_ended,
            clicking::infrastructure::commands::card_click,
            card::infrastructure::commands::card_text_size,
            card::infrastructure::commands::set_card_text_size,
            card::infrastructure::commands::card_draw,
            card::infrastructure::commands::screen_safe,
            card::infrastructure::commands::screen_is_one,
            card::infrastructure::commands::card_takes_clicks,
            card::infrastructure::commands::card_now,
            card::infrastructure::commands::card_sized,
            card::infrastructure::commands::card_close,
            card::infrastructure::commands::card_pick,
            card::infrastructure::commands::card_copy,
            card::infrastructure::commands::card_guess,
            card::infrastructure::commands::card_keys,
            card::infrastructure::commands::card_reply,
            card::infrastructure::commands::card_step,
            speech::infrastructure::commands::speech_model_read,
            speech::infrastructure::commands::speech_model_get,
            speech::infrastructure::commands::speech_model_cancel,
            speech::infrastructure::commands::speech_open,
            speech::infrastructure::commands::speech_hear,
            speech::infrastructure::commands::speech_finish,
            speech::infrastructure::commands::speech_stop,
            roles::available_update,
            roles::install_update,
            gateway::infrastructure::gateway_startup,
            gateway::infrastructure::retry_gateway_startup,
            attachments::choose_attachment_files,
            attachments::read_attachment_bytes,
            saving::save_file_begin,
            saving::save_file_part,
            saving::save_file_finish,
            saving::save_file_abort,
            vault::infrastructure::vault_command,
            vault::infrastructure::vault_biometrics,
            doc_keys::infrastructure::person_key,
            permission_grant::infrastructure::commands::permission_grant_status,
            permission_grant::infrastructure::commands::permission_grant_open,
            permission_grant::infrastructure::commands::permission_grant_close,
            permission_grant::infrastructure::commands::permission_guide_drag,
            permission_grant::infrastructure::commands::permission_guide_view,
            panel::reveal_panel,
            startup::host_startup,
            startup::restart_nessa,
            startup::quit_nessa,
            roles::panel_use_changed,
        ]),
    };

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            move |app, argv, _cwd| {
                roles::received(app, role, argv.into_iter().skip(1).collect());
            },
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(diagnostics::init());
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(app_menu::build)
        .activate_ignoring_other_apps(role == app_link::Role::Nessa);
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
        .plugin(links::init())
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
                if let Some(speech) = webview.app_handle().try_state::<SpeechDeps>() {
                    speech.hearing.page_reloading(webview.label());
                }
                if webview.label() == desktop_window::DESKTOP_WINDOW {
                    let app = webview.app_handle();
                    if let Some(browser) = app.try_state::<BrowserDeps>() {
                        browser.browser_commands.clear();
                        if let Some(forwards) = app.try_state::<preview_forward::Forwards>() {
                            forwards.clear();
                        }
                    }
                    if let Some(shell) = app.try_state::<ShellDeps>() {
                        shell.call_pill.desktop_page_reloading();
                    }
                }
                if webview.label() == panel::MAIN_WINDOW {
                    panel_watch::page_reloading(webview.app_handle());
                    if let Some(ask) = webview
                        .app_handle()
                        .try_state::<ask::infrastructure::AskDeps>()
                    {
                        ask.fields.all_over();
                        ask.cards.hide();
                    }
                }
                if webview.label() == card::infrastructure::CARD_WINDOW {
                    let app = webview.app_handle();
                    if let Some(ask) = app.try_state::<ask::infrastructure::AskDeps>() {
                        ask.cards.page_reloading();
                    }
                }
                if webview.label() == ask::infrastructure::ASK_WINDOW {
                    let app = webview.app_handle();
                    if let Some(ask) = app.try_state::<ask::infrastructure::AskDeps>() {
                        ask.asks.bar_reloading();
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
        .manage(ExitTeardown::default())
        .manage(startup::Relaunch::new(opens_through_macos))
        .manage(preview_forward::Forwards::default())
        .manage(panel_watch::PanelWatch::default())
        .manage(clicking::infrastructure::commands::Endings::default())
        .manage(hosted_sign_in::default_redirect_probe())
        .invoke_handler(commands)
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
            let compose = || {
                assemble_host(
                    app.handle(),
                    role,
                    own_executable.as_deref(),
                    &stage,
                    browser_commands.clone(),
                )
            };
            #[cfg(target_os = "macos")]
            let composed = launch::compose_macos_launch(
                own_executable.as_deref(),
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
                    if role == app_link::Role::Nessa
                        && matches!(refusal, startup::StartupRefusal::InstallRequired)
                    {
                        startup::offer_install(app.handle(), &stage, own_executable.as_deref());
                    }
                    if role == app_link::Role::Panel {
                        app.handle().exit(1);
                        return Ok(());
                    }
                    app.manage(startup::HostStartup::Refused(refusal));
                    startup::show_refusal(app.handle());
                    return Ok(());
                }
            };
            app.manage(startup::HostStartup::Ready);
            deps.manage_all(app.handle());
            let settings = deps.shell.settings.load();
            let links = roles::Links {
                ports: app_link::LinkPorts {
                    launcher: launcher.clone(),
                    files: std::sync::Arc::new(app_link::infrastructure::disk::DiskLinkFiles::new(
                        local_data::config_root(app.handle(), &stage)
                            .map(|root| root.join(app_link::LINK_FILE)),
                    )),
                    network: std::sync::Arc::new(app_link::infrastructure::socket::Loopback),
                },
                own_executable: own_executable.clone(),
            };
            match role {
                app_link::Role::Nessa => roles::nessa_ready(app.handle(), &deps, &settings, links),
                app_link::Role::Panel => {
                    roles::panel_ready(app.handle(), &deps, &settings, links, launch)
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == panel::MAIN_WINDOW {
                if matches!(event, WindowEvent::Destroyed) {
                    panel_watch::window_gone(window.app_handle());
                }
                if let WindowEvent::DragDrop(drag) = event {
                    attachments::dropped_on_panel(window.app_handle(), drag);
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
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
            if window.label() == call_pill::CALL_WINDOW {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            if window.label() == desktop_window::DESKTOP_WINDOW {
                if let WindowEvent::DragDrop(drag) = event {
                    channel_paths::dropped_on_desktop(window.app_handle(), drag);
                }
                if let WindowEvent::Focused(in_front) = event {
                    let app = window.app_handle();
                    if let Some(shell) = app.try_state::<ShellDeps>() {
                        shell.call_pill.desktop_front_changed(*in_front);
                    }
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    match desktop_window::on_close(cfg!(target_os = "macos")) {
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
            if matches!(event, WindowEvent::Focused(true)) && window.label() == panel::SETUP_WINDOW
            {
                panel::setup_window_focused(window.app_handle());
            }
            if matches!(event, WindowEvent::Destroyed) && window.label() == panel::SETUP_WINDOW {
                panel::setup_window_gone();
                roles::setup_on_screen(window.app_handle(), false);
            }
            if matches!(event, WindowEvent::Destroyed)
                && window.label() == desktop_window::DESKTOP_WINDOW
            {
                if let Some(browser) = window.try_state::<BrowserDeps>() {
                    browser.browser_commands.clear();
                    if let Some(forwards) = window.try_state::<preview_forward::Forwards>() {
                        forwards.clear();
                    }
                }
            }
            platform::current().on_window_event(window, event);
        })
        .build(context)
        .map(|mut app| {
            platform::current().configure_app(&mut app, role == app_link::Role::Nessa);
            app
        })
        .expect("error while building Nessa")
        .run(move |app, event| {
            static BRIDGE_STARTED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if role.owns(app_link::Duty::BrowserBridge)
                && BRIDGE_STARTED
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
            #[cfg(target_os = "macos")]
            if matches!(
                event,
                tauri::RunEvent::Reopen { .. } | tauri::RunEvent::Opened { .. }
            ) {
                roles::reopened(app, role);
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::ExitRequested { ref api, .. } = event {
                if !startup::allow_exit(app) {
                    api.prevent_exit();
                }
            }
            if matches!(event, tauri::RunEvent::Exit) {
                teardown_before_exit(app, Some(&mut browser_loop));
                if app
                    .try_state::<startup::Relaunch>()
                    .is_some_and(|relaunch| relaunch.is_asked())
                {
                    if let Err(error) =
                        relauncher.launch(app_link::Role::Nessa, app_link::Launch::Plain)
                    {
                        host_log::error(format!("Nessa did not open again: {error}"));
                        host_log::flush();
                    }
                }
            }
        });
}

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

fn assemble_host(
    app: &tauri::AppHandle,
    role: app_link::Role,
    own_executable: Option<&std::path::Path>,
    stage: &str,
    browser_commands: crate::preview_pane::BrowserCommands,
) -> Result<HostComposition, startup::StartupRefusal> {
    #[cfg(desktop)]
    if role.owns(app_link::Duty::Updater) {
        app.plugin(tauri_plugin_updater::Builder::new().build())
            .map_err(|error| startup::StartupRefusal::Plugin {
                plugin: "updater",
                detail: error.to_string(),
            })?;
    }

    #[cfg(desktop)]
    app.plugin(tauri_plugin_dialog::init())
        .map_err(|error| startup::StartupRefusal::Plugin {
            plugin: "dialog",
            detail: error.to_string(),
        })?;

    if role.owns(app_link::Duty::BrowserProfile) {
        if let Some(root) = crate::local_data::config_root(app, stage) {
            browser_commands.use_profile(root.join("browser-profile"));
        }
    }
    let nessa = tauri::PackageInfo {
        name: env!("NESSA_PRODUCT_NAME").to_owned(),
        ..app.package_info().clone()
    };
    let place = app_link::NessaPlace {
        resources: tauri::utils::platform::resource_dir(&nessa, &app.env())
            .map(|resources| app_link::shared_resources(own_executable, resources))
            .map_err(|error| error.to_string()),
        folder: own_executable.and_then(|own| app_link::nessa_folder(own, role)),
    };
    HostComposition::assemble(app, stage.to_owned(), browser_commands, role, place)
}

#[derive(Default)]
pub(crate) struct ExitTeardown {
    done: std::sync::atomic::AtomicBool,
}

impl ExitTeardown {
    fn claim(&self) -> bool {
        self.done
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::SeqCst,
                std::sync::atomic::Ordering::SeqCst,
            )
            .is_ok()
    }

    pub(crate) fn run_once(&self, steps: impl FnOnce()) -> bool {
        if !self.claim() {
            return false;
        }
        steps();
        true
    }

    #[cfg(test)]
    fn restart_if_allowed(
        &self,
        allow_exit: impl FnOnce() -> bool,
        teardown: impl FnOnce(),
        restart: impl FnOnce(),
    ) -> bool {
        if !allow_exit() {
            return false;
        }
        self.run_once(teardown);
        restart();
        true
    }
}

pub(crate) fn teardown_before_exit(
    app: &tauri::AppHandle,
    browser_loop: Option<&mut preview_pane::BrowserLoop>,
) {
    let run = || {
        if let Some(link) = app.try_state::<roles::PanelLink>() {
            link.forget_link_file();
        }
        if let Some(ask) = app.try_state::<ask::infrastructure::AskDeps>() {
            ask.fields.give_back();
        }
        if let Some(browser_loop) = browser_loop {
            browser_loop.clear();
        } else if let Some(browser) = app.try_state::<BrowserDeps>() {
            browser.browser_commands.clear();
        }
        if let Some(vault) = app.try_state::<VaultDeps>() {
            vault.vault.close();
        }
        leaving::all_at_once(QUIT_WITHIN, last_steps(app));
    };
    if let Some(teardown) = app.try_state::<ExitTeardown>() {
        teardown.run_once(run);
    } else {
        run();
    }
}

pub(crate) fn restart_with_teardown(app: &tauri::AppHandle, command: &'static str) {
    tracing::info!(target: "nessa.retry", command, "attempt");
    #[cfg(target_os = "macos")]
    if !startup::allow_exit(app) {
        tracing::info!(
            target: "nessa.retry",
            command,
            outcome = "install-in-progress",
            "outcome"
        );
        return;
    }
    host_log::flush();
    tracing::info!(target: "nessa.retry", command, outcome = "restarting", "outcome");
    host_log::flush();
    teardown_before_exit(app, None);
    if !roles::relaunched_by_nessa(app) {
        startup::relaunch(app);
    }
}

const QUIT_WITHIN: Duration = Duration::from_secs(6);

fn last_steps(app: &tauri::AppHandle) -> Vec<leaving::LastStep> {
    let mut steps = Vec::new();
    if let Some(browser) = app.try_state::<BrowserDeps>() {
        let hosts = browser.ssh_hosts.clone();
        steps.push(leaving::LastStep::new("ssh hosts", move |until| {
            hosts.end(until);
        }));
    }
    if let Some(shell) = app.try_state::<ShellDeps>() {
        steps.push(startup::take_notices_back(shell.review_notices.clone()));
        let settings = shell.settings.clone();
        let gateway = app
            .try_state::<GatewayDeps>()
            .and_then(|deps| deps.gateway.clone());
        steps.push(leaving::LastStep::new("agents", move |until| {
            stop_agents_if_asked(&*settings, gateway.as_deref(), until);
        }));
    }
    steps
}

fn stop_agents_if_asked(
    settings: &dyn SettingsStore,
    gateway: Option<&Gateway>,
    until: std::time::Instant,
) {
    let Some(gateway) = gateway else {
        return;
    };
    if !settings.load().stop_agents_on_quit {
        return;
    }
    if let Err(error) = gateway.stop_agents(until) {
        crate::host_log::warn(format!("could not request agent shutdown: {error}"));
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
    use std::sync::{Arc, Mutex};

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

    fn soon() -> std::time::Instant {
        nessa_timer::clock::os::now() + Duration::from_secs(5)
    }

    #[test]
    fn agents_are_asked_to_stop_only_when_the_settings_file_says_so() {
        let host = Arc::new(FakeHost::default());
        let gateway = reconciled_gateway(host.clone());
        let settings = in_memory();

        stop_agents_if_asked(&settings.store, Some(&gateway), soon());
        assert_eq!(host.calls(), ["register"]);

        settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");
        stop_agents_if_asked(&settings.store, Some(&gateway), soon());
        assert_eq!(host.calls(), ["register", "stop"]);
    }

    #[test]
    fn a_build_without_a_gateway_asks_nothing_and_reads_nothing() {
        let settings = in_memory();
        settings
            .store
            .update(&mut |chosen| chosen.stop_agents_on_quit = true)
            .expect("an absent file takes the change");
        *settings.storage.read_error.lock().unwrap() = Some(std::io::ErrorKind::PermissionDenied);

        stop_agents_if_asked(&settings.store, None, soon());

        assert_eq!(
            *settings.storage.read_error.lock().unwrap(),
            Some(std::io::ErrorKind::PermissionDenied),
            "the settings file was read on a launch with no gateway to stop"
        );
    }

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

        stop_agents_if_asked(&settings.store, Some(&gateway), soon());

        assert_eq!(host.calls(), ["register", "stop"]);
    }

    #[test]
    fn an_unreadable_settings_file_leaves_agents_running() {
        let host = Arc::new(FakeHost::default());
        let gateway = reconciled_gateway(host.clone());
        let settings = in_memory();
        settings.storage.put(&settings.path, b"{");

        stop_agents_if_asked(&settings.store, Some(&gateway), soon());

        assert_eq!(host.calls(), ["register"]);
    }

    #[test]
    fn exit_teardown_runs_once_and_is_idempotent() {
        let teardown = ExitTeardown::default();
        let mut steps = Vec::new();

        assert!(teardown.run_once(|| steps.push("teardown")));
        assert!(!teardown.run_once(|| steps.push("teardown-again")));
        assert_eq!(steps, vec!["teardown"]);
    }

    #[test]
    fn restart_skips_teardown_when_exit_is_disallowed_and_tears_down_once_when_allowed() {
        let teardown = ExitTeardown::default();
        let log = std::cell::RefCell::new(Vec::new());

        assert!(!teardown.restart_if_allowed(
            || false,
            || log.borrow_mut().push("teardown"),
            || log.borrow_mut().push("restart"),
        ));
        assert!(log.borrow().is_empty());

        assert!(teardown.restart_if_allowed(
            || true,
            || log.borrow_mut().push("teardown"),
            || log.borrow_mut().push("restart"),
        ));
        assert!(!teardown.run_once(|| log.borrow_mut().push("exit-teardown")));
        assert_eq!(*log.borrow(), vec!["teardown", "restart"]);
    }
}
