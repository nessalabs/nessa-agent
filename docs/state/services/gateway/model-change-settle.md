---
id: gateway-model-change-settle
title: Settle a model change before an agent opens
kind: statechart
status: implemented
parent: gateway
sourceRevision: "ff67259dfc53ee4b15046090402991cf7f310ab7"
summary: The gateway settles each selection against SDK history before admitting
  a turn. An idle conversation can carry its history to a new session when a
  live change is unavailable or safely declined. Retries keep the original mode
  or refusal code.
sources:
  - crates/nessa-conversation-core/src/selection.rs
  - crates/nessa-conversation/src/application/service/moving/handoffs.rs
  - crates/nessa-conversation/src/application/agent_switches.rs
  - crates/nessa-conversation-stores/src/infrastructure/schema.sql
  - crates/nessa-conversation-stores/src/infrastructure/store/agent_switches.rs
  - crates/nessa-conversation/src/application/service/moving/model_changes.rs
  - crates/nessa-conversation/src/application/service/sending/scheduled_messages.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/moving/selection.rs
  - crates/nessa-conversation/src/application/service/creating/opening_resources.rs
  - crates/nessa-conversation/src/application/environment.rs
  - crates/nessa-conversation/src/application/service/sending/mutation.rs
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - crates/nessa-conversation/tests/conversation/mutation_commands.rs
  - crates/nessa-agent-engine/src/agent_execution/commands/mutation.rs
  - crates/nessa-agent-engine/src/agent_execution/sessions/manager.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/storage.rs
  - crates/nessa-agent-engine/src/agent_execution/agents/scheduling.rs
  - crates/nessa-session-view/src/domain/conversation_summary.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ModelChangeSettle.tla
  config: tla/services/gateway/ModelChangeSettle.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-14T21:31:06.038Z
  config: tla/services/gateway/ModelChangeSettle.cfg
  modelDigest: aa8e2c0a1ea58112ff03dcb2e679164586c1738a64bf4249e7c8a2d9774d50e6
  states: 58
  held:
    - TypeOK
    - NoWrongModelOpen
    - AppliedIsAnsweredApplied
    - SettledAgrees
    - HandedOffHasItsSwitch
    - OneInvalidationPerSelection
    - RefusedObservationNeverReplaysControl
    - RefusedObservationSettlesBeforeOpen
    - RetryAnswersAsSettled
  broke: []
  unchecked: []
---
# Settle a model change before an agent opens

