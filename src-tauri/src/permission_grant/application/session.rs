use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use crate::permission_grant::application::ports::{
    DragFailure, DragListener, FoundWindow, GrantStatus, GuideDrag, GuideSurface, Opened,
    PermissionProbe, Pointer, Prompted, Scheduler, ShownView, SystemRecords, SystemSettings,
};
use nessa_permission_grant_core::{
    view, AllowedBy, Attempt, DragPicture, Effect, Event, GrantGuide, Guide, Guiding, Hand, Holder,
    Permission, Point, SettingsWindow, TakesEffect, Watch,
};

pub(crate) const WATCH_EVERY: Duration = Duration::from_millis(50);
pub(crate) const ASK_EVERY: Duration = Duration::from_millis(200);
pub(crate) const SETTLE_AFTER: Duration = Duration::from_millis(1100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reopening {
    No,
    Closing,
    Opening,
}

#[derive(Default)]
pub(crate) struct Followed {
    window: Mutex<Option<FoundWindow>>,
    had_a_frame: AtomicBool,
}

impl Followed {
    fn set(&self, window: Option<FoundWindow>) {
        *self.lock() = window;
    }

    fn get(&self) -> Option<FoundWindow> {
        *self.lock()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<FoundWindow>> {
        self.window
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn note_frame(&self) {
        self.had_a_frame.store(true, Ordering::Relaxed);
    }

    fn had_a_frame(&self) -> bool {
        self.had_a_frame.swap(false, Ordering::Relaxed)
    }
}

struct Shown {
    guide: GrantGuide,
    view: ShownView,
    reopening: Reopening,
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
                reopening: Reopening::No,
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
        self.lock().reopening = Reopening::Closing;
        let me = self.me.clone();
        self.scheduler.after(
            Duration::ZERO,
            Box::new(move || {
                let Some(session) = me.upgrade() else { return };
                let guiding = session
                    .guiding(attempt)
                    .filter(|guiding| guiding.hand == Hand::Resting);
                let mut next = Reopening::No;
                if let Some(guiding) = guiding {
                    tracing::warn!(
                        target: "nessa.permission_grant",
                        permission = guiding.permission.id(),
                        "System Settings never finished the last drag; opening it again"
                    );
                    session.settings.quit();
                    if session.guiding(attempt).is_some() {
                        session.open_settings(guiding.permission);
                        next = Reopening::Opening;
                    }
                }
                session.lock().reopening = next;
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
                if shown.reopening == Reopening::No
                    && !matches!(guiding.hand, Hand::Dragging { .. }) =>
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

    pub(crate) fn tick(&self, attempt: Attempt, watch: &mut Watch, followed: &Followed) -> bool {
        let Some(Guiding {
            permission, hand, ..
        }) = self.guiding(attempt)
        else {
            return false;
        };
        let reopening = self.lock().reopening;
        if reopening != Reopening::No {
            watch.await_settings();
        }
        let is_dragging = matches!(hand, Hand::Dragging { .. });
        if watch.is_let_go(is_dragging && !self.pointer.is_pressed()) {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "the icon was let go and macOS has not said where; giving it back"
            );
            self.dispatch(Event::LetGo { attempt });
        }
        let found = self.settings.window();
        followed.set(found);
        if watch.reports(found.is_none()) {
            if found.is_none() {
                self.dispatch(Event::SettingsSeen {
                    attempt,
                    window: None,
                });
            }
            if reopening == Reopening::Opening {
                self.lock().reopening = Reopening::No;
            }
        }
        if !followed.had_a_frame() {
            self.move_beside(attempt, followed);
        }
        true
    }

    pub(crate) fn follow(&self, attempt: Attempt, followed: &Followed) -> bool {
        followed.note_frame();
        self.move_beside(attempt, followed);
        self.guiding(attempt).is_some()
    }

    fn move_beside(&self, attempt: Attempt, followed: &Followed) {
        let Some(found) = followed.get() else { return };
        if let Some(frame) = self.settings.frame(found.id) {
            let window = Some(SettingsWindow {
                frame,
                ..found.window
            });
            self.dispatch(Event::SettingsSeen { attempt, window });
        }
    }

    pub(crate) fn ask(&self, attempt: Attempt) -> bool {
        let Some(Guiding { permission, .. }) = self.guiding(attempt) else {
            return false;
        };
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
                let followed = Arc::new(Followed::default());
                let follower = followed.clone();
                self.scheduler.every(
                    WATCH_EVERY,
                    Box::new(move || {
                        me.upgrade()
                            .is_some_and(|session| session.tick(attempt, &mut watch, &followed))
                    }),
                );
                let me = self.me.clone();
                self.scheduler.each_frame(Box::new(move || {
                    me.upgrade()
                        .is_some_and(|session| session.follow(attempt, &follower))
                }));
                let me = self.me.clone();
                self.scheduler.every(
                    ASK_EVERY,
                    Box::new(move || me.upgrade().is_some_and(|session| session.ask(attempt))),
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
