use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nessa_browser_policy::{
    encode_cookie_audit, ApplyFault, CookieAudit, CookieHelpers, Finished, HelperDesk, HelperHost,
    InjectedCookie, Injection, Navigated, RunFault, RunId, SameSite,
};
use nessa_timer::clock;
use serde::Serialize;
use tauri::WebviewWindow;
use zeroize::Zeroizing;

use super::enterprise::append_audit_line;
use super::{BrowserCommands, Request};

const AUDIT_FILE: &str = "enterprise-cookie-audit.jsonl";
pub(super) const HELPER_TIMEOUT: Duration = Duration::from_secs(10);

/// The kept profile's cookie store, as the helper apply uses it.
pub(super) trait CookieJar {
    /// Hand one cookie to the store. `false` when it refused with an error.
    fn set(&self, cookie: &wry::cookie::Cookie<'static>) -> bool;
    /// Remove one cookie. Stores match name, domain and path; WebKitGTK also
    /// the value.
    fn delete(&self, cookie: &wry::cookie::Cookie<'static>);
    /// The cookies the store would send to `url`, or `None` if it cannot say.
    fn read(&self, url: &str) -> Option<Vec<wry::cookie::Cookie<'static>>>;
}

/// A kept-profile view's cookie store through wry.
pub(super) struct WryJar<'a>(pub(super) &'a wry::WebView);

impl CookieJar for WryJar<'_> {
    fn set(&self, cookie: &wry::cookie::Cookie<'static>) -> bool {
        self.0.set_cookie(cookie).is_ok()
    }

    fn delete(&self, cookie: &wry::cookie::Cookie<'static>) {
        let _ = self.0.delete_cookie(cookie);
    }

