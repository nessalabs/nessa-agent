use std::{
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, LazyLock, Mutex,
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;
use url::Url;

use crate::{desktop_window, panel};

const RETURN_JSON: &str = include_str!("../../protocol/defaults/hosted-sign-in-return.json");
const WAIT: Duration = Duration::from_secs(10 * 60);
const POLL: Duration = Duration::from_millis(20);
const REBIND_WAIT: Duration = Duration::from_millis(500);
const ANSWER_READ_TIMEOUT: Duration = Duration::from_secs(5);
const ANSWER_READ_SLICE: Duration = Duration::from_millis(50);
const ANSWER_DRAIN_TIMEOUT: Duration = Duration::from_millis(100);
const ANSWER_LINE_LIMIT: usize = 8192;
const ANSWER_HEADER_LIMIT: usize = 16 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_BODY_LIMIT: usize = 4096;
const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem;color:#ddd;background:#111\">\
<p>You are signed in. You can close this tab and go back to Nessa.</p>";

const NOT_SIGNED_IN: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem;color:#ddd;background:#111\">\
<p>You were not signed in. Go back to Nessa to see why.</p>";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReturnErrors {
    port_in_use: String,
    cancelled: String,
    timed_out: String,
    not_listening: String,
    unavailable: String,
    untrusted_caller: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReturnDefaults {
    loopback_host: String,
    loopback_port: u16,
    callback_path: String,
    errors: ReturnErrors,
}

static DEFAULTS: LazyLock<ReturnDefaults> = LazyLock::new(|| {
    serde_json::from_str(RETURN_JSON).expect("bundled hosted-sign-in-return.json must parse")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HostedSignInListener {
    pub id: u64,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedirectProbeAnswer {
    pub status: u16,
    pub location: Option<String>,
    pub content_type: Option<String>,
    pub body: Option<String>,
}

struct ActiveWait {
    id: u64,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct ListenerSlot {
    next_id: u64,
    pending: Option<(u64, TcpListener)>,
    waiting: Option<ActiveWait>,
}

struct ListenerState {
    slot: Mutex<ListenerSlot>,
    released: Condvar,
}

struct WaitGuard<'a> {
    state: &'a ListenerState,
    id: u64,
    listener: Option<TcpListener>,
}

impl Drop for WaitGuard<'_> {
    fn drop(&mut self) {
        drop(self.listener.take());
        self.state.release_wait(self.id);
    }
}

impl ListenerState {
    fn new() -> Self {
        Self {
            slot: Mutex::new(ListenerSlot::default()),
            released: Condvar::new(),
        }
    }

    fn listen(&self) -> Result<HostedSignInListener, String> {
        self.listen_on(DEFAULTS.loopback_port)
    }

    fn listen_on(&self, port: u16) -> Result<HostedSignInListener, String> {
        let mut slot = self
            .slot
            .lock()
            .map_err(|_| DEFAULTS.errors.unavailable.clone())?;
        let deadline = nessa_timer::clock::os::now() + REBIND_WAIT;
        while let Some(active) = slot.waiting.as_ref() {
            active.cancelled.store(true, Ordering::Release);
            let Some(remaining) = deadline.checked_duration_since(nessa_timer::clock::os::now())
            else {
                break;
            };
            let (guard, timeout) = self
                .released
                .wait_timeout(slot, remaining)
                .map_err(|_| DEFAULTS.errors.unavailable.clone())?;
            slot = guard;
            if timeout.timed_out() {
                break;
            }
        }
        slot.pending = None;
        let listener =
            TcpListener::bind((DEFAULTS.loopback_host.as_str(), port)).map_err(|error| {
                if error.kind() == ErrorKind::AddrInUse {
                    DEFAULTS.errors.port_in_use.clone()
                } else {
                    error.to_string()
                }
            })?;
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let bound_port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        slot.next_id += 1;
        let id = slot.next_id;
        slot.pending = Some((id, listener));
        Ok(HostedSignInListener {
            id,
            port: bound_port,
        })
    }

    fn take_for_wait(&self, id: u64) -> Result<(TcpListener, u16, Arc<AtomicBool>), String> {
        let mut slot = self
            .slot
            .lock()
            .map_err(|_| DEFAULTS.errors.unavailable.clone())?;
        let listener = match slot.pending.take() {
            Some((pending_id, listener)) if pending_id == id => listener,
            other => {
                slot.pending = other;
                return Err(DEFAULTS.errors.not_listening.clone());
            }
        };
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let cancelled = Arc::new(AtomicBool::new(false));
        slot.waiting = Some(ActiveWait {
            id,
            cancelled: Arc::clone(&cancelled),
        });
        Ok((listener, port, cancelled))
    }

    fn release_wait(&self, id: u64) {
        if let Ok(mut slot) = self.slot.lock() {
            if slot.waiting.as_ref().is_some_and(|active| active.id == id) {
                slot.waiting = None;
                self.released.notify_all();
            }
        }
    }

    fn cancel(&self, id: u64) -> Result<(), String> {
        let mut slot = self
            .slot
            .lock()
            .map_err(|_| DEFAULTS.errors.unavailable.clone())?;
        if slot
            .pending
            .as_ref()
            .is_some_and(|(pending_id, _)| *pending_id == id)
        {
            slot.pending = None;
        }
        if let Some(active) = slot.waiting.as_ref() {
            if active.id == id {
                active.cancelled.store(true, Ordering::Release);
            }
        }
        Ok(())
    }

    fn wait_for(&self, id: u64, expected_state: &str, deadline: Instant) -> Result<String, String> {
        self.wait_with(id, |listener, port, cancelled| {
            wait(listener, port, expected_state, cancelled, deadline)
        })
    }

    fn wait_with<F>(&self, id: u64, run: F) -> Result<String, String>
    where
        F: FnOnce(&TcpListener, u16, &AtomicBool) -> Result<String, String>,
    {
        let (listener, port, cancelled) = self.take_for_wait(id)?;
        let guard = WaitGuard {
            state: self,
            id,
            listener: Some(listener),
        };
        let active_listener = guard
            .listener
            .as_ref()
            .ok_or_else(|| DEFAULTS.errors.unavailable.clone())?;
        run(active_listener, port, &cancelled)
    }
}

fn state() -> &'static ListenerState {
    static STATE: LazyLock<ListenerState> = LazyLock::new(ListenerState::new);
    &STATE
}

fn answered_with_code(path: &str) -> bool {
    path.split_once('?').is_some_and(|(_, query)| {
        query
            .split('&')
            .any(|pair| pair.starts_with("code=") && pair.len() > 5)
    })
}

fn callback_state(path: &str) -> Option<String> {
    let (_, query) = path.split_once('?')?;
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
}

fn admit(label: &str) -> Result<(), String> {
    if label == panel::MAIN_WINDOW || label == desktop_window::DESKTOP_WINDOW {
        Ok(())
    } else {
        Err(DEFAULTS.errors.untrusted_caller.clone())
    }
}

fn allowed_probe_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    match url.scheme() {
        "https" => Some(url),
        "http" => {
            matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")).then_some(url)
        }
        _ => None,
    }
}

pub type RedirectProbeFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Option<RedirectProbeAnswer>> + Send + 'a>>;

pub trait RedirectProbe: Send + Sync {
    fn probe<'a>(&'a self, url: Url) -> RedirectProbeFuture<'a>;
}

