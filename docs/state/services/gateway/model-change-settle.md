---
id: gateway-model-change-settle
title: Settle a model change before an agent opens
kind: statechart
status: implemented
parent: gateway
summary: A model change is pending from before its native call until it is
  finished, and no agent opens while it is pending. Finishing an applied change
  retries its optimistic usage-limit claim when a turn moved the history, so a
  lost race is never answered as an uncertain change.
sources:
  - crates/nessa-conversation/src/application/service/model_changes.rs
  - crates/nessa-conversation/src/application/service/scheduled_messages.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ModelChangeSettle.tla
  config: tla/services/gateway/ModelChangeSettle.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T09:08:31.576Z
  config: tla/services/gateway/ModelChangeSettle.cfg
  modelDigest: 5ec68abc361f42cad409aa9a4aeaf9e1635fa0704335ddbcbb9c6f908adbfae7
  states: 32
  held:
    - TypeOK
    - NoWrongModelOpen
    - AppliedIsAnsweredApplied
    - SettledAgrees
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
    Pending --> NotApplied: native call refused before any effect
    Pending --> Owed: native answer lost / answered uncertain
    Owed --> Applied: recovery / history holds the new model
    Owed --> NotApplied: recovery / history holds the old model
    Applied --> [*]
    NotApplied --> [*]
```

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
history's model. The negative controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs):
opening without settling a pending change, and giving up on the first refused claim.