    #[cfg(not(target_os = "macos"))]
    fn read(&self, url: &str) -> Option<Vec<wry::cookie::Cookie<'static>>> {
        self.0.cookies_for_url(url).ok()
    }

    /// wry's WKWebView `cookies_for_url` compares against the URL's domain,
    /// which an IPv4 URL has none of, so match the URL's host here. A
    /// subdomain URL gets nothing: through wry, WKWebView cannot tell a host
    /// cookie from a domain cookie (see the feature file).
    #[cfg(target_os = "macos")]
    fn read(&self, url: &str) -> Option<Vec<wry::cookie::Cookie<'static>>> {
        let host = tauri::Url::parse(url).ok()?.host_str()?.to_owned();
        let all = self.0.cookies().ok()?;
        Some(
            all.into_iter()
                .filter(|each| each.domain() == Some(host.as_str()))
                .collect(),
        )
    }
}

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

    /// Apply the end of `run`. `with_jar` lends the kept profile's cookie
    /// store, preferring a waiting view's, and answers [`ApplyFault::NotSet`]
    /// when no kept-profile view is open. The wry calls inside it spin the
    /// main loop, so navigations can run meanwhile; the desk holds the run as
    /// applying until it ends, and the views that navigated meanwhile reload
    /// with the others.
    pub(super) fn settle(
        &self,
        run: RunId,
        output: Result<Zeroizing<Vec<u8>>, RunFault>,
        with_jar: impl FnOnce(
            &[HelperSurface],
            &dyn Fn(&dyn CookieJar) -> Result<(), ApplyFault>,
        ) -> Result<(), ApplyFault>,
        mut reload: impl FnMut(&HelperSurface, &[HelperHost]),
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
            Finished::Failed {
                hosts,
                names,
                fault,
            } => {
                for host in &hosts {
                    for name in &names {
                        write_audit(root.as_deref(), host, name, CookieAudit::Failed(fault));
                    }
                }
            }
            Finished::Inject(injection) => match apply(root.as_deref(), &injection, with_jar) {
                Ok(()) => {
                    let later = match self.desk.try_borrow_mut() {
                        Ok(mut desk) => desk.applied(injection.run, self.now()),
                        Err(_) => None,
                    };
                    if let Some(later) = later {
                        let mut views = injection.waiting.clone();
                        views.extend(
                            later
                                .into_iter()
                                .filter(|view| !injection.waiting.contains(view)),
                        );
                        for view in &views {
                            reload(view, &injection.hosts);
                        }
                    }
                }
                Err(fault) => {
                    if let Ok(mut desk) = self.desk.try_borrow_mut() {
                        desk.not_applied(injection.run, fault, self.now());
                    }
                }
            },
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

/// Every (host, cookie) pair of `injection`, host by host.
fn pairs(
    injection: &Injection<HelperSurface>,
) -> impl Iterator<Item = (&HelperHost, &InjectedCookie)> {
    injection
        .hosts
        .iter()
        .flat_map(|host| injection.cookies.iter().map(move |each| (host, each)))
}

/// Write every audit line, then set every cookie, read each back, or delete
/// every declared cookie on every host (see `BrowserCookieSet.tla`).
/// Nothing is set until every line is written.
fn apply(
    root: Option<&Path>,
    injection: &Injection<HelperSurface>,
    with_jar: impl FnOnce(
        &[HelperSurface],
        &dyn Fn(&dyn CookieJar) -> Result<(), ApplyFault>,
    ) -> Result<(), ApplyFault>,
) -> Result<(), ApplyFault> {
    let total = injection.hosts.len() * injection.cookies.len();
    let written = pairs(injection)
        .take_while(|(host, each)| write_audit(root, host, &each.name, CookieAudit::Setting))
        .count();
    if written < total {
        for (host, each) in pairs(injection).take(written) {
            write_audit(
                root,
                host,
                &each.name,
                CookieAudit::Failed(RunFault::NotSet),
            );
        }
        return Err(ApplyFault::NotSet);
    }
    let built: Vec<_> = pairs(injection)
        .map(|(host, each)| (host.clone(), cookie(host, each, injection.max_age)))
        .collect();
    // The result lines are written while the store is still lent, so a line
    // that cannot be written undoes the cookies like any other failure.
    let stored = with_jar(&injection.waiting, &|jar| {
        put_all(jar, injection, &built)?;
        let recorded = pairs(injection)
            .take_while(|(host, each)| write_audit(root, host, &each.name, CookieAudit::Set))
            .count();
        if recorded < total {
            clear(jar, injection, &built);
            return Err(ApplyFault::NotSet);
        }
        Ok(())
    });
    if let Err(fault) = stored {
        for (host, each) in pairs(injection) {
            write_audit(root, host, &each.name, CookieAudit::Failed(fault.code()));
        }
        return Err(fault);
    }
    Ok(())
}

type Built = (HelperHost, wry::cookie::Cookie<'static>);

/// Set every cookie, then read every host back. On a refusal or a mismatch,
/// delete every declared cookie on every host.
fn put_all(
    jar: &dyn CookieJar,
    injection: &Injection<HelperSurface>,
    built: &[Built],
) -> Result<(), ApplyFault> {
    let outcome = if !built.iter().all(|(_, each)| jar.set(each)) {
        Err(ApplyFault::NotSet)
    } else if !injection
        .hosts
        .iter()
        .all(|host| read_back(jar, host, built))
    {
        Err(ApplyFault::NotStored)
    } else {
        Ok(())
    };
    if outcome.is_err() {
        clear(jar, injection, built);
    }
    outcome
}

/// Delete every declared cookie on every listed host, whatever run left it.
/// WebKitGTK deletes a cookie only when the value matches, so each cookie is
/// first overwritten with this run's value (a set replaces any value under
/// the same name, domain and path), then deleted with it; what the store
/// still returns is deleted too. A cookie the store widened to a domain
/// cookie is out of reach: wry passes the domain without its leading dot.
fn clear(jar: &dyn CookieJar, injection: &Injection<HelperSurface>, built: &[Built]) {
    for (_, each) in built {
        jar.set(each);
        jar.delete(each);
    }
    for host in &injection.hosts {
        let Some(stored) = jar.read(&host_url(host)) else {
            continue;
        };
        for kept in stored.iter().filter(|kept| {
            kept.domain() == Some(host.as_str())
                && kept.path() == Some("/")
                && injection
                    .cookies
                    .iter()
                    .any(|each| kept.name() == each.name)
        }) {
            jar.delete(kept);
        }
    }
}

fn host_url(host: &HelperHost) -> String {
    format!("https://{}/", host.as_str())
}

/// A label no real host uses, to ask the store which cookies a subdomain of
/// a listed host would get.
const SUBDOMAIN_PROBE: &str = "nessa-host-only-check";

/// Whether the store holds every cookie built for `host` with its name,
/// value, domain, path and `Secure` flag, and gives none of them to a
/// subdomain: what a `__Host-` name needs, checked for every name. The
/// `cookie` crate drops a leading dot from a read-back domain, so the
/// subdomain read is what tells a host cookie from a domain cookie.
fn read_back(jar: &dyn CookieJar, host: &HelperHost, built: &[Built]) -> bool {
    let mine: Vec<_> = built
        .iter()
        .filter(|(at, _)| at == host)
        .map(|(_, each)| each)
        .collect();
    let Some(stored) = jar.read(&host_url(host)) else {
        return false;
    };
    let all_here = mine.iter().all(|each| {
        stored.iter().any(|kept| {
            kept.name() == each.name()
                && kept.value() == each.value()
                && kept.domain() == each.domain()
                && kept.path() == each.path()
                && kept.secure() == each.secure()
        })
    });
    if !all_here {
        return false;
    }
    if host.is_ipv4() {
        return true;
    }
    match jar.read(&format!("https://{SUBDOMAIN_PROBE}.{}/", host.as_str())) {
        Some(below) => !below.iter().any(|kept| {
            mine.iter()
                .any(|each| kept.name() == each.name() && kept.value() == each.value())
        }),
        None => false,
    }
}

fn cookie(host: &HelperHost, each: &InjectedCookie, max_age: u32) -> wry::cookie::Cookie<'static> {
    let same_site = match each.same_site {
        SameSite::None => wry::cookie::SameSite::None,
        SameSite::Lax => wry::cookie::SameSite::Lax,
        SameSite::Strict => wry::cookie::SameSite::Strict,
    };
    wry::cookie::Cookie::build((each.name.clone(), each.value.clone()))
        .domain(host.as_str().to_owned())
        .path("/")
        .secure(true)
        .http_only(each.http_only)
        .same_site(same_site)
        .max_age(wry::cookie::time::Duration::seconds(i64::from(max_age)))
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

fn write_audit(root: Option<&Path>, host: &HelperHost, name: &str, result: CookieAudit) -> bool {
    append_audit_line(root, AUDIT_FILE, &encode_cookie_audit(host, name, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell as Cell;
    use std::rc::Rc;
    use std::sync::Mutex;

    const TOKEN: &str = "tok-5b1d0e";
    const OUTPUT: &str = "session=s-41\n__Host-session=h-42\ndevice_posture=tok-5b1d0e\n";
    const NAMES: [&str; 3] = ["session", "__Host-session", "device_posture"];
    const HOSTS: [&str; 2] = ["sso.example.com", "login.example.com"];

    struct Scripted(Mutex<Vec<Result<Vec<u8>, RunFault>>>);

    impl HelperRunner for Scripted {
        fn run(&self, _: &str, _: &[String]) -> Result<Zeroizing<Vec<u8>>, RunFault> {
            self.0.lock().expect("lock").remove(0).map(Zeroizing::new)
        }

        fn present(&self, _: &str) -> bool {
            false
        }
    }

    /// A store keyed by (domain, path, name), like the platform stores. It
    /// can refuse a name with an error, keep nothing for a name while
    /// reporting success, or store a name as a domain cookie.
    #[derive(Default)]
    struct FakeJar {
        kept: Cell<Vec<wry::cookie::Cookie<'static>>>,
        refuse: Option<&'static str>,
        /// Refuses this name once, then takes it.
        refuse_once: Cell<Option<&'static str>>,
        /// Every read fails.
        blind: bool,
        drop: Option<&'static str>,
        widen: Option<&'static str>,
        widened: Cell<Vec<String>>,
        sets: Cell<usize>,
        /// Runs inside each set, as the main loop does while wry waits.
        during: Option<Box<dyn Fn()>>,
    }

    fn same_key(a: &wry::cookie::Cookie<'static>, b: &wry::cookie::Cookie<'static>) -> bool {
        a.name() == b.name() && a.path() == b.path() && a.domain() == b.domain()
    }

    impl FakeJar {
        fn names_on(&self, host: &str) -> Vec<String> {
            self.kept
                .borrow()
                .iter()
                .filter(|each| each.domain() == Some(host))
                .map(|each| each.name().to_owned())
                .collect()
        }
    }

    impl CookieJar for FakeJar {
        fn set(&self, cookie: &wry::cookie::Cookie<'static>) -> bool {
            *self.sets.borrow_mut() += 1;
            if let Some(during) = &self.during {
                during();
            }
            if self.refuse == Some(cookie.name()) {
                return false;
            }
            if *self.refuse_once.borrow() == Some(cookie.name()) {
                *self.refuse_once.borrow_mut() = None;
                return false;
            }
            if self.drop == Some(cookie.name()) {
                return true;
            }
            self.kept
                .borrow_mut()
                .retain(|each| !same_key(each, cookie));
            if self.widen == Some(cookie.name()) {
                self.widened.borrow_mut().push(cookie.name().to_owned());
            }
            self.kept.borrow_mut().push(cookie.clone());
            true
        }

        fn delete(&self, cookie: &wry::cookie::Cookie<'static>) {
            // Like libsoup: only a cookie with the same value is deleted. A
            // widened (domain) cookie cannot be named through wry at all.
            let widened = self.widened.borrow().contains(&cookie.name().to_owned());
            self.kept.borrow_mut().retain(|each| {
                widened || !(same_key(each, cookie) && each.value() == cookie.value())
            });
        }

        /// Like the platform stores: a host cookie goes to its host only, a
        /// domain cookie also to its subdomains. `domain()` hides the
        /// leading dot, as the `cookie` crate does.
        fn read(&self, url: &str) -> Option<Vec<wry::cookie::Cookie<'static>>> {
            if self.blind {
                return None;
            }
            let host = tauri::Url::parse(url).ok()?.host_str()?.to_owned();
            let domain_of = |each: &&wry::cookie::Cookie<'static>| {
                self.widened.borrow().contains(&each.name().to_owned())
            };
            Some(
                self.kept
                    .borrow()
                    .iter()
                    .filter(|each| {
                        let base = each.domain().unwrap_or_default();
                        host == base || (domain_of(each) && host.ends_with(&format!(".{base}")))
                    })
                    .cloned()
                    .collect(),
            )
        }
    }

    fn new_session(root: &Path) -> CookieHelperSession {
        let text = serde_json::json!({ "cookieHelpers": [{
            "hosts": HOSTS,
            "command": "/usr/local/bin/sso-cookie-helper",
            "args": ["cookies"],
            "cookies": [
                { "name": "session", "sameSite": "none", "httpOnly": true },
                { "name": "__Host-session", "sameSite": "none", "httpOnly": true },
                { "name": "device_posture", "sameSite": "lax", "httpOnly": false }
            ],
            "cacheSeconds": 900
        }] })
        .to_string();
        let decoded = nessa_browser_policy::decode_enterprise_auth(&text);
        assert!(decoded.faults().is_empty());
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

    /// Run one helper to the end against `jar`; the views reloaded.
    fn settle_into(
        session: &CookieHelperSession,
        jar: &FakeJar,
        output: Result<&str, RunFault>,
    ) -> Vec<HelperSurface> {
        let run = start(session, HelperSurface::Tab("web:1".to_owned()));
        let mut reloaded = Vec::new();
        session.settle(
            run,
            output.map(|text| Zeroizing::new(text.as_bytes().to_vec())),
            |_, apply| apply(jar),
            |surface, _| reloaded.push(surface.clone()),
        );
        reloaded
    }

    fn audit(dir: &Path) -> Vec<serde_json::Value> {
        std::fs::read_to_string(dir.join(AUDIT_FILE))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let wrapped: serde_json::Value = serde_json::from_str(line).expect("json");
                wrapped["record"].clone()
            })
            .collect()
    }

    fn results(lines: &[serde_json::Value], result: &str) -> usize {
        lines.iter().filter(|line| line["result"] == result).count()
    }

    /// A new helper list starts the helper cold, as a passed cache would.
    fn expire(session: &CookieHelperSession, root: &Path) {
        let fresh = new_session(root);
        let helpers = fresh.desk.borrow().clone();
        *session.desk.borrow_mut() = helpers;
    }

    #[test]
    fn spec_bcookie_004_audit_without_value() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        let reloaded = settle_into(&session, &jar, Ok(OUTPUT));
        assert_eq!(reloaded, vec![HelperSurface::Tab("web:1".to_owned())]);
        let lines = audit(dir.path());
        assert_eq!(lines.len(), 2 * HOSTS.len() * NAMES.len());
        assert_eq!(results(&lines, "setting"), 6);
        assert_eq!(results(&lines, "set"), 6);
        assert!(lines[..6].iter().all(|line| line["result"] == "setting"));
        for host in HOSTS {
            for name in NAMES {
                assert!(lines
                    .iter()
                    .any(|line| line["host"] == host && line["cookie"] == name));
            }
        }
        let raw = std::fs::read_to_string(dir.path().join(AUDIT_FILE)).expect("audit");
        for value in ["s-41", "h-42", TOKEN] {
            assert!(!raw.contains(value));
        }
        assert_eq!(session.rows()[0].state, HelperState::Missing);
    }

    #[test]
    fn spec_bcookie_008_host_only_read_back() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        settle_into(&session, &jar, Ok(OUTPUT));
        for host in HOSTS {
            let kept = jar.read(&format!("https://{host}/")).expect("read");
            assert_eq!(kept.len(), 3);
            for each in &kept {
                assert_eq!(each.domain(), Some(host));
                assert_eq!(each.path(), Some("/"));
                assert_eq!(each.secure(), Some(true));
            }
            let host_session = kept
                .iter()
                .find(|each| each.name() == "__Host-session")
                .expect("__Host-");
            assert_eq!(host_session.value(), "h-42");
            assert_eq!(host_session.http_only(), Some(true));
            let posture = kept
                .iter()
                .find(|each| each.name() == "device_posture")
                .expect("posture");
            assert_eq!(posture.http_only(), Some(false));
            assert_eq!(posture.same_site(), Some(wry::cookie::SameSite::Lax));
        }

        // A store that keeps the __Host- cookie as a domain cookie (its
        // subdomains get it) fails the run. The other cookies are deleted;
        // the widened one is out of reach through wry and stays until it
        // expires (the documented limit).
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar {
            widen: Some("__Host-session"),
            ..FakeJar::default()
        };
        assert!(settle_into(&session, &jar, Ok(OUTPUT)).is_empty());
        let left: Vec<_> = jar
            .kept
            .borrow()
            .iter()
            .map(|each| each.name().to_owned())
            .collect();
        assert_eq!(left, vec!["__Host-session", "__Host-session"]);
        let lines = audit(dir.path());
        assert_eq!(results(&lines, "notStored"), 6);
        assert_eq!(
            session.desk.borrow().status()[0].last_fault,
            Some(RunFault::NotStored)
        );
    }

    #[test]
    fn spec_bcookie_007_partial_set_removes_all() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        settle_into(&session, &jar, Ok(OUTPUT));
        assert_eq!(jar.kept.borrow().len(), 6);

        // A later run whose last cookie the store refuses: the earlier
        // run's cookies must not stay beside the missing one.
        expire(&session, dir.path());
        let refusing = FakeJar {
            kept: Cell::new(jar.kept.borrow().clone()),
            refuse: Some("device_posture"),
            ..FakeJar::default()
        };
        let later = "session=s-51\n__Host-session=h-52\ndevice_posture=p-53\n";
        assert!(settle_into(&session, &refusing, Ok(later)).is_empty());
        for host in HOSTS {
            assert!(refusing.names_on(host).is_empty(), "{host}");
        }
        assert_eq!(results(&audit(dir.path()), "notSet"), 6);
        assert_eq!(
            session.desk.borrow().status()[0].last_fault,
            Some(RunFault::NotSet)
        );
    }

    #[test]
    fn spec_bcookie_007_unreadable_store_still_clears_old_values() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        settle_into(&session, &jar, Ok(OUTPUT));
        expire(&session, dir.path());
        // The store deletes only by matching value and cannot be read, and
        // refuses one cookie once: overwriting before deleting still clears
        // the earlier run's values on every host.
        let flaky = FakeJar {
            kept: Cell::new(jar.kept.borrow().clone()),
            refuse_once: Cell::new(Some("device_posture")),
            blind: true,
            ..FakeJar::default()
        };
        let later = "session=s-51\n__Host-session=h-52\ndevice_posture=p-53\n";
        assert!(settle_into(&session, &flaky, Ok(later)).is_empty());
        assert!(flaky.kept.borrow().is_empty(), "{:?}", flaky.kept.borrow());
        assert_eq!(results(&audit(dir.path()), "notSet"), 6);
    }

    #[test]
    fn spec_bcookie_007_store_that_keeps_refusing_and_cannot_be_read() {
        // The documented limit: a store that refuses one cookie every time
        // and cannot be read keeps that name's older value, since the
        // overwrite before the delete is refused too.
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        settle_into(&session, &jar, Ok(OUTPUT));
        expire(&session, dir.path());
        let stubborn = FakeJar {
            kept: Cell::new(jar.kept.borrow().clone()),
            refuse: Some("device_posture"),
            blind: true,
            ..FakeJar::default()
        };
        let later = "session=s-51\n__Host-session=h-52\ndevice_posture=p-53\n";
        assert!(settle_into(&session, &stubborn, Ok(later)).is_empty());
        let left: Vec<_> = stubborn
            .kept
            .borrow()
            .iter()
            .map(|each| (each.name().to_owned(), each.value().to_owned()))
            .collect();
        assert_eq!(
            left,
            vec![
                ("device_posture".to_owned(), TOKEN.to_owned()),
                ("device_posture".to_owned(), TOKEN.to_owned()),
            ]
        );
    }

    #[test]
    fn spec_bcookie_004_unwritten_result_line_undoes_the_cookies() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let audit_file = dir.path().join(AUDIT_FILE);
        let lines_before_set = Rc::new(Cell::new(0usize));
        let watch = Rc::clone(&lines_before_set);
        // Once every `setting` line is written and the first cookie is
        // being set, the audit file becomes unwritable.
        let path = audit_file.clone();
        let jar = FakeJar {
            during: Some(Box::new(move || {
                if *watch.borrow() == 0 {
                    *watch.borrow_mut() = std::fs::read_to_string(&path)
                        .map(|text| text.lines().count())
                        .unwrap_or(0);
                    let _ = std::fs::remove_file(&path);
                    let _ = std::fs::create_dir(&path);
                }
            })),
            ..FakeJar::default()
        };
        assert!(settle_into(&session, &jar, Ok(OUTPUT)).is_empty());
        assert_eq!(*lines_before_set.borrow(), 6);
        assert!(jar.kept.borrow().is_empty());
        assert_eq!(
            session.desk.borrow().status()[0].last_fault,
            Some(RunFault::NotSet)
        );
    }

    #[test]
    fn spec_bcookie_007_silent_drop_removes_all() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar {
            drop: Some("session"),
            ..FakeJar::default()
        };
        assert!(settle_into(&session, &jar, Ok(OUTPUT)).is_empty());
        assert_eq!(
            *jar.sets.borrow(),
            12,
            "six sets, then six overwrites before deleting"
        );
        assert!(jar.kept.borrow().is_empty());
        assert_eq!(results(&audit(dir.path()), "notStored"), 6);
    }

    #[test]
    fn spec_bcookie_002_navigation_during_apply_reloads_after() {
        let dir = tempfile::tempdir().expect("dir");
        let session = Rc::new(new_session(dir.path()));
        let inner = Rc::clone(&session);
        let answers = Rc::new(Cell::new(Vec::new()));
        let seen = Rc::clone(&answers);
        let jar = FakeJar {
            during: Some(Box::new(move || {
                let now = inner.now();
                if let Ok(mut desk) = inner.desk.try_borrow_mut() {
                    let answer = desk.navigate(
                        HelperSurface::Popup("web:9".to_owned()),
                        "https://login.example.com/",
                        now,
                    );
                    seen.borrow_mut().push(answer);
                }
            })),
            ..FakeJar::default()
        };
        let reloaded = settle_into(&session, &jar, Ok(OUTPUT));
        assert!(answers
            .borrow()
            .iter()
            .all(|answer| *answer == Navigated::Waiting));
        assert_eq!(
            reloaded,
            vec![
                HelperSurface::Tab("web:1".to_owned()),
                HelperSurface::Popup("web:9".to_owned()),
            ]
        );
    }

    #[test]
    fn spec_bcookie_008_ipv4_host_needs_no_subdomain_read() {
        let dir = tempfile::tempdir().expect("dir");
        let text = serde_json::json!({ "cookieHelpers": [{
            "hosts": ["10.0.0.7"],
            "command": "/usr/local/bin/sso-cookie-helper",
            "cookies": [{ "name": "__Host-session", "sameSite": "lax", "httpOnly": true }],
            "cacheSeconds": 60
        }] })
        .to_string();
        let decoded = nessa_browser_policy::decode_enterprise_auth(&text);
        assert!(decoded.faults().is_empty());
        let session = CookieHelperSession::new(Arc::new(Scripted(Mutex::new(Vec::new()))));
        session.reload(dir.path(), decoded.cookie_helpers().clone());
        let now = session.now();
        let Navigated::Start(run) = session.desk.borrow_mut().navigate(
            HelperSurface::Tab("web:5".to_owned()),
            "https://10.0.0.7/",
            now,
        ) else {
            panic!("expected a start");
        };
        let jar = FakeJar::default();
        let mut reloaded = 0;
        session.settle(
            run.run,
            Ok(Zeroizing::new(b"__Host-session=ip-1".to_vec())),
            |_, apply| apply(&jar),
            |_, _| reloaded += 1,
        );
        assert_eq!(reloaded, 1);
        assert_eq!(jar.names_on("10.0.0.7"), vec!["__Host-session"]);
    }

    #[test]
    fn spec_bcookie_004_unwritten_audit_stops_the_cookie() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(&dir.path().join("absent"));
        let jar = FakeJar::default();
        assert!(settle_into(&session, &jar, Ok(OUTPUT)).is_empty());
        assert_eq!(*jar.sets.borrow(), 0);
        assert_eq!(
            session.desk.borrow().status()[0].last_fault,
            Some(RunFault::NotSet)
        );
    }

    #[test]
    fn spec_bcookie_004_no_kept_view_sets_nothing() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let run = start(&session, HelperSurface::Tab("web:3".to_owned()));
        let mut reloaded = false;
        session.settle(
            run,
            Ok(Zeroizing::new(OUTPUT.as_bytes().to_vec())),
            |_, _| Err(ApplyFault::NotSet),
            |_, _| reloaded = true,
        );
        assert!(!reloaded);
        let lines = audit(dir.path());
        assert_eq!(results(&lines, "notSet"), 6);
    }

    #[test]
    fn spec_bcookie_004_failed_run_is_audited() {
        let dir = tempfile::tempdir().expect("dir");
        let session = new_session(dir.path());
        let jar = FakeJar::default();
        assert!(settle_into(&session, &jar, Err(RunFault::Timeout)).is_empty());
        assert_eq!(*jar.sets.borrow(), 0);
        let lines = audit(dir.path());
        assert_eq!(results(&lines, "timeout"), 6);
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
