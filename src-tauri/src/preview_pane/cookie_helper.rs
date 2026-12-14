use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nessa_browser_policy::{
    encode_cookie_audit, CookieHelpers, Finished, HelperDesk, HelperHost, Injection, Navigated,
    RunFault, RunId, SameSite,
};
use nessa_timer::clock;
use serde::Serialize;
use tauri::WebviewWindow;
use zeroize::Zeroizing;

use super::enterprise::append_audit_line;
use super::{BrowserCommands, Request};

const AUDIT_FILE: &str = "enterprise-cookie-audit.jsonl";
pub(super) const HELPER_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) trait HelperRunner: Send + Sync {
    fn run(&self, command: &str, args: &[String]) -> Result<Zeroizing<Vec<u8>>, RunFault>;
    fn present(&self, command: &str) -> bool;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum HelperSurface {
    Tab(String),
    Popup(String),
}

impl HelperSurface {
    pub(super) fn key(&self) -> &str {
        match self {
            Self::Tab(key) | Self::Popup(key) => key,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum HelperState {
    Ready,
    Missing,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct HelperRow {
    hosts: Vec<String>,
    state: HelperState,
}

#[derive(Clone)]
pub(super) struct CookieHelperSession {
    desk: Rc<RefCell<HelperDesk<HelperSurface>>>,
    root: Rc<RefCell<Option<PathBuf>>>,
    runner: Arc<dyn HelperRunner>,
    origin: Instant,
}

impl CookieHelperSession {
    pub(super) fn new(runner: Arc<dyn HelperRunner>) -> Self {
        Self {
            desk: Rc::new(RefCell::new(HelperDesk::new())),
            root: Rc::new(RefCell::new(None)),
            runner,
            origin: clock::os::now(),
        }
    }

    pub(super) fn reload(&self, root: &Path, helpers: CookieHelpers) {
        if let (Ok(mut desk), Ok(mut slot)) =
            (self.desk.try_borrow_mut(), self.root.try_borrow_mut())
        {
            desk.replace(helpers);
            *slot = Some(root.to_path_buf());
        }
    }

    fn now(&self) -> u64 {
        u64::try_from((clock::os::now() - self.origin).as_millis()).unwrap_or(u64::MAX)
    }

    pub(super) fn hook(
        &self,
        surface: HelperSurface,
        window: &WebviewWindow,
        commands: &BrowserCommands,
    ) -> impl Fn(&str) + 'static {
        let session = self.clone();
        let window = window.clone();
        let commands = commands.clone();
        move |url| {
            let answer = match session.desk.try_borrow_mut() {
                Ok(mut desk) => desk.navigate(surface.clone(), url, session.now()),
                Err(_) => return,
            };
            if let Navigated::Start(run) = answer {
                let runner = Arc::clone(&session.runner);
                let window = window.clone();
                let commands = commands.clone();
                std::thread::spawn(move || {
                    let output = runner.run(&run.command, &run.args);
                    let id = run.run;
                    let _ = window.run_on_main_thread(move || {
                        commands.enqueue(Request::HelperDone { run: id, output });
                    });
                });
            }
        }
    }

    pub(super) fn settle(
        &self,
        run: RunId,
        output: Result<Zeroizing<Vec<u8>>, RunFault>,
        set: impl FnOnce(&[wry::cookie::Cookie<'static>], &[HelperSurface]) -> bool,
        reload: impl FnMut(&HelperSurface, &[HelperHost]),
    ) {
        let now = self.now();
        let finished = match self.desk.try_borrow_mut() {
            Ok(mut desk) => desk.finished(
                run,
                output.as_deref().map(Vec::as_slice).map_err(|fault| *fault),
                now,
            ),
            Err(_) => return,
        };
        let root = self.root.borrow().clone();
        match finished {
            Finished::Stale => {}
            Finished::Failed { hosts, name, fault } => {
                for host in &hosts {
                    write_audit(root.as_deref(), host, &name, Err(fault));
                }
            }
            Finished::Inject(injection) => {
                if !apply(root.as_deref(), &injection, set, reload) {
                    if let Ok(mut desk) = self.desk.try_borrow_mut() {
                        desk.not_set(injection.run, self.now());
                    }
                }
            }
        }
    }

    pub(super) fn rows(&self) -> Vec<HelperRow> {
        let Ok(desk) = self.desk.try_borrow() else {
            return Vec::new();
        };
        desk.status()
            .into_iter()
            .map(|status| HelperRow {
                state: if !self.runner.present(&status.command) {
                    HelperState::Missing
                } else if status.last_fault.is_some() {
                    HelperState::Failed
                } else {
                    HelperState::Ready
                },
                hosts: status.hosts,
            })
            .collect()
    }
}

fn apply(
    root: Option<&Path>,
    injection: &Injection<HelperSurface>,
    set: impl FnOnce(&[wry::cookie::Cookie<'static>], &[HelperSurface]) -> bool,
    mut reload: impl FnMut(&HelperSurface, &[HelperHost]),
) -> bool {
    let written = injection
        .hosts
        .iter()
        .take_while(|host| write_audit(root, host, &injection.name, Ok(())))
        .count();
    if written < injection.hosts.len() {
        for host in &injection.hosts[..written] {
            write_audit(root, host, &injection.name, Err(RunFault::NotSet));
        }
        return false;
    }
    let cookies: Vec<_> = injection
        .hosts
        .iter()
        .map(|host| cookie(injection, host))
        .collect();
    if !set(&cookies, &injection.waiting) {
        for host in &injection.hosts {
            write_audit(root, host, &injection.name, Err(RunFault::NotSet));
        }
        return false;
    }
    for surface in &injection.waiting {
        reload(surface, &injection.hosts);
    }
    true
}

pub(super) fn cookie(
    injection: &Injection<HelperSurface>,
    host: &HelperHost,
) -> wry::cookie::Cookie<'static> {
    let same_site = match injection.same_site {
        SameSite::None => wry::cookie::SameSite::None,
        SameSite::Lax => wry::cookie::SameSite::Lax,
        SameSite::Strict => wry::cookie::SameSite::Strict,
    };
    wry::cookie::Cookie::build((injection.name.clone(), injection.value.clone()))
        .domain(host.as_str().to_owned())
        .path("/")
        .secure(true)
        .http_only(injection.http_only)
        .same_site(same_site)
        .max_age(wry::cookie::time::Duration::seconds(i64::from(
            injection.max_age,
        )))
        .build()
}

pub(super) fn on_host(url: Option<String>, hosts: &[HelperHost]) -> bool {
    url.as_deref()
        .and_then(|url| tauri::Url::parse(url).ok())
        .is_some_and(|url| {
            url.scheme() == "https"
                && url
                    .host_str()
                    .is_some_and(|host| hosts.iter().any(|each| each.as_str() == host))
        })
}

fn write_audit(
    root: Option<&Path>,
    host: &HelperHost,
    name: &str,
    result: Result<(), RunFault>,
) -> bool {
    append_audit_line(root, AUDIT_FILE, &encode_cookie_audit(host, name, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const TOKEN: &str = "tok-5b1d0e";

    struct Scripted(Mutex<Vec<Result<Vec<u8>, RunFault>>>);

    impl HelperRunner for Scripted {
        fn run(&self, _: &str, _: &[String]) -> Result<Zeroizing<Vec<u8>>, RunFault> {
            self.0.lock().expect("lock").remove(0).map(Zeroizing::new)
        }

        fn present(&self, _: &str) -> bool {
            false
        }
    }

    fn session(root: &Path) -> CookieHelperSession {
        let text = serde_json::json!({ "cookieHelpers": [{
            "hosts": ["sso.example.com"],
            "command": "/usr/local/bin/posture-helper",
            "args": ["token"],
            "cookie": { "name": "device_posture", "sameSite": "none", "httpOnly": true },
            "cacheSeconds": 900
        }] })
        .to_string();
        let decoded = nessa_browser_policy::decode_enterprise_auth(&text);
        let session = CookieHelperSession::new(Arc::new(Scripted(Mutex::new(Vec::new()))));
        session.reload(root, decoded.cookie_helpers().clone());
        session
    }

    fn start(session: &CookieHelperSession, surface: HelperSurface) -> RunId {
        let now = session.now();
        match session
            .desk
            .borrow_mut()
            .navigate(surface, "https://sso.example.com/login", now)
        {
            Navigated::Start(run) => run.run,
            other => panic!("expected a start, got {other:?}"),
        }
    }

    #[test]
    fn spec_bcookie_004_audit_without_value() {
        let dir = tempfile::tempdir().expect("dir");
        let session = session(dir.path());
        let run = start(&session, HelperSurface::Tab("web:1".to_owned()));
        let mut set = Vec::new();
        let mut reloaded = Vec::new();
        session.settle(
            run,
            Ok(Zeroizing::new(format!("{TOKEN}\n").into_bytes())),
            |cookies, _| {
                set.extend(cookies.iter().map(ToString::to_string));
                true
            },
            |surface, _| reloaded.push(surface.clone()),
        );
        assert_eq!(set.len(), 1);
        assert!(set[0].contains("device_posture=tok-5b1d0e"));
        assert!(set[0].contains("Domain=sso.example.com"));
        assert!(set[0].contains("Secure"));
        assert!(set[0].contains("HttpOnly"));
        assert_eq!(reloaded, vec![HelperSurface::Tab("web:1".to_owned())]);
        let audit = std::fs::read_to_string(dir.path().join(AUDIT_FILE)).expect("audit");
        assert!(audit.contains("\"result\":\"set\""));
        assert!(audit.contains("sso.example.com"));
        assert!(!audit.contains(TOKEN));
        assert_eq!(session.rows()[0].state, HelperState::Missing);
    }

    #[test]
    fn spec_bcookie_004_unwritten_audit_stops_the_cookie() {
        let dir = tempfile::tempdir().expect("dir");
        let session = session(&dir.path().join("absent"));
        let run = start(&session, HelperSurface::Popup("web:2".to_owned()));
        let touched = std::cell::Cell::new(false);
        session.settle(
            run,
            Ok(Zeroizing::new(TOKEN.as_bytes().to_vec())),
            |_, _| {
                touched.set(true);
                true
            },
            |_, _| touched.set(true),
        );
        assert!(!touched.get());
        assert_eq!(
            session.desk.borrow().status()[0].last_fault,
            Some(RunFault::NotSet)
        );
    }

    #[test]
    fn spec_bcookie_004_refused_cookie_reloads_nothing() {
        let dir = tempfile::tempdir().expect("dir");
        let session = session(dir.path());
        let run = start(&session, HelperSurface::Tab("web:3".to_owned()));
        let mut reloaded = false;
        session.settle(
            run,
            Ok(Zeroizing::new(TOKEN.as_bytes().to_vec())),
            |_, _| false,
            |_, _| reloaded = true,
        );
        assert!(!reloaded);
        let audit = std::fs::read_to_string(dir.path().join(AUDIT_FILE)).expect("audit");
        assert!(audit.contains("\"result\":\"notSet\""));
        assert!(!audit.contains(TOKEN));
    }

    #[test]
    fn spec_bcookie_004_failed_run_is_audited() {
        let dir = tempfile::tempdir().expect("dir");
        let session = session(dir.path());
        let run = start(&session, HelperSurface::Tab("web:4".to_owned()));
        let touched = std::cell::Cell::new(false);
        session.settle(
            run,
            Err(RunFault::Timeout),
            |_, _| {
                touched.set(true);
                true
            },
            |_, _| touched.set(true),
        );
        assert!(!touched.get());
        let audit = std::fs::read_to_string(dir.path().join(AUDIT_FILE)).expect("audit");
        assert!(audit.contains("\"result\":\"timeout\""));
        assert_eq!(session.rows()[0].state, HelperState::Missing);
    }

    #[test]
    fn on_host_is_exact_and_https() {
        let hosts = vec![HelperHost::parse("sso.example.com").expect("host")];
        assert!(on_host(
            Some("https://sso.example.com/a".to_owned()),
            &hosts
        ));
        assert!(!on_host(
            Some("http://sso.example.com/a".to_owned()),
            &hosts
        ));
        assert!(!on_host(
            Some("https://x.sso.example.com/".to_owned()),
            &hosts
        ));
        assert!(!on_host(None, &hosts));
    }
}
