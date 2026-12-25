# The agent API others embed

## User intent

Saurav asked for nessa-sdk to be a product that other people can embed: a small,
stable public surface, used by our own server in the same way, with no Nessa
internals showing through (issue
[#2634](https://github.com/nessalabs/nessa-agent/issues/2634)). Someone with a
Rust program should start an agent, send it a message, answer its questions and
close it, in a program short enough to read in one sitting. When something
fails, the type of the error should say what to do next.

Two things were in the way when this began. `Agent` had about 55 public methods, plus a way
into the session manager behind it. And every one of them failed with the same
`AgentError`, whose 46 variants include many that the call at hand can never
return.

## The program we want to be able to write

```rust
use nessa_sdk::{AgentBuilder, Applied, Claude, Close, Review, SendError, TurnEvent};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let agent = AgentBuilder::new(Claude::at("claude-agent-acp"), ".")
        .model("claude-opus-5")
        .start()
        .await?;

    let mut turn = match agent.send("Fix the failing test").await {
        Ok(turn) => turn,
        Err(SendError::Refused(why)) => return Err(why.into()),
        Err(error) if error.applied() == Applied::No => {
            agent.send("Fix the failing test").await?
        }
        Err(error) => return Err(error.into()),
    };

    while let Some(event) = turn.next().await {
        match event {
            TurnEvent::Text(text) => print!("{text}"),
            TurnEvent::Review(Review::Permission(ask)) => {
                println!("{}", ask.title());
                agent.reviews().allow_once(&ask).await?;
            }
            TurnEvent::Skipped => eprintln!("(some output was skipped)"),
            _ => {}
        }
    }
    println!("{:?}", turn.result().await?);

    let report = agent.close(Close::WhenIdle).await?;
    println!("released: {}", report.released());
    Ok(())
}
```

Its defaults: sessions are kept in memory, the clock is the system clock, access
asks about every write, and **there is no audit trail**: the default sink accepts
every record and keeps none. The `audit` method on the builder and the guide both
say so first. Each default has a builder method. A host such as nessa-server sets all of them.

## Observations and assumptions

- The state machine that runs an agent (`lifecycle.rs`, `scheduling.rs`,
  `resumption.rs`) is right and stays the only one. This plan changes how it is
  reached and adds one state, `Draining`, for a close that waits.
- Production already uses one `Agent` per opening and builds a new one after a
  close, so a closed agent can stay closed.
- nessa-conversation does its own work between opening an agent and starting its
  program: it issues a lease through the session and checks a switch
  (`service/creating/open.rs`). It also takes messages while the program starts. So opening
  and starting are two calls, and `builder.start()` is only their short form.
- A turn's failure is saved in the session, so its type belongs beside the ports
  and not in the engine.
- The session store keeps its own copy of the error shape
  (`session_storage/snapshot/errors.rs`). That saved form does not change here;
  the store translates it.
- Every save is reconciled before the same id is looked up again. The
  [send page](../../../docs/state/services/sdk/agent-send.md) depends on this.

## Requirements

- **EMBED-001** [model]: In the model of every order of sends, closes, program deaths and failed cleanups, a waiting close cuts nothing and takes nothing new, a cutting close is the only thing that cuts a turn, the first cause stays, and a close says released only when the program is gone and the close is saved.
  Model rules: sdk-agent-handles#ClosedHoldsNoWork, sdk-agent-handles#DrainingTakesNothingNew, sdk-agent-handles#OnlyAnAskedCloseCuts, sdk-agent-handles#FirstCauseStays, sdk-agent-handles#ReleasedIsTrue, sdk-agent-handles#CloseCanFinish
- **EMBED-002** [model]: In the model of every start and every moment a caller may leave, start answers with a usable agent or with one its caller can still close, and dropping handles never cuts a turn or leaves an agent nobody can end.
  Model rules: sdk-agent-start-and-drop#OkMeansUsable, sdk-agent-start-and-drop#FailedStartSaysWhatIsLeft, sdk-agent-start-and-drop#FailedStartCanBeEnded, sdk-agent-start-and-drop#ClosedLeavesNothing, sdk-agent-start-and-drop#WorkKeepsTheAgent, sdk-agent-start-and-drop#LeavingCutsNothing, sdk-agent-start-and-drop#StartCanAnswer, sdk-agent-start-and-drop#LeftAgentCanGo
- **EMBED-003** [model]: In the model of one message through lost saves, a silent agent, closes and restarts, the agent is given the words at most once unless recovery resumes a turn that was cut, and an answer of "nothing happened" is true for good.
  Model rules: sdk-agent-send#GivenOnce, sdk-agent-send#NoMeansNever, sdk-agent-send#OkMeansKept, sdk-agent-send#TakenIsSaved
- **EMBED-004** [model]: In the model of a slow, late or repeated reader, a turn's events never miss one silently, never end early, and never hide the result.
  Model rules: sdk-turn-events#GapIsTold, sdk-turn-events#GivenInOrder, sdk-turn-events#EndsOnlySettled, sdk-turn-events#LastIsGiven, sdk-turn-events#ResultNeedsSettlement, sdk-turn-events#ReaderCanFinish, sdk-turn-events#ResultCanBeRead
- **EMBED-005**: Every operation of a handle fails with a type of its own. It names the first failure as the reason and lists what failed after it, at most 32 sentences long, and nothing decides from that list. Every error the engine has today gets a name in each type, and a new one doesn't compile until it has.
  Required scenarios: every-failure-has-a-name-in-each-operation, usage-limit-keeps-what-lifts-it, first-failure-is-the-reason-and-the-rest-follow, a-known-outcome-is-kept, start-says-whether-the-program-may-still-run, review-says-whether-it-still-waits, close-says-what-is-left, aftermath-is-bounded, a-broken-turn-says-what-broke, a-missing-record-is-named, send-says-how-the-agent-stopped, a-turn-that-was-never-given-did-not-start, a-message-sent-during-a-recovery-is-told-to-wait, an-agent-that-cannot-recover-asks-for-a-close, a-turn-behind-a-failed-one-was-not-closed, a-message-whose-record-was-refused-was-stopped-and-not-closed, a-message-says-how-its-last-turn-ended
- **EMBED-006**: `applied()` is `No` only when the agent was not given the message and never will be, read from the message's own saved turns. Without a saved record, or with one that contradicts itself, it is `Unknown`.
  Required scenarios: send-says-whether-the-message-may-be-there, turn-reads-applied-from-the-record, a-turn-owed-after-a-restart-says-so, what-cannot-be-sent-is-refused-unsent, an-unsaved-message-is-not-sent, a-waiting-message-that-was-closed-never-went, a-message-and-its-successor-are-one, a-record-that-contradicts-itself-is-unknown, a-steer-the-agent-did-not-take-and-a-person-stopped-was-not-applied, an-unsaved-step-is-never-a-no, a-message-stopped-before-it-ran-at-once-was-not-applied, a-turn-whose-end-was-not-saved-is-owed, a-turn-answers-the-same-without-its-agent, a-save-that-may-have-landed-is-unknown, nothing-follows-a-no-when-steps-are-lost
- **EMBED-007**: A close that waits takes no new message and no change of setting, lets every message already taken end by itself with its reviews still answerable, and then closes once, for the first caller. A close that cuts takes over at once, and everyone waiting is answered by it. A message that fails ends the ones behind it and the close goes on. The agent takes no work again until every caller of the close has its answer. A wait that only a new start could end does not keep an agent that nobody holds.
  Required scenarios: a-waiting-close-takes-nothing-new-and-lets-the-taken-messages-finish, an-idle-agent-closes-at-once, a-review-can-be-answered-while-a-close-waits, a-message-sent-again-is-answered-while-a-close-waits, a-waiting-close-goes-on-without-its-caller, a-cutting-close-takes-over-a-waiting-one, two-waiting-closes-are-one-close-by-the-first-caller, a-waiting-close-joins-a-close-that-already-began, a-waiting-close-goes-on-when-the-program-dies-and-leaves-the-queue-owed, a-waiting-close-says-what-is-left-and-the-next-close-retries-it, a-message-queued-before-the-start-holds-a-waiting-close-until-it-ran, a-waiting-close-keeps-no-agent-that-nobody-can-start, a-waiting-close-starts-no-direct-or-owed-turn, an-agent-stays-closed-until-every-caller-of-the-close-is-done
- **EMBED-009**: A `Turn` gives the events of its own turn, each once and in order, from before the message was taken. A reader that falls behind loses the oldest ones and is told so, and the result is given all the same. A dropped `Turn` stops nothing, and sending the same message again gives another `Turn` of the same turn.
  Required scenarios: every-update-has-its-event, a-review-that-ends-by-itself-is-told-as-closed, a-tool-refused-unasked-is-told-once, turns-are-read-apart, a-message-sent-again-joins-its-turn, a-dropped-turn-goes-on, a-feed-holds-only-its-own-turn, a-slow-reader-loses-the-oldest-and-is-told-once, large-events-are-counted-and-the-last-is-kept, dropped-feeds-are-forgotten, an-event-that-was-not-saved-is-told-to-its-turn, a-message-sent-again-joins-under-other-limits, a-message-that-went-on-under-another-id-says-skipped, the-limits-are-the-documented-ones, a-turn-says-that-an-unsaved-event-is-missing
- **EMBED-010**: An agent that was closed through a handle takes nothing again, whichever handle asks and even when the close failed. Closing it again only retries what is left.
  Required scenarios: a-closed-agent-stays-closed, a-start-after-a-close-says-closed
- **EMBED-016**: A program outside our workspace starts an agent from a program and a folder, and names its model by the model's own id, also one that this version has never heard of. It needs no type of nessa-types. A wrong setting is refused by name before anything runs.
  Required scenarios: a-builder-needs-no-more-than-a-program-and-a-folder, a-wrong-setting-is-named-before-anything-runs, an-access-the-model-does-not-offer-is-refused, a-program-is-looked-up-by-name, an-agent-says-what-a-program-of-its-own-needs, a-model-known-by-name-can-be-bound, an-agent-has-as-long-to-start-as-in-the-gateway
- **EMBED-017**: A steered message the agent did not take waits like a queued one. If the host stops or its process dies while it waits, recovery sends it after the restart, once. If a person closes the conversation, or a later message ran after it was sent, it is not sent and only its ending is written down. A later message that never ran changes nothing.
  Required scenarios: a-steer-the-agent-did-not-take-is-owed-when-the-host-stops, a-steer-waiting-when-the-host-stops-is-sent-after-the-restart, a-steer-waiting-when-the-process-dies-is-sent-after-the-restart, a-steer-waiting-when-a-person-closes-is-not-sent-again, a-steer-the-queue-took-in-is-sent-whatever-its-receipt-says, a-steer-the-queue-never-took-in-is-not-sent-again, a-waiting-steer-a-later-message-went-past-is-not-sent-again, a-waiting-steer-is-not-owed-once-a-later-message-ran, a-waiting-steer-stays-owed-when-a-later-message-never-ran, a-waiting-steer-left-behind-is-owed-only-its-ending, a-steer-left-behind-while-it-was-live-stays-left-behind, a-waiting-steer-left-behind-by-a-later-message-is-only-ended, a-closed-message-with-no-resumes-left-is-only-ended, a-steer-whose-stop-was-prepared-when-the-process-died-is-sent, a-steer-a-person-had-closed-when-the-process-died-is-only-ended, a-message-stopped-behind-a-failure-is-owed-its-ending-when-not-sent, a-message-stopped-behind-a-failure-and-left-behind-is-ended
- **EMBED-018**: A turn the agent finished, and nothing here had stopped, is never run again. If the process dies before its result and ending are saved, recovery saves them before it looks at stops, permissions or the provider, its watcher is told how it ended, and a stop of it answers that it was over. A decision saved earlier about a turn still loads.
  Required scenarios: a-turn-the-agent-finished-before-the-process-died-is-not-run-again, a-finished-turn-whose-ending-was-not-saved-is-settled-by-the-next-start, a-finished-turn-without-its-ending-is-owed-only-that, a-finished-thread-turn-reports-that-it-finished-after-the-restart, a-finished-turn-is-reported-though-its-ending-saved-only-later, a-stop-of-a-finished-turn-after-the-restart-says-it-was-over, finished-turns-are-settled-without-a-decision-about-them, a-finished-turn-is-settled-though-its-agent-cannot-attach, a-turn-that-finished-as-a-stop-reached-it-is-settled-by-the-next-start, a-finished-last-resume-is-not-told-as-interrupted, an-agent-that-gave-two-endings-is-settled-as-a-protocol-failure, a-declined-turn-the-agent-had-failed-still-loads, a-finished-turn-that-was-once-run-again-still-loads
- **EMBED-019**: A message the host stopped before the agent was given its words, in that try or an earlier one, which nothing will send any more because a newer message or a usage limit left it behind, is named as left unsent, and the chat's view marks it not sent. A stop that comes after that is saved like any other, and then it is not named so any more. One that is still owed, that anybody stopped or decided about while it was, that shows an error, or that may have reached the agent is never named so.
  Required scenarios: a-message-the-host-stopped-in-the-queue-was-left-unsent, a-message-somebody-decided-about-was-not-left-unsent, a-message-a-person-stopped-or-the-agent-may-have-was-not-left-unsent, a-message-an-earlier-try-gave-was-not-left-unsent, the-history-names-the-messages-that-were-never-sent, a-message-sent-after-a-restart-is-no-longer-unsent, a-waiting-message-a-person-then-declined-is-not-unsent, a-stop-after-a-message-was-left-behind-is-saved, a-message-held-back-by-a-usage-limit-is-marked-not-sent, a-message-nothing-will-send-is-marked-not-sent, a-message-a-person-stopped-or-that-ran-is-not-marked-not-sent
- **EMBED-021**: A session has one agent at a time. Messages sent before the start wait for it, and a second start joins the first. A start that fails says why, and hands the agent back when its program may still run; otherwise nothing is left, and a new agent can be built on the same session.
  Required scenarios: messages-wait-for-a-start-and-starts-join, a-failed-start-is-told-and-a-new-agent-tries-again, a-start-that-leaves-a-program-gives-the-agent-back, a-session-has-one-agent, a-released-session-opens-again-at-once, a-failed-start-does-not-wait-for-a-waiting-close
- **EMBED-022**: A review takes one of the answers it offers, once. An answer it does not offer leaves it waiting, and a close that cuts ends the wait. An answer says whether it may have been taken when it fails.
  Required scenarios: a-permission-is-answered-once, an-answer-that-is-not-offered-leaves-the-review, a-question-is-answered-or-declined, a-close-ends-the-wait, once-is-only-this-request, an-option-of-another-review-is-refused, once-never-picks-an-answer-that-lasts, a-closed-agent-takes-no-answer-to-a-question, a-permission-is-withdrawn-with-a-reason
- **EMBED-023**: Stopping a turn ends that turn and no other, whether it waits, left the queue or runs, and records who stopped it. One that the agent does not have yet is never given to it, and a stopped turn is not owed after a close. A stop of a turn that has ended says so, and one that a close beat or that the agent cannot carry out changes nothing.
  Required scenarios: a-stop-says-whether-it-may-have-reached-the-turn, a-running-turn-is-stopped-and-the-next-goes-on, a-waiting-turn-is-stopped-and-never-given, a-turn-that-left-the-queue-is-stopped, only-the-named-turn-is-stopped, a-turn-that-a-close-cuts-first-stays-owed, a-stop-that-the-agent-took-is-not-owed-after-a-close, a-stop-the-agent-may-not-have-got-says-so, a-stop-reaches-the-agent-while-another-message-is-saved, a-turn-that-is-just-ending-has-ended, a-failure-after-a-stop-is-not-a-stop-of-the-others, an-agent-that-cannot-stop-one-turn-says-so, a-turn-without-an-agent-is-not-stopped, a-stop-without-a-record-says-so, a-turn-whose-agent-dies-after-a-stop-is-not-owed, a-refused-stop-leaves-the-turn-owed-after-a-close, a-turn-stopped-before-its-hooks-runs-none, a-refused-stop-leaves-another-one-standing, a-stopped-turn-is-not-owed-when-its-save-panics, a-turn-stopped-right-before-the-agent-takes-it-leaves-the-others
- **EMBED-024**: The queue lists the turns that wait in the order they will run. A new order names each of them once, and a turn taken out never runs. A change that no longer fits changes nothing.
  Required scenarios: a-change-of-the-queue-says-whether-it-was-made, what-waits-is-listed-put-in-order-and-taken-out, a-change-that-does-not-fit-changes-nothing
- **EMBED-008**: Dropping the last `Agent` returns at once, from anywhere, lets taken work finish, declines the reviews nobody can answer any more, and then closes the agent. A review that has no answer for no is ended with the reason that nobody is left. A message to an agent that never started stays owed. A view made with `reviews()`, `queue()`, `settings()` or `acting_as()` counts as an `Agent`; a `Turn` does not.
  Required scenarios: a-dropped-agent-ends-what-it-took-and-closes, a-review-that-comes-after-the-drop-is-declined, a-review-is-declined-only-once-it-is-kept, an-agent-that-is-dropped-idle-is-closed, a-message-to-an-agent-that-is-dropped-unstarted-stays-owed, a-start-nobody-waits-for-ends, a-program-that-is-not-released-keeps-the-session, a-view-holds-the-agent-and-a-turn-does-not, an-agent-can-be-dropped-outside-its-runtime, a-close-that-failed-is-tried-again-by-the-drop
- **EMBED-026**: `reviews().list()` never fails because a turn begins or ends while it reads. It fails only when the records cannot be read. It names a review once people were told of it: before that it is still being saved, or a hook or a rule decides about it.
  Required scenarios: a-list-does-not-fail-when-the-turn-changes, a-list-never-fails-while-turns-come-and-go, a-review-is-listed-once-it-takes-an-answer, a-review-that-a-hook-refuses-is-never-listed, a-review-is-listed-once-no-rule-answers-it
- **EMBED-028**: What is asked through a handle is recorded with who asked, also through `acting_as`. A change of model, access or effort says from when it holds, the next turn or already the answers that follow in the running one. It is refused with `Busy` while a message waits. When it fails before the agent took it, the old setting still holds and is what `settings()` reads. A session keeps its model, whatever the next agent is opened with, and once any setting was changed it keeps all of them as they were then. A kept model of another agent program is refused.
  Required scenarios: what-is-asked-is-recorded-as-theirs, a-changed-setting-is-recorded-and-stays, one-change-keeps-every-setting, a-session-keeps-a-model-only-of-the-same-program, the-mode-of-the-builder-stands-in-no-models-way, a-change-during-a-turn-says-from-when-it-holds, nothing-is-changed-while-a-message-waits, a-refused-setting-leaves-the-old-one, a-setting-the-program-failed-on-is-unknown, a-setting-that-cannot-be-recorded-is-not-sent, a-setting-that-is-not-saved-is-unknown, a-setting-needs-a-program-that-runs, a-setting-is-not-changed-after-a-failure, only-a-value-the-agent-takes-is-set, a-change-goes-on-without-its-caller, a-setting-is-not-changed-while-the-program-starts
- **EMBED-030**: `state()` is one reading: it never puts together the phase of one moment and the work of another. It names every message that was taken and has not ended, also one between the queue and the agent, and it says that the program may still run until a close has released it. It names the run of a message that the session's records name, says why a start failed until the agent goes, and which record of a start is missing.
  Required scenarios: a-start-and-a-close-are-told-apart, each-step-of-a-turn-is-told, a-close-that-waits-is-a-close, a-failure-says-what-is-left, a-message-is-in-the-reading-until-its-result-is-there, what-an-agent-is-and-can-do, a-start-that-failed-says-why, a-host-reads-the-session-an-agent-works-on
- **EMBED-031**: A caller that drops `open()` halfway can open the session again as soon as the first try has let go of it, and until then is told that it is open somewhere else.
  Required scenarios: an-open-can-be-dropped-at-every-step
- **EMBED-025**: Every id of a message that a handle gives out is the id it was sent under, also in a review, the queue and `state()`. `agent.turn(id)` gives a `Turn` for any message the session knows, by that id or by the id of one of its runs. It follows the newest run and says `Skipped` first when it joined late. Its `stop()` acts on the message: it stops the newest run, waits while an ending is being saved, declines the message when that is owed, and says `Ended` only when the message is over for good. Ok means that the stop is saved and that the message never runs again, also after a crash.
  Model rules: sdk-turn-goes-on#OkMeansNeverAgain, sdk-turn-goes-on#EndedMeansOver, sdk-turn-goes-on#NoMeansUntouched, sdk-turn-goes-on#LateIsTold, sdk-turn-goes-on#StopCanAnswer
  Required scenarios: a-message-is-found-by-its-id-and-by-that-of-a-run, a-message-sent-again-is-read-in-its-next-run, a-stop-that-is-refused-as-the-turn-ends-says-ended, the-queue-and-the-reviews-name-messages, a-stop-during-a-failure-that-would-go-on-ends-the-message, a-stopped-message-is-over-wherever-the-process-ends-after
- **EMBED-027**: A steered message joins the running turn, or waits first in the queue when nothing runs, the turn is somebody else's or is ending, or the agent cannot take it in. The answer says which. A joined one answers with the `Turn` it joined, and its own id finds that turn later. An error says whether the agent may have the message.
  Required scenarios: a-steer-says-whether-the-agent-may-have-it, a-steer-joins-the-turn-that-runs, a-steer-waits-first-when-it-cannot-join, a-steer-never-joins-the-turn-of-somebody-else, a-steer-that-failed-says-whether-the-agent-may-have-it, a-steer-that-a-close-meets-before-the-agent-has-it-is-cut-off, a-host-checks-a-steer-after-it-was-saved, a-message-carries-files-and-the-mode-it-was-written-for
- **EMBED-029**: `recovery().list()` names each message that is owed and not held back, once, in the order it was sent. Of two calls that resume the same one, one does it and the other says `NotOwed`. A resume is finished when its caller goes away, and leaves one next run and one record of it. Calls that decline the same one at once share one answer.
  Required scenarios: a-failed-recovery-says-whether-the-message-is-as-it-was, what-is-owed-is-listed-and-goes-on-once, of-two-that-resume-one-does-it, of-a-resume-and-a-decline-one-does-it, a-call-whose-caller-leaves-is-finished, a-declined-message-never-goes-on, a-message-goes-on-when-the-agent-starts, a-closed-agent-goes-on-with-nothing, a-message-goes-on-only-with-the-mode-that-is-asked-for, a-message-that-is-cut-too-often-ends, a-resume-without-a-record-says-so-and-goes-on, a-resumed-message-is-never-lost-or-doubled-wherever-the-process-ends, what-is-known-is-settled-without-a-started-agent, what-waited-is-settled-wherever-the-process-ends
- **EMBED-032**: A result is `Ok` only when its message is over for good. A turn that a close for a restart cut ends as `TurnError::Closed` with `owed()` true.
  Model rules: sdk-turn-goes-on#OverIsFinal, sdk-turn-goes-on#OwedIsTrue
  Required scenarios: a-result-is-ok-only-when-the-message-is-over
- **EMBED-033**: Where a message is has one answer, for every order in which its saves can have landed: it waits, runs, settles, is owed, or is over. A message with a result and no ending that no process holds is judged by its result and its saved stop. Being held back by a later message never makes it over. A message that waited behind a usage limit when the process died is held, and one whose start failed before it was dispatched gets its ending.
  Required scenarios: a-message-that-is-held-back-can-be-stopped, a-message-that-waited-and-is-held-back-can-be-stopped, a-stop-before-anything-is-settled-is-saved, what-waited-behind-a-limit-when-the-process-died-is-held, a-start-that-failed-gets-its-ending
- **EMBED-034**: An answer reaches only the review it was given for. After a restart, one that names a review of the earlier run says `NotWaiting`, also when the agent program gave the new review the same number.
  Required scenarios: an-answer-to-an-earlier-run-finds-nothing

- **EMBED-035**: What a host that serves many people names itself is kept. Its own request id is on every record of what was asked under it, a message that it built goes to the agent as it is, and an answer is recorded with why the host gave it. The host reads which run of a message the session's records mean, whether a running turn can be stopped, and which reviews wait that nobody was told of yet.
  Required scenarios: a-host-names-its-own-requests, a-host-sees-a-review-before-people-are-told
- **EMBED-036**: A host can make something ready before the program starts. `start_after(ready)` puts the agent in `Starting` at once, so messages are taken and a second start joins, and the program starts when `ready` has ended. A close ends the wait, and so does dropping the last handle, and then no program starts.
  Required scenarios: a-start-waits-for-what-the-host-makes-ready, a-close-ends-a-start-that-waits, a-start-that-waits-ends-when-nobody-holds-its-agent
- **EMBED-011**: Every name nessa-sdk offers is written out in `crates/nessa-sdk/src/lib.rs`, which is the list a reviewer reads. The agent programs it can run, such as `Claude`, are written out in `src/adapters/vendors/mod.rs`, because shared code names no agent. Each name has a description, or its crate does not compile. The modules `binding`, `sessions` and `vendors` of nessa-acp are offered whole, for a host that makes its own provider; no other module may be. A program that uses the names at the root needs no other Nessa crate.
  Required scenarios: written-out, no-whole-module, agent-programs
- **EMBED-012**: nessa-server names what it uses through nessa-sdk, and none of the crates behind it.
  Required scenarios: server-names
- **EMBED-013**: Whether a failed turn is owed, holds back a resume, or hit a usage limit is the same answer for every error a session can have saved, as it was before nessa-agent-core decided it.
  Required scenarios: every-error-counts-as-it-does-today, one-message-and-its-resumes-answer-as-today, two-messages-answer-as-today, long-mixed-sessions-answer-as-today, three-messages-answer-as-today, two-messages-resumed-twice-answer-as-today, three-messages-resumed-answer-as-today
- **EMBED-014**: What became of a message is decided in one place, nessa-agent-core, one saved step at a time. `applied()`, `owed()` and recovery all read it, and it is compared with whole saved records.
  Required scenarios: a-record-that-contradicts-itself-is-never-sent-again
- **EMBED-015**: The agent sees a repeated message only behind the notice that says so.
  Required scenarios: a-repeated-message-comes-behind-its-notice
- **EMBED-020**: Everything our own crates use from the crates behind nessa-sdk is offered by a topic at its root, and nessa-server alone builds on nessa-sdk.
  Required scenarios: offered, not-offered, one-user

## Errors

### One type per operation

`Applied` is the same answer the wire gives: `No` when nothing happened and
nothing can still happen, `Unknown` otherwise. "It happened, but its record was
not saved" is also `Unknown`, because repeating it would do it twice. So is a turn
that is still owed: recovery may run it, so sending it again could run it twice.
The answer comes from the message's saved history and not from the name of the
variant.

| Type | Returned by | Variants | `applied()` |
| --- | --- | --- | --- |
| `StartError` | `builder.open`, `builder.start`, `agent.start` | `Failed { why, also }`, `Left { why, also, agent }`, with a `StartFault` and an `Aftermath` | `No` for `Failed`: everything was released |
| `SendError` | `send`, `steer` | `Closed`, `Recovering`, `NeedsClose`, `NotReady`, `Full`, `Refused`, `IdTaken`, `NotSaved`, `Unresolved`, `Unrecorded`; with `steer` also `NotHandedOver`, `CutOff`, `Unanswered`; with a check of the host, `HostRefused` and `HostUnavailable` | `Unknown` for `Unresolved`, `Unrecorded`, `CutOff` and `Unanswered`, for `IdTaken`, and for `NotSaved` when the save may still land |
| `TurnError`, whose `why()` is a `TurnFault` | `turn.result` | `Closed`, `Stopped`, `NotStarted(StartFault)`, `Refused`, `HookRefused`, `Provider`, `OutputLimit`, `Unsaved(StorageError)`, `Unrecorded`, `Interrupted`, `AfterEnd` | `No` only when the turn never reached the agent and is not owed; that can be so for the first five |
| `StopError` | `turn.stop` | `Ended`, `Closed`, `Unsupported`, `Undelivered`, `Unrecorded` | `No` for the first three |
| `QueueError` | `queue().reorder`, `remove` | `Closed`, `NotWaiting`, `Changed`, `SteeredFirst`, `Invalid`, `Unrecorded` | `Unknown` for the first and the last |
| `ReviewError` | `reviews().list`, `allow_once`, `deny`, `choose`, `answer`, `decline` | `NotWaiting`, `Invalid`, `Undelivered`, `Unrecorded`, `Unreadable` | `No` for `NotWaiting`, `Invalid` and `Unreadable`, and for `Undelivered` while the review still waits |
| `SettingsError` | `settings().set_model`, `set_approval_mode`, `set_effort` | `Closed`, `NotReady`, `Busy`, `Unsupported`, `Refused`, `Provider`, `Unrecorded`, `Unresolved` for a change that nothing says the end of | `No` for the first five, and for a record that was missing before the agent was asked |
| `RecoveryError` | `recovery().resume`, `decline`, `settle` | `Closed`, `NotReady`, `NotOwed`, `HeldBack`, `Refused(InputRefusal)`, `Full`, `Exhausted`, `NotSaved`, `Unrecorded` | `No` for the first six. `Exhausted` ended the message, and `Unrecorded` carries the `Turn` that goes on when there is one |
| `CloseError` | `close` | `Kept`, `Unrecorded`, `Interrupted` | always `Unknown` |

`SendError::CutOff` is a steer that a close interrupted after it was saved.
`SendError::Closed` is only ever answered before a save. So are `Recovering`, which
passes by itself, and `NeedsClose`: both are an agent that stopped after a failure,
and not one that a caller closed. `IdTaken` is `Unknown` because
the words saved under that id may have reached the agent. `NotHandedOver` says why:
the agent is busy with another steer, or could not be reached.
Such a steer ends and is not queued. One the agent simply does not take waits in the
queue instead (EMBED-027), and that is not an error.

`StartError::Left` carries the `Agent`, so a caller can close it again. Today's
warm-up and conversation code both keep the agent for exactly this.

The first part of the handles has `StartError`, `SendError`, `TurnError`,
`ReviewError` and `CloseError`; stopping and the queue brought `StopError` and
`QueueError`, settings `SettingsError`, and recovery `RecoveryError`. All of them are
made in one place,
[`handles/errors`](../../../crates/nessa-agent-engine/src/handles/errors/mod.rs),
from `AgentError`, which is what the ports answer and what a session saves of a failure.

A stopped turn ends as `Ok(Cancelled)`, wherever the stop met it. If it failed before it
saw the stop, or its agent died, its result is that failure and its record still says who
stopped it, so it is not owed. The engine's older
receipt says `Closed` for one that was taken out of the queue; the turn's own record
says why, and the handle reads that. [One call](../../../docs/state/services/sdk/turn-stop.md)
looks at the lifecycle, tries the queue and looks again.

`SendError::Unrecorded` carries the `Turn`, because the message was taken. A turn
that a close for a restart cut while it ran would read like a person's stop if it ended as
`Ok(Cancelled)`, although the session owes it. So it ends as `TurnError::Closed` with
`owed()` true (EMBED-032).
Opening or starting an agent on the session does not resume it: a host does that,
with `recovery()`.

A turn that ends because the agent stopped by itself, after a failure of another
turn or of a record, is `Stopped` and not `Closed`. The agent may go on, and it keeps
the session, so a program must not build another one before it closed this one.

`applied()` and `owed()` of a `TurnError` are read when the turn ends, from the
session's state and from its last save. Where the two differ, a restart may read
either, so the message is `Unknown`, and owed when either one owes it.

A message sent again is compared with the saved one, and keeps the budgets that one
was admitted with. The model's limits may have changed since, and that does not make
it another message.

A host decides three things from a failed turn: whether it is still owed
(`leaves_work_owed`), whether to hold off resuming it
(`blocks_immediate_resume`), and which usage limit it hit (`usage_limit`).
`TurnError` answers them as `owed()`, `waits_before_resume()` and
`usage_limit()`, all read from [one answer](#what-became-of-a-message).

`CloseError` carries the same report that a good close returns, so a caller
always learns what was released and what was not.

### Shared causes

Small types that several operations carry. None of them has variants its
operations cannot produce.

| Type | Says | Variants |
| --- | --- | --- |
| `InputRefusal` | why a message cannot be sent as it is | `Invalid`, `TooLarge`, `Image`, `ImageBytes`, `File`, `UnknownApp`, `AccessChanged` |
| `StartFault` | why the agent could not start | `Settings`, `NotOffered`, `Unsupported`, `Input`, `Store`, `Provider`, `TookTooLong`, `ContextNotRestored`, `Unrecorded`, `Interrupted`, `Closed` |
| `ProviderFault` | what went wrong with the agent program | `SignIn`, `UsageLimit`, `Refused`, `Lost`, `BrokeProtocol`, `Silent`, `Exited`, `Overran` |
| `EvidenceFault` | which required record is missing | `Audit`, `Store` |
| `Leftover` | what could not be released | `Program`, `ExecutableUse` |
| `NotReady` | why the agent cannot take a call now | `NotStarted`, `Starting`, `Failed(StartFault)`; a send is queued in the first two, so `SendError` carries the `StartFault` alone |
| `Aftermath` | what else failed after the first failure, in order | at most 32 sentences, the last of which can say that more were cut |

`Aftermath` replaces today's five variants that box another `AgentError`. Those
nest without a bound, which is why a diagnostic limit of 128 nodes and 32 levels
exists. It is a list and not one slot for each kind, because production can build
two faults of one kind: a save can fail and
then an audit. The list is for people to read. No decision reads it.

### What became of a message

One pure function decides it, in a new crate with no dependencies,
`nessa-agent-core`, with generic ids. It takes the saved steps of a message and of
every turn that resumed it, one at a time, and does constant work
for each on the message it belongs to. What
must be true of it:

- It is the only place that decides. `resumption.rs` keeps what to do about an owed
  turn, and `AgentError` keeps only which single fault can pass
  ([`faults.rs`](../../../crates/nessa-agent-ports/src/agent_execution/agents/faults.rs)).
  [`saved_turns.rs`](../../../crates/nessa-agent-ports/src/agent_execution/agents/saved_turns.rs)
  reads saved records as its steps. A record whose steps contradict each other is
  ended, so it is never sent again. The engine will put the same answer on every
  `SendError` and `TurnError`.
- `applied()` and `owed()` on an error judge the message's own turns alone. Recovery
  also leaves out what a later message or a usage limit holds back. Those can end:
  a later message that is live can be cut before it runs. So a message held back is
  still `Unknown`, and nothing that happens later can make a `No` message owed.
- "Nothing happened" needs every step to be saved, the result as well as the
  ending.
- Only two things carry over from a turn to the one that resumes it: that the words
  may have been given, and whether the original turn itself ran. Whether a fault can
  be retried, and a usage limit, start again.
- A fault counts against owing, or not, when it enters the function. The list for
  people is cut later, and no decision reads it.
- How a message was sent and whether this process is running a turn are inputs.
  The function never looks them up.
- What recovery lists is the same as today, for whole histories. What a caller is
  told is new: today no error says whether anything happened.

It keeps one fixed-size entry for each original message, not one for the session.
One definition says when an entry can go, and it uses only what nothing can undo: no
step of it can follow, and it is not owed even then. A failure stops being owed once a later queued or steered message's first turn ran, or
that message was never resumed, is owed nothing, and has ended or can take no further
step. A later message that is only waiting does not free it. A resumed failure stops
being owed as soon as any later message is queued or steered. The newest message that moved the session on this way stays too,
because it rules out earlier failures and its usage limit holds later ones. The latest
message that ran stays while a steer that waited before it is still kept. Where the
newest message stands is one number, kept without its entry. The comparison checks after
every step that nothing else is kept. Loading a session reads its history once.

The states and steps are `Fate`, `Step` and `Cause` in
[`fate.rs`](../../../crates/nessa-agent-core/src/fate.rs), and what later messages do is
[`messages.rs`](../../../crates/nessa-agent-core/src/messages.rs). Eleven Kani proofs cover one step from
every valid state: the state stays valid, a refused step changes nothing, nothing
follows a `No`, an ending that owes nothing stays so, only an owed ending is resumed, a later message or a live turn only
takes an answer away or leaves a message only its ending, a message without an ending is owed at least that, one more fault only takes the
retry away, a finished turn is never resumed, and a message is in exactly one place.

The [comparison](../../../crates/nessa-agent-engine/tests/application/agent_execution/fates.rs)
runs every history below twice, as whole saved records through production and one
step at a time through the crate, and compares the answers after every step, with entries let go and with none let go:

| Messages | Resumed turns for each | Steps |
| --- | --- | --- |
| one, in each of the five ways to send it | up to three, the most there can be | every order of the steps the domain accepts, with a stop captured before or after its ending, a decline, a process that ends at any point, and one more failure after any result |
| one, in each way | one | the same, with each step saved or lost |
| two: immediate, queued or steered | one, or two in the wide run | whole turns, in every order |
| up to six, in each way | up to three | 300 fixed random sessions of up to 60 steps |
| three queued | none, or one in the wide run | whole turns that differ in what they do to another message |

- **Errors.** Every nesting of up to three faults is compared. What each single
  error counts as is read from `AgentError`, and the fixture pins it.
- **Longer sessions** are sampled, not covered. Messages affect each other only
  through the newest one, the newest that moved the session on, and its usage limit.
- **Left out:** the generator writes a steer's fallback before it runs and never
  replays a cancellation prepared before a restart for a message that is not owed.
  The caller of `release` keeps such a message until that step is saved.
- **An unsaved decline** cannot be given to production, so the test hands it the record
  with the decline's ending, which it reads the same way.
- **The old code's answers** are in `fates.fixture.txt`, written before it went, and
  changed since only for EMBED-017, EMBED-018, failures without an ending and records
  production cannot write. The
  two wide runs take minutes and are run by hand when either side changes.
- **Named cases** are tests in
  [`tests/messages.rs`](../../../crates/nessa-agent-core/tests/messages.rs).

Three of the old answers were wrong and have changed since:

- A steered message that the agent did not take, and that waited in the queue when
  the host stopped, was never sent. It is owed now ([EMBED-017](#requirements)). The
  queue's saved history says it was taken in, which happens only when the agent did
  not take the steer; a caller that asks what became of its message is answered from
  the same fact. A steer without it is not sent again, because the agent may hold it.
  Unlike a queued message it is dropped once a later message ran. An old
  chat may hold steers lost long ago, and an instruction that old must not run by
  itself.
- A turn that had finished could run a second time. The case suspected first, the
  host's own stop written over a known result, cannot be saved: production keeps the
  first outcome and the domain refuses that ending beside it. The comparison keeps
  the outcome too now. A real case was found beside it: the agent's last
  event, its report, the turn's result and its ending are four saves, and a process
  that died after the first or second left a turn that looked cut off. The crate
  knows a third thing to owe now, `Owing::Finish`: the result and ending are written
  down and nothing is sent ([EMBED-018](#requirements)). What the agent said is read
  in one place, the domain's `InvocationHistory::agent_outcome`. The turn stays
  listed until both are saved, so a second crash loses nothing.
- A turn that failed, in a process that died before its ending was saved, was lost, or
  sent again although no retry could fix it. It is owed now what its ending would have
  left: another turn when a retry can fix the failure and nothing came after it, and
  otherwise only the result and ending. The failure is read from the agent's report
  while the result is still missing.

Ports get their own answers and never see an operation's error. An audit sink
answers `EvidenceFault::Audit`. The store answers `StorageError`, and its save
says whether it was refused or never answered. The agent program's adapter
answers `ProviderFault`, `StartFault` for a failed opening, or
`InputRefusal` when only it can tell. `TurnError` and the shared causes live
beside the ports. The other operation types live in the engine.

### Where each of today's variants goes

| Today | Becomes |
| --- | --- |
| `AttachmentUnavailable` | `NotReady` in `SendError`, `SettingsError`, `RecoveryError`; `TurnError::NotStarted` for a turn that waited for the start |
| `AttachmentAuthorizationStale` | gone: `agent.start()` authorizes and attaches in one call, so nobody can hold a stale authority; a start that a close overtook is `StartFault::Closed` |
| `OutputRetentionLimit` | `TurnError::OutputLimit` |
| `DiagnosticLimit` | gone: there is no error tree to bound; long provider text is cut where it arrives |
| `Configuration` | `StartFault::Settings`; `SettingsError::Refused` for a model change |
| `SubmissionConflict` | `SendError::IdTaken` |
| `SubmissionUnresolved` | `SendError::Unresolved`; `TurnError::Interrupted` when a task died |
| `ExecutionObservation` | `TurnError::AfterEnd` when the outcome is known; `TurnError::Interrupted` when not |
| `MultipleOperationFailures` | the first failure's own variant, with the rest in `Aftermath` in order |
| `OperationAndCleanupFailure` | the same, with `Leftover` in `Aftermath` |
| `Scheduling` | `Full` in `SendError`, `RecoveryError`; `Duplicate` becomes `SendError::IdTaken`; an id that looks like one of a next run is `InputRefusal::Invalid`, so a resume never finds its id taken; `InvalidCapacity` is `StartFault::Settings` |
| `StorageDuringClose` | `CloseError::Unrecorded` |
| `Storage` | `StartFault::Store`, `SendError::NotSaved`, `TurnError::Unsaved`, `RecoveryError::NotSaved`; `EvidenceFault::Store` elsewhere |
| `StorageInitialization` | `StartFault::Store`, in `StartError::Left` when the release failed too |
| `StorageAfterExecution` | `TurnError::AfterEnd`; `SendError::Unrecorded` for a steer |
| `Unsupported` | `Unsupported` in `StartFault`, `StopError`, `SettingsError`; gone for a steer, which waits in the queue |
| `InvalidInput` | `InputRefusal::Invalid`; `StartFault::Input` for a prompt; `ReviewError::Invalid`; `SettingsError::Refused`; `QueueError::NotWaiting` or `Changed` |
| `RefusedAfterSave` | `SendError::HostRefused` |
| `AfterSaveUnavailable` | `SendError::HostUnavailable` |
| `UnknownApp` | `InputRefusal::UnknownApp` |
| `UserImage` | `InputRefusal::ImageBytes` |
| `UserFile` | `InputRefusal::File` |
| `ImageInputRefused` | `InputRefusal::Image` |
| `MessageTooLarge` | `InputRefusal::TooLarge` |
| `Busy` | `Busy` in `SettingsError`; `SendError::NotHandedOver` for a second steer at once; gone from sending, which queues |
| `ApprovalModeChanged` | `InputRefusal::AccessChanged`, also inside `RecoveryError::Refused` |
| `Closed` | `Closed` in every type that has it, and `Recovering` or `NeedsClose` in `SendError` when no caller closed the agent; `TurnError::Stopped` when the agent stopped by itself; `SendError::CutOff` for a saved steer; `SendError::Unresolved` when the steer's own task was lost |
| `SteeringUnconfirmed` | `SendError::Unanswered` |
| `StalePermission` | `ReviewError::NotWaiting` |
| `Protocol` | `ProviderFault::BrokeProtocol` |
| `AgentUnavailable` | `StartFault::NotOffered`; `SettingsError::Refused` for a model of an agent that is no longer offered |
| `AuthenticationRequired` | `ProviderFault::SignIn` |
| `UsageLimitReached` | `ProviderFault::UsageLimit` |
| `ContextNotRestored` | `StartFault::ContextNotRestored` |
| `Provider` | `ProviderFault::Refused` |
| `Transport` | `ProviderFault::Lost`; `ReviewError::Undelivered` for an answer; `SendError::NotHandedOver` when a steer never left |
| `AgentExited` | `ProviderFault::Exited` |
| `Deadline` | `ProviderFault::Silent`; `EvidenceFault::Audit` when the audit sink was the slow one |
| `StartupDeadline` | `StartFault::TookTooLong` |
| `Backpressure` | `TurnEvent::Skipped` for a slow reader; `ProviderFault::Overran` when the agent sent more than the engine holds |
| `CleanupUncertain` | `Leftover::Program`; `CloseError::Kept`; `StartError::Left` |
| `AuditFailure` | `EvidenceFault::Audit`, carried by each type's `Unrecorded` |
| `AuditAndCleanupFailure` | `Unrecorded` with `Leftover` in `Aftermath` |
| `PermissionAnswerDeliveryAndAuditFailure` | `ReviewError::Undelivered` with `Aftermath` |
| `BeforeInvocationHook` | `TurnError::HookRefused` |
| `AfterInvocationHooks` | `TurnError::AfterEnd` with the hooks in `Aftermath` |

`TurnError::AfterEnd` keeps the outcome the turn reached, good or failed. It stays an error: a
turn whose required record is missing is never reported as a success.

## Handles

| Handle | The engine's older methods, now gone | New calls |
| --- | --- | --- |
| `AgentBuilder::new(agent, workspace)` | `prepare`, `authorize_attachment`, `start_attachment`, `add_hook`, `add_invocation_hook`, `install_owned_lifetime` | builder nouns, `open()`, `start()`; `agent.start()` |
| `Agent` | `enqueue`, `enqueue_with_notes`, `enqueue_steering`, `steer`, `invoke`, `subscribe` | `send`, `steer` |
| `Agent` | `close`, `suspend`, `close_report`, `end_owned_lifetime`, `awaits_close`, `attachment_cleanup_pending`, `may_hold_provider_resources`, `unsettled_execution_ids`, `active_execution_id`, `is_idle` | `close(Close)`, `state()` |
| `Agent` | `capabilities`, `operation_capabilities`, `provider_identity`, `launch_offered`, `attachment_status`, `preview_group` | `about()`, `state()`; `read_traces` had no caller |
| `Turn` | `QueuedInvocation::wait`, `cancel_turn`, `supports_turn_cancel`, event `next` | `next`, `result`, `stop`, `id` |
| `queue()` | `queued_ids`, `reorder_queued`, `remove_queued` | `list`, `reorder`, `remove` |
| `reviews()` | `pending_permission`, `pending_reviews`, `pending_questions`, `answer_permission`, `answer_question`, `cancel_permission` | `list`, `allow_once`, `deny`, `choose`, `answer`, `decline`, `withdraw` |
| `settings()` | `approval_mode`, `set_approval_mode`, `idle_for_approval_change`, `effort_level`, `effort_levels`, `set_effort_level`, model changes | `model`, `approval_mode`, `effort`, and `set_…` for each |
| `recovery()` | `owed_turns`, `resume_turn`, `resume_turn_at`, `decline_turn`, `retry_declined_turns`, `retry_cancelled_receipts`, `settle_finished_turns` | `list`, `resume`, `decline`, `settle` |
| `session()` | `session_manager` | reading history, notes and leases: only what callers use today |

### The final list of calls

These are all of them.

| Handle | Calls | Answer |
| --- | --- | --- |
| `AgentBuilder` | `new`, `model`, `approval_mode`, `instructions`, `sessions`, `session`, `audit`, `acting_as` | the builder |
| | `open`, `start` | `Agent`, or `StartError` |
| `AgentParts`, for a host with its own provider | `provider`, `session` (a `SessionManager` that the host has opened), `audit`, `actor`, `hooks`, `models`, `lifetime` | `Agent::open(parts)` |
| `Agent` | `start`, `start_after` for a host, `send`, `steer`, `turn`, `close`, `session_id`, `state`, `about`, `acting_as`, and the views `queue`, `reviews`, `settings`, `recovery`, `session` | |
| `NewTurn` | `new`, `id`, `file`, `approval_mode`, and `host` for a host only | the message |
| `Steered` | `Joined(Turn)`, `Waits(Turn)` | what `steer` answers |
| `Turn` | `id`, `next`, `stop`, `result` | `TurnEvent`, `StopError`, `TurnError` |
| `Queue` | `list`, `reorder`, `remove` | `QueueError` |
| `Reviews` | `list`, `allow_once`, `deny`, `choose`, `answer`, `decline`, `withdraw` | `ReviewError` |
| `Settings` | `model`, `set_model`, `approval_mode`, `set_approval_mode`, `effort`, `efforts`, `set_effort` | from when it holds, or `SettingsError` |
| | `use_provider`, for a host only | the same, for a provider the host made. Its error, `ProviderNotUsed`, also has the step that refused it |
| `Recovery` | `list`, `resume`, `decline`, `settle` | `RecoveryError`; `resume` gives a `Turn`. A listed message says its id, who sent it, what started it, and whether the agent may have had it |
| `State` | `phase` (not started, starting, ready, recovering, needs a close, closing, closed), `unfinished` (each message taken and not ended, and whether it waits, starts, runs or ends), `may_hold_program`; and for a host `running` (the run whose turn it is), `start_fault`, `unrecorded` and `program_group` for its web preview | plain values |
| `About` | `agent`, `model_limits`, `operations`, `offered` | plain values |
| `Session` | only the calls that callers make today | may shrink, never grow |

- **`turn(id)` is the one call that was missing.** Our server stops a message by its
  id in three places, each asking first whether it is owed, waiting or running, and
  one of them asks again every little while for two seconds. An outside server that
  restarted has only the id too. With `turn(id)`, all of them are
  `agent.turn(id)` and then `stop()`. It answers `None` for an id the session does not know.
- **`stop()` says what it did.** `Ok(Stopped::Withdrawn)` when the message was
  waiting or owed, `Ok(Stopped::Cut)` when a run was cut. The chat shows the two
  differently and saves which it was.
- **`set_model(id)` is `use_provider` with a lookup in front.** `models` in
  `AgentParts` turns an id into a provider. The builder fills it from the agent
  program. `open()` asks it too, for a session that has another model than the one it
  was called with: the builder's model is for a new session. Our server chooses a provider itself and calls `use_provider`.
- **`state()` replaces seven questions** (`attachment_status`, `awaits_close`,
  `is_idle`, `attachment_cleanup_pending`, `may_hold_provider_resources`,
  `active_execution_id`, `close_report`) that callers combined by hand.
- **`unfinished` is the one list of work.** Idle is when it is empty, and the message
  that runs is in it. So neither has a call of its own. `queue()` is the part of it that can be put in another order.
- **`stop()`, `decline()` and `remove()` differ on purpose.** A stop ends the message
  wherever it is. `recovery().decline` never cuts a run, and works on an agent that
  never started or is closed, for a host that cleans up. `queue().remove` never cuts a
  run either, for a person who only wants to change what waits.
- **`settle()`** writes down the endings that are known and not saved yet: of turns the
  agent had finished, of failures that do not go on, and of earlier stops and declines
  whose save failed. It needs no
  started agent, and a host calls it before it looks at permissions (EMBED-018).
- **`resume`** takes an id, or an id with the access mode it must run at, the way
  `send` takes a string or a `NewTurn`.
- **`withdraw`** ends a permission without a yes or no, with a reason. Our server has it on the wire.
- **Who sends** is always the actor of the `Agent`, and `acting_as` changes it. A
  message has no sender of its own to disagree with that. `acting_as` takes one
  `Actor` everywhere, also on the builder and in `AgentParts`.
- **`host`** on a message is one value with what only a host like ours has: what started
  the turn, its saved facts and notes, its notice that the message was taken, and its last check
  after the save and before the agent gets the message. `HostRefused` and `HostUnavailable` are
  answers of that check, which only a steer asks. An embedder never needs it.

The builder is in nessa-sdk and not on `Agent`, because its defaults come from the
adapters and the engine may not know those. It takes a model by its id alone and
doesn't read our catalog: the agent says when it starts whether it has the model, so
a new model needs no new nessa-sdk. The agent's default model and the variables it
reads come from its descriptor, through the adapter. It runs Claude; another agent program is
one more type beside `Claude`. A host that brings its own provider opens an agent
from `AgentParts`. Storage is passed as an `Arc`, because whoever made a store
shuts it down after the agent has closed. `reviews()` gives a value of its own that
can move to another task.

**No shell yet.** The Claude adapter refuses Claude's own `Bash`, because Nessa
doesn't own what such a command leaves running
([Claude guide](../../../crates/nessa-sdk/docs/claude-acp.md)). An embedder's
agent can read, search and change files, but it can't run a test. Our own server
gives agents a shell through an MCP tool. Offering that to embedders is an open
question for Saurav.

`open()` checks everything once; `start()` does not check again. Both `open()` and
`session()` are now in the shared contract. nessa-conversation reads the saved session
through `session()`, and saves lease records that it could not save before. Its calls are listed by name
in the public surface file, and the list may only shrink. Its docs mark leases as
a host matter, so an embedder does not think they need one.

Every call that changes something is recorded with who asked. The builder takes
one default actor for the simple program; `agent.acting_as(actor)` is a cheap
view for a host that serves many people.

`Close` is `WhenIdle`, `Now` or `ForRestart`. `ForRestart` is today's suspend: it
leaves the cut turns owed.

`send` takes anything that turns into a `NewTurn`: a string, or a value that
also carries files, notes, an id, and facts about who sent it.

## Cost

Handles are one reference and an id. Sending, stopping and answering stay at
today's cost; the queue holds at most 64 entries. Each `Turn` keeps at most 256
unread events or 32 MiB of them, and always the newest one. An event reaches the
`Turn`s of its own turn, so a call costs what those are, and dropped ones are let go.
Reading how a failed turn ended is linear in the session's history. An
`Aftermath` holds at most 32 faults. The answer for a message is a fixed-size
entry, updated in constant work for each saved step; finding it, a new message and
letting entries go are linear in the messages kept.

## Plan

- [x] `model` Model the handles, start and drop, one message, and a turn's events, with a control for each rule.
- [x] `core` Add nessa-agent-core with its proofs and the exhaustive comparison. A crate of its own, so it does not wait for the split.
- [x] `owed` Move `resumption.rs` and the owed answers of `AgentError` onto nessa-agent-core.
- [x] `draining` Let a close wait for the work already taken.
- [x] `handles` Add the builder, `send`, `Turn`, `reviews()`, `stop`, `queue()` and `close` over the one state machine, with their error types. The outside example holds a conversation.

What is left starts from the renamed `build/sdk`. Each part is one pull request.

```mermaid
flowchart LR
    R[the rename is in build/sdk] --> P1[1 messages]
    R --> P2[2 the agent itself]
    R --> P6[6 plugin guide]
    R --> P7[7 cloud logging]
    P1 --> P3[3 our server: messages]
    P1 --> P4
    P2 --> P3
    P2 --> P4[4 our server: sessions]
    P1 --> P8[8 outside example resumes]
    P2 --> P8
    P3 --> P5[5 delete the old agent]
    P4 --> P5
    P5 --> P9[9 embedding guide, reference, state pages]
    P6 --> P9
    P8 --> P9
```

| Part | What | Files it alone changes |
| --- | --- | --- |
| 1 `messages`, built | `turn`, `stop` on the message, one id for a message in every handle, `steer`, `recovery()`, the new parts of `NewTurn`; the row of the stop page that says a turn just ending has ended | the engine's `handles/{turn,queue,steer,recovery,message}.rs`, `agents/{resumption,stopping,submissions}.rs`, nessa-agent-core's `fate.rs`; EMBED-025, 027, 029, 032 to 034 |
| 2 `agent`, built | `settings()`, `state()`, `about()`, `acting_as` and `Actor`, the new parts of `AgentParts`, `withdraw`, the last drop, a dropped `open()`, the list of reviews | `handles/{settings,state,about,actor,dropping}.rs`, nessa-sdk's `builder.rs`; EMBED-008, 026, 028, 030, 031 |
| 3 `server-messages`, built | sending, stopping, the queue, reviews and recovery in nessa-conversation, one of these at a time | `sending`, `sharing` and the reviews in `reviewing`, under nessa-conversation's `application/service`; EMBED-035 |
| 4 `server-sessions`, built | `session()` and `AgentParts::lifetime`, whose only callers are here; opening, starting, closing, settings and reading the session in nessa-conversation, and the warm-up in nessa-gateway-machines | `creating`, `ending`, `moving`, `reading` and the access mode in `reviewing`, there, and `agent_warm_up` |
| 5 `surface`, built | delete the old methods; write out every public name; deny missing docs; the architecture check for nessa-server | every caller of the old methods, and `crates/nessa-sdk/src/lib.rs`; EMBED-011, 012, 020 |
| 6 `plugin-guide`, built | [Your first plugin](../../../docs/guides/your-first-plugin.md): from an empty folder to something live in ten minutes, its code run by a story (PLUGIN-024) | `docs/guides` |
| 7 `cloud-logging`, built | DEVRUN-010 for a Cloud Box and for renting from AWS | nessa-aws-setup and `cloud_boxes` in nessa-gateway-machines |
| 8 `outside-resume`, built | OUTSIDE-008 | the outside example and its script. It lists reviews, so it needs part 2 as well |
| 9 `docs` | embedding guide, reference from the contract and Rustdoc, state pages | documents only |

- **Two builders at a time in the engine, no more.** Parts 1 and 2 both change
  `handles/{mod,agent,reviews}.rs`, `handles/errors/operations.rs` and
  `agents/{agent,lifecycle,scheduling}.rs`. Part 1 joins first. It begins with the one
  function that says where a message is, and everything else in it reads that. It gives one function from a run's id to its message's id, which `state()`, the queue and the reviews call.
  Part 3 calls it too: our server saves how a run ended, and which run a stop meant, under
  the run's id, and compares those with what `recovery().list()` names.
- **Parts 3 and 4** share `service.rs`. The two stops in `ending` go with part 4, which
  waits for `turn.stop()` from part 1. Between them both ways to call the agent
  work, over the same state machine, so each of the two leaves a server that runs.
- **Our server's own list of reviews.** It keeps showing a review from the moment it is saved,
  also while a hook or a rule decides about it, because a person may answer first. That is
  why it reads `reviews().opened()` and matches it with the saved session, and why the view of a
  chat needs no other wake-up than the save. An answer to a review that is not saved yet
  fails and the review is gone. Allowing what waits when access is raised did that. It now waits
  up to two seconds for the save, and leaves what comes later to the person.
- **Part 7** needs little. The events are there already. A Cloud Box names what it did
  with a piece of text, and one the list doesn't know is silent. It becomes a type,
  so a new action doesn't compile until somebody says what is told, and tests hold
  each one, as nessa-aws-setup has them. No machine is rented to test it.
- **Part 9, the state pages.** 338 of the 477 pages that name their sources name one
  that `build/sdk` changed. A script first sorts out those where only names moved;
  the rest are read, and only a page that was read gets a new `sourceRevision`.
- **What changed while part 1 was built.** `NewTurn` has no `note`: the engine chooses the
  notes a message gets from what a host offers, so they are in `HostTurn`. A stop is a saved
  fact of its own, `StopAsked`, because the run's record has room for one stop, and a close can
  come between the ask and the ending. Part 3 added `NewTurn::built`, made from the message our server
  has already built.
- **What changed while part 3 was built.** A stop answers at once when the agent does not have
  the turn yet, so our server no longer waits for a handoff. Opening a session writes the
  ending of a stopped turn, and our server's own second way of doing that is gone. An id that
  a session gives by itself is refused as an id for a new message, where it said that the id was
  taken. A review that a person withdraws is saved with the reason code `withdrawn`, where it was
  `gateway_request`. A turn that ran out of budget is saved as stopped by the gateway. A stop that
  meets a reopening declines the message that is left owed, on the agent that is closing, so it
  opens nothing. Opening a chat goes on with owed messages only when some were owed before it
  opened: a message that was sent to it since, and failed, waits before its retry.
- **What changed while part 4 was built.** `AgentParts` takes a session that is open already,
  because our server reads it first: whether the environment may be let go, and what a person chose.
  Opening it is `SessionManager::open`, and its error becomes a `StartError`. Our server prepares files
  between the opening and the start, so it needs `start_after`: with two calls, a message or a close
  that came between them found an agent that was not starting. What stopped a chat from being let go
  is one type of our server's, `StopFault`, which names every cause and says whether the chat may be opened
  again. The warm-up keeps what failed first and, as text, what failed after. The log line of a chat
  that could not be read has `causes` in the words of every other refusal, where it had a hint of its own.
  A chat whose agent did not start shows what went wrong first, also when its program could not be
  ended after that: `cleanup` is shown only when nothing else is known. An agent that ended by itself and
  waits for its close is put away like any idle one.
  The example `claude_acp` of nessa-sdk showed the old calls and is gone; `examples/outside` shows the new ones.
- **What changed while part 5 was built.** `AgentError` stays, as what the ports of an agent program
  answer and what a session saves of a failure. An embedder never gets it from a handle: each
  operation has its own error, made from it in one place. Deleting it would have moved about 2,500
  uses to a second type with the same variants. It is offered under `agents`, for a host with an
  agent program or a store of its own.
  The engine has one way in now. Its own tests go through it too, or are inside the crate. The
  names that only a test or the engine itself used are no longer offered, about sixty of them, and
  registering a closure as a hook is gone: a host gives its `InvocationHook`s to `AgentParts`.
  Left for later: a saved session can still say that a message was sent past the queue
  (`SubmissionMode::Immediate`), which nothing does any more. It is in the saved format, its proofs
  and the phone's reader, so it goes with the next change of that format. The gate of a parent's
  children has two calls that only tests use, `seal_for_host` and `join_descendants`.
- **Each part** adds its story to the evaluation or stress suite before it joins: the
  steer stories (MIDTURN-002) and the random run of sends, steers, stops, answers and
  restarts (`turns-under-restarts`) for part 3; a change of model, a waiting close, a
  dropped agent and a slow reader in part 4 (the first also in the random run, all of them in the
  outside example).

## Adversarial review

A reviewer that had not seen the plan's making read it against the code and the
models. It blocked the first draft on six points, all accepted:

- "Nothing happened" was answered for a message that a restart close leaves owed,
  so a resend could run it twice. The send model had no closes. It has them now,
  and `applied()` is `No` only when nothing is owed.
- `start()` was to be the only call. That left no agent to queue on, close or
  issue a lease through while the program starts. `open()` returns one.
- A failed start whose cleanup failed left a program nobody could release.
  `StartError::Left` now carries the agent.
- Holding only a `Turn` could wait for ever on a review that nobody could answer.
  A `Turn` no longer counts as someone who can.
- The table left out what a waiting turn returns when the start fails, a turn
  whose record is missing, and a steer that is refused.
- Three decisions that callers take from a failed turn had no home.

It also showed that a second gap in a turn's events could go untold with every
rule still passing. The model now names every missed event. The error table was
checked by reading producers, not every one of them.

A second round found that `applied()` had been given to names and not to what the
record says: a taken id and a turn cut by a failure ahead of it could both be
answered "nothing happened" wrongly. The rule is now stated on the record, and
the model has both cases. It also kept the failure's cause after a clean close.

A third round found the cause behind most of these: the plan kept reducing a
history to its latest value, and each error type then worked out its own answer.
A resumed turn hid that an earlier one had the words, an ending in memory stood
for one that was never saved, and one slot for each kind of fault lost the second.
The answer now comes from one function over the whole history, and recovery uses
the same one.

A fourth round agreed with that shape and showed, by running today's code, five
histories where the plan's table of states gave another answer. The plan now says
what must be true, and the comparison with the running code decides the rest. The
one point that changes what a caller is told, a result lost after its ending was
saved, is in the send model. A fifth check of those edits found that a message held
back by a live one is only held for now, so it must stay `Unknown` and keep its
entry.

A sixth review, of the calls that are left, came before any of them was built. It found
that reviews and the queue would have named a resumed message by an id its caller never
saw, that a stop during a save could say "ended" of a message that then ran again, and
that a turn cut for a restart looked like one a person had stopped. The model had left
the save out; it has it now, and a rule that checked nothing was replaced. The plan had
also dropped the steer that waits in the queue, which production uses. Seven questions a
host asks about work became one list, and what only our server needs is in one value.

A seventh review looked for what the model still assumed, and tried it on the code. A
process that died between saving a result and its ending left a message that nothing went
on with; that is fixed. A resume whose caller leaves halfway can leave a run that never starts. A message
held back by a later one could be told to be over. And with one id for a message, a late
answer to an old review could have approved a new one. The first three had one cause: each
call worked out by itself where a message is, and acted later. So the calls were made
simpler instead of patched. One function answers it, and a call looks and acts in one step.
The state between the two halves of a resume, and the second look it needed, are gone. The
model now has a process that dies, saves that fail and two stops.

The review of part 1 found that a stop of a message left behind for good answered ok and
saved nothing, because the decline asked what recovery would do and not where the message
is. It asks only the second now, so a person's stop is always the answer that is kept. It also found that `settle()` failed after a
crash in the middle of a close, for a message that waited.

## Verification

- `node scripts/state-docs/check.mjs --models` for the pages, and the
  controls in `scripts/state-docs/probes/agent-handles.mjs`,
  `agent-start-and-drop.mjs`, `agent-send.mjs`, `turn-events.mjs`, `turn-stop.mjs`
  and `turn-goes-on.mjs`.
