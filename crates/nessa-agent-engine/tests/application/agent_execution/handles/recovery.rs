//! A message whose turn was cut: going on with it, ending it, and finding it by its id.
use super::{
    fixtures::{Asking, Release, Stopping, Storage},
    permission, read, stand_in, text, within, working, Host,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, Resumption},
    sessions::SessionId,
};
use nessa_agent_engine::{
    agent_execution::providers::{stand_in::Conduct, ApprovalMode},
    handles::{
        Actor, Agent, Applied, Close, EvidenceFault, InputRefusal, NewTurn, RecoveryError, Resume,
        Review, ReviewError, SendError, Stage, StopError, Stopped, Turn, TurnEvent, TurnFault,
    },
};
use std::{
    future::{poll_fn, Future},
    pin::pin,
    sync::{atomic::Ordering, Arc},
    task::Poll,
};

async fn named(agent: &Agent, id: &str) -> Turn {
    agent.send(NewTurn::new(id).id(id)).await.unwrap()
}

/// A session that owes a turn to "cut", which ran, and to "behind", which waited.
async fn cut() -> Host {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    let mut turn = named(&agent, "cut").await;
    working(&mut turn).await;
    named(&agent, "behind").await;
    within(agent.close(Close::ForRestart)).await.unwrap();
    host
}

/// A session whose first turn asks, and that owes it a turn.
async fn asked_and_cut() -> (Host, Review) {
    let host = Host::new();
    let agent = host.start(Asking::new()).await;
    let mut turn = agent
        .send(NewTurn::new("permission").id("asks"))
        .await
        .unwrap();
    let review = permission(&mut turn).await;
    within(agent.close(Close::ForRestart)).await.unwrap();
    (host, Review::Permission(review))
}

async fn owed(agent: &Agent) -> Vec<String> {
    let owed = agent.recovery().list().await;
    owed.iter().map(|owed| owed.id().to_owned()).collect()
}

/// The id of the run that goes on with `id` first.
fn next_run(id: &str) -> String {
    let id = ExecutionId::new(id).unwrap();
    let next = Resumption::of(&id).successor().unwrap();
    next.as_str().to_owned()
}

fn finished() -> Option<ExecutionOutcome> {
    Some(ExecutionOutcome::Completed)
}

async fn end(turn: &Turn) -> Option<ExecutionOutcome> {
    within(turn.result()).await.ok()
}

fn not_owed(refused: Result<impl std::fmt::Debug, RecoveryError>) {
    let refused = refused.unwrap_err();
    assert!(matches!(refused, RecoveryError::NotOwed), "{refused:?}");
    assert_eq!(refused.applied(), Applied::No);
}

#[tokio::test]
async fn spec_embed_029_what_is_owed_is_listed_and_goes_on_once() {
    let host = cut().await;
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    let listed = agent.recovery().list().await;
    let said: Vec<_> = listed
        .iter()
        .map(|owed| (owed.id(), owed.sent_by(), owed.may_have_begun()))
        .collect();
    assert_eq!(said, [("cut", "owner", true), ("behind", "owner", false)]);

    let other = agent.acting_as(Actor::new("other", "test").unwrap());
    let mut turn = within(other.recovery().resume("cut")).await.unwrap();
    assert_eq!(turn.id(), "cut");
    assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
    working(&mut turn).await;
    not_owed(within(agent.recovery().resume("cut")).await);
    not_owed(within(agent.recovery().decline("cut")).await);
    assert_eq!(owed(&agent).await, ["behind"]);
    let audited = host
        .audit
        .naming(&["TurnResumed", "Continued", "\"other\""]);
    assert_eq!(audited, 1);

    let behind = within(agent.recovery().resume("behind")).await.unwrap();
    assert_eq!(agent.queue().list().await, ["behind"]);
    let state = agent.state();
    let unfinished = state.unfinished().iter();
    let unfinished: Vec<_> = unfinished.map(|one| (one.id(), one.stage())).collect();
    assert_eq!(unfinished, [("cut", Stage::Runs), ("behind", Stage::Waits)]);
    assert_eq!(within(turn.stop()).await, Ok(Stopped::Cut));
    assert_eq!(end(&behind).await, finished());
    assert!(owed(&agent).await.is_empty());
}

