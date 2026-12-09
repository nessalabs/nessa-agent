# Pane drag and drop

## User intent

Dragging panes across the split-pane grid keeps placement custom properties
local to pane roots, cancels cleanly on Escape or viewport resize with zero
drag residue and unchanged order, and commits a swap when released over a
target pane's swap zone.

Sources:

- [Desktop workspace state](../../../docs/state/services/desktop/README.md)
- [Desktop verification](../../../docs/state/feature-verification.md)

## Requirements

- **DRAG-001**: Split-pane placement stays local to pane roots, dragging a pane cancels cleanly on Escape and viewport resize with zero residue, and releasing on a swap zone commits the reordered panes cleanly.
  Required scenarios: pane-drag-placement-cancel-swap-and-resize

## Plan

- [x] `spec-test` Eval story verifying pane placement locality, drag sweep and Escape cancel, swap commit across three columns, and mid-drag viewport resize cancellation.

## Verification

- `verification/eval/desktop/stories/pane-drag.ts`
