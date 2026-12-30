#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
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
    use tauri::webview::NewWindowResponse;
    #[cfg(debug_assertions)]
    use tauri::webview::PageLoadEvent;
    use tauri::{
        AppHandle, Builder, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, Wry,
    };

    use crate::desktop::{
        AppDesktop, Clock, Decision, DecisionAudit, DecisionCause, GrantsSource, Page as AppPage,
        Running, Tray, Verdict,
    };

    const SCHEME: &str = "nessa-app";
    const NOT_ALLOWED: &str = "This computer has not allowed this app to run its own program. Turn on “Run programs on this computer” for it in Settings › Plugins.";
    const UNRECORDED: &str = "This computer could not keep its record of letting this app run its own program, so it did not run it.";
    const DESKTOP_PATH: &str = "/.nessa/desktop";
    const TRAY: &str = "app";
    const TRAY_OPEN: &str = "open";
    const GRANTS_EVERY: Duration = Duration::from_millis(250);
    const LEAVING: Duration = Duration::from_secs(2);

    const APP_CLIENT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app-client.mjs"));
    const WINDOW: &str = "app";

    const DESKTOP_CALL_WORKERS: usize = 4;
    const DESKTOP_CALL_QUEUE: usize = 32;

    #[cfg(debug_assertions)]
    const PROBE: &str = "NESSA_APP_HOST_PROBE";

    const LOCK_TRIES: u32 = 40;
    const LOCK_WAIT: Duration = Duration::from_millis(25);

    const NO_PEER_CONNECTIONS: &str = r#"(() => {
        for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel",
            "RTCSessionDescription", "RTCIceCandidate", "RTCRtpSender", "RTCRtpReceiver"]) {
            try { delete window[name] } catch (_) {}
            try {
                Object.defineProperty(window, name, { value: undefined, writable: false, configurable: false })
            } catch (_) {}
        }
    })()"#;

    #[cfg(windows)]
    const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
        --force-webrtc-ip-handling-policy=disable_non_proxied_udp \
        --webrtc-ip-handling-policy=disable_non_proxied_udp --dns-prefetch-disable";

    pub fn run() -> Result<(), String> {
        let folder = launcher_folder()?;
        let package = Arc::new(read_package(&folder)?);
        let Some(_running) = hold_running(&folder)? else {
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
        #[cfg(debug_assertions)]
        let probe = std::env::var(PROBE).ok();

        let served = package.clone();
        let shown = page.clone();
        let asked = desktop.clone();
        let call_pool = DesktopCallPool::new(
            DESKTOP_CALL_WORKERS,
            DESKTOP_CALL_QUEUE,
            |call: DesktopCall| {
                let response = answer_call(&call.desktop, &call.request, &call.policy);
                call.responder.respond(response);
            },
        );
        let builder = Builder::<Wry>::default().register_asynchronous_uri_scheme_protocol(
            SCHEME,
            move |_context, request, responder| {
                if !is_desktop_call(&request) {
                    responder.respond(respond(&served, &shown, &request));
                    return;
                }
                let call = DesktopCall {
                    desktop: asked.clone(),
                    request,
                    policy: policy_of(&shown).to_owned(),
                    responder,
                };
                if let Err(rejected) = call_pool.try_submit(call) {
                    eprintln!("nessa-app-host: desktop call pool saturated; returning 503");
                    rejected
                        .responder
                        .respond(service_unavailable(&rejected.policy));
                }
            },
        );
        #[cfg(debug_assertions)]
        let builder = builder.on_page_load(move |webview, payload| {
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
                if let RunEvent::Exit = event {
                    let _ = app.remove_tray_by_id(TRAY);
                    leave(&desktop);
                    drop(server.lock().map(|mut held| held.take()));
                }
            });
        Ok(())
    }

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

    pub(super) fn service_unavailable(policy: &str) -> Response<Vec<u8>> {
        Response::builder()
            .status(StatusCode::SERVICE_UNAVAILABLE)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CACHE_CONTROL, "no-store")
            .header("content-security-policy", policy)
            .header("x-content-type-options", "nosniff")
            .body(
                serde_json::json!({ "refused": "busy" })
                    .to_string()
                    .into_bytes(),
            )
            .unwrap_or_else(|_| {
                let mut fallback = Response::new(Vec::new());
                *fallback.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
                fallback
            })
    }

    struct DesktopCall {
        desktop: Arc<AppDesktop>,
        request: Request<Vec<u8>>,
        policy: String,
        responder: tauri::UriSchemeResponder,
    }

    pub(super) struct DesktopCallPool<J> {
        sender: Option<mpsc::SyncSender<J>>,
    }

    impl<J: Send + 'static> DesktopCallPool<J> {
        pub(super) fn new<F>(workers: usize, queue: usize, handle: F) -> Self
        where
            F: Fn(J) + Send + Sync + 'static,
        {
            Self::with_spawner(workers, queue, handle, |index, task| {
                std::thread::Builder::new()
                    .name(format!("nessa-app-desktop-{index}"))
                    .spawn(task)
                    .map(|_| ())
            })
        }

        pub(super) fn with_spawner<F, S>(
            workers: usize,
            queue: usize,
            handle: F,
            mut spawn: S,
        ) -> Self
        where
            F: Fn(J) + Send + Sync + 'static,
            S: FnMut(usize, Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
        {
            let (sender, receiver) = mpsc::sync_channel::<J>(queue);
            let receiver = Arc::new(Mutex::new(receiver));
            let handle = Arc::new(handle);
            let mut spawned = 0usize;
            for index in 0..workers {
                let rx = Arc::clone(&receiver);
                let run = Arc::clone(&handle);
                let outcome = spawn(
                    index,
                    Box::new(move || loop {
                        let next = rx
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .recv();
                        match next {
                            Ok(job) => run(job),
                            Err(_) => break,
                        }
                    }),
                );
                match outcome {
                    Ok(()) => spawned += 1,
                    Err(error) => {
                        eprintln!("nessa-app-host: could not start desktop worker {index}: {error}")
                    }
                }
            }
            Self {
                sender: (spawned > 0).then_some(sender),
            }
        }

        pub(super) fn try_submit(&self, job: J) -> Result<(), J> {
            let Some(sender) = &self.sender else {
                return Err(job);
            };
            match sender.try_send(job) {
                Ok(()) => Ok(()),
                Err(mpsc::TrySendError::Full(job) | mpsc::TrySendError::Disconnected(job)) => {
                    Err(job)
                }
            }
        }
    }

    fn policy_of(page: &Page) -> &str {
        match page {
            Page::WithServer { policy, .. } => policy.as_str(),
            _ => APP_CONTENT_SECURITY_POLICY,
        }
    }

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

    #[cfg(target_os = "macos")]
    fn notice_center(
        opened: Arc<dyn NoticeOpened>,
        _title: &str,
        _folder: &Path,
    ) -> Arc<dyn NoticeCenter> {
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

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn notice_center(
        _opened: Arc<dyn NoticeOpened>,
        _title: &str,
        _folder: &Path,
    ) -> Arc<dyn NoticeCenter> {
        Arc::new(nessa_desktop_notices::NoNoticeCenter)
    }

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

    enum Page {
        Files,
        WithServer { policy: String, script: String },
        Failed(String),
    }

    pub(super) fn server_policy(origin: &str) -> Option<String> {
        const CONNECT: &str = "connect-src 'self' nessa-app:;";
        APP_CONTENT_SECURITY_POLICY.contains(CONNECT).then(|| {
            APP_CONTENT_SECURITY_POLICY
                .replace(CONNECT, &format!("connect-src 'self' nessa-app: {origin};"))
        })
    }

    pub(super) fn server_script(origin: &str, token: &str) -> String {
        serde_json::json!({ "server": origin, "token": token }).to_string()
    }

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
        let is_failed = failed.is_some();
        let bytes = match failed {
            Some(bytes) => Some(bytes),
            None => package.asset(path).map(<[u8]>::to_vec),
        };
        let mime = content_type(path);
        match bytes.filter(|_| ours && request.method() == Method::GET) {
            Some(bytes) => {
                let response_policy = if !is_failed && mime.starts_with("text/html") {
                    nessa_app_package::content_security_policy_for_html(policy, &bytes)
                } else {
                    policy.to_owned()
                };
                Response::builder()
                    .header(header::CONTENT_TYPE, mime)
                    .header(header::CACHE_CONTROL, "no-store")
                    .header("content-security-policy", response_policy)
                    .header("x-content-type-options", "nosniff")
                    .body(bytes)
            }
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("content-security-policy", policy)
                .body(Vec::new()),
        }
        .unwrap_or_else(|_| Response::new(Vec::new()))
    }

    #[cfg(debug_assertions)]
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
    use super::host::{server_policy, server_script, service_unavailable, DesktopCallPool};
    use std::sync::{Arc, Barrier};
    use tauri::http::StatusCode;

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

    #[test]
    fn desktop_call_pool_returns_rejected_job_on_saturation() {
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let e = Arc::clone(&entered);
        let r = Arc::clone(&release);
        let pool = DesktopCallPool::new(1, 1, move |job: usize| {
            if job == 1 {
                e.wait();
                r.wait();
            }
        });

        assert_eq!(pool.try_submit(1), Ok(()));
        entered.wait();
        assert_eq!(pool.try_submit(2), Ok(()));
        assert_eq!(pool.try_submit(3), Err(3));

        release.wait();
    }

    #[test]
    fn desktop_call_pool_rejects_when_no_worker_threads_can_spawn() {
        let pool = DesktopCallPool::with_spawner(
            2,
            4,
            |_job: usize| {},
            |_index, _task| Err(std::io::Error::other("spawn failed")),
        );
        assert_eq!(pool.try_submit(42), Err(42));
    }

    #[test]
    fn service_unavailable_returns_503_json_with_policy() {
        let response = service_unavailable("default-src 'none'");
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response
                .headers()
                .get("content-security-policy")
                .and_then(|value| value.to_str().ok()),
            Some("default-src 'none'")
        );
        let body: serde_json::Value = serde_json::from_slice(response.body()).unwrap();
        assert_eq!(body, serde_json::json!({ "refused": "busy" }));
    }
}
