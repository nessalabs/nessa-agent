---
id: desktop-workspace-composer-tray-plan
title: Show the agent's plan in the composer tray
kind: statechart
status: implemented
parent: desktop-workspace
summary: The agent keeps its plan with the nessa-agents update_plan tool; the
  gateway's view carries the newest accepted call as the plan, and the chat
  shows it as a Plan pill above the composer,
  which opens the steps. The person can remove a pill for the visit; it comes
  back when the agent updates the plan or the chat is opened again.
sources:
  - crates/nessa-protocol/src/conversation/plan.rs
  - crates/nessa-conversation/src/mcp_servers/plan_tool.rs
  - crates/nessa-projection/src/projection.rs
  - crates/nessa-projection/tests/plan.rs
  - src/desktop/workspace/model/agent-plan.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
  - src/desktop/workspace/ui/tray/chat-tray.tsx
  - src/desktop/workspace/ui/transcript/transcript.tsx
diagramLinks: {}
---

# Show the agent's plan in the composer tray

Agents are told, in Nessa's system prompt and the nessa-agents skill, to keep
their plan with `update_plan` instead of a todo tool of their own. Each call
gives the whole plan: every step with its status (pending, in_progress, done,
failed or skipped) and, for a failed or skipped step, a one-line note. The
tool checks the shape with `nessa_protocol::conversation::plan::checked` (at
most 64 steps and 16384 bytes, one line of at most 200 characters each) and
refuses anything else by name (`plan_too_long`, `plan_step_text`,
`plan_step_note`, `invalid_request`). It stores nothing.

## Who owns what

- **What a valid plan is** is `plan::checked` in nessa-protocol. The tool
  refuses with it and the projection reads calls with it, so nothing else
  checks a plan.
- **The plan** is the conversation's tool calls, as the gateway keeps every
  call. The projection holds the newest accepted one (`Projection::plan`):
  an `update_plan` call on nessa-agents that completed with arguments
  `checked` accepts, ordered by when each call was first heard. A refused or
  still-running call never replaces the plan before it. The state is kept
  apart from the turns the view lists, so a plan older than the listed turns
  still shows; turns before the window are read for it when the projection is
  built (`seed_plan`). A replacement from the same history carries what
  those turns said (`PlanSeed`), so each turn's events are read for it once. The view carries it as `plan`. Plan calls stay listed
  in `tools`, since every tool part has its row; the window draws them as the
  plan, never as steps. An empty plan, or a finished
  plan once the person has started another turn, shows nothing. Which turns
  count is one rule read from each turn's record (`starts_turn`): the person
  wrote it, or an app did on their behalf, and it is not a steering message,
  a retry, Nessa's own continuation (a background task's result) or another
  agent's message. Whether such a turn came is kept with the plan
  (`superseded`), set from the history when the plan is seeded and when a
  listed turn is let go, so it holds after that turn leaves the window.
- **Whether a step spins** is the turn's: the plan is `running` while its
  turn, or a later one, is queued or running. Once the agent stops, a step
  left in progress is drawn as waiting.
- **Which panel is open and which pills were removed** are the tray's
  (`ComposerTray` in nessa_ui), held in memory only. The tray is keyed by the
  conversation, so opening another chat and coming back shows every pill.
- **The way back to the latest** stays the transcript's. While the tray shows,
  the transcript draws its button in the tray row's right end; with no tray it
  floats on the transcript's foot as before. Moving between the two recreates
  the button. A tray whose pills were all removed takes no room unless the
  button shows in it.

## The plan pill

```mermaid
stateDiagram-v2
  [*] --> None
  None --> Shown: update_plan completes with steps
  Shown --> Shown: a newer update_plan completes
  Shown --> Open: person clicks the pill
  Open --> Shown: Escape, close, click outside, pill clicked again
  Shown --> Removed: × on hover, or Delete on the focused pill
  Open --> Removed: × on hover
  Removed --> Shown: a newer update_plan (new version)
  Removed --> Shown: the chat is opened again (tray remounts)
  Shown --> None: an empty plan, or a finished plan and a new turn
  Removed --> None: an empty plan, or a finished plan and a new turn
```

## The gateway's plan

```mermaid
stateDiagram-v2
  [*] --> NoPlan
  NoPlan --> Accepted: a plan call completes and checked accepts it
  Accepted --> Accepted: a call first heard later completes and is accepted
  Accepted --> Accepted: an older call is reported again (ignored)
  Accepted --> NoPlan: the accepted call is reported again, no longer accepted
  Accepted --> Accepted: its turn leaves the listed window (kept)
  Accepted --> Superseded: a turn the person started comes after it
  Superseded --> Superseded: that turn leaves the listed window (kept)
  Superseded --> Accepted: a later plan call is accepted
```

A pill's `version` is the call that made the plan (`executionId/toolId`), so a
removed pill stays removed only while the plan is the same call.

## Verification

- `nessa-projection/tests/plan.rs` checks the projection exhaustively over
  every conversation of one to three turns (the last running or not) and up
  to three calls placed in turn order, each one of six kinds (an open plan, a
  finished plan, an empty plan, a malformed plan, a refused call, a call to
  another tool): the plan shown is always the newest accepted call, nothing
  shows for an empty plan or for a finished one a later turn followed,
  and `running` holds exactly while the last turn runs. Dropping the finished rule, or letting an empty plan be skipped,
  fails it. Other tests cover the plan outliving the listed turns, a finished
  plan staying hidden when the turn after it leaves the window behind
  steering messages, Codex's wrapped input, a resumed turn and Nessa's own
  continuation.
- nessa_ui's `composer-tray-model.test.ts` checks the removal rule (gone
  exactly while the version is the one removed) and the row's fit, and the
  Storybook play tests cover opening, closing, the "+N" stack and removal.
- `plan.rs` in nessa-protocol tests every status, the trim, the byte bound and
  each refusal; `plan_tool.rs` tests the answer and that the server name is
  the one the view looks for.
- The conversation stress step `agentPlan` drives it through the window: the
  view's plan is done, skipped, pending, the
  pill reads Plan 2/3, the panel lists done, skipped (with its note) and
  pending, no update_plan row shows in the transcript, the scroll button sits
  at the row's end, the × removes the pill and leaves no empty band, and leaving the chat and coming
  back shows it again.