pub struct ReqwestRedirectProbe {
    client: Option<reqwest::Client>,
}

impl ReqwestRedirectProbe {
    pub fn new() -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .timeout(PROBE_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("Nessa")
            .build()
            .ok();
        Self { client }
    }
}

impl Default for ReqwestRedirectProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl RedirectProbe for ReqwestRedirectProbe {
    fn probe<'a>(&'a self, url: Url) -> RedirectProbeFuture<'a> {
        Box::pin(async move {
            let client = self.client.as_ref()?;
            let mut response = client.get(url).send().await.ok()?;
            let status = response.status().as_u16();
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let body = if status == 400 {
                let mut bytes = Vec::new();
                while bytes.len() < PROBE_BODY_LIMIT {
                    match response.chunk().await {
                        Ok(Some(chunk)) => {
                            let take = (PROBE_BODY_LIMIT - bytes.len()).min(chunk.len());
                            bytes.extend_from_slice(&chunk[..take]);
                        }
                        Ok(None) => break,
                        Err(_) => return None,
                    }
                }
                Some(String::from_utf8_lossy(&bytes).into_owned())
            } else {
                None
            };
            Some(RedirectProbeAnswer {
                status,
                location,
                content_type,
                body,
            })
        })
    }
}

pub fn default_redirect_probe() -> Arc<dyn RedirectProbe> {
    Arc::new(ReqwestRedirectProbe::new())
}

