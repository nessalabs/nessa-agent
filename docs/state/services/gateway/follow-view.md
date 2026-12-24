---
id: gateway-follow-view
title: Follow one chat's view
kind: statechart
status: implemented
parent: gateway
summary: A follow of a chat tells its whole view each time it differs. While a
  long history is still being read in, a client that showed a whole view keeps
  it.
sources:
  - docs/state/tla/services/gateway/ChatView.tla
  - design/features/gateway/following.md
  - crates/nessa-gateway/src/product/following/view.rs
  - src/conversation/adapters/gateway/effects.ts
  - src/desktop/workspace/adapters/gateway/gateway-source.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatView.tla
  config: tla/services/gateway/ChatView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T01:59:33.917Z
  config: tla/services/gateway/ChatView.cfg
  modelDigest: 61fedc7459bffb6bf1ac766800e9f693333846b359298348576c773e218b22a0
  states: 961
  held:
    - TypeOK
    - NeverBack
    - Settles
  broke: []
  unchecked: []
---
# Follow one chat's view

A chat on screen is followed with `conversation.followView`. It is a picture, one of
the [followed things](../../../../design/features/gateway/following.md): each time it
differs, all of it is told again, and it has no place. What a view holds is in
[what a chat's view shows](../../../design/record-subscriptions.md).

## Who owns what

| Fact | Owner |
|---|---|
| The saved history, and its fold into a view | the conversation service |
| What runs, which approvals wait, the title | the conversation service, as live facts beside the fold |
| Whether the caller may read this chat | the access policy, asked before and after every read |
| Whether a view is of the whole history | the read, told as `more` on the frame |
| Whether the screen shows a whole view already | the client, which says so when it opens a follow |

## One read

```mermaid
stateDiagram-v2
    [*] --> Reading: open
    Reading --> Told: differs from the last one told
    Reading --> Resting: the same as the last one told
    Told --> Reading: more of the history to read in
    Told --> Resting: the whole history
    Resting --> Reading: a save, or a live fact changed
    Reading --> Ended: may not be read, or was deleted
```

The gateway folds a history into a view a bounded piece at a time. A gateway that just
started has to fold it all again. Each piece is told with `more`, so a chat opened for
the first time fills from its beginning. A client that already shows the whole chat
waits for the first view without `more`, so a restart never takes it back to an
older one.

The gateway watches before it reads. A save or a live change during a read leaves the
watch set, and the next read finds it. Many of them while a frame is being written lead to
one more read.

A view that differs only in its `revision` or `serverNowMs` is not told again. Both change
with every fold and show nothing.

A read that goes on without getting further rests instead, so a history that can't be read
to its end makes no loop.

## What the model checks

`ChatView.tla` has one chat with saves, live changes, a fold that starts over at any
moment and a connection that breaks between any two steps.

| Rule | Meaning |
|---|---|
| `NeverBack` | After a client showed the whole chat, it never shows less of it. |
| `Settles` | With nothing left to read, the client shows the whole history and what runs. |

The controls are in [follow-view.mjs](../../../../scripts/state-docs/probes/follow-view.mjs).
