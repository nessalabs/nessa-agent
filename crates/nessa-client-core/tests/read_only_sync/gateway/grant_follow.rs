use super::{GrantDelivery, GrantFollow, WAITING_GRANT_BYTES};
use crate::read_only_sync::application::GatewayError;
use serde_json::{json, Value};

type Held = Vec<(String, Option<String>)>;

fn grant(conversation: &str, revision: &str) -> Value {
    json!({
        "conversationId": conversation,
        "grant": {"capabilities": "read", "policyRevision": revision},
    })
}

fn tell(follow: &mut GrantFollow, mut frame: Value) -> Result<(), GatewayError> {
    frame["followId"] = json!("grants");
    follow.changed(serde_json::from_value(frame).unwrap())
}

fn end(follow: &mut GrantFollow, again: bool) {
    let ended = json!({"followId": "grants", "again": again, "refusal": {"code": "forbidden"}});
    follow.ended(serde_json::from_value(ended).unwrap());
}

fn taken(follow: &mut GrantFollow) -> Option<(bool, String, Held)> {
    let GrantDelivery::Changed(changes) = follow.take()? else {
        panic!("the follow ended");
    };
    let grants = changes.grants.into_iter();
    let held = grants.map(|told| {
        let revision = told.grant.map(|held| held.policy_revision);
        (told.conversation_id, revision)
    });
    Some((changes.start, changes.place, held.collect()))
}

fn at(conversation: &str, revision: Option<&str>) -> (String, Option<String>) {
    (conversation.to_owned(), revision.map(str::to_owned))
}

#[test]
fn spec_follow_028_a_start_in_parts_is_taken_whole_and_with_what_came_after_it() {
    let mut follow = GrantFollow::default();
    let first = json!({"whole": true, "more": true, "change": grant("a", "1")});
    tell(&mut follow, first).unwrap();
    assert!(follow.take().is_none());
    let last = json!({"place": "log:2", "change": grant("b", "2")});
    tell(&mut follow, last).unwrap();
    let revoked = json!({"place": "log:3", "change": {"conversationId": "a"}});
    tell(&mut follow, revoked).unwrap();
    assert_eq!(
        taken(&mut follow),
        Some((
            true,
            "log:3".to_owned(),
            vec![at("a", None), at("b", Some("2"))]
        ))
    );
    assert!(follow.take().is_none());

    tell(&mut follow, json!({"place": "log:4"})).unwrap();
    assert_eq!(
        taken(&mut follow),
        Some((false, "log:4".to_owned(), Vec::new()))
    );
}

#[test]
fn spec_follow_028_a_later_start_drops_what_waited() {
    let mut follow = GrantFollow::default();
    let first = json!({"whole": true, "more": true, "change": grant("gone", "1")});
    tell(&mut follow, first).unwrap();
    let start = json!({"whole": true, "place": "other:1", "change": grant("a", "9")});
    tell(&mut follow, start).unwrap();
    assert_eq!(
        taken(&mut follow),
        Some((true, "other:1".to_owned(), vec![at("a", Some("9"))]))
    );
}

#[test]
fn spec_follow_028_an_ending_comes_after_what_was_whole_and_drops_the_rest() {
    let mut follow = GrantFollow::default();
    tell(
        &mut follow,
        json!({"whole": true, "place": "log:1", "change": grant("a", "1")}),
    )
    .unwrap();
    end(&mut follow, false);
    assert!(taken(&mut follow).is_some());
    let refused = follow.take();
    assert!(matches!(
        refused,
        Some(GrantDelivery::Refused(GatewayError::Subscription(_)))
    ));

    let mut follow = GrantFollow::default();
    let part = json!({"whole": true, "more": true, "change": grant("a", "1")});
    tell(&mut follow, part).unwrap();
    end(&mut follow, true);
    assert!(matches!(follow.take(), Some(GrantDelivery::Again)));
}

#[test]
fn spec_follow_028_what_cannot_be_kept_or_come_back_is_a_broken_connection() {
    let broken = |frame: Value| {
        let mut follow = GrantFollow::default();
        assert_eq!(tell(&mut follow, frame), Err(GatewayError::Protocol));
    };
    broken(json!({"whole": true, "change": grant("a", "1")}));
    broken(json!({"place": "log:1", "change": {"conversationId": 7}}));
    let long = "x".repeat(WAITING_GRANT_BYTES);
    broken(json!({"place": "log:1", "change": grant(&long, "1")}));

    let mut follow = GrantFollow::default();
    end(&mut follow, true);
    assert_eq!(
        tell(&mut follow, json!({"place": "log:1"})),
        Err(GatewayError::Protocol)
    );
}

#[test]
fn spec_follow_028_the_newest_of_one_grant_is_what_waits() {
    let mut follow = GrantFollow::default();
    let most = WAITING_GRANT_BYTES / grant("a", "1000").to_string().len();
    for revision in 0..most * 2 {
        let change = grant("a", &(1000 + revision % 1000).to_string());
        tell(
            &mut follow,
            json!({"place": format!("log:{revision}"), "change": change}),
        )
        .unwrap();
    }
    let (_, _, held) = taken(&mut follow).unwrap();
    assert_eq!(held.len(), 1);
}
