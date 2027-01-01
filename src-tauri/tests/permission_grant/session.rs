use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::GrantSession;
use crate::permission_grant::application::ports::{
    DragFailure, DragListener, GrantStatus, GuideDrag, GuideSurface, PermissionProbe, Pointer,
    Prompted, Scheduler, SettingsFailure, ShownView, SystemRecords, SystemSettings,
};
use nessa_permission_grant_core::{
    samples, DragPicture, FoundWindow, Guide, GuideView, Holder, Permission, Point, Rect,
    SettingsWindow, Stage, Target, LET_GO_AFTER_LOOKS, LOST_AFTER_MISSES, UNOPENED_AFTER_MISSES,
};

struct FakeProbe(Mutex<GrantStatus>, AtomicUsize);

impl PermissionProbe for FakeProbe {
    fn status(&self, _: Permission) -> GrantStatus {
        self.1.fetch_add(1, Ordering::SeqCst);
        *self.0.lock().unwrap()
    }
}

struct FakeSettings {
    opened: Mutex<Vec<Permission>>,
    window: Mutex<Option<SettingsWindow>>,
    refuse: AtomicBool,
    quits: AtomicUsize,
    on_quit: Mutex<Option<Once>>,
    searches: AtomicUsize,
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
        if let Some(on_quit) = self.on_quit.lock().unwrap().take() {
            on_quit();
        }
        self.quits.fetch_add(1, Ordering::SeqCst);
    }

    fn window(&self) -> Option<FoundWindow> {
        self.searches.fetch_add(1, Ordering::SeqCst);
        let window = *self.window.lock().unwrap();
        window.map(|window| FoundWindow { id: 7, window })
    }

    fn frame(&self, _: u32) -> Option<Rect> {
        let window = *self.window.lock().unwrap();
        window.map(|window| window.frame)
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
struct FakeSurface(Mutex<Vec<ShownView>>, AtomicUsize, Mutex<Vec<Task>>);

impl FakeSurface {
    fn frame(&self) -> usize {
        let mut tasks = std::mem::take(&mut *self.2.lock().unwrap());
        tasks.retain_mut(|task| task());
        self.2.lock().unwrap().extend(tasks);
        self.2.lock().unwrap().len()
    }
}

impl GuideSurface for FakeSurface {
    fn prepare(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }

    fn show(&self, shown: ShownView) {
        self.0.lock().unwrap().push(shown);
    }

    fn each_frame(&self, task: Task) {
        self.2.lock().unwrap().push(task);
    }
}

type Task = Box<dyn FnMut() -> bool + Send>;
type Once = Box<dyn FnOnce() + Send>;

struct Repeating {
    period: Duration,
    waited: Duration,
    task: Task,
}

#[derive(Default)]
struct ManualScheduler {
    repeating: Mutex<Vec<Repeating>>,
    later: Mutex<Vec<Once>>,
}

impl Scheduler for ManualScheduler {
    fn every(&self, period: Duration, task: Task) {
        self.repeating.lock().unwrap().push(Repeating {
            period,
            waited: period,
            task,
        });
    }

    fn after(&self, _: Duration, task: Once) {
        self.later.lock().unwrap().push(task);
    }
}

impl ManualScheduler {
    fn tick(&self) {
        let mut tasks = std::mem::take(&mut *self.repeating.lock().unwrap());
        tasks.retain_mut(|each| {
            each.waited += super::WATCH_EVERY;
            if each.waited < each.period {
                return true;
            }
            each.waited = Duration::ZERO;
            (each.task)()
        });
        self.repeating.lock().unwrap().extend(tasks);
    }

    fn running(&self) -> usize {
        self.repeating.lock().unwrap().len()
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
    let probe = Arc::new(FakeProbe(Mutex::new(status), AtomicUsize::new(0)));
    let settings = Arc::new(FakeSettings {
        opened: Mutex::new(Vec::new()),
        window: Mutex::new(None),
        refuse: AtomicBool::new(false),
        quits: AtomicUsize::new(0),
        on_quit: Mutex::new(None),
        searches: AtomicUsize::new(0),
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
        world.session.open(samples::SCREEN_RECORDING).status,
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
fn spec_permgrant_011_a_page_closes_only_the_guide_it_opened() {
    let world = world(GrantStatus::NotGranted);
    let first = world.session.open(samples::ACCESSIBILITY).attempt.unwrap();
    let second = world.session.open(samples::ACCESSIBILITY).attempt.unwrap();
    world.session.close_attempt(first);
    assert_eq!(last(&world).unwrap().attempt, second);
    world.session.close_attempt(second);
    assert_eq!(world.session.guide().guide(), Guide::Closed);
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
    let attempt = world.session.begin_drag().unwrap().0;
    let over_list = Point { x: 700.0, y: 400.0 };
    world.session.drag_moved(attempt, over_list);
    for _ in 0..LET_GO_AFTER_LOOKS * 2 {
        world.scheduler.tick();
    }
    assert_eq!(last(&world).unwrap().target, Target::Hot);
    world.pointer.0.store(false, Ordering::SeqCst);
    for _ in 1..LET_GO_AFTER_LOOKS {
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
        _: Holder,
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
    world.scheduler.tick();
    assert_eq!(world.session.begin_drag(), None);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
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
        let attempt = world.session.begin_drag().unwrap().0;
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
        world.session.open(samples::MICROPHONE).status,
        GrantStatus::NotGranted
    );
    assert_eq!(world.session.guide().guide(), Guide::Closed);
    assert!(world.settings.opened.lock().unwrap().is_empty());
    *world.records.answer.lock().unwrap() = Prompted::Allowed;
    assert_eq!(
        world.session.open(samples::MICROPHONE).status,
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
        world.session.open(samples::MICROPHONE).status,
        GrantStatus::NotGranted
    );
    assert_eq!(
        *world.settings.opened.lock().unwrap(),
        vec![samples::MICROPHONE]
    );
}

#[test]
fn spec_permgrant_015_the_card_comes_in_once_where_it_belongs() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::SCREEN_RECORDING);
    assert_eq!(
        *world.settings.opened.lock().unwrap(),
        vec![samples::SCREEN_RECORDING]
    );
    for _ in 1..UNOPENED_AFTER_MISSES {
        world.scheduler.tick();
    }
    let shown = last(&world).unwrap();
    assert_eq!(shown.stage, Stage::Waiting);
    assert_eq!(shown.target, Target::Hidden);
    assert_eq!(shown.card, None);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let places: Vec<_> = world
        .surface
        .0
        .lock()
        .unwrap()
        .iter()
        .filter_map(|shown| shown.view?.card)
        .collect();
    assert_eq!(places.len(), 1);
    assert!(places[0].y >= WINDOW.frame.y + WINDOW.frame.height);
}

#[test]
fn spec_permgrant_015_the_card_stays_put_while_settings_is_opened_again() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let beside = last(&world).unwrap().card;
    let _ = world.session.drag(&UnfinishedDrag, None);
    *world.settings.window.lock().unwrap() = None;
    world.scheduler.tick();
    world.scheduler.settle();
    for _ in 0..LOST_AFTER_MISSES * 2 {
        world.scheduler.tick();
    }
    assert_eq!(last(&world).unwrap().card, beside);
    assert_eq!(world.session.begin_drag(), None);
    for _ in 0..UNOPENED_AFTER_MISSES {
        world.scheduler.tick();
    }
    assert!(world.session.begin_drag().is_some());
}

#[test]
fn spec_permgrant_015_a_window_long_gone_is_still_waited_for_when_opened_again() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    for _ in 0..UNOPENED_AFTER_MISSES + 5 {
        world.scheduler.tick();
    }
    let _ = world.session.drag(&UnfinishedDrag, None);
    world.scheduler.settle();
    for _ in 1..UNOPENED_AFTER_MISSES {
        world.scheduler.tick();
    }
    assert_eq!(world.session.begin_drag(), None);
    world.scheduler.tick();
    assert!(world.session.begin_drag().is_some());
}

#[test]
fn spec_permgrant_015_an_open_card_goes_before_settings_is_closed_for_another() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::SCREEN_RECORDING);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let surface = world.surface.clone();
    *world.settings.on_quit.lock().unwrap() = Some(Box::new(move || {
        assert_eq!(surface.0.lock().unwrap().last().unwrap().view, None);
    }));
    world.session.open(samples::ACCESSIBILITY);
    assert_eq!(world.records.forgotten.lock().unwrap().len(), 2);
    assert!(world.settings.on_quit.lock().unwrap().is_none());
}

