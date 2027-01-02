---
id: sdk-runtime-usage-limit-continuation
title: Usage limits and scheduled continuation
kind: statechart
status: implemented
summary: A usage limit ends the turn; an enabled gateway preference may schedule
  one later continuation.
sourceRevision: "54a40d797454c8edfebd4a04e72069e47e9d350d"
parent: sdk-runtime
sources:
  - crates/nessa-agent-ports/src/agent_execution/agents/error.rs
  - crates/nessa-agent-ports/src/agent_execution/agents/faults.rs
  - crates/nessa-agent-ports/src/agent_execution/agents/saved_turns.rs
  - crates/nessa-conversation/src/application/service/sending/scheduled_messages.rs
  - crates/nessa-conversation/src/domain/scheduled_message.rs
  - crates/nessa-conversation-stores/src/infrastructure/scheduled_messages.rs
  - docs/design/usage-limit-continuation.md
diagramLinks: {}
model:
  spec: tla/services/sdk/UsageContinuation.tla
  config: tla/services/sdk/UsageContinuation.cfg
modelCheck:
  sourceRevision: "aa91831b5331d3461969f6a7be723a6d3325f29b"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:45.635Z
  config: tla/services/sdk/UsageContinuation.cfg
  modelDigest: 827f83bc18d33adba3fc6fd6437c4fc21a50441afed7432c572b44bc88db972f
  states: 9
  held:
    - TypeOK
    - SubmissionNeedsFence
    - CancellationBeforeEffect
    - DeliveryNeedsAttempt
    - FenceNeedsLease
  broke: []
  unchecked: []
---
# Usage limits and scheduled continuation

A recognized provider usage limit ends the current turn. It does not use ordinary SDK failure backoff to keep retrying that blocked work. With the gateway preference enabled and a future reset time, the conversation service can save one later continuation for that causal turn. The preference defaults off.

The scheduled-message store owns the due time, cancellation and submission lease. The continuation still passes through ordinary command admission with the original turn's initiation, so current access and deletion checks apply. A saved schedule does not grant permission to send.

```mermaid
stateDiagram-v2
    [*] --> LimitObserved: Saved blocking usage-limit result
    LimitObserved --> NoSchedule: Preference off or no eligible future reset
    LimitObserved --> Scheduled: Accept one causal continuation and audit
    Scheduled --> Delivering: Due / claim row
    Delivering --> Scheduled: Defer or move due time before submit fence
    Scheduled --> Cancelled: Preference off, deletion or selection invalidation
    Delivering --> Cancelled: Cancellation wins before submit fence
    Delivering --> Submitting: Commit exact command evidence and leased fence
    Submitting --> Submitting: Retry recovery under lease / retain command identity
    Submitting --> Delivered: Saved execution or dispatched command confirmed
    Submitting --> Refused: Terminal refusal or confirmed no-effect retirement
    Submitting --> Unconfirmed: Original command interrupted without saved execution
    note right of Submitting
        Caller loss does not authorize a second submission.
        Disabling the preference must reconcile command evidence.
        Deletion scrubs payload while retaining recovery evidence.
    end note
```

## Recovery and cancellation

A submitting row can outlive the process or caller. Recovery checks the saved execution and original command receipt before considering delivery. An unread execution leaves recovery pending. A retryable failure or uncommitted outcome keeps the row submitting with bounded retry timing; it does not mint another execution identity. A crash while a row is being sent ends like a retryable failure: this process lets go of the row, and sends it again after a wait under the same identity. An interrupted command is recorded as unconfirmed rather than submitted again.

Turning the preference off cancels scheduled or delivering rows. A submitting row needs its lease and command evidence reconciled: a dispatched command remains delivered, an attempted command can remain unconfirmed, and an unattempted command can be durably refused before effect. A model or agent selection invalidates the exact causal limit. A later limit remains eligible; replaying the old selection request does not cancel it. Deletion removes prompt and payload identifiers while preserving the non-content command evidence needed for recovery.

The diagram follows one continuation row, not the preference command or the running provider. The full [ordering table and regression mapping](../../../../design/usage-limit-continuation.md#state) distinguish restart, preference changes, model changes, audit failures and submission races. Provider classification is also bounded there: an arbitrary HTTP 429 or diagnostic string is not enough to select this lifecycle.

## Further reading

[Scheduling owner](../../../../../crates/nessa-conversation/src/application/service/sending/scheduled_messages.rs) · [Durable row adapter](../../../../../crates/nessa-conversation-stores/src/infrastructure/scheduled_messages.rs) · [Design and evidence](../../../../design/usage-limit-continuation.md)

## Model coverage

Direct model: One eligible causal schedule, cancellation versus leased submit fence, retained command identity and interrupted outcome.

The finite model checks safety only. Preference defaults, real clock/reset classification, multiple causal turns, payload scrubbing, lease expiry SQL and ordinary admission policy are outside this model. Terminal states may stutter; no eventual completion or implementation proof is claimed.

This is a scoped source review at `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. It adds the stated abstraction and does not refresh all earlier narrative claims. Existing page checkpoints are retained where present; reading regression sources is not a test run.
