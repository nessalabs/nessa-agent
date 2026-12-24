---
id: "sdk-scheduling"
title: "Submission scheduling and recovery"
kind: "statechart"
status: "implemented"
summary: "Nessa keeps each accepted input's original ID, content, caller and
  delivery mode."
sourceRevision: "ff67259dfc53ee4b15046090402991cf7f310ab7"
parent: "sdk"
sources:
  - "crates/nessa-agent-domain/src/agent_execution/executions/value_objects/sched\
    uling.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/resumption.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/submissions.rs"
  - "crates/nessa-agent-ports/src/agent_execution/sessions/storage.rs"
  - "crates/nessa-agent-engine/src/agent_execution/sessions/manager.rs"
  - "crates/nessa-agent-ports/src/agent_execution/sessions/validation.rs"
  - "crates/nessa-agent-ports/src/agent_execution/sessions/records.rs"
  - "crates/nessa-acp/src/sessions/binding.rs"
  - "crates/nessa-acp/src/executions/worker.rs"
  - "crates/nessa-agent-ports/tests/application/agent_execution/sessions/steering_position.rs"
  - "crates/nessa-acp/tests/acp/contracts/images.rs"
  - "crates/nessa-acp/tests/acp/contracts/input_files.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/coordination.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/scheduling.rs"
  - "crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/resu\
    mption.rs"
  - "crates/nessa-sdk/docs/agent_execution/scheduling.md"
  - "crates/nessa-agent-engine/tests/application/agent_execution/scheduling/retries.rs"
diagramLinks: {}
model:
  spec: tla/services/sdk/Scheduling.tla
  config: tla/services/sdk/Scheduling.cfg
modelCheck:
  sourceRevision: "719dfce93892e09dcb95e86a060b6d2f42c8f3cc"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:46.335Z
  config: tla/services/sdk/Scheduling.cfg
  modelDigest: c8d24f3319ec656576a94c09f1437d02733f642e6100c02706aff4be528ba614
  states: 81
  held:
    - TypeOK
    - FallbackNeedsNonConsumption
    - DispatchNeedsDurability
    - ReceiptNeedsRetirement
    - UnknownDoesNotQueue
    - RecoveryNeedsExactIdentity
    - InjectedNotSecondInvocation
  broke: []
  unchecked: []
---
# Submission scheduling and recovery

Nessa keeps each accepted input's original ID, content, caller and delivery mode. Up to 64 inputs can wait while the agent is busy or starting. Boundary steering gets priority over ordinary waiting inputs without interrupting active work. For example, it can put your correction ahead of ordinary follow-ups once the current invocation finishes.

Retrying the same input can join its existing receipt or recover a retained result. Changing its content, caller or mode conflicts with that identity. If previous delivery cannot be safely resolved, Nessa refuses replay. A turn cut off by a restart, stopped by the gateway's own shutdown, or ended by a failure a retry can fix (the provider or its connection failed), is owed: the gateway queues a successor turn that tells the agent why the turn stopped and repeats the request, so the model checks what is done and carries on or says it is finished. After a restart that happens when the gateway starts again; after a failure, after a backoff that doubles with each failure in a row. A turn the agent had finished when the process ended is never sent again: before anything else is asked, recovery saves its result and `ExecutionSettled` ending (`Agent::settle_finished_turns`). A steer that waited in the queue is sent like a queued message unless a later message ran, and then only its ending is recorded. A person's stop and a failure a retry cannot fix (a refusal, a sign-in the provider needs) stay final, and so does the gateway's own decision not to resume a turn (`NotResumed`). That decision is recorded after the turn's ending edge and is about its owed work only: how the turn ended is read from the ending edge (`InvocationRecord::ending`), so a failure that is not resumed is still shown as a failure ([retry row](retry-row.md)). Native steering falls back only when the agent explicitly confirms it did not consume the input; a timeout does not authorize fallback.

```mermaid
stateDiagram-v2
    [*] --> Queued: Save submitted input and record time
    Queued --> Queued: Queue admission / retain membership
    Queued --> Running: Dispatched / select invocation slot
    Queued --> Cancelled: Withdrawn, SessionClosed, RunnerStopped, Suspended or Interrupted
    Queued --> Settled: DispatchFailed / retain steering delivery evidence on failure
    Running --> Settled: ExecutionSettled or ExecutionFailed
    Running --> Cancelled: Local cancellation edge, Suspended or Interrupted
    Cancelled --> Cancelled: NotResumed, only after Suspended, Interrupted or RunnerStopped
    Settled --> Cancelled: NotResumed, only after ExecutionFailed or DispatchFailed
    note right of Queued
        Suspended or Interrupted leaves the work owed, and so does a
        failure a retry can fix: resume_turn queues a successor,
        at most three in a row.
        NotResumed is the host's final no.
        A person's stop or a session close already captured on a
        Queued or Running turn is recorded as that edge and not continued.
    end note
    Queued --> Injected: Provider accepts steering / retain target and record time
    note right of Injected
        Target execution owns output and eventual settlement.
        Injection is not a second completed invocation.
    end note
    note right of Cancelled
        Local cancellation does not prove provider rollback.
        Later provider evidence remains a separate fact.
    end note
```

