use serde_json::json;

use super::*;

#[test]
fn spec_onscreen_025_the_panel_gets_the_board_as_the_agent_gave_it() {
    use nessa_workspace_windows::{LineLetters, TripRow, Trips};
    let row = |line: &str, letters, time: Option<&str>| TripRow {
        line: line.into(),
        color: "#ee352e".into(),
        letters,
        text: "Times Sq".into(),
        time: time.map(Into::into),
        note: time.map(|_| "9:36".into()),
    };
    let shown = screen_action(ScreenAction::Show {
        text: "Take the 2".into(),
        at: None,
        copy: None,
        marks: Vec::new(),
        drawing: None,
        trips: Some(Box::new(Trips {
            title: "To Atlantic Av".into(),
            rows: vec![
                row("2", Some(LineLetters::White), Some("9:14")),
                row("R", Some(LineLetters::Black), None),
                row("Q", None, None),
            ],
            source: "mta.info".into(),
        })),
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
