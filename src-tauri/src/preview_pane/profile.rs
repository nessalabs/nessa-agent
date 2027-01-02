#[cfg(test)]
use std::path::PathBuf;

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub(super) const BROWSER_STORE_ID: [u8; 16] = *b"nessa.browser.p1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HostOs {
    #[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
    Macos(u32),
    #[cfg_attr(not(any(test, windows)), allow(dead_code))]
    Windows,
    #[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
    Linux,
    #[cfg_attr(not(test), allow(dead_code))]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProfileRefusal {
    NeedsMacos14,
    NotReady,
    ViewsOpen,
    NotCleared,
    HistoryStays,
}

pub(super) fn refusal_message(refusal: ProfileRefusal) -> &'static str {
    match refusal {
        ProfileRefusal::NeedsMacos14 => "The in-app browser needs macOS 14 or newer.",
        ProfileRefusal::NotReady => "The browser profile is not ready.",
        ProfileRefusal::ViewsOpen => "Sign-out waits until every browser view is closed.",
        ProfileRefusal::NotCleared => "The browser profile could not be cleared.",
        ProfileRefusal::HistoryStays => super::everyday::NOT_FORGOTTEN,
    }
}

pub(super) fn refusal_code(refusal: ProfileRefusal) -> &'static str {
    match refusal {
        ProfileRefusal::NeedsMacos14 => "needs-macos-14",
        ProfileRefusal::ViewsOpen => "views-open",
        ProfileRefusal::HistoryStays => "history-stays",
        ProfileRefusal::NotReady | ProfileRefusal::NotCleared => "unavailable",
    }
}

pub(super) fn open_browser(os: HostOs) -> Result<(), ProfileRefusal> {
    match os {
        HostOs::Macos(major) if major < 14 => Err(ProfileRefusal::NeedsMacos14),
        HostOs::Other => Err(ProfileRefusal::NotReady),
        HostOs::Macos(_) | HostOs::Windows | HostOs::Linux => Ok(()),
    }
}

