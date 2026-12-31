use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{ViewId, ViewVersion},
    sessions::{
        check_view, check_views, hold_view, next_view, unhold_view, ViewBody, ViewIntent,
        ViewRecord, ViewRefused, ViewStanding, ViewStep, ViewValueError,
    },
};
use std::collections::HashSet;

fn view(seed: u8) -> ViewId {
    ViewId::from_bytes([seed; 16])
}

fn turn(id: &str) -> ExecutionId {
    ExecutionId::new(id).unwrap()
}

fn body(text: &str) -> ViewBody {
    ViewBody::new(text.to_owned()).unwrap()
}

fn record(seed: u8, revision: u32) -> ViewRecord {
    ViewRecord {
        view: view(seed),
        turn: turn("turn-1"),
        changed_by: turn("turn-1"),
        revision,
        body: body("draft"),
        ended: false,
    }
}

fn known(id: &ExecutionId) -> bool {
    id.as_str().starts_with("turn-")
}

fn ask(views: &[ViewRecord], by: &str, intent: ViewIntent) -> Result<ViewStep, ViewRefused> {
    next_view(views, known, turn(by), intent)
}

fn show(seed: u8) -> ViewIntent {
    ViewIntent::Show {
        view: view(seed),
        body: body("draft"),
    }
}

fn change(seed: u8, if_revision: u32) -> ViewIntent {
    ViewIntent::Change {
        view: view(seed),
        if_revision,
        body: body("changed"),
    }
}

fn end(seed: u8, if_revision: u32) -> ViewIntent {
    ViewIntent::End {
        view: view(seed),
        if_revision,
    }
}

#[test]
fn a_view_body_says_something_within_its_bound() {
    let longest = "a".repeat(ViewBody::MAX_BYTES);
    assert_eq!(body(&longest).as_str(), longest);
    for encoded in [String::new(), format!("{longest}a")] {
        assert_eq!(ViewBody::new(encoded), Err(ViewValueError));
    }
    assert_eq!(
        ViewValueError.to_string(),
        "a view's body is not empty and within its bound"
    );
}

#[test]
fn every_standing_names_the_version_the_view_is_at() {
    let version = ViewVersion::new(2, 1).unwrap();
    for standing in [
        ViewStanding::Open(version),
        ViewStanding::Answered(version, turn("turn-2")),
        ViewStanding::Ended(version),
    ] {
        assert_eq!(standing.version(), version);
    }
}

#[test]
fn a_view_is_shown_changed_and_ended_once_each() {
    let shown = record(1, 1);
    assert_eq!(
        ask(&[], "turn-1", show(1)),
        Ok(ViewStep::New(shown.clone()))
    );
    let views = [shown.clone()];
    assert_eq!(
        ask(&views, "turn-1", show(1)),
        Ok(ViewStep::Already(shown.clone()))
    );

    let changed = ViewRecord {
        changed_by: turn("turn-2"),
        revision: 2,
        body: body("changed"),
        ..shown
    };
    assert_eq!(
        ask(&views, "turn-2", change(1, 1)),
        Ok(ViewStep::New(changed.clone()))
    );
    let views = [changed.clone()];
    assert_eq!(
        ask(&views, "turn-2", change(1, 1)),
        Ok(ViewStep::Already(changed.clone()))
    );

    let ended = ViewRecord {
        revision: 3,
        ended: true,
        ..changed
    };
    assert_eq!(
        ask(&views, "turn-2", end(1, 2)),
        Ok(ViewStep::New(ended.clone())),
        "an ended view keeps its last body"
    );
    assert_eq!(
        ask(std::slice::from_ref(&ended), "turn-2", end(1, 2)),
        Ok(ViewStep::Already(ended))
    );
}

#[test]
fn a_refused_intent_says_why() {
    let full: Vec<_> = (0..ViewRecord::MAX_PER_TURN as u8)
        .map(|seed| record(seed, 1))
        .collect();
    let ended = [ViewRecord {
        ended: true,
        ..record(1, 2)
    }];
    for (views, by, intent, refused, said) in [
        (
            &full[..],
            "other",
            show(9),
            ViewRefused::UnknownTurn,
            "the view names a turn the conversation does not hold",
        ),
        (
            &full[..],
            "turn-1",
            show(9),
            ViewRefused::Full,
            "the turn shows as many views as one may",
        ),
        (
            &full[..],
            "turn-1",
            change(9, 1),
            ViewRefused::UnknownView,
            "the conversation holds no such view",
        ),
        (
            &full[..],
            "turn-1",
            change(1, 4),
            ViewRefused::Changed(1),
            "the view is at revision 1",
        ),
        (
            &ended[..],
            "turn-1",
            change(1, 2),
            ViewRefused::Ended,
            "the view has ended",
        ),
    ] {
        assert_eq!(ask(views, by, intent), Err(refused));
        assert_eq!(refused.to_string(), said);
    }
    assert!(
        ask(&full, "turn-2", show(9)).is_ok(),
        "another turn has its own room"
    );
}

