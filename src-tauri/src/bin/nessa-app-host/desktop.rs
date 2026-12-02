//! What this app has up on the computer: its notices and its one tray item.
//!
//! ```text
//! page ── POST /.nessa/desktop ──▶ AppDesktop::call ─┐
//! grants watch (grants.json) ──▶ AppDesktop::apply ──┤ one lock
//! system click ──▶ notice_clicked / tray_picked ─────┤
//! quitting ──▶ leave ────────────────────────────────┘
//!                     NoticeCenter (nessa-desktop-notices), Tray, Page
//! ```
//!
//! This is the one owner of what the app has up. Every call runs under one
//! lock, system calls included, so a revoke applied after a post finds that
//! post and takes it back, and a post waiting behind a revoke is refused. A
//! click the system hands over late reaches the page only for a notice still
//! up and granted, or a pick from the tray menu that is up now. Whether the
//! app may do any of it is Cedar's (`AppDesktopPolicyEvaluator`), asked with
//! the grants file's facts on every call. The spec is
//! `docs/state/services/host/apps/app-desktop-grants.md`.
//!
//! The main thread never takes the lock: the tray adapter waits on it.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use nessa_app_package::{
    AppDesktopPolicyEvaluator, DesktopAction, DesktopCall, DesktopDecision, DesktopFacts,
    DesktopGrants, DesktopRequest, RateWindow, TrayItem, MAX_NOTICES_UP, NOTICES_PER_WINDOW,
    RATE_WINDOW, TRAY_CHANGES_PER_WINDOW,
};
use nessa_desktop_notices::{Notice, NoticeAccess, NoticeCenter, NoticeId};
use serde_json::{json, Value};

/// The app's tray item in the menu bar or notification area.
pub(crate) trait Tray: Send + Sync {
    /// Show it, or replace the one up, with menu `generation`.
    fn show(&self, generation: u64, tooltip: &str, items: &[TrayItem]) -> Result<(), String>;
    fn clear(&self);
}

/// The app's window.
pub(crate) trait Page: Send + Sync {
    /// Bring the window forward and hand its page `event`.
    fn deliver(&self, event: Value);
}

/// Now, for the rate windows.
pub(crate) trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// This computer's grants for the app, as Nessa last wrote them.
pub(crate) trait GrantsSource: Send + Sync {
    /// The grants now: none when there are none, or they do not read.
    fn read(&self) -> Option<DesktopGrants>;
}

/// Why the host asked Cedar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DecisionCause {
    /// The app's page asked to act.
    PageAsked,
    /// The app started, and its program would run.
    Started,
    /// The grants changed while it ran, and what it had up was taken back.
    GrantsChanged,
}

impl DecisionCause {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::PageAsked => "pageAsked",
            Self::Started => "started",
            Self::GrantsChanged => "grantsChanged",
        }
    }
}

/// One answer Cedar gave for the running bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Decision {
    pub(crate) app: String,
    pub(crate) digest: String,
    pub(crate) action: DesktopAction,
    pub(crate) allowed: bool,
    pub(crate) cause: DecisionCause,
}

/// Where each decision is kept before the app acts on it.
pub(crate) trait DecisionAudit: Send + Sync {
    fn record(&self, decision: &Decision) -> Result<(), String>;
}

/// What a decision came to once it was kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    Allowed,
    Denied,
    /// Allowed, but the decision could not be kept: nothing is done.
    Unrecorded,
}

/// The bytes that run, as Cedar is told of them.
pub(crate) struct Running {
    pub(crate) app: String,
    pub(crate) digest: String,
    pub(crate) asks: BTreeSet<DesktopRequest>,
}

impl Running {
    /// Whether Cedar lets these bytes take `action` under `grants`.
    pub(crate) fn allows(
        &self,
        policy: &dyn AppDesktopPolicyEvaluator,
        grants: Option<&DesktopGrants>,
        action: DesktopAction,
    ) -> bool {
        let facts = DesktopFacts {
            app: &self.app,
            digest: &self.digest,
            asks: &self.asks,
            grants,
        };
        policy.decide(&facts, action) == DesktopDecision::Allow
    }

