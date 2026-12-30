use serde_json::{json, to_value};

use super::*;

#[test]
fn spec_onscreen_018_a_card_reaches_the_panel_with_everything_the_agent_drew() {
    for kind in MarkKind::ALL {
        assert_eq!(to_value(mark_kind(*kind)).unwrap(), json!(kind.as_str()));
    }
    for kind in DrawnKind::ALL {
        assert_eq!(to_value(drawn_kind(*kind)).unwrap(), json!(kind.as_str()));
    }
    for color in DrawnColor::ALL {
        assert_eq!(
            to_value(drawn_color(*color)).unwrap(),
            json!(color.as_str())
        );
    }
    let at = |x, y| ScreenSpot { x, y };
    let label = Some("Tax".to_owned());
    let (kind, from, to) = (MarkKind::Box, at(1, 2), at(3, 4));
    let mark = Mark {
        kind,
        from,
        to,
        label,
    };
    assert_eq!(
        to_value(marks(vec![mark])).unwrap(),
        json!([{"kind": "box", "from": {"x": 1, "y": 2}, "to": {"x": 3, "y": 4}, "label": "Tax"}])
    );
    let part = |name: &str, kind, points, word: Option<&str>| DrawnPart {
        name: name.into(),
        kind,
        color: DrawnColor::Blue,
        points,
        word: word.map(Into::into),
        is_filled: word.is_none(),
    };
    let all = Drawing {
        parts: vec![
            part("water", DrawnKind::Box, vec![at(1, 2), at(3, 4)], None),
            part("name", DrawnKind::Word, vec![at(5, 6)], Some("Lock")),
        ],
        steps: vec![
            DrawingStep::default(),
            DrawingStep {
                text: Some("It rises.".into()),
                hidden: vec!["name".into()],
                moved: vec![nessa_workspace_windows::DrawnMove {
                    names: vec!["water".into()],
                    x: -7,
                    y: 8,
                }],
                heights: vec![nessa_workspace_windows::DrawnHeight {
                    name: "water".into(),
                    height: 9,
                }],
            },
        ],
        guess: Some(DrawnGuess {
            way: GuessWay::Across,
            answer: 10,
            within: 11,
            right: "Yes.".into(),
            low: "More.".into(),
            high: "Less.".into(),
        }),
    };
    assert_eq!(
        to_value(drawing(all)).unwrap(),
        json!({
            "parts": [
                {"name": "water", "kind": "box", "color": "blue", "filled": true,
                 "points": [{"x": 1, "y": 2}, {"x": 3, "y": 4}]},
                {"name": "name", "kind": "word", "color": "blue", "word": "Lock",
                 "points": [{"x": 5, "y": 6}]},
            ],
            "steps": [
                {},
                {"text": "It rises.", "hidden": ["name"],
                 "moved": [{"names": ["water"], "x": -7, "y": 8}],
                 "heights": [{"name": "water", "height": 9}]},
            ],
            "guess": {"way": "across", "answer": 10, "within": 11,
                      "right": "Yes.", "low": "More.", "high": "Less."},
        })
    );
}