## Recovering an answer

The initial `Queued` edge records input before queue admission or native
steering. To recover a question’s answer, the gateway asks the SDK for
[delivery evidence](../../../../crates/nessa-sdk/docs/agent_execution/scheduling.md#reading-delivery-evidence)
for that execution. The SDK returns the input together with the admission
or injection record time if known. A failed steer retains whether it
stopped before handoff or could have reached the provider. Its stop cause
and the acknowledgement of any audit write remain separate.

ACP releases the host lock on both handoff and early refusal. A typed
pre-send failure establishes non-delivery. A lost reply after sending
leaves delivery uncertain. Restoration and later settlement updates
reject uncertainty paired with non-delivery or confirmed injection,
including when a cleanup failure wraps the original error.

The #2268 review covers submission evidence and the steering
edges above. The existing model abstracts timestamps and audit failures.
This source review covers the saved delivery evidence used by guarded answer
recovery, including failures before provider handoff and validation on restore.

## Steering configuration admission

| Operation phase | Configuration owner and refusal boundary | Regression |
| --- | --- | --- |
| Exact saved steering retry | Recover the original identity/receipt before current configuration checks. | `native_approval_next_turn_accepts_active_pin_and_recovers_retry` |
| Fresh native steering | The same operation-selected configured provider supplies capabilities and approval mode: NextTurn retains A; SubsequentResponses uses acknowledged B. A mode mismatch is `ApprovalModeChanged` before saving or native dispatch. | `native_approval_next_turn_accepts_active_pin_and_recovers_retry`, `native_approval_next_turn_refuses_selected_only_pin`, `native_approval_subsequent_responses_uses_selected_pin` |
| Direct acknowledged preset control during native execution | Normalize only the active binding's approval component before native dispatch, preserving its model/capabilities/effort; publish on verified ACK. The model operation alone chooses NextTurn vs SubsequentResponses, while the lifecycle owns replacement under Scheduler. Initial steering-only fix regressed four direct-preset cases; old production passed all four. | `native_direct_approval_ack_accepts_new_pin`, `native_direct_approval_ack_refuses_old_pin`, `native_direct_approval_after_next_turn_preserves_active_model`, `native_direct_approval_after_next_turn_refuses_old_pin` |
| Explicit nonconsumption / independent queued fallback | Current configured B must admit capabilities and the submitter's required mode before queue ownership, dispatch or QueueAdmitted. The attempted steering record can already be saved. Queue audit mode/model/effort and original actor describe B. | `native_approval_prompt_required_refuses_active_only_pin`, `native_approval_prompt_required_records_current_queue_binding`, `native_approval_finished_target_refuses_active_only_pin`, `native_approval_foreign_initiator_queues_at_selected_mode` |

A blocking usage limit is not ordinary failure-backoff work. The gateway may create an opt-in [scheduled continuation](runtime/usage-limit-continuation.md) for a future reset; it has a separate durable row and submission lease. The latest saved blocking limit also prevents ordinary resumption of later runner-stopped work behind it.

## Further reading

[Source](../../../../crates/nessa-agent-domain/src/agent_execution/executions/value_objects/scheduling.rs) · [Related source](../../../../crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs) · [Related tests](../../../../crates/nessa-agent-engine/tests/application/agent_execution/scheduling/retries.rs)

## Model coverage

Direct model: One immutable submission binding; save before dispatch, explicit nonconsumption before steering fallback, and retirement before receipt publication.

The finite model checks safety only. Queue capacity and reordering, input bytes/caller equality (assumed exact binding), successor backoff, Cedar admission, native execution output and concurrent distinct submissions. Terminal states may stutter; no eventual completion or implementation proof is claimed.

This is a scoped source review at `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. It adds the stated abstraction and does not refresh all earlier narrative claims. Existing page checkpoints are retained where present; reading regression sources is not a test run.

The bounded scheduler also selects an exact or conflicting retry of the same retained submission. Only the exact binding recovers its receipt. Native acknowledgement records injection into the existing target, without allocating a second invocation; timeout still never permits fallback. Save acknowledgement and accepted-owner retirement are separate from queue membership and receipt publication.

## Latest source reconciliation

Reconciled this owner narrative against `719dfce93892e09dcb95e86a060b6d2f42c8f3cc` after the incoming source changes from `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. The incoming source review at `a831b60b01231b226826405540e86ac370194682` and its narrative are preserved; the new checkpoint includes the current-context boundary, captured final Stop settlement and decline-before-successor admission changes. Existing save, provenance, handoff and preparation explanations were checked for agreement with their unchanged or explicitly revised owners. Historical test discussion retains its original scope; no product suite was executed here.

[Unfinished turn recovery](stop-recovery.md) models the missing final edge, what the saves before it say about the turn, and the scheduler decision that lets a persisted decline win before successor admission. It does not replace gateway command-receipt recovery or physical cleanup.