#[tokio::test]
async fn spec_embed_029_of_two_that_resume_one_does_it() {
    let host = cut().await;
    let agent = host.start(stand_in([])).await;
    let recovery = agent.recovery();
    let both = within(async { tokio::join!(recovery.resume("cut"), recovery.resume("cut")) });
    let (first, second) = both.await;
    assert_eq!(end(&first.unwrap()).await, finished());
    not_owed(second);
    assert_eq!(host.audit.naming(&["TurnResumed", "Continued"]), 1);
}

#[tokio::test]
async fn spec_embed_029_of_a_resume_and_a_decline_one_does_it() {
    for resume_first in [true, false] {
        let host = cut().await;
        let agent = host.start(stand_in([])).await;
        let recovery = agent.recovery();
        let (resumed, declined) = if resume_first {
            within(async { tokio::join!(recovery.resume("cut"), recovery.decline("cut")) }).await
        } else {
            let decline = async { tokio::join!(recovery.decline("cut"), recovery.resume("cut")) };
            let (declined, resumed) = within(decline).await;
            (resumed, declined)
        };
        assert_ne!(
            resumed.is_ok(),
            declined.is_ok(),
            "{resumed:?} {declined:?}"
        );
        assert_eq!(owed(&agent).await, ["behind"]);
        match resumed {
            Ok(turn) => assert_eq!(end(&turn).await, finished()),
            Err(error) => assert!(matches!(error, RecoveryError::NotOwed), "{error:?}"),
        }
    }
}

/// Poll `call` `count` times and leave it. `None` when it ended first.
async fn leave_after(count: usize, call: impl Future) -> Option<()> {
    let mut call = pin!(call);
    for _ in 0..count {
        let ended = poll_fn(|context| Poll::Ready(call.as_mut().poll(context).is_ready()));
        if ended.await {
            return None;
        }
        tokio::task::yield_now().await;
    }
    Some(())
}

#[tokio::test]
async fn spec_embed_029_a_call_whose_caller_leaves_is_finished() {
    let mut count = 0;
    loop {
        count += 1;
        let host = cut().await;
        let agent = host.start(stand_in([])).await;
        host.storage.pausing.store(true, Ordering::SeqCst);
        let left = leave_after(count, agent.recovery().resume("cut")).await;
        within(async {
            while owed(&agent).await != ["behind"] {
                tokio::task::yield_now().await;
            }
        })
        .await;
        let turn = within(agent.turn("cut")).await.unwrap();
        assert_eq!(end(&turn).await, finished(), "left after {count}");
        assert_eq!(host.audit.naming(&["TurnResumed", "Continued"]), 1);

        let _ = leave_after(count, agent.recovery().decline("behind")).await;
        within(async {
            while !owed(&agent).await.is_empty() {
                tokio::task::yield_now().await;
                if count == 1 {
                    within(agent.recovery().decline("behind")).await.unwrap();
                }
            }
        })
        .await;
        if left.is_none() {
            return;
        }
    }
}

#[tokio::test]
async fn spec_embed_029_a_declined_message_never_goes_on() {
    let host = cut().await;
    let agent = host.open(stand_in([])).await;
    within(agent.recovery().decline("cut")).await.unwrap();
    within(agent.recovery().decline("cut")).await.unwrap();
    not_owed(within(agent.recovery().resume("cut")).await);
    assert_eq!(host.audit.naming(&["TurnResumed", "Declined"]), 1);
    within(agent.close(Close::Now)).await.unwrap();
    within(agent.recovery().decline("behind")).await.unwrap();
    assert!(owed(&agent).await.is_empty());
    let turn = within(agent.turn("cut")).await.unwrap();
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
    for unknown in ["never", ""] {
        not_owed(within(agent.recovery().decline(unknown)).await);
        not_owed(within(agent.recovery().resume(unknown)).await);
    }
}

#[tokio::test]
async fn spec_embed_029_a_message_goes_on_when_the_agent_starts() {
    let host = cut().await;
    let agent = host.open(stand_in([])).await;
    let turn = within(agent.recovery().resume("cut")).await.unwrap();
    assert_eq!(agent.queue().list().await, ["cut"]);
    within(agent.start()).await.unwrap();
    assert_eq!(end(&turn).await, finished());
}

