use super::super::screen_tools::checked;
use nessa_conversation::application::SHOW_CARD_TOOL;
use nessa_workspace_windows::ScreenAction;
use serde_json::{json, Value};

fn lock() -> Value {
    serde_json::from_str(include_str!("canal-lock.json")).unwrap()
}

fn refusal(card: Value) -> String {
    format!("{:?}", checked(SHOW_CARD_TOOL, card).unwrap_err())
}

fn changed(at: &str, to: Value) -> Value {
    let mut card = lock();
    *card.pointer_mut(at).unwrap() = to;
    card
}

#[test]
fn spec_onscreen_018_the_canal_lock_is_taken_whole() {
    let Ok(ScreenAction::Show { drawing, .. }) = checked(SHOW_CARD_TOOL, lock()) else {
        panic!("the lock is taken");
    };
    let drawing = drawing.unwrap();
    assert_eq!((drawing.parts.len(), drawing.steps.len()), (10, 4));
    assert_eq!(drawing.steps[2].heights[0].height, 394);
}

#[test]
fn spec_onscreen_018_a_refusal_names_the_step_and_the_part() {
    let step = "/drawing/steps/1";
    let boat = json!({"names": ["hull"], "x": 1, "y": 0});
    for (card, says) in [
        (
            changed("/drawing/parts/1/name", json!("ground")),
            "Two parts have the name \\\"ground",
        ),
        (
            changed("/drawing/parts/0/points/0/x", json!(1601)),
            "low river\\\" begins outside",
        ),
        (
            changed("/drawing/parts/0/color", json!("pink")),
            "low river\\\" has a color",
        ),
        (
            changed("/drawing/parts/0/kind", json!("word")),
            "low river\\\" has the wrong number of points",
        ),
        (changed(step, json!({})), "Step 2 needs a text"),
        (
            changed("/drawing/steps/0", json!({"text": "a"})),
            "Step 1 needs",
        ),
        (
            changed(step, json!({"text": "a", "hidden": ["moon"]})),
            "Step 2 names the part \\\"moon",
        ),
        (
            changed(step, json!({"text": "a", "moved": [boat, boat]})),
            "Step 2 moves the part \\\"hull\\\" twice",
        ),
        (
            changed(
                step,
                json!({"text": "a", "heights": [{"name": "hull", "height": 9}]}),
            ),
            "Step 2 gives a height to \\\"hull",
        ),
        (changed("/text", json!("a".repeat(141))), "up to 140"),
    ] {
        let said = refusal(card);
        assert!(said.contains(says), "{said} does not say {says}");
    }
    let mut both = lock();
    both["copy"] = json!("Hi");
    assert!(refusal(both).contains("no copy and no marks"));
}

#[test]
fn spec_onscreen_017_a_mark_needs_a_shape_and_a_place() {
    let card = |mark: Value| json!({"text": "This one", "marks": [mark]});
    let at = |x: u32, y: u32| json!({"x": x, "y": y});
    let mark = |kind: &str, from: Value, to: Value| json!({"kind": kind, "from": from, "to": to});
    for (kind, to, is_right) in [
        ("circle", at(9, 9), true),
        ("circle", at(9, 5), false),
        ("box", at(5, 9), false),
        ("underline", at(9, 5), true),
        ("underline", at(5, 9), false),
        ("arrow", at(5, 9), true),
        ("arrow", at(5, 5), false),
        ("bracket", at(5, 9), true),
        ("bracket", at(9, 5), false),
        ("star", at(9, 9), false),
        ("box", at(9, 1_001), false),
    ] {
        let taken = checked(SHOW_CARD_TOOL, card(mark(kind, at(5, 5), to))).is_ok();
        assert_eq!(taken, is_right, "{kind}");
    }
    let one = mark("box", at(5, 5), at(9, 9));
    assert!(refusal(json!({"text": "a", "marks": vec![one; 6]})).contains("up to 5"));
}

fn guessed(guess: Value, second: Value) -> Value {
    let mut card = changed("/drawing/steps/1", second);
    card["drawing"]["guess"] = guess;
    card
}

fn guess(way: &str, answer: u32, within: u32) -> Value {
    json!({"way": way, "answer": answer, "within": within,
           "right": "Yes.", "low": "Higher.", "high": "Lower."})
}

