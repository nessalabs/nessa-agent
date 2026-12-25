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
sourceRevision: "0ce66753559e86dab308f13d8337228ba79103e5"
sources:
  - crates/nessa-agent-engine/src/agent_execution/agents/resumption.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs
  - crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/resumption.rs
  - crates/nessa-agent-engine/tests/application/agent_execution/agents/conformance/resumption/canonical_admission.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/validation.rs
  - crates/nessa-agent-ports/src/agent_execution/agents/saved_turns.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
  - verification/eval/turns/saves.ts
  - docs/adr/done/1034-finish-a-captured-stop-after-restart.md
model:
  spec: tla/services/sdk/StopRecovery.tla
  config: tla/services/sdk/StopRecovery.cfg
diagramLinks: {}
modelCheck:
  sourceRevision: "0ce66753559e86dab308f13d8337228ba79103e5"
  checker: tlc-1.7.4
  date: 2026-12-25T01:21:17.808Z
  config: tla/services/sdk/StopRecovery.cfg
  modelDigest: aa346b2f31c5b9af7beceda338862967b15c037214ff5f15fadf561a81937d23
  states: 165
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

A turn's outcome is saved in steps: the agent's report and last event, the result, then the ending (the last scheduling edge). The ending of a turn that a captured stop cut is saved together with its result, so the stop's cause is never lost between them. A process can die between any two steps. When a turn has no ending and no live owner in this process, recovery reads what was saved and gives the turn the ending the running agent would have saved.

| What was saved | Ending | Goes on |
| --- | --- | --- |
| A policy's refusal of a tool that stopped the turn | The one the rows below give | No, whatever else was saved |
| A captured stop, and no failed result unless a person's Stop or a session close was captured | Cancelled, with that stop's cause and caller | No for a person's Stop or a session close; yes for the host's shutdown; for a runner stop as for a failure |
| The agent's outcome, other than cancelled, a refusal, a result that says how the turn ended, or a failed result after the agent said cancelled | Settled, `ExecutionSettled` | No |
| A failed report or result, and no outcome, not even cancelled | Settled, `ExecutionFailed` | When a retry can fix the failure, nothing came after it, and the host's shutdown had not stopped it |
| A cancelled result, and no captured stop: the agent's own answer | Settled, `ExecutionSettled` | No |
| Only that the turn was cut, by a cancelled or closed report or a cancelled last event, which does not say who asked for it | Cancelled, `Interrupted` | Yes |
| None of these | Cancelled, `Interrupted` | Yes |

The host calls `agent.recovery().settle()` each time it opens a session, before it asks what is owed. It saves the missing result that the report and last event give, then the ending, of each turn that does not go on: one the agent had finished, one a policy had stopped, and one whose failure no retry can fix or that a later message left behind. `recovery().list()` answers the messages that go on, and `resume` saves what is missing, the failed result and its ending too, before a successor is admitted. A captured person's Stop or session close whose ending is missing gets that ending too, from the same call, or from a resume or decline that comes first and admits nothing. They do not append NotResumed after a final captured stop. A second restart finds the source settled.

Two rarer cases end the same way as in the running agent (EMBED-033 of the [agent API plan](../../../../design/features/agents/agent-api.md)). When a turn hit a usage limit and the process died before it stopped the turns waiting behind it, those are held and get the ending Cancelled, `RunnerStopped`. And a turn whose start failed before it was dispatched, with that result saved and no ending, gets the ending Settled, `DispatchFailed`.

A host that reads the history before it is opened sees such a turn as not ended yet, so a report waiting on it waits for the opening.

Interrupted or retryable-failure work is different: settlement precedes successor admission. Resume holds the scheduler over both, so a decline comes before all of it or after. If decline won, resume returns NotOwed and cannot undo it; if resume won, decline changes nothing. The model also allows a decline between the two, which is wider than the code. Ordinary input that happens to choose the derived successor ID does not acquire resumption provenance.

```mermaid
stateDiagram-v2
    [*] --> Unfinished: No ending and no live process owner
    Unfinished --> Unfinished: The report says how it ended and no result / save the result
    Unfinished --> Settled: Save the missing ending
    Settled --> Done: Captured person Stop or session close, finished turn, or final failure
    Settled --> Settled: Owed work declined before successor admission
    Settled --> Continued: Owed cause and no persisted decline / admit successor
    Done --> Done: Later restart / no successor
```

A stop that is confirmed to a person is saved in the session before the answer, so opening the session finishes it. The gateway keeps no second way of doing that. While a stop's answer is unconfirmed the gateway does not resume the message. This SDK model starts with the captured invocation cause and does not infer it from a command receipt or prove physical provider rollback.

## Model coverage

Direct finite safety model. The process died with nothing of the outcome saved, with the agent's outcome saved, or with the result saved. In each case the restarted source gets an ending. Captured person/session stops, finished turns and final failures terminate without successors; owed work admits a successor only if no persisted decline won first.

Cause classifications are fixed inputs, and an outcome of which nothing was saved reads as Interrupted; exact actors, command-receipt Stop ownership, stable successor request identity, failure backoff, audit retries, provider rollback and source execution effects are separate owners. Terminal states may stutter. This checks the authored design, not the implementation, and claims no liveness.

## Source reconciliation

Reviewed the owning source and regression assertions at `0ce66753559e86dab308f13d8337228ba79103e5`. The engine and conversation tests ran at that commit, and TURN-020's three stories killed a real gateway between the saves. The checkpoint covers this page's narrow complete owner narrative; it does not recertify other SDK pages.