async fn probe_redirect_with(probe: &dyn RedirectProbe, raw: &str) -> Option<RedirectProbeAnswer> {
    let url = allowed_probe_url(raw)?;
    probe.probe(url).await
}

#[tauri::command]
pub async fn hosted_sign_in_listen(window: WebviewWindow) -> Result<HostedSignInListener, String> {
    admit(window.label())?;
    tauri::async_runtime::spawn_blocking(move || state().listen())
        .await
        .map_err(|_| DEFAULTS.errors.unavailable.clone())?
}

#[tauri::command]
pub async fn hosted_sign_in_wait(
    window: WebviewWindow,
    id: u64,
    state: String,
) -> Result<String, String> {
    admit(window.label())?;
    tauri::async_runtime::spawn_blocking(move || {
        self::state().wait_for(id, &state, nessa_timer::clock::os::now() + WAIT)
    })
    .await
    .map_err(|_| DEFAULTS.errors.unavailable.clone())?
}

#[tauri::command]
pub fn hosted_sign_in_cancel(window: WebviewWindow, id: u64) -> Result<(), String> {
    admit(window.label())?;
    state().cancel(id)
}

#[tauri::command]
pub async fn hosted_sign_in_probe_redirect(
    window: WebviewWindow,
    probe: tauri::State<'_, Arc<dyn RedirectProbe>>,
    url: String,
) -> Result<Option<RedirectProbeAnswer>, String> {
    admit(window.label())?;
    Ok(probe_redirect_with(probe.inner().as_ref(), &url).await)
}