#[test]
fn spec_onscreen_021_a_guess_that_teaches_nothing_is_refused() {
    let taken = |guess| checked(SHOW_CARD_TOOL, guessed(guess, json!({})));
    for (way, answer, within) in [
        ("height", 0, 1),
        ("height", 249, 200),
        ("height", 900, 200),
        ("across", 1_600, 1),
        ("across", 450, 200),
    ] {
        assert!(taken(guess(way, answer, within)).is_ok(), "{way} {answer}");
    }
    for (way, answer, within, says) in [
        ("height", 901, 1, "0 to 900"),
        ("across", 1_601, 1, "0 to 1600"),
        ("height", 250, 200, "without being moved"),
        ("height", 450, 1, "without being moved"),
        ("across", 1_000, 200, "without being moved"),
        ("height", 10, 0, "within of 1 to 200"),
        ("height", 10, 201, "within of 1 to 200"),
        ("around", 10, 1, "a way that is not there"),
    ] {
        let said = refusal(guessed(guess(way, answer, within), json!({})));
        assert!(said.contains(says), "{said} does not say {says}");
    }
    let mut silent = guess("height", 10, 1);
    silent["low"] = json!(" ");
    assert!(refusal(guessed(silent, json!({}))).contains("needs right, low and high"));
    let given_away = guessed(guess("height", 10, 1), json!({"text": "It rises."}));
    assert!(refusal(given_away).contains("Step 2 needs"));
    let mut one = lock();
    one["drawing"]["steps"] = json!([{}]);
    one["drawing"]["guess"] = guess("height", 10, 1);
    assert!(refusal(one).contains("needs a second step"));
}

#[test]
fn spec_onscreen_018_the_tool_and_the_protocol_have_the_same_limits() {
    use nessa_workspace_windows::drawing as limits;
    let shapes = include_str!("../../../../protocol/product/areas/desk/schema.json");
    let shapes: Value = serde_json::from_str(shapes).unwrap();
    let at = |path: &str| shapes.pointer(&format!("/$defs/{path}")).unwrap().clone();
    let of = |shape: &str, part: &str| at(&format!("{shape}/properties/{part}"));
    for (limit, most) in [
        (of("ScreenAction", "marks/maxItems"), limits::MAX_MARKS),
        (of("ScreenDrawing", "parts/maxItems"), limits::MAX_PARTS),
        (of("ScreenDrawing", "steps/maxItems"), limits::MAX_STEPS),
        (of("DrawnPart", "points/maxItems"), limits::MAX_POINTS),
        (of("DrawnPart", "name/maxLength"), limits::MAX_WORD_CHARS),
        (of("DrawnPart", "word/maxLength"), limits::MAX_WORD_CHARS),
        (of("ScreenMark", "label/maxLength"), limits::MAX_WORD_CHARS),
        (of("DrawingStep", "text/maxLength"), limits::MAX_STEP_CHARS),
        (
            of("DrawingStep", "hidden/items/maxLength"),
            limits::MAX_WORD_CHARS,
        ),
        (
            of("DrawnMove", "names/items/maxLength"),
            limits::MAX_WORD_CHARS,
        ),
        (of("DrawnHeight", "name/maxLength"), limits::MAX_WORD_CHARS),
        (of("DrawnMove", "x/maximum"), limits::WIDTH as usize),
        (of("DrawnMove", "y/maximum"), limits::HEIGHT as usize),
        (of("DrawnHeight", "height/maximum"), limits::HEIGHT as usize),
        (
            of("DrawnGuess", "within/maximum"),
            limits::MAX_WITHIN as usize,
        ),
        (of("DrawnGuess", "answer/maximum"), limits::WIDTH as usize),
        (of("DrawnGuess", "right/maxLength"), limits::MAX_STEP_CHARS),
        (of("DrawnGuess", "low/maxLength"), limits::MAX_STEP_CHARS),
        (of("DrawnGuess", "high/maxLength"), limits::MAX_STEP_CHARS),
        (of("ScreenSpot", "x/maximum"), limits::SPOTS as usize),
        (of("ScreenSpot", "y/maximum"), limits::SPOTS as usize),
        (of("DrawnSpot", "x/maximum"), limits::WIDTH as usize),
        (of("DrawnSpot", "y/maximum"), limits::HEIGHT as usize),
    ] {
        assert_eq!(limit, most);
    }
    for (shape, names) in [
        (
            "ScreenMarkKind",
            super::names(super::MarkKind::ALL, super::MarkKind::as_str),
        ),
        (
            "DrawnKind",
            super::names(super::DrawnKind::ALL, super::DrawnKind::as_str),
        ),
        (
            "GuessWay",
            super::names(super::GuessWay::ALL, super::GuessWay::as_str),
        ),
        (
            "DrawnColor",
            super::names(super::DrawnColor::ALL, super::DrawnColor::as_str),
        ),
    ] {
        assert_eq!(at(&format!("{shape}/enum")), json!(names));
    }
}
