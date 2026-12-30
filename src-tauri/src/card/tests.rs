use std::sync::{Arc, Mutex};

use super::application::{Card, Cards, Choice, Face, Surface, Told, LEAVING_TICKS};
use super::domain::{place, Place, Point, Rect, Screen, Size, PARTS, REACH};

fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn screen(x: f64, y: f64, width: f64, height: f64) -> Screen {
    Screen {
        all: Rect {
            x,
            y,
            width,
            height,
        },
        free: Rect {
            x,
            y: y + 37.0,
            width,
            height: height - 37.0 - 70.0,
        },
    }
}

fn screens() -> Vec<Screen> {
    vec![
        screen(0.0, 0.0, 1_440.0, 900.0),
        screen(-1_920.0, -200.0, 1_920.0, 1_080.0),
        screen(1_440.0, 100.0, 1_024.0, 640.0),
    ]
}

const SIZES: [(f64, f64); 4] = [(90.0, 40.0), (262.0, 110.0), (340.0, 260.0), (340.0, 500.0)];

#[test]
fn spec_onscreen_013_the_card_stays_on_the_screen_and_off_the_spot() {
    let all = screens();
    let mut sides = std::collections::HashSet::new();
    for screen in &all {
        let Screen { all: whole, free } = *screen;
        let near = at(whole.x + 5.0, whole.y + 5.0);
        for (width, height) in SIZES {
            for x in 0..=40 {
                for y in 0..=40 {
                    let spot = at(f64::from(x) * 25.0, f64::from(y) * 25.0);
                    let put = place(&all, near, Some(spot), Size { width, height }).unwrap();
                    let Place { card, window, .. } = put;
                    let tip = put.tip.unwrap();
                    let real = at(window.x + tip.x, window.y + tip.y);
                    assert_eq!(real.x, whole.x + whole.width * spot.x / 1_000.0);
                    assert_eq!(real.y, whole.y + whole.height * spot.y / 1_000.0);
                    assert!(!card.holds(real), "{put:?}");
                    assert!(card.x >= free.x && card.right() <= free.right(), "{put:?}");
                    assert!(
                        card.y >= free.y && card.bottom() <= free.bottom(),
                        "{put:?}"
                    );
                    for corner in [at(card.x, card.y), at(card.right(), card.bottom()), real] {
                        assert!(window.holds(corner), "{put:?}");
                    }
                    let beside = card.right() + REACH <= real.x || card.x >= real.x + REACH;
                    assert!(beside, "{put:?}");
                    assert_eq!(put.is_left, card.x < real.x);
                    sides.insert((put.is_left, put.is_above));
                }
            }
        }
    }
    assert_eq!(sides.len(), 4);
}

#[test]
fn spec_onscreen_013_a_card_without_a_spot_opens_by_the_mouse_and_without_a_pointer() {
    let all = screens();
    let size = Size {
        width: 200.0,
        height: 60.0,
    };
    let put = place(&all, at(-400.0, 300.0), None, size).unwrap();
    assert_eq!((put.card.x, put.card.y), (-400.0 + REACH, 300.0 + REACH));
    assert_eq!(put.tip, None);
    let gone = place(&all, at(9_000.0, 0.0), Some(at(1.0, 1.0)), size).unwrap();
    assert_eq!(gone.tip, None);
    assert!(all[0].free.holds(at(gone.card.x, gone.card.y)));
    assert_eq!(place(&[], at(0.0, 0.0), None, size), None);
}

#[derive(Default)]
struct Fake {
    did: Mutex<Vec<String>>,
    told: Mutex<Vec<Told>>,
    mouse: Mutex<Option<Point>>,
}

impl Fake {
    fn wrote(&self, what: impl Into<String>) {
        self.did.lock().unwrap().push(what.into());
    }
    fn did(&self) -> Vec<String> {
        std::mem::take(&mut self.did.lock().unwrap())
    }
    fn told(&self) -> Vec<Told> {
        std::mem::take(&mut self.told.lock().unwrap())
    }
}

impl Surface for Fake {
    fn screens(&self) -> Vec<Screen> {
        screens()
    }
    fn mouse(&self) -> Option<Point> {
        *self.mouse.lock().unwrap()
    }
    fn draw(&self, card: Option<&Card>) {
        self.wrote(card.map_or("clear".into(), |card| format!("draw {}", card.number)));
    }
    fn put(&self, _: Rect) {
        self.wrote("put");
    }
    fn show(&self) {
        self.wrote("show");
    }
    fn hide(&self) {
        self.wrote("hide");
    }
    fn take_clicks(&self, takes: bool) {
        self.wrote(format!("clicks {takes}"));
    }
    fn mouse_at(&self, at: Option<Point>) {
        self.wrote(if at.is_some() { "mouse" } else { "no mouse" });
    }
    fn tell_panel(&self, told: Told) {
        self.told.lock().unwrap().push(told);
    }
    fn copy(&self, words: &str) -> bool {
        self.wrote(format!("copy {words}"));
        words != "refused"
    }
}

fn line(number: u64, copy: Option<&str>) -> Card {
    Card {
        number,
        near: at(300.0, 300.0),
        at: None,
        face: Face::Line {
            text: "Here".into(),
            copy: copy.map(Into::into),
        },
    }
}

const SIZE: Size = Size {
    width: 100.0,
    height: 50.0,
};

fn bench() -> (Arc<Fake>, Cards) {
    let fake = Arc::new(Fake::default());
    let cards = Cards::new(fake.clone());
    cards.may_take_clicks();
    (fake, cards)
}

