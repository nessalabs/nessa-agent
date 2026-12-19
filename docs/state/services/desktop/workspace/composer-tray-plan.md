---
id: desktop-workspace-composer-tray-plan
title: Show the agent's plan in the chat
kind: statechart
status: implemented
parent: desktop-workspace
summary: The agent keeps its plan with the nessa-agents update_plan tool,
  which checks it and records it in the conversation's saved history; the
  gateway's view reads those records, and the chat shows each turn's last plan
  at the end of that turn, folded to five, below any work still running. While
  the newest plan's list is out of view a Plan pill, centred over the composer,
  floats the plan above it, or scrolls a list that is near into view. The
  person can remove the pill for the visit; it comes back when the agent
  updates the plan or the chat is opened again.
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
  - src/desktop/workspace/adapters/gateway/earlier-turns.ts
  - src/desktop/workspace/model/plan-sighting.ts
  - src/desktop/workspace/ui/tray/chat-tray.tsx
  - src/desktop/workspace/ui/transcript/plan-in-chat.tsx
  - src/desktop/workspace/ui/transcript/message.tsx
  - src/desktop/workspace/ui/transcript/transcript.tsx
  - src/desktop/workspace/ui/panes/conversation.tsx
diagramLinks: {}
sourceRevision: "2726134cd19f3d964d4f2cfdc342fd92650885b3"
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
    ──fold──▶ SessionSnapshot::plan ──(another turn's plan)──▶ earlier_plans
    projection reads ──▶ message.plan (on each listed turn) ──▶ a list at the end of each turn
                     └─▶ view.plan (the newest, while live) ──▶ Plan pill while its list is out of view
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
  steps as JSON); when a plan of another turn replaces it, it moves to
  `SessionSnapshot::earlier_plans`, so every turn keeps the last plan it
  recorded, one record per turn, sequences rising from the oldest. Read back,
  a plan whose turn the history does not hold, that is not the next in
  sequence, or a second record for one turn, is corrupt. The plan is saved history:
  it does not depend on which turns the view lists, and nothing re-derives it
  from tool calls.
- **Each turn's plan** rides on that turn's own message (`ConversationMessage.plan`),
  set when the projection makes the message, from the turn's last record
  with steps. Because it is part of the message, the view's revision covers
  it, the view's size bound counts it with its message, a turn given up for
  that size takes it along, and a page of earlier turns brings it back on the
  turn. A turn split across a page boundary carries it on the piece listed
  last, never on the earlier piece. The window holds no plan of its own:
  held earlier turns keep it on their messages, and a joined turn takes the
  listed piece's.
- **Whether the newest plan is live** (`view.plan`) is the projection's, read
  from the record and the turns: an empty plan is not, a plan is not once a
  turn the person started comes after the plan's own, and a finished plan is
  not once its turn and every later one are idle. Which turns
  count is one rule read from each turn's record (`starts_turn`): the person
  wrote it, or an app did on their behalf, and it is not a steering message,
  a retry, Nessa's own continuation (a background task's result) or another
  agent's message. The turns after the plan's are read newest first when the
  view is built and stop at the first such turn; a turn heard live is noted
  as it is folded, and kept (`superseded`) when it leaves the window. Plan
  calls stay listed in `tools`, since every tool part has its row; the window
  draws them as the plan, never as steps.
- **Where a plan sits in the chat** is the end of its turn. The window's
  projection (`gateway-views.ts`) names on each reply the last attempt of
  its turn whose message carries a plan (`TurnMessage.plan`); nothing is read
  from the tool rows. A finished turn draws its list at the end of its
  message. A turn still running draws it below the transcript's live row,
  so the work in progress is always above the plan and the list never jumps
  when the turn ends. The steps come from `Transcript.plans`, collected from the messages (the live plan
  from `Transcript.plan`), so an update redraws the same place. The row
  holding the live plan's list stays drawn wherever the reader scrolls, like
  a row with an app frame, so it can always be measured and brought back.
- **Whether the list is in view** is the conversation pane's
  (`PlanSightingProvider`, `model/plan-sighting.ts`). The drawn list
  registers itself; each registration is a new card number, and an
  intersection reading or a removal for any card but the newest is dropped.
  Only the live plan's list registers. A card reads as seen once 48px of it
  (or all of it, if shorter) shows in the scroller, as near when it is not
  seen but within half the scroller's height of its edges, as far otherwise,
  and as unknown until both readings came. The seen threshold follows the
  card's height, so a tall unfolded card crosses at 48px too.