    /// Cedar's answer for `action` under `grants`, kept in `audit` first. A
    /// deny that cannot be kept is still a deny.
    pub(crate) fn decide(
        &self,
        policy: &dyn AppDesktopPolicyEvaluator,
        audit: &dyn DecisionAudit,
        grants: Option<&DesktopGrants>,
        action: DesktopAction,
        cause: DecisionCause,
    ) -> Verdict {
        let allowed = self.allows(policy, grants, action);
        let kept = audit.record(&Decision {
            app: self.app.clone(),
            digest: self.digest.clone(),
            action,
            allowed,
            cause,
        });
        if let Err(error) = &kept {
            eprintln!("nessa-app-host: a decision was not kept: {error}");
        }
        match (allowed, kept) {
            (false, _) => Verdict::Denied,
            (true, Ok(())) => Verdict::Allowed,
            (true, Err(_)) => Verdict::Unrecorded,
        }
    }
}

/// A notice of the app's that may be on screen.
struct Up {
    tag: String,
    id: NoticeId,
    /// Posted under a grant that still holds. False for one a revoke could
    /// not take back: it is still the app's, counts toward the limit, hears
    /// no clicks, and is tried again with each read of the grants.
    live: bool,
}

struct State {
    /// This computer's grants file, as last applied.
    grants: Option<DesktopGrants>,
    /// Every notice of the app's that may be up, oldest first: the one list
    /// the limit, clicks, revokes and quitting all read.
    up: Vec<Up>,
    /// The tray menu up, by its generation.
    tray: Option<u64>,
    generation: u64,
    notices: RateWindow,
    tray_changes: RateWindow,
    leaving: bool,
}

pub(crate) struct AppDesktop {
    running: Running,
    policy: Arc<dyn AppDesktopPolicyEvaluator>,
    audit: Arc<dyn DecisionAudit>,
    center: Arc<dyn NoticeCenter>,
    tray: Arc<dyn Tray>,
    page: Arc<dyn Page>,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    /// Whether this run asked the system to allow notices, so a prompt the
    /// person left alone is not raised again with every post.
    asked: AtomicBool,
}

fn refused(reason: &str) -> Value {
    json!({ "refused": reason })
}

fn done() -> Value {
    json!({ "ok": true })
}

