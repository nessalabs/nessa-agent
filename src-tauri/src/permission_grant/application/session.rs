use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use crate::permission_grant::application::ports::{
    DragFailure, DragListener, DragPicture, GrantStatus, GuideDrag, GuideSurface, PermissionProbe,
    Pointer, Prompted, Scheduler, ShownView, SystemRecords, SystemSettings,
};
use nessa_permission_grant_core::{
    view, AllowedBy, Attempt, Effect, Event, GrantGuide, Guide, Guiding, Hand, Permission, Point,
    TakesEffect,
};

pub(crate) const WATCH_EVERY: Duration = Duration::from_millis(33);
pub(crate) const LOST_AFTER_MISSES: u32 = 12;
pub(crate) const LET_GO_AFTER_LOOKS: u32 = 18;
pub(crate) const SETTLE_AFTER: Duration = Duration::from_millis(1100);

struct Shown {
    guide: GrantGuide,
    view: ShownView,
    settings_misses: (Attempt, u32),
    looks_let_go: u32,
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
                settings_misses: (Attempt::default(), 0),
                looks_let_go: 0,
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

    pub(crate) fn open(&self, permission: Permission) -> GrantStatus {
        let request = self.request();
        let status = self.status(permission);
        if status == GrantStatus::NotApplicable {
            return status;
        }
        if status == GrantStatus::NotGranted && self.begins_clearing(permission) {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "a person asked to allow this again; its unused entry is cleared first"
            );
            if permission.allowed_by() == AllowedBy::Dragging {
                self.settings.quit();
            }
            self.records.forget(permission);
            self.lock().clearing.retain(|each| *each != permission);
            self.clear_ended.notify_all();
        }
        if status == GrantStatus::NotGranted && permission.allowed_by() == AllowedBy::Prompt {
            return self.prompt(permission, request);
        }
        let event = Event::Open {
            permission,
            already_granted: status == GrantStatus::Granted,
            screen: self.settings.home_screen(),
        };
        self.dispatch_for(request, event);
        status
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
        if !self.dispatch_for(request, Event::Close) {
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

    pub(crate) fn drag(
        &self,
        drag: &dyn GuideDrag,
        picture: Option<&DragPicture>,
    ) -> Result<(), DragFailure> {
        let attempt = self.begin_drag().ok_or(DragFailure::NotGuiding)?;
        let listener = SessionDrag {
            session: self.me.clone(),
            attempt,
        };
        drag.start(Box::new(listener), picture)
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

    pub(crate) fn begin_drag(&self) -> Option<Attempt> {
        let shown = self.lock();
        let attempt = match shown.guide.guide() {
            Guide::Guiding(guiding)
                if !shown.is_reopening && !matches!(guiding.hand, Hand::Dragging { .. }) =>
            {
                guiding.attempt
            }
            Guide::Closed | Guide::Guiding(_) | Guide::Granted { .. } => return None,
        };
        self.apply(shown, Event::DragBegan { attempt });
        Some(attempt)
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

    pub(crate) fn tick(&self, attempt: Attempt) -> bool {
        let Some(Guiding { permission, .. }) = self.guiding(attempt) else {
            return false;
        };
        if self.was_let_go() {
            tracing::info!(
                target: "nessa.permission_grant",
                permission = permission.id(),
                "the icon was let go and macOS has not said where; giving it back"
            );
            self.dispatch(Event::LetGo { attempt });
        }
        let window = self.settings.window();
        if self.reports_settings(attempt, window.is_none()) {
            self.dispatch(Event::SettingsSeen { attempt, window });
        }
        let status = self.probe.status(permission);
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

    fn was_let_go(&self) -> bool {
        let is_pressed = self.pointer.is_pressed();
        let mut shown = self.lock();
        let is_dragging = matches!(
            shown.guide.guide(),
            Guide::Guiding(Guiding {
                hand: Hand::Dragging { .. },
                ..
            })
        );
        shown.looks_let_go = if is_dragging && !is_pressed {
            shown.looks_let_go + 1
        } else {
            0
        };
        shown.looks_let_go >= LET_GO_AFTER_LOOKS
    }

    fn reports_settings(&self, attempt: Attempt, missing: bool) -> bool {
        let mut shown = self.lock();
        let current = matches!(
            shown.guide.guide(),
            Guide::Guiding(guiding) if guiding.attempt == attempt
        );
        if !current {
            return false;
        }
        let (counted, misses) = shown.settings_misses;
        let before = if counted == attempt { misses } else { 0 };
        let misses = if missing { before.saturating_add(1) } else { 0 };
        shown.settings_misses = (attempt, misses);
        !missing || misses >= LOST_AFTER_MISSES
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

    fn dispatch_for(&self, request: u64, event: Event) -> bool {
        let shown = self.lock();
        let is_latest = shown.request == request;
        if is_latest {
            self.apply(shown, event);
        }
        is_latest
    }

    fn apply(&self, mut shown: std::sync::MutexGuard<'_, Shown>, event: Event) {
        let effects = {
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
            drop(shown);
            effects
        };
        for effect in effects {
            self.run(effect);
        }
    }

    fn run(&self, effect: Effect) {
        match effect {
            Effect::OpenSettings { permission, .. } => self.open_settings(permission),
            Effect::Watch { attempt } => {
                let me = self.me.clone();
                self.scheduler.every(
                    WATCH_EVERY,
                    Box::new(move || me.upgrade().is_some_and(|session| session.tick(attempt))),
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
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::GrantSession;
    use crate::permission_grant::application::ports::{
        DragFailure, DragListener, DragPicture, GrantStatus, GuideDrag, GuideSurface,
        PermissionProbe, Pointer, Prompted, Scheduler, SettingsFailure, ShownView, SystemRecords,
        SystemSettings,
    };
    use nessa_permission_grant_core::{
        samples, Guide, GuideView, Permission, Point, Rect, SettingsWindow, Stage, Target,
    };

    struct FakeProbe(Mutex<GrantStatus>);

    impl PermissionProbe for FakeProbe {
        fn status(&self, _: Permission) -> GrantStatus {
            *self.0.lock().unwrap()
        }
    }

    struct FakeSettings {
        opened: Mutex<Vec<Permission>>,
        window: Mutex<Option<SettingsWindow>>,
        refuse: AtomicBool,
        quits: AtomicUsize,
    }

    #[derive(Default)]
    struct FakePointer(AtomicBool);

    impl Pointer for FakePointer {
        fn is_pressed(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    impl SystemSettings for FakeSettings {
        fn open(&self, permission: Permission) -> Result<(), SettingsFailure> {
            if self.refuse.load(Ordering::SeqCst) {
                return Err(SettingsFailure::Refused);
            }
            self.opened.lock().unwrap().push(permission);
            Ok(())
        }

        fn quit(&self) {
            self.quits.fetch_add(1, Ordering::SeqCst);
        }

        fn window(&self) -> Option<SettingsWindow> {
            *self.window.lock().unwrap()
        }

        fn home_screen(&self) -> Rect {
            Rect::new(0.0, 25.0, 1512.0, 920.0)
        }
    }

    struct FakeRecords {
        forgotten: Mutex<Vec<Permission>>,
        prompted: Mutex<Vec<Permission>>,
        answer: Mutex<Prompted>,
        probe: Arc<FakeProbe>,
        meanwhile: Mutex<Option<Once>>,
    }

    impl FakeRecords {
        fn wait(&self) {
            let meanwhile = self.meanwhile.lock().unwrap().take();
            if let Some(meanwhile) = meanwhile {
                meanwhile();
            }
        }
    }

    impl SystemRecords for FakeRecords {
        fn forget(&self, permission: Permission) {
            self.forgotten.lock().unwrap().push(permission);
            self.wait();
        }

        fn prompt(&self, permission: Permission) -> Prompted {
            self.prompted.lock().unwrap().push(permission);
            self.wait();
            let answer = *self.answer.lock().unwrap();
            if answer == Prompted::Allowed {
                *self.probe.0.lock().unwrap() = GrantStatus::Granted;
            }
            answer
        }
    }

    #[derive(Default)]
    struct FakeSurface(Mutex<Vec<ShownView>>);

    impl GuideSurface for FakeSurface {
        fn show(&self, shown: ShownView) {
            self.0.lock().unwrap().push(shown);
        }
    }

    type Task = Box<dyn Fn() -> bool + Send + Sync>;
    type Once = Box<dyn FnOnce() + Send>;

    #[derive(Default)]
    struct ManualScheduler {
        repeating: Mutex<Vec<Task>>,
        later: Mutex<Vec<Once>>,
        scheduled: AtomicUsize,
    }

    impl Scheduler for ManualScheduler {
        fn every(&self, _: Duration, task: Task) {
            self.scheduled.fetch_add(1, Ordering::SeqCst);
            self.repeating.lock().unwrap().push(task);
        }

        fn after(&self, _: Duration, task: Once) {
            self.later.lock().unwrap().push(task);
        }
    }

    impl ManualScheduler {
        fn tick(&self) -> Vec<bool> {
            let tasks = std::mem::take(&mut *self.repeating.lock().unwrap());
            let results: Vec<bool> = tasks.iter().map(|task| task()).collect();
            let kept = tasks
                .into_iter()
                .zip(results.iter())
                .filter(|(_, keep)| **keep)
                .map(|(task, _)| task);
            self.repeating.lock().unwrap().extend(kept);
            results
        }

        fn settle(&self) {
            let tasks = std::mem::take(&mut *self.later.lock().unwrap());
            for task in tasks {
                task();
            }
        }
    }

    struct World {
        probe: Arc<FakeProbe>,
        settings: Arc<FakeSettings>,
        pointer: Arc<FakePointer>,
        records: Arc<FakeRecords>,
        surface: Arc<FakeSurface>,
        scheduler: Arc<ManualScheduler>,
        session: Arc<GrantSession>,
    }

    fn world(status: GrantStatus) -> World {
        let probe = Arc::new(FakeProbe(Mutex::new(status)));
        let settings = Arc::new(FakeSettings {
            opened: Mutex::new(Vec::new()),
            window: Mutex::new(None),
            refuse: AtomicBool::new(false),
            quits: AtomicUsize::new(0),
        });
        let pointer = Arc::new(FakePointer::default());
        let records = Arc::new(FakeRecords {
            forgotten: Mutex::new(Vec::new()),
            prompted: Mutex::new(Vec::new()),
            answer: Mutex::new(Prompted::Refused),
            probe: probe.clone(),
            meanwhile: Mutex::new(None),
        });
        let surface = Arc::new(FakeSurface::default());
        let scheduler = Arc::new(ManualScheduler::default());
        let session = GrantSession::new(
            probe.clone(),
            settings.clone(),
            pointer.clone(),
            records.clone(),
            surface.clone(),
            scheduler.clone(),
        );
        World {
            probe,
            settings,
            pointer,
            records,
            surface,
            scheduler,
            session,
        }
    }

    fn last(world: &World) -> Option<GuideView> {
        world
            .surface
            .0
            .lock()
            .unwrap()
            .last()
            .and_then(|shown| shown.view)
    }

    const WINDOW: SettingsWindow = SettingsWindow {
        frame: Rect {
            x: 300.0,
            y: 100.0,
            width: 715.0,
            height: 600.0,
        },
        screen: Some(Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 920.0,
        }),
    };

    #[test]
    fn spec_permgrant_006_off_macos_opening_does_nothing() {
        let world = world(GrantStatus::NotApplicable);
        assert_eq!(
            world.session.open(samples::SCREEN_RECORDING),
            GrantStatus::NotApplicable
        );
        assert!(world.settings.opened.lock().unwrap().is_empty());
        assert!(world.surface.0.lock().unwrap().is_empty());
        assert_eq!(world.session.guide().guide(), Guide::Closed);
    }

    #[test]
    fn spec_permgrant_008_allowing_clears_an_entry_macos_no_longer_honours() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(
            *world.records.forgotten.lock().unwrap(),
            vec![samples::ACCESSIBILITY]
        );
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn spec_permgrant_008_an_entry_is_cleared_once_in_a_run_and_never_when_it_works() {
        let granted = world(GrantStatus::Granted);
        granted.session.open(samples::ACCESSIBILITY);
        assert!(granted.records.forgotten.lock().unwrap().is_empty());

        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::SCREEN_RECORDING);
        world.session.open(samples::SCREEN_RECORDING);
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(
            *world.records.forgotten.lock().unwrap(),
            vec![samples::SCREEN_RECORDING, samples::ACCESSIBILITY]
        );
    }

    fn meanwhile(world: &World, act: impl FnOnce(&GrantSession) + Send + 'static) {
        let session = world.session.clone();
        *world.records.meanwhile.lock().unwrap() = Some(Box::new(move || act(&session)));
    }

    #[test]
    fn spec_permgrant_011_a_newer_request_wins_over_one_still_clearing() {
        for older in [samples::SCREEN_RECORDING, samples::MICROPHONE] {
            let world = world(GrantStatus::NotGranted);
            meanwhile(&world, |session| {
                session.open(samples::ACCESSIBILITY);
            });
            world.session.open(older);
            assert_eq!(last(&world).unwrap().permission, samples::ACCESSIBILITY);
            assert_eq!(
                *world.settings.opened.lock().unwrap(),
                vec![samples::ACCESSIBILITY]
            );
            assert!(world.records.prompted.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn spec_permgrant_011_closing_ends_a_request_still_clearing() {
        let world = world(GrantStatus::NotGranted);
        meanwhile(&world, GrantSession::close);
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(world.session.guide().guide(), Guide::Closed);
        assert!(world.settings.opened.lock().unwrap().is_empty());
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn spec_permgrant_011_a_repeated_request_waits_for_the_clearing_it_overlaps() {
        let world = world(GrantStatus::NotGranted);
        let (again, repeated) = std::sync::mpsc::channel();
        let settings = world.settings.clone();
        let session = world.session.clone();
        meanwhile(&world, move |_| {
            again
                .send(std::thread::spawn(move || {
                    session.open(samples::ACCESSIBILITY)
                }))
                .unwrap();
            std::thread::sleep(Duration::from_millis(50));
            assert!(settings.opened.lock().unwrap().is_empty());
        });
        world.session.open(samples::ACCESSIBILITY);
        repeated.recv().unwrap().join().unwrap();
        assert_eq!(
            *world.settings.opened.lock().unwrap(),
            vec![samples::ACCESSIBILITY]
        );
        assert_eq!(world.records.forgotten.lock().unwrap().len(), 1);
    }

    #[test]
    fn spec_permgrant_011_a_newer_request_wins_over_one_still_prompting() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::MICROPHONE);
        *world.records.answer.lock().unwrap() = Prompted::NotAsked;
        meanwhile(&world, |session| {
            session.open(samples::ACCESSIBILITY);
        });
        world.session.open(samples::MICROPHONE);
        assert_eq!(
            *world.settings.opened.lock().unwrap(),
            vec![samples::ACCESSIBILITY]
        );
    }

    #[test]
    fn spec_permgrant_012_a_drag_macos_never_ends_gives_the_icon_back() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        world.pointer.0.store(true, Ordering::SeqCst);
        let attempt = world.session.begin_drag().unwrap();
        let over_list = Point { x: 700.0, y: 400.0 };
        world.session.drag_moved(attempt, over_list);
        for _ in 0..super::LET_GO_AFTER_LOOKS * 2 {
            world.scheduler.tick();
        }
        assert_eq!(last(&world).unwrap().target, Target::Hot);
        world.pointer.0.store(false, Ordering::SeqCst);
        for _ in 1..super::LET_GO_AFTER_LOOKS {
            world.scheduler.tick();
        }
        assert_eq!(last(&world).unwrap().target, Target::Hot);
        world.scheduler.tick();
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
        assert_eq!(last(&world).unwrap().target, Target::Hidden);
        world.session.drag_ended(attempt, Some(over_list));
        assert_eq!(last(&world).unwrap().stage, Stage::Dropped);
    }

    struct UnfinishedDrag;

    impl GuideDrag for UnfinishedDrag {
        fn start(
            &self,
            _: Box<dyn DragListener>,
            _: Option<&DragPicture>,
        ) -> Result<(), DragFailure> {
            Err(DragFailure::EarlierDragUnfinished)
        }
    }

    #[test]
    fn spec_permgrant_012_a_drag_the_last_one_blocks_opens_settings_afresh() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        let quits = world.settings.quits.load(Ordering::SeqCst);
        assert_eq!(
            world.session.drag(&UnfinishedDrag, None),
            Err(DragFailure::EarlierDragUnfinished)
        );
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
        assert_eq!(world.session.begin_drag(), None);
        world.scheduler.settle();
        assert!(world.session.begin_drag().is_some());
        assert_eq!(world.settings.quits.load(Ordering::SeqCst), quits + 1);
        assert_eq!(
            *world.settings.opened.lock().unwrap(),
            vec![samples::ACCESSIBILITY; 2]
        );
    }

    #[test]
    fn spec_permgrant_012_a_drop_reported_late_keeps_settings_open() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        let Guide::Guiding(super::Guiding { attempt, .. }) = world.session.guide().guide() else {
            panic!("the guide is open");
        };
        let quits = world.settings.quits.load(Ordering::SeqCst);
        let _ = world.session.drag(&UnfinishedDrag, None);
        world
            .session
            .drag_ended(attempt, Some(Point { x: 700.0, y: 400.0 }));
        assert_eq!(last(&world).unwrap().stage, Stage::Dropped);
        world.scheduler.settle();
        assert_eq!(world.settings.quits.load(Ordering::SeqCst), quits);
    }

    #[test]
    fn spec_permgrant_013_the_guide_closes_when_nothing_can_be_allowed_here() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.probe.0.lock().unwrap() = GrantStatus::NotApplicable;
        world.scheduler.tick();
        assert_eq!(last(&world), None);
    }

    #[test]
    fn spec_permgrant_008_settings_is_closed_before_an_entry_is_cleared() {
        let world = world(GrantStatus::NotGranted);
        let settings = world.settings.clone();
        meanwhile(&world, move |_| {
            assert_eq!(settings.quits.load(Ordering::SeqCst), 1);
            assert!(settings.opened.lock().unwrap().is_empty());
        });
        world.session.open(samples::SCREEN_RECORDING);
        world.session.open(samples::SCREEN_RECORDING);
        assert_eq!(world.settings.quits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn spec_permgrant_010_what_counts_after_reopening_says_so_once_added() {
        for (permission, expected) in [
            (samples::SCREEN_RECORDING, GrantStatus::AfterReopening),
            (samples::ACCESSIBILITY, GrantStatus::NotGranted),
        ] {
            let world = world(GrantStatus::NotGranted);
            world.session.open(permission);
            assert_eq!(world.session.status(permission), GrantStatus::NotGranted);
            *world.settings.window.lock().unwrap() = Some(WINDOW);
            world.scheduler.tick();
            let attempt = world.session.begin_drag().unwrap();
            world
                .session
                .drag_ended(attempt, Some(Point { x: 700.0, y: 400.0 }));
            assert_eq!(world.session.status(permission), expected);
            *world.probe.0.lock().unwrap() = GrantStatus::Granted;
            assert_eq!(world.session.status(permission), GrantStatus::Granted);
        }
    }

    #[test]
    fn spec_permgrant_009_a_prompted_permission_asks_without_a_guide() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        world.settings.opened.lock().unwrap().clear();
        assert_eq!(
            world.session.open(samples::MICROPHONE),
            GrantStatus::NotGranted
        );
        assert_eq!(world.session.guide().guide(), Guide::Closed);
        assert!(world.settings.opened.lock().unwrap().is_empty());
        *world.records.answer.lock().unwrap() = Prompted::Allowed;
        assert_eq!(
            world.session.open(samples::MICROPHONE),
            GrantStatus::Granted
        );
        assert_eq!(world.records.prompted.lock().unwrap().len(), 2);
        assert_eq!(world.settings.quits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn spec_permgrant_009_a_prompt_macos_will_not_show_opens_the_list() {
        let world = world(GrantStatus::NotGranted);
        *world.records.answer.lock().unwrap() = Prompted::NotAsked;
        assert_eq!(
            world.session.open(samples::MICROPHONE),
            GrantStatus::NotGranted
        );
        assert_eq!(
            *world.settings.opened.lock().unwrap(),
            vec![samples::MICROPHONE]
        );
    }

    #[test]
    fn spec_permgrant_003_open_shows_the_card_and_opens_the_list() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::SCREEN_RECORDING);
        assert_eq!(
            *world.settings.opened.lock().unwrap(),
            vec![samples::SCREEN_RECORDING]
        );
        let shown = last(&world).unwrap();
        assert_eq!(shown.stage, Stage::Waiting);
        assert_eq!(shown.target, Target::Hidden);
        assert!(shown.card.is_some());
    }

    #[test]
    fn spec_permgrant_002_each_view_handed_over_carries_a_newer_revision() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        let attempt = world.session.begin_drag().unwrap();
        world.session.drag_ended(attempt, None);
        world.session.close();
        let shown = world.surface.0.lock().unwrap().clone();
        assert!(shown.len() >= 4);
        assert!(shown
            .windows(2)
            .all(|pair| pair[1].revision > pair[0].revision));
        assert_eq!(world.session.view(), *shown.last().unwrap());
        let older = shown[shown.len() - 2];
        assert!(!older.newer_than(shown.last().unwrap().revision));
        assert!(shown.last().unwrap().newer_than(older.revision));
    }

    #[test]
    fn spec_permgrant_003_an_old_attempts_misses_never_count_for_a_new_one() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        let old = world.session.begin_drag().unwrap();
        world.session.drag_ended(old, None);
        world.session.open(samples::SCREEN_RECORDING);
        for _ in 0..super::LOST_AFTER_MISSES {
            assert!(!world.session.reports_settings(old, true));
        }
        let current = world.session.begin_drag().unwrap();
        assert_ne!(current, old);
        assert!(!world.session.reports_settings(current, true));
    }

    #[test]
    fn spec_permgrant_003_a_settings_window_missing_for_a_moment_keeps_the_card() {
        let world = world(GrantStatus::NotGranted);
        world.pointer.0.store(true, Ordering::SeqCst);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        let beside = last(&world).unwrap().card;
        let attempt = world.session.begin_drag().unwrap();
        world
            .session
            .drag_moved(attempt, Point { x: 700.0, y: 400.0 });
        *world.settings.window.lock().unwrap() = None;
        for _ in 1..super::LOST_AFTER_MISSES {
            world.scheduler.tick();
        }
        let held = last(&world).unwrap();
        assert_eq!(held.card, beside);
        assert_eq!(held.target, Target::Hot);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        *world.settings.window.lock().unwrap() = None;
        for _ in 1..super::LOST_AFTER_MISSES {
            world.scheduler.tick();
        }
        assert_eq!(last(&world).unwrap().target, Target::Hot);
        world.scheduler.tick();
        let lost = last(&world).unwrap();
        assert_ne!(lost.card, beside);
        assert_eq!(lost.target, Target::Hidden);
    }

    #[test]
    fn spec_permgrant_003_dragging_over_the_list_lights_the_target() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        let attempt = world.session.begin_drag().unwrap();
        assert_eq!(last(&world).unwrap().target, Target::Ready);
        world
            .session
            .drag_moved(attempt, Point { x: 700.0, y: 400.0 });
        let hot = last(&world).unwrap();
        assert_eq!(hot.target, Target::Hot);
        assert!(hot.target_area.is_some());
        assert_eq!(world.session.begin_drag(), None);
    }

    #[test]
    fn spec_permgrant_004_a_grant_seen_by_the_probe_settles_and_hides() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.probe.0.lock().unwrap() = GrantStatus::Granted;
        assert_eq!(world.scheduler.tick(), vec![true]);
        assert_eq!(last(&world).unwrap().stage, Stage::Granted);
        assert_eq!(world.scheduler.tick(), vec![false]);
        world.scheduler.settle();
        assert_eq!(
            world
                .surface
                .0
                .lock()
                .unwrap()
                .last()
                .map(|shown| shown.view),
            Some(None)
        );
    }

    #[test]
    fn spec_permgrant_004_a_failed_open_still_guides() {
        let world = world(GrantStatus::NotGranted);
        world.settings.refuse.store(true, Ordering::SeqCst);
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn an_unchanged_view_is_not_shown_again() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        let before = world.surface.0.lock().unwrap().len();
        world.scheduler.tick();
        world.scheduler.tick();
        assert_eq!(world.surface.0.lock().unwrap().len(), before);
    }

    #[test]
    fn reopening_stops_the_old_watch() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        world.session.open(samples::SCREEN_RECORDING);
        assert_eq!(world.scheduler.scheduled.load(Ordering::SeqCst), 2);
        assert_eq!(world.scheduler.tick(), vec![false, true]);
    }

    #[test]
    fn closing_hides_and_stops_watching() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        world.session.close();
        assert_eq!(
            world
                .surface
                .0
                .lock()
                .unwrap()
                .last()
                .map(|shown| shown.view),
            Some(None)
        );
        assert_eq!(world.scheduler.tick(), vec![false]);
    }

    struct HeldDrag(Mutex<Option<Box<dyn DragListener>>>);

    impl GuideDrag for HeldDrag {
        fn start(
            &self,
            listener: Box<dyn DragListener>,
            _: Option<&DragPicture>,
        ) -> Result<(), DragFailure> {
            *self.0.lock().unwrap() = Some(listener);
            Ok(())
        }
    }

    struct RefusedDrag;

    impl GuideDrag for RefusedDrag {
        fn start(
            &self,
            _: Box<dyn DragListener>,
            _: Option<&DragPicture>,
        ) -> Result<(), DragFailure> {
            Err(DragFailure::NoAppBundle)
        }
    }

    #[test]
    fn spec_permgrant_003_a_native_drag_reports_into_its_own_attempt() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        *world.settings.window.lock().unwrap() = Some(WINDOW);
        world.scheduler.tick();
        let held = HeldDrag(Mutex::new(None));
        world.session.drag(&held, None).unwrap();
        let listener = held.0.lock().unwrap().take().unwrap();
        listener.moved(Point { x: 700.0, y: 400.0 });
        assert_eq!(last(&world).unwrap().target, Target::Hot);
        listener.ended(Some(Point { x: 700.0, y: 400.0 }));
        assert_eq!(last(&world).unwrap().stage, Stage::Dropped);
    }

    #[test]
    fn spec_permgrant_003_a_drag_from_a_closed_guide_lands_nowhere() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        let held = HeldDrag(Mutex::new(None));
        world.session.drag(&held, None).unwrap();
        let listener = held.0.lock().unwrap().take().unwrap();
        world.session.open(samples::SCREEN_RECORDING);
        listener.ended(Some(Point { x: 700.0, y: 400.0 }));
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
    }

