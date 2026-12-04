---
id: desktop-workspace-shared-with-you
title: Open what is shared with you
kind: statechart
status: implemented
parent: desktop-workspace
summary: The person work is shared with finds it under Shared with you
  (share.received). Their view offers only what the newest answer says, the
  gateway admits every read, comment and send by the share it holds at that
  moment, and a refused step or an answer that no longer reaches them shows that
  their access ended.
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
  date: 2026-12-04T04:03:11.299Z
  config: tla/services/desktop/workspace/SharedWithYou.cfg
  modelDigest: e919aa473a370cb9127ecd512e7eed137e9e660d96cb1bd71783a3c46dfaa60e
  states: 277
  held:
    - TypeOK
    - ActedWithinShare
    - OfferedIsNewest
    - EndedOnlyWhenRefused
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
    S->>G: conversation.read the shared chat
    G->>C: conversation.read through the share
    C-->>G: allow while the share reaches them
    G-->>S: the transcript
    S->>G: conversation.message (Can comment) or submit (Can use)
    G->>C: comment or drive through the share, now
    alt the share still allows it
        G-->>S: saved
    else stopped, changed or past its end
        G-->>S: refused
        Note over S: Your access to it ended, Close
    end
```

## Model

`SharedWithYou.tla` checks the view while the owner changes, stops or lets
the share end at any moment, with answers arriving in any order:

- `ActedWithinShare`: every step they took was one the share allowed at that
  moment, whatever their window offered.
- `OfferedIsNewest`: the view offers what the newest answer said.
- `EndedOnlyWhenRefused`: "Your access ended" shows only after the gateway
  said so.

The negative controls in `scripts/state-docs/probes/shared-with-you.mjs`
remove each guard and each breaks its rule.