#[tokio::test]
async fn spec_embed_029_a_closed_agent_goes_on_with_nothing() {
    let host = cut().await;
    let agent = host.start(stand_in([])).await;
    let turn = within(agent.turn("cut")).await.unwrap();
    within(agent.close(Close::Now)).await.unwrap();
    let refused = within(agent.recovery().resume("cut")).await.unwrap_err();
    assert!(matches!(refused, RecoveryError::Closed), "{refused:?}");
    assert_eq!(within(turn.stop()).await, Err(StopError::Closed));
    assert_eq!(owed(&agent).await, ["cut", "behind"]);
}

#[tokio::test]
async fn spec_embed_029_a_message_goes_on_only_with_the_mode_that_is_asked_for() {
    let (host, _) = asked_and_cut().await;
    let agent = host.start(Asking::new()).await;
    let other = Resume::new("asks").approval_mode(ApprovalMode::Full);
    let refused = within(agent.recovery().resume(other)).await.unwrap_err();
    assert!(
        matches!(refused, RecoveryError::Refused(InputRefusal::AccessChanged)),
        "{refused:?}"
    );
    assert_eq!(owed(&agent).await, ["asks"]);
    let same = Resume::new("asks").approval_mode(ApprovalMode::Ask);
    within(agent.recovery().resume(same)).await.unwrap();
}

#[tokio::test]
async fn spec_embed_029_a_message_that_is_cut_too_often_ends() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    working(&mut named(&agent, "often").await).await;
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop(agent);
    for _ in 0..Resumption::MAX_RESUMES {
        let agent = host.start(stand_in([Conduct::Stalls])).await;
        let mut turn = within(agent.recovery().resume("often")).await.unwrap();
        assert_eq!(turn.id(), "often");
        assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
        working(&mut turn).await;
        within(agent.close(Close::ForRestart)).await.unwrap();
        let cut = within(turn.result()).await.unwrap_err();
        assert!(cut.owed());
    }
    let agent = host.start(stand_in([])).await;
    assert_eq!(owed(&agent).await, ["often"]);
    let ended = within(agent.recovery().resume("often")).await.unwrap_err();
    assert!(matches!(ended, RecoveryError::Exhausted), "{ended:?}");
    assert!(owed(&agent).await.is_empty());
    not_owed(within(agent.recovery().resume("often")).await);
}

#[tokio::test]
async fn spec_embed_033_a_message_that_is_held_back_can_be_stopped() {
    let host = Host::new();
    let agent = host.start(stand_in([Conduct::Dies])).await;
    let lost = within(named(&agent, "cut").await.result()).await;
    assert!(lost.unwrap_err().owed());
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop(agent);
    let agent = host.start(stand_in([])).await;
    assert_eq!(owed(&agent).await, ["cut"]);
    assert_eq!(end(&named(&agent, "later").await).await, finished());
    assert!(owed(&agent).await.is_empty());
    let held = within(agent.recovery().resume("cut")).await.unwrap_err();
    assert!(matches!(held, RecoveryError::HeldBack), "{held:?}");
    assert_eq!(held.applied(), Applied::No);
    let turn = within(agent.turn("cut")).await.unwrap();
    assert!(within(turn.result()).await.unwrap_err().owed());
    assert_eq!(within(turn.stop()).await, Ok(Stopped::Withdrawn));
    not_owed(within(agent.recovery().resume("cut")).await);
}

#[tokio::test]
async fn spec_embed_029_a_resume_without_a_record_says_so_and_goes_on() {
    let host = cut().await;
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    host.audit.refusing_named("TurnResumed");
    let unrecorded = within(agent.recovery().resume("cut")).await.unwrap_err();
    assert_eq!(unrecorded.applied(), Applied::Unknown);
    let RecoveryError::Unrecorded {
        turn: Some(mut turn),
        missing: EvidenceFault::Audit,
    } = unrecorded
    else {
        panic!("{unrecorded:?}");
    };
    assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
    working(&mut turn).await;
}

