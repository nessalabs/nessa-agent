# Feature: Decide from a design-doc page with a floating pill

## User intent

A decision reads like a short design document: the recommendation first,
the context with room for charts and sequence diagrams, the recommended
option written out, then the other options as prose, and a side-by-side
table where the agent gave facts to compare. The person answers from one
pill floating at the bottom of the page: Go with the recommended (or
picked) option, the option letters, a chat icon to type their own answer,
the voice icon to talk it through, and Later. An answer waits a few seconds
with Undo before it leaves. In a chat that is being watched, a decision
asks on the message box ([window question card](window-question-card.md)),
and Details there opens the page as a modal. Otherwise the decision waits in
the Decisions list, which shows only the questions, not which agent asks.

Sources:

- Mock v6, approved by Saurav on 2026-12-18: claude.ai/artifact/W4MDEntQbeux9JvWqJfEBF.
- Build plan, approved on 2026-12-18: claude.ai/artifact/Bw27Ch4Wt327RRviEW1NSB.
- Decisions v2 plan, phase 2 (pick and note, assumptions and Rethink, open
  in chat, order by stakes), approved by Saurav on 2026-12-19:
  claude.ai/artifact/6uJepYhuew6Z4R3Azhk8FE; mock
  claude.ai/artifact/ESJ59NjkM6TWbqLpRaTJai. Issue nessa-agent#2387.
- [Hold an answer before it leaves](../../../docs/state/services/desktop/workspace/decision-answer-hold.md):
  the statechart and its TLA+ model `DecisionAnswerHold`.
- [Needs you viewer](../../../docs/state/services/desktop/workspace/needs-you-viewer.md):
  the reducer that owns picks, flights and answered asks.

## Observations and assumptions

- The gateway owns whether an ask still waits: the window's list follows it
  and lags it. The gateway takes an answer only for the exact ask it names
  (`ifAskId`).
- The Decisions viewer reducer (`decisions-viewer.ts`) owns drafts, locks,
  flights and, with this feature, the one held answer. The provider in
  `decision-answers.tsx` owns only the hold's timer.
- An option's write-up is the agent's own Markdown, bounded by the ask's
  existing whole-ask bound (`MAX_ASK_JSON_BYTES`), so the stores keep their
  columns and no store is reset.
- An access request is not a decision here: it keeps its red card in the chat.

## Out of scope, decided

- The hold covers answers to an agent's ask. Question pages (an agent's own
  question tool) keep lock and Change; Accept all and the per-chat decisions
  view send without a hold.
- Holding a second decision's answer sends the one already held first, so
  only one is held and moving on never drops an answer.
- The panel's ask card and the native question card in chat keep their
  compact form: they show neither the background nor the write-ups. The
  per-chat decisions view shows the write-ups, not the background. The voice call's brief reads both.
- The Decisions list keeps the app sidebar's columns (heading at 24 px,
  row text at 48 px) rather than the mock's single edge.
- No keyboard legend under the pill: the app teaches shortcuts through
  button labels and titles, not key-hint strips.
- A note goes with an agent's ask only. A question page (an agent's own
  question tool) has no note: its answer is the tool's, not a message.
- Open chat opens the chat at its newest messages, where a waiting ask
  sits above the composer. Scrolling to where an older settled ask was
  asked waits for transcript anchors.
- Charts in write-ups follow the code block mode the window sets
  (`CodeBlockProvider` in `src/desktop/main.tsx`, dark today).

## Requirements

- **DPILL-001**: An ask's choice may carry `detail`, the agent's Markdown write-up of that option (mermaid fences allowed), at most `MAX_ASK_CHOICE_DETAIL_BYTES`; the whole ask stays within `MAX_ASK_JSON_BYTES`, and an ask past either is refused `ask_details`.
  Required scenarios: detail-kept, detail-too-long-refused
- **DPILL-002**: The decision page shows the recommendation, the context, the recommended option and then the others, each with its write-up when given and its one-line consequence otherwise, and a side-by-side table only when the agent gave effort or undo.
  Required scenarios: page-reads-as-a-doc, page-without-detail
- **DPILL-003**: The pill answers the decision in front: Go sends the picked option, or the recommended one when nothing is picked; a letter picks; the chat icon opens own words; Later moves on; the voice icon is the decision call.
  Required scenarios: pill-go-recommended, pill-letter-then-go, pill-own-words
