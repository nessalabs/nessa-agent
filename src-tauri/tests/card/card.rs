use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use super::application::{
    Card, Cards, Choice, Drawn, Face, Mark, MarkKind, Reply, ReplyPhase, Sizes, StepTo, Surface,
    Told, KEYS_TICKS, LEAVING_TICKS,
};
use super::domain::{
    is_as_seen, is_on_panel, parts_of, place as place_after, safe_area, Ink, Marked, Place, Point,
    Rect, Screen, SeenWindow, Sight, Size, PARTS, REACH,
};
use crate::clicking::application::{Count, Keys, Shows};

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

fn place(
    screens: &[Screen],
    near: Point,
    at: Option<Point>,
    marks: &[Marked],
    card: Size,
    panel: Option<Rect>,
) -> Option<Place> {
    place_after(screens, near, at, marks, card, panel, None)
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
                    let put =
                        place(&all, near, Some(spot), &[], Size { width, height }, None).unwrap();
                    let Place { card, window, .. } = put.clone();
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
                    for corner in [at(card.x, card.y), at(card.right(), card.bottom())] {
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
    let put = place(&all, at(-400.0, 300.0), None, &[], size, None).unwrap();
    assert_eq!((put.card.x, put.card.y), (-400.0 + REACH, 300.0 + REACH));
    assert_eq!(put.tip, None);
    let gone = place(&all, at(9_000.0, 0.0), Some(at(1.0, 1.0)), &[], size, None).unwrap();
    assert_eq!(gone.tip, None);
    assert!(all[0].free.holds(at(gone.card.x, gone.card.y)));
    assert_eq!(place(&[], at(0.0, 0.0), None, &[], size, None), None);
}

#[derive(Default)]
struct Fake {
    did: Mutex<Vec<String>>,
    told: Mutex<Vec<Told>>,
    mouse: Mutex<Option<Point>>,
    sight: Mutex<Sight>,
    pressed: Mutex<bool>,
    keys: Mutex<Option<bool>>,
    text_size: Mutex<u32>,
    after_text_size: Mutex<Option<Box<dyn FnOnce() + Send>>>,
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

fn window(id: u32, x: f64, y: f64, width: f64, height: f64) -> SeenWindow {
    let area = Rect {
        x,
        y,
        width,
        height,
    };
    SeenWindow {
        id,
        area,
        is_panel: false,
    }
}

fn covered() -> Sight {
    Sight {
        windows: vec![window(1, 0.0, 0.0, 1_440.0, 900.0)],
        ..Sight::default()
    }
}

impl Surface for Fake {
    fn screens(&self) -> Vec<Screen> {
        screens()
    }
    fn text_size(&self) -> u32 {
        let size = *self.text_size.lock().unwrap();
        let after = self.after_text_size.lock().unwrap().take();
        if let Some(after) = after {
            after();
        }
        size
    }
    fn mouse(&self) -> Option<Point> {
        *self.mouse.lock().unwrap()
    }
    fn is_pressed(&self) -> bool {
        *self.pressed.lock().unwrap()
    }
    fn pictured(&self, turn: &str) -> Vec<Sight> {
        match turn {
            "turn" => vec![Sight::default()],
            "panel left" => vec![Sight::default(), panel_at(rect(0.0, 0.0, 600.0, 900.0))],
            "busy" => vec![Sight::default(), covered()],
            _ => Vec::new(),
        }
    }
    fn sight(&self) -> Sight {
        self.sight.lock().unwrap().clone()
    }
    fn draw(&self, card: Option<&Card>) {
        self.wrote(match card {
            None => "clear".into(),
            Some(card) if card.marks.is_empty() && card.at.is_some() => {
                format!("draw {} pointing", card.number)
            }
            Some(card) if card.marks.is_empty() => format!("draw {}", card.number),
            Some(card) => format!("draw {} marked", card.number),
        });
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
    fn take_keys(&self) {
        *self.keys.lock().unwrap() = Some(true);
    }
    fn has_keys(&self) -> bool {
        *self.keys.lock().unwrap() == Some(true)
    }
    fn give_back_keys(&self) {
        assert!(self.keys.lock().unwrap().take().is_some(), "given twice");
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
        turn: "turn".into(),
        marks: Vec::new(),
        text_size: 0,
        face: Face::Line {
            text: "Here".into(),
            copy: copy.map(Into::into),
            choices: Vec::new(),
            picked: None,
            is_writing: false,
            drawing: None,
            trips: None,
            step: 0,
            guess: None,
            reply: None,
        },
    }
}

const SIZE: &Sizes = &Sizes {
    card: Size {
        width: 100.0,
        height: 50.0,
    },
    labels: Vec::new(),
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
    let over = |number, is_attended| Told::Attended {
        number,
        is_attended,
    };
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
fn spec_onscreen_021_a_press_that_began_on_the_card_keeps_the_mouse_on_it() {
    let (fake, cards) = bench();
    let over = |is_attended| Told::Attended {
        number: 1,
        is_attended,
    };
    let tick = |is_inside: bool, is_pressed: bool| {
        let x = if is_inside { 330.0 } else { 900.0 };
        *fake.mouse.lock().unwrap() = Some(at(x, 330.0));
        *fake.pressed.lock().unwrap() = is_pressed;
        cards.tick();
        fake.told()
    };
    cards.show(line(1, None));
    cards.sized(1, SIZE);
    assert_eq!(tick(true, false), [over(true)]);
    assert_eq!(tick(true, true), []);
    assert_eq!(tick(false, true), []);
    assert_eq!(tick(false, true), []);
    assert_eq!(tick(false, false), [over(false)]);
    assert_eq!(tick(false, true), []);
    assert_eq!(tick(true, true), [over(true)]);
    assert_eq!(tick(false, true), [over(false)]);
    tick(true, false);
    tick(true, true);
    cards.page_reloading();
    cards.sized(1, SIZE);
    fake.told();
    assert_eq!(tick(false, true), []);
    cards.guess(4, 300);
    assert_eq!(fake.told(), [Told::Guessed { number: 4, at: 300 }]);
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
        text_size: 0,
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
    let over = |is_attended| Told::Attended {
        number: 1,
        is_attended,
    };
    assert_eq!(fake.told(), [over(true), over(false)]);
}

#[test]
fn spec_onscreen_025_the_host_hands_the_board_on_whole() {
    let board = serde_json::json!({"title": "To Atlantic Av", "rows": [{"line": "2"}]});
    let face = serde_json::json!({
        "kind": "line", "text": "Take the 2", "copy": null, "choices": [], "picked": null,
        "isWriting": false, "drawing": null,
        "trips": board, "step": 0, "guess": null, "reply": null,
    });
    let kept: Face = serde_json::from_value(face.clone()).unwrap();
    assert_eq!(serde_json::to_value(kept).unwrap(), face);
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

fn marked(number: u64) -> Card {
    let mark = Mark {
        kind: MarkKind::Box,
        from: at(200.0, 200.0),
        to: at(400.0, 300.0),
        label: Some("Here".into()),
        path: Vec::new(),
        color: None,
    };
    Card {
        marks: vec![mark],
        ..line(number, None)
    }
}

#[test]
fn spec_onscreen_016_marks_leave_for_good_when_a_window_covers_them() {
    let (fake, cards) = bench();
    let gone = |number| Told::MovedOn { number };
    cards.show(marked(1));
    let labels = vec![Some(SIZE.card)];
    let put = cards
        .sized(
            1,
            &Sizes {
                card: SIZE.card,
                labels,
            },
        )
        .unwrap();
    assert_eq!(put.marks.len(), 1);
    cards.tick();
    assert_eq!(fake.told(), []);
    *fake.sight.lock().unwrap() = covered();
    cards.tick();
    cards.tick();
    assert_eq!(fake.told(), [gone(1)]);
    assert_eq!(fake.did(), ["draw 1 marked", "put", "show", "draw 1"]);
    assert_eq!(cards.shown(), Some(line(1, None)));
    assert_eq!(cards.show(marked(2)), Drawn::Moved);
    assert_eq!(fake.did(), ["draw 2"]);
    assert_eq!(fake.told(), [gone(2)]);
    *fake.sight.lock().unwrap() = Sight::default();
    cards.tick();
    assert_eq!(cards.shown(), Some(line(2, None)));
    cards.show(Card {
        turn: "over".into(),
        ..marked(3)
    });
    assert_eq!(fake.told(), [gone(3)]);
    let changed_while_pictured = Card {
        turn: "busy".into(),
        ..marked(4)
    };
    assert_eq!(cards.show(changed_while_pictured), Drawn::Moved);
    let off_every_screen = Card {
        near: at(9_000.0, 0.0),
        ..marked(5)
    };
    assert_eq!(cards.show(off_every_screen), Drawn::Moved);
    assert_eq!(fake.told(), [gone(4), gone(5)]);
    assert_eq!(cards.show(line(6, None)), Drawn::Shown);
}

#[test]
fn spec_onscreen_016_marks_stay_while_what_is_under_them_is_what_the_picture_showed() {
    let whole = screen(0.0, 0.0, 1_000.0, 1_000.0);
    let under = window(1, 100.0, 100.0, 400.0, 400.0);
    let beside = window(2, 600.0, 100.0, 300.0, 400.0);
    let sight = |windows: &[SeenWindow], app| Sight {
        windows: windows.to_vec(),
        menus_of: Some(app),
        shows_panel: true,
    };
    let seen = [sight(&[under, beside], 1)];
    let stays = |spots: &[Point], now: Sight| is_as_seen(&seen, &now, whole, spots);
    let on_it = [at(200.0, 200.0)];
    assert!(stays(&on_it, sight(&[beside, under], 2)));
    assert!(stays(
        &on_it,
        sight(&[window(3, 400.0, 400.0, 90.0, 90.0), under], 1)
    ));
    assert!(!stays(
        &on_it,
        sight(&[window(3, 150.0, 150.0, 90.0, 90.0), under], 1)
    ));
    assert!(!stays(
        &on_it,
        sight(&[window(1, 110.0, 100.0, 400.0, 400.0)], 1)
    ));
    assert!(!stays(&on_it, sight(&[beside], 1)));
    let on_both = [on_it[0], at(700.0, 200.0)];
    assert!(stays(&on_both, sight(&[under, beside], 1)));
    assert!(!stays(&on_both, sight(&[under], 1)));
    assert!(stays(&[at(550.0, 800.0)], sight(&[], 2)));
    let on_the_menus = [at(200.0, 10.0)];
    assert!(stays(&on_the_menus, sight(&[], 1)));
    assert!(!stays(&on_the_menus, sight(&[under], 2)));
    assert!(!is_as_seen(&[], &seen[0], whole, &on_it));
}

#[test]
fn spec_onscreen_016_the_panel_counts_only_when_the_picture_showed_it() {
    let whole = screen(0.0, 0.0, 1_000.0, 1_000.0);
    let app = window(1, 0.0, 0.0, 1_000.0, 1_000.0);
    let panel = SeenWindow {
        is_panel: true,
        ..window(2, 600.0, 100.0, 300.0, 400.0)
    };
    let sight = |windows: &[SeenWindow], shows_panel| Sight {
        windows: windows.to_vec(),
        shows_panel,
        ..Sight::default()
    };
    let on_the_panel = [at(700.0, 200.0)];
    let stays = |shows_panel, now: &[SeenWindow]| {
        let seen = [sight(&[panel, app], shows_panel)];
        is_as_seen(&seen, &sight(now, true), whole, &on_the_panel)
    };
    let behind_moved = window(1, 5.0, 0.0, 1_000.0, 1_000.0);
    assert!(stays(true, &[panel, behind_moved]));
    assert!(!stays(true, &[app]));
    assert!(stays(false, &[app]));
    assert!(!stays(false, &[panel, behind_moved]));
}

#[test]
fn spec_onscreen_016_a_mark_at_the_very_edge_is_about_its_own_screen() {
    let whole = screen(0.0, 0.0, 1_000.0, 1_000.0);
    let seen = [Sight {
        windows: vec![
            window(1, 0.0, 0.0, 1_000.0, 1_000.0),
            window(2, 1_000.0, 0.0, 500.0, 1_000.0),
        ],
        ..Sight::default()
    }];
    let without = |id| Sight {
        windows: seen[0]
            .windows
            .iter()
            .filter(|one| one.id != id)
            .copied()
            .collect(),
        ..Sight::default()
    };
    for corner in [at(1_000.0, 500.0), at(1_000.0, 1_000.0), at(500.0, 1_000.0)] {
        assert!(is_as_seen(&seen, &without(2), whole, &[corner]));
        assert!(!is_as_seen(&seen, &without(1), whole, &[corner]));
    }
}

#[test]
fn spec_onscreen_016_an_arrow_is_about_its_tip_and_any_other_mark_about_its_middle() {
    let (fake, cards) = bench();
    *fake.sight.lock().unwrap() = Sight {
        windows: vec![window(1, 400.0, 220.0, 40.0, 40.0)],
        ..Sight::default()
    };
    let of = |number, kind| {
        let mut card = marked(number);
        card.marks[0].kind = kind;
        card
    };
    assert_eq!(cards.show(of(1, MarkKind::Arrow)), Drawn::Shown);
    assert_eq!(cards.show(of(2, MarkKind::Circle)), Drawn::Moved);
}

#[test]
fn spec_onscreen_016_marks_stay_when_the_turn_of_their_card_is_over() {
    let (fake, cards) = bench();
    cards.show(marked(1));
    cards.show(Card {
        turn: "over".into(),
        ..marked(1)
    });
    assert_eq!(fake.did(), ["draw 1 marked", "draw 1 marked"]);
    assert_eq!(fake.told(), []);
}

#[test]
fn spec_onscreen_019_a_press_on_a_step_goes_to_the_panel_with_its_card() {
    let (fake, cards) = bench();
    cards.step(4, StepTo::Next);
    cards.step(4, StepTo::Back);
    let told = |to| Told::Stepped { number: 4, to };
    assert_eq!(fake.told(), [told(StepTo::Next), told(StepTo::Back)]);
}

fn touch(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

#[test]
fn spec_onscreen_017_the_card_and_the_labels_keep_off_the_marks_and_the_spot() {
    let all = screens();
    let label = Size {
        width: 110.0,
        height: 24.0,
    };
    let mut covered = 0;
    for screen in &all {
        let near = at(screen.all.x + 5.0, screen.all.y + 5.0);
        for (width, height) in SIZES {
            for step in 0..13_u32 * 13 * 4 {
                let from = at(
                    f64::from(step % 13) * 80.0,
                    f64::from(step / 13 % 13) * 80.0,
                );
                let wide = f64::from(step / 169) * 90.0 + 30.0;
                let to = at((from.x + wide).min(1_000.0), (from.y + wide).min(1_000.0));
                if from.x == to.x || from.y == to.y {
                    continue;
                }
                for is_underline in [true, false] {
                    let mark = Marked {
                        from,
                        to,
                        is_underline,
                        label: Some(label),
                    };
                    let size = Size { width, height };
                    let put = place(&all, near, Some(to), &[mark], size, None).unwrap();
                    let real = |spot: Point| at(spot.x + put.window.x, spot.y + put.window.y);
                    let (start, end) = (real(put.marks[0].from), real(put.marks[0].to));
                    let corner = real(put.marks[0].label.unwrap());
                    let ink = Rect {
                        x: start.x,
                        y: start.y,
                        width: end.x - start.x,
                        height: end.y - start.y,
                    };
                    let text = Rect {
                        x: corner.x,
                        y: corner.y,
                        width: label.width,
                        height: label.height,
                    };
                    let free = screen.free;
                    assert!(!touch(ink, text) || is_underline, "{put:?}");
                    assert!(text.x >= free.x && text.right() <= free.right(), "{put:?}");
                    assert!(
                        text.y >= free.y && text.bottom() <= free.bottom(),
                        "{put:?}"
                    );
                    let card = put.card;
                    assert!(card.x >= free.x && card.right() <= free.right(), "{put:?}");
                    assert!(
                        card.y >= free.y && card.bottom() <= free.bottom(),
                        "{put:?}"
                    );
                    let around = Rect {
                        x: card.x - 10.0,
                        y: card.y - 10.0,
                        width: card.width + 20.0,
                        height: card.height + 20.0,
                    };
                    assert!(!around.holds(end), "{put:?}");
                    for each in [ink, text] {
                        let Rect { x, y, .. } = put.window;
                        let (right, bottom) = (put.window.right(), put.window.bottom());
                        assert!(each.x >= x && each.y >= y, "{put:?}");
                        assert!(each.right() <= right && each.bottom() <= bottom, "{put:?}");
                    }
                    if touch(around, ink) || touch(around, text) {
                        let room = 26.0;
                        let left = ink.x.min(text.x) - free.x;
                        let right = free.right() - ink.right().max(text.right());
                        let above = ink.y.min(text.y) - free.y;
                        let below = free.bottom() - ink.bottom().max(text.bottom());
                        assert!(left.max(right) < width + room, "{put:?}");
                        assert!(above.max(below) < height + room, "{put:?}");
                        covered += 1;
                    }
                }
            }
        }
    }
    assert!(covered > 0 && covered < 100, "{covered}");
}

#[test]
fn spec_onscreen_017_a_card_that_must_cover_a_mark_covers_the_least() {
    let all = screens();
    let mark = |from, to| Marked {
        from,
        to,
        is_underline: false,
        label: None,
    };
    let whole = mark(at(0.0, 0.0), at(1_000.0, 1_000.0));
    let small = mark(at(520.0, 520.0), at(600.0, 600.0));
    let spot = at(500.0, 500.0);
    let put =
        |marks: &[Marked]| place(&all, at(5.0, 5.0), Some(spot), marks, SIZE.card, None).unwrap();
    assert_eq!(put(&[whole]).card, put(&[]).card);
    let card = put(&[whole, small]).card;
    assert_ne!(card, put(&[]).card);
    assert!(put(&[]).card.holds(at(760.0, 480.0)));
    assert!(!card.holds(at(760.0, 480.0)));
}

#[test]
fn spec_onscreen_016_marks_are_left_out_when_their_screen_is_gone() {
    let marks = [Marked {
        from: at(1.0, 1.0),
        to: at(9.0, 9.0),
        is_underline: false,
        label: None,
    }];
    let put = place(&screens(), at(9_000.0, 0.0), None, &marks, SIZE.card, None).unwrap();
    assert_eq!(put.marks, []);
}

#[test]
fn spec_onscreen_017_the_card_beside_a_mark_never_covers_a_spot_somewhere_else() {
    let all = screens();
    let size = Size {
        width: 262.0,
        height: 110.0,
    };
    let spots = (0..=20).flat_map(|x| (0..=20).map(move |y| (x, y)));
    for (x, y) in spots {
        let spot = at(f64::from(x) * 50.0, f64::from(y) * 50.0);
        for (left, top) in [(0.0, 0.0), (400.0, 0.0), (200.0, 500.0)] {
            let mark = Marked {
                from: at(left, top),
                to: at(left + 300.0, top + 300.0),
                is_underline: false,
                label: None,
            };
            let put = place(&all, at(5.0, 5.0), Some(spot), &[mark], size, None).unwrap();
            let tip = put.tip.unwrap();
            let real = at(tip.x + put.window.x, tip.y + put.window.y);
            assert!(!put.card.holds(real), "{put:?}");
        }
    }
}

#[test]
fn spec_onscreen_017_a_label_goes_beside_its_mark_and_under_an_underline() {
    let (_, cards) = bench();
    let label = Size {
        width: 80.0,
        height: 24.0,
    };
    let put = |kind, from: Point, to: Point| {
        let mut card = marked(1);
        card.marks[0] = Mark {
            kind,
            from,
            to,
            label: Some("Here".into()),
            path: Vec::new(),
            color: None,
        };
        cards.show(card);
        let labels = vec![Some(label)];
        let sizes = Sizes {
            card: SIZE.card,
            labels,
        };
        let put = cards.sized(1, &sizes).unwrap();
        let mark = put.marks[0];
        let words = mark.label.unwrap();
        let (from, to) = (mark.from, mark.to);
        let down = (words.y - to.y, from.y - (words.y + label.height));
        (words.x - to.x, words.x - from.x, down)
    };
    let (beside, _, _) = put(MarkKind::Box, at(200.0, 200.0), at(400.0, 300.0));
    assert_eq!(beside, 10.0);
    let (_, start, (below, _)) = put(MarkKind::Underline, at(200.0, 200.0), at(400.0, 300.0));
    assert_eq!((start, below), (0.0, 6.0));
    let (_, _, (_, above)) = put(MarkKind::Underline, at(200.0, 860.0), at(400.0, 900.0));
    assert_eq!(above, 6.0);
}

fn asks(number: u64, phase: ReplyPhase) -> Card {
    let mut card = line(number, None);
    if let Face::Line { reply, .. } = &mut card.face {
        *reply = Some(Reply {
            is_tried: false,
            longest: 9,
            phase,
            is_failed: false,
        });
    }
    card
}

#[test]
fn spec_onscreen_023_only_a_press_in_an_open_reply_gives_the_card_the_keyboard() {
    type Act = fn(&Fake, &Cards);
    let acts: [(&str, Act); 11] = [
        ("opens", |_, cards| {
            _ = cards.show(asks(1, ReplyPhase::Open))
        }),
        ("waits", |_, cards| {
            _ = cards.show(asks(1, ReplyPhase::Waiting))
        }),
        ("sends", |_, cards| {
            _ = cards.show(asks(1, ReplyPhase::Sending))
        }),
        ("another", |_, cards| {
            _ = cards.show(asks(2, ReplyPhase::Open))
        }),
        ("press", |_, cards| _ = cards.take_keys(1)),
        ("press another", |_, cards| _ = cards.take_keys(2)),
        ("lost", |fake, _| {
            let mut keys = fake.keys.lock().unwrap();
            *keys = keys.map(|_| false);
        }),
        ("tick", |_, cards| cards.tick()),
        ("sized", |_, cards| drop(cards.sized(1, SIZE))),
        ("reload", |_, cards| cards.page_reloading()),
        ("hide", |_, cards| cards.hide()),
    ];
    let mut had = 0;
    for walk in 0..acts.len().pow(5) {
        let (fake, cards) = bench();
        let (mut left, mut names) = (walk, Vec::new());
        for _ in 0..5 {
            let (name, act) = &acts[left % acts.len()];
            left /= acts.len();
            names.push(*name);
            let before = *fake.keys.lock().unwrap();
            act(&fake, &cards);
            let keys = *fake.keys.lock().unwrap();
            if keys.is_none() {
                continue;
            }
            had += 1;
            let shown = cards.shown().map(|card| (card.number, card.face));
            let is_open = matches!(
                shown,
                Some((
                    _,
                    Face::Line {
                        reply: Some(Reply {
                            phase: ReplyPhase::Open,
                            ..
                        }),
                        ..
                    }
                ))
            );
            assert!(is_open, "{names:?}");
            assert!(before.is_some() || name.starts_with("press"), "{names:?}");
            assert!(*name != "tick" || keys == Some(true), "{names:?}");
        }
    }
    assert!(had > 1_000);
}

#[test]
fn spec_onscreen_023_a_card_left_with_the_keyboard_closes_after_ten_minutes() {
    let (fake, cards) = bench();
    let attended = |is_attended| Told::Attended {
        number: 1,
        is_attended,
    };
    cards.show(asks(1, ReplyPhase::Open));
    cards.sized(1, SIZE);
    assert!(!cards.take_keys(2) && cards.take_keys(1));
    for _ in 1..KEYS_TICKS {
        cards.tick();
    }
    assert!(cards.take_keys(1) && fake.has_keys());
    assert_eq!(fake.told(), [attended(true)]);
    cards.tick();
    assert_eq!(fake.told(), [Told::Closed { number: 1 }, attended(false)]);
    assert!(!fake.has_keys());
    cards.reply(1, "Because".into());
    let text = "Because".to_owned();
    assert_eq!(fake.told(), [Told::Replied { number: 1, text }]);
    let quiet = Cards::new(fake.clone());
    quiet.show(asks(1, ReplyPhase::Open));
    assert!(!quiet.take_keys(1), "this Mac's card takes no clicks");
}

#[test]
fn spec_onscreen_011_a_card_is_attended_while_the_keys_are_held() {
    let (fake, cards) = bench();
    let attended = |is_attended| Told::Attended {
        number: 1,
        is_attended,
    };
    cards.show(line(1, None));
    cards.sized(1, SIZE);
    cards.asking(true);
    cards.tick();
    cards.tick();
    assert_eq!(fake.told(), [attended(true)]);
    cards.asking(false);
    cards.tick();
    assert_eq!(fake.told(), [attended(false)]);
}

fn asks_to_click(number: u64, click: u64, counts: bool) -> Card {
    Card {
        text_size: 0,
        face: Face::Click {
            click,
            app: "Mail".into(),
            name: "Next".into(),
            reason: "You asked me to go on.".into(),
            counts,
            count: Count::default(),
        },
        ..line(number, None)
    }
}

#[test]
fn spec_onscreen_028_a_click_waits_for_its_own_card_only() {
    let (_, cards) = bench();
    let counted = || match cards.shown().unwrap().face {
        Face::Click { count, .. } => count,
        _ => panic!("the card asks about a click"),
    };
    let shown = || cards.on_show().map(|shown| shown.click);
    cards.show(asks_to_click(1, 7, true));
    assert_eq!(shown(), None, "it has no place yet");
    assert_eq!(counted(), Count::first(true));
    cards.sized(1, SIZE);
    assert_eq!(shown(), Some(7));
    assert_eq!((cards.click_on(1), cards.click_on(2)), (Some(7), None));
    let five = Count {
        seconds: Some(5),
        keys: Keys::Taken,
    };
    cards.count(6, five);
    assert_eq!(counted(), Count::first(true));
    cards.count(7, five);
    assert_eq!(counted(), five);
    cards.show(asks_to_click(1, 7, true));
    assert_eq!(counted(), five, "drawn again, it goes on counting");
    cards.show(asks_to_click(2, 8, false));
    assert_eq!(counted(), Count::first(false));
    assert_eq!((shown(), cards.click_on(1)), (None, None));
    cards.sized(2, SIZE);
    cards.show(line(3, None));
    cards.sized(3, SIZE);
    assert_eq!((shown(), cards.click_on(3)), (None, None));
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn panel_at(area: Rect) -> Sight {
    let panel = SeenWindow {
        id: 7,
        area,
        is_panel: true,
    };
    Sight {
        windows: vec![panel],
        ..Sight::default()
    }
}

fn panels_on(screen: Screen) -> impl Iterator<Item = Rect> {
    (0..9 * 9 * 3_u32).map(move |step| {
        let x = screen.all.x - 100.0 + f64::from(step % 9) * screen.all.width / 8.0;
        let y = screen.all.y - 100.0 + f64::from(step / 9 % 9) * screen.all.height / 8.0;
        let size = f64::from(step / 81);
        rect(x, y, 200.0 + size * 250.0, 150.0 + size * 300.0)
    })
}

#[test]
fn spec_onscreen_038_the_safe_area_is_the_largest_free_side_of_the_panel() {
    for screen in screens() {
        let free = screen.free;
        assert_eq!(safe_area(screen, None), Some(free));
        assert_eq!(safe_area(screen, Some(screen.all)), None);
        let elsewhere = rect(screen.all.right() + 50.0, 0.0, 300.0, 300.0);
        assert_eq!(safe_area(screen, Some(elsewhere)), Some(free));
        for panel in panels_on(screen) {
            let safe = safe_area(screen, Some(panel)).unwrap();
            assert!(!touch(safe, panel), "{panel:?} {safe:?}");
            assert!(safe.x >= free.x && safe.right() <= free.right(), "{safe:?}");
            assert!(safe.y >= free.y && safe.bottom() <= free.bottom());
            let sides = [
                (panel.x - 10.0 - free.x) * free.height,
                (free.right() - panel.right() - 10.0) * free.height,
                (panel.y - 10.0 - free.y) * free.width,
                (free.bottom() - panel.bottom() - 10.0) * free.width,
            ];
            let area = safe.width * safe.height;
            assert!(sides.iter().all(|side| *side <= area + 0.01), "{panel:?}");
            let (from, to) = parts_of(safe, screen).unwrap();
            for corner in [from, to] {
                let ink = [Ink::Spot(corner)];
                assert!(!is_on_panel(&ink, screen, Some(panel)), "{panel:?}");
                assert!(corner.x.fract() == 0.0 && corner.y.fract() == 0.0);
                assert!((0.0..=PARTS).contains(&corner.x) && (0.0..=PARTS).contains(&corner.y));
            }
        }
    }
}

fn dots(ink: Ink) -> Vec<Point> {
    let line = |from: Point, to: Point| {
        (0..=400_u32).map(move |step| {
            let part = f64::from(step) / 400.0;
            at(
                from.x + (to.x - from.x) * part,
                from.y + (to.y - from.y) * part,
            )
        })
    };
    match ink {
        Ink::Spot(spot) => vec![spot],
        Ink::Underline(from, to) => {
            let y = from.y.max(to.y);
            line(at(from.x, y), at(to.x, y)).collect()
        }
        Ink::Bracket(from, to) => {
            let x = from.x.max(to.x);
            line(at(x, from.y), at(x, to.y)).collect()
        }
        Ink::Arrow(..) => Vec::new(),
        Ink::Piece(from, to) => line(from, to).collect(),
        Ink::Sides(from, to) => {
            let (right, left) = (at(to.x, from.y), at(from.x, to.y));
            let sides = [(from, right), (right, to), (to, left), (left, from)];
            sides.into_iter().flat_map(|(a, b)| line(a, b)).collect()
        }
        Ink::Round(from, to) => (0..720_u32)
            .map(|step| {
                let turn = f64::from(step).to_radians() / 2.0;
                at(
                    (from.x + to.x) / 2.0 + (to.x - from.x) / 2.0 * turn.cos(),
                    (from.y + to.y) / 2.0 + (to.y - from.y) / 2.0 * turn.sin(),
                )
            })
            .collect(),
    }
}

#[test]
fn spec_onscreen_038_what_is_drawn_is_on_the_panel_when_a_part_of_its_line_is() {
    let screen = screens()[0];
    let real = |spot: Point| {
        at(
            screen.all.x + spot.x * screen.all.width / PARTS,
            screen.all.y + spot.y * screen.all.height / PARTS,
        )
    };
    let (mut on, mut off) = (0, 0);
    for panel in panels_on(screen) {
        for (from, to) in [
            (at(100.0, 100.0), at(900.0, 900.0)),
            (at(300.0, 350.0), at(420.0, 440.0)),
            (at(50.0, 600.0), at(950.0, 640.0)),
        ] {
            for ink in [
                Ink::Spot(from),
                Ink::Underline(from, to),
                Ink::Bracket(from, to),
                Ink::Sides(from, to),
                Ink::Round(from, to),
                Ink::Piece(from, to),
            ] {
                let dots = dots(ink);
                let touches = |by: f64| {
                    let wide = 2.0 * by;
                    let area = rect(
                        panel.x - by,
                        panel.y - by,
                        panel.width + wide,
                        panel.height + wide,
                    );
                    dots.iter().any(|dot| area.holds(real(*dot)))
                };
                let is_on = is_on_panel(&[ink], screen, Some(panel));
                assert!(is_on || !touches(6.0), "{ink:?} {panel:?}");
                let room = if matches!(ink, Ink::Round(..)) {
                    90.0
                } else {
                    20.0
                };
                assert!(!is_on || touches(room), "{ink:?} {panel:?}");
                *(if is_on { &mut on } else { &mut off }) += 1;
            }
        }
    }
    assert!(on > 100 && off > 100, "{on} {off}");
    assert!(!is_on_panel(&[Ink::Spot(at(1.0, 1.0))], screen, None));
}

#[test]
fn spec_onscreen_038_nothing_is_drawn_on_the_panel_and_it_leaves_when_the_panel_comes() {
    let (fake, cards) = bench();
    let gone = |number| Told::MovedOn { number };
    let put_panel = |area| *fake.sight.lock().unwrap() = panel_at(area);
    let over_the_mark = rect(300.0, 200.0, 200.0, 200.0);
    put_panel(over_the_mark);
    assert_eq!(cards.show(marked(1)), Drawn::OnPanel);
    assert_eq!(cards.shown(), Some(line(1, None)));
    let pointing = |number| Card {
        at: Some(at(250.0, 300.0)),
        ..line(number, None)
    };
    assert_eq!(cards.show(pointing(2)), Drawn::OnPanel);
    assert_eq!(cards.shown(), Some(line(2, None)));
    assert_eq!(fake.told(), [gone(1), gone(2)]);
    put_panel(rect(900.0, 500.0, 200.0, 200.0));
    for (number, card) in [(3, marked(3)), (4, pointing(4))] {
        assert_eq!(cards.show(card), Drawn::Shown);
        cards.tick();
        assert_eq!(fake.told(), []);
        put_panel(over_the_mark);
        cards.tick();
        cards.tick();
        assert_eq!(fake.told(), [gone(number)]);
        put_panel(rect(900.0, 500.0, 200.0, 200.0));
        cards.tick();
        assert_eq!(cards.shown(), Some(line(number, None)));
    }
}

#[test]
fn spec_onscreen_038_the_pointer_leaves_like_a_mark_and_its_card_stays_where_it_is() {
    let (fake, cards) = bench();
    let spot = Some(at(700.0, 700.0));
    let pointing = |number| Card {
        at: spot,
        ..line(number, None)
    };
    assert_eq!(cards.show(pointing(1)), Drawn::Shown);
    let before = cards.sized(1, SIZE).unwrap();
    assert!(before.tip.is_some());
    *fake.sight.lock().unwrap() = covered();
    cards.tick();
    assert_eq!(fake.told(), [Told::MovedOn { number: 1 }]);
    assert_eq!(cards.show(line(1, None)), Drawn::Shown);
    let after = cards.sized(1, SIZE).unwrap();
    assert_eq!((after.card, after.tip), (before.card, None));
    assert_eq!(cards.show(pointing(2)), Drawn::Moved);
    let click = Card {
        at: spot,
        ..asks_to_click(3, 9, false)
    };
    assert_eq!(cards.show(click), Drawn::Shown);
    assert_eq!(cards.shown().unwrap().at, spot);
}

#[test]
fn spec_onscreen_038_the_card_and_the_labels_keep_off_the_panel() {
    let all = screens();
    let label = Size {
        width: 110.0,
        height: 24.0,
    };
    let near = at(300.0, 300.0);
    let mut turned = 0;
    for panel in panels_on(all[0]) {
        for step in 0..100_u32 {
            let from = at(f64::from(step % 10) * 90.0, f64::from(step / 10) * 90.0);
            let to = at(from.x + 60.0, from.y + 40.0);
            let mark = Marked {
                from,
                to,
                is_underline: step % 2 == 0,
                label: Some(label),
            };
            let put = |panel| place(&all, near, Some(to), &[mark], SIZE.card, panel).unwrap();
            let (put, alone) = (put(Some(panel)), put(None));
            assert!(!touch(put.card, panel), "{panel:?} {put:?}");
            if let Some(Point { x, y }) = put.marks[0].label {
                let text = rect(x + put.window.x, y + put.window.y, 110.0, 24.0);
                assert!(!touch(text, panel), "{panel:?} {put:?}");
            }
            turned += usize::from(put.marks[0].is_label_turned != alone.marks[0].is_label_turned);
        }
    }
    assert!(turned > 0);
}

#[test]
fn spec_onscreen_038_the_safe_area_is_of_the_newest_picture() {
    let (_, cards) = bench();
    let near = at(300.0, 300.0);
    let (from, to) = cards.safe("turn", near).unwrap();
    let beside_it = Some((at(424.0, from.y), to));
    assert_eq!((from.x, to.x), (0.0, PARTS));
    assert_eq!(cards.safe("panel left", near), beside_it);
    assert_eq!(cards.safe("turn", at(9_000.0, 0.0)), None);
}

#[derive(serde::Deserialize)]
struct DrawnInk {
    kind: MarkKind,
    from: Corner,
    to: Corner,
    points: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, serde::Deserialize)]
struct Corner {
    x: f64,
    y: f64,
}

#[test]
fn spec_onscreen_038_every_point_the_card_page_draws_counts_against_the_panel() {
    let all = rect(0.0, 0.0, PARTS, PARTS);
    let screen = Screen { all, free: all };
    let drawn = include_str!("ink.jsonl").lines();
    let drawn: Vec<DrawnInk> = drawn.map(|it| serde_json::from_str(it).unwrap()).collect();
    assert_eq!(drawn.len(), 15);
    for DrawnInk {
        kind,
        from,
        to,
        points,
    } in drawn
    {
        let mark = Mark {
            kind,
            from: at(from.x, from.y),
            to: at(to.x, to.y),
            label: None,
            path: Vec::new(),
            color: None,
        };
        let ink = mark.ink();
        for (x, y) in &points {
            for (across, down) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0)] {
                let (x, y) = (x + across, y + down);
                let edge = Some(rect(x, y, 0.1, 0.1));
                assert!(is_on_panel(&ink, screen, edge), "{kind:?} {x} {y}");
            }
        }
        let far = rect(940.0, 940.0, 50.0, 50.0);
        assert!(!is_on_panel(&ink, screen, Some(far)), "{kind:?}");
        if kind == MarkKind::Arrow {
            let (x, y) = ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
            let straight = rect(x, y, 0.5, 0.5);
            assert!(
                !is_on_panel(&ink, screen, Some(straight)),
                "{from_x}",
                from_x = from.x
            );
        }
    }
}

#[test]
fn spec_onscreen_038_a_card_rather_covers_a_mark_than_the_panel() {
    let all = rect(0.0, 0.0, 1_440.0, 900.0);
    let free = rect(0.0, 37.0, 1_440.0, 793.0);
    let panel = rect(775.0, 275.0, 400.0, 400.0);
    let size = Size {
        width: 340.0,
        height: 260.0,
    };
    let boxed = Marked {
        from: at(100.0 / 1.44, 40.0 / 0.9),
        to: at(470.0 / 1.44, 730.0 / 0.9),
        is_underline: false,
        label: None,
    };
    let screens = [Screen { all, free }];
    let put = place(
        &screens,
        at(675.0, 375.0),
        None,
        &[boxed],
        size,
        Some(panel),
    );
    assert!(!touch(put.unwrap().card, panel));
}

#[test]
fn spec_onscreen_038_the_pointer_turns_away_from_the_panel_and_leaves_when_it_comes() {
    let all = screens();
    let near = at(300.0, 300.0);
    let spot = at(500.0, 500.0);
    let tip = at(720.0, 450.0);
    for (panel, is_left, is_above) in [
        (rect(730.0, 100.0, 300.0, 700.0), Some(true), None),
        (rect(410.0, 100.0, 300.0, 700.0), Some(false), None),
        (rect(500.0, 460.0, 500.0, 300.0), None, Some(true)),
        (rect(500.0, 100.0, 500.0, 340.0), None, Some(false)),
    ] {
        for size in SIZES {
            let (width, height) = size;
            let size = Size { width, height };
            let put = place(&all, near, Some(spot), &[], size, Some(panel)).unwrap();
            assert!(is_left.is_none_or(|is| is == put.is_tip_left), "{put:?}");
            assert!(is_above.is_none_or(|is| is == put.is_tip_above), "{put:?}");
            let [body] = put.beside_ink[..] else {
                panic!("{put:?}");
            };
            assert!(!touch(body, panel), "{put:?}");
            assert!((body.x - tip.x).abs() < 23.0 && (body.y - tip.y).abs() < 23.0);
        }
    }
    let (fake, cards) = bench();
    let card = Card {
        at: Some(spot),
        ..line(1, None)
    };
    assert_eq!(cards.show(card), Drawn::Shown);
    let put = cards.sized(1, SIZE).unwrap();
    let [body] = put.beside_ink[..] else {
        panic!("{put:?}");
    };
    let beside = if put.is_tip_left {
        body.x - 10.0
    } else {
        body.right() - 4.0
    };
    let onto_its_body = rect(beside, body.y, 14.0, 22.0);
    *fake.sight.lock().unwrap() = panel_at(onto_its_body);
    cards.tick();
    assert_eq!(fake.told(), [Told::MovedOn { number: 1 }]);
    assert!(cards.sized(1, SIZE).unwrap().beside_ink.is_empty());
}

#[test]
fn spec_onscreen_038_marks_leave_when_the_panel_comes_onto_a_label() {
    let (fake, cards) = bench();
    assert_eq!(cards.show(marked(1)), Drawn::Shown);
    let sizes = Sizes {
        card: SIZE.card,
        labels: vec![Some(SIZE.card)],
    };
    let label = cards.sized(1, &sizes).unwrap().beside_ink[0];
    let onto_its_end = rect(label.right() - 5.0, label.y + 5.0, 300.0, 20.0);
    *fake.sight.lock().unwrap() = panel_at(onto_its_end);
    cards.tick();
    assert_eq!(fake.told(), [Told::MovedOn { number: 1 }]);
}

#[test]
fn spec_onscreen_039_two_places_are_on_one_screen_or_not() {
    let (_, cards) = bench();
    let here = at(300.0, 300.0);
    assert!(cards.is_one_screen(here, at(1_439.0, 0.0)));
    assert!(!cards.is_one_screen(here, at(1_441.0, 200.0)));
    assert!(!cards.is_one_screen(at(9_000.0, 0.0), at(9_000.0, 0.0)));
}

fn stroke(path: &[Point]) -> Mark {
    let (from, to) = (path[0], path[path.len() - 1]);
    Mark {
        kind: MarkKind::Line,
        from,
        to,
        label: None,
        path: path.to_vec(),
        color: Some("blue".into()),
    }
}

#[test]
fn spec_onscreen_042_a_card_stays_where_it_is_until_something_is_drawn_under_it() {
    let all = screens();
    let near = at(700.0, 400.0);
    let marked = |from: Point, to: Point| Marked {
        from,
        to,
        is_underline: false,
        label: None,
    };
    let size = |width: f64, height: f64| Size { width, height };
    for spot in [None, Some(at(200.0, 300.0)), Some(at(950.0, 950.0))] {
        let first = place(&all, near, spot, &[], size(120.0, 46.0), None).unwrap();
        let after = |marks: &[Marked], width: f64, height: f64, before: &Place| {
            let card = size(width, height);
            place_after(&all, near, spot, marks, card, None, Some(before)).unwrap()
        };
        let far = marked(at(5.0, 60.0), at(40.0, 90.0));
        let grown = after(&[far], 300.0, 70.0, &first);
        let edge = |put: &Place| {
            let Rect { x, y, .. } = put.card;
            let across = if put.is_left { put.card.right() } else { x };
            (across, if put.is_above { put.card.bottom() } else { y })
        };
        assert_eq!(edge(&grown), edge(&first), "{spot:?}");
        let part = |put: &Place, x: f64, y: f64| {
            let (x, y) = (put.card.x + x, put.card.y + y);
            at(x / all[0].all.width * PARTS, y / all[0].all.height * PARTS)
        };
        let under = marked(part(&grown, 90.0, 10.0), part(&grown, 200.0, 60.0));
        let moved = after(&[under], 300.0, 70.0, &grown);
        assert_ne!(edge(&moved), edge(&grown), "{spot:?}");
        let ink = rect(grown.card.x + 90.0, grown.card.y + 10.0, 110.0, 50.0);
        assert!(!touch(moved.card, ink), "{spot:?}");
    }
    let first = place(&all, near, None, &[], size(120.0, 46.0), None);
    let spot = Some(at(100.0, 100.0));
    let card = size(120.0, 46.0);
    let pointing = place_after(&all, near, spot, &[], card, None, first.as_ref());
    assert_eq!(pointing, place(&all, near, spot, &[], card, None));
}

#[test]
fn spec_onscreen_042_the_page_hears_where_the_mouse_was_when_the_card_was_placed() {
    let (fake, cards) = bench();
    *fake.mouse.lock().unwrap() = Some(at(-920.0, 300.0));
    let on_other = Card {
        near: at(-400.0, 300.0),
        ..line(1, None)
    };
    cards.show(on_other);
    assert_eq!(
        cards.sized(1, SIZE).unwrap().mouse,
        Some(at(1_000.0, 500.0))
    );
    cards.show(line(2, None));
    assert_eq!(cards.sized(2, SIZE).unwrap().mouse, None);
}

#[test]
fn spec_onscreen_040_a_drawing_without_words_has_no_card_to_press() {
    let (fake, cards) = bench();
    let drawn = Card {
        marks: vec![stroke(&[at(400.0, 400.0), at(500.0, 300.0)])],
        ..line(1, None)
    };
    assert_eq!(cards.show(drawn), Drawn::Shown);
    let nothing = Sizes {
        card: Size {
            width: 0.0,
            height: 0.0,
        },
        labels: Vec::new(),
    };
    let card = cards.sized(1, &nothing).unwrap().card;
    *fake.mouse.lock().unwrap() = Some(at(card.x, card.y));
    fake.did();
    cards.tick();
    assert_eq!(fake.did(), Vec::<String>::new());
}

#[test]
fn spec_onscreen_038_a_line_is_on_the_panel_where_it_goes_and_not_in_its_corners() {
    let screen = screens()[0];
    let ink = stroke(&[at(0.0, 0.0), at(0.0, 900.0), at(900.0, 900.0)]).ink();
    let on = |x: f64, y: f64| is_on_panel(&ink, screen, Some(rect(x, y, 60.0, 60.0)));
    assert!(on(0.0, 400.0) && on(700.0, 780.0));
    assert!(!on(700.0, 300.0));
}

#[test]
fn spec_onscreen_040_a_stroke_reaches_the_page_as_it_was_written() {
    let given = serde_json::json!({
        "kind": "line", "from": {"x": 1.0, "y": 2.0}, "to": {"x": 3.0, "y": 4.0},
        "label": null, "path": [{"x": 1.0, "y": 4.0}, {"x": 3.0, "y": 2.0}], "color": "red",
    });
    let kept: Mark = serde_json::from_value(given.clone()).unwrap();
    assert_eq!(serde_json::to_value(kept).unwrap(), given);
}

#[test]
fn spec_onscreen_016_a_line_is_about_every_spot_it_goes_through() {
    let (fake, cards) = bench();
    let drawn = |number, windows| {
        *fake.sight.lock().unwrap() = Sight {
            windows,
            ..Sight::default()
        };
        cards.show(Card {
            marks: vec![stroke(&[
                at(100.0, 100.0),
                at(100.0, 500.0),
                at(500.0, 500.0),
            ])],
            ..line(number, None)
        })
    };
    let in_its_middle = window(1, 400.0, 240.0, 60.0, 60.0);
    let on_its_corner = window(1, 120.0, 430.0, 40.0, 40.0);
    assert_eq!(drawn(1, vec![in_its_middle]), Drawn::Shown);
    assert_eq!(drawn(2, vec![on_its_corner]), Drawn::Moved);
}

#[test]
fn spec_onscreen_042_a_card_stays_when_its_pointer_has_left_and_more_is_written() {
    let (fake, cards) = bench();
    let pointing = Card {
        at: Some(at(500.0, 500.0)),
        ..line(1, None)
    };
    cards.show(pointing.clone());
    let first = cards.sized(1, SIZE).unwrap();
    *fake.sight.lock().unwrap() = covered();
    assert_eq!(cards.show(pointing), Drawn::Moved);
    for width in [120.0, 260.0] {
        let wider = Sizes {
            card: Size {
                width,
                height: 50.0,
            },
            labels: Vec::new(),
        };
        let next = cards.sized(1, &wider).unwrap();
        assert_eq!(next.tip, None);
        assert_eq!((next.corner, next.is_left), (first.corner, first.is_left));
    }
}

#[test]
fn spec_onscreen_046_a_card_has_the_persons_text_size_and_changes_with_it() {
    let (fake, cards) = bench();
    *fake.text_size.lock().unwrap() = 19;
    cards.show(line(1, None));
    assert_eq!(cards.shown().unwrap().text_size, 19);

    fake.did();
    *fake.text_size.lock().unwrap() = 23;
    cards.text_resized();
    cards.text_resized();
    assert_eq!(fake.did(), ["draw 1"]);
    cards.show(line(1, Some("more")));
    assert_eq!(cards.shown().unwrap().text_size, 23);

    cards.hide();
    fake.did();
    cards.text_resized();
    assert_eq!(fake.did(), Vec::<String>::new());
    cards.show(line(2, None));
    assert_eq!(cards.shown().unwrap().text_size, 23);
}

#[test]
fn spec_onscreen_046_two_changes_at_once_end_at_the_saved_size() {
    let (fake, cards) = bench();
    let cards = Arc::new(cards);
    cards.show(line(1, None));
    *fake.text_size.lock().unwrap() = 16;
    let (other_fake, other_cards) = (fake.clone(), cards.clone());
    let (ended, end) = mpsc::channel();
    *fake.after_text_size.lock().unwrap() = Some(Box::new(move || {
        let (done, is_done) = mpsc::channel();
        let _ = ended.send(thread::spawn(move || {
            *other_fake.text_size.lock().unwrap() = 19;
            other_cards.text_resized();
            let _ = done.send(());
        }));
        let _ = is_done.recv_timeout(Duration::from_millis(200));
    }));
    cards.text_resized();
    end.recv().unwrap().join().unwrap();
    assert_eq!(cards.shown().unwrap().text_size, 19);
}

#[test]
fn spec_onscreen_047_a_card_that_shrinks_away_from_the_mouse_still_takes_the_next_press() {
    let (fake, cards) = bench();
    let sized = |width| Sizes {
        card: Size {
            width,
            height: 60.0,
        },
        labels: Vec::new(),
    };
    let clicks = |fake: &Fake| -> Vec<String> {
        let did = fake.did().into_iter();
        did.filter(|did| did.starts_with("clicks")).collect()
    };
    cards.show(line(1, None));
    cards.sized(1, &sized(600.0));
    *fake.mouse.lock().unwrap() = Some(at(900.0, 330.0));
    cards.tick();
    assert_eq!(clicks(&fake), ["clicks true"]);

    *fake.text_size.lock().unwrap() = 13;
    cards.text_resized();
    cards.sized(1, &sized(280.0));
    *fake.mouse.lock().unwrap() = Some(at(904.0, 332.0));
    cards.tick();
    cards.tick();
    assert_eq!(clicks(&fake), Vec::<String>::new());

    *fake.mouse.lock().unwrap() = Some(at(930.0, 332.0));
    cards.tick();
    assert_eq!(clicks(&fake), ["clicks false"]);
    *fake.mouse.lock().unwrap() = Some(at(900.0, 330.0));
    cards.tick();
    assert_eq!(clicks(&fake), Vec::<String>::new());
}
