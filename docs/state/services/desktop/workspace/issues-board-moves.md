---
id: desktop-workspace-issues-board-moves
title: Move a card and keep the peek current
kind: statechart
status: implemented
parent: desktop-workspace
summary: A dragged card is drawn from its own pending move until that move's
  answer, a card with a pending move cannot be dragged again, and the open
  peek reads its issue again whenever the card moves past what it shows.
sources:
  - docs/state/tla/services/desktop/workspace/IssuesMoves.tla
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/model/board.ts
  - src/desktop/issues/application/usecases/move-card.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssuesMoves.tla
  config: tla/services/desktop/workspace/IssuesMoves.cfg
---
# Move a card and keep the peek current

This page covers what the person does on the board and what the peek shows.
The copy it works on, and its rules, are on
[Follow a project's issues on the board](issues-view.md).

## A dragged card is a request, not a fact

Moving a card to another column sends `issues.setStatus` or `issues.setLead`
with the version the card was drawn at. Until the gateway answers, the card
is drawn at its new place from a **pending move** kept beside the copy. The
copy itself is not touched.

- **One pending move per card.** A card with a pending move cannot be picked
  up again until its answer comes (the Kanban card is `disabled`). A second
  drag would be based on the same old version and always be refused, and two
  pending moves on one card leave no answer to which one draws it.
- **An answer clears its own card only.** If the move is taken, the issue in
  the answer goes into the copy by the change-number rule, so an answer that
  lands after a newer frame changes nothing. If it is refused, the card goes
  back to where the copy has it, and the refusal is said once, in the column's
  words (`revision_moved`: it changed since, `issue_status_move`: that move does
  not exist from there). Other cards' pending moves stay as they are.
- **A lost answer is not sent again.** When the connection drops before the
  answer, the card goes back. The move may still have been taken: the feed
  says so when it resumes, and the card then moves by itself. The window
  never retries a move by itself, because a retried hand-off is a second
  hand-off.
- **No drags while the copy is not live.** While the board is loading, away
  or being replaced, its cards cannot be dragged
  ([the slice's rules](issues-view.md#the-rules-the-slice-keeps)).

Which moves the person may make, by column, is the drag table in the
desktop contract. A column the person may not drop on refuses during the drag
(Kanban's `accepts`).

## The peek follows its card

The peek and the issue page show the description and the newest entries,
which the card does not carry. They come from the peek's own reads
(`issues.get`, then `issue.entries` for older ones), and the slice keeps one
detail per open issue. Every comment and every entry moves the issue's
change number, so a frame for the card says the peek is behind. Then the
slice reads the issue again. Two reads can be out at once and answer in either
order: the detail keeps the newer one.

```mermaid
sequenceDiagram
    participant P as Person
    participant B as Board
    participant S as Issues slice
    participant G as Gateway
    P->>B: drag 5 to Backlog
    B->>S: move 5 from version 3
    S-->>B: card 5 drawn in Backlog, not draggable
    S->>G: issues.setStatus(5, version 3, park)
    G-)S: the follow brings 5 at a newer number
    G-->>S: answer, 5 at version 4
    S-->>B: pending move cleared, card 5 from the copy
    G-)S: frame, 5 has a new comment
    S->>G: issues.get(5) for the open peek
    G-->>S: description and newest entries
```

## Bounded rule model

The model follows two issues on a live feed, the person moving each, someone
else changing the first, the gateway taking a move only from the version it
was based on, answers in any order after frames, a dropped connection, and
the peek open on the first issue with up to two reads out at once. It checks
that the copy never goes back (`NeverBackwards`) and that a drag never writes
into it (`HeldIsReal`). It checks that a card is drawn moved only while one of
its moves waits (`OverlayHasRequest`), and that every waiting move is drawn on
its card (`PendingIsShown`). It checks that the peek never goes back
(`PeekNeverBackwards`), and that while live it is as new as its card or a
read of it is out (`PeekFollows`).

It leaves out following again after the drop (the
[follow](../../gateway/follow.md) model), the store's history, which moves are allowed
from which column, and how the board draws. The model checks design safety on
a finite state space, not the TypeScript. The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: proposed design at `fac804e9`; no source implements it
yet. A model result establishes bounded design safety only. Browser
appearance and interaction were not checked.