- **DPILL-004**: An answer is held before it leaves; Undo while held sends nothing, and only one answer is held at a time.
  Required scenarios: undo-sends-nothing
- **DPILL-005**: A held answer is released when its hold ends or the page closes, and only while the window's list still asks that exact ask; otherwise nothing is sent and the page says it is no longer asked.
  Required scenarios: replaced-during-hold, close-releases
- **DPILL-006**: A watched chat with a waiting decision asks it on the message box with its options; Details opens the page as a modal over the chat. A chat with no message box keeps the small pill with the question and Decide.
  Required scenarios: chat-card-opens-modal
- **DPILL-007**: The Decisions list shows the waiting questions and the decided ones, with no grouping by agent.
  Required scenarios: list-questions-only
- **DPILL-008**: On an agent's ask, tapping or pressing a letter picks it and opens the pill's note field ("Add a note to B (optional)"); Enter holds "Label. note", or the label alone when the note is empty, and Esc closes the field with the pick kept. A note is held only for the ask it was typed for.
  Required scenarios: pick-with-note, pick-without-note, note-for-an-ask-that-left
- **DPILL-009**: Rethink (R, or Not true on an assumption) opens the pill's field ("What is wrong with the question?"), with the assumption quoted when it came from one; Send needs words and holds them as a return of that ask (DSET-007), which the gateway hands the agent as "Rethink: …". The list then says the ask was sent back.
  Required scenarios: rethink-from-pill, rethink-from-assumption, empty-rethink-refused
- **DPILL-010**: The page lists the ask's assumptions under the recommendation, each with its basis (a guess, or known) and Not true.
  Required scenarios: assumptions-shown
- **DPILL-011**: Open chat on the page's meta line opens the asking chat in its project and closes the Decisions modal or page.
  Required scenarios: open-in-chat
- **DPILL-012**: Waiting decisions are ordered by stakes: first those holding up their agent (its turn is not running, as the gateway's list row says, though the chat shows it needs the person) whose recommended choice cannot be undone, then the others holding up their agent, then the rest; oldest first within each.
  Required scenarios: blocked-and-irreversible-first, blocked-before-running, oldest-first-within

## Plan

- [x] Model `docs/state/tla/services/desktop/workspace/DecisionAnswerHold.tla`
  with three negative controls; DPILL-004 and DPILL-005 map to its
  invariants.
- [x] `OwnerAskChoice.detail` in `nessa-protocol`, the `ask_owner` schema and
  its guidance, `protocol/product/v1.json` and the generated clients.
- [x] `hold`, `unhold` and `release` in the viewer reducer, with transition
  tests (`decisions-viewer.test.ts`).
- [x] The page, the pill, the chat pill and the list
  (`src/desktop/workspace/ui/decisions/`, `transcript/owner-ask.tsx`).
- [x] Desktop story `verification/eval/desktop/stories/decision-pill.ts` on
  the mock agent.
- [x] Phase 2 (nessa-agent#2387): the hold model gains a typed note
  (NoteGoesToItsAsk) and a fourth control; the note and Rethink reuse the
  viewer's drafts (`noting`, `rethink`) and the hold carries `returning`.
- [x] Pick and note, Rethink and Not true, assumptions, Open chat
  (`decisions-view.tsx`, `decision-pill.tsx`, `decision-doc.tsx`), with tests
  named for DPILL-008 to DPILL-011 in `decisions-view.test.tsx`.
- [x] Order by stakes in `waitingDecisions` (`stakesOf`), with the
  exhaustive pairs-and-triples test in `waiting-decisions.test.ts`
  (DPILL-012).
- [x] Desktop story `verification/eval/desktop/stories/decision-rethink.ts`:
  Not true sends an ask back (outcome returned, by pill, with its reason),
  then a pick with a note answers the next.

## Verification

- TLC on `DecisionAnswerHold.cfg`, controls in
  `scripts/state-docs/probes/decision-answer-hold.mjs`.
- `cargo test -p nessa-protocol owner_ask`, `cargo test -p nessa-conversation owner_ask`.
- `pnpm vitest run src/desktop/workspace/model/decisions-viewer.test.ts src/desktop/workspace/ui/decisions src/desktop/workspace/ui/transcript/owner-ask.test.tsx`.
- `pnpm eval --only DPILL-006`, `pnpm eval --only DPILL-009`.
