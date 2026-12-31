---
id: desktop-workspace-chat-details-card
title: Open the chat details card and a focus view
kind: statechart
status: proposed
parent: desktop-workspace
summary: Per window, the workspace store owns which pane's chat details card is
  open and which focus view is open; at most one of each, the card is closed
  while a view is open, and workspace shortcuts never run under a view.
sources:
  - docs/state/tla/services/desktop/workspace/ChatDetailsCard.tla
  - src/desktop/workspace/application/usecases/chat-details.ts
  - src/desktop/workspace/ui/layouts/use-workspace-window.ts
  - src/desktop/workspace/ui/layouts/shortcuts.ts
sourceRevision: "06e7a97549eea6c0dec70b3eab20dee291a0effc"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChatDetailsCard.tla
  config: tla/services/desktop/workspace/ChatDetailsCard.cfg
modelCheck:
  sourceRevision: "06e7a97549eea6c0dec70b3eab20dee291a0effc"
  checker: tlc-1.7.4
  date: 2026-12-24T02:02:48.419Z
  config: tla/services/desktop/workspace/ChatDetailsCard.cfg
  modelDigest: 0e8c31825a78a400614fbde03dba7a59f0124ef9eef6d6210bf63f876ad41d48
  states: 357
  held:
    - OneCard
    - OneView
    - NoShortcutInView
    - CardClosedInView
    - ViewHasSession
    - ViewOpensWithoutChat
    - ViewLeavesWithChat
    - FirstDiffHidden
    - ChoiceKept
  broke: []
  unchecked: []
---
# Open the chat details card and a focus view

