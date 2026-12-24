---
id: sdk-stop-recovery
title: Finish an unfinished turn after restart
kind: statechart
status: implemented
summary: "A restarted source with no ending and no live process is given the
  ending its saved facts call for. A captured stop and a finished turn end
  without successors; owed work admits a successor only if no persisted decline
  won first."
parent: sdk
sourceRevision: "3df11577865c8b1339ad44e8d8d5df796c01749e"
sources:
  - crates/nessa-sdk/src/application/agent_execution/agents/resumption.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/scheduling.rs
  - crates/nessa-sdk/tests/application/agent_execution/agents/conformance/resumption.rs
  - crates/nessa-sdk/tests/application/agent_execution/agents/conformance/resumption/canonical_admission.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/validation.rs
  - crates/nessa-sdk/src/domain/agent_execution/executions/entities/invocation_history.rs
  - crates/nessa-conversation/src/application/service/resumption.rs
  - verification/eval/turns/saves.ts
  - docs/adr/done/1034-finish-a-captured-stop-after-restart.md
model:
  spec: tla/services/sdk/StopRecovery.tla
  config: tla/services/sdk/StopRecovery.cfg
diagramLinks: {}
modelCheck:
  sourceRevision: "3df11577865c8b1339ad44e8d8d5df796c01749e"
  checker: tlc-1.7.4
  date: 2026-12-24T05:58:14.554Z
  config: tla/services/sdk/StopRecovery.cfg
  modelDigest: 4030d7ac20513ed878da13c13cc4757ae4a41838ee8ef11142e21315ddf80f52
  states: 180
  held:
    - TypeOK
    - CapturedStopNeverContinued
    - FinishedTurnNeverRunsAgain
    - NoTurnIsLeftWithoutAnEnding
    - DeclineWinsBeforeAdmission
    - SuccessorNeedsSourceEdge
    - FinalStopKeepsCause
  broke: []
  unchecked: []
---
# Finish an unfinished turn after restart

A turn's outcome is saved in steps: the agent's last event, its report, the result, then the ending (the last scheduling edge). A process can die between any two. When the turn has no ending and no live owner in this process, recovery reads what was saved and gives the turn the ending the running agent would have saved.

| What was saved | Ending | Goes on |
| --- | --- | --- |
| A captured stop | Cancelled, with that stop's cause and caller | No for a person's Stop or a session close; yes for the host's shutdown; for a runner stop as for a failure |
| The agent's own outcome, other than cancelled | Settled, `ExecutionSettled` | No. The missing result is saved first |
| A refusal that stopped the turn, and its cancelled result | Settled, `ExecutionSettled` | No |
| A cancelled outcome and no captured stop | Cancelled, `Interrupted` | Yes |
| A failed result and no outcome | Settled, `ExecutionFailed` | When a retry can fix the failure and nothing came after it |
| None of these | Cancelled, `Interrupted` | Yes |

`owed_turns` answers the turns that go on, and `resume_turn` saves their ending before a successor is admitted. A captured person's Stop or session close whose ending is missing is answered too, and resume or decline saves that ending and admits nothing. They do not append NotResumed after a final captured stop. `settle_ended_turns` saves the ending of every other dispatched turn, and a finished turn's result. The gateway calls it before it looks for owed turns. A second restart finds the source settled.

Interrupted or retryable-failure work is different: settlement can precede successor admission. After that save releases the scheduler, a waiting decline can persist NotResumed first. Successor admission reacquires the same scheduler and checks that durable decision before saving anything. If decline won, resume returns NotOwed; it cannot undo the decline. Ordinary input that happens to choose the derived successor ID does not acquire resumption provenance.

```mermaid
stateDiagram-v2
    [*] --> Unfinished: No ending and no live process owner
    Unfinished --> Unfinished: Agent finished and no result / save the result
    Unfinished --> Settled: Save the missing ending
    Settled --> Done: Captured person Stop or session close, finished turn, or final failure
    Settled --> Settled: Owed work declined before successor admission
    Settled --> Continued: Owed cause and no persisted decline / admit successor
    Done --> Done: Later restart / no successor
```

A confirmed gateway Stop command receipt is reconciled by its own gateway owner. This SDK model starts with the captured invocation cause and does not infer it from a command receipt or prove physical provider rollback.

## Model coverage

Direct finite safety model. The process died with nothing of the outcome saved, with the agent's outcome saved, or with the result saved. In each case the restarted source gets an ending. Captured person/session stops, finished turns and final failures terminate without successors; owed work admits a successor only if no persisted decline won first.

Cause classifications are fixed inputs, and an outcome of which nothing was saved reads as Interrupted; exact actors, command-receipt Stop ownership, stable successor request identity, failure backoff, audit retries, provider rollback and source execution effects are separate owners. Terminal states may stutter. This checks the authored design, not the implementation, and claims no liveness.

## Source reconciliation

Reviewed the owning source and regression assertions at `3df11577865c8b1339ad44e8d8d5df796c01749e`. The engine and conversation tests ran at that commit, and TURN-018's two stories killed a real gateway between the saves. The checkpoint covers this page's narrow complete owner narrative; it does not recertify other SDK pages.