impl AppDesktop {
    /// Starts with nothing granted and nothing up: whatever an earlier run
    /// left up is taken back, where the system can find it.
    pub(crate) fn start(
        running: Running,
        policy: Arc<dyn AppDesktopPolicyEvaluator>,
        audit: Arc<dyn DecisionAudit>,
        center: Arc<dyn NoticeCenter>,
        tray: Arc<dyn Tray>,
        page: Arc<dyn Page>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        if let Err(error) = center.withdraw_all() {
            eprintln!("nessa-app-host: an earlier run's notices may still be up: {error}");
        }
        Self {
            running,
            policy,
            audit,
            center,
            tray,
            page,
            clock,
            state: Mutex::new(State {
                grants: None,
                up: Vec::new(),
                tray: None,
                generation: 0,
                notices: RateWindow::new(NOTICES_PER_WINDOW, RATE_WINDOW),
                tray_changes: RateWindow::new(TRAY_CHANGES_PER_WINDOW, RATE_WINDOW),
                leaving: false,
            }),
            asked: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Each step leaves the state whole before it calls out.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether Cedar lets the app take `action` under `grants`.
    fn allows(&self, grants: Option<&DesktopGrants>, action: DesktopAction) -> bool {
        self.running.allows(self.policy.as_ref(), grants, action)
    }

    fn decide(
        &self,
        grants: Option<&DesktopGrants>,
        action: DesktopAction,
        cause: DecisionCause,
    ) -> Verdict {
        self.running.decide(
            self.policy.as_ref(),
            self.audit.as_ref(),
            grants,
            action,
            cause,
        )
    }

    /// Read `source` once and act on it. False when the app runs its own
    /// program (`program`) and may no longer: the app is to end. The read
    /// is made outside the lock, so a slow one holds up no call.
    pub(crate) fn watch(&self, source: &dyn GrantsSource, program: bool) -> bool {
        let grants = source.read();
        if program && !self.allows(grants.as_ref(), DesktopAction::RunLocalCode) {
            self.decide(
                grants.as_ref(),
                DesktopAction::RunLocalCode,
                DecisionCause::GrantsChanged,
            );
            return false;
        }
        self.apply(grants);
        true
    }

    /// Act on the grants file from now: what it no longer allows goes at once.
    pub(crate) fn apply(&self, grants: Option<DesktopGrants>) {
        let mut state = self.lock();
        if state.leaving {
            return;
        }
        state
            .up
            .retain(|up| up.live || self.center.withdraw(&up.id).is_err());
        if state.grants == grants {
            return;
        }
        if !self.allows(grants.as_ref(), DesktopAction::Notify) && state.up.iter().any(|up| up.live)
        {
            // Taken back whether or not the decision is kept.
            self.decide(
                grants.as_ref(),
                DesktopAction::Notify,
                DecisionCause::GrantsChanged,
            );
            state.up.retain_mut(|up| {
                up.live = false;
                self.center.withdraw(&up.id).is_err()
            });
        }
        if !self.allows(grants.as_ref(), DesktopAction::ShowTray) && state.tray.take().is_some() {
            self.tray.clear();
            self.decide(
                grants.as_ref(),
                DesktopAction::ShowTray,
                DecisionCause::GrantsChanged,
            );
        }
        state.grants = grants;
    }

    /// What the page asked, answered as the page reads it.
    pub(crate) fn call(&self, call: DesktopCall) -> Value {
        if matches!(call, DesktopCall::Notify(_)) {
            self.ask_once();
        }
        let mut state = self.lock();
        if state.leaving {
            return refused("leaving");
        }
        match call {
            DesktopCall::Granted => json!({
                "notifications": self.allows(state.grants.as_ref(), DesktopAction::Notify),
                "tray": self.allows(state.grants.as_ref(), DesktopAction::ShowTray),
                "notificationsSupported": self.center.access() != NoticeAccess::Unsupported,
            }),
            DesktopCall::Notify(notice) => {
                let tag = notice.tag().as_str().to_owned();
                match self.decide(
                    state.grants.as_ref(),
                    DesktopAction::Notify,
                    DecisionCause::PageAsked,
                ) {
                    Verdict::Allowed => {}
                    Verdict::Denied => return refused("not_granted"),
                    Verdict::Unrecorded => return refused("unrecorded"),
                }
                match self.center.access() {
                    NoticeAccess::Unsupported => return refused("unsupported"),
                    NoticeAccess::Denied => return refused("denied"),
                    NoticeAccess::NotAsked | NoticeAccess::Allowed => {}
                }
                let now = self.clock.now();
                if !state.notices.admit(now) {
                    return refused("too_fast");
                }
                let Ok(id) = NoticeId::new("nessa.app", &[&tag], &tag) else {
                    return refused("bad_tag");
                };
                // A full list makes room by taking back the oldest first: one
                // the person dismissed long ago is not held against the app.
                // One the system would not take back stays this app's, and
                // the new notice waits.
                if !state.up.iter().any(|up| up.tag == tag) && state.up.len() >= MAX_NOTICES_UP {
                    if self.center.withdraw(&state.up[0].id).is_err() {
                        return refused("system");
                    }
                    state.up.remove(0);
                }
                // A post the system did not confirm may still show: it stays
                // this app's, not live, until the system lets it go.
                let posted =
                    self.center
                        .post(&Notice::new(id.clone(), notice.title(), notice.body()));
                state.up.retain(|up| up.tag != tag);
                state.up.push(Up {
                    tag,
                    id,
                    live: posted.is_ok(),
                });
                match posted {
                    Ok(()) => done(),
                    Err(_) => refused("system"),
                }
            }
            DesktopCall::Withdraw(tag) => {
                let Some(at) = state.up.iter().position(|up| up.tag == tag.as_str()) else {
                    return done();
                };
                match self.center.withdraw(&state.up[at].id) {
                    Ok(()) => {
                        state.up.remove(at);
                        done()
                    }
                    Err(_) => refused("system"),
                }
            }
            DesktopCall::SetTray(menu) => {
                match self.decide(
                    state.grants.as_ref(),
                    DesktopAction::ShowTray,
                    DecisionCause::PageAsked,
                ) {
                    Verdict::Allowed => {}
                    Verdict::Denied => return refused("not_granted"),
                    Verdict::Unrecorded => return refused("unrecorded"),
                }
                let now = self.clock.now();
                if !state.tray_changes.admit(now) {
                    return refused("too_fast");
                }
                let generation = state.generation + 1;
                match self.tray.show(generation, menu.tooltip(), menu.items()) {
                    Ok(()) => {
                        state.generation = generation;
                        state.tray = Some(generation);
                        done()
                    }
                    Err(_) => refused("system"),
                }
            }
            DesktopCall::ClearTray => {
                if state.tray.take().is_some() {
                    self.tray.clear();
                }
                done()
            }
        }
    }

    /// Where the system asks before it shows notices, ask the first time
    /// the app posts one, outside the lock: the person may take a while.
    fn ask_once(&self) {
        let allowed = {
            let state = self.lock();
            self.allows(state.grants.as_ref(), DesktopAction::Notify)
        };
        if allowed
            && self.center.access() == NoticeAccess::NotAsked
            && !self.asked.swap(true, Ordering::Relaxed)
        {
            self.center.ask();
        }
    }

    /// The person clicked the notice `tag`: the page hears of it only while
    /// it is up and notifications are granted.
    pub(crate) fn notice_clicked(&self, tag: &str) {
        let state = self.lock();
        if !state.leaving
            && state.up.iter().any(|up| up.live && up.tag == tag)
            && self.allows(state.grants.as_ref(), DesktopAction::Notify)
        {
            self.page.deliver(json!({ "kind": "notice", "tag": tag }));
        }
    }

    /// The person picked `item` from tray menu `generation`: the page hears
    /// of it only from the menu up now, while the tray is granted.
    pub(crate) fn tray_picked(&self, generation: u64, item: &str) {
        let state = self.lock();
        if !state.leaving
            && state.tray == Some(generation)
            && self.allows(state.grants.as_ref(), DesktopAction::ShowTray)
        {
            self.page.deliver(json!({ "kind": "tray", "item": item }));
        }
    }

    /// The app is quitting: every notice is taken back and nothing is posted
    /// after. The tray item goes with the process.
    pub(crate) fn leave(&self) {
        let mut state = self.lock();
        state.leaving = true;
        state.tray = None;
        let mut up = std::mem::take(&mut state.up);
        up.retain(|up| self.center.withdraw(&up.id).is_err());
        if self.center.withdraw_all().is_err() || !up.is_empty() {
            eprintln!(
                "nessa-app-host: {} notices may still be up as the app quits",
                up.len()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use nessa_app_package::{NoticeRequest, Tag, TrayMenu};

    #[derive(Default)]
    struct Recorded {
        calls: Mutex<Vec<String>>,
        access: Mutex<Option<NoticeAccess>>,
        delivered: Mutex<Vec<Value>>,
        now: Mutex<Option<Instant>>,
        stuck: AtomicBool,
        unconfirmed: AtomicBool,
        decisions: Mutex<Vec<Decision>>,
        unkept: AtomicBool,
    }

    impl Recorded {
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut *self.calls.lock().unwrap())
        }
        fn record(&self, call: String) {
            self.calls.lock().unwrap().push(call);
        }
    }

    struct Fake(Arc<Recorded>);

    impl NoticeCenter for Fake {
        fn access(&self) -> NoticeAccess {
            self.0
                .access
                .lock()
                .unwrap()
                .unwrap_or(NoticeAccess::Allowed)
        }
        fn ask(&self) -> NoticeAccess {
            self.0.record("ask".into());
            *self.0.access.lock().unwrap() = Some(NoticeAccess::Allowed);
            NoticeAccess::Allowed
        }
        fn post(&self, notice: &Notice) -> Result<(), String> {
            self.0
                .record(format!("post {} {}", notice.id().target(), notice.title()));
            if self.0.unconfirmed.load(Ordering::Relaxed) {
                return Err("no answer".into());
            }
            Ok(())
        }
        fn withdraw(&self, id: &NoticeId) -> Result<(), String> {
            self.0.record(format!("withdraw {}", id.target()));
            if self.0.stuck.load(Ordering::Relaxed) {
                return Err("stuck".into());
            }
            Ok(())
        }
        fn withdraw_all(&self) -> Result<(), String> {
            self.0.record("withdraw all".into());
            Ok(())
        }
    }

    impl DecisionAudit for Fake {
        fn record(&self, decision: &Decision) -> Result<(), String> {
            if self.0.unkept.load(Ordering::Relaxed) {
                return Err("disk full".into());
            }
            self.0.decisions.lock().unwrap().push(decision.clone());
            Ok(())
        }
    }

    impl Tray for Fake {
        fn show(&self, generation: u64, tooltip: &str, items: &[TrayItem]) -> Result<(), String> {
            self.0
                .record(format!("tray {generation} {tooltip} {}", items.len()));
            Ok(())
        }
        fn clear(&self) {
            self.0.record("tray clear".into());
        }
    }

    impl Page for Fake {
        fn deliver(&self, event: Value) {
            self.0.delivered.lock().unwrap().push(event);
        }
    }

    impl Clock for Fake {
        fn now(&self) -> Instant {
            *self.0.now.lock().unwrap().get_or_insert_with(Instant::now)
        }
    }

    const RUNS: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn desktop() -> (AppDesktop, Arc<Recorded>) {
        let recorded = Arc::new(Recorded::default());
        let desktop = AppDesktop::start(
            Running {
                app: "notes".into(),
                digest: RUNS.into(),
                asks: DesktopRequest::ALL.into(),
            },
            Arc::new(nessa_app_package::CedarAppDesktopPolicy::new().unwrap()),
            Arc::new(Fake(recorded.clone())),
            Arc::new(Fake(recorded.clone())),
            Arc::new(Fake(recorded.clone())),
            Arc::new(Fake(recorded.clone())),
            Arc::new(Fake(recorded.clone())),
        );
        assert_eq!(recorded.take(), ["withdraw all"]);
        (desktop, recorded)
    }

    fn both() -> Option<DesktopGrants> {
        granted(&DesktopRequest::ALL)
    }

    fn granted(requests: &[DesktopRequest]) -> Option<DesktopGrants> {
        Some(DesktopGrants::new(RUNS, requests.iter().copied().collect()))
    }

    fn notify(tag: &str) -> DesktopCall {
        DesktopCall::Notify(
            NoticeRequest::new(Tag::new(tag).unwrap(), &format!("T{tag}"), "").unwrap(),
        )
    }

    fn set_tray() -> DesktopCall {
        DesktopCall::SetTray(
            TrayMenu::new("tip", [("open".to_owned(), "Open".to_owned())]).unwrap(),
        )
    }

    #[test]
    fn nothing_is_granted_until_applied() {
        let (desktop, recorded) = desktop();
        assert_eq!(desktop.call(notify("a")), refused("not_granted"));
        assert_eq!(desktop.call(set_tray()), refused("not_granted"));
        assert_eq!(
            desktop.call(DesktopCall::Granted),
            json!({"notifications": false, "tray": false, "notificationsSupported": true})
        );
        assert!(recorded.take().is_empty());
    }

    #[test]
    fn a_revoke_takes_back_what_is_up_and_refuses_what_follows() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        assert_eq!(desktop.call(notify("a")), done());
        assert_eq!(desktop.call(set_tray()), done());
        assert_eq!(recorded.take(), ["post a Ta", "tray 1 tip 1"]);

        desktop.apply(granted(&[DesktopRequest::Tray]));
        assert_eq!(recorded.take(), ["withdraw a"]);
        assert_eq!(desktop.call(notify("b")), refused("not_granted"));

        desktop.apply(None);
        assert_eq!(recorded.take(), ["tray clear"]);
        assert_eq!(desktop.call(set_tray()), refused("not_granted"));
    }

    #[test]
    fn a_late_click_reaches_the_page_only_for_what_is_up_and_granted() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        desktop.call(notify("a"));
        desktop.call(set_tray());
        desktop.notice_clicked("a");
        desktop.tray_picked(1, "open");
        desktop.notice_clicked("never");
        desktop.call(set_tray());
        // A pick from the menu that was replaced.
        desktop.tray_picked(1, "open");
        desktop.call(DesktopCall::Withdraw(Tag::new("a").unwrap()));
        desktop.notice_clicked("a");
        desktop.apply(None);
        desktop.tray_picked(2, "open");
        recorded.take();
        assert_eq!(
            *recorded.delivered.lock().unwrap(),
            [
                json!({"kind": "notice", "tag": "a"}),
                json!({"kind": "tray", "item": "open"})
            ]
        );
    }

    #[test]
    fn a_full_list_takes_back_the_oldest_and_posts_at_most_its_rate() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        for n in 0..MAX_NOTICES_UP {
            assert_eq!(desktop.call(notify(&n.to_string())), done());
        }
        recorded.take();
        assert_eq!(desktop.call(notify("one more")), done());
        assert_eq!(recorded.take(), ["withdraw 0", "post one more Tone more"]);
        // Replacing one that is up takes nothing else back.
        assert_eq!(desktop.call(notify("1")), done());
        assert_eq!(recorded.take(), ["post 1 T1"]);
        assert_eq!(desktop.call(notify("2")), refused("too_fast"));
        *recorded.now.lock().unwrap() = Some(Instant::now() + RATE_WINDOW + Duration::from_secs(1));
        assert_eq!(desktop.call(notify("2")), done());
    }

