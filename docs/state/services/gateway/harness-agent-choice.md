---
id: gateway-harness-agent-choice
title: Pick which Kiro agent a chat runs as
kind: statechart
status: implemented
parent: gateway
summary: Kiro ships agents of its own (kiro_default, kiro_planner, kiro_guide),
  offered over ACP as session modes. Nessa lists them as Kiro's models, so the
  model picker is the agent picker; the conversation records the pick like any
  model; every session the chat opens selects it with session/set_mode and is
  refused, never substituted, when Kiro does not offer it or moves off it.
sources:
  - docs/state/tla/services/gateway/HarnessAgentChoice.tla
  - crates/nessa-sdk/src/infrastructure/acp/vendors/kiro/sessions/profile.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-server/src/composition/keyed_profile.rs
  - crates/nessa-server/src/composition/current_agent.rs
  - crates/nessa-sdk/data/models.json
  - src/desktop/model/composer-options.ts
model:
  spec: tla/services/gateway/HarnessAgentChoice.tla
  config: tla/services/gateway/HarnessAgentChoice.cfg
  steps:
    ChooseAgent: The person picks a provider in the model picker; leaving Kiro drops
      a Kiro agent picked for the draft.
    PickHarnessAgent: The person picks one of the Kiro agents agents.list offers as
      Kiro's models.
    Refresh: agents.list answers again; a pick it no longer offers is dropped back
      to Kiro's default agent.
    Create: The first message creates the conversation; a Kiro chat records the
      picked agent as its model, or Kiro's default when none was picked.
    Open: The conversation's session is opened, first or again after parking.
    SessionNew: Kiro answers session/new with the agents it offers and the one it
      started in; an offer without the recorded agent refuses the open.
    KiroApplies: Kiro applies the set_mode the binding sent, moving its session
      onto the requested agent.
    SetModeAcknowledged: Kiro answers session/set_mode; the session is ready only
      if nothing Kiro reported since the request names another agent.
    KiroMoves: Kiro moves the session itself and reports it; while a selection is
      out the report is kept for its answer, once settled any agent but the
      recorded one fails the session.
    RequestChange: The person picks another Kiro agent mid-chat
      (conversation.setModel); the binding sends session/set_mode for it.
    ChangeAcknowledged: Kiro answers the change; the record moves to the new agent
      unless Kiro reported another one since the request, which fails the session.
    ChangeUncertain: The change's answer is lost; the session is failed rather than
      guessed, and the record keeps the old agent.
    Park: The idle session is stopped; the record keeps the agent.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T17:59:43.609Z
  config: tla/services/gateway/HarnessAgentChoice.cfg
  modelDigest: 298605f28b0481b7678bb02dfcba43f810fbd6ae4314796c3bc02807d699251b
  states: 330
  held:
    - TypeOK
    - KiroOnly
    - KiroAlwaysNamed
    - DraftOffered
    - NeverRunsUnchosen
    - RefusedIsNotSubstituted
    - RecordFollowsKiro
    - AgentFixedForLife
    - PickMovesOnlyOnAcknowledgement
  broke: []
  unchecked: []
---
# Pick which Kiro agent a chat runs as

Kiro comes with agents of its own. `kiro_default` is its general coding
agent, `kiro_planner` plans without changing files, and `kiro_guide` answers
questions about Kiro. Kiro offers them over ACP as session modes: `session/new`
answers `modes.availableModes` and `modes.currentModeId`, and
`session/set_mode` moves a session onto one.

Nessa treats the Kiro agent as the chat's model. Kiro routes the actual model
itself, so the one thing a person chooses is which Kiro agent answers. The
catalog lists the three under the provider `kiro`, and everything that already
exists for models does the rest: the model picker shows them under Kiro, the
first message records the pick on the conversation, a reopened chat resumes on
it, and picking another one mid-chat is an ordinary model change. Every session
the conversation opens, the first one and every one after parking or a gateway
restart, selects the recorded agent before it is prompted.

## Who owns what

- **Which Kiro agents exist**: Kiro. A session's `availableModes` is the
  authority; Nessa's catalog (`agents.list` → Kiro's models) is Kiro's
  built-in agents at the pinned version, checked against every session's
  answer.
- **Which agent a chat runs as**: the conversation record, as its model. It
  changes only when a requested change is acknowledged.
- **Which agent a session is in**: the Kiro session. The binding verifies it
  instead of assuming it: an answer to `session/set_mode` may be `{}`, so the
  binding keeps the last agent Kiro reported since it sent the request
  (`current_mode_update`), and holds the answer to that.

## States

| Session | What is true | Leaves on |
| --- | --- | --- |
| closed | No Kiro process for this chat. | Open |
| opening | `session/new` or `session/resume` sent. | SessionNew |
| configuring | Kiro offers the recorded agent; `session/set_mode` sent. | SetModeAcknowledged, KiroMoves, Park |
| ready | The session is in the recorded agent, or moving to a requested one. | KiroMoves to another agent (failed), RequestChange, ChangeAcknowledged, ChangeUncertain (failed), Park |
| refused | Kiro does not offer the recorded agent. Nothing else is started. | Open |
| failed | Kiro moved the session off the recorded agent, or a change's answer was lost. | Open |

```mermaid
stateDiagram-v2
  [*] --> closed
  closed --> opening: Open
  opening --> configuring: SessionNew offers the recorded agent
  opening --> refused: SessionNew without it
  configuring --> ready: set_mode answered, nothing else reported since
  configuring --> failed: set_mode answered after Kiro reported another agent
  ready --> ready: RequestChange then ChangeAcknowledged
  ready --> failed: mode update to another agent
  ready --> failed: ChangeUncertain
  ready --> closed: Park
  configuring --> closed: Park
  refused --> opening: Open
  failed --> opening: Open
```

## Rules

- **KiroOnly**: only a Kiro chat records a Kiro agent.
- **KiroAlwaysNamed**: a Kiro chat always records one; no pick means Kiro's
  default agent.
- **DraftOffered**: the composer only holds a pick the latest `agents.list`
  offered. An older answer's pick that the newer one drops goes back to the
  default rather than being sent.
- **NeverRunsUnchosen**: a ready Kiro session with no change pending is in the
  recorded agent.
- **RecordFollowsKiro**: a ready Kiro session in neither the recorded agent nor
  the one a pending change asked for is one Kiro reported moving, so the
  change's answer fails it.
- **RefusedIsNotSubstituted**: a refused open is one where Kiro did not
  offer the recorded agent; the binding never falls back to another.
- **AgentFixedForLife**: once the conversation exists, the agent it runs on
  (Kiro) never changes.
- **PickMovesOnlyOnAcknowledgement**: the recorded Kiro agent moves only to a
  requested agent Kiro acknowledged.
