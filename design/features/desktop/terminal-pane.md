# Interactive terminal pane lifecycle

## User intent

Pressing the new-terminal shortcut opens an interactive shell in the focused pane
that reflows cleanly when the window narrows, runs typed commands, appears in the
session list without leaking its folder path, switches cleanly between shells,
shows its folder and shell in Terminal Details, renames in place, participates in
Open beside, and closes cleanly from End Terminal.

Sources, each quoted where a rule below rests on it:

- [Share a terminal between views](../../../docs/state/services/desktop/workspace/share-a-terminal-between-views.md):
  opening, switching, renaming, splitting beside, and ending terminal panes.
- [Terminal helper](../../../docs/state/services/desktop/workspace/terminal-helper.md):
  interactive shell execution, resize reflow, and gateway terminal lifecycle.
- Tracking issue `#1974` (`#2045`, replacing the `terminal` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  against a local gateway built with `nessa-server/terminals`.

## Requirements

- **TERM-001**: Opening a terminal with `ControlOrMeta+KeyJ` starts a live shell that reflows without scaling, executes typed commands, lists without its folder path, switches back from a second shell, reports folder and shell in Terminal Details, renames across row/pane/gateway, opens a new terminal via Open beside, and ends cleanly.
  Required scenarios: terminal-pane-shell-reflow-switch-details-rename-beside-and-end
- **TERM-002**: When opening a terminal fails from `ControlOrMeta+KeyJ`, the `+` menu, or the switcher, the window raises a deduplicated failure toast with the shared sentence for that `TerminalOpenFailure`, offers any actionable next step (channel settings, terminal list, or retry), and logs nothing to the console (`#2231`).
  Required scenarios: terminal-open-unavailable-raises-toast-and-logs-nothing

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/terminal-pane.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `terminal`.
- [x] `eval` Story `verification/eval/desktop/stories/terminal-open-unavailable-toast.ts`
  against a scripted gateway without terminals (`#2231`).

## Verification

- `verification/eval/desktop/stories/terminal-pane.ts`
- `verification/eval/desktop/stories/terminal-open-unavailable-toast.ts`
- `src/desktop/workspace/ui/terminals/terminal-open-feedback.test.tsx`
