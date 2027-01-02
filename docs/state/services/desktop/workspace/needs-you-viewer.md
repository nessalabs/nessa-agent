---
id: desktop-workspace-needs-you-viewer
title: Step through what needs you and answer it
kind: statechart
status: implemented
parent: desktop-workspace
sourceRevision: "6f6f36759a14747a6c21bab6d13baf2476a234b3"
summary: The Needs you viewer steps through the decisions waiting on the person,
  one in front at a time; an answer is the person's own message in the asking
  chat, at most one goes to a chat at once, an answered ask is never offered
  again, and an answer that lands late never moves the person off the decision
  they moved to.
sources:
  - docs/state/tla/services/desktop/workspace/NeedsYouViewer.tla
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/model/waiting-decisions.ts
  - src/desktop/workspace/model/chat-ask.ts
  - src/desktop/workspace/model/sent-answer.ts
  - src/desktop/workspace/ui/panes/chat-ask.tsx
  - src/desktop/workspace/ui/panes/use-chat-ask.tsx
  - src/desktop/workspace/ui/decisions/decision-answers.tsx
  - src/desktop/workspace/ui/decisions/decisions-view.tsx
  - src/desktop/workspace/ui/decisions/decision-doc.tsx
  - src/desktop/workspace/ui/decisions/decision-pill.tsx
  - src/desktop/workspace/ui/decisions/decisions-view.test.tsx
  - src/desktop/workspace/ui/chat-views/chat-decisions.tsx
  - src/desktop/workspace/ui/chat-views/chat-decisions.test.tsx
  - src/desktop/workspace/ui/transcript/unsent-row.tsx
  - src/desktop/workspace/adapters/store/session-commands.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/ui/chrome/decisions-source.tsx
  - src/desktop/workspace/adapters/gateway/decisions-gateway.ts
  - src/desktop/dependencies.ts
  - src/desktop/dependencies.test.ts
  - verification/eval/desktop/stories/model-selection-rows.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/NeedsYouViewer.tla
  config: tla/services/desktop/workspace/NeedsYouViewer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T12:20:21.199Z
  config: tla/services/desktop/workspace/NeedsYouViewer.cfg
  modelDigest: 66e854201b2a290cc5f41c9cad981e725d6fec1d9c68c8b92d9dff403fc176c9
  states: 730
  held:
    - FrontShown
    - OneFlightPerChat
    - AnsweredOnce
    - NoStaleMove
  broke: []
  unchecked: []
---
# Step through what needs you and answer it

The viewer opens over the whole window from a chat's decision card, from the
Issues sidebar's Decisions row, or from the Agents place's needs-you rows. It
is one viewer, titled **Decisions**, everywhere.

It shows one decision at a time, with "k / n" and up and down buttons (K and
J) to step, as a short design document: the question,
a Recommendation box, the agent's background as Context, the recommended
option, the other options, a side-by-side table when the agent gave effort or
undo, and what the agent did. Each option shows the agent's write-up of it
when there is one (`OwnerAskChoice.detail`), and its one-line consequence
otherwise. A list on the left names the waiting questions and the decided
ones, with no grouping by agent. When it opens from Details on a
decision in a watched chat it is a modal over the chat, without the list.

One floating pill answers the decision in front: Go sends the picked option,
or the recommended one when nothing is picked; the letters pick (keys A to D,
or 1 to 4); the chat icon opens a field for the person's own words; the voice
icon is the decision call; Later moves on. A choice that picks a folder opens
the folder window first, and Accept all leaves such a question to the person. An answer to an agent's ask is held
for a few seconds with Undo before it leaves; that hold is
[its own page](decision-answer-hold.md). When the asking thread leads or
helps on an issue, "Open issue #n" closes the viewer and opens that issue's
page.

## Who owns what

- **What waits** is the gateway's: a chat's list row carries its agent's ask
  (`SessionSummary.ask`). The window's list is a copy that lags the gateway.
  `selectWaitingDecisions` reads it, longest waiting first. Nothing in the
  viewer keeps its own copy of an ask.
