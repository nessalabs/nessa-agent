use serde_json::json;

use super::*;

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
            reply: Some(nessa_workspace_windows::CardReply { is_tried }),
        });
        let shown = serde_json::to_value(shown).unwrap();
        assert_eq!(
            shown,
            json!({"kind": "show", "text": "Why?", "reply": wire})
        );
    }
}
