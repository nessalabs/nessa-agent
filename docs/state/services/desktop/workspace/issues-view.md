---
id: desktop-workspace-issues-view
title: Follow a project's issues on the board
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Issues layout holds one copy of each project's issues, built
  from snapshot pages bound to a subscription and an ordered change feed;
  each issue's change number decides what is newest, and a refused feed
  takes the copy off screen.
sources:
  - docs/state/tla/services/desktop/workspace/IssuesView.tla
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/model/issue-source.ts
  - src/desktop/issues/application/usecases/follow-project.ts
  - src/desktop/issues/adapters/store/issues-slice.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssuesView.tla
  config: tla/services/desktop/workspace/IssuesView.cfg
---
# Follow a project's issues on the board

The Issues layout (Settings › Workspace › Layout › Issues) shows one
project's issues as a board or a list, and one issue as a page or a peek.
The issues store in the gateway (`nessa-issues`) owns every issue. The
window keeps a copy of each project's issues so it can draw them, and that
copy has one owner too: the Issues slice of the desktop store
(`src/desktop/issues/`). The board, the list, the peek and the issue page
all read it. Nothing else in the window keeps issue facts.

The slice is keyed by the gateway-qualified project id
(`qualifyEntityId(gatewayId, projectId)`), so project `default` on two
gateways is two copies whose numbers are never compared. Thread ids on a
card are qualified the same way before anything looks them up. Whether a
lead thread is running or waiting is the conversation's own fact: the board
reads it for the cards on screen from the conversation side, never from the
issue and never from the 500-row conversation list.