#[test]
fn spec_onscreen_013_a_size_that_comes_late_places_nothing() {
    let (fake, cards) = bench();
    cards.show(line(1, None));
    cards.show(line(2, None));
    assert_eq!(cards.sized(1, SIZE), None);
    assert_eq!(fake.did(), ["draw 1", "draw 2"]);
    assert!(cards.sized(2, SIZE).is_some());
    assert!(cards.sized(2, SIZE).is_some());
    assert_eq!(fake.did(), ["put", "show", "put"]);
    cards.hide();
    assert_eq!(cards.sized(2, SIZE), None);
}

#[test]
fn spec_onscreen_011_the_window_goes_once_the_card_has_left_unless_another_came() {
    let (fake, cards) = bench();
    cards.show(line(1, None));
    cards.sized(1, SIZE);
    cards.hide();
    cards.hide();
    assert_eq!(fake.did(), ["draw 1", "put", "show", "clear"]);
    for _ in 1..LEAVING_TICKS {
        cards.tick();
    }
    assert_eq!(fake.did(), [""; 0]);
    cards.tick();
    cards.tick();
    assert_eq!(fake.did(), ["hide"]);
    cards.show(line(2, None));
    cards.sized(2, SIZE);
    cards.hide();
    cards.show(line(3, None));
    fake.did();
    for _ in 0..=LEAVING_TICKS {
        cards.tick();
    }
    assert_eq!(fake.did(), [""; 0]);
    cards.hide();
    for _ in 0..LEAVING_TICKS {
        cards.tick();
    }
    assert_eq!(fake.did(), ["clear", "hide"]);
}

#[test]
fn spec_onscreen_013_only_the_card_under_the_mouse_takes_clicks() {
    let (fake, cards) = bench();
    let over = |number, is_over| Told::Mouse { number, is_over };
    let mouse = |x, y| *fake.mouse.lock().unwrap() = Some(at(x, y));
    cards.tick();
    mouse(330.0, 330.0);
    cards.show(line(1, None));
    cards.tick();
    assert_eq!(fake.told(), []);
    cards.sized(1, SIZE);
    fake.did();
    cards.tick();
    cards.tick();
    assert_eq!(fake.did(), ["mouse", "clicks true", "mouse"]);
    assert_eq!(fake.told(), [over(1, true)]);
    mouse(305.0, 305.0);
    cards.tick();
    cards.tick();
    assert_eq!(fake.did(), ["no mouse", "clicks false"]);
    assert_eq!(fake.told(), [over(1, false)]);
    mouse(330.0, 330.0);
    cards.tick();
    fake.did();
    cards.show(line(2, None));
    assert_eq!(fake.did(), ["clicks false", "no mouse", "draw 2"]);
    cards.sized(2, SIZE);
    cards.tick();
    assert_eq!(fake.told(), [over(1, true), over(2, true)]);
    cards.hide();
    assert!(fake.did().contains(&"clicks false".to_owned()));
}

#[test]
fn spec_onscreen_013_a_window_that_would_take_the_keyboard_gets_no_clicks() {
    let fake = Arc::new(Fake::default());
    let cards = Cards::new(fake.clone());
    assert!(!cards.takes_clicks());
    cards.show(line(1, None));
    cards.sized(1, SIZE);
    *fake.mouse.lock().unwrap() = Some(at(330.0, 330.0));
    cards.tick();
    assert!(!fake.did().contains(&"clicks true".to_owned()));
    assert_eq!(fake.told().len(), 1);
}

#[test]
fn spec_onscreen_010_a_press_names_its_card_and_copies_only_what_that_card_holds() {
    let (fake, cards) = bench();
    cards.show(line(4, Some("Hi Dana")));
    assert!(cards.copy(3).is_err());
    assert!(cards.copy(4).is_ok());
    cards.show(line(4, Some("refused")));
    assert!(cards.copy(4).is_err());
    let question = Face::Question {
        question: "Which?".into(),
        choices: vec![Choice {
            label: "S".into(),
            means: "Small".into(),
        }],
        picked: None,
        is_failed: false,
    };
    cards.show(Card {
        face: question,
        ..line(5, None)
    });
    assert!(cards.copy(5).is_err());
    assert_eq!(
        fake.did(),
        ["draw 4", "copy Hi Dana", "draw 4", "copy refused", "draw 5"]
    );
    cards.close(5);
    cards.pick(5, "S".into());
    let label = "S".into();
    assert_eq!(
        fake.told(),
        [
            Told::Closed { number: 5 },
            Told::Picked { number: 5, label }
        ]
    );
}

#[test]
fn spec_onscreen_013_a_card_page_that_reloads_draws_the_same_card_again() {
    let (fake, cards) = bench();
    cards.show(line(1, None));
    cards.sized(1, SIZE);
    cards.page_reloading();
    cards.page_reloading();
    assert_eq!(fake.did(), ["draw 1", "put", "show", "hide"]);
    assert_eq!(cards.shown(), Some(line(1, None)));
    cards.sized(1, SIZE);
    assert_eq!(fake.did(), ["put", "show"]);
    *fake.mouse.lock().unwrap() = Some(at(330.0, 330.0));
    cards.tick();
    cards.page_reloading();
    let over = |is_over| Told::Mouse { number: 1, is_over };
    assert_eq!(fake.told(), [over(true), over(false)]);
}

#[test]
fn spec_onscreen_013_a_spot_means_the_same_on_the_wire_and_on_the_screen() {
    let shapes = include_str!("../../../protocol/product/areas/desk/schema.json");
    let shapes: serde_json::Value = serde_json::from_str(shapes).unwrap();
    for part in ["x", "y"] {
        let most = &shapes["$defs"]["ScreenSpot"]["properties"][part]["maximum"];
        assert_eq!(most.as_f64(), Some(PARTS));
    }
}
