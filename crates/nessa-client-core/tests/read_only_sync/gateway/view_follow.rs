use super::{ViewDelivery, ViewFollow};
use crate::read_only_sync::application::{FollowRefusal, GatewayError};
use crate::read_only_sync::infrastructure::gateway::tests::session::follow_view::blank;
use nessa_product_values::shapes::ConversationViewCursor;
use serde_json::{json, Value};

const CHAT: &str = "conversation";

fn at(incarnation: &str, position: &str) -> Option<ConversationViewCursor> {
    Some(ConversationViewCursor {
        incarnation: incarnation.to_owned(),
        position: position.to_owned(),
    })
}

fn frame(text: &str, more: bool) -> Value {
    let mut frame = json!({
        "followId": "view",
        "whole": true,
        "change": {"cursor": {"incarnation": "inc", "position": "1"}, "view": blank(text)},
    });
    if more {
        frame["more"] = json!(true);
        frame["change"]["view"]["transcriptState"] = json!("stale");
    }
    frame
}

fn tell(follow: &mut ViewFollow, frame: Value) -> Result<(), GatewayError> {
    follow.changed(serde_json::from_value(frame).unwrap())
}

fn end(follow: &mut ViewFollow, ended: Value) {
    follow.ended(serde_json::from_value(ended).unwrap());
}

fn taken(follow: &mut ViewFollow) -> Option<(String, bool)> {
    let ViewDelivery::View(told) = follow.take()? else {
        panic!("the follow ended");
    };
    let text = told.followed.view.messages[0].user_text.clone();
    Some((text, told.more))
}

#[test]
fn an_unfinished_view_is_given_only_until_a_whole_one_was_shown() {
    let mut follow = ViewFollow::new(CHAT.to_owned(), None);
    tell(&mut follow, frame("half", true)).unwrap();
    assert_eq!(taken(&mut follow), Some(("half".to_owned(), true)));
    tell(&mut follow, frame("half", true)).unwrap();
    tell(&mut follow, frame("whole", false)).unwrap();
    tell(&mut follow, frame("half again", true)).unwrap();
    assert_eq!(taken(&mut follow), Some(("whole".to_owned(), false)));
    assert!(!follow.waits());

    let mut shown = ViewFollow::new(CHAT.to_owned(), at("inc", "1"));
    tell(&mut shown, frame("half", true)).unwrap();
    assert!(!shown.waits());
    tell(&mut shown, frame("whole", false)).unwrap();
    assert_eq!(taken(&mut shown), Some(("whole".to_owned(), false)));
}

#[test]
fn a_view_behind_the_shown_one_is_held_back_also_as_a_whole_one() {
    let placed = |text: &str, incarnation: &str, position: &str| {
        let mut frame = frame(text, false);
        frame["change"]["cursor"] = json!({"incarnation": incarnation, "position": position});
        frame
    };
    let mut follow = ViewFollow::new(CHAT.to_owned(), at("inc", "500"));
    tell(&mut follow, placed("first page", "inc", "64")).unwrap();
    assert!(!follow.waits());
    tell(&mut follow, placed("caught up", "inc", "500")).unwrap();
    assert_eq!(taken(&mut follow), Some(("caught up".to_owned(), false)));
    tell(&mut follow, placed("back again", "inc", "499")).unwrap();
    assert!(!follow.waits());
    tell(&mut follow, placed("another history", "new", "1")).unwrap();
    assert_eq!(
        taken(&mut follow),
        Some(("another history".to_owned(), false))
    );
}

#[test]
fn only_the_newest_view_waits_and_it_comes_before_the_end() {
    let mut follow = ViewFollow::new(CHAT.to_owned(), None);
    for text in ["1", "2", "3"] {
        tell(&mut follow, frame(text, false)).unwrap();
    }
    let ended = json!({"followId": "view", "again": false, "refusal": {"code": "forbidden"}});
    end(&mut follow, ended);
    assert!(follow.waits());
    assert_eq!(taken(&mut follow), Some(("3".to_owned(), false)));
    assert!(matches!(
        follow.take(),
        Some(ViewDelivery::Refused(GatewayError::Follow(
            FollowRefusal::Forbidden
        )))
    ));
    assert!(follow.take().is_none());
}

#[test]
fn an_end_that_may_be_asked_again_is_no_refusal_even_with_a_code() {
    for ended in [
        json!({"followId": "view", "again": true}),
        json!({"followId": "view", "again": true, "refusal": {"code": "temporarily_unavailable"}}),
    ] {
        let mut follow = ViewFollow::new(CHAT.to_owned(), None);
        end(&mut follow, ended);
        assert!(matches!(follow.take(), Some(ViewDelivery::Again)));
    }
}

#[test]
fn a_view_outside_the_contract_is_refused_and_not_kept() {
    let changed = |path: &str, value: Value| {
        let mut frame = frame("bad", false);
        *frame.pointer_mut(path).unwrap() = value;
        frame
    };
    let without = |name: &str| {
        let mut frame = frame("bad", false);
        frame.as_object_mut().unwrap().remove(name);
        frame
    };
    for bad in [
        without("change"),
        without("whole"),
        changed("/change", json!({})),
        changed("/change/view/conversationId", json!("other")),
        changed("/change/view/transcriptState", json!("future")),
        changed("/change/cursor/position", json!("abc")),
        changed("/change/cursor/position", json!("99999999999999999999")),
        changed("/change/cursor/incarnation", json!("")),
        changed("/change/cursor/incarnation", json!("a".repeat(129))),
    ] {
        let mut follow = ViewFollow::new(CHAT.to_owned(), None);
        assert_eq!(tell(&mut follow, bad), Err(GatewayError::Protocol));
        assert!(!follow.waits());
    }
    let mut follow = ViewFollow::new(CHAT.to_owned(), None);
    let longest = changed("/change/cursor/incarnation", json!("é".repeat(128)));
    assert_eq!(tell(&mut follow, longest), Ok(()));
    end(&mut follow, json!({"followId": "view", "again": true}));
    let late = tell(&mut follow, frame("late", false));
    assert_eq!(late, Err(GatewayError::Protocol));
}
