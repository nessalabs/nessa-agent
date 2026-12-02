---
id: desktop-workspace-composer-tray-plan
title: Show the agent's plan in the composer tray
kind: statechart
status: implemented
parent: desktop-workspace
summary: The agent keeps its plan with the nessa-agents update_plan tool; the
  chat shows the newest successful call as a Plan pill above the composer,
  which opens the steps. The person can remove a pill for the visit; it comes
  back when the agent updates the plan or the chat is opened again.
sources:
  - crates/nessa-conversation/src/mcp_servers/plan_tool.rs
  - src/desktop/workspace/model/agent-plan.ts
  - src/desktop/workspace/model/agent-plan.test.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
  - src/desktop/workspace/ui/tray/conversation-tray.tsx
  - src/desktop/workspace/ui/transcript/transcript.tsx
diagramLinks: {}
---

# Show the agent's plan in the composer tray

Agents are told, in Nessa's system prompt and the nessa-agents skill, to keep
their plan with `update_plan` instead of a todo tool of their own. Each call
gives the whole plan: every step with its status (pending, in_progress, done,
failed or skipped) and, for a failed or skipped step, a one-line note. The
tool checks the shape (at most 64 steps, one line of at most 200 characters
each) and refuses anything else by name (`plan_too_long`, `plan_step_text`,
`plan_step_note`, `invalid_request`). It stores nothing.

## Who owns what

- **The plan** is the conversation's tool calls, as the gateway keeps every
  call. The window derives it on each view (`agentPlan`): the newest call to
  nessa-agents `update_plan` that completed and whose steps read well, by turn
  order and then call order. A refused or still-running call never replaces
  the plan before it. An empty plan, or a finished plan once the person has
  started another turn, shows nothing.
- **Whether a step spins** is the turn's: the plan is `running` while its
  turn, or a later one, is queued or running. Once the agent stops, a step
  left in progress is drawn as waiting.
- **Which panel is open and which pills were removed** are the tray's
  (`ComposerTray` in nessa_ui), held in memory only. The tray is keyed by the
  conversation, so opening another chat and coming back shows every pill.
- **The way back to the latest** stays the transcript's. While the tray shows,
  the transcript draws its button in the tray row's right end; with no tray it
  floats on the transcript's foot as before.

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

A pill's `version` is the call that made the plan (`executionId/toolId`), so a
removed pill stays removed only while the plan is the same call.

## Verification

- `agent-plan.test.ts` checks the selector exhaustively over every
  conversation of up to three turns (each running or not) and up to three
  calls, each one of six kinds (an open plan, a finished plan, an empty plan,
  a malformed plan, a refused call, a call to another server): the plan shown
  is always the newest valid call, nothing shows for an empty plan or for a
  finished one a later turn followed, and `running` holds exactly when its
  turn or a later one runs.
- nessa_ui's `composer-tray-model.test.ts` checks the removal rule (gone
  exactly while the version is the one removed) and the row's fit, and the
  Storybook play tests cover opening, closing, the "+N" stack and removal.
- `plan_tool.rs` tests every status, an empty plan and each refusal.
- The conversation stress step `agentPlan` drives it through the window: the
  pill reads Plan 2/3, the panel lists done, skipped (with its note) and
  pending, no update_plan row shows in the transcript, the scroll button sits
  at the row's end, the × removes the pill, and leaving the chat and coming
  back shows it again.
