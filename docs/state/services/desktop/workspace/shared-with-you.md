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
  - crates/nessa-gateway-people/src/sharing/reading.rs
  - src/desktop/shares/model/shares.ts
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/shares/ui/shared-with-you.tsx
  - src/desktop/workspace/model/viewer.ts
  - src/desktop/issues/ui/issue-detail.tsx
  - src/desktop/workspace/ui/panes/conversation.tsx
  - src/desktop/workspace/model/sidebar-view.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/SharedWithYou.tla
  config: tla/services/desktop/workspace/SharedWithYou.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:17:52.357Z
  config: tla/services/desktop/workspace/SharedWithYou.cfg
  modelDigest: ef86170ddc4ba09cc38ee0fed0c5b0331dc725861d1d58be0bc7a27c31bdf394
  states: 1023
  held:
    - TypeOK
    - ActedWithinShare
    - OfferedIsNewest
    - EndedOnlyWhenGone
    - OwnerStepsOnlyByOwner
  broke: []
  unchecked: []
---
# Open what is shared with you

**Shared with you** is a sidebar row that shows only when something is
shared with the person. It lists each piece of work with its owner, access
and state, and opens it. A chat, or a project's lead chat, opens in the
workspace's own chat view as a guest chat: the window's one conversation
owner (`GatewaySource.guests`) holds it beside the person's own chats,
never listed with them, at the access the newest read gives. Its foot is
**Read only**, a **Comment…** field whose notes the agent never acts on,
or the composer without the owner's settings for Can use. An issue opens
in the one issue view on its owner's board. The owner's side is
[Share work with a person or a team](share-dialog.md).

## One view for every viewer

There is one chat view (the workspace pane) and one issue view (the issue
detail). Who views it is one fact, the **viewer**: `owner`, or the access
the newest answer gives (`read`, `comment`, `use`), or `ended`. What the
view offers comes only from `offers(viewer)` in `workspace/model/viewer.ts`:

| control | owner | use | comment | read |
| --- | --- | --- | --- | --- |
| read the chat or issue | yes | yes | yes | yes |
| comment (a chat note the agent never gets, an issue comment) | issue | yes | yes | no |
| send a turn | yes | yes | no | no |
| stop, model, access, approvals, questions, rename, menus, issue status and hand-off | yes | no | no | no |

The model checks that the one view never offers a step only the owner
takes to a share (`OwnerStepsOnlyByOwner`).

## The person it is shared with

```mermaid
sequenceDiagram
    participant S as Sharee window
    participant G as Gateway
    participant C as Cedar
    S->>G: share.received
    G-->>S: shares with title, owner, access
    S->>G: view subscription on the guest chat (the window's gateway source)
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
