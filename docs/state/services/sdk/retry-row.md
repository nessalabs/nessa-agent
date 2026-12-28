---
id: sdk-retry-row
title: Show a message the gateway retries as one row
kind: statechart
status: implemented
parent: sdk
summary: A turn that failed for a passing reason is sent again by the gateway,
  up to three more times. The chat shows the person's message once, with one
  line above it that says where the retries stand, and at most one failure. One
  that was never sent says so, with Send again.
sources:
  - docs/state/tla/services/sdk/RetryRow.tla
  - crates/nessa-agent-engine/src/agent_execution/agents/resumption.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/storage.rs
  - crates/nessa-agent-domain/src/agent_execution/executions/value_objects/resumption.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
  - crates/nessa-projection/src/projection.rs
  - crates/nessa-conversation/src/application/service/reading/event_read.rs
  - crates/nessa-gateway-sessions/src/sending/handlers.rs
  - src/desktop/workspace/model/retry.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
  - src/desktop/workspace/ui/transcript/message-caption.tsx
diagramLinks: {}
model:
  spec: tla/services/sdk/RetryRow.tla
  config: tla/services/sdk/RetryRow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T16:09:35.139Z
  config: tla/services/sdk/RetryRow.cfg
  modelDigest: 22acd79a43c219eb87e62c9652f3f626059110d8697b163b1b7cadf2cef89a69
  states: 253
  held:
    - TypeOK
    - EndKept
    - DeclinedIsEnded
    - TriesBounded
    - OneRow
    - WaitingIsOwed
    - NoFailureWhileOwed
    - FinalFailureShown
    - FirstTryQuiet
    - RecoveredMeansRetried
    - NotSentIsTrue
  broke: []
  unchecked: []
---
# Show a message the gateway retries as one row

When a provider is overloaded, the connection drops or the gateway restarts,
the turn's work is still owed. The gateway sends it again as a successor turn
(`resume-<n>-<hash>`), waiting 5 s, then 10 s, then 20 s, at most three times
(`Resumption::MAX_RESUMES`). A sign-in failure or a refusal is final and never
sent again ([sign-in recovery](sign-in-recovery.md)).

Each successor is its own turn in history. Drawn one turn per row, three
retries were four copies of the person's message, each marked Retried, and
four Failed lines. The chat now folds the chain into one message.

## Who owns what

| Fact | Owner | Rule |
| --- | --- | --- |
| Which turn carries on which | the SDK's resume (`InvocationRecord::resumed_from`) | published as `resumedFrom` on the successor |
| Which try a turn is | the successor's own identity (`Resumption::attempt`) | published as `resumeAttempt`, so a view listing only part of a chain still counts its tries |
| How a try ended | its ending edge, the first scheduling edge that left Queued or Running (`InvocationRecord::ending`), with its result | the projection reads the status here; a `NotResumed` edge the host appends later says only that no try follows, and never changes it |
| What the event feed says of a `NotResumed` edge | the edge's own cause and the stage before it (`event_read.rs`, `project_events`) | `state.changed` with status `not_resumed` after an ended turn; `cancelled` only when the edge is itself the ending |
| Which ended turn is owed | the history's owed rule (`owed_turn_ids`), with a successor left in the chain | marked by the projection; a usage limit or a sign-in refusal is never marked |
| Which ended turn was never sent | the history again (`ended_turns(..).unsent`): the host stopped it before the agent was given its words in any try, and a newer message or a usage limit left it behind | published as `notSent`; a turn anybody stopped or decided about while it was still owed, that shows an error, or that may have reached the agent, never is |
| Whether a try will follow, and when | the gateway's retry loop (`failure_retry`: its unfinished mark, not left to the next opening, which the loop records when it gives up) | the gateway keeps `retryOwed` only while this holds, adds `retryAtMs`, and publishes a live change whenever it schedules or gives up |
| What the row says | the window (`model/retry.ts`) | read from the chain's newest try alone; never kept |

The window keeps nothing of its own: every view is folded again from what the
gateway says now, so a stale answer cannot outlive the view that replaced it.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Running
    Running --> Recovered: completes
    Running --> Waiting: fails for a passing reason, a try is left
    Running --> Failed: fails for good, or no try is left
    Running --> Stopped: the person stops it
    Running --> Waiting: the host stops it before the agent has it, a try is left
    Waiting --> NotSent: a newer message or a usage limit leaves it behind, and no try reached the agent
    Waiting --> Running: the gateway sends the next try
    Waiting --> Failed: the person sends a new message, the host declines, or the loop gives up
    Failed --> Waiting: the next opening takes the owed work up again
    Failed --> Failed: the loop finds the chain spent, or the host declines, and records NotResumed
