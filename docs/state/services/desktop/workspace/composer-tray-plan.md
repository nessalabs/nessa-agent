---
id: desktop-workspace-composer-tray-plan
title: Show the agent's plan in the chat
kind: statechart
status: implemented
parent: desktop-workspace
summary: The agent keeps its plan with the nessa-agents update_plan tool,
  which checks it and records it in the conversation's saved history; the
  gateway's view reads that record as the plan, and the chat shows its steps
  where the agent set it, folded to five. While that list is out of view a
  Plan pill, centred over the composer, brings it back. The person can remove
  the pill for the visit; it comes back when the agent updates the plan or
  the chat is opened again.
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
  - src/desktop/workspace/model/plan-sighting.ts
  - src/desktop/workspace/ui/tray/chat-tray.tsx
  - src/desktop/workspace/ui/transcript/plan-in-chat.tsx
  - src/desktop/workspace/ui/transcript/message.tsx
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - src/desktop/workspace/ui/panes/conversation.tsx
diagramLinks: {}
sourceRevision: "697bcee6f0079e220a357124fda5105d12281e1f"
---

# Show the agent's plan in the chat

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
    ──fold──▶ SessionSnapshot::plan ──projection reads──▶ view.plan ──▶ steps in the chat
                                                                      └──▶ Plan pill while they are out of view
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
- **Where the plan sits in the chat** is the window's projection
  (`gateway-views.ts`): each attempt that called the plan tool, whether the
  call worked or not, ends with one `plan` part naming its execution, under
  the attempt's reply. Only the part whose execution the plan names
  (`view.plan.executionId`) draws the list, so a newer turn's plan moves the
  list to that turn. The parts never depend on the plan, so nothing around
  them shifts when it changes. The part carries no steps: the steps are `Transcript.plan`, so an update
  redraws the same place. A plan whose turn or calls the bounded window does
  not list has no place. The row holding the place stays drawn wherever the
  reader scrolls, like a row with an app frame, so the place can always be
  measured and brought back.
- **Whether the list is in view** is the conversation pane's
  (`PlanSightingProvider`, `model/plan-sighting.ts`). The drawn list
  registers itself; each registration is a new card number, and an
  intersection reading or a removal for any card but the newest is dropped.
  A card reads as seen once 48px of it (or all of it, if shorter) shows in
  the scroller, and as unknown until its first reading. The reading's
  threshold follows the card's height, so a tall unfolded card crosses at
  48px too.
- **Whether the pill shows** is one rule, `planPillShows`: there is a plan,
  and either it has no place in the chat, or its card was read as out of view.
  An unknown card shows no pill, so opening a chat with its plan on screen
  never flashes one. Pressing a pill whose plan has a place scrolls the list
  into view; a pill with no place opens the panel as before.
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

## The plan in the chat

```mermaid
stateDiagram-v2
  [*] --> NoCard
  NoCard --> Unknown: the list is drawn (new card number)
  Unknown --> Seen: reading for this card, 48px or more in view
  Unknown --> Away: reading for this card, less in view
  Seen --> Away: reading for this card, less in view
  Away --> Seen: reading for this card, in view (scroll, or the pill pressed)
  Unknown --> Unknown: another list drawn (newer card number)
  Seen --> Unknown: another list drawn (newer card number)
  Away --> Unknown: another list drawn (newer card number)
  Unknown --> NoCard: this card removed
  Seen --> NoCard: this card removed
  Away --> NoCard: this card removed
```

A reading or removal for an older card changes nothing. The pill shows in
`Away`, and whenever the plan has no place in the chat.

## The plan pill

```mermaid
stateDiagram-v2
  [*] --> None
  None --> Hidden: update_plan completes with steps, list on screen
  Hidden --> Shown: the list scrolls out of view
  Shown --> Hidden: the list is back in view, or the pill is pressed
  None --> Shown: update_plan completes, and the plan has no place
  Shown --> Open: person clicks a pill with no place
  Open --> Shown: Escape, close, click outside, pill clicked again
  Shown --> Removed: × on hover, or Delete on the focused pill
  Open --> Removed: × on hover
  Removed --> Shown: a newer update_plan (new version)
  Removed --> Shown: the chat is opened again (tray remounts)
  Shown --> None: an empty plan, or a finished plan and a new turn
  Hidden --> None: an empty plan, or a finished plan and a new turn
  Removed --> None: an empty plan, or a finished plan and a new turn
```

The pill sits in the middle of the tray's row, which keeps the same room free
on its left as the trailing slot takes on its right
(`--composer-tray-side`, one control wide), so it stays centred on the
composer and further pills grow out to both sides. Its mark is the plan's
own status (`planStatus` in nessa_ui): a turning yellow arc while the agent
runs, a plain check when every step is settled, a red cross when a step
failed and nothing is being worked on, a dotted ring otherwise. No mark
fills with progress, and nothing is green.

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
  Storybook play tests cover opening, closing, the "+N" stack and removal,
  folding and unfolding a plan, and the running mark being one arc.
- `plan.rs` in nessa-protocol tests every status, the trim, the byte bound and
  each refusal; `plan_tool.rs` tests the answer and that the server name is
  the one the view looks for.
- `model/plan-sighting.test.ts` replays every sequence of up to five
  draw, removal and reading events over two cards against an independent
  reading of the rule (the newest card drawn and not removed, with its last
  reading since it was drawn), and checks the pill rule over every
  combination of plan, place and sighting. `gateway-views.test.ts` checks
  the place: one at the end of each attempt that called the plan tool,
  failed or not, and the same parts with or without a plan. nessa_ui's `plan-steps-model.test.ts`
  checks the fold window (at most the rows asked, the step that matters now
  and the one before it in view, a finished plan from its start) and the
  plan's mark over every plan of up to five steps.
- `verification/eval/turns/stories/thread-plan-shows-in-chat.ts` drives it
  through the window: the view's plan is done, skipped and five pending, the
  list in the chat shows five rows from the skipped step (with its note),
  Show 2 more shows all seven and Show less folds them, no update_plan row
  shows in the transcript, and no pill shows while the list is on screen.
  After a long turn without a plan, the pill reads Plan 2/7 and is centred
  on the composer, the scroll button sits at the row's end, pressing the
  pill brings the list fully into view across that turn and the pill
  leaves, the × removes it, and leaving the chat and coming back shows it
  again. A newer turn that sets a plan moves the one list under its reply.
