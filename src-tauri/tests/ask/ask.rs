use std::sync::{Arc, Mutex};

use super::application::{AskScreen, Asks, BarTold, PictureOf, ScreenCamera, Takes, STUCK_TICKS};
use super::domain::{AskKeys, Chord, Keys, Modifiers, NoPicture, Told, HOLD_TICKS};

use crate::card::domain::Point;
use crate::typing::application::FieldFinder;

const BOTH: Modifiers = Modifiers {
    control: true,
    option: true,
    shift: false,
    command: false,
};
const NONE: Modifiers = Modifiers {
    control: false,
    option: false,
    shift: false,
    command: false,
};

#[test]
fn spec_holdask_001_any_order_of_keys_pairs_each_hold_with_one_end() {
    let mut keys = Vec::new();
    for bits in 0..8u8 {
        for presses in 0..2 {
            keys.push(Keys {
                first: bits & 1 != 0,
                second: bits & 2 != 0,
                others: bits & 4 != 0,
                presses,
            });
        }
    }
    let mut seen = std::collections::HashSet::from([Chord::default()]);
    let mut waiting = vec![Chord::default()];
    while let Some(chord) = waiting.pop() {
        for &keys in &keys {
            for free in [true, false] {
                let (next, told) = chord.next(keys, free);
                let was = matches!(chord, Chord::Held { .. });
                let is = matches!(next, Chord::Held { .. });
                match told {
                    Some(Told::Held) => assert!(!was && is && free && keys.chord()),
                    Some(Told::LetGo) => assert!(was && !is && !keys.others),
                    Some(Told::Cancelled) => assert!(was && !is),
                    None => assert_eq!(was, is),
                }
                if seen.insert(next) {
                    waiting.push(next);
                }
            }
        }
    }
    assert!(seen.len() > usize::from(HOLD_TICKS));
}

#[derive(Default)]
struct Screen(Mutex<Vec<String>>);