- **What the pill does** is one rule, `planPillAction`: hidden while the
  card is seen or unknown, so opening a chat with its plan on screen never
  flashes one; scroll when the card is near, where pressing it brings the
  list into view; float when the card is far or not drawn, where resting the
  mouse on it for 150ms, or pressing it, opens the plan in the tray's panel
  above the composer, centred over the pill. A panel the mouse opened closes
  250ms after the mouse leaves the tray; pressing the pill keeps it open as
  an ordinary popover.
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
  Away --> Away: near and far readings (Near or Far)
  Unknown --> Unknown: another list drawn (newer card number)
  Seen --> Unknown: another list drawn (newer card number)
  Away --> Unknown: another list drawn (newer card number)
  Unknown --> NoCard: this card removed
  Seen --> NoCard: this card removed
  Away --> NoCard: this card removed
```

`Away` is near or far. A reading or removal for an older card changes
nothing. The pill shows in `Away`, and whenever the live plan has no list
drawn: it scrolls to a near list and floats the plan otherwise.

## The plan pill

```mermaid
stateDiagram-v2
  [*] --> None
  None --> Hidden: update_plan completes with steps, list on screen
  Hidden --> Shown: the list scrolls out of view
  Shown --> Hidden: the list is back in view, or a near list's pill is pressed
  None --> Shown: update_plan completes, and the list is not drawn
  Shown --> Open: the mouse rests on, or the person presses, a far list's pill
  Open --> Shown: Escape, close, click outside, pill pressed again, or the mouse leaves a panel it opened
  Shown --> Removed: × on hover, or Delete on the focused pill
  Open --> Removed: × on hover
  Removed --> Shown: a newer update_plan (new version)
  Removed --> Shown: the chat is opened again (tray remounts)
  Shown --> None: an empty plan, a new turn the person started, or a finished plan with the agent idle
  Hidden --> None: an empty plan, a new turn the person started, or a finished plan with the agent idle
  Removed --> None: an empty plan, a new turn the person started, or a finished plan with the agent idle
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
  Recorded --> Settled: every step settled and the agent idle
  Superseded --> Recorded: a later update_plan is recorded
  Settled --> Recorded: a later update_plan is recorded
```

Superseded and Settled are not live (no pill), but the turn keeps its list.
A refused call records nothing, so it never replaces the plan before it. A
pill's `version` is the record that made the plan (`executionId/sequence`), so
a removed pill stays removed only while the plan is the same record.

## Verification

- `nessa-projection/tests/plan.rs` checks the projection exhaustively over
  every conversation of one to four turns, each later turn one the person
  started, Nessa's continuation, a retry or a steering message, with no plan
  or an open, finished or empty plan on any turn, and the last turn running
  or not: the plan is live exactly when the record has steps, no turn the
  person started comes after its own, and it is open or its turn still runs,
  and `running` holds exactly while the last turn runs. Other tests check
  each listed turn's message carrying its own last plan, a change to an
  earlier turn's plan moving the view's revision, a turn split across pages
  carrying its plan only on the piece listed last, and a turn given up for
  the view's size taking its plan along while its earlier page brings it back. Dropping the finished rule, the
  scan of later turns, or the empty rule each fails it. Other tests cover the
  record being the plan whatever its call's arguments say, the plan
  outliving the listed turns, and a finished plan staying hidden when the
  turn after it leaves the window behind steering messages.
- The SDK tests the record: an exhaustive test folds every sequence of up
  to six plans over three turns and checks each turn keeps its last plan,
  the saved rules hold, and every fold undoes exactly; the snapshot's
  retained bytes count every earlier plan slot it holds; it round-trips
  through the semantic stream and the checkpoint, a stored plan its rules refuse is corrupt, each plan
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
- `model/plan-sighting.test.ts` replays every sequence of up to four draw,
  removal and seen, near or far reading events over two cards against an
  independent reading of the rule, and checks the pill's action for every
  state reached. `gateway-views.test.ts` checks that each reply names the
  last attempt whose message carries a plan and that no plan call draws a
  step; `earlier-turns.test.ts` checks held turns keep their plans on their
  messages, a split turn takes the listed piece's (a cleared plan stays
  cleared), and a held turn whose plan changed is replaced. nessa_ui's `plan-steps-model.test.ts`
  checks the fold window (at most the rows asked, the step that matters now
  and the one before it in view, a finished plan from its start) and the
  plan's mark over every plan of up to five steps.
- `verification/eval/turns/stories/thread-plan-shows-in-chat.ts` drives it
  through the window: the view's plan is done, skipped and five pending, the
  list in the chat shows five rows from the skipped step (with its note),
  Show 2 more shows all seven and Show less folds them, no update_plan row
  shows in the transcript, and no pill shows while the list is on screen.
  Scrolled far above the list, the pill reads Plan 2/7 and is centred on
  the composer with the scroll button at the row's end; resting on it
  floats the plan and leaving closes it, pressing it keeps it open without
  scrolling. With the list just below the fold, pressing the pill brings it
  fully into view and the pill leaves. The × removes it, and leaving the
  chat and coming back shows it again. A later turn the person starts ends
  the pill and the first turn keeps its list; a turn that sets a newer plan
  draws it below its running work, then under its reply, and once that plan
  is done and the agent idle no pill shows while the first turn's list
  stays.
