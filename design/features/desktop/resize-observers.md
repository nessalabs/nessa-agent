# Native resize observer delivery without loop errors

## User intent

Resizing the desktop window rapidly across narrow and wide viewports refits
panes after ResizeObserver delivery without triggering native
`ResizeObserver loop` error events or console errors.

Sources, each quoted where a rule below rests on it:

- [Open, split, resize, and close panes](../../../docs/state/services/desktop/workspace/open-split-resize-and-close-panes.md):
  pane fitting settles cleanly across viewport changes without re-entering
  same-depth resize observations.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/resize-observers.mjs`).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  observing `window` `error` events across 30 consecutive viewport resizes.

## Requirements

- **RESIZE-001**: Fitting panes across 30 consecutive viewport resizes produces zero native `error` events and zero page or console errors.
  Required scenarios: fit-after-delivery-without-loop-errors

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/resize-observers.ts` on a
  local world with the Chromium window. It replaces
  `verification/desktop/scripts/resize-observers.mjs`.

## Verification

- `verification/eval/desktop/stories/resize-observers.ts`