The header's Chat context button opens the **chat details card** under it,
inside the chat column. The card's Decisions, Outputs and Changes rows each
open a **focus view**: one large view over the window, with an optional
sidebar, a ⋯ menu, the chat it came from beside it, and close. The tracking
issue is [#1566](https://github.com/nessalabs/nessa-agent/issues/1566);
[#1569](https://github.com/nessalabs/nessa-agent/issues/1569) builds this
page's behaviour. Status is proposed: no code implements it yet.

## One owner

The window's workspace store holds both facts, per window:

- which pane's card is showing, and its phase (`opening`, `open`,
  `closing`), at most one pane;
- which focus view is open:
  `{ kind: "decisions" | "outputs" | "changes" | "artifact" | "image" | "companion", sessionId, sideChat } | null`.
  An `artifact` view also holds the artifact's id and what the person chose
  for it: viewing or editing, the outline, the comments rail. What it shows is
  [Show an artifact in the focus view](artifact-view.md); its draft belongs to
  [Edit a document as a draft](artifact-draft.md), so closing the view drops
  nothing: closing is one of the draft owner's commit triggers. An artifact
  view opens from the artifact's chip in a pane's chat or in the chat beside
  a view, not from a card row, and it opens with its chat beside it; the
  other views open with the chat hidden. An `image` view holds the image
  it shows and opens from that image in a chat, with the chat hidden; whose
  bytes it shows is [Open a chat image in the focus view](chat-image-view.md).
  A `companion` view names something that stands beside the chat, by whose view
  it is, and opens from its button in the message box with the chat beside it.
  What stands there belongs to the gateway
  ([Something beside a chat](../../../../../design/features/agents/session-companions.md));
  when it goes, the view stays open and says that it was closed:

```mermaid
stateDiagram-v2
    [*] --> Showing: its button
    Showing --> Showing: new title, status or at. The page is told, not loaded again
    Showing --> WasClosed: the companion goes
    WasClosed --> Showing: it stands there again
    Showing --> [*]: close, Remove from chat, or the page opens something else
    WasClosed --> [*]: close, Back to the chat
```

A phone that stands beside a chat is also shown small in that chat while no
view is open. The same state holds which of those the person hid
(`hidden`, by chat and companion):

```mermaid
stateDiagram-v2
    [*] --> Small: it stands beside the chat
    Small --> Hidden: Hide
    Small --> View: Open beside the chat
    Hidden --> View: its button
    View --> Small: close
    Small --> [*]: the companion goes
    Hidden --> [*]: the chat leaves the window
```

Hiding never closes the companion. Opening its view forgets that it was
hidden, and so does the chat leaving the window. When it may show is
SIMVIEW-019 and SIMVIEW-020 in
[the simulator screen](../../../../../design/features/desktop/simulator-screen.md).

`pane.tsx` keeps no `useState` for either. The pane, the header button and the
⌥⌘I shortcut all read the store and dispatch to it (`openView(view)`,
`closeView()`). The sidebar's hidden flag and the changes view's mode belong
to the open view and go when it closes.

## The card

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Opening: button
    Closed --> Open: ⌥⌘I, no animation
    Opening --> Open: animation ends
    Opening --> Closing: button, outside press, Escape, ⌥⌘I
    Open --> Closing: button, outside press, Escape, ⌥⌘I
    Closing --> Closed: animation ends
    Closing --> Opening: button
    Closing --> Open: ⌥⌘I
    Open --> Closed: a row opens a view
```

Opening a card sends any other pane's open or opening card to `Closing`, so
at most one card shows in a window. It opens in 160 ms (scale .97 and fade from
the button's corner) and closes in 110 ms. ⌥⌘I is a window-owned shortcut
(`toggleChatDetails`): it opens the focused pane's card at once, with no
animation. ⌥⌘B and ⌥⌘S are already `togglePanel` and `toggleSessionList`.

A row that opens a view closes the card at once, not through `Closing`, so the
card is never showing over or under a view.

## The focus view

```mermaid
stateDiagram-v2
    [*] --> NoView
    NoView --> View: a card row
    View --> View: a decision in the chat beside it opens Decisions in its place
    View --> NoView: close, Escape
    View --> NoView: its session leaves the window
    state View {
        [*] --> Overview
        Overview --> Guide
        Guide --> Overview
        Overview --> Diff: first time, sidebar hidden
        Guide --> Diff: first time, sidebar hidden
        Diff --> Overview
        Diff --> Guide
        Diff --> Diff: sidebar toggle, remembered while open
    }
```

There is one view slot per window. Opening a view from inside a view (a
decision in the chat beside it) replaces the open view; it never stacks a
second one. When the view's session leaves the window (its pane is closed, or
the conversation is deleted from another device), the view closes.

The Library can list an artifact whose chat the window does not hold: one its
chat list has not brought yet, or one that was archived. The view opens all
the same, without the chat beside it or the button for it, and gains both when
the chat arrives. A view closes when its chat leaves while the view is open
(`keepChatDetails`): the chat was in the window before the action and is not
after it, or the action recorded its removal (`removed`), which can come
before the chat was ever listed. The other kinds show what the window holds of
the chat, so they stay open only while it holds it.

The nested states are the changes view's modes. Only Diff has the sidebar and
its toggle. The first time Diff shows in a view, the sidebar is hidden, so the
view does not jump. After the person toggles it, Diff keeps that choice for as
long as the view stays open, across Overview and Guide and back. The sidebar
folds over 260 ms; both grid track values are `minmax()` so the fold animates.

## Keys while a view is open

The window's workspace keys go through one handler
(`useWorkspaceKeys(own, paused, before)` in `use-workspace-window.ts`). For
every key it matches, it first runs `before` (today `dockPanel`), then an
`own` command whether or not it is paused, then a shared command only when
not paused. So a view open needs all three: `own = {}`, `paused = true` and
`before = undefined`, the same three values an open rail item passes today.
Leaving any one out lets a key act under the view: ⌥⌘I or the switcher
through `own`, or the panel docking through `before`.

An open rail item passes those values as props at render, and
`useKeyBindings` reads them from a ref set at render, so a key in the frame
before the next render still sees the old values. The focus view does not
follow that part: the handler reads whether a view is open with
`store.getState()` when the key comes, so a key pressed in the frame after a
view opens is already suspended. Zoom keeps working.

The view binds its own keys on its own element: ⌥⌘S for the sidebar, ⌥⌘C for
the chat beside it, Escape to close. They do not go through the workspace
handler and do not check `defaultPrevented`.

```mermaid
sequenceDiagram
    participant K as Key bindings
    participant W as Workspace keys
    participant S as Workspace store
    participant F as Focus view
    K->>W: ⌥⌘I
    W->>S: own.toggleChatDetails (view closed)
    S-->>W: card open at once
    Note over S,F: a card row opens a view: card closed, own = {}, paused
    K->>W: ⌥⌘I
    W-->>K: not own, paused: nothing runs
    K->>F: ⌥⌘S on the view's element
    F->>S: sidebar hidden = false, chosen
```

## Rules the model checks

[`ChatDetailsCard.tla`](../../../tla/services/desktop/workspace/ChatDetailsCard.tla)
models one window with two panes (symmetric), the view kinds that differ
(Outputs behaves as Decisions here; an artifact view opens from its chip,
with its chat beside it, an image view from its image with the chat hidden,
and both close like the others), the workspace key handler with its `own`,
`paused` and `before` inputs, a shared shortcut that closes the focused pane, a
session deleted from elsewhere, and an artifact opened from the Library whose
chat the window may not hold (`LateChat`).

| Rule | Meaning |
|---|---|
| `OneCard` | At most one card is opening or open in the window. |
| `OneView` | At most one focus view in the window. |
| `NoShortcutInView` | No workspace shortcut runs while a view is open. |
| `CardClosedInView` | Every card is closed while a view is open. |
| `ViewHasSession` | A view always belongs to a session still in the window, or came from the Library. |
| `ViewOpensWithoutChat` | No view closes because the window does not hold its chat. |
| `ViewLeavesWithChat` | A view opened from the Library closes in the step its chat leaves. |
| `FirstDiffHidden` | The first Diff of a view shows the sidebar hidden. |
| `ChoiceKept` | After the person toggles the sidebar, Diff keeps that choice while the view stays open. |

Negative controls are in
[`scripts/state-docs/probes/chat-details.mjs`](../../../../../scripts/state-docs/probes/chat-details.mjs).
Each weakens one guard and names the rule it must break:

| Control | Breaks |
|---|---|
| Pause the keys without emptying `own` | `NoShortcutInView`, `CardClosedInView` |
| Keep the `before` hook while a view is open | `NoShortcutInView` |
| Leave the card open when a view opens | `CardClosedInView` |
| Open a view from the side chat beside the open one | `OneView` |
| Keep the view when its session leaves | `ViewHasSession` |
| Close a view whose chat the window does not hold | `ViewOpensWithoutChat` |
| Keep the view when a chat opened from the Library leaves | `ViewLeavesWithChat` |
| Open a card without closing the other | `OneCard` |
| Open Diff with the sidebar as it was | `FirstDiffHidden` |
| Hide the sidebar on every switch to Diff | `ChoiceKept` |

## What the model leaves out

`FirstDiffHidden` and `ChoiceKept` restate the rule `SetMode` and
`ToggleSidebar` follow; they are there so a reducer replaying these actions is
held to the same rule. Animation timing is a phase, not a clock. Focus placement inside the view, the
chat beside the view keeping one draft and one subscription (#1569 proves that
with a test), and the card's layout are outside the model. Several windows
are independent: each has its own store slice, so the model holds one.

## Model coverage

Disposition: direct model, proposed. The model is the design #1569 builds;
its reducer gets a random-order property test that replays these actions.
