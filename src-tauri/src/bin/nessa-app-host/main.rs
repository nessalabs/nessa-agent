//! `nessa-app-host`: one installed app, run as an app of its own.
//!
//! ```text
//! launcher (macOS: <app>.app in ~/Applications/Nessa Apps; elsewhere a folder
//!   Nessa keeps, with a menu entry on Linux) ── runs ──▶ nessa-app-host
//!     read <launcher>/app.json ── verify every byte (nessa-app-package)
//!     lock <launcher>/running.lock (held = running; a second launch leaves)
//!     one window: the app's own files under nessa-app://, nothing else
//!     a dynamic app: its server first (nessa_app_package::start_server),
//!       on 127.0.0.1, the one other place its page may reach, with this
//!       launch's token in `window.nessaApp`; it ends with this process
//!     notifications and a tray item, as <launcher>/grants.json allows
//!       (desktop.rs): the page asks with POST /.nessa/desktop
//! ```
//!
//! Each launcher holds its own copy of this binary, so each app is its own
//! process with its own Dock or taskbar entry and icon, and runs with Nessa's
//! main window, or Nessa itself, closed. Its page holds no gateway credential
//! and has no command to call: it can load the package's files and nothing
//! more (`APP_CONTENT_SECURITY_POLICY`), and may navigate nowhere else. A
//! dynamic app's server holds the app's own credential, which Nessa kept in
//! the launcher at install; its page reaches that server and nothing more.
//!
//! On macOS the launcher's folder is the bundle's `Contents/Resources/
//! nessa-app`; elsewhere it is named with `--app <folder>`.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod desktop;