#[test]
fn a_saved_view_follows_the_views_held() {
    let held = [record(1, 1)];
    let ended = [ViewRecord {
        ended: true,
        ..record(1, 2)
    }];
    let full: Vec<_> = (0..ViewRecord::MAX_PER_TURN as u8)
        .map(|seed| record(seed, 1))
        .collect();
    let last = [record(1, u32::MAX)];
    let from = |id: &str, record: ViewRecord| ViewRecord {
        turn: turn(id),
        ..record
    };
    let by = |id: &str, record: ViewRecord| ViewRecord {
        changed_by: turn(id),
        ..record
    };

    assert_eq!(check_view(&held, known, &record(2, 1)), Ok(()));
    assert_eq!(
        check_view(&held, known, &by("turn-2", record(1, 2))),
        Ok(())
    );

    let turns = "a view names a turn the conversation does not hold";
    let first = "a view does not begin with its first revision";
    let next = "a view is not the next revision of the one held";
    for (views, saved, wrong) in [
        (&held[..], from("other", record(2, 1)), turns),
        (&held[..], by("other", record(2, 1)), turns),
        (&held[..], record(2, 2), first),
        (
            &held[..],
            ViewRecord {
                ended: true,
                ..record(2, 1)
            },
            first,
        ),
        (&held[..], by("turn-2", record(2, 1)), first),
        (
            &full[..],
            record(9, 1),
            "a turn shows more views than one may",
        ),
        (&ended[..], record(1, 3), next),
        (&held[..], from("turn-2", record(1, 2)), next),
        (&held[..], record(1, 3), next),
        (&last[..], record(1, 1), next),
    ] {
        assert_eq!(check_view(views, known, &saved), Err(wrong), "{saved:?}");
    }
}

#[test]
fn holding_a_view_can_be_taken_back() {
    let mut views = vec![record(1, 1)];
    let before = views.clone();

    let changed = hold_view(&mut views, record(1, 2));
    assert_eq!(views, [record(1, 2)]);
    unhold_view(&mut views, changed);
    assert_eq!(views, before);

    let added = hold_view(&mut views, record(2, 1));
    assert_eq!(views, [record(1, 1), record(2, 1)]);
    unhold_view(&mut views, added);
    assert_eq!(views, before);
}

#[test]
fn a_saved_conversation_holds_its_views_in_order() {
    let turns = [turn("turn-1"), turn("turn-2")];
    let held: HashSet<_> = turns.iter().collect();
    let full: Vec<_> = (0..ViewRecord::MAX_PER_TURN as u8)
        .map(|seed| record(seed, 1))
        .collect();
    assert_eq!(check_views(&full, &held), Ok(()));

    let over: Vec<_> = full.iter().cloned().chain([record(9, 1)]).collect();
    let unknown = "a view names a turn the conversation does not hold";
    let counts = "a view's revisions count from 1";
    for (views, wrong) in [
        (
            vec![ViewRecord {
                turn: turn("turn-9"),
                ..record(1, 1)
            }],
            unknown,
        ),
        (
            vec![ViewRecord {
                changed_by: turn("turn-9"),
                ..record(1, 1)
            }],
            unknown,
        ),
        (vec![record(1, 0)], counts),
        (
            vec![ViewRecord {
                ended: true,
                ..record(1, 1)
            }],
            counts,
        ),
        (vec![record(1, 1), record(1, 2)], "a view is held twice"),
        (over, "a turn shows more views than one may"),
    ] {
        assert_eq!(check_views(&views, &held), Err(wrong));
    }
}

#[test]
fn an_ended_view_shows_what_its_last_change_wrote() {
    assert_eq!(record(1, 2).written_at(), 2);
    let ended = ViewRecord {
        ended: true,
        ..record(1, 3)
    };
    assert_eq!(ended.written_at(), 2);
}
