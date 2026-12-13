---
id: desktop-workspace-chat-image-view
title: Open a chat image in the focus view
kind: statechart
status: implemented
parent: desktop-workspace
summary: A sent image or a published picture opens whole in the window's focus view. The workspace
  store names a pasted image's bytes while the view shows them, so they are not
  let go under it, and refuses to open bytes nothing names any more.
sources:
  - design/features/desktop/chat-images.md
  - src/desktop/workspace/model/chat-details.ts
  - src/desktop/workspace/application/usecases/chat-details.ts
  - src/desktop/workspace/application/usecases/draft-images.ts
  - src/desktop/workspace/ui/chat-views/chat-image.tsx
  - src/conversation/ui/message-images.tsx
  - src/conversation/ui/published-files.tsx
sourceRevision: "06e7a97549eea6c0dec70b3eab20dee291a0effc"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ChatImageView.tla
  config: tla/services/desktop/workspace/ChatImageView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-13T01:20:48.893Z
  config: tla/services/desktop/workspace/ChatImageView.cfg
  modelDigest: ca3389d3c665802c61d8e70c868678be204a3ff9ed5f2247f0dc880f4e502a28
  states: 32
  held:
    - ViewedLive
    - NothingKept
    - NamedLive
  broke: []
  unchecked: []
---
# Open a chat image in the focus view

An image in a chat is a button. A sent image, pasted or picked, and a picture
an agent published both open whole in the window's focus view
(`kind: "image"`), with a name in the toolbar and a Save action when the
conversation holds it. A published picture opens by the digest its card
painted, so the view shows those bytes, and a picture outside the
transcript's listed page of outputs opens too; Outputs keys files by name, so
it is not used for this. The view is the one focus view slot of
[Open the chat details card and a focus view](chat-details-card-and-focus-view.md):
it replaces any open view, closes with Escape or close, and goes when its
session leaves the window.

## Where the bytes come from

An image has one of two sources, and the view names which (`OpenedImage`):

- **Held**: the conversation holds it, as a sent image or a published file.
  The view keeps its reference (digest, type, size), the name to show and the
  file name to save it as, and reads it back through the held files reader, the same
  verified read its tile uses. Nothing in the view owns the bytes.
- **URL**: the window still holds the pasted bytes, as an object URL, because
  the message is in the outbox and not yet held by the conversation.

The workspace store is the one owner of whether a pasted URL is still wanted
(`namedImageUrls`): a composer, a message in the outbox, and now the open image
view name it. The store's effect revokes a URL in the step its last name goes.
So when the conversation takes the message while its image is open, the
outbox lets the URL go but the view still names it, and the picture stays.
Closing the view lets it go.

```mermaid
stateDiagram-v2
    [*] --> Composer: paste
    Composer --> Outbox: send
    Composer --> Revoked: removed
    Outbox --> Revoked: conversation holds it, view not on it
    Outbox --> Viewed: tile clicked
    Viewed --> Viewed: conversation holds it
    Viewed --> Revoked: view closed, nothing else names it
    Revoked --> Revoked: a stale tile is clicked: refused
```

The window can draw a tile for a URL a moment after the store let it go. A
click on that tile carries a dead URL, so `openView` refuses a URL nothing
names, and the view never opens on bytes that were let go.

## Rules the model checks

[`ChatImageView.tla`](../../../tla/services/desktop/workspace/ChatImageView.tla)
models two pasted URLs, the composer, the outbox, the view, every URL a tile
was ever drawn for, and the revoked set.

| Rule | Meaning |
|---|---|
| `ViewedLive` | The image open in the view is never one whose bytes were let go. |
| `NothingKept` | A URL nothing names any more has been let go. |
| `NamedLive` | A URL still named was never let go. |

Negative controls are in
[`scripts/state-docs/probes/chat-image-view.mjs`](../../../../../scripts/state-docs/probes/chat-image-view.mjs):

| Control | Breaks |
|---|---|
| The view does not name its URL | `ViewedLive` |
| Open a URL from a stale tile without checking it is named | `ViewedLive`, `NamedLive` |
| Revoke nothing when the view closes | `NothingKept` |

## What the model leaves out

The held source is one value: its reads, verification and failures belong to
the held files reader. Which view kinds replace each other, and the keys while
a view is open, are the chat details card model's. Animation and layout are
outside the model.

## Model coverage

Disposition: direct model, implemented.
