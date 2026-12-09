# Two-finger sideways swipe isolation

## User intent

Two-finger horizontal swipes and flings over the chat prose, sidebar, session
list header, and session rows never open or fold side columns, never toggle the
right panel, and never slide or uncover actions on a session row (whether all
columns are open or folded by keyboard shortcuts), while horizontal swipes over
a wide Markdown table or wide code block still scroll those containers.

Sources, each quoted where a rule below rests on it:

- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  side columns fold and reopen via explicit controls and keyboard shortcuts,
  not horizontal trackpad swipes.
- Tracking issue `#1974` (`#2045`, replacing the `swipe` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  using CDP `Input.dispatchMouseEvent` `mouseWheel` events with monotonic
  synthetic timestamps over wide table, wide code block, prose, sidebar, list
  header, and session row targets.

## Requirements

- **SWIPE-001**: Horizontal two-finger swipes scroll wide Markdown tables and wide code blocks without moving workspace columns or panel, while swipes and flings over chat prose, sidebar, session list header, and session rows move no column, panel, or row whether sidebars are open or folded.
  Required scenarios: sideways-swipe-keeps-columns-and-scrolls-wide-blocks

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/sideways-swipe.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `swipe`.

## Verification

- `verification/eval/desktop/stories/sideways-swipe.ts`
