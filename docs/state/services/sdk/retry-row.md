---
id: sdk-retry-row
title: Show a message the gateway retries as one row
kind: statechart
status: implemented
parent: sdk
summary: A turn that failed for a passing reason is sent again by the gateway,
  up to three more times. The chat shows the person's message once, with one
  line above it that says where the retries stand, and at most one failure.
sources:
  - docs/state/tla/services/sdk/RetryRow.tla
  - crates/nessa-sdk/src/application/agent_execution/agents/resumption.rs
  - crates/nessa-sdk/src/domain/agent_execution/executions/value_objects/resumption.rs
  - crates/nessa-conversation/src/application/service/resumption.rs
  - crates/nessa-projection/src/projection.rs
  - crates/nessa-gateway/src/product/conversation.rs
  - src/desktop/workspace/model/retry.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
  - src/desktop/workspace/ui/transcript/message-caption.tsx
diagramLinks: {}
model:
  spec: tla/services/sdk/RetryRow.tla
  config: tla/services/sdk/RetryRow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T05:40:02.843Z
  config: tla/services/sdk/RetryRow.cfg
  modelDigest: 2e54208cd34e43c78f50507028fdb507105caf55c9975c669dc3898f28a13a0e
  states: 42
  held:
    - TypeOK
    - TriesBounded
    - OneRow
    - WaitingIsOwed
    - NoFailureWhileOwed
    - FinalFailureShown
    - FirstTryQuiet
    - RecoveredMeansRetried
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
| Whether an ended turn will be sent again | the history's owed rule (`owed_turn_ids`), with a successor left in the chain | published as `retryOwed`; a usage limit or a sign-in refusal is never marked |
| When the next try is due | the gateway's retry loop (`FailureBackoff`, the unfinished mark) | added as `retryAtMs` on the owed turn when the view is published |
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
    Waiting --> Running: the gateway sends the next try
    Waiting --> Failed: the person sends a new message, or the host declines
```

| State | Caption above the message | Under the reply |
| --- | --- | --- |
| Running, first try | none | the reply as it streams |
| Waiting | Retrying in 5 s · try 2 | nothing: the failure is not the end yet |
| Running, a retry | Retrying · try 2 | the reply, every try's parts in order |
| Recovered | Retried 1 time | the reply |
| Failed, first try | none | Failed, the gateway's words |
| Failed, after retries | Failed after 4 tries | Failed, the last words, Try again |
| Stopped, after retries | Retried 2 times | Cancelled |

Pressing the caption lists each different reason a try failed, once. The line
above the message is one slot (`MessageCaption`): "Sent by an agent in…" and
"Sent by an app" sit in it too, joined by a dot.

## Bounded rule model

[RetryRow.tla](../../tla/services/sdk/RetryRow.tla) runs every chain of up to
four tries through every ending, with a newer message or a decline at any
point. It checks that the chain never runs past its successors
(`TriesBounded`), is one bubble with at most one failure (`OneRow`), waits
exactly when the gateway will send again (`WaitingIsOwed`), never shows a
failure that will be retried (`NoFailureWhileOwed`), says a failure once no
retry follows (`FinalFailureShown`), and leaves a first try that will not be
retried as it always read (`FirstTryQuiet`, `RecoveredMeansRetried`).

Negative controls in `scripts/state-docs/probes/retry-row.mjs` show the
failure while a retry waits, forget the chain's bound, and wait on a failure a
newer message moved past. Each breaks its rule.

## Where it is tested

- `crates/nessa-projection/tests/projection.rs`: a passing failure is marked
  owed; a sign-in refusal, a spent chain and a failure a newer message moved
  past are not.
- `src/desktop/workspace/model/retry.test.ts`: every chain of up to four tries,
  every ending, owed or not.
- `src/desktop/workspace/adapters/gateway/gateway-views.test.ts`: the fold
  into one message, the hidden failure while owed, and Try again once spent.
- The conversation stress `retryRow` step: a scripted overload that recovers
  on its second try, checked in the window.
