use super::super::screen_tools::{checked, Refusal};
use super::{clicked, meaning, not_clicked, wrong};
use nessa_conversation::application::CLICK_TOOL;
use nessa_workspace_windows::{
    ClickBy, ClickFound, ClickKind, ClickRefused, ScreenAction, ScreenSpot,
};
use serde_json::{json, Value};

fn given() -> Value {
    json!({
        "at": {"x": 500, "y": 1000},
        "name": "Send\nnow",
        "reason": "You asked me to send it.",
        "kind": "changes",
    })
}

fn changed(at: &str, to: Value) -> Value {
    let mut click = given();
    *click.pointer_mut(at).unwrap() = to;
    click
}

#[test]
fn spec_onscreen_030_a_click_says_what_and_why() {
    let action = checked(CLICK_TOOL, given()).unwrap();
    let ScreenAction::Click(click) = &action else {
        panic!("a click is taken");
    };
    assert_eq!(click.at(), ScreenSpot { x: 500, y: 1000 });
    assert_eq!(
        (click.name(), click.kind()),
        ("Send now", ClickKind::Changes)
    );
    assert_eq!(click.reason(), "You asked me to send it.");
    assert_eq!((action.name(), action.letters()), ("click", 24));
    for (at, value, refused) in [
        ("/at/x", json!(1001), ClickRefused::Spot),
        ("/at/y", json!(1001), ClickRefused::Spot),
        ("/name", json!(" "), ClickRefused::Name),
        ("/name", json!("a".repeat(81)), ClickRefused::Name),
        ("/reason", json!(""), ClickRefused::Reason),
        ("/reason", json!("a".repeat(141)), ClickRefused::Reason),
    ] {
        let told = checked(CLICK_TOOL, changed(at, value)).unwrap_err();
        assert_eq!(told, wrong(refused), "{at}");
    }
    for part in ["at", "name", "reason", "kind"] {
        let mut click = given();
        click.as_object_mut().unwrap().remove(part);
        assert!(checked(CLICK_TOOL, click).is_err(), "{part}");
    }
    let sure = checked(CLICK_TOOL, changed("/kind", json!("sure"))).unwrap_err();
    let kinds = "A click's kind is asked, unsure or changes.";
    assert_eq!(sure, Refusal::because(kinds));
}

#[test]
fn spec_onscreen_030_the_agent_hears_what_was_there_and_who_decided() {
    let found = |by| ClickFound {
        name: "Send".into(),
        kind: ClickKind::Changes,
        by,
    };
    let told = |by| clicked(found(Some(by)));
    assert_eq!(told(ClickBy::Person)["by"], "The person said yes.");
    assert_ne!(told(ClickBy::Time)["by"], told(ClickBy::Nessa)["by"]);
    assert_eq!(told(ClickBy::Nessa)["clicked"], "Send");
    let refused = not_clicked("other_name", &found(None));
    assert_eq!(refused["there"], "Send");
    assert_eq!(refused["from"], told(ClickBy::Person)["from"]);
    assert_eq!(refused["meaning"], meaning("other_name"));
    let other = meaning("made_up");
    for code in [
        "not_allowed",
        "nothing_there",
        "other_name",
        "other_app",
        "private",
        "keys_held",
        "moved",
        "no_more_clicks",
        "stopped",
        "not_answered",
        "not_shown",
        "app_silent",
        "busy",
        "over",
        "click_unsure",
        "not_asked_here",
    ] {
        assert_ne!(meaning(code), other, "{code}");
    }
}