fn main() -> ExitCode {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        match host::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("nessa-app-host: {error}");
                ExitCode::FAILURE
            }
        }
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        ExitCode::FAILURE
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod host {
    use std::fs::File;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use fs2::FileExt;
    use nessa_app_package::{
        content_type, parse_call, read_launcher_record, start_server, AppDesktopPolicyEvaluator,
        CedarAppDesktopPolicy, DesktopAction, DesktopGrants, RunningServer, ServerPorts, TrayItem,
        VerifiedPackage, APP_CONTENT_SECURITY_POLICY, DECISIONS, GRANTS, LAUNCHER_RECORD,
        MAX_GRANTS_BYTES, MAX_LAUNCHER_RECORD_BYTES, RUNNING_LOCK, RUNNING_PID,
    };
    use nessa_desktop_notices::{NoticeCenter, NoticeOpened};
    use serde_json::Value;
    use tauri::http::{header, Method, Request, Response, StatusCode};
    use tauri::webview::{NewWindowResponse, PageLoadEvent};
    use tauri::{
        AppHandle, Builder, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, Wry,
    };

    use crate::desktop::{
        AppDesktop, Clock, Decision, DecisionAudit, DecisionCause, GrantsSource, Page as AppPage,
        Running, Tray, Verdict,
    };

    const SCHEME: &str = "nessa-app";
    /// What the window says when this computer has not let the app run its
    /// own program.
    const NOT_ALLOWED: &str = "This computer has not allowed this app to run its own program. Turn on “Runs its own program” for it in Settings › Workspace › Apps.";
    const UNRECORDED: &str = "This computer could not keep its record of letting this app run its own program, so it did not run it.";
    /// Where the page asks for notifications and its tray item. A file path
    /// never starts with a dot, so no file of the app's is here.
    const DESKTOP_PATH: &str = "/.nessa/desktop";
    /// The app's one tray item.
    const TRAY: &str = "app";
    /// The tray menu's own first item: bring the window forward.
    const TRAY_OPEN: &str = "open";
    /// How often the grants file is read: a revoke reaches the app within this.
    const GRANTS_EVERY: Duration = Duration::from_millis(250);
    /// How long quitting waits for the system to take the notices back.
    const LEAVING: Duration = Duration::from_secs(2);

    /// `@nessa/client` as one module, built with this host
    /// (`scripts/desktop/app-client-bundle.mjs` from `build.rs`): what a
    /// dynamic app's server imports as `@nessa/client`.
    const APP_CLIENT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app-client.mjs"));
    const WINDOW: &str = "app";

    /// Set to a URL by the Linux native smoke: once the page has loaded, the
    /// host reports what it drew, whether the page could read its own file,
    /// whether it has WebRTC or could open a window, and whether a request
    /// to that URL got out, then quits. It reads the page and nothing else.
    const PROBE: &str = "NESSA_APP_HOST_PROBE";

    /// How long a launch waits for the lock before deciding the app is
    /// already running. Nessa probes the lock to list running apps, and a
    /// launch must not lose to that probe.
    const LOCK_TRIES: u32 = 40;
    const LOCK_WAIT: Duration = Duration::from_millis(25);

    /// Run before the page's own scripts, in every frame: WebRTC reaches
    /// peers and STUN servers that no content security policy names, so the
    /// app gets none of it, and cannot put it back.
    const NO_PEER_CONNECTIONS: &str = r#"(() => {
        for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel",
            "RTCSessionDescription", "RTCIceCandidate", "RTCRtpSender", "RTCRtpReceiver"]) {
            try { delete window[name] } catch (_) {}
            try {
                Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false })
            } catch (_) {}
        }
    })()"#;

    /// WebView2's own switches: wry's defaults, then no WebRTC over UDP
    /// that no proxy carries, and no DNS lookups ahead of a link.
    #[cfg(windows)]
    const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
        --force-webrtc-ip-handling-policy=disable_non_proxied_udp \
        --webrtc-ip-handling-policy=disable_non_proxied_udp --dns-prefetch-disable";

    pub fn run() -> Result<(), String> {
        let folder = launcher_folder()?;
        let package = Arc::new(read_package(&folder)?);
        let Some(_running) = hold_running(&folder)? else {
            // Already open: on macOS the system brings that one forward, and
            // elsewhere the window already on screen is the app.
            return Ok(());
        };
        let title = package.manifest().app_id().as_str().to_owned();
        let policy: Arc<dyn AppDesktopPolicyEvaluator> = Arc::new(CedarAppDesktopPolicy::new()?);
        let grants: Arc<dyn GrantsSource> = Arc::new(GrantsFile(folder.clone()));
        let audit: Arc<dyn DecisionAudit> = Arc::new(DecisionsFile::new(folder.join(DECISIONS)));
        let running = Running {
            app: package.manifest().app_id().as_str().to_owned(),
            digest: package.digest().to_owned(),
            asks: package.manifest().desktop().clone(),
        };
        // A dynamic app's server runs before its page loads, and only when
        // this computer granted it for these bytes; one that may not, or
        // does not start, is said in the window in place of the page.
        let verdict = || {
            running.decide(
                policy.as_ref(),
                audit.as_ref(),
                grants.read().as_ref(),
                DesktopAction::RunLocalCode,
                DecisionCause::Started,
            )
        };
        let (server, page) = match package.manifest().server() {
            None => (None, Page::Files),
            Some(_) => match verdict() {
                Verdict::Denied => (None, Page::Failed(NOT_ALLOWED.into())),
                Verdict::Unrecorded => (None, Page::Failed(UNRECORDED.into())),
                Verdict::Allowed => {
                    match start_server(&package, &folder, APP_CLIENT, None, &ServerPorts::system())
                    {
                        Ok(server) => match server_policy(&server.origin()) {
                            Some(policy) => {
                                let page = Page::WithServer {
                                    policy,
                                    script: server_script(&server.origin(), server.token()),
                                };
                                (Some(server), page)
                            }
                            None => (
                                None,
                                Page::Failed(
                                    "this Nessa cannot let the app's page reach its server".into(),
                                ),
                            ),
                        },
                        Err(refusal) => (None, Page::Failed(refusal.to_string())),
                    }
                }
            },
        };
        let page = Arc::new(page);
        let running_program = server.is_some();
        let server = Arc::new(Mutex::new(server));
        let script = page_script(match page.as_ref() {
            Page::WithServer { script, .. } => Some(script.as_str()),
            _ => None,
        });

        let icon = package
            .manifest()
            .icon()
            .filter(|path| path.ends_with(".png"))
            .and_then(|path| package.asset(path))
            .map(<[u8]>::to_vec);
        // What the app has up on this computer, and what this computer
        // grants it: nothing until the grants file says so.
        let handle: Arc<OnceLock<AppHandle>> = Arc::default();
        let clicked: Arc<OnceLock<Arc<AppDesktop>>> = Arc::default();
        let center = notice_center(
            Arc::new(Clicked(clicked.clone())),
            package.manifest().app_id().as_str(),
            &folder,
        );
        let desktop = Arc::new(AppDesktop::start(
            running,
            policy,
            audit,
            center,
            Arc::new(AppTray {
                app: handle.clone(),
                title: package.manifest().app_id().as_str().to_owned(),
                icon: icon.clone(),
                clicked: clicked.clone(),
            }),
            Arc::new(Window(handle.clone())),
            Arc::new(SystemClock),
        ));
        let _ = clicked.set(desktop.clone());
        desktop.apply(grants.read());
        let ended = Arc::new(AtomicBool::new(false));
        watch_grants(
            grants,
            Arc::downgrade(&desktop),
            Ended {
                app: handle.clone(),
                ended: ended.clone(),
            },
            running_program.then(|| server.clone()),
        );
        let origin = origin();
        let entry = origin
            .join(package.manifest().entrypoint())
            .map_err(|error| format!("app entry: {error}"))?;
        let probe = std::env::var(PROBE).ok();

        let served = package.clone();
        let shown = page.clone();
        let asked = desktop.clone();
        let builder = Builder::<Wry>::default()
            .register_asynchronous_uri_scheme_protocol(
                SCHEME,
                move |_context, request, responder| {
                    if !is_desktop_call(&request) {
                        responder.respond(respond(&served, &shown, &request));
                        return;
                    }
                    // The system may take a while; the main thread never waits.
                    let desktop = asked.clone();
                    let policy = policy_of(&shown).to_owned();
                    let answered = std::thread::Builder::new()
                        .name("nessa-app-desktop".into())
                        .spawn(move || {
                            responder.respond(answer_call(&desktop, &request, &policy));
                        });
                    if let Err(error) = answered {
                        eprintln!("nessa-app-host: could not answer the page: {error}");
                    }
                },
            )
            .on_page_load(move |webview, payload| {
                if payload.event() != PageLoadEvent::Finished {
                    return;
                }
                if let Some(target) = &probe {
                    report_probe(webview, target);
                }
            });
        #[cfg(target_os = "macos")]
        let builder = {
            let title = title.clone();
            builder.menu(move |app| menu(app, &title))
        };
        let webview_data = folder.join("webview");
        builder
            .setup(move |app| {
                let _ = handle.set(app.handle().clone());
                if ended.load(Ordering::SeqCst) {
                    app.handle().exit(0);
                }
                #[cfg(unix)]
                quit_on_terminate(app.handle().clone());
                let allowed = origin.clone();
                let window = WebviewWindowBuilder::new(
                    app,
                    WINDOW,
                    WebviewUrl::CustomProtocol(entry.clone()),
                )
                .title(&title)
                .inner_size(900.0, 640.0)
                .min_inner_size(320.0, 240.0)
                .center()
                .incognito(true)
                .data_directory(webview_data.clone())
                .initialization_script_for_all_frames(NO_PEER_CONNECTIONS)
                .initialization_script(&script)
                .on_navigation(move |next| same_origin(next, &allowed))
                // `window.open` and target=_blank open nothing.
                .on_new_window(|_, _| NewWindowResponse::Deny);
                #[cfg(windows)]
                let window = window.additional_browser_args(BROWSER_ARGS);
                let window = match icon
                    .as_deref()
                    .and_then(|png| tauri::image::Image::from_bytes(png).ok())
                {
                    Some(image) => window.icon(image)?,
                    None => window,
                };
                window.build()?;
                Ok(())
            })
            .build(tauri::generate_context!("app-host/tauri.conf.json"))
            .map_err(|error| format!("could not start the app: {error}"))?
            .run(move |app, event| {
                // The server ends with the app: its stdin closes however
                // this process ends, and here it is also asked to stop. The
                // app's notices are taken back, and its tray item goes.
                if let RunEvent::Exit = event {
                    let _ = app.remove_tray_by_id(TRAY);
                    leave(&desktop);
                    drop(server.lock().map(|mut held| held.take()));
                }
            });
        Ok(())
    }

    /// The page's `window.nessaApp`, made before any of its own scripts run
    /// and frozen: a dynamic app's server and this launch's token, and the
    /// calls that ask this host for notices and the tray item. A call this
    /// computer does not grant is answered with why.
    pub(super) fn page_script(server: Option<&str>) -> String {
        let server = server.unwrap_or("{}");
        format!(
            r#"(() => {{
    const ask = (call) => fetch(location.origin + "{DESKTOP_PATH}?call=" + encodeURIComponent(JSON.stringify(call)), {{ method: "POST" }})
        .then((answer) => answer.json())
    const app = Object.assign({{}}, {server}, {{
        notify: (notice) => ask(Object.assign({{ call: "notify" }}, notice)),
        withdraw: (tag) => ask({{ call: "withdraw", tag }}),
        tray: Object.freeze({{
            set: (tray) => ask(Object.assign({{ call: "setTray" }}, tray)),
            clear: () => ask({{ call: "clearTray" }}),
        }}),
        granted: () => ask({{ call: "granted" }}),
    }})
    Object.defineProperty(window, "nessaApp", {{ value: Object.freeze(app), writable: false, configurable: false }})
}})()"#
        )
    }

    fn is_ours(request: &Request<Vec<u8>>) -> bool {
        let host = request.uri().host().unwrap_or_default();
        host == "localhost" || host == format!("{SCHEME}.localhost")
    }

    fn is_desktop_call(request: &Request<Vec<u8>>) -> bool {
        request.method() == Method::POST && request.uri().path() == DESKTOP_PATH && is_ours(request)
    }

    /// The page's call, answered by the app's desktop. The call rides in the
    /// query, so it reaches every engine whether or not it hands a custom
    /// scheme a request's body.
    fn answer_call(
        desktop: &AppDesktop,
        request: &Request<Vec<u8>>,
        policy: &str,
    ) -> Response<Vec<u8>> {
        let uri = request.uri().to_string();
        let answer = if uri.len() > nessa_app_package::MAX_CALL_BYTES * 3 + 256 {
            serde_json::json!({ "refused": "too_large" })
        } else {
            let call = Url::parse(&uri).ok().and_then(|url| {
                url.query_pairs()
                    .find(|(name, _)| name == "call")
                    .map(|(_, value)| value.into_owned())
            });
            match call.map(|call| parse_call(call.as_bytes())) {
                None => serde_json::json!({ "refused": "malformed" }),
                Some(Err(refusal)) => serde_json::json!({ "refused": refusal.as_str() }),
                Some(Ok(call)) => desktop.call(call),
            }
        };
        Response::builder()
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CACHE_CONTROL, "no-store")
            .header("content-security-policy", policy)
            .header("x-content-type-options", "nosniff")
            .body(answer.to_string().into_bytes())
            .unwrap_or_else(|_| Response::new(Vec::new()))
    }

    fn policy_of(page: &Page) -> &str {
        match page {
            Page::WithServer { policy, .. } => policy.as_str(),
            _ => APP_CONTENT_SECURITY_POLICY,
        }
    }

    /// Each decision, one JSON line appended to the launcher's
    /// `decisions.jsonl` and synced before it is acted on. Nessa keeps the
    /// file when the launcher goes.
    struct DecisionsFile {
        path: PathBuf,
        writing: Mutex<()>,
    }

    impl DecisionsFile {
        fn new(path: PathBuf) -> Self {
            Self {
                path,
                writing: Mutex::new(()),
            }
        }
    }

    impl DecisionAudit for DecisionsFile {
        fn record(&self, decision: &Decision) -> Result<(), String> {
            let recorded_at = nessa_timer::clock::wall_now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|since| since.as_secs());
            let mut line = serde_json::json!({
                "recordVersion": 1,
                "recordedAt": recorded_at,
                "app": decision.app,
                "digest": decision.digest,
                "action": decision.action.as_str(),
                "outcome": if decision.allowed { "allow" } else { "deny" },
                "cause": decision.cause.as_str(),
            })
            .to_string()
            .into_bytes();
            line.push(b'\n');
            let _writing = self
                .writing
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut options = std::fs::OpenOptions::new();
            options.append(true).create(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            options
                .open(&self.path)
                .and_then(|mut file| {
                    std::io::Write::write_all(&mut file, &line)?;
                    file.sync_data()
                })
                .map_err(|error| format!("{}: {error}", self.path.display()))
        }
    }

    /// The launcher's grants file, read whole up to [`MAX_GRANTS_BYTES`].
    struct GrantsFile(PathBuf);

    impl GrantsSource for GrantsFile {
        fn read(&self) -> Option<DesktopGrants> {
            let mut bytes = Vec::new();
            File::open(self.0.join(GRANTS))
                .and_then(|file| {
                    file.take(MAX_GRANTS_BYTES as u64 + 1)
                        .read_to_end(&mut bytes)
                })
                .ok()?;
            DesktopGrants::decode(&bytes)
        }
    }

    /// Read the grants for as long as the app runs, and apply each change:
    /// a switch turned off in Settings reaches the app at once. An app
    /// running its own program (`program`) ends once it may no longer: the
    /// program at once, the window when its event loop next runs.
    fn watch_grants(
        source: Arc<dyn GrantsSource>,
        desktop: std::sync::Weak<AppDesktop>,
        app: Ended,
        program: Option<Arc<Mutex<Option<RunningServer>>>>,
    ) {
        let watching = std::thread::Builder::new()
            .name("nessa-app-grants".into())
            .spawn(move || loop {
                nessa_timer::clock::os::sleep(GRANTS_EVERY);
                let Some(desktop) = desktop.upgrade() else {
                    return;
                };
                if !desktop.watch(source.as_ref(), program.is_some()) {
                    if let Some(program) = &program {
                        drop(program.lock().map(|mut held| held.take()));
                    }
                    app.end();
                    return;
                }
            });
        if let Err(error) = watching {
            eprintln!("nessa-app-host: grants are not watched: {error}");
        }
    }

    /// The app's end, asked for before or after its window's event loop
    /// exists: whichever of this and `setup` comes second ends it.
    struct Ended {
        app: Arc<OnceLock<AppHandle>>,
        ended: Arc<AtomicBool>,
    }

    impl Ended {
        fn end(&self) {
            self.ended.store(true, Ordering::SeqCst);
            if let Some(app) = self.app.get() {
                app.exit(0);
            }
        }
    }

    /// Take the app's notices back as it quits, waiting at most [`LEAVING`].
    fn leave(desktop: &Arc<AppDesktop>) {
        let (done, finished) = mpsc::channel();
        let leaving = desktop.clone();
        let spawned = std::thread::Builder::new()
            .name("nessa-app-leave".into())
            .spawn(move || {
                leaving.leave();
                let _ = done.send(());
            });
        if spawned.is_err() || finished.recv_timeout(LEAVING).is_err() {
            eprintln!("nessa-app-host: notices were not all taken back before quitting");
        }
    }

    /// Stop (SIGTERM) quits the way the app's own Quit does, so its notices
    /// are taken back before it ends.
    #[cfg(unix)]
    fn quit_on_terminate(app: AppHandle) {
        tauri::async_runtime::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            let Ok(mut terminate) = signal(SignalKind::terminate()) else {
                return;
            };
            terminate.recv().await;
            app.exit(0);
        });
    }

    /// The system's notifications, under the app's own name.
    #[cfg(target_os = "macos")]
    fn notice_center(
        opened: Arc<dyn NoticeOpened>,
        _title: &str,
        _folder: &Path,
    ) -> Arc<dyn NoticeCenter> {
        // The launcher is a bundle of its own, so notices show its name and
        // icon. A bare binary has none, and the framework would abort.
        match nessa_desktop_notices::UserNotificationCenter::for_bundle(opened) {
            Some(center) => Arc::new(center),
            None => Arc::new(nessa_desktop_notices::NoNoticeCenter),
        }
    }

    #[cfg(target_os = "linux")]
    fn notice_center(
        opened: Arc<dyn NoticeOpened>,
        title: &str,
        folder: &Path,
    ) -> Arc<dyn NoticeCenter> {
        let icon = folder.join("icon.png");
        let icon = if icon.is_file() {
            icon.to_string_lossy().into_owned()
        } else {
            String::new()
        };
        Arc::new(nessa_desktop_notices::FreedesktopNotices::session(
            title, &icon, opened,
        ))
    }

    /// Windows has no notice center Nessa can post to and take back yet.
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn notice_center(
        _opened: Arc<dyn NoticeOpened>,
        _title: &str,
        _folder: &Path,
    ) -> Arc<dyn NoticeCenter> {
        Arc::new(nessa_desktop_notices::NoNoticeCenter)
    }

    /// A click on one of the app's notices, handed to its desktop off the
    /// system's thread.
    struct Clicked(Arc<OnceLock<Arc<AppDesktop>>>);

    impl NoticeOpened for Clicked {
        fn opened(&self, target: &str) {
            let Some(desktop) = self.0.get().cloned() else {
                return;
            };
            let tag = target.to_owned();
            let _ = std::thread::Builder::new()
                .name("nessa-app-click".into())
                .spawn(move || desktop.notice_clicked(&tag));
        }
    }

    /// The app's window, brought forward with an event for its page.
    struct Window(Arc<OnceLock<AppHandle>>);

    impl AppPage for Window {
        fn deliver(&self, event: Value) {
            let Some(app) = self.0.get() else {
                return;
            };
            focus(app);
            if let Some(window) = app.get_webview_window(WINDOW) {
                let _ = window.eval(format!(
                    "window.dispatchEvent(new CustomEvent(\"nessaapp\", {{ detail: {event} }}))"
                ));
            }
        }
    }

    fn focus(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(WINDOW) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    /// The app's tray item: its icon, a first item that brings the window
    /// forward, then the app's own items, numbered by the menu they are in.
    struct AppTray {
        app: Arc<OnceLock<AppHandle>>,
        title: String,
        icon: Option<Vec<u8>>,
        clicked: Arc<OnceLock<Arc<AppDesktop>>>,
    }

    impl Tray for AppTray {
        fn show(&self, generation: u64, tooltip: &str, items: &[TrayItem]) -> Result<(), String> {
            use tauri::tray::TrayIconBuilder;
            let app = self.app.get().ok_or("the app has not started")?;
            let menu = tray_menu(app, &self.title, generation, items).map_err(|e| e.to_string())?;
            let tooltip = if tooltip.is_empty() {
                self.title.as_str()
            } else {
                tooltip
            };
            if let Some(tray) = app.tray_by_id(TRAY) {
                tray.set_menu(Some(menu)).map_err(|e| e.to_string())?;
                return tray.set_tooltip(Some(tooltip)).map_err(|e| e.to_string());
            }
            let clicked = self.clicked.clone();
            let mut builder = TrayIconBuilder::with_id(TRAY)
                .menu(&menu)
                .tooltip(tooltip)
                .on_menu_event(move |app, event| picked(app, &clicked, event.id().as_ref()));
            let image = self
                .icon
                .as_deref()
                .and_then(|png| tauri::image::Image::from_bytes(png).ok())
                .or_else(|| app.default_window_icon().cloned());
            if let Some(image) = image {
                builder = builder.icon(image);
            }
            builder.build(app).map(|_| ()).map_err(|e| e.to_string())
        }

        fn clear(&self) {
            if let Some(app) = self.app.get() {
                let _ = app.remove_tray_by_id(TRAY);
            }
        }
    }

    fn tray_menu(
        app: &AppHandle,
        title: &str,
        generation: u64,
        items: &[TrayItem],
    ) -> tauri::Result<tauri::menu::Menu<Wry>> {
        use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
        let menu = Menu::new(app)?;
        menu.append(&MenuItem::with_id(
            app,
            TRAY_OPEN,
            format!("Open {title}"),
            true,
            None::<&str>,
        )?)?;
        if !items.is_empty() {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        for item in items {
            menu.append(&MenuItem::with_id(
                app,
                format!("{generation}:{}", item.id()),
                item.label(),
                true,
                None::<&str>,
            )?)?;
        }
        Ok(menu)
    }

    /// A pick from the tray menu, on the main thread: the window comes
    /// forward from here, and the app's own items go to its desktop on
    /// another thread, since the main thread never takes its lock.
    fn picked(app: &AppHandle, clicked: &OnceLock<Arc<AppDesktop>>, id: &str) {
        if id == TRAY_OPEN {
            focus(app);
            return;
        }
        let Some((generation, item)) = id.split_once(':') else {
            return;
        };
        let (Ok(generation), Some(desktop)) = (generation.parse::<u64>(), clicked.get().cloned())
        else {
            return;
        };
        let item = item.to_owned();
        let _ = std::thread::Builder::new()
            .name("nessa-app-tray".into())
            .spawn(move || desktop.tray_picked(generation, &item));
    }

    struct SystemClock;

    impl Clock for SystemClock {
        fn now(&self) -> Instant {
            nessa_timer::clock::os::now()
        }
    }

    /// What the window shows.
    enum Page {
        /// A static app's files.
        Files,
        /// A dynamic app's files, which may reach its server and nothing else.
        WithServer { policy: String, script: String },
        /// Why a dynamic app's server did not start.
        Failed(String),
    }

    /// The app's policy, with its server the one more place it may connect.
    pub(super) fn server_policy(origin: &str) -> Option<String> {
        const CONNECT: &str = "connect-src 'self' nessa-app:;";
        APP_CONTENT_SECURITY_POLICY.contains(CONNECT).then(|| {
            APP_CONTENT_SECURITY_POLICY
                .replace(CONNECT, &format!("connect-src 'self' nessa-app: {origin};"))
        })
    }

    /// The page's server's address and this launch's token, as `nessaApp`
    /// holds them (`page_script`); they cannot be changed afterwards.
    pub(super) fn server_script(origin: &str, token: &str) -> String {
        serde_json::json!({ "server": origin, "token": token }).to_string()
    }

    /// The window's page when a dynamic app's server did not start.
    fn failure_page(title: &str, words: &str) -> Vec<u8> {
        let escape = |text: &str| {
            text.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>{title}</title>\
             <style>:root{{color-scheme:light dark;font:14px/1.5 system-ui,sans-serif}}\
             body{{margin:0;padding:32px;max-width:560px}}h1{{font-size:18px;margin:0 0 8px}}\
             pre{{white-space:pre-wrap;color:GrayText;font-size:12px}}</style>\
             <h1>{title} could not start</h1><pre>{words}</pre></html>",
            title = escape(title),
            words = escape(words),
        )
        .into_bytes()
    }

    /// The launcher's folder: named with `--app`, or, in a macOS bundle, its
    /// own `Contents/Resources/nessa-app`.
    fn launcher_folder() -> Result<PathBuf, String> {
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--app" {
                return args
                    .next()
                    .map(PathBuf::from)
                    .ok_or_else(|| "--app names no folder".to_owned());
            }
        }
        let executable = std::env::current_exe().map_err(|error| format!("own path: {error}"))?;
        executable
            .parent()
            .and_then(Path::parent)
            .map(|contents| contents.join("Resources").join("nessa-app"))
            .filter(|folder| folder.join(LAUNCHER_RECORD).is_file())
            .ok_or_else(|| "no app to open: pass --app <folder>".to_owned())
    }

    fn read_package(folder: &Path) -> Result<VerifiedPackage, String> {
        let file = File::open(folder.join(LAUNCHER_RECORD))
            .map_err(|error| format!("read the app: {error}"))?;
        let mut bytes = Vec::new();
        file.take(MAX_LAUNCHER_RECORD_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("read the app: {error}"))?;
        read_launcher_record(&bytes)
            .map_err(|refusal| format!("the app does not verify: {refusal:?}"))
    }

    /// Hold the running lock, writing this process's id beside it. None when
    /// another process holds it: the app is already open. The id is written
    /// whole and swapped in, so Stop never reads half of it.
    fn hold_running(folder: &Path) -> Result<Option<File>, String> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(RUNNING_LOCK))
            .map_err(|error| format!("running lock: {error}"))?;
        for _ in 0..LOCK_TRIES {
            match FileExt::try_lock_exclusive(&lock) {
                Ok(()) => {
                    let id = std::process::id();
                    let written = folder.join(format!(".{RUNNING_PID}.{id}"));
                    File::create(&written)
                        .and_then(|mut pid| write!(pid, "{id}"))
                        .and_then(|()| std::fs::rename(&written, folder.join(RUNNING_PID)))
                        .map_err(|error| format!("running pid: {error}"))?;
                    return Ok(Some(lock));
                }
                Err(error) if error.kind() == fs2::lock_contended_error().kind() => {
                    nessa_timer::clock::os::sleep(LOCK_WAIT)
                }
                Err(error) => return Err(format!("running lock: {error}")),
            }
        }
        Ok(None)
    }

    /// The origin the app's files are served from. WebView2 reaches a custom
    /// scheme only as `http://<scheme>.localhost`.
    fn origin() -> Url {
        let origin = if cfg!(windows) {
            format!("http://{SCHEME}.localhost/")
        } else {
            format!("{SCHEME}://localhost/")
        };
        Url::parse(&origin).expect("a fixed origin parses")
    }

    fn same_origin(next: &Url, origin: &Url) -> bool {
        next.scheme() == origin.scheme()
            && next.host_str() == origin.host_str()
            && next.port() == origin.port()
            && next.username().is_empty()
            && next.password().is_none()
    }

    /// The package's file at the request's path, under the app's policy, or
    /// nothing.
    fn respond(
        package: &VerifiedPackage,
        page: &Page,
        request: &Request<Vec<u8>>,
    ) -> Response<Vec<u8>> {
        let uri = request.uri();
        let path = uri.path().strip_prefix('/').unwrap_or_default();
        let path = if path.is_empty() {
            package.manifest().entrypoint()
        } else {
            path
        };
        let ours = is_ours(request);
        let policy = policy_of(page);
        let failed = match page {
            Page::Failed(words) if path == package.manifest().entrypoint() => {
                Some(failure_page(package.manifest().app_id().as_str(), words))
            }
            _ => None,
        };
        let bytes = match failed {
            Some(bytes) => Some(bytes),
            None => package.asset(path).map(<[u8]>::to_vec),
        };
        match bytes.filter(|_| ours && request.method() == Method::GET) {
            Some(bytes) => Response::builder()
                .header(header::CONTENT_TYPE, content_type(path))
                .header(header::CACHE_CONTROL, "no-store")
                .header("content-security-policy", policy)
                .header("x-content-type-options", "nosniff")
                .body(bytes),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("content-security-policy", policy)
                .body(Vec::new()),
        }
        .unwrap_or_else(|_| Response::new(Vec::new()))
    }

    fn report_probe(webview: &tauri::Webview<Wry>, target: &str) {
        let Ok(target) = serde_json::to_string(target) else {
            return;
        };
        let script = format!(
            r#"(() => {{
                let reached = false
                try {{
                    const request = new XMLHttpRequest()
                    request.open("GET", {target}, false)
                    request.send()
                    reached = true
                }} catch (_) {{}}
                let own = false
                try {{
                    const request = new XMLHttpRequest()
                    request.open("GET", location.href, false)
                    request.send()
                    own = request.status === 200
                }} catch (_) {{}}
                const image = new Image()
                image.src = {target} + "?image"
                const rtc = typeof RTCPeerConnection !== "undefined"
                    || typeof webkitRTCPeerConnection !== "undefined"
                let opened = null
                try {{ opened = window.open({target}) }} catch (_) {{}}
                const heading = document.querySelector("h1")
                const ask = (call) => {{
                    try {{
                        const request = new XMLHttpRequest()
                        request.open("POST", location.origin + "{DESKTOP_PATH}?call=" + encodeURIComponent(JSON.stringify(call)), false)
                        request.send()
                        return JSON.parse(request.responseText)
                    }} catch (_) {{ return null }}
                }}
                const api = !!window.nessaApp && typeof window.nessaApp.notify === "function"
                    && typeof window.nessaApp.tray.set === "function"
                const granted = ask({{ call: "granted" }})
                const notify = ask({{ call: "notify", tag: "probe", title: "Probe" }})
                return {{ title: document.title, heading: heading && heading.textContent, reached, own, rtc, opened: !!opened, api, granted, notify }}
            }})()"#
        );
        let app = webview.app_handle().clone();
        let Some(window) = app.get_webview_window(WINDOW) else {
            return;
        };
        let reported = window.eval_with_callback(&script, move |value| {
            println!("nessa-app-host probe: {value}");
            app.exit(0);
        });
        if reported.is_err() {
            webview.app_handle().exit(1);
        }
    }

    #[cfg(target_os = "macos")]
    fn menu(app: &tauri::AppHandle, title: &str) -> tauri::Result<tauri::menu::Menu<Wry>> {
        use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
        let quit = format!("Quit {title}");
        let hide = format!("Hide {title}");
        Menu::with_items(
            app,
            &[
                &Submenu::with_items(
                    app,
                    title,
                    true,
                    &[
                        &PredefinedMenuItem::hide(app, Some(&hide))?,
                        &PredefinedMenuItem::hide_others(app, None)?,
                        &PredefinedMenuItem::show_all(app, None)?,
                        &PredefinedMenuItem::separator(app)?,
                        &PredefinedMenuItem::quit(app, Some(&quit))?,
                    ],
                )?,
                &Submenu::with_items(
                    app,
                    "Edit",
                    true,
                    &[
                        &PredefinedMenuItem::undo(app, None)?,
                        &PredefinedMenuItem::redo(app, None)?,
                        &PredefinedMenuItem::separator(app)?,
                        &PredefinedMenuItem::cut(app, None)?,
                        &PredefinedMenuItem::copy(app, None)?,
                        &PredefinedMenuItem::paste(app, None)?,
                        &PredefinedMenuItem::select_all(app, None)?,
                    ],
                )?,
                &Submenu::with_items(
                    app,
                    "Window",
                    true,
                    &[
                        &PredefinedMenuItem::minimize(app, None)?,
                        &PredefinedMenuItem::close_window(app, None)?,
                    ],
                )?,
            ],
        )
    }
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::host::{server_policy, server_script};

    #[test]
    fn a_dynamic_page_may_reach_its_own_server_and_nothing_else() {
        let policy = server_policy("http://127.0.0.1:4100").expect("the policy names connect-src");
        let connect = policy
            .split(';')
            .find(|directive| directive.trim().starts_with("connect-src"))
            .unwrap();
        assert_eq!(
            connect.trim(),
            "connect-src 'self' nessa-app: http://127.0.0.1:4100"
        );
        let script = server_script("http://127.0.0.1:4100", "t\"</script>");
        assert!(script.contains(r#""token":"t\"</script>""#), "{script}");
    }
}
