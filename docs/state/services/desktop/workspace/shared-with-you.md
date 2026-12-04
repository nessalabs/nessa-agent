---
id: desktop-workspace-shared-with-you
title: Open what is shared with you
kind: statechart
status: implemented
parent: desktop-workspace
summary: The person work is shared with finds it under Shared with you
  (share.received). Their view offers only what the newest answer says, the
  gateway admits every read, comment and send by the share it holds at that
  moment, and only a newer, complete answer that no longer reaches them shows
  that their access ended; a refused step reads again.
sources:
  - docs/state/tla/services/desktop/workspace/SharedWithYou.tla
  - crates/nessa-gateway/src/product/shares.rs
  - src/desktop/shares/model/shares.ts
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/shares/ui/shared-with-you.tsx
  - src/desktop/shares/ui/shared-chat.tsx
  - src/desktop/shares/ui/shared-issue.tsx
  - src/desktop/workspace/model/sidebar-view.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/SharedWithYou.tla
  config: tla/services/desktop/workspace/SharedWithYou.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T07:35:35.263Z
  config: tla/services/desktop/workspace/SharedWithYou.cfg
  modelDigest: 2d9f39067a18ac1f190db8be4951b3b3e5426a16149dd6410aaaf94eb96ccb55
  states: 1022
  held:
    - TypeOK
    - ActedWithinShare
    - OfferedIsNewest
    - EndedOnlyWhenGone
  broke: []
  unchecked: []
---
# Open what is shared with you

**Shared with you** is a sidebar row that shows only when something is
shared with the person. It lists each piece of work with its owner, access
and state, and opens it: a chat, or a project's lead chat, shows its
transcript with **Read only**, a **Comment…** field whose notes the agent
never acts on, or the full composer for Can use. The owner's side is
[Share work with a person or a team](share-dialog.md).

## The person it is shared with

```mermaid
sequenceDiagram
    participant S as Sharee window
    participant G as Gateway
    participant C as Cedar
    S->>G: share.received
    G-->>S: shares with title, owner, access
    S->>G: view subscription on the shared chat (the window's gateway source, watch)
    G->>C: conversation.read through the share
    C-->>G: allow while the share reaches them
    G-->>S: the whole chat, then a view after each change
    Note over S,G: a dropped subscription opens again from its last view, a refused one on its own doubling clock, and each refusal reads share.received again
    S->>G: conversation.message (Can comment) or submit (Can use)
    G->>C: comment or drive through the share, now
    alt the share still allows it
        G-->>S: saved
    else stopped, changed or past its end
        G-->>S: refused
        S->>G: share.received
        alt no share reaches it any more
            Note over S: Your access to it ended, Close
        else a lowered share
            Note over S: offers what the share allows now
        end
    end
```

## Model

`SharedWithYou.tla` checks the view while the owner changes, stops or lets
the share end at any moment, with answers arriving in any order:

- `ActedWithinShare`: every step they took was one the share allowed at that
  moment, whatever their window offered.
- `OfferedIsNewest`: the view offers what the newest answer said.
- `EndedOnlyWhenGone`: "Your access ended" shows only when a complete answer
  said no share reaches them. A refusal alone may be a share lowered under
  them, and a read cut short may leave their share unlisted.

The negative controls in `scripts/state-docs/probes/shared-with-you.mjs`
remove each guard and each breaks its rule.
