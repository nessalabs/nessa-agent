use std::cell::Cell;

use super::*;

const ONE_WAY: Duration = Duration::from_millis(1);
const MOST_STEPS: usize = 120;

async fn leaves_at_every_step(
    on: &Computer,
    method: &str,
    params: impl Fn(usize) -> Value,
) -> usize {
    on.service.each_way_takes(ONE_WAY);
    for step in 0..MOST_STEPS {
        on.signs_in().await;
        let calls = Cell::new(0);
        let run = signs_out_at(step, on.answers(method, params(step)), async {
            on.signs_out().await.unwrap();
            calls.set(on.service.calls());
        })
        .await;
        if run.signed_out == SignedOut::NotReached {
            return step;
        }
        if run.signed_out == SignedOut::BeforeTheAnswer {
            let answer = &run.answer;
            assert_eq!(answer["ok"], false, "{method}, step {step}: {answer}");
        }
        assert_eq!(on.service.calls(), calls.get(), "{method}, step {step}");
        assert!(on.signed_in.present().is_none(), "{method}, step {step}");
        let records = on.records();
        let ends = |record: &&Value| record["outcome"] != "requested";
        let ended = records.iter().filter(ends).count();
        assert_eq!(ended * 2, records.len(), "{method}, step {step}");
    }
    panic!("{method} never finished within {MOST_STEPS} steps");
}

#[tokio::test]
async fn spec_keyrun_013_leaving_at_any_step_of_a_look_at_the_account_shows_nothing_later() {
    let (_, first, _, plan) = a_computer_with_copies().await;
    let device = first.device();
    let looks = [
        ("accountKey.status", json!({})),
        ("accountKey.devices", json!({})),
        ("accountKey.approvals", json!({})),
        ("copies.status", json!({})),
        ("copies.computers", json!({})),
        ("copies.list", json!({"computerId": device})),
        ("copies.find", json!({"artifactIds": [plan.to_string()]})),
    ];
    for (method, params) in looks {
        let left = leaves_at_every_step(&first, method, |_| params.clone()).await;
        let asks_the_slow_service = method.starts_with("accountKey.");
        assert!(left > 0 || !asks_the_slow_service, "{method}");
    }
}

#[tokio::test]
async fn spec_keyrun_013_what_is_asked_while_somebody_leaves_is_refused_and_on_record() {
    let (_, first, _, _) = a_computer_with_copies().await;
    first.signed_in.pass().await.unwrap().unwrap();
    first.signed_in.ends().await;
    for (method, params) in [
        ("copies.status", json!({})),
        ("copies.find", json!({"artifactIds": ["00000000000000000000000000000001"]})),
        ("copies.set", json!({"requestId": "late", "on": false})),
        (
            "accountKey.setServerAccess",
            json!({"requestId": "late", "on": true, "confirmed": true}),
        ),
    ] {
        let refused = first.refuses(method, params).await;
        assert_eq!(refused, "nessa_cloud_not_connected", "{method}");
    }
    let events = first.records.events(USER).await.unwrap();
    let last = events.last().unwrap();
    assert_eq!(last.account.as_deref(), Some(USER));
    assert_eq!((last.asked.as_deref(), last.cause.as_str()), (Some("off"), "not_connected"));
    let is_late = |one: &&Value| {
        one["action"] == "set-server-access" && one["cause"] == "not_connected"
    };
    let records = first.records();
    let late = records.iter().find(is_late).unwrap();
    assert_eq!(late["account"], USER);
}

#[tokio::test]
async fn spec_keyrun_013_leaving_at_any_step_of_a_change_ends_it_on_record() {
    let (_, first, _, _) = a_computer_with_copies().await;
    let servers = |step: usize| {
        json!({"requestId": format!("servers-{step}"), "on": step.is_multiple_of(2), "confirmed": true})
    };
    let left = leaves_at_every_step(&first, "accountKey.setServerAccess", servers).await;
    assert!(left > 0);
    let on = |step: usize| json!({"requestId": format!("on-{step}"), "on": step.is_multiple_of(2)});
    assert!(leaves_at_every_step(&first, "copies.set", on).await > 0);
}

#[tokio::test]
async fn spec_copy_026_leaving_at_any_step_of_sending_a_copy_sends_nothing_more() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
    first.service.each_way_takes(ONE_WAY);
    let mut left = 0;
    for step in 0..MOST_STEPS {
        first.signs_in().await;
        first.turns_copies_on(&format!("on-{step}")).await;
        first.writes(&format!("{step}.md"), "more").await;
        first.copies.copies.look_now();
        let sent = Cell::new(0);
        let copies = first.copies.copies.clone();
        let run = signs_out_at(step, async { copies.work().await }, async {
            first.signs_out().await.unwrap();
            sent.set(clouds.copies.faults.calls());
        })
        .await;
        if run.signed_out == SignedOut::NotReached {
            break;
        }
        left = step + 1;
        assert_eq!(clouds.copies.faults.calls(), sent.get(), "step {step}");
    }
    assert!(left > 0);
}