#[tokio::test]
async fn spec_embed_025_a_message_is_found_by_its_id_and_by_that_of_a_run() {
    let host = cut().await;
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    assert!(agent.turn("never").await.is_none());
    assert!(agent.turn("").await.is_none());
    let mut before = within(agent.turn("cut")).await.unwrap();
    assert_eq!(read(&mut before).await, [TurnEvent::Skipped]);
    let owed = within(before.result()).await.unwrap_err();
    assert_eq!((owed.why(), owed.owed()), (&TurnFault::Closed, true));

    let mut resumed = within(agent.recovery().resume("cut")).await.unwrap();
    assert_eq!(within(resumed.next()).await, Some(TurnEvent::Skipped));
    working(&mut resumed).await;
    let run = next_run("cut");
    for id in ["cut", &run] {
        let mut found = within(agent.turn(id)).await.unwrap();
        assert_eq!(found.id(), "cut");
        assert_eq!(within(found.next()).await, Some(TurnEvent::Skipped));
    }
    let owed = within(before.result()).await.unwrap_err();
    assert!(owed.owed(), "a turn never changes its answer");
    assert_eq!(within(before.stop()).await, Ok(Stopped::Cut));
    let ended = within(resumed.result()).await;
    assert_eq!(ended, Ok(ExecutionOutcome::Cancelled));
    let refused = agent.send(NewTurn::new("mine").id(run)).await.unwrap_err();
    assert!(
        matches!(refused, SendError::Refused(InputRefusal::Invalid(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn spec_embed_025_a_message_sent_again_is_read_in_its_next_run() {
    let host = cut().await;
    let agent = host.start(stand_in([Conduct::Stalls])).await;
    within(agent.recovery().resume("cut")).await.unwrap();
    let mut again = named(&agent, "cut").await;
    assert_eq!(within(again.next()).await, Some(TurnEvent::Skipped));
    assert_eq!(agent.state().unfinished().len(), 1);
    assert_eq!(within(again.stop()).await, Ok(Stopped::Cut));
}

#[tokio::test]
async fn spec_embed_025_a_stop_that_is_refused_as_the_turn_ends_says_ended() {
    let host = Host::new();
    let agent = host
        .start(Asking::new().stopping(Stopping::EndsFirst))
        .await;
    let mut turn = named(&agent, "ends").await;
    permission(&mut turn).await;
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
}

#[tokio::test]
async fn spec_embed_025_the_queue_and_the_reviews_name_messages() {
    let (host, _) = asked_and_cut().await;
    let agent = host.start(Asking::new().stopping(Stopping::Agrees)).await;
    let mut turn = within(agent.recovery().resume("asks")).await.unwrap();
    assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
    let review = permission(&mut turn).await;
    assert_eq!(review.turn_id(), "asks");
    let listed = agent.reviews().list().unwrap();
    let [Review::Permission(listed)] = listed.as_slice() else {
        panic!("{listed:?}");
    };
    assert_eq!((listed.turn_id(), listed.id()), ("asks", review.id()));

    let host = cut().await;
    let agent = host.open(stand_in([])).await;
    within(agent.recovery().resume("cut")).await.unwrap();
    within(agent.recovery().resume("behind")).await.unwrap();
    let queue = agent.queue();
    assert_eq!(queue.list().await, ["cut", "behind"]);
    within(queue.reorder(["behind", "cut"])).await.unwrap();
    assert_eq!(queue.list().await, ["behind", "cut"]);
    within(queue.remove("behind")).await.unwrap();
    assert_eq!(queue.list().await, ["cut"]);
    not_owed(within(agent.recovery().resume("behind")).await);
}

#[tokio::test]
async fn spec_embed_034_an_answer_to_an_earlier_run_finds_nothing() {
    let (host, before) = asked_and_cut().await;
    let agent = host.start(Asking::new()).await;
    let mut turn = within(agent.recovery().resume("asks")).await.unwrap();
    assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
    let now = permission(&mut turn).await;
    let Review::Permission(before) = before else {
        panic!("{before:?}");
    };
    assert_ne!(before.id(), now.id());
    assert_ne!(before.id().to_string(), now.id().to_string());
    let reviews = agent.reviews();
    for late in [
        within(reviews.allow_once(&before)).await,
        within(reviews.withdraw(&before, "late")).await,
    ] {
        assert_eq!(late, Err(ReviewError::NotWaiting));
    }
    assert_eq!(reviews.list().unwrap().len(), 1);
    within(reviews.deny(&now)).await.unwrap();
    assert_eq!(read(&mut turn).await, [text("no")]);
}

#[tokio::test]
async fn spec_embed_032_a_result_is_ok_only_when_the_message_is_over() {
    let (host, _) = asked_and_cut().await;
    for how in [Close::ForRestart, Close::Now] {
        let agent = host.start(Asking::new()).await;
        let mut turn = within(agent.recovery().resume("asks")).await.unwrap();
        assert_eq!(within(turn.next()).await, Some(TurnEvent::Skipped));
        permission(&mut turn).await;
        within(agent.close(how)).await.unwrap();
        let ended = within(turn.result()).await;
        if how == Close::ForRestart {
            let cut = ended.unwrap_err();
            assert_eq!((cut.why(), cut.owed()), (&TurnFault::Closed, true));
        } else {
            assert_eq!(ended, Ok(ExecutionOutcome::Cancelled));
        }
    }
    let agent = host.start(Asking::new()).await;
    assert!(owed(&agent).await.is_empty());
    let turn = within(agent.turn("asks")).await.unwrap();
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
}

#[tokio::test]
async fn spec_embed_033_a_message_that_waited_and_is_held_back_can_be_stopped() {
    let host = Host::new();
    let agent = host.open(stand_in([Conduct::Dies])).await;
    let first = named(&agent, "first").await;
    let behind = named(&agent, "behind").await;
    within(agent.start()).await.unwrap();
    assert!(within(first.result()).await.is_err());
    assert!(within(behind.result()).await.unwrap_err().owed());
    within(agent.close(Close::ForRestart)).await.unwrap();
    drop(agent);
    let agent = host.start(stand_in([])).await;
    assert_eq!(end(&named(&agent, "later").await).await, finished());
    assert!(owed(&agent).await.is_empty());
    let turn = within(agent.turn("behind")).await.unwrap();
    let before = host.storage.saves();
    assert_eq!(within(turn.stop()).await, Ok(Stopped::Withdrawn));
    assert!(host.storage.saves() > before);
    assert_eq!(host.audit.naming(&["TurnResumed", "Declined"]), 1);
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
    let now = within(agent.turn("behind")).await.unwrap();
    assert!(!within(now.result()).await.is_err_and(|error| error.owed()));
    not_owed(within(agent.recovery().resume("behind")).await);
    within(agent.recovery().decline("behind")).await.unwrap();
}

#[tokio::test]
async fn spec_embed_029_what_waited_is_settled_wherever_the_process_ends() {
    for how in [Close::ForRestart, Close::Now] {
        let host = Host::new();
        let agent = host.start(stand_in([Conduct::Stalls])).await;
        working(&mut named(&agent, "runs").await).await;
        named(&agent, "waits").await;
        within(agent.close(how)).await.unwrap();
        for host in left_behind(&host, 1).await {
            let agent = host.open(stand_in([])).await;
            within(agent.recovery().settle()).await.unwrap();
            within(agent.recovery().settle()).await.unwrap();
        }
    }
}

#[tokio::test]
async fn spec_embed_033_a_stop_before_anything_is_settled_is_saved() {
    let host = Host::new();
    let agent = host.open(Asking::new()).await;
    let first = named(&agent, "limit").await;
    let behind = named(&agent, "behind").await;
    within(agent.start()).await.unwrap();
    assert!(within(first.result()).await.is_err());
    assert!(within(behind.result()).await.is_err());
    within(agent.close(Close::ForRestart)).await.unwrap();
    for left in left_behind(&host, 1).await {
        let agent = left.open(Asking::new()).await;
        let Some(turn) = agent.turn("behind").await else {
            continue;
        };
        assert_eq!(within(turn.stop()).await, Ok(Stopped::Withdrawn));
        assert_eq!(left.audit.naming(&["TurnResumed", "Declined"]), 1);
        assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
        drop(agent);
        is_over(&left, "behind").await;
    }
}

/// Every session that a process can leave which ends after one of the saves that `host`
/// kept from the save `from` on.
async fn left_behind(host: &Host, from: usize) -> Vec<Host> {
    let mut left = Vec::new();
    for count in from..=host.storage.saves() {
        let session = SessionId::new("conversation").unwrap();
        let storage: Storage = host.storage.after(session, count).await;
        left.push(Host {
            storage: Arc::new(storage),
            audit: Arc::default(),
        });
    }
    left
}

/// See that nothing goes on with `id`, and that it is over once what is known is saved.
async fn is_over(host: &Host, id: &str) {
    let agent = host.start(Asking::new()).await;
    assert!(!owed(&agent).await.contains(&id.to_owned()));
    within(agent.recovery().settle()).await.unwrap();
    assert!(!owed(&agent).await.contains(&id.to_owned()));
    let turn = within(agent.turn(id)).await.unwrap();
    assert_eq!(within(turn.stop()).await, Err(StopError::Ended));
}

#[tokio::test]
async fn spec_embed_025_a_stopped_message_is_over_wherever_the_process_ends_after() {
    let waits = |program: &Asking| program.ready(Release::Waits);
    for place in ["waits", "starts", "runs", "ignores", "owed"] {
        let host = match place {
            "owed" => asked_and_cut().await.0,
            _ => Host::new(),
        };
        let program = Asking::new().stopping(Stopping::Agrees);
        let agent = host.start(program.clone()).await;
        let id = if place == "owed" { "asks" } else { place };
        let mut first = None;
        let turn = match place {
            "owed" => within(agent.turn("asks")).await.unwrap(),
            "waits" => {
                let mut runs = agent.send("permission").await.unwrap();
                permission(&mut runs).await;
                first = Some(runs);
                named(&agent, id).await
            }
            "starts" => {
                waits(&program);
                let turn = named(&agent, id).await;
                within(program.preparing()).await;
                turn
            }
            _ => {
                let mut turn = named(&agent, id).await;
                permission(&mut turn).await;
                turn
            }
        };
        let stopped = within(turn.stop()).await;
        let cut = matches!(place, "starts" | "runs" | "ignores");
        let expected = if cut {
            Stopped::Cut
        } else {
            Stopped::Withdrawn
        };
        assert_eq!(stopped, Ok(expected), "{place}");
        let ok = host.storage.saves();
        if place == "starts" {
            program.ready(Release::Works);
        }
        if place != "ignores" {
            within(agent.close(Close::ForRestart)).await.unwrap();
        }
        drop(first);
        for (saves, left) in left_behind(&host, ok).await.iter().enumerate() {
            println!("{place}, {saves} saves after the stop");
            is_over(left, id).await;
        }
    }
}

#[tokio::test]
async fn spec_embed_029_a_resumed_message_is_never_lost_or_doubled_wherever_the_process_ends() {
    let host = cut().await;
    let before = host.storage.saves();
    let agent = host.start(stand_in([])).await;
    let turn = within(agent.recovery().resume("cut")).await.unwrap();
    assert_eq!(end(&turn).await, finished());
    within(agent.close(Close::ForRestart)).await.unwrap();
    let left = left_behind(&host, before).await;
    assert!(left.len() > 5);
    for host in left {
        let agent = host.start(stand_in([])).await;
        within(agent.recovery().settle()).await.unwrap();
        let turn = if owed(&agent).await.contains(&"cut".to_owned()) {
            within(agent.recovery().resume("cut")).await.unwrap()
        } else {
            within(agent.turn("cut")).await.unwrap()
        };
        assert_eq!(turn.id(), "cut");
        assert_eq!(end(&turn).await, finished());
        assert!(!owed(&agent).await.contains(&"cut".to_owned()));
    }
}

#[tokio::test]
async fn spec_embed_029_what_is_known_is_settled_without_a_started_agent() {
    let host = Host::new();
    let agent = host.start(stand_in([])).await;
    let turn = named(&agent, "done").await;
    assert_eq!(end(&turn).await, finished());
    within(agent.close(Close::ForRestart)).await.unwrap();
    for host in left_behind(&host, 1).await {
        let agent = host.open(stand_in([])).await;
        within(agent.recovery().settle()).await.unwrap();
        let Some(turn) = agent.turn("done").await else {
            continue;
        };
        match within(turn.result()).await {
            Ok(outcome) => assert_eq!(Some(outcome), finished()),
            Err(error) => assert!(error.owed(), "{error:?}"),
        }
        let ok = within(turn.result()).await.is_ok();
        assert_ne!(ok, owed(&agent).await == ["done"]);
        host.storage.refusing.store(true, Ordering::SeqCst);
        let _ = within(agent.recovery().settle()).await;
    }
}
