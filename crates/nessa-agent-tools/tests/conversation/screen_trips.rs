use super::super::screen_tools::{checked, Refusal};
use super::{trips, SignRefused};
use nessa_conversation::application::SHOW_CARD_TOOL;
use nessa_workspace_windows::{LineLetters, RowRefused, ScreenAction, TripsRefused};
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
    let second = |refused| SignRefused::Row { number: 2, refused };
    let rows = SignRefused::Board(TripsRefused::Rows);
    let source = SignRefused::Board(TripsRefused::Source);
    for (card, refused) in [
        (two(json!({"line": "Metro1"})), second(RowRefused::Line)),
        (two(json!({"line": " "})), second(RowRefused::Line)),
        (two(json!({"line": "\u{200b}"})), second(RowRefused::Line)),
        (two(json!({"text": "\u{202e}no"})), second(RowRefused::Text)),
        (changed("/trips/source", json!("\u{feff}")), source),
        (two(json!({"color": "red"})), second(RowRefused::Color)),
        (two(json!({"color": "#12345é"})), second(RowRefused::Color)),
        (
            two(json!({"color": "#fff;background:url(x)"})),
            second(RowRefused::Color),
        ),
        (
            two(json!({"letters": "pink"})),
            SignRefused::Letters { number: 2 },
        ),
        (
            two(json!({"text": "a".repeat(33)})),
            second(RowRefused::Text),
        ),
        (two(json!({"time": "in 9 mins"})), second(RowRefused::Time)),
        (two(json!({"note": ""})), second(RowRefused::Note)),
        (changed("/trips/rows", json!([])), rows),
        (changed("/trips/rows", json!(vec![row(json!({})); 5])), rows),
        (
            changed("/trips/title", json!("a".repeat(41))),
            SignRefused::Board(TripsRefused::Title),
        ),
        (changed("/trips/source", json!(" ")), source),
    ] {
        let given = serde_json::from_value(card["trips"].clone()).unwrap();
        assert_eq!(trips(given), Err(refused));
        let told = checked(SHOW_CARD_TOOL, card).unwrap_err();
        assert_eq!(told, Refusal::because(refused.meaning()));
    }
    assert_eq!(
        second(RowRefused::Color).meaning(),
        "Row 2 needs a color such as #ee352e."
    );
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