- **Which chat is in front, what the person picked but has not sent, which
  answers are going, and which asks were answered here** are the viewer's,
  in one reducer (`decisions-viewer.ts`). Picks are kept by ask, so a chat
  that asks something new starts with nothing picked. The chat in front is
  kept by chat, so a replaced question stays in front. The answer held
  before it leaves is the same reducer's `held`, kept by
  [the hold page](decision-answer-hold.md).
- **The card on a chat's message box** holds no answer of its own. `chat-ask.ts`
  reads this reducer's drafts and locks as the card's picks and turns each press
  into its `draft`, `undraft`, `lock` and `unlock` events, so the card and the
  viewer show the same half-finished answer. What a pick does to words already
  written is the shared question deck's rule in both places; words it replaces go
  to the chat's message box. The card keeps only which of its questions is in
  front. It sends without the hold. Its code loads when something waits; until
  then `use-chat-ask.tsx` keeps what is sent in the message box.
- **The answer** is the person's own message in the asking chat. The chat draws
  it as the folded question card instead of a bubble (`sent-answer.ts`), from what
  the gateway kept with the message; until then from what the window expects. The
  per-chat Decisions dialog, the viewer and the issue entry share the same
  pick, note, pending answer and outcome through `DecisionAnswersProvider`.
  The asking conversation's decisions record confirms what was decided.

```mermaid
stateDiagram-v2
    [*] --> Unpicked
    Unpicked --> Picked: pick a choice or write own words
    Picked --> Picked: pick another
    Picked --> Sending: Send, the list still shows this ask and nothing goes to the chat
    Picked --> Refused: Send, the list no longer shows this ask
    Sending --> Queued: outbox waits for the current turn
    Queued --> Sending: the same message resumes
    Queued --> Failed: message removed or selection failed before submission
    Queued --> Refused: original ask gone or replaced
    Sending --> Refused: gateway refuses the stale ask
    Sending --> Checking: receipt or accepted transcript confirms this chat and message
    Checking --> Decided: original ask records the person's answer
    Checking --> Unsure: no matching decision confirmed
    Sending --> Failed: source confirms refusal before admission
    Sending --> Unsure: acknowledgement lost without transcript evidence
    Unsure --> Checking: accepted transcript retires the unconfirmed message
    Failed --> Sending: Retry in transcript or Decisions / reserve chat and reuse message
    Failed --> Refused: Retry after original ask disappears
    Unsure --> Unsure: list drops the ask / no evidence of delivery
    class Unsure uncertain
    Refused --> [*]
    Decided --> [*]: never offered again
```

The [workspace outbox](start-a-workspace-session-send-and-retry.md) owns
delivery. While an answer waits for a model change, the viewer keeps the
answer in flight and shows “Waiting for this turn to finish” beside a disabled
**Queued** button. The per-chat dialog, Accept all and the transcript show
the same status. Removing the queued message lets the person answer again.

For a direct answer, a queued answer or Retry, the outbox watches the same
chat and message from the start of dispatch. A receipt or an accepted
transcript that retires that row starts one fresh decision read. This works
even when the workspace immediately evicts an offscreen transcript. A late
reply cannot start a second read. Closing the chat or removing the row alone
provides no evidence that the answer arrived.

If the acknowledgement fails first, the chat is free to answer a new ask.
The window watches for the unconfirmed outbox row to leave. A matching
transcript starts the same check for the original ask and words, even if
another answer is in flight. Dismissal ends that opportunity. The window
uses its shared gateway lookup to read decisions with the chat's raw ID
on the gateway that owns it. A failed remote read leaves the answer unconfirmed.

Retry in the transcript uses the selected row's words and message ID even if
another draft has since failed. The viewer holds the chat through the same
queue and confirmation read as a new answer. A failure while selecting a
model can be retried because the answer has yet to go to the source.
A startup deadline that the client identifies as a refusal before admission
also allows Retry. When submission is uncertain, the transcript says “Answer unconfirmed” and offers
Dismiss. Losing the ask from the list cannot tell whether this message arrived.

The desktop tests for #2268 cover delivery order, Retry and
replacements in `decisions-view.test.tsx` and `chat-decisions.test.tsx`,
and gateway routing in `dependencies.test.ts`.
The browser story `model-selection-rows.ts` covers queueing and replacement.
The answer holder receives the result of its own confirmation request even
when the dialog refreshes the same chat. Only the newest request updates
the displayed list. A failed refresh cannot erase a matching confirmation,
and an older confirmation cannot replace a newer display result. The existing bounded check treats
waiting and confirmation as part of the flight. It does not check the wire guard.