pub(super) fn sign_out_allowed(
    open_views: usize,
    open_popups: usize,
) -> Result<(), ProfileRefusal> {
    if open_views > 0 || open_popups > 0 {
        Err(ProfileRefusal::ViewsOpen)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PaneRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

pub(super) fn popup_rect(room: PaneRect, asked: Option<(f64, f64)>) -> Option<PaneRect> {
    let numbers = [room.left, room.top, room.width, room.height];
    if !numbers.iter().copied().all(f64::is_finite) {
        return None;
    }
    if room.width < 240.0 || room.height < 180.0 {
        return None;
    }
    let (width, height) = asked.unwrap_or((room.width, room.height));
    Some(PaneRect {
        width: width.min(room.width),
        height: height.min(room.height),
        ..room
    })
}

#[cfg(test)]
pub(super) struct ProfileSession {
    root: PathBuf,
    views: usize,
    popups: usize,
}

#[cfg(test)]
impl ProfileSession {
    pub(super) fn open(root: PathBuf) -> Self {
        Self {
            root,
            views: 0,
            popups: 0,
        }
    }

    fn cookie(&self) -> PathBuf {
        self.root.join("cookie")
    }

    pub(super) fn open_view(&mut self) {
        self.views += 1;
    }

    pub(super) fn close_view(&mut self) {
        self.views = self.views.saturating_sub(1);
        self.popups = 0;
    }

    pub(super) fn open_popup(&mut self) -> Result<(), ProfileRefusal> {
        if self.views == 0 {
            return Err(ProfileRefusal::NotReady);
        }
        self.popups += 1;
        Ok(())
    }

    pub(super) fn close_popup(&mut self) {
        self.popups = self.popups.saturating_sub(1);
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        (self.views, self.popups)
    }

    pub(super) fn keep_cookie(&self) {
        let _ = std::fs::create_dir_all(&self.root);
        let _ = std::fs::write(self.cookie(), "signed");
    }

    pub(super) fn signed_in(&self) -> bool {
        std::fs::read_to_string(self.cookie()).ok().as_deref() == Some("signed")
    }

    pub(super) fn sign_out(&mut self) -> Result<(), ProfileRefusal> {
        sign_out_allowed(self.views, self.popups)?;
        if self.cookie().exists() {
            std::fs::remove_file(self.cookie()).map_err(|_| ProfileRefusal::NotCleared)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn open_browser_refuses_macos_13_and_accepts_14() {
        assert_eq!(
            open_browser(HostOs::Macos(13)),
            Err(ProfileRefusal::NeedsMacos14)
        );
        assert_eq!(
            refusal_message(ProfileRefusal::NeedsMacos14),
            "The in-app browser needs macOS 14 or newer."
        );
        assert_eq!(open_browser(HostOs::Macos(14)), Ok(()));
        assert_eq!(open_browser(HostOs::Macos(15)), Ok(()));
        assert_eq!(open_browser(HostOs::Windows), Ok(()));
        assert_eq!(open_browser(HostOs::Linux), Ok(()));
        assert_eq!(open_browser(HostOs::Other), Err(ProfileRefusal::NotReady));
        assert_eq!(BROWSER_STORE_ID, *b"nessa.browser.p1");
    }

    #[test]
    fn profile_answers_match_the_host_contract() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../src/host/browser-profile-answers.json");
        let file = std::fs::read_to_string(path).expect("profile answer contract");
        let expected: Vec<serde_json::Value> = serde_json::from_str(&file).expect("json");
        let produced = vec![
            serde_json::to_value(super::super::ProfileAnswer::Kept).expect("kept"),
            serde_json::to_value(super::super::ProfileAnswer::NoneSignedIn).expect("none"),
            serde_json::to_value(super::super::ProfileAnswer::Wiped).expect("wiped"),
            serde_json::to_value(super::super::refused(ProfileRefusal::NeedsMacos14))
                .expect("macos"),
            serde_json::to_value(super::super::refused(ProfileRefusal::ViewsOpen)).expect("views"),
            serde_json::to_value(super::super::refused(ProfileRefusal::NotReady)).expect("ready"),
            serde_json::to_value(super::super::refused(ProfileRefusal::NotCleared))
                .expect("cleared"),
            serde_json::to_value(super::super::refused(ProfileRefusal::HistoryStays))
                .expect("history"),
        ];
        assert_eq!(expected, produced);
    }

    #[test]
    fn sign_out_waits_for_zero_views_and_popups() {
        assert_eq!(sign_out_allowed(0, 0), Ok(()));
        assert_eq!(sign_out_allowed(1, 0), Err(ProfileRefusal::ViewsOpen));
        assert_eq!(sign_out_allowed(0, 1), Err(ProfileRefusal::ViewsOpen));
        assert_eq!(refusal_code(ProfileRefusal::ViewsOpen), "views-open");
    }

    #[test]
    fn a_popup_starts_at_its_asked_size_within_the_tab() {
        let room = PaneRect {
            left: 10.0,
            top: 20.0,
            width: 800.0,
            height: 600.0,
        };
        let small = popup_rect(room, Some((500.0, 550.0))).expect("room");
        assert_eq!((small.width, small.height), (500.0, 550.0));
        assert_eq!(popup_rect(room, Some((5_000.0, 5_000.0))), Some(room));
        assert_eq!(popup_rect(room, None), Some(room));
        let tight = PaneRect {
            width: 200.0,
            height: 100.0,
            ..room
        };
        assert_eq!(popup_rect(tight, None), None);
    }

    struct SsoServer {
        address: String,
        stop: Arc<AtomicBool>,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl SsoServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
            let address = listener.local_addr().expect("addr").to_string();
            let stop = Arc::new(AtomicBool::new(false));
            let flag = Arc::clone(&stop);
            let thread = thread::spawn(move || serve(listener, flag));
            Self {
                address,
                stop,
                thread: Some(thread),
            }
        }
    }

    impl Drop for SsoServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            let _ = TcpStream::connect(&self.address);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn serve(listener: TcpListener, stop: Arc<AtomicBool>) {
        let _ = listener.set_nonblocking(false);
        while !stop.load(Ordering::Relaxed) {
            let Ok((mut stream, _)) = listener.accept() else {
                continue;
            };
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buffer = [0_u8; 2048];
            let Ok(read) = stream.read(&mut buffer) else {
                continue;
            };
            let request = String::from_utf8_lossy(&buffer[..read]);
            let path = request.split_whitespace().nth(1).unwrap_or("/");
            let cookie = request
                .lines()
                .find_map(|line| line.strip_prefix("Cookie: "))
                .unwrap_or("");
            let (status, extra, body) = match path {
                "/sso/login" => ("200 OK", "Set-Cookie: nessa_sso=signed\r\n", "signed"),
                "/sso/session" if cookie.contains("nessa_sso=signed") => ("200 OK", "", "signed"),
                "/sso/session" => ("401 Unauthorized", "", "anonymous"),
                "/sso/popup" => ("302 Found", "Location: /sso/popup/landed\r\n", ""),
                "/sso/popup/landed" => ("200 OK", "", "landed"),
                "/sso/popup/away" => ("302 Found", "Location: file:///etc/passwd\r\n", ""),
                _ => ("404 Not Found", "", ""),
            };
            let message = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(message.as_bytes());
        }
    }

    struct Reply {
        status: u16,
        headers: String,
        body: String,
    }

    fn exchange(address: &str, path: &str, cookie: bool) -> Reply {
        let mut stream = TcpStream::connect(address).expect("connect");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let cookie = if cookie {
            "Cookie: nessa_sso=signed\r\n"
        } else {
            ""
        };
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n{cookie}Connection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).expect("write");
        let mut bytes = Vec::new();
        let _ = stream.read_to_end(&mut bytes);
        let text = String::from_utf8_lossy(&bytes);
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        Reply {
            status,
            headers: head.to_owned(),
            body: body.to_owned(),
        }
    }

    enum Follow {
        Landed { status: u16, body: String },
        Blocked,
    }

    fn follow(address: &str, path: &str) -> Follow {
        let mut path = path.to_owned();
        for _ in 0..4 {
            let url = format!("http://{address}{path}");
            if super::super::website(&url).is_err() {
                return Follow::Blocked;
            }
            let reply = exchange(address, &path, false);
            if reply.status == 302 {
                let location = reply
                    .headers
                    .lines()
                    .find_map(|line| line.strip_prefix("Location: "))
                    .unwrap_or("")
                    .trim();
                if location.starts_with('/') && !location.starts_with("//") {
                    path = location.to_owned();
                    continue;
                }
                if super::super::website(location).is_err() {
                    return Follow::Blocked;
                }
                let prefix = format!("http://{address}");
                if let Some(rest) = location.strip_prefix(&prefix) {
                    path = if rest.is_empty() {
                        "/".to_owned()
                    } else {
                        rest.to_owned()
                    };
                    continue;
                }
                return Follow::Landed {
                    status: reply.status,
                    body: location.to_owned(),
                };
            }
            return Follow::Landed {
                status: reply.status,
                body: reply.body,
            };
        }
        Follow::Blocked
    }

    #[test]
    fn sign_in_survives_restart_and_parking_until_sign_out_closes_every_view() {
        let server = SsoServer::start();
        let root = tempfile::tempdir().expect("profile dir");
        let mut session = ProfileSession::open(root.path().to_path_buf());
        session.open_view();
        let login = exchange(&server.address, "/sso/login", false);
        assert_eq!(login.status, 200);
        assert!(login.headers.contains("Set-Cookie: nessa_sso=signed"));
        session.keep_cookie();
        assert!(session.signed_in());

        drop(session);
        let mut session = ProfileSession::open(root.path().to_path_buf());
        assert!(session.signed_in());
        let again = exchange(&server.address, "/sso/session", true);
        assert_eq!(again.body, "signed");

        session.open_view();
        session.close_view();
        assert!(session.signed_in());
        session.open_view();

        match follow(&server.address, "/sso/popup") {
            Follow::Landed { status, body } => {
                assert_eq!(status, 200);
                assert_eq!(body, "landed");
            }
            Follow::Blocked => panic!("allowed redirect was blocked"),
        }
        assert!(matches!(
            follow(&server.address, "/sso/popup/away"),
            Follow::Blocked
        ));

        session.open_popup().expect("popup");
        assert_eq!(session.counts(), (1, 1));
        session.close_popup();
        assert_eq!(session.counts(), (1, 0));
        session.open_popup().expect("popup again");
        session.close_view();
        assert_eq!(session.counts(), (0, 0));
        assert!(session.signed_in());

        session.open_view();
        assert_eq!(session.sign_out(), Err(ProfileRefusal::ViewsOpen));
        assert!(session.signed_in());
        session.close_view();
        session.sign_out().expect("wipe");
        assert!(!session.signed_in());
        let cleared = exchange(&server.address, "/sso/session", false);
        assert_eq!(cleared.status, 401);
    }
}
