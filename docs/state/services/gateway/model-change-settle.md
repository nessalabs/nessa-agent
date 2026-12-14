---
id: gateway-model-change-settle
title: Settle a model change before an agent opens
kind: statechart
status: implemented
parent: gateway
sourceRevision: "626ab8f52b56beefe726e277a961f6a549d70206"
summary: The gateway settles each selection against SDK history before admitting
  a turn. An idle conversation can carry its history to a new session when a
  live change is unavailable or safely declined. Retries keep the original mode
  or refusal code.
sources:
  - crates/nessa-conversation-core/src/selection.rs
  - crates/nessa-conversation/src/application/service/handoffs.rs
  - crates/nessa-conversation/src/infrastructure/store/agent_switches.rs
  - crates/nessa-conversation/src/application/service/model_changes.rs
  - crates/nessa-conversation/src/application/service/scheduled_messages.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/opening_resources.rs
  - crates/nessa-conversation/src/application/environment.rs
  - crates/nessa-conversation/src/application/service/mutation.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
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
    Handoff --> Handoff: history incomplete / retry before deciding absence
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
the outcome to the matching switch. The handoff checks model and approval
mode before attachment. Only a selection owner that has recorded the request
and the prior stop can start the target. Recovery confirms both audit writes
again. A general opening cannot use a pending journal row as authorization.

Saved SDK history decides an acknowledged native change or a switch even
if the offering disappears from the catalogue. A failed opening tries to record its
diagnostic before publishing failure. Before awaiting issuance, the opening
keeps the prepared agent, its history writer and the switch initiator. If the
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

The SDK may return a prefix on a cold read. Replay, admission checks and
selection recovery follow the same history incarnation through the head
seen on the first read. A later append does not move that target. A stalled
or incomplete read, a change of incarnation or an unknown head leaves the
decision unavailable. A display can still show the prefix while it catches up.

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
after an issuance write commits.

The seven negative controls are registered in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs) and
[model-change-settle.mjs](../../../../scripts/state-docs/probes/model-change-settle.mjs).