## The rules the viewer keeps

1. **Something is in front exactly when something waits.** Each time the
   window's list changes, the viewer checks the chat in front. When it left
   the list (answered in the chat, auto-picked, or decided here), the one at
   the same place takes its place. When nothing waits, the viewer says so.
2. **One answer at a time to a chat.** Send is disabled while an answer to the
   same chat is going, whatever ask it was for.
3. **An answered ask is never offered again.** After delivery, the holder
   reads `sessions.listDecisions`. It counts the answer only if that ask
   records a manual decision matching the submitted words. A missing read,
   a different or shortened answer, auto-pick or any other state leaves the
   answer unconfirmed. The person can check the chat.
4. **A late outcome never moves the person.** When an answer lands, the
   viewer moves on only if the ask in front is still the one answered. If
   the person stepped elsewhere, or the chat asked something new meanwhile,
   it stays where the person is.
5. **An answer that may have arrived is never sent again.** When the viewer
   cannot tell whether an answer reached the chat, it says "Not known if it
   was sent. Check the chat before answering again." and offers no Send for
   that ask. A retryable refusal lets the person try again.
6. **The send names the ask it answers.** Right before sending, the viewer
   reads the window's list again. If the chat no longer asks that ask, nothing
   is sent and the viewer says "Not sent: this chat no longer asks it."

The viewer's state lives as long as the window, not the view. Closing it,
going to an issue, or a reconnect that hides it keeps what was answered, what
is going and what is unsure, so opening it again only chooses what is in
front. Whether a send may go is decided in one place, the reducer. The view asks it
to start the send and sends the message only when the reducer took it.

The outbox keeps the original `ifAskId` through
[model selection and Retry](../../../../design/conversation-handoffs.md).
The window checks the listed ask before selection and dispatch. The
[gateway checks the exact ask](../../../../design/agent-thread-tools.md)
on send or steer even if the list lags. A stale answer leaves a dismissible
row without Retry. A replacement starts with its own empty draft.

```mermaid
sequenceDiagram
    participant P as Person
    participant V as Viewer
    participant L as Window list
    participant G as Gateway
    P->>V: pick Hold, Send
    V->>L: does chat c1 still ask a1
    L-->>V: yes
    V->>G: message in c1 Hold for a1
    P->>V: J to chat c2
    G-->>V: message accepted
    V->>G: read decisions for c1
    G-->>V: a1 decided manually with Hold
    V-->>V: a1 decided, front stays on c2
    G-)L: c1 asks nothing
```

## Bounded rule model

The model follows two chats and three asks: the first chat asks, the second
asks, then the first replaces its question. Any ask can also leave without the
viewer (answered in the chat, auto-picked). The gateway's truth and the
window's list are separate, and the list catches up later. The person steps
between shown chats, closes and opens the viewer again on any shown chat, and
sends. A send's outcome comes back later, in any order
with everything else: sent, refused, or unknown. An unknown outcome is checked
in its worst case, where the message did reach the chat. A refused send only
frees the chat for another send, as if none was made. Once an ask got two answers the
model stops there, since a rule is already broken.

It checks that something is in front exactly when something is shown
(`FrontShown`), that at most one answer goes to a chat at a time
(`OneFlightPerChat`), that no ask gets two answers from the viewer, even after
an unknown outcome (`AnsweredOnce`), and that an outcome never moves the person off a decision
they moved to (`NoStaleMove`).

It leaves out the gateway's exact ask check, the keys, how the viewer
draws, and Accept all, which sends
each ticked suggestion through the same send. The model checks design safety
on a finite state space, not the TypeScript; the reducer's property test
replays the same rules against `decisions-viewer.ts`. The negative controls
are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).
A model that forgets answers on reopen grows past the checker's state budget,
so the property test, which reopens the viewer at random, is that control.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the viewer reducer, the shared answers provider, the
outbox and both Decisions views.
A model result establishes bounded design safety only. Browser appearance and
interaction are checked by the desktop browser check and the stress suite.
