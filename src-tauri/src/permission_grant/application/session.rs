use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use crate::permission_grant::application::ports::{
    DragFailure, DragListener, DragPicture, GrantStatus, GuideDrag, GuideSurface, Opened,
    PermissionProbe, Pointer, Prompted, Scheduler, ShownView, SystemRecords, SystemSettings,
};
use nessa_permission_grant_core::{
    view, AllowedBy, Attempt, Effect, Event, GrantGuide, Guide, Guiding, Hand, Holder, Permission,
    Point, SettingsWindow, TakesEffect,
};

pub(crate) const WATCH_EVERY: Duration = Duration::from_millis(16);
pub(crate) const LOOKS_A_BEAT: u32 = 12;
pub(crate) const LOST_AFTER_MISSES: u32 = 25;
pub(crate) const UNOPENED_AFTER_MISSES: u32 = 190;
pub(crate) const LET_GO_AFTER_LOOKS: u32 = 37;
pub(crate) const SETTLE_AFTER: Duration = Duration::from_millis(1100);

pub(crate) struct Watch {
    awaits_settings: bool,
    looks: u32,
    misses: u32,
    looks_let_go: u32,
    followed: Option<u32>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            awaits_settings: true,
            looks: 0,
            misses: 0,
            looks_let_go: 0,
            followed: None,
        }
    }
}

impl Watch {
    fn begins_beat(&mut self) -> bool {
        let is_beat = self.looks == 0;
        self.looks = (self.looks + 1) % LOOKS_A_BEAT;
        is_beat
    }

    fn is_let_go(&mut self, is_held_up: bool) -> bool {
        self.looks_let_go = if is_held_up { self.looks_let_go + 1 } else { 0 };
        self.looks_let_go >= LET_GO_AFTER_LOOKS
    }

    fn reports(&mut self, is_missing: bool) -> bool {
        self.misses = if is_missing {
            self.misses.saturating_add(1)
        } else {
            0
        };
        let enough = if self.awaits_settings {
            UNOPENED_AFTER_MISSES
        } else {
            LOST_AFTER_MISSES
        };
        let reports = !is_missing || self.misses >= enough;
        self.awaits_settings &= !reports;
        reports
    }
}

struct Shown {
    guide: GrantGuide,
    view: ShownView,
    is_reopening: bool,
    added: Vec<Permission>,
    cleared: Vec<Permission>,
    clearing: Vec<Permission>,
    request: u64,
}

pub(crate) struct GrantSession {
    shown: Mutex<Shown>,
    clear_ended: Condvar,
    probe: Arc<dyn PermissionProbe>,
    settings: Arc<dyn SystemSettings>,
    pointer: Arc<dyn Pointer>,
    records: Arc<dyn SystemRecords>,
    surface: Arc<dyn GuideSurface>,
    scheduler: Arc<dyn Scheduler>,
    me: Weak<GrantSession>,
}