A conversation's model is two facts with two keepers. The agent's history
records the model it runs (the SDK's provider identity), and metadata records
the model the gateway committed. An opening prepares its agent from metadata,
and the history refuses one that disagrees: the person sees
`conversation_configuration_changed`.

```mermaid
stateDiagram-v2
    [*] --> Pending: conversation.setModel / request saved pending
    Pending --> Claiming: native call applied / history holds the new model
    Claiming --> Claiming: a turn moved the history / facts read again, claim asked again
    Claiming --> Applied: claim lands / metadata commits the new model
    Claiming --> Owed: attempts run out / answered uncertain, still pending
    [*] --> Handoff: no live control, idle chat with history
    Pending --> Refused: native call declined before effect
    Refused --> Handoff: eligible with history and idle / transfer atomically
    Refused --> Refused: transient preflight failure / retry from saved refusal
    Refused --> NotApplied: ineligible, busy, no history or terminal preflight refusal
    Handoff --> Applied: matching Switch saved / invalidate and commit target mode
    Handoff --> Handoff: history incomplete or unreadable / retry before deciding absence
    Handoff --> Handoff: provider identity mismatch / refuse settlement
    Handoff --> Handoff: app message or named-file nudge without a live session / refuse the message
    Handoff --> Handoff: failed opening / retry release and evidence on the same slot
    Handoff --> NotApplied: release and evidence confirmed, no saved Switch
    Pending --> Owed: native answer lost / answered uncertain
    Owed --> Owed: history incomplete / keep the change pending
    Owed --> Applied: recovery / history holds the new model
    Owed --> Refused: fresh attachment verifies the prior configuration
    Applied --> [*]
    NotApplied --> [*]
```

The gateway answers retries from the request and switch journals together.
A fallback keeps the original native cause and transfers responsibility for
the outcome to the matching switch. Under the history lease the SDK checks
the prior identity before preparing a switch. The opening verifies its
catalog selection and approval mode. Before attachment it records the
execution environment’s bound identity, or checks it against the binding
already saved for a fallback or an interrupted opening. Only a selection owner that
has recorded the request and the prior stop can start the target. Recovery confirms both audit writes
again. A general opening cannot use a pending journal row as authorization.

App messages and named-file nudges require a live session. If the session
has ended, the gateway refuses the message and leaves the switch pending
for a caller that can open a provider.

Saved SDK history decides an acknowledged native change or a switch even
if the offering disappears from the catalogue. Recovery matches the provider
name, model and context before and after the switch against the journal.
A mismatch leaves the selection and approval mode unchanged.

A failed opening tries to record its diagnostic before publishing failure.
Before awaiting issuance, the opening keeps the prepared agent, its history
writer and the switch initiator. If the
writer commits and then panics, the same owner can still close the issued
lease and retry any missing records before settlement. The close records the
switch initiator and `Closed`, even when a different caller starts recovery.
An unanswered release leaves the lease interrupted. A later confirmation
adds cleanup evidence to that lease. If either the diagnostic or the lease
records could not be saved, the slot stays available for retry. Settlement
waits for release and those writes. A terminal retry answers from its own receipt without
reconciling a later selection’s schedule.

For a fresh guarded send or steer, the command coordinator checks the bound
team profile before alignment and the committed runtime after alignment.
It holds the selection lock through admission. An edit during alignment does
not change the profile revision saved with this turn. The service rechecks
the owner and binding before recording that revision. A mismatch in agent
or model settles the command before an attempt. A lost answer replays the
refusal. A previously admitted turn uses its settled command and the original
invocation in SDK history, even while a new switch waits for audit.

A reply sent from a question card also carries the original question ID.
The gateway includes that ID in the command fingerprint. Before an attempt
it checks the current question and Cedar’s decision for the sender. It
rechecks under the summary lock before taking app context or arming
permissions. A replacement before either check settles the command with
no effect. Ordinary messages still answer the waiting question when the
sender qualifies.

The waiting decision names the attempted execution and caller. Enqueue
keeps the lock through the summary write. Native steering releases it
after the SDK saves the input so the provider can ask a new question
before acknowledging the steer. If the decision write fails, the gateway
[checks the saved answer](../../../../design/agent-thread-tools.md)
before accepting another. Both checks compare the expected ID before
repairing any pending answer. A fresh request can answer after complete
history shows no saved input or the SDK proves non-delivery. Uncertain
delivery blocks a second answer and auto-pick. Queue admission or native
injection lets the gateway recover the original text and record time even
when audit failed. An exact retry keeps its original receipt and can repair
a dispatched answer without sending it again.

The SDK may return a prefix on a cold read. Replay, admission checks,
selection recovery and usage-limit classification follow the same history
incarnation through the head seen on the first read. A later append does
not move that target. A stalled or incomplete read, a change of incarnation
or an unknown head leaves the decision unavailable. The scheduler must reach that head before recording
that no usage limit was found or a scheduled execution was never saved.
A read can reach the head while skipping unreadable records. Such a read
cannot establish absence. Recovery keeps the answer binding in place.
A retry first reads the original invalidation receipt, including a recorded
absence. It can finish the matching command cleanup even when history is
unavailable. A display can still show the prefix while it catches up.

## Why each step is there

- **Recovery runs before an opening.** Between the native call and the
  finish, the history may already hold the new model while metadata still
  names the old one. Sends, steers, notes, reads, selection changes and
  startup resumption run recovery first, under the conversation's selection
  lock, so a change whose command has answered is settled before an agent is
  prepared. While the command is still running it holds the live agent, so
  nothing opens another.
- **A lost race is not an uncertain change.** Applying a model invalidates the
  conversation's usage-limit plan with an optimistic claim on its history
  fence. A turn that moved the history between the read and the claim makes
  the claim refuse. That says nothing about the model, so the facts are read
  again and the claim asked again, a bounded number of times. Only running
  out of attempts leaves the change owed to recovery.
- **Recovery follows the history.** The history is what the agent will run;
  metadata is made to agree with it, never the reverse.

## Bounded rule model

One change, up to three claim attempts and two history moves. It checks
that no agent opens on a model its history contradicts, that a change the
agent applied is answered applied while the history moved fewer times than
the attempts allow, and that a settled change leaves metadata naming the
history's model. The model also covers the fallback design for issue #2268.
When fallback preflight fails temporarily, the next attempt resumes preflight
from the saved refusal. The model admits that recovery path and rejects
opening directly from the pending refusal. The model abstracts lease cleanup and
history reads. Their ordering is checked by the [handoff regressions](../../../design/conversation-handoffs.md#recovery-and-admission-ordering).
The source review covered issued lease cleanup and bounded history recovery
for issue #2268. The focused tests cover replay on cold history and a panic
after an issuance write commits. The follow-up also covers
live-only submissions, guarded answer recovery from SDK evidence, bound switch identities, invalidation
replay and usage-limit settlement against cold history. The source checkpoint
covers the reviewed gateway settlement and recovery paths.

The seven negative controls are registered in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs) and
[model-change-settle.mjs](../../../../scripts/state-docs/probes/model-change-settle.mjs).