```

| State | Caption above the message | Under the message |
| --- | --- | --- |
| Running, first try | none | nothing |
| Waiting | Retrying in 5 s · try 2 | nothing: the failure is not the end yet |
| Running, a retry | Retrying · try 2 | nothing |
| Recovered | Retried 1 time | nothing |
| Failed, first try | none | Failed · Send again |
| Failed, after retries | none | Failed after 4 tries · Send again |
| Not sent | none | Not sent · Send again |
| Stopped, after retries | Retried 2 times | nothing (Cancelled stays under the reply) |

A failure is said once, under the person's message, in one row with Send
again (Saurav, 2026-12-02); the reply draws no Failed line, and the gateway's
words are the row's tooltip. A sign-in refusal or a usage limit on a first try
keeps its own card instead. Pressing the caption lists each different reason a
try failed, once. The line
above the message is one slot (`MessageCaption`): "Sent by an agent in…" and
"Sent by an app" sit in it too, joined by a dot.

## Bounded rule model

[RetryRow.tla](../../tla/services/sdk/RetryRow.tla) runs every chain of up to
four tries through every ending, with a newer message or a decline at any
point, and with the retry loop giving up and an opening taking it up again.
It checks that the chain never runs past its successors
(`TriesBounded`), is one bubble with at most one failure (`OneRow`), waits
exactly when the gateway will send again (`WaitingIsOwed`), never shows a
failure that will be retried (`NoFailureWhileOwed`), says a failure once no
retry follows (`FinalFailureShown`), says "Not sent" exactly when no try reached
the agent and it was left behind (`NotSentIsTrue`), and leaves a first try that will not be
retried as it always read (`FirstTryQuiet`, `RecoveredMeansRetried`).

It also keeps each try's two scheduling facts
apart: once the chain is spent the retry loop takes the last failure up one
more time, and the SDK records `NotResumed` on it. That edge's stage is
Cancelled, and a status read from the last edge turned the failure into
"Cancelled" about a minute after it was shown. The model carries the newest
try's edges as state: `EndKept` holds the published status to what the try's
result gave whatever edges follow, and `DeclinedIsEnded` holds `NotResumed`
to tries that ended owing work. The SDK's transition table also admits
`NotResumed` on a turn still queued or running that a restart cut off; the
SDK records the cut-off edge first, and the projection's own test covers that
turn staying cancelled, so the model leaves it out.

Negative controls in `scripts/state-docs/probes/retry-row.mjs` show the
failure while a retry waits, forget the chain's bound, wait on a failure a
newer message moved past, publish the history's mark after the loop gave
up, read a try's status from its last edge, record `NotResumed` on a try
that did not end owing work, and say "Not sent" of a message an earlier try gave,
one that will still be sent, or one somebody decided about. Each breaks its rule.

## Where it is tested

- `crates/nessa-projection/tests/projection.rs`: a passing failure is marked
  owed; a sign-in refusal, a spent chain and a failure a newer message moved
  past are not.
- `crates/nessa-projection/tests/projection.rs`: a message left behind before
  the agent had it is marked not sent; one that ran, or a person stopped, is not.
- `crates/nessa-projection/tests/projection.rs`: a failed turn the host
  stops resuming stays failed, with or without a saved result, and a cut-off
  turn stays cancelled.
- `crates/nessa-conversation/tests/conversation/event_read.rs`: a decision
  not to resume an ended turn is `not_resumed` in the event feed, and a
  cancellation only when it is the ending.
- `crates/nessa-conversation/tests/conversation/resumption.rs`: a failure
  waits only while the loop will send a try, with its due time; a failure
  that outlasts its retries stays failed once the loop records `NotResumed`.
- `src/desktop/workspace/model/retry.test.ts`: every chain of up to four tries,
  every ending, owed or not.
- `src/desktop/workspace/adapters/gateway/gateway-views.test.ts`: the fold
  into one message, the hidden failure while owed, and Try again once spent.
- `verification/eval/turns/stories/turn-retried-once-shown-once.ts`: a scripted
  overload that recovers on its second try, checked in the window.
- `verification/eval/turns/stories/turn-not-sent-can-be-sent-again.ts`: a message
  waiting behind a failure is left behind by a newer one, reads "Not sent" in the
  window, and Send again gets it answered.
- `verification/eval/turns/stories/turn-spent-retries-stay-failed.ts`: a
  scripted overload on every try, still "Failed after 4 tries" in the gateway's
  view and in the window after the gateway restarts and runs its exhaustion
  pass.
