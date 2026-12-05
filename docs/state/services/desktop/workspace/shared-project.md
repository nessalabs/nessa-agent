---
id: desktop-workspace-shared-project
title: Open a project shared with you
kind: statechart
status: mixed
parent: desktop-workspace
summary: A project shared with a person opens as the owner's project page, with
  its lead chat, its Chats tab and its Issues tab. The chats come from
  share.chats, each admitted by the gateway's Cedar through the share as the
  answer is made; the newest answer wins and a cut-short one adds without taking
  away. Opening a chat or an issue is admitted again then. The tabs only the
  owner has are offered by who views the page, never to a share.
sources:
  - docs/state/tla/services/desktop/workspace/SharedProject.tla
  - crates/nessa-gateway/src/product/shares.rs
  - crates/nessa-conversation/src/application/service/resource_shares.rs
  - src/desktop/shares/model/shares.ts
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/issues/ui/project-page.tsx
  - src/desktop/issues/ui/project-chats.tsx
  - src/desktop/workspace/model/viewer.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/SharedProject.tla
  config: tla/services/desktop/workspace/SharedProject.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T02:38:13.684Z
  config: tla/services/desktop/workspace/SharedProject.cfg
  modelDigest: 305d2d9bf3fd2f966d58b2c6ea0419ca12bd44cbd1184c957ed110ca789f611d
  states: 1001
  held:
    - TypeOK
    - ListedIsNewest
    - ListedWasAnswered
    - ReadWithinShare
    - NoTabOnlyTheOwnerHas
  broke: []
  unchecked: []
---
# Open a project shared with you

A channel share is how a project is shared
([Channel shares](../../auth/auth-resource-shares.md#channel-shares)): it
reaches the project's lead chat, every chat in it now and later, and every
issue on its board. The person it is shared with opens it from **Shared with
you** as the same project page the owner sees, with the tabs a share gives:
the lead chat, **Chats** and **Issues**. New tabs and browser tabs are the
owner's. The page's viewer is the access the newest `share.received` answer
gives for the project ([One view for every viewer](shared-with-you.md#one-view-for-every-viewer)).

## Who owns what

| Fact | Owner | Read by |
| --- | --- | --- |
| Which chats are in the project | the conversation store's `channel_conversations` | `share.chats`, at each answer |
| Whether the person may read a chat | Cedar (`share.read`) with the rows that reach the chat (its own and its project's) | `share.chats` per row, and again every open, read and subscription frame |
| What the project page offers | `offers(viewer)` in `workspace/model/viewer.ts` | the tab strip and every chat and issue view |
| Which chats the Chats tab lists | the window's shares state: the newest `share.chats` answer per project | `ProjectChats`, as guest chats in `GatewaySource.guests` |
| The issues | the board, through `issue.list` / `issue.subscribe` with the owner and the project ([8C](../../auth/auth-resource-shares.md#what-phase-8c-builds)) | the Issues tab |

## share.chats

`share.chats {channelId}` answers `{chats, complete}`: the summaries of the
chats in that project the caller may read, newest first, at most 200
(`complete` is false when more were left out). Each row is admitted by the
same `conversation.read` decision every read takes, so a chat that leaves the
project, a stopped share or a passed end time leaves it out of the next
answer. A project the caller reaches no chat of answers an empty list, the
same as one that does not exist. Archived and deleted chats are left out.

## The window

```mermaid
sequenceDiagram
    participant S as Sharee window
    participant G as Gateway
    participant C as Cedar
    S->>G: share.received (every 30 s, on focus, after a refusal)
    G-->>S: a channel share: owner, title, lead, access
    S->>G: share.chats {channelId}, numbered
    G->>C: conversation.read through the share, per chat
    G-->>S: chats, complete
    Note over S: an answer older than the one shown is dropped; a complete one replaces the list, a cut-short one adds to it
    S->>G: view subscription on a chat it lists
    G->>C: conversation.read through the share, now
    alt reached
        G-->>S: the chat, read only, comment or use as the share gives
    else no longer reached
        G-->>S: refused, and the window reads share.received again
    end
```

## Model

`SharedProject.tla` checks the Chats tab while the owner adds chats, moves
one out and stops the share, with answers arriving in any order and cut
short:

- `ListedIsNewest`: a complete newest answer is the whole list; an older
  answer arriving late never puts a row back.
- `ListedWasAnswered`: every row listed came from an answer.
- `ReadWithinShare`: a chat is read only while a share reaches it at that
  moment, whatever the list showed.
- `NoTabOnlyTheOwnerHas`: the page never offers New or browser tabs to a
  share.

The negative controls in `scripts/state-docs/probes/shared-project.mjs`
take out each guard (the sequence check, the gateway's admission, the
replace on a complete answer, the viewer on the tab strip) and each breaks
its rule.

## Verification

- `share_chats` tests in the gateway: rows only for chats a share reaches,
  none for another project's chats, none after a revoke or a passed end.
- `shares.test.ts`: the newest answer per project wins, a cut-short one
  adds, an older one is dropped.
- Stress `projectShare`: the owner shares a project with two chats and an
  issue; the sharee's window opens it from Shared with you, its Chats tab
  lists both chats and opens one read only, its Issues tab lists the issue,
  and after a stop the next read says their access ended.
