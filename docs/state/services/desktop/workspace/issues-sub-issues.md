---
id: desktop-workspace-issues-sub-issues
title: Show an issue's sub-issues
kind: statechart
status: implemented
parent: desktop-workspace
summary: An open issue's sub-issue rows are the held cards whose parent is that
  issue; child pages bound to the feed fill in the ones the board never read and
  keep them off the board, and each open has its own epoch.
sources:
  - docs/state/tla/services/desktop/workspace/IssueChildren.tla
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/model/sub-issues.ts
  - src/desktop/issues/application/usecases/follow-project.ts
  - src/desktop/issues/ui/sections/sub-issues.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssueChildren.tla
  config: tla/services/desktop/workspace/IssueChildren.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T11:35:16.508Z
  config: tla/services/desktop/workspace/IssueChildren.cfg
  modelDigest: 9482c2a9f2aadc1f323ec3794c1606fd05dd1485a9aafc258872b52a808f0a91
  states: 817
  held:
    - ListNeverBackwards
    - SameVersion
    - MembershipTrue
    - CompleteIsComplete
    - ForeignDropped
    - NoBoardLeak
  broke: []
  unchecked: []
---
# Show an issue's sub-issues

An issue page (and its peek) lists the issues directly under it: "1 of 5
done", a small progress bar, then one row per sub-issue with its status
ring, number, title and lead. This page says where those rows come from.
The copy they read is on
[Follow a project's issues on the board](issues-view.md).

## One table, not a second list

The rows are not kept anywhere. They are the cards in the project's copy
(`held`) whose `parentId` is the open issue, sorted at draw time: working,
review, todo, backlog, done, canceled, then by number. So a sub-issue on
the board and in the rows is the same card at the same version, and a
frame that changes a child changes both at once. A child moved to another
parent drops out of the rows the moment its frame lands.

The header's numbers are the parent card's own `childCount` and
`doneChildren`. The store keeps them, and a child moving into or out of done
gives the parent a new change number, so the feed carries the new tally. The
window never counts rows to get them.

## Children the board never read

The project page reads open issues and ones closed in the last 14 days. A
sub-issue closed long ago is in neither, so the rows would miss it. While an
issue page is open, the window reads that issue's children with
`issue.page {parent}`, bound to the same subscription, and holds each card it
did not have **off the board** (`offBoard`). The board and the list skip
those. A card leaves `offBoard` only when the project page or a frame
brings it, since then it is recent. Opening an old child's page reads it,
and that read keeps it off the board too.

## States of one issue's rows

Each open of an issue page starts its rows at a new **epoch**. A child page
answer counts only for the epoch and feed it was sent under, and only while
the rows are reading. Pages are read only while the copy is live; a feed
that resumes keeps complete rows, and one that does not (a reload) swaps the
copy, which drops off-board cards, so every open issue's rows read again at
a new epoch.

```mermaid
stateDiagram-v2
    [*] --> Want: page opened / new epoch
    Want --> Reading: copy live / issue.page parent, cursor
    Reading --> Want: page answer, more left / keep higher numbers, move cursor
    Reading --> Complete: last page / keep higher numbers
    Reading --> Want: answer lost or retryable / retry later
    Reading --> Refused: issue_not_found or refused
    Complete --> Want: copy reloaded / new epoch
    Want --> [*]: page closed
    Reading --> [*]: page closed
    Complete --> [*]: page closed
    Refused --> [*]: page closed
```

While the rows read, the header shows the card's tally and up to five
placeholder rows. A parent with more than 50 children shows the first 50
and "Show all N".

## Bounded rule model

The model holds three issues: one sub-issue closed long ago, one open
sub-issue, and one open issue elsewhere in the project. Changes can move any
of them under the parent or out of it, up to two more. Frames are delivered
in order. The person opens the page once and may close it, and the feed can reload once, which starts the rows again at a new epoch.
A child page is read, then applied in a later step, so changes, frames,
closes and reopens come in between. It checks that a row never goes back
(`ListNeverBackwards`), that a row is the held card (`SameVersion`), that a
held card's parent is the store's at that version (`MembershipTrue`), that
complete rows hold every child the feed has passed (`CompleteIsComplete`),
that an answer from an earlier open never moves the current rows
(`ForeignDropped`), and that the board shows only recent issues
(`NoBoardLeak`).

A reload in the app always opens a new feed, so its answers are dropped
by the feed stamp; the model folds the feed and the open into one epoch.
The property test `src/desktop/issues/model/sub-issues.property.test.ts`
runs the same rules against the real transitions, with closes, reopens,
reloads and answers landing in any order.

It leaves out feed drops and the copy's own paging (in the
[view](issues-view.md) model), several pages per answer, the 50-row cap,
and how rows draw. The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the sources listed above. A model result establishes
bounded design safety only. Browser appearance was checked by the browser
script and the mock parity shots.