Issue #1540 tracks the build. The person's moves and the open peek are in
[Move a card and keep the peek current](issues-board-moves.md). What happens
when the store is recreated or restored is in
[Replace the copy when the store's history changes](issues-store-history.md).

## Where the copy comes from

The store gives every issue a **change number** (`changeSeq`). One counter
per owner, taken inside the write transaction, gives a new number to each
issue a write changes. Every change a reader can see moves it: fields,
status, who works on it, and a comment or any other entry. A later commit
always gets a higher number. Issues are never deleted, so the store keeps no
log and nothing is ever trimmed. The store also has an **incarnation**, new
whenever it is recreated or restored.

`issue.subscribe` opens the change feed for one project. Its reply carries
the **head**, `{incarnation, changeSeq}` as it stood. After the reply, each
`issue.changed` frame says the cursor it follows and the cursor it brings
the feed to, and carries the project's issues whose change number is above
the one it follows, lowest first, each as it now stands. Other projects of
the same owner use numbers too, so the numbers in one project's frames have
gaps. The window never assumes `+1`: it checks that a frame follows the
cursor it holds.

The first time, the window subscribes and only then pages the snapshot with
`issue.page`, which is bound to the subscription, in issue-number order.
Subscribing first is what makes the pair complete: any change after the head
comes on the feed, and any issue that did not change since the head is on a
page. An issue that changed while the pages were read can come twice, once
on a page and once in a frame, and in either order: the page is read, then
its answer travels while a frame is written. The change number settles it.

```mermaid
sequenceDiagram
    participant B as Board
    participant S as Issues slice
    participant C as nessa-client
    participant G as Gateway
    participant I as Issues store
    B->>S: open project
    S->>C: subscriptions.issues(project)
    C->>G: issue.subscribe(project)
    G->>I: read head
    G-->>C: subscriptionId, head H, resumed false
    C-->>S: head H, state Loading
    loop until complete
        S->>C: issues.page(subscription, page cursor)
        C->>G: issue.page(subscriptionId, cursor)
        G->>I: check access, next issues by number
        G-->>C: issues, next cursor
        C-->>S: page / keep each issue only if its change number is higher
    end
    S-->>B: Live
    I-)G: an issue changes, number above H
    G-)C: issue.changed after H
    C-)S: frame / keep only higher change numbers, move cursor
```

## The rules the slice keeps

1. **A higher change number wins, whatever brought it.** An issue is
   replaced only by the same issue with a higher change number. That covers
   a page answered after a frame that already carried something newer, an
   `issue.read` answered late, and the answer to the person's own move. The
   copy never goes back.
2. **Frames apply in order and once.** A frame is applied only when the
   cursor it follows is the one the slice holds. One that follows an older
   cursor is already applied and is dropped. One that follows a cursor the
   slice does not hold means a frame is missing: the slice closes the feed
   and opens it again from its own cursor.
3. **Live means complete.** The board says Live only when every snapshot
   page has been read after the head. While it pages, it shows what it has
   and says it is still loading.
4. **A resumed feed keeps its pages.** After a dropped connection, or a feed
   that ended `lagging`, the slice keeps what it holds and subscribes again
   with its cursor as `after`. When the answer is `resumed: true`, the feed
   is continuous from the head the pages were read after, so the pages
   already read stay valid: paging carries on where it stopped, and a board
   that was Live is Live again. Throwing the pages away would livelock under
   a long burst of changes.
5. **Any other answer is a reload.** `resumed: false` comes whenever the
   feed cannot resume: another incarnation, or a cursor ahead of the store.
   The window never handles these as errors. It pages a new copy beside the
   old one and swaps it in when complete
   ([store history](issues-store-history.md)).
6. **A refused feed takes the copy off screen.** The gateway checks access
   on every page and frame. When the person loses access to the project, or
   the project is deleted, the feed ends `refused` with the code. The slice
   drops that project's copy, says why once, and does not open the feed
   again by itself. A page answer still on its way is dropped. A board shared
   with the person is the one exception: when a page that shows it starts a
   new follower (after the share is given back, or the person opens Tasks
   again), that follower's first open makes the ended copy empty again and
   subscribes once more. The feed number moves on, so nothing from the
   refused feed is applied. A follower never reopens a second time, and the
   owner's own boards never reopen.
7. **The source is the feed's too.** Where the project's issues come from
   (Nessa, or a GitHub repository and how its syncs stand) is held in the
   copy, stamped with the feed it was learnt on
   (`src/desktop/issues/model/issue-source.ts`). Each feed that opens reads
   it once, and every later change reaches the window as an
   `issue.sourceChanged` frame on that feed, in order. A frame is always the
   latest word. A read's answer counts only when no frame came after the
   read went out, whatever the versions say. Anything stamped with another
   feed is dropped, and a new subscribe makes the source unknown until the
   new feed says it. So a source seen on an earlier connection is never
   taken as current, and nothing orders two separate requests by version.
   The project settings row holds the feed and shows this source; it reads
   nothing of its own.
8. **The board shows what the feed brought.** Cards read only for an open
   issue's sub-issue rows or its own page are held off the board
   (`offBoard`) until the project page or a frame brings them
   ([sub-issues](issues-sub-issues.md)).

## States of one project's feed

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Loading: open / subscribe, then page from the head
    Loading --> Loading: page answer or frame / keep higher numbers
    Loading --> Live: last page applied
    Live --> Live: frame in order / keep higher numbers
    Live --> Live: frame out of order / reopen from own cursor
    Loading --> Down: connection lost or lagging
    Live --> Down: connection lost or lagging
    Down --> Loading: resumed, snapshot unfinished / carry on paging
    Down --> Live: resumed, snapshot finished
    Down --> Replacing: not resumed / page a new copy beside
    Replacing --> Live: new copy complete / swap
    Loading --> Ended: refused
    Live --> Ended: refused
    Ended --> Idle: a shared board's new follower opens it again
    Ended --> [*]
```

## Bounded rule model

The model follows two issues of one project, up to two more changes counted
on the owner's counter, one of which may belong to another project, and
one outage: a dropped connection, or an access end followed by the shared
board opening again with a page answer from the refused feed still on its
way. A page is read, and its answer
applied in a later step, so frames and changes can come in between. A frame
carries the project's issue with the lowest change number past the cursor,
as it stands. It checks four rules: the copy never goes back
(`NeverBackwards`), never holds a change the store does not have
(`HeldIsReal`), holds every issue at its latest change whenever it says Live
and that change is at or below the cursor (`LiveIsComplete`), and holds
nothing once the feed was refused (`EndedHoldsNothing`). The negative
control that reopens without moving the feed number on lets the refused
feed's page land on the new copy, and breaks `LiveIsComplete`.

It leaves out the incarnation and the reload (in the
[store history](issues-store-history.md) model), moves and the peek (in the
[moves](issues-board-moves.md) model), frames that skip a cursor (rule 2),
several gateways (the qualified key keeps them apart), closed-issue filters,
and how the board draws. The change numbers' order is the core phase's
contract. The model checks design safety on a finite state space, not the
TypeScript. The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: proposed design at `fac804e9`; no source implements it
yet. A model result establishes bounded design safety only. Browser
appearance and interaction were not checked.
