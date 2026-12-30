use serde_json::json;

use super::*;

#[test]
fn spec_onscreen_025_the_panel_gets_the_board_as_the_agent_gave_it() {
    use nessa_workspace_windows::{LineLetters, TripRow, Trips};
    let row = |line: &str, letters, time: Option<&str>| {
        let (color, text) = ("#ee352e".into(), "Times Sq".into());
        let note = time.map(|_| "9:36".into());
        TripRow::new(
            line.into(),
            color,
            letters,
            text,
            time.map(Into::into),
            note,
        )
        .unwrap()
    };
    let rows = vec![
        row("2", Some(LineLetters::White), Some("9:14")),
        row("R", Some(LineLetters::Black), None),
        row("Q", None, None),
    ];
    let board = Trips::new("To Atlantic Av".into(), rows, "mta.info".into()).unwrap();
    let shown = screen_action(ScreenAction::Show {
        text: "Take the 2".into(),
        at: None,
        copy: None,
        marks: Vec::new(),
        drawing: None,
        trips: Some(Box::new(board)),
        reply: None,
    });
    let rows = json!([
        {"line": "2", "color": "#ee352e", "letters": "white", "text": "Times Sq", "time": "9:14", "note": "9:36"},
        {"line": "R", "color": "#ee352e", "letters": "black", "text": "Times Sq"},
        {"line": "Q", "color": "#ee352e", "text": "Times Sq"},
    ]);
    assert_eq!(
        serde_json::to_value(shown).unwrap(),
        json!({
            "kind": "show",
            "text": "Take the 2",
            "trips": {"title": "To Atlantic Av", "rows": rows, "source": "mta.info"},
        })
    );
}

#[test]
fn spec_onscreen_022_the_panel_hears_how_a_turn_left_the_screen_and_what_a_reply_offers() {
    for (end, wire) in [
        (ScreenEnd::Finished, json!({"turnId": "one"})),
        (
            ScreenEnd::Asked("ask".into()),
            json!({"turnId": "one", "askId": "ask"}),
        ),
        (ScreenEnd::Taken, json!({"turnId": "one", "isTaken": true})),
    ] {
        let execution = "one".to_owned();
        let event = screen_event(ScreenTold::Ended { execution, end });
        assert_eq!(event.payload, wire);
    }
    for (is_tried, wire) in [(false, json!({})), (true, json!({"tried": true}))] {
        let shown = screen_action(ScreenAction::Show {
            text: "Why?".into(),
            at: None,
            copy: None,
            marks: Vec::new(),
            drawing: None,
            trips: None,
            reply: Some(nessa_workspace_windows::CardReply { is_tried }),
        });
        let shown = serde_json::to_value(shown).unwrap();
        assert_eq!(
            shown,
            json!({"kind": "show", "text": "Why?", "reply": wire})
        );
    }
}

#[test]
fn spec_onscreen_030_the_panel_gets_the_click_as_the_agent_asked_it() {
    use nessa_workspace_windows::{Click, ScreenSpot};
    for kind in ClickKind::ALL {
        let spot = ScreenSpot { x: 10, y: 20 };
        let (name, reason) = ("Send".into(), "You asked.".into());
        let click = Click::new(spot, name, reason, *kind).unwrap();
        let asked = serde_json::to_value(screen_action(ScreenAction::Click(click))).unwrap();
        let wire = json!({
            "kind": "click",
            "at": {"x": 10, "y": 20},
            "name": "Send",
            "reason": "You asked.",
            "clickKind": kind.as_str(),
        });
        assert_eq!(asked, wire);
    }
}
