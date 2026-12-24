---
id: desktop-workspace-issues-view
title: Follow a project's issues on the board
kind: statechart
status: implemented
parent: desktop-workspace
summary: The Issues layout holds one copy of each project's issues, filled by
  one follow; each issue's change number decides what is newest, a new start
  replaces the copy whole, and a refused follow takes it off screen.
sources:
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/model/issue-source.ts
  - src/desktop/issues/application/usecases/follow-project.ts
  - src/desktop/issues/adapters/store/issues-slice.ts
  - src/desktop/issues/ui/issues-sidebar.tsx
diagramLinks: {}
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

The person's moves and the open peek are in
[Move a card and keep the peek current](issues-board-moves.md).

## Where the copy comes from

The board writes one loop over `client.issues.follow`. The client and the
gateway own places, fresh starts, lost connections and trying again:
[Following changes](../../../../../design/features/gateway/following.md) has
those rules, their models and what the gateway tells. The board owns what a
person sees meanwhile:
[Issues: following a project's issues](../../../../../design/features/issues/issue-feed.md).

```mermaid
sequenceDiagram
    participant B as Board
    participant S as Issues slice
    participant C as nessa-client
    participant G as Gateway
    B->>S: open project
    S->>C: issues.follow(project, closedSince)
    C->>G: issues.follow
    G-)C: the open tasks and the ones closed lately, in parts
    C-->>S: start, tasks / a first copy shows as it comes
    C-->>S: live
    S-->>B: complete, cards can be dragged
    G-)C: one changed task
    C-->>S: changes / keep only higher change numbers
    Note over C,G: connection lost
    C-->>S: waiting
    S-->>B: the copy it has, no drags
    C->>G: issues.follow after the last place
    alt the place counts
        G-)C: what changed since
    else the store was restored, or the person may read more or less
        G-)C: a fresh start
        C-->>S: start, every task in one piece / swap
    end
    C-->>S: live
```

## The rules the slice keeps

1. **A higher change number wins, whatever brought it.** Every change a
   reader can see gives an issue a higher `changeSeq`. An `issues.get`
   answered late, or the answer to the person's own move, never puts an
   issue back.
2. **A new start replaces every card in one step.** Numbers of two store
   histories cannot be compared, so nothing of the old copy is merged. The
   old copy stays on screen until the new one is whole, so the board never
   paints empty.
3. **Live means complete, and only a live board takes moves.** A move sent
   from an old copy would carry an old history's version.
4. **A refused follow takes the copy off screen.** The slice drops that
   project's copy, says why once, and does not follow again by itself. A board
   shared with the person is the one exception: when a page that shows it
   starts a new follower, after the share is given back or the person opens
   Tasks again, it follows once more.
5. **The source is the follow's too.** Where the project's issues come from,
   which provider can be chosen and how its syncs stand is told by the
   follow, stamped with the feed it was learnt on, and the window reads it
   nowhere else. When the gateway can't read it, the follow says so and
   what was known no longer counts; the gateway looks again each minute. The
   same word told twice changes nothing on the screen.
6. **The board shows what the follow brought.** Cards read only for an open
   issue's sub-issue rows or its own page are held off the board
   (`offBoard`) until the follow brings them
   ([sub-issues](issues-sub-issues.md)).
7. **Counts come whole.** Each gateway has one follow of every project, for
   the sidebar and All tasks. It tells the open count of every project the
   person may read as one list that replaces the last. A project missing from
   it is not shown, and All tasks hides its cards too. While the follow
   catches up, the last list stays; a refusal clears it.

## States of one project's copy

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> loading: follow
    loading --> loading: part of a first start / show it
    loading --> live: live
    live --> live: changes / keep higher numbers
    live --> catchingUp: catching up
    live --> down: waiting, for the connection or for the gateway
    loading --> down: waiting
    catchingUp --> down: waiting
    down --> catchingUp: catching up
    catchingUp --> live: live / swap when a new start came
    down --> live: live
    loading --> ended: refused
    live --> ended: refused
    catchingUp --> ended: refused
    down --> ended: refused
    ended --> idle: a shared board's new follower
```

`src/desktop/issues/model/issue-copy.property.test.ts` runs the real
transitions in seeded orders of changes, starts, cuts, moves and reads.

## Model coverage

Disposition: shared model. What a follow gives the slice, in which order and
whole or in parts, is checked in [Follow](../../gateway/follow.md)
([FollowChanges.tla](../../../tla/services/gateway/FollowChanges.tla)) and
[its fresh start](../../gateway/follow-start.md). The moves are checked in
[IssuesMoves](issues-board-moves.md).

Excluded: the slice's own transitions are not a TLA+ model. The property test
above runs them.
