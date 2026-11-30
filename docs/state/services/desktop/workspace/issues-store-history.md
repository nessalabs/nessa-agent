---
id: desktop-workspace-issues-store-history
title: Replace the copy when the store's history changes
kind: statechart
status: implemented
parent: desktop-workspace
summary: When the feed cannot resume, because the store was recreated or
  restored, the window pages a new copy beside the old one, swaps it in
  when complete, and lets no card be dragged until then.
sources:
  - docs/state/tla/services/desktop/workspace/IssuesHistory.tla
  - src/desktop/issues/model/issue-copy.ts
  - src/desktop/issues/ui/issue-detail.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssuesHistory.tla
  config: tla/services/desktop/workspace/IssuesHistory.cfg
---
# Replace the copy when the store's history changes

The window's copy of a project's issues
([Follow a project's issues on the board](issues-view.md)) is only good for
the store history it was read from. Two things change that history while the
window is away:

- the store is **recreated** (a new database, a migration that resets the
  numbers). It gets a new incarnation;
- the store is **restored** from a backup. The tooling that restores it must
  give it a new incarnation too. If it does not, the incarnation stays and
  the change numbers go back, so the window's cursor is ahead of the store.

Either way `issue.subscribe` with the window's cursor answers
`resumed: false`: for another incarnation, and for a cursor ahead
(`cursor_ahead` is never a refusal the window must handle). Versions and
change numbers from two histories cannot be compared. The same number can
belong to a different history, so the old copy is not merged with the new.

1. **Page a new copy beside the old one.** The board keeps showing the old
   copy, marked as catching up, and pages the new one from the new head.
   When it is complete, it replaces the old one in one step. An issue the
   new store does not have disappears then, and the board never paints
   empty.
2. **No drags until the swap.** A move sent from the old copy would carry
   an old history's version. The gateway compares versions only, so the same
   number could match and the move be taken against a different issue state.
   Every card is not draggable while the copy is not live. Pending moves were
   already cleared when the connection dropped.

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Down: connection lost
    Down --> Live: resumed, same incarnation, cursor not ahead
    Down --> Replacing: resumed false / old copy shown, no drags
    Replacing --> Replacing: page / staged beside
    Replacing --> Live: complete / swap in one step
```

## Bounded rule model

The model follows one issue, a change and a move on it, one drop, and one
recreate or restore while the window is away. The store's history is a
ghost counter the window never sees. It checks that a copy of the current
history holds nothing newer than the store (`HeldIsReal`), that Live always
means the copy belongs to the store's current history
(`LiveIsCurrentHistory`). It also checks that no move based on another
history is ever taken (`NoCrossHistory`), and that the board never paints an
empty copy (`NoEmptyPaint`).

It leaves out paging order and frames during paging (the
[feed](issues-view.md) model), several issues, and a restore that keeps the
incarnation *and* catches up past the window's cursor before it returns.
That case cannot be seen from the window: rotating the incarnation on every
restore is the store's contract. The model checks design safety on a finite
state space, not the TypeScript. The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: proposed design at `fac804e9`; no source implements it
yet. A model result establishes bounded design safety only. Browser
appearance and interaction were not checked.