impl Screen {
    fn did(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
    fn wrote(&self, what: String) {
        self.0.lock().unwrap().push(what);
    }
}

impl AskScreen for Screen {
    fn show_bar(&self) {
        self.wrote("show".into());
    }
    fn hide_bar(&self) {
        self.wrote("hide".into());
    }
    fn tell_bar(&self, told: BarTold) {
        self.wrote(match told {
            BarTold::Held { id, seen } => format!("held {id} {seen}"),
            BarTold::LetGo { id } => format!("let go {id}"),
            BarTold::Cancelled { id } => format!("cancelled {id}"),
        });
    }
    fn tell_panel(&self) {
        self.wrote("panel".into());
    }
}

struct Camera(bool);

impl ScreenCamera for Camera {
    fn may_take(&self) -> bool {
        self.0
    }
    fn pointer(&self) -> Option<Point> {
        Some(Point { x: 7.0, y: 9.0 })
    }
    fn take(&self, pointer: Option<Point>, of: PictureOf) -> Takes {
        assert_eq!(pointer, self.pointer());
        let last = if of == PictureOf::Everything { 3 } else { 2 };
        Box::pin(async move { Ok(Arc::from([1u8, last].as_slice())) })
    }
}

#[derive(Default)]
struct Finder(Mutex<Vec<Option<u64>>>);

impl FieldFinder for Finder {
    fn held(&self, ask: u64) {
        self.0.lock().unwrap().push(Some(ask));
    }
    fn let_go(&self) {
        self.0.lock().unwrap().push(None);
    }
}

struct Bench {
    asks: Asks,
    screen: Arc<Screen>,
    finder: Arc<Finder>,
}

impl Bench {
    fn new(may_take: bool) -> Self {
        let screen = Arc::new(Screen::default());
        let finder = Arc::new(Finder::default());
        Self {
            asks: Asks::new(
                screen.clone(),
                Arc::new(Camera(may_take)),
                finder.clone(),
                AskKeys::ControlOption,
            ),
            screen,
            finder,
        }
    }
    fn hold(&self) {
        for _ in 0..=HOLD_TICKS {
            self.asks.down(BOTH, 0);
        }
    }
    fn picture(&self, id: u64) -> Result<Vec<u8>, NoPicture> {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(self.asks.picture(id))
            .map(|bytes| bytes.to_vec())
    }
}

#[test]
fn spec_holdask_001_a_short_press_or_another_key_asks_nothing() {
    let bench = Bench::new(true);
    for _ in 0..HOLD_TICKS {
        bench.asks.down(BOTH, 0);
    }
    bench.asks.down(NONE, 0);
    bench.asks.down(BOTH, 0);
    for _ in 0..HOLD_TICKS * 2 {
        bench.asks.down(BOTH, 1);
    }
    bench.asks.down(NONE, 1);
    for _ in 0..HOLD_TICKS * 2 {
        bench.asks.down(BOTH, 2);
    }
    assert_eq!(bench.screen.did(), Vec::<String>::new());
}

#[test]
fn spec_onscreen_001_the_field_is_looked_for_only_while_the_keys_are_held() {
    let bench = Bench::new(true);
    bench.hold();
    assert_eq!(*bench.finder.0.lock().unwrap(), [Some(1)]);
    bench.asks.down(NONE, 0);
    assert_eq!(*bench.finder.0.lock().unwrap(), [Some(1), None]);
}

#[test]
fn spec_holdask_002_the_words_and_the_picture_wait_until_the_panel_takes_them() {
    let bench = Bench::new(true);
    bench.hold();
    bench.asks.down(NONE, 0);
    assert!(bench.asks.said(1, " Is this right? "));
    assert!(!bench.asks.said(1, "again"));
    assert_eq!(
        bench.screen.did(),
        ["held 1 true", "show", "let go 1", "panel"]
    );
    bench.asks.bar_done();
    assert_eq!(bench.screen.did(), ["hide"]);
    let asked = bench.asks.next().unwrap();
    assert_eq!((asked.id, asked.words.as_str()), (1, "Is this right?"));
    assert_eq!(bench.asks.next(), Some(asked));
    assert_eq!(bench.picture(1), Ok(vec![1, 2]));
    bench.asks.taken(1);
    assert_eq!(bench.asks.next(), None);
    assert_eq!(bench.picture(1), Err(NoPicture::Failed));
}

#[test]
fn spec_holdask_003_no_words_and_a_cancelled_hold_leave_nothing() {
    let bench = Bench::new(true);
    bench.hold();
    bench.asks.down(NONE, 0);
    bench.asks.said(1, "  ");
    assert_eq!(bench.asks.next(), None);
    bench.hold();
    bench.asks.down(BOTH, 1);
    bench.asks.said(2, "too late");
    assert_eq!(bench.asks.next(), None);
    assert_eq!(
        bench.screen.did()[3..],
        ["held 2 true", "show", "cancelled 2"]
    );
}

#[test]
fn a_second_hold_waits_for_the_first_ones_words() {
    let bench = Bench::new(true);
    bench.hold();
    bench.asks.down(NONE, 0);
    bench.hold();
    bench.screen.did();
    bench.asks.said(1, "first");
    bench.asks.down(BOTH, 0);
    assert_eq!(bench.screen.did(), ["panel", "held 2 true", "show"]);
    bench.asks.bar_done();
    assert_eq!(bench.screen.did(), Vec::<String>::new());
}

#[test]
fn a_bar_that_never_answers_does_not_hold_the_keys_forever() {
    let bench = Bench::new(true);
    bench.hold();
    bench.asks.down(NONE, 0);
    bench.screen.did();
    for _ in 0..STUCK_TICKS {
        bench.asks.down(NONE, 0);
    }
    assert_eq!(bench.screen.did(), ["hide"]);
    assert!(!bench.asks.said(1, "far too late"));
    bench.hold();
    assert_eq!(bench.screen.did(), ["held 2 true", "show"]);
}

#[test]
fn spec_holdask_005_without_the_permission_the_words_go_alone() {
    let bench = Bench::new(false);
    bench.hold();
    bench.asks.down(NONE, 0);
    bench.asks.said(1, "words");
    let asked = bench.asks.next().unwrap();
    assert!(!asked.seen);
    assert_eq!(asked.near, Point { x: 7.0, y: 9.0 });
    assert_eq!(bench.picture(1), Err(NoPicture::NotAllowed));
}

#[test]
fn spec_holdask_006_the_chosen_two_keys_ask_and_no_others() {
    for bits in 0..16u8 {
        let down = Modifiers {
            control: bits & 1 != 0,
            option: bits & 2 != 0,
            shift: bits & 4 != 0,
            command: bits & 8 != 0,
        };
        let asking: Vec<_> = AskKeys::ALL
            .into_iter()
            .filter(|keys| keys.read(down, 0).chord())
            .collect();
        let expected = match bits {
            0b0011 => vec![AskKeys::ControlOption],
            0b1010 => vec![AskKeys::OptionCommand],
            0b1001 => vec![AskKeys::ControlCommand],
            0b0101 => vec![AskKeys::ControlShift],
            0b0110 => vec![AskKeys::OptionShift],
            _ => vec![],
        };
        assert_eq!(asking, expected, "{down:?}");
    }
    for keys in AskKeys::ALL {
        assert_eq!(AskKeys::named(keys.name()), Some(keys));
    }
}

#[test]
fn spec_holdask_006_a_changed_choice_holds_at_once() {
    let bench = Bench::new(true);
    bench.asks.use_keys(AskKeys::Off);
    bench.hold();
    assert_eq!(bench.screen.did(), Vec::<String>::new());
    bench.asks.down(NONE, 0);
    bench.asks.use_keys(AskKeys::ControlOption);
    bench.asks.down(NONE, 0);
    bench.hold();
    assert_eq!(bench.screen.did(), ["held 1 true", "show"]);
}

#[test]
fn spec_holdask_006_a_changed_choice_drops_a_hold_and_keeps_what_was_let_go() {
    let bench = Bench::new(true);
    bench.hold();
    bench.screen.did();
    bench.asks.use_keys(AskKeys::ControlOption);
    assert_eq!(bench.screen.did(), Vec::<String>::new());
    bench.asks.use_keys(AskKeys::Off);
    bench.hold();
    assert_eq!(bench.screen.did(), ["cancelled 1"]);
    assert!(!bench.asks.said(1, "not meant to be sent"));
    bench.asks.use_keys(AskKeys::ControlOption);
    bench.asks.down(NONE, 0);
    bench.hold();
    bench.asks.down(NONE, 0);
    bench.asks.use_keys(AskKeys::Off);
    assert!(bench.asks.said(2, "let go before the change"));
}

#[derive(Default)]
struct Impatient {
    asks: std::sync::OnceLock<Arc<Asks>>,
    shown: Mutex<u32>,
}

impl Impatient {
    fn main_thread_answers(&self) {
        let asks = self.asks.get().unwrap().clone();
        let (answered, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            asks.next();
            let _ = answered.send(());
        });
        answer
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the desk is locked while the screen is waited for");
    }
}

