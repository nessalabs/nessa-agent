use std::cell::Cell;

use super::*;

const MOST_STEPS: usize = 120;
const MOST_ANSWERS_AT_ONCE: usize = 20;

async fn leaves_at_every_step(
    clouds: &Clouds,
    on: &Computer,
    method: &str,
    params: impl Fn(usize) -> Value,
) -> usize {
    let sent = || clouds.copies.faults.calls() + on.names.asked.load(Ordering::SeqCst);
    let mut answers_at_once = 0;
    let mut step = 0;
    while step < MOST_STEPS {
        on.signs_in().await;
        let calls = Cell::new(0);
        let run = signs_out_at(step, on.answers_step_by_step(method, params(step)), async {
            on.signs_out().await.unwrap();
            calls.set(sent());
        })
        .await;
        if run.signed_out == SignedOut::NotReached {
            if step > 0 || answers_at_once == MOST_ANSWERS_AT_ONCE {
                return step;
            }
            answers_at_once += 1;
            continue;
        }
        if run.signed_out == SignedOut::BeforeTheAnswer {
            let answer = &run.answer;
            assert_eq!(answer["ok"], false, "{method}, step {step}: {answer}");
        }
        assert_eq!(sent(), calls.get(), "{method}, step {step}");
        assert!(on.signed_in.present().is_none(), "{method}, step {step}");
        step += 1;
    }
    panic!("{method} never finished within {MOST_STEPS} steps");
}

#[tokio::test]
async fn spec_csign_002_leaving_at_any_step_of_a_look_at_the_account_shows_nothing_later() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
    for method in ["cloudDevices.list", "copies.getStatus"] {
        let left = leaves_at_every_step(&clouds, &first, method, |_| json!({})).await;
        assert!(left > 0, "{method}");
    }
}

#[tokio::test]
async fn spec_csign_002_what_is_asked_while_somebody_leaves_is_refused_and_on_record() {
    let (_, first, _, _) = a_computer_with_copies().await;
    first.signed_in.pass().await.unwrap().unwrap();
    first.signed_in.ends().await;
    for (method, params) in [
        ("copies.getStatus", json!({})),
        (
            "copies.find",
            json!({"artifactIds": ["00000000000000000000000000000001"]}),
        ),
        ("copies.set", json!({"requestId": "late", "on": false})),
    ] {
        let refused = first.refuses(method, params).await;
        assert_eq!(refused, "cloud_not_connected", "{method}");
    }
    let events = first.records.events(USER).await.unwrap();
    let last = events.last().unwrap();
    assert_eq!(last.account.as_deref(), Some(USER));
    assert_eq!(
        (last.asked.as_deref(), last.cause.as_str()),
        (Some("off"), "not_connected")
    );
}

#[tokio::test]
async fn spec_csign_002_leaving_at_any_step_of_a_change_ends_it() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
    let on = |step: usize| json!({"requestId": format!("on-{step}"), "on": step.is_multiple_of(2)});
    assert!(leaves_at_every_step(&clouds, &first, "copies.set", on).await > 0);
}

#[tokio::test]
async fn spec_copy_026_leaving_at_any_step_of_sending_a_copy_sends_nothing_more() {
    let (clouds, first, _, _) = a_computer_with_copies().await;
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