impl GrantSession {
    pub(crate) fn new(
        probe: Arc<dyn PermissionProbe>,
        settings: Arc<dyn SystemSettings>,
        pointer: Arc<dyn Pointer>,
        records: Arc<dyn SystemRecords>,
        surface: Arc<dyn GuideSurface>,
        scheduler: Arc<dyn Scheduler>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            shown: Mutex::new(Shown {
                guide: GrantGuide::default(),
                view: ShownView {
                    revision: 0,
                    view: None,
                },
                is_reopening: false,
                added: Vec::new(),
                cleared: Vec::new(),
                clearing: Vec::new(),
                request: 0,
            }),
            clear_ended: Condvar::new(),
            probe,
            settings,
            pointer,
            records,
            surface,
            scheduler,
            me: me.clone(),
        })
    }

    pub(crate) fn status(&self, permission: Permission) -> GrantStatus {
        let status = self.probe.status(permission);
        let reopens = status == GrantStatus::NotGranted
            && permission.takes_effect() == TakesEffect::AfterRelaunch
            && self.lock().added.contains(&permission);
        if reopens {
            GrantStatus::AfterReopening
        } else {
            status
        }
    }

    pub(crate) fn view(&self) -> ShownView {
        self.lock().view
    }

    #[cfg(test)]
    pub(crate) fn guide(&self) -> GrantGuide {
        self.lock().guide
    }

    pub(crate) fn open(&self, permission: Permission) -> Opened {
        let request = self.request();
        let status = self.status(permission);
        if status == GrantStatus::NotApplicable {
            return Opened::unguided(status);
        }
        if status == GrantStatus::NotGranted && permission.allowed_by() == AllowedBy::Dragging {
            self.surface.prepare();
        }
        if status == GrantStatus::NotGranted && self.begins_clearing(permission) {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "a person asked to allow this again; its unused entry is cleared first"
            );
            if permission.allowed_by() == AllowedBy::Dragging {
                self.dispatch_for(request, Event::Close);
                self.settings.quit();
            }
            self.records.forget(permission);
            self.lock().clearing.retain(|each| *each != permission);
            self.clear_ended.notify_all();
        }
        if status == GrantStatus::NotGranted && permission.allowed_by() == AllowedBy::Prompt {
            return Opened::unguided(self.prompt(permission, request));
        }
        let event = Event::Open {
            permission,
            already_granted: status == GrantStatus::Granted,
            screen: self.settings.home_screen(),
        };
        let shown = self.dispatch_for(request, event);
        Opened {
            status,
            attempt: shown.and_then(|shown| shown.view).map(|view| view.attempt),
        }
    }

    fn request(&self) -> u64 {
        let mut shown = self.lock();
        shown.request += 1;
        shown.request
    }

    fn begins_clearing(&self, permission: Permission) -> bool {
        let mut shown = self
            .clear_ended
            .wait_while(self.lock(), |shown| shown.clearing.contains(&permission))
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let is_first = !shown.cleared.contains(&permission);
        if is_first {
            shown.cleared.push(permission);
            shown.clearing.push(permission);
        }
        is_first
    }

    fn prompt(&self, permission: Permission, request: u64) -> GrantStatus {
        if self.dispatch_for(request, Event::Close).is_none() {
            return self.probe.status(permission);
        }
        match self.records.prompt(permission) {
            Prompted::Allowed | Prompted::Refused => {}
            Prompted::NotAsked => {
                if self.lock().request == request {
                    self.open_settings(permission);
                }
            }
        }
        self.probe.status(permission)
    }

    fn open_settings(&self, permission: Permission) {
        if let Err(failure) = self.settings.open(permission) {
            tracing::warn!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                ?failure,
                "could not open System Settings"
            );
        }
    }

    pub(crate) fn close(&self) {
        let request = self.request();
        self.dispatch_for(request, Event::Close);
    }

    pub(crate) fn close_attempt(&self, attempt: u64) {
        let shown = self.lock();
        if shown.view.view.is_some_and(|view| view.attempt == attempt) {
            self.apply(shown, Event::Close);
        }
    }

    pub(crate) fn drag(
        &self,
        drag: &dyn GuideDrag,
        picture: Option<&DragPicture>,
    ) -> Result<(), DragFailure> {
        let (attempt, holder) = self.begin_drag().ok_or(DragFailure::NotGuiding)?;
        let listener = SessionDrag {
            session: self.me.clone(),
            attempt,
        };
        drag.start(holder, Box::new(listener), picture)
            .inspect_err(|failure| {
                self.drag_ended(attempt, None);
                if *failure == DragFailure::EarlierDragUnfinished {
                    self.open_settings_afresh(attempt);
                }
            })
    }

    fn open_settings_afresh(&self, attempt: Attempt) {
        self.lock().is_reopening = true;
        let me = self.me.clone();
        self.scheduler.after(
            Duration::ZERO,
            Box::new(move || {
                let Some(session) = me.upgrade() else { return };
                let guiding = session
                    .guiding(attempt)
                    .filter(|guiding| guiding.hand == Hand::Resting);
                if let Some(guiding) = guiding {
                    tracing::warn!(
                        target: "nessa.permission_grant",
                        permission = guiding.permission.id(),
                        "System Settings never finished the last drag; opening it again"
                    );
                    session.settings.quit();
                    if session.guiding(attempt).is_some() {
                        session.open_settings(guiding.permission);
                    }
                }
                session.lock().is_reopening = false;
            }),
        );
    }

    fn guiding(&self, attempt: Attempt) -> Option<Guiding> {
        match self.lock().guide.guide() {
            Guide::Guiding(guiding) if guiding.attempt == attempt => Some(guiding),
            Guide::Closed | Guide::Guiding(_) | Guide::Granted { .. } => None,
        }
    }

    fn begin_drag(&self) -> Option<(Attempt, Holder)> {
        let shown = self.lock();
        let (attempt, holder) = match shown.guide.guide() {
            Guide::Guiding(guiding)
                if !shown.is_reopening && !matches!(guiding.hand, Hand::Dragging { .. }) =>
            {
                (guiding.attempt, guiding.permission.holder())
            }
            Guide::Closed | Guide::Guiding(_) | Guide::Granted { .. } => return None,
        };
        self.apply(shown, Event::DragBegan { attempt });
        Some((attempt, holder))
    }

    pub(crate) fn drag_moved(&self, attempt: Attempt, at: Point) {
        self.dispatch(Event::DragMoved { attempt, at });
    }

    pub(crate) fn drag_ended(&self, attempt: Attempt, accepted_at: Option<Point>) {
        self.dispatch(Event::DragEnded {
            attempt,
            accepted_at,
        });
    }

    pub(crate) fn tick(&self, attempt: Attempt, watch: &mut Watch) -> bool {
        let Some(Guiding {
            permission, hand, ..
        }) = self.guiding(attempt)
        else {
            return false;
        };
        watch.awaits_settings |= self.lock().is_reopening;
        let is_beat = watch.begins_beat();
        let is_dragging = matches!(hand, Hand::Dragging { .. });
        if watch.is_let_go(is_dragging && !self.pointer.is_pressed()) {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "the icon was let go and macOS has not said where; giving it back"
            );
            self.dispatch(Event::LetGo { attempt });
        }
        let window = self.settings_window(watch, is_beat);
        if watch.reports(window.is_none()) {
            self.dispatch(Event::SettingsSeen { attempt, window });
        }
        if !is_beat {
            return true;
        }
        let status = self.probe.watched(permission);
        if status == GrantStatus::NotApplicable {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "this app no longer counts as Nessa, so nothing can be allowed here; closing"
            );
            let shown = self.lock();
            let is_same = matches!(
                shown.guide.guide(),
                Guide::Guiding(guiding) if guiding.attempt == attempt
            );
            if is_same {
                self.apply(shown, Event::Close);
            }
            return false;
        }
        let granted = status == GrantStatus::Granted;
        self.dispatch(Event::Probed { attempt, granted });
        true
    }

    fn settings_window(&self, watch: &mut Watch, is_beat: bool) -> Option<SettingsWindow> {
        let followed = watch.followed.filter(|_| !is_beat);
        if let Some(frame) = followed.and_then(|id| self.settings.frame(id)) {
            return Some(SettingsWindow {
                frame,
                screen: None,
            });
        }
        if !is_beat && followed.is_none() && !watch.awaits_settings {
            return None;
        }
        let found = self.settings.window();
        watch.followed = found.map(|found| found.id);
        found.map(|found| found.window)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shown> {
        self.shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn dispatch(&self, event: Event) {
        let shown = self.lock();
        self.apply(shown, event);
    }

    fn dispatch_for(&self, request: u64, event: Event) -> Option<ShownView> {
        let shown = self.lock();
        (shown.request == request).then(|| self.apply(shown, event))
    }

    fn apply(&self, mut shown: std::sync::MutexGuard<'_, Shown>, event: Event) -> ShownView {
        let (now, effects) = {
            let (guide, effects) = shown.guide.apply(event);
            let next = view(guide.guide());
            shown.guide = guide;
            if let Guide::Guiding(guiding) = guide.guide() {
                if guiding.hand == Hand::Dropped && !shown.added.contains(&guiding.permission) {
                    shown.added.push(guiding.permission);
                }
            }
            if next != shown.view.view {
                shown.view = ShownView {
                    revision: shown.view.revision + 1,
                    view: next,
                };
                self.surface.show(shown.view);
            }
            (shown.view, effects)
        };
        drop(shown);
        for effect in effects {
            self.run(effect);
        }
        now
    }

    fn run(&self, effect: Effect) {
        match effect {
            Effect::OpenSettings { permission, .. } => self.open_settings(permission),
            Effect::Watch { attempt } => {
                let me = self.me.clone();
                let mut watch = Watch::default();
                self.scheduler.every(
                    WATCH_EVERY,
                    Box::new(move || {
                        me.upgrade()
                            .is_some_and(|session| session.tick(attempt, &mut watch))
                    }),
                );
            }
            Effect::SettleLater { attempt } => {
                let me = self.me.clone();
                self.scheduler.after(
                    SETTLE_AFTER,
                    Box::new(move || {
                        if let Some(session) = me.upgrade() {
                            session.dispatch(Event::Settle { attempt });
                        }
                    }),
                );
            }
        }
    }
}

struct SessionDrag {
    session: Weak<GrantSession>,
    attempt: Attempt,
}

impl DragListener for SessionDrag {
    fn moved(&self, at: Point) {
        if let Some(session) = self.session.upgrade() {
            session.drag_moved(self.attempt, at);
        }
    }

    fn ended(&self, accepted_at: Option<Point>) {
        if let Some(session) = self.session.upgrade() {
            session.drag_ended(self.attempt, accepted_at);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/permission_grant/session.rs"]
mod tests;
