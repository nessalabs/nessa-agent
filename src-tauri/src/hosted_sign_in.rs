//! The app's return address for a hosted organization gateway's sign-in
//! (RFC 8252 §7.3, loopback redirect): the window asks for a port, sends the
//! person to the identity provider with `http://127.0.0.1:<port>/callback`
//! as the redirect, and waits for the one request the provider's answer
//! makes there. The window exchanges the code itself with its PKCE verifier;
//! this module only hands back the address the browser was sent to, which
//! holds no token.
//!
//! ```text
//! window --hosted_sign_in_listen--> port
//! window --(system browser)--> provider --302--> 127.0.0.1:port/callback?code&state
//! window --hosted_sign_in_wait(port)--> the full callback URL
//! ```
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::{TcpListener, TcpStream},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use tauri::WebviewWindow;

use crate::{desktop_window, panel};

/// How long the person has to finish signing in in the browser.
const WAIT: Duration = Duration::from_secs(10 * 60);
const POLL: Duration = Duration::from_millis(100);
const PAGE: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem;color:#ddd;background:#111\">\
<p>You are signed in. You can close this tab and go back to Nessa.</p>";

const NOT_SIGNED_IN: &str = "<!doctype html><meta charset=utf-8><title>Nessa</title>\
<body style=\"font:15px system-ui;margin:4rem;color:#ddd;background:#111\">\
<p>You were not signed in. Go back to Nessa to see why.</p>";

/// Whether the provider's answer carries a code (a refusal carries `error`).
fn answered_with_code(path: &str) -> bool {
    path.split_once('?').is_some_and(|(_, query)| {
        query
            .split('&')
            .any(|pair| pair.starts_with("code=") && pair.len() > 5)
    })
}

fn listeners() -> &'static Mutex<HashMap<u16, TcpListener>> {
    static LISTENERS: OnceLock<Mutex<HashMap<u16, TcpListener>>> = OnceLock::new();
    LISTENERS.get_or_init(Mutex::default)
}

/// Ports whose sign-in was cancelled while it waited.
fn cancelled() -> &'static Mutex<std::collections::HashSet<u16>> {
    static CANCELLED: OnceLock<Mutex<std::collections::HashSet<u16>>> = OnceLock::new();
    CANCELLED.get_or_init(Mutex::default)
}

fn admit(label: &str) -> Result<(), String> {
    if label == panel::MAIN_WINDOW || label == desktop_window::DESKTOP_WINDOW {
        Ok(())
    } else {
        Err("untrusted-caller".into())
    }
}

/// Open a loopback port for one sign-in's return, and say which.
#[tauri::command]
pub fn hosted_sign_in_listen(window: WebviewWindow) -> Result<u16, String> {
    admit(window.label())?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|error| error.to_string())?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    listeners()
        .lock()
        .map_err(|_| "unavailable".to_owned())?
        .insert(port, listener);
    if let Ok(mut cancelled) = cancelled().lock() {
        cancelled.remove(&port);
    }
    Ok(port)
}

/// Wait for the provider's answer on `port` and return the address it named.
#[tauri::command]
pub async fn hosted_sign_in_wait(window: WebviewWindow, port: u16) -> Result<String, String> {
    admit(window.label())?;
    let listener = listeners()
        .lock()
        .map_err(|_| "unavailable".to_owned())?
        .remove(&port)
        .ok_or_else(|| "not-listening".to_owned())?;
    tauri::async_runtime::spawn_blocking(move || {
        wait(&listener, port, nessa_timer::clock::os::now() + WAIT)
    })
    .await
    .map_err(|_| "unavailable".to_owned())?
}

/// Cancel a sign-in that is waiting on `port`.
#[tauri::command]
pub fn hosted_sign_in_cancel(window: WebviewWindow, port: u16) -> Result<(), String> {
    admit(window.label())?;
    listeners()
        .lock()
        .map_err(|_| "unavailable".to_owned())?
        .remove(&port);
    if let Ok(mut cancelled) = cancelled().lock() {
        cancelled.insert(port);
    }
    Ok(())
}

fn wait(listener: &TcpListener, port: u16, deadline: Instant) -> Result<String, String> {
    while nessa_timer::clock::os::now() < deadline {
        if cancelled().lock().is_ok_and(|mut set| set.remove(&port)) {
            return Err("cancelled".into());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(path) = answer(stream) {
                    return Ok(format!("http://127.0.0.1:{port}{path}"));
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                nessa_timer::clock::os::sleep(POLL)
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("timed-out".into())
}

/// Read one request; answer it, and return its path when it is the callback.
fn answer(mut stream: TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).ok()?;
    let path = callback_path(&line);
    let (status, body) = if path.as_deref().is_some_and(answered_with_code) {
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
    path
}

/// The path of a `GET /callback?…` request line.
fn callback_path(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let path = parts.next()?;
    (path == "/callback" || path.starts_with("/callback?")).then(|| path.to_owned())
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
        let got = wait(
            &listener,
            port,
            nessa_timer::clock::os::now() + Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            got,
            format!("http://127.0.0.1:{port}/callback?code=c&state=s")
        );
        assert!(browser.join().unwrap().contains("You are signed in"));
    }
}
