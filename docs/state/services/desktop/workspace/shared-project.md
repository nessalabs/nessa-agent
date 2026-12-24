---
id: desktop-workspace-shared-project
title: Open a project shared with you
kind: statechart
status: implemented
parent: desktop-workspace
summary: A project shared with a person opens from Shared with you as the
  owner's project page with only the tabs a share gives, Chats (its lead chat
  as the coordinator) and Tasks. The chats come from shares.listSessions, each admitted
  by the gateway's Cedar through the share as the answer is made; the newest
  answer wins and a cut-short one adds without taking away. Opening a chat or a
  task is admitted again then. New chats, new tabs, browser tabs and new tasks
  are the owner's, never offered to a share.
sources:
  - docs/state/tla/services/desktop/workspace/SharedProject.tla
  - crates/nessa-gateway-people/src/sharing/reading.rs
  - crates/nessa-conversation/src/application/service/sharing/resource_shares.rs
  - src/desktop/shares/model/shares.ts
  - src/desktop/shares/ui/shares-context.tsx
  - src/desktop/shares/ui/shared-project.tsx
  - src/desktop/issues/ui/tab-list.tsx
  - src/desktop/issues/ui/tab-button.tsx
  - src/desktop/issues/ui/tab-label.tsx
  - src/desktop/issues/ui/project-chats.tsx
  - src/desktop/issues/ui/issues-view.tsx
  - src/desktop/issues/model/board-key.ts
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
you** as the owner's project page, built from the same tab, chat list and
task views, with only the tabs a share gives: **Chats**, where the lead chat
is the coordinator, and **Tasks**. New chats, new tabs, browser tabs, peeking
and new tasks are the owner's. A chat opens in the window's own chat view, as
every shared chat does; a task opens on the page. The page's viewer is the
access the newest `shares.listReceived` answer gives for the project
([One view for every viewer](shared-with-you.md#one-view-for-every-viewer)).

## Who owns what

| Fact | Owner | Read by |
| --- | --- | --- |
| Which chats are in the project | the conversation store's `channel_conversations` | `shares.listSessions`, at each answer |
| Whether the person may read a chat | Cedar (`share.read`) with the rows that reach the chat (its own and its project's) | `shares.listSessions` per row, and again every open, read and subscription frame |
| Which tabs the page offers | the owner's page (`ProjectPage`) for the owner; `SharedProject` offers only Chats and Tasks | the tab strip |
| What the chat and task views offer | `offers(viewer)` in `workspace/model/viewer.ts` | the chat view, `IssuesView` and `IssueDetail` (New task and moves only with `own`) |
| Which chats the Chats tab lists | the window's shares state (`SharesProvider`), one entry per project from `projectChatsSettled` and `projectChatsKept`: the newest `shares.listSessions` answer, whether the newest read that settled failed (the tab says so, with Try again), kept until a whole `shares.listReceived` read stops sharing the project; plus the lead | `ChatsList` through `listedChats`; guest chats in `GatewaySource.guests` only describe those rows, and one held after it left the list is not shown |
| The tasks | the owner's board for the project, keyed `sharedBoard(owner, gateway, project)`, followed by `issues.follow` with the owner and the project ([8C](../../auth/auth-resource-shares.md#what-phase-8c-builds)); it reads no issue source, and a board refused when the share stopped opens again from nothing once the share is given back ([issues view](issues-view.md), rule 4) | the Tasks tab |

## shares.listSessions

`shares.listSessions {projectId}` answers `{chats, complete}`: the summaries of the
chats in that project the caller may read, newest first, at most 200
(`complete` is false when more were left out). Each row is admitted by the
same `sessions.get` decision every read takes, so a chat that leaves the
project, a stopped share or a passed end time leaves it out of the next
answer. A project the caller reaches no chat of answers an empty list, the
same as one that does not exist. Archived and deleted chats are left out.

## The window

```mermaid
sequenceDiagram
    participant S as Sharee window
    participant G as Gateway
    participant C as Cedar
    S->>G: shares.listReceived (every 30 s, on focus, after a refusal)
    G-->>S: a channel share: owner, title, lead, access
    S->>G: shares.listSessions {projectId}, numbered
    G->>C: sessions.get through the share, per chat
    G-->>S: chats, complete
    Note over S: an answer older than the one shown is dropped; a complete one replaces the list, a cut-short one adds to it
    S->>G: follow the view of a chat it lists
    G->>C: sessions.get through the share, now
    alt reached
        G-->>S: the chat, read only, comment or use as the share gives
    else no longer reached
        G-->>S: refused, and the window reads shares.listReceived again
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
  adds, an older one is dropped. Every order of three numbered reads, each
  failed or answered in full or in part (6,174 steps), keeps the list the
  answers alone give and says it failed exactly while the newest settled
  read failed; a cut-short `shares.listReceived` read keeps every project's
  chats, and only a whole one that no longer shares a project lets go. A project's lead that the answer did not list
  stays in its project, whatever share reaches it.
- `board-key.test.ts`: a shared project's board key reads back its owner,
  gateway and project.
- `sidebar-view.test.ts`: Shared with you opens a shared issue or a shared
  project, every state by every event.
- Eval story `verification/eval/enterprise/stories/shares-project-window.ts`: the owner shares a project with two chats and a
  task; shares.listSessions lists what each share reaches; the sharee's window opens
  the project from Shared with you with only Chats and Tasks and no New chat,
  New tab or New task, its Chats tab lists both chats and opens one read
  only in the window's own chat view, its Tasks tab lists the task, and once
  the shares stop the page says their access ended. A chat the owner
  archives leaves both `shares.listSessions` and the Chats tab, and once the project
  is shared again, with Tasks open when the share stopped, the Tasks tab
  lists the task again.
- `follow-project.test.ts`: a shared board refused when access ended opens
  again only on a new follower after access is back; the owner's does not.
