# Workspace pane, access, and Agents overview filter menus

## User intent

The pane actions `⋯` menu renders every item leading with an icon at the 30 px
menu row height, the composer's access menu aligns its right edge with the
composer card, and the Agents overview (`⇧⌘A`) keeps its first group close
under its header with compact reply pills and a filter menu whose scope and
span choices lead with icons, place each check before its aligned shortcut
digit, and apply and close immediately when a digit key is pressed.

Sources, each quoted where a rule below rests on it:

- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  the Agents overview lists sessions under a filter menu whose scope and time
  span are selectable by keyboard digits.
- Tracking issue `#1974` (`#2045`, replacing the `menu` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent and Advanced mode enabled so the composer access menu
  trigger is mounted in the composer row.

## Requirements

- **MENU-001**: Pane action menu rows lead with icons at 30 px height, the composer access menu aligns its right edge with the composer card, and the Agents overview filter menu aligns shortcut digits with checks before them, applies choices by digit key, and leaves the conversation usable afterward.
  Required scenarios: pane-access-and-overview-filter-menus

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/workspace-menus.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `menu`.

## Verification

- `verification/eval/desktop/stories/workspace-menus.ts`
