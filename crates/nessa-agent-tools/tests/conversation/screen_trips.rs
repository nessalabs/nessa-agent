use super::super::screen_tools::checked;
use nessa_conversation::application::SHOW_CARD_TOOL;
use nessa_workspace_windows::{trips as limits, LineLetters, ScreenAction};
use serde_json::{json, Value};

fn sign() -> Value {
    serde_json::from_str(include_str!("station-sign.json")).unwrap()
}

fn changed(at: &str, to: Value) -> Value {
    let mut card = sign();
    *card.pointer_mut(at).unwrap() = to;
    card
}

fn row(more: Value) -> Value {
    let mut row = json!({"line": "A", "color": "#0039a6", "text": "Inwood"});
    row.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    row
}

#[test]
fn spec_onscreen_025_a_board_is_taken_whole() {
    let action = checked(SHOW_CARD_TOOL, sign()).unwrap();
    let ScreenAction::Show {
        trips: Some(trips), ..
    } = &action
    else {
        panic!("the board is taken");
    };
    assert_eq!(trips.rows().len(), 3);
    assert_eq!(trips.rows()[0].letters(), Some(LineLetters::White));
    assert_eq!(trips.rows()[2].time(), None);
    let said = sign()["text"].as_str().unwrap().chars().count();
    assert_eq!(action.letters(), said + trips.letters());
    assert_eq!(trips.letters(), 27 + 18 + 3 + 14 + 14 + 6 + 16);
}

#[test]
fn spec_onscreen_025_a_refusal_names_the_row() {
    let two = |more| changed("/trips/rows", json!([row(json!({})), row(more)]));
    for (card, says) in [
        (two(json!({"line": "Metro1"})), "Row 2 needs a line"),
        (two(json!({"line": " "})), "Row 2 needs a line"),
        (two(json!({"line": "\u{200b}"})), "Row 2 needs a line"),
        (two(json!({"text": "\u{202e}no"})), "Row 2 needs a text"),
        (changed("/trips/source", json!("\u{feff}")), "a source"),
        (two(json!({"color": "red"})), "Row 2 needs a color"),
        (two(json!({"color": "#12345é"})), "Row 2 needs a color"),
        (
            two(json!({"color": "#fff;background:url(x)"})),
            "Row 2 needs a color",
        ),
        (two(json!({"letters": "pink"})), "Row 2 has letters"),
        (two(json!({"text": "a".repeat(33)})), "Row 2 needs a text"),
        (two(json!({"time": "in 9 mins"})), "Row 2 has a time"),
        (two(json!({"note": ""})), "Row 2 has a time or a note"),
        (changed("/trips/rows", json!([])), "1 to 4 rows"),
        (
            changed("/trips/rows", json!(vec![row(json!({})); 5])),
            "1 to 4 rows",
        ),
        (changed("/trips/title", json!("a".repeat(41))), "a title"),
        (changed("/trips/source", json!(" ")), "a source"),
    ] {
        let said = format!("{:?}", checked(SHOW_CARD_TOOL, card).unwrap_err());
        assert!(said.contains(says), "{said} says {says}");
    }
    let lock: Value = serde_json::from_str(include_str!("canal-lock.json")).unwrap();
    let at = |x: u32| json!({"x": x, "y": x});
    let mark = json!({"kind": "box", "from": at(1), "to": at(2)});
    for (part, value) in [
        ("copy", json!("Hi")),
        ("marks", json!([mark])),
        ("reply", json!({})),
        ("drawing", lock["drawing"].clone()),
    ] {
        let mut card = sign();
        card[part] = value;
        let said = format!("{:?}", checked(SHOW_CARD_TOOL, card));
        assert!(said.contains("Trips take no copy"), "{said}");
    }
}

#[test]
fn spec_onscreen_025_the_schema_and_the_tool_have_the_same_limits() {
    let shapes = include_str!("../../../../protocol/product/areas/desk/schema.json");
    let shapes: Value = serde_json::from_str(shapes).unwrap();
    let most =
        |of: &str, field: &str| shapes["$defs"][of]["properties"][field]["maxLength"].clone();
    assert_eq!(most("ScreenTrips", "title"), limits::MAX_TITLE_CHARS);
    assert_eq!(most("ScreenTrips", "source"), limits::MAX_SOURCE_CHARS);
    assert_eq!(most("TripRow", "line"), limits::MAX_LINE_CHARS);
    assert_eq!(most("TripRow", "text"), limits::MAX_ROW_CHARS);
    assert_eq!(most("TripRow", "time"), limits::MAX_TIME_CHARS);
    assert_eq!(most("TripRow", "note"), limits::MAX_TIME_CHARS);
    let rows = &shapes["$defs"]["ScreenTrips"]["properties"]["rows"];
    assert_eq!(rows["maxItems"], limits::MAX_ROWS);
}