    #[test]
    fn spec_permgrant_003_a_drag_that_cannot_start_returns_the_hand() {
        let world = world(GrantStatus::NotGranted);
        world.session.open(samples::ACCESSIBILITY);
        assert_eq!(
            world.session.drag(&RefusedDrag, None),
            Err(DragFailure::NoAppBundle)
        );
        assert_eq!(last(&world).unwrap().stage, Stage::Waiting);
        assert!(world.session.begin_drag().is_some());
    }

    #[test]
    fn a_drag_with_no_guide_is_refused() {
        let world = world(GrantStatus::NotGranted);
        assert_eq!(
            world.session.drag(&RefusedDrag, None),
            Err(DragFailure::NotGuiding)
        );
    }

    #[test]
    fn spec_permgrant_003_a_drag_picture_must_fit_its_grab() {
        let grab = Point { x: 20.0, y: 22.0 };
        assert!(DragPicture::new(vec![1], 118.0, 44.0, grab).is_some());
        assert!(DragPicture::new(vec![1], 118.0, 44.0, Point { x: 200.0, y: 22.0 }).is_none());
        assert!(DragPicture::new(vec![1], 4000.0, 44.0, grab).is_none());
        assert!(DragPicture::new(Vec::new(), 118.0, 44.0, grab).is_none());
        assert!(DragPicture::new(vec![0; 600 * 1024], 118.0, 44.0, grab).is_none());
    }
}