#[test]
fn spec_permgrant_015_the_card_shows_even_when_settings_never_opens() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    for _ in 0..UNOPENED_AFTER_MISSES {
        world.scheduler.tick();
    }
    assert!(last(&world).unwrap().card.is_some());
}

#[test]
fn spec_permgrant_015_the_windows_are_made_before_the_entry_is_cleared() {
    let world = world(GrantStatus::NotGranted);
    let surface = world.surface.clone();
    meanwhile(&world, move |_| {
        assert_eq!(surface.1.load(Ordering::SeqCst), 1);
    });
    world.session.open(samples::ACCESSIBILITY);
    assert_eq!(world.records.forgotten.lock().unwrap().len(), 1);
}

#[test]
fn spec_permgrant_015_a_moving_window_is_followed_at_every_frame_without_a_new_search() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let (searches, asked) = (
        world.settings.searches.load(Ordering::SeqCst),
        world.probe.1.load(Ordering::SeqCst),
    );
    for step in 1..20 {
        let before = last(&world).unwrap().card.unwrap();
        let mut moved = WINDOW;
        moved.frame.x += f64::from(step);
        *world.settings.window.lock().unwrap() = Some(moved);
        assert_eq!(world.surface.frame(), 1);
        assert_eq!(last(&world).unwrap().card.unwrap().x, before.x + 1.0);
    }
    assert_eq!(world.settings.searches.load(Ordering::SeqCst), searches);
    assert_eq!(world.probe.1.load(Ordering::SeqCst), asked);
    world.session.close();
    assert_eq!(world.surface.frame(), 0);
}