    #[test]
    fn a_notice_the_system_keeps_up_stays_the_apps_and_the_new_one_waits() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        for n in 0..MAX_NOTICES_UP {
            desktop.call(notify(&n.to_string()));
        }
        recorded.take();
        recorded.stuck.store(true, Ordering::Relaxed);
        assert_eq!(desktop.call(notify("one more")), refused("system"));
        assert_eq!(recorded.take(), ["withdraw 0"]);
        // A revoke still reaches the one the system kept up, and what the
        // system will not let go stays the app's, tried with each read.
        let tray = granted(&[DesktopRequest::Tray]);
        desktop.apply(tray.clone());
        let every: Vec<String> = (0..MAX_NOTICES_UP)
            .map(|n| format!("withdraw {n}"))
            .collect();
        assert_eq!(recorded.take(), every);
        desktop.apply(tray.clone());
        assert_eq!(recorded.take(), every);
        recorded.stuck.store(false, Ordering::Relaxed);
        desktop.apply(tray.clone());
        assert_eq!(recorded.take(), every);
        desktop.apply(tray);
        assert!(recorded.take().is_empty());
    }

    #[test]
    fn a_notice_posted_again_is_not_taken_back_by_an_old_revoke() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        desktop.call(notify("a"));
        recorded.stuck.store(true, Ordering::Relaxed);
        desktop.apply(None);
        desktop.apply(both());
        assert_eq!(desktop.call(notify("a")), done());
        recorded.stuck.store(false, Ordering::Relaxed);
        recorded.take();
        desktop.apply(both());
        assert!(recorded.take().is_empty());
        desktop.notice_clicked("a");
        assert_eq!(
            *recorded.delivered.lock().unwrap(),
            [json!({"kind": "notice", "tag": "a"})]
        );
    }

    #[test]
    fn notices_a_revoke_left_up_count_toward_the_limit() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        for n in 0..MAX_NOTICES_UP {
            desktop.call(notify(&n.to_string()));
        }
        recorded.stuck.store(true, Ordering::Relaxed);
        desktop.apply(None);
        desktop.apply(both());
        recorded.take();
        // Eight may still be up: a new one must first take one back.
        assert_eq!(desktop.call(notify("new")), refused("system"));
        assert_eq!(recorded.take(), ["withdraw 0"]);
        recorded.stuck.store(false, Ordering::Relaxed);
        assert_eq!(desktop.call(notify("new")), done());
    }

    #[test]
    fn a_post_the_system_did_not_confirm_is_still_taken_back_on_a_revoke() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        recorded.unconfirmed.store(true, Ordering::Relaxed);
        assert_eq!(desktop.call(notify("a")), refused("system"));
        recorded.unconfirmed.store(false, Ordering::Relaxed);
        recorded.take();
        desktop.apply(None);
        assert_eq!(recorded.take(), ["withdraw a"]);
    }

    #[test]
    fn leaving_takes_back_what_a_revoke_could_not() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        desktop.call(notify("a"));
        recorded.stuck.store(true, Ordering::Relaxed);
        desktop.apply(None);
        recorded.stuck.store(false, Ordering::Relaxed);
        recorded.take();
        desktop.leave();
        assert_eq!(recorded.take(), ["withdraw a", "withdraw all"]);
    }

    struct Source(Mutex<Vec<Option<DesktopGrants>>>);

    impl GrantsSource for Source {
        fn read(&self) -> Option<DesktopGrants> {
            self.0.lock().unwrap().remove(0)
        }
    }

    #[test]
    fn the_watch_applies_each_read_and_ends_a_program_no_longer_allowed() {
        let (desktop, recorded) = desktop();
        let source = Source(Mutex::new(vec![
            both(),
            // Gone, or not readable: nothing is allowed.
            None,
            both(),
            granted(&[DesktopRequest::Notifications, DesktopRequest::Tray]),
        ]));
        assert!(desktop.watch(&source, false));
        desktop.call(notify("a"));
        recorded.take();
        assert!(desktop.watch(&source, false));
        assert_eq!(recorded.take(), ["withdraw a"]);
        assert!(desktop.watch(&source, true));
        // Local code turned off: the program's app ends, and nothing more is
        // applied by this watch.
        assert!(!desktop.watch(&source, true));
        assert!(recorded.take().is_empty());
    }

    #[test]
    fn each_decision_is_kept_before_it_is_acted_on() {
        let (desktop, recorded) = desktop();
        let kept = |recorded: &Recorded| -> Vec<(&'static str, bool, DecisionCause)> {
            std::mem::take(&mut *recorded.decisions.lock().unwrap())
                .into_iter()
                .map(|decision| {
                    assert_eq!(decision.app, "notes");
                    assert_eq!(decision.digest, RUNS);
                    (decision.action.as_str(), decision.allowed, decision.cause)
                })
                .collect()
        };
        assert_eq!(desktop.call(notify("a")), refused("not_granted"));
        desktop.apply(both());
        assert_eq!(desktop.call(notify("a")), done());
        assert_eq!(desktop.call(set_tray()), done());
        assert_eq!(
            kept(&recorded),
            [
                ("notify", false, DecisionCause::PageAsked),
                ("notify", true, DecisionCause::PageAsked),
                ("showTray", true, DecisionCause::PageAsked),
            ]
        );
        // An allow that cannot be kept does nothing; a deny still denies.
        recorded.take();
        recorded.unkept.store(true, Ordering::Relaxed);
        assert_eq!(desktop.call(notify("b")), refused("unrecorded"));
        assert!(recorded.take().is_empty());
        // A revoke takes back what is up even when it cannot be kept.
        desktop.apply(None);
        assert_eq!(recorded.take(), ["withdraw a", "tray clear"]);
        recorded.unkept.store(false, Ordering::Relaxed);
        desktop.apply(both());
        desktop.call(notify("c"));
        kept(&recorded);
        desktop.apply(None);
        assert_eq!(
            kept(&recorded),
            [("notify", false, DecisionCause::GrantsChanged)]
        );
    }

    #[test]
    fn grants_for_other_bytes_allow_nothing() {
        let (desktop, recorded) = desktop();
        desktop.apply(Some(DesktopGrants::new(
            "b".repeat(64),
            DesktopRequest::ALL.into(),
        )));
        assert_eq!(desktop.call(notify("a")), refused("not_granted"));
        assert_eq!(desktop.call(set_tray()), refused("not_granted"));
        assert!(recorded.take().is_empty());
    }

    #[test]
    fn leaving_takes_everything_back_and_refuses_after() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        desktop.call(notify("a"));
        recorded.take();
        desktop.leave();
        assert_eq!(recorded.take(), ["withdraw a", "withdraw all"]);
        assert_eq!(desktop.call(notify("b")), refused("leaving"));
        desktop.apply(None);
        desktop.notice_clicked("a");
        assert!(recorded.take().is_empty());
        assert!(recorded.delivered.lock().unwrap().is_empty());
    }

    #[test]
    fn the_system_is_asked_once_and_its_no_is_said() {
        let (desktop, recorded) = desktop();
        desktop.apply(both());
        *recorded.access.lock().unwrap() = Some(NoticeAccess::NotAsked);
        assert_eq!(desktop.call(notify("a")), done());
        assert_eq!(recorded.take(), ["ask", "post a Ta"]);
        *recorded.access.lock().unwrap() = Some(NoticeAccess::Denied);
        assert_eq!(desktop.call(notify("b")), refused("denied"));
        *recorded.access.lock().unwrap() = Some(NoticeAccess::Unsupported);
        assert_eq!(desktop.call(notify("b")), refused("unsupported"));
        assert_eq!(recorded.take(), Vec::<String>::new());
    }
}
