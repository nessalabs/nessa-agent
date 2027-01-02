# Feature: Terminals come back when their helper hangs or can't start

## User intent

Saurav, 2027-01-02, about what the audit of Nessa's threads found: "alright lets batch
these things in related issues". Four of those are about terminals: a helper that
hangs took every terminal with it until Nessa was restarted, quitting could start the
helper again, a helper that could not start was asked again without a word in the log,
and an open terminal woke the computer all the time even when nothing happened in it.
Issue: [#3519](https://github.com/nessalabs/nessa-agent/issues/3519).

The helper is the one program that holds the shells. Its states are in
[Supervised terminal helper](../../../docs/state/services/desktop/workspace/terminal-helper.md).

## Requirements

- **TERMLIFE-001**: The gateway asks a connected helper every five seconds if it still answers. A helper that says nothing for thirty seconds is replaced. Time the gateway itself was asleep, or was busy handing on what the helper sent, does not count against it. Anything the helper sends counts as an answer, from the moment it is read. The gateway links only to the helper that Shepherd chose, never to an older one that is being ended.
  Required scenarios: a-helper-that-stops-answering-is-replaced, a-helper-that-answers-is-left-alone, an-answer-counts-while-the-gateway-is-behind, only-the-helper-that-was-chosen-is-linked, a-new-link-that-never-says-ready-replaces-the-helper
- **TERMLIFE-002**: Once the gateway stops its terminals, nothing starts a helper again. This holds from every state, also while it is still trying to connect.
  Required scenarios: a-stop-while-connecting-again-is-not-undone, a-stop-after-a-failed-start-ends-the-supervision, no-step-leaves-a-stop
- **TERMLIFE-003**: A helper that can't start is tried again, each time a little later, up to a limit. Each failure is in the log with its reason, also what the program that keeps it says.
  Required scenarios: a-failed-start-is-tried-afresh-once-its-cause-is-gone, the-log-says-why-a-kept-program-failed
- **TERMLIFE-004**: A terminal in which nothing happens does no work. It wakes when its program writes, when someone types, or when something it promised is due.
  Required scenarios: an-idle-terminal-sleeps-and-still-answers

## Plan

Three small parts in `crates/nessa-gateway-desk/src/terminal`, each with one owner:

- `supervise/watch.rs` owns when to ask and when silence is too long. It is given the time and
  holds no clock.
- `supervise/mod.rs` owns the state. Every change but the stop itself goes through
  `State::enter`, and nothing leaves `Stopping`.
- `bell.rs` is what an idle terminal waits on. Its program's output and every message to it ring it.

| While | Happens | Then |
| --- | --- | --- |
| ready | five seconds without a question | ask |
| ready | an answer, or anything else from the helper | asked afresh in five seconds |
| ready | thirty seconds of silence | replaced |
| ready | the gateway was asleep | the silence does not count |
| starting | the start fails | logged, tried again after a longer wait |
| any | the gateway stops | stopping, for good |

The watch costs one message each way in five seconds. An idle terminal costs nothing.

## Limits

- A helper that is replaced takes its shells with it, and what ran in them is lost. A saved command
  counts as ended then, as it does when the helper crashes, and doesn't start again by itself.
  Before, those terminals were already lost until the helper was ended by hand.
- A stop that comes in the moment a start has begun doesn't interrupt it. Shepherd may then leave
  one helper running, and the next gateway takes it over.
- A helper of an older build doesn't know the question, so a new gateway doesn't take it over.
  Terminals that were open across that update end once.
- A terminal that prints without a pause but never shows a prompt is not idle, and is not meant to be.

## Verification

- TERMLIFE-001 to 003: `crates/nessa-gateway-desk/tests/terminal/helper_life.rs`, and the
  log part in `crates/nessa-gateway-host/src/core/logging.rs`.
- TERMLIFE-004: `crates/nessa-gateway-desk/tests/terminal/engine.rs`.