impl AskScreen for Impatient {
    fn show_bar(&self) {
        self.main_thread_answers();
        *self.shown.lock().unwrap() += 1;
    }
    fn hide_bar(&self) {
        self.main_thread_answers();
        let asks = self.asks.get().unwrap();
        for _ in 0..=HOLD_TICKS {
            asks.down(BOTH, 0);
        }
    }
    fn tell_bar(&self, _: BarTold) {
        self.main_thread_answers();
    }
    fn tell_panel(&self) {
        self.main_thread_answers();
    }
}

#[test]
fn the_screen_is_waited_for_without_the_desk_and_a_late_hide_does_not_hide_a_new_hold() {
    let screen = Arc::new(Impatient::default());
    let asks = Arc::new(Asks::new(
        screen.clone(),
        Arc::new(Camera(true)),
        Arc::new(Finder::default()),
        AskKeys::ControlOption,
    ));
    assert!(screen.asks.set(asks.clone()).is_ok());
    for _ in 0..=HOLD_TICKS {
        asks.down(BOTH, 0);
    }
    asks.down(NONE, 0);
    assert!(asks.said(1, "words"));
    assert_eq!(*screen.shown.lock().unwrap(), 1);
    asks.bar_done();
    assert_eq!(*screen.shown.lock().unwrap(), 3);
}

#[test]
fn spec_holdask_006_settings_offers_exactly_these_keys() {
    let offered = include_str!("../../../src/desktop/settings/model/ask-keys.ts");
    for keys in AskKeys::ALL {
        assert!(
            offered.contains(&format!("\"{}\"", keys.name())),
            "{keys:?}"
        );
    }
}

struct Meddler {
    asks: std::sync::OnceLock<Arc<Asks>>,
    in_camera: bool,
    told: Mutex<Vec<BarTold>>,
}

impl Meddler {
    fn choose_off(&self) {
        self.asks.get().unwrap().use_keys(AskKeys::Off);
    }
}

impl ScreenCamera for Meddler {
    fn may_take(&self) -> bool {
        if self.in_camera {
            self.choose_off();
        }
        false
    }
    fn pointer(&self) -> Option<Point> {
        None
    }
    fn take(&self, _: Option<Point>, _: PictureOf) -> Takes {
        unreachable!("the screen may not be taken")
    }
}

impl AskScreen for Meddler {
    fn show_bar(&self) {}
    fn hide_bar(&self) {}
    fn tell_bar(&self, told: BarTold) {
        if matches!(told, BarTold::Held { .. }) && !self.in_camera {
            self.choose_off();
        }
        self.told.lock().unwrap().push(told);
    }
    fn tell_panel(&self) {}
}

#[test]
fn spec_holdask_006_a_choice_changed_while_a_hold_begins_leaves_nothing_listening() {
    for in_camera in [true, false] {
        let meddler = Arc::new(Meddler {
            asks: std::sync::OnceLock::new(),
            in_camera,
            told: Mutex::default(),
        });
        let asks = Arc::new(Asks::new(
            meddler.clone(),
            meddler.clone(),
            Arc::new(Finder::default()),
            AskKeys::ControlOption,
        ));
        assert!(meddler.asks.set(asks.clone()).is_ok());
        for _ in 0..=HOLD_TICKS {
            asks.down(BOTH, 0);
        }
        let told = std::mem::take(&mut *meddler.told.lock().unwrap());
        if in_camera {
            assert_eq!(told, []);
        } else {
            assert_eq!(told.last(), Some(&BarTold::Cancelled { id: 1 }));
        }
        assert!(!asks.said(1, "not meant to be sent"));
    }
}

#[tokio::test]
async fn spec_onscreen_033_a_look_takes_all_of_the_screen_or_says_it_may_not() {
    let near = Bench::new(true).asks.pointer();
    let look = Bench::new(true).asks.look(near).await;
    assert_eq!(look.as_deref(), Ok([1u8, 3].as_slice()));
    let look = Bench::new(false).asks.look(near).await;
    assert_eq!(look, Err(NoPicture::NotAllowed));
}
