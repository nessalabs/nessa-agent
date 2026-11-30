---
id: desktop-workspace-needs-you-viewer
title: Step through what needs you and answer it
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Needs you viewer steps through the decisions waiting on the person,
  one in front at a time; an answer is the person's own message in the asking
  chat, at most one goes to a chat at once, an answered ask is never offered
  again, and an answer that lands late never moves the person off the decision
  they moved to.
sources:
  - docs/state/tla/services/desktop/workspace/NeedsYouViewer.tla
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/model/waiting-decisions.ts
  - src/desktop/workspace/ui/decisions/decisions-view.tsx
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
Issues sidebar's Needs you row, or from the Agents place's needs-you rows. In
the Issues layout it is titled **Needs you**; elsewhere **Decisions**. It is
one viewer everywhere.

It shows one decision at a time, with "k / n" and up and down buttons (K and
J) to step. A small decision, at most four choices with labels of at most 40
bytes and consequences of at most 120, and nothing to compare them on but what
each does (no pros, cons or effort, and no undo that differs), lists its choices
in the body with what each does. A larger one shows the situation, the
choices side by side on the facts the agent gave, and what the agent would
do, with the choices along the footer. Keys 1 to 4 pick a choice. "In my own
words" opens a field for the person's own answer. Send answers. When the
asking thread leads or helps on an issue, "Open issue #n" closes the viewer
and opens that issue's page.

## Who owns what

- **What waits** is the gateway's: a chat's list row carries its agent's ask
  (`SessionSummary.ask`). The window's list is a copy that lags the gateway.
  `selectWaitingDecisions` reads it, longest waiting first. Nothing in the
  viewer keeps its own copy of an ask.
- **Which chat is in front, what the person picked but has not sent, which
  answers are going, and which asks were answered here** are the viewer's,
  in one reducer (`decisions-viewer.ts`). Picks are kept by ask, so a chat
  that asks something new starts with nothing picked. The chat in front is
  kept by chat, so a replaced question stays in front.
- **The answer** is the person's own message in the asking chat, sent the
  way typing it would be. The gateway reads it as that choice.

```mermaid
stateDiagram-v2
    [*] --> Unpicked
    Unpicked --> Picked: pick a choice or write own words
    Picked --> Picked: pick another
    Picked --> Sending: Send, the list still shows this ask and nothing goes to the chat
    Picked --> Refused: Send, the list no longer shows this ask
    Sending --> Decided: sent
    Sending --> Failed: refused
    Sending --> Unsure: unknown
    Failed --> Sending: Send again
    Unsure --> [*]: never sent again
    Refused --> [*]
    Decided --> [*]: never offered again
```

## The rules the viewer keeps

1. **Something is in front exactly when something waits.** Each time the
   window's list changes, the viewer checks the chat in front. When it left
   the list (answered in the chat, auto-picked, or decided here), the one at
   the same place takes its place. When nothing waits, the viewer says so.
2. **One answer at a time to a chat.** Send is disabled while an answer to the
   same chat is going, whatever ask it was for.
3. **An answered ask is never offered again.** A sent answer marks its ask
   decided at once, so it leaves the viewer before the list catches up and
   cannot be sent twice.
4. **A late outcome never moves the person.** When an answer lands, the
   viewer moves on only if the ask in front is still the one answered. If
   the person stepped elsewhere, or the chat asked something new meanwhile,
   it stays where the person is.
5. **An answer that may have arrived is never sent again.** When the viewer
   cannot tell whether an answer reached the chat, it says "Not known if it
   was sent. Check the chat before answering again." and offers no Send for
   that ask. A refused answer never left, so it can be sent again.
6. **The send names the ask it answers.** Right before sending, the viewer
   reads the window's list again. If the chat no longer asks that ask, nothing
   is sent and the viewer says "Not sent: this chat no longer asks it."

The viewer's state lives as long as the window, not the view. Closing it,
going to an issue, or a reconnect that hides it keeps what was answered, what
is going and what is unsure, so opening it again only chooses what is in
front. Whether a send may go is decided in one place, the reducer. The view asks it
to start the send and sends the message only when the reducer took it.

The gateway does not take an ask id with the message, by the decision to keep
this to views (the Issues plan, 2026-11-30). If the chat's agent replaces its
question in the moment between the window's check and the message arriving,
the gateway reads the message against the new question. Rule 6 narrows that
moment to the window's lag; closing it needs the gateway to take the ask id.

```mermaid
sequenceDiagram
    participant P as Person
    participant V as Viewer
    participant L as Window list
    participant G as Gateway
    P->>V: pick Hold, Send
    V->>L: does chat c1 still ask a1
    L-->>V: yes
    V->>G: message in c1 Hold
    P->>V: J to chat c2
    G-->>V: sent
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

It leaves out how the gateway reads an answer against a replaced question
(stated above), the keys, how the viewer draws, and Accept all, which sends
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

Source review scope: the viewer reducer and its use in the Decisions view.
A model result establishes bounded design safety only. Browser appearance and
interaction are checked by the desktop browser check and the stress suite.