#[test]
fn spec_permgrant_015_the_search_moves_the_card_only_when_no_frame_did() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    world.surface.frame();
    let beside = last(&world).unwrap().card.unwrap();
    let mut moved = WINDOW;
    moved.frame.x += 40.0;
    *world.settings.window.lock().unwrap() = Some(moved);
    world.scheduler.tick();
    assert_eq!(last(&world).unwrap().card, Some(beside));
    world.scheduler.tick();
    assert_eq!(last(&world).unwrap().card.unwrap().x, beside.x + 40.0);
}

#[test]
fn spec_permgrant_002_each_view_handed_over_carries_a_newer_revision() {
    let world = world(GrantStatus::NotGranted);
    world.session.open(samples::ACCESSIBILITY);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let attempt = world.session.begin_drag().unwrap().0;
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
    for _ in 1..UNOPENED_AFTER_MISSES {
        world.scheduler.tick();
    }
    world.session.open(samples::SCREEN_RECORDING);
    world.scheduler.tick();
    assert_eq!(last(&world).unwrap().card, None);
}

#[test]
fn spec_permgrant_003_a_settings_window_missing_for_a_moment_keeps_the_card() {
    let world = world(GrantStatus::NotGranted);
    world.pointer.0.store(true, Ordering::SeqCst);
    world.session.open(samples::ACCESSIBILITY);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    world.scheduler.tick();
    let beside = last(&world).unwrap().card;
    let attempt = world.session.begin_drag().unwrap().0;
    world
        .session
        .drag_moved(attempt, Point { x: 700.0, y: 400.0 });
    *world.settings.window.lock().unwrap() = None;
    for _ in 0..LOST_AFTER_MISSES - 1 {
        world.scheduler.tick();
    }
    let held = last(&world).unwrap();
    assert_eq!(held.card, beside);
    assert_eq!(held.target, Target::Hot);
    *world.settings.window.lock().unwrap() = Some(WINDOW);
    for _ in 0..LOST_AFTER_MISSES - 1 {
        world.scheduler.tick();
    }
    *world.settings.window.lock().unwrap() = None;
    for _ in 1..LOST_AFTER_MISSES {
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
    let attempt = world.session.begin_drag().unwrap().0;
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
    world.scheduler.tick();
    assert_eq!(last(&world).unwrap().stage, Stage::Granted);
    for _ in 0..8 {
        world.scheduler.tick();
    }
    assert_eq!(world.scheduler.running(), 0);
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
    assert_eq!(world.scheduler.running(), 4);
    world.scheduler.tick();
    assert_eq!(world.scheduler.running(), 2);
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
    world.scheduler.tick();
    assert_eq!(world.scheduler.running(), 0);
}

struct HeldDrag(Mutex<Option<Box<dyn DragListener>>>);

impl GuideDrag for HeldDrag {
    fn start(
        &self,
        _: Holder,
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
        _: Holder,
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