fn wait(
    listener: &TcpListener,
    port: u16,
    expected_state: &str,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<String, String> {
    while nessa_timer::clock::os::now() < deadline {
        if cancelled.load(Ordering::Acquire) {
            return Err(DEFAULTS.errors.cancelled.clone());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(path) = answer(stream, expected_state, cancelled, deadline) {
                    return Ok(format!("http://{}:{port}{path}", DEFAULTS.loopback_host));
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                nessa_timer::clock::os::sleep(POLL)
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err(DEFAULTS.errors.timed_out.clone())
}

fn read_request_line(
    stream: &mut TcpStream,
    cancelled: &AtomicBool,
    outer_deadline: Instant,
) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(ANSWER_READ_SLICE)).ok()?;
    let deadline = (nessa_timer::clock::os::now() + ANSWER_READ_TIMEOUT).min(outer_deadline);
    let mut bytes = Vec::new();
    let mut byte = [0u8; 1];
    while bytes.len() < ANSWER_LINE_LIMIT && nessa_timer::clock::os::now() < deadline {
        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                bytes.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(_) => return None,
        }
    }
    if !bytes.ends_with(b"\n") {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn drain_request_headers(stream: &mut TcpStream, cancelled: &AtomicBool, outer_deadline: Instant) {
    let deadline = (nessa_timer::clock::os::now() + ANSWER_DRAIN_TIMEOUT).min(outer_deadline);
    let mut drained = 0usize;
    let mut at_line_start = true;
    let mut seen_cr = false;
    let mut byte = [0u8; 1];
    while drained < ANSWER_HEADER_LIMIT && nessa_timer::clock::os::now() < deadline {
        if cancelled.load(Ordering::Acquire) {
            return;
        }
        match stream.read(&mut byte) {
            Ok(0) => return,
            Ok(_) => {
                drained += 1;
                match byte[0] {
                    b'\n' => {
                        if at_line_start {
                            return;
                        }
                        at_line_start = true;
                        seen_cr = false;
                    }
                    b'\r' if at_line_start && !seen_cr => {
                        seen_cr = true;
                    }
                    _ => {
                        at_line_start = false;
                        seen_cr = false;
                    }
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return,
        }
    }
}

fn answer(
    mut stream: TcpStream,
    expected_state: &str,
    cancelled: &AtomicBool,
    outer_deadline: Instant,
) -> Option<String> {
    let line = read_request_line(&mut stream, cancelled, outer_deadline)?;
    drain_request_headers(&mut stream, cancelled, outer_deadline);
    let path = callback_path(&line);
    let matches_state = path
        .as_deref()
        .is_some_and(|candidate| callback_state(candidate).as_deref() == Some(expected_state));
    let (status, body) = if matches_state && path.as_deref().is_some_and(answered_with_code) {
        ("200 OK", PAGE)
    } else if path.is_some() {
        ("200 OK", NOT_SIGNED_IN)
    } else {
        ("404 Not Found", "")
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    matches_state.then_some(path).flatten()
}

fn callback_path(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let path = parts.next()?;
    let expected = DEFAULTS.callback_path.as_str();
    let with_query = path
        .strip_prefix(expected)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('?'));
    with_query.then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_callback_is_taken() {
        assert_eq!(
            callback_path("GET /callback?code=a&state=b HTTP/1.1\r\n").as_deref(),
            Some("/callback?code=a&state=b")
        );
        assert_eq!(callback_path("GET /favicon.ico HTTP/1.1"), None);
        assert_eq!(callback_path("POST /callback HTTP/1.1"), None);
        assert_eq!(callback_path("GET /callbackx HTTP/1.1"), None);
        assert!(answered_with_code("/callback?code=a&state=b"));
        assert!(!answered_with_code("/callback?error=access_denied&state=b"));
        assert!(!answered_with_code("/callback?code=&state=b"));
    }

    #[test]
    fn the_answer_on_the_port_is_returned() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream
                .write_all(b"GET /callback?code=c&state=s HTTP/1.1\r\nHost: x\r\n\r\n")
                .unwrap();
            let mut reply = String::new();
            let _ = std::io::Read::read_to_string(&mut stream, &mut reply);
            reply
        });
        let cancelled = AtomicBool::new(false);
        let got = wait(
            &listener,
            port,
            "s",
            &cancelled,
            nessa_timer::clock::os::now() + Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            got,
            format!("http://127.0.0.1:{port}/callback?code=c&state=s")
        );
        assert!(browser.join().unwrap().contains("You are signed in"));
    }

    #[test]
    fn stale_callback_state_is_ignored_while_current_state_succeeds() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || {
            let mut stale = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stale
                .write_all(b"GET /callback?code=old&state=attempt-a HTTP/1.1\r\nHost: x\r\n\r\n")
                .unwrap();
            let mut stale_reply = String::new();
            let _ = std::io::Read::read_to_string(&mut stale, &mut stale_reply);

            let mut fresh = TcpStream::connect(("127.0.0.1", port)).unwrap();
            fresh
                .write_all(b"GET /callback?code=new&state=attempt-b HTTP/1.1\r\nHost: x\r\n\r\n")
                .unwrap();
            let mut fresh_reply = String::new();
            let _ = std::io::Read::read_to_string(&mut fresh, &mut fresh_reply);
            (stale_reply, fresh_reply)
        });
        let cancelled = AtomicBool::new(false);
        let got = wait(
            &listener,
            port,
            "attempt-b",
            &cancelled,
            nessa_timer::clock::os::now() + Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            got,
            format!("http://127.0.0.1:{port}/callback?code=new&state=attempt-b")
        );
        let (stale_reply, fresh_reply) = browser.join().unwrap();
        assert!(stale_reply.contains("not signed in"));
        assert!(fresh_reply.contains("You are signed in"));
    }

    #[test]
    fn port_held_by_another_app_reports_port_in_use() {
        let occupied = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = occupied.local_addr().unwrap().port();
        let state = ListenerState::new();
        assert_eq!(
            state.listen_on(port),
            Err(DEFAULTS.errors.port_in_use.clone())
        );
    }

    #[test]
    fn restarting_on_the_same_port_cancels_the_prior_wait_and_ignores_late_cancel() {
        let state = Arc::new(ListenerState::new());
        let first = state.listen_on(0).unwrap();
        let port = first.port;

        let waiting_state = Arc::clone(&state);
        let first_wait = std::thread::spawn(move || {
            waiting_state.wait_for(
                first.id,
                "s1",
                nessa_timer::clock::os::now() + Duration::from_secs(5),
            )
        });
        while state
            .slot
            .lock()
            .unwrap()
            .waiting
            .as_ref()
            .is_none_or(|active| active.id != first.id)
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(5));
        }

        let second = state.listen_on(port).unwrap();
        assert_eq!(second.port, port);
        assert_ne!(second.id, first.id);
        assert_eq!(
            first_wait.join().unwrap(),
            Err(DEFAULTS.errors.cancelled.clone())
        );

        state.cancel(first.id).unwrap();

        let browser = std::thread::spawn(move || {
            nessa_timer::clock::os::sleep(Duration::from_millis(30));
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream
                .write_all(b"GET /callback?code=ok&state=s2 HTTP/1.1\r\nHost: x\r\n\r\n")
                .unwrap();
        });
        let got = state
            .wait_for(
                second.id,
                "s2",
                nessa_timer::clock::os::now() + Duration::from_secs(5),
            )
            .unwrap();
        browser.join().unwrap();
        assert_eq!(
            got,
            format!("http://127.0.0.1:{port}/callback?code=ok&state=s2")
        );
    }

    #[test]
    fn concurrent_restarts_on_the_same_port_never_collide_with_each_other() {
        let state = Arc::new(ListenerState::new());
        let first = state.listen_on(0).unwrap();
        let port = first.port;

        let waiting_state = Arc::clone(&state);
        let first_wait = std::thread::spawn(move || {
            waiting_state.wait_for(
                first.id,
                "s1",
                nessa_timer::clock::os::now() + Duration::from_secs(5),
            )
        });
        while state
            .slot
            .lock()
            .unwrap()
            .waiting
            .as_ref()
            .is_none_or(|active| active.id != first.id)
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(5));
        }

        let a_state = Arc::clone(&state);
        let b_state = Arc::clone(&state);
        let a = std::thread::spawn(move || a_state.listen_on(port));
        let b = std::thread::spawn(move || b_state.listen_on(port));
        let first_res = a.join().unwrap().unwrap();
        let second_res = b.join().unwrap().unwrap();
        assert_eq!(first_res.port, port);
        assert_eq!(second_res.port, port);
        assert_ne!(first_res.id, second_res.id);
        assert_eq!(
            first_wait.join().unwrap(),
            Err(DEFAULTS.errors.cancelled.clone())
        );
    }

    #[test]
    fn wait_guard_releases_slot_if_wait_panics() {
        let state = ListenerState::new();
        let first = state.listen_on(0).unwrap();
        let port = first.port;
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = state.wait_with(first.id, |_, _, _| -> Result<String, String> {
                panic!("simulated wait panic")
            });
        }));
        assert!(panicked.is_err());
        assert!(state.slot.lock().unwrap().waiting.is_none());
        let rebound = state.listen_on(port).unwrap();
        assert_eq!(rebound.port, port);
    }

    #[test]
    fn stalled_tcp_connection_unblocks_promptly_on_cancel() {
        let state = Arc::new(ListenerState::new());
        let first = state.listen_on(0).unwrap();
        let port = first.port;

        let waiting_state = Arc::clone(&state);
        let first_wait = std::thread::spawn(move || {
            waiting_state.wait_for(
                first.id,
                "s1",
                nessa_timer::clock::os::now() + Duration::from_secs(5),
            )
        });
        while state
            .slot
            .lock()
            .unwrap()
            .waiting
            .as_ref()
            .is_none_or(|active| active.id != first.id)
        {
            nessa_timer::clock::os::sleep(Duration::from_millis(5));
        }

        let _stalled = TcpStream::connect(("127.0.0.1", port)).unwrap();
        nessa_timer::clock::os::sleep(Duration::from_millis(30));

        let rebound = state.listen_on(port).unwrap();
        assert_eq!(rebound.port, port);
        assert_eq!(
            first_wait.join().unwrap(),
            Err(DEFAULTS.errors.cancelled.clone())
        );
    }

    #[test]
    fn default_listen_binds_documented_port_registered_in_aws_template() {
        let state = ListenerState::new();
        match state.listen() {
            Ok(listener) => assert_eq!(listener.port, DEFAULTS.loopback_port),
            Err(error) => assert_eq!(error, DEFAULTS.errors.port_in_use),
        }
        let redirect = format!(
            "http://{}:{}{}",
            DEFAULTS.loopback_host, DEFAULTS.loopback_port, DEFAULTS.callback_path
        );
        let template: serde_json::Value = serde_json::from_str(include_str!(
            "../../deploy/aws/cdk/template/nessa.template.json"
        ))
        .unwrap();
        let callbacks = template["Resources"]
            .as_object()
            .unwrap()
            .values()
            .find(|resource| resource["Type"] == "AWS::Cognito::UserPoolClient")
            .unwrap()["Properties"]["CallbackURLs"]
            .as_array()
            .unwrap();
        assert!(
            callbacks
                .iter()
                .any(|entry| entry.as_str() == Some(redirect.as_str())),
            "template CallbackURLs must contain {redirect}"
        );
    }

    #[test]
    fn probe_url_only_admits_https_and_loopback_http_without_userinfo() {
        assert!(allowed_probe_url("https://idp.example.com/authorize").is_some());
        assert!(allowed_probe_url("http://127.0.0.1:4566/oauth2/authorize").is_some());
        assert!(allowed_probe_url("http://localhost:4566/oauth2/authorize").is_some());
        assert!(allowed_probe_url("http://[::1]:4566/oauth2/authorize").is_some());
        assert!(allowed_probe_url("https://user:pass@idp.example.com/authorize").is_none());
        assert!(allowed_probe_url("http://user@127.0.0.1:4566/oauth2/authorize").is_none());
        assert!(allowed_probe_url("http://169.254.169.254/latest/meta-data/").is_none());
        assert!(allowed_probe_url("http://example.com/authorize").is_none());
        assert!(allowed_probe_url("file:///etc/passwd").is_none());
    }

    struct StubRedirectProbe {
        seen: Mutex<Vec<String>>,
        answer: Option<RedirectProbeAnswer>,
    }

    impl RedirectProbe for StubRedirectProbe {
        fn probe<'a>(&'a self, url: Url) -> RedirectProbeFuture<'a> {
            self.seen.lock().unwrap().push(url.to_string());
            let answer = self.answer.clone();
            Box::pin(async move { answer })
        }
    }

    #[test]
    fn probe_redirect_with_uses_injected_port_and_skips_disallowed_urls() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let expected = RedirectProbeAnswer {
            status: 400,
            location: None,
            content_type: Some("application/json".into()),
            body: Some(r#"{"error":"redirect_uri_mismatch"}"#.into()),
        };
        let stub = StubRedirectProbe {
            seen: Mutex::new(Vec::new()),
            answer: Some(expected.clone()),
        };

        let refused = rt.block_on(probe_redirect_with(
            &stub,
            "https://idp.example.com/oauth2/authorize?client_id=abc",
        ));
        assert_eq!(refused, Some(expected));
        assert_eq!(
            *stub.seen.lock().unwrap(),
            vec!["https://idp.example.com/oauth2/authorize?client_id=abc"]
        );

        let disallowed = rt.block_on(probe_redirect_with(&stub, "http://example.com/authorize"));
        assert_eq!(disallowed, None);
        assert_eq!(stub.seen.lock().unwrap().len(), 1);

        let failing = StubRedirectProbe {
            seen: Mutex::new(Vec::new()),
            answer: None,
        };
        assert_eq!(
            rt.block_on(probe_redirect_with(
                &failing,
                "https://idp.example.com/oauth2/authorize"
            )),
            None
        );
        assert_eq!(failing.seen.lock().unwrap().len(), 1);
    }

    fn serve_once(response: String) -> (u16, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
            }
        });
        (port, handle)
    }

    #[test]
    fn probe_redirect_url_captures_redirects_caps_400_bodies_and_skips_200_bodies() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let probe = ReqwestRedirectProbe::new();

        let (redirect_port, redirect_server) = serve_once(
            "HTTP/1.1 302 Found\r\nLocation: /error?error=redirect_mismatch\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
        );
        let redirect = rt
            .block_on(probe_redirect_with(
                &probe,
                &format!("http://127.0.0.1:{redirect_port}/oauth2/authorize"),
            ))
            .unwrap();
        redirect_server.join().unwrap();
        assert_eq!(redirect.status, 302);
        assert_eq!(
            redirect.location.as_deref(),
            Some("/error?error=redirect_mismatch")
        );
        assert_eq!(redirect.body, None);

        let oversized = "x".repeat(PROBE_BODY_LIMIT * 2);
        let (bad_port, bad_server) = serve_once(format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            oversized.len(),
            oversized
        ));
        let bad = rt
            .block_on(probe_redirect_with(
                &probe,
                &format!("http://127.0.0.1:{bad_port}/oauth2/authorize"),
            ))
            .unwrap();
        bad_server.join().unwrap();
        assert_eq!(bad.status, 400);
        assert_eq!(bad.content_type.as_deref(), Some("text/plain"));
        assert_eq!(bad.body.as_deref().map(str::len), Some(PROBE_BODY_LIMIT));

        let (ok_port, ok_server) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 15\r\nConnection: close\r\n\r\n<html>ok</html>".to_owned(),
        );
        let ok = rt
            .block_on(probe_redirect_with(
                &probe,
                &format!("http://127.0.0.1:{ok_port}/oauth2/authorize"),
            ))
            .unwrap();
        ok_server.join().unwrap();
        assert_eq!(ok.status, 200);
        assert_eq!(ok.body, None);

        assert_eq!(
            rt.block_on(probe_redirect_with(&probe, "http://example.com/authorize")),
            None
        );
    }
}
