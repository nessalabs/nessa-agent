---
id: desktop-workspace-composer-tray-plan
title: Show the agent's plan in the composer tray
kind: statechart
status: implemented
parent: desktop-workspace
summary: The agent keeps its plan with the nessa-agents update_plan tool,
  which checks it and records it in the conversation's saved history; the
  gateway's view reads that record as the plan, and the chat shows it as a
  Plan pill above the composer, which opens the steps. The person can remove
  a pill for the visit; it comes back when the agent updates the plan or the
  chat is opened again.
sources:
  - crates/nessa-protocol/src/conversation/plan.rs
  - crates/nessa-conversation/src/mcp_servers/plan_tool.rs
  - crates/nessa-conversation/src/application/service/plans.rs
  - crates/nessa-sdk/src/application/agent_execution/sessions/plans.rs
  - crates/nessa-sdk/src/infrastructure/session_storage/snapshot/plans.rs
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
most 64 steps, one line of at most 200 characters each) and the size with
the session record's own bound (`PlanSteps::MAX_BYTES`, 16384 bytes of the
encoded steps), and refuses anything else by name (`plan_too_long`,
`plan_step_text`, `plan_step_note`, `invalid_request`).

```text
update_plan ──checked──▶ admit (Cedar plan.write) ──record_plan──▶ SessionChange::Plan
    ──fold──▶ SessionSnapshot::plan ──projection reads──▶ view.plan ──▶ Plan pill
```

## Who owns what

- **What a valid plan is** is `plan::checked` in nessa-protocol. The tool
  refuses with it, and the projection reads the saved steps back through it.
- **The plan** is the `update_plan` handler's. It admits the call as an
  agent tool of the turn (Cedar `plan.write`: any turn of the owner's agent
  in the owner's live conversation) and records the accepted plan with
  `SessionManager::record_plan`, under the conversation's evidence lock, as
  one `SessionChange::Plan`. The fold keeps the newest in
  `SessionSnapshot::plan` (its turn, a sequence counting from 1, and the
  steps as JSON). Read back, a plan whose turn the history does not hold, or
  that is not the next in sequence, is corrupt. The plan is saved history:
  it does not depend on which turns the view lists, and nothing re-derives it
  from tool calls.
- **Whether the plan shows** is the projection's, read from the record and
  the turns: an empty plan shows nothing, and a finished plan shows nothing
  once a turn the person started comes after the plan's own. Which turns
  count is one rule read from each turn's record (`starts_turn`): the person
  wrote it, or an app did on their behalf, and it is not a steering message,
  a retry, Nessa's own continuation (a background task's result) or another
  agent's message. The turns after the plan's are read newest first when the
  view is built and stop at the first such turn; a turn heard live is noted
  as it is folded, and kept (`superseded`) when it leaves the window. Plan
  calls stay listed in `tools`, since every tool part has its row; the window
  draws them as the plan, never as steps.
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
  NoPlan --> Recorded: update_plan is checked, admitted and recorded
  Recorded --> Recorded: a later update_plan is recorded (sequence + 1)
  Recorded --> Recorded: its turn leaves the listed window (kept)
  Recorded --> Superseded: a turn the person started comes after it
  Superseded --> Recorded: a later update_plan is recorded
```

A refused call records nothing, so it never replaces the plan before it. A
pill's `version` is the record that made the plan (`executionId/sequence`), so
a removed pill stays removed only while the plan is the same record.

## Verification

- `nessa-projection/tests/plan.rs` checks the projection exhaustively over
  every conversation of one to four turns, each later turn one the person
  started, Nessa's continuation, a retry or a steering message, with no plan
  or an open, finished or empty plan on any turn, and the last turn running
  or not: the plan shows exactly when the record has steps and is open, or
  finished with no turn the person started after its own, and `running`
  holds exactly while the last turn runs. Dropping the finished rule, the
  scan of later turns, or the empty rule each fails it. Other tests cover the
  record being the plan whatever its call's arguments say, the plan
  outliving the listed turns, and a finished plan staying hidden when the
  turn after it leaves the window behind steering messages.
- The SDK tests the record: it round-trips through the semantic stream and
  the checkpoint, a stored plan its rules refuse is corrupt, each plan
  replaces the one before with the next sequence, a turn the conversation
  does not hold records nothing, and a failed write is retained for the next
  save. The access policy test checks only the owner's agent writes it.
- nessa_ui's `composer-tray-model.test.ts` checks the removal rule (gone
  exactly while the version is the one removed) and the row's fit, and the
  Storybook play tests cover opening, closing, the "+N" stack and removal.
- `plan.rs` in nessa-protocol tests every status, the trim, the byte bound and
  each refusal; `plan_tool.rs` tests the answer and that the server name is
  the one the view looks for.
- `verification/eval/turns/stories/thread-plan-pill-shows-steps.ts` drives it
  through the window: the view's plan is done, skipped, pending, the pill reads
  Plan 2/3, the panel lists done, skipped (with its note) and pending, no
  update_plan row shows in the transcript, the scroll button sits at the row's
  end, the × removes the pill and leaves no empty band, and leaving the chat
  and coming back shows it again.
