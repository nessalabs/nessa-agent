# Workspace seeded list, search, overview, and split journeys

## User intent

On a workspace populated with multiple gateway conversations, the session list
renders all seeded rows, search filters out unmatched queries and restores all
rows when cleared, clicking a row opens its transcript, the Agents overview
lists seeded items and returns on Escape, and splitting and closing a pane works
without errors.

Sources, each quoted where a rule below rests on it:

- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  browsing, opening, and synchronizing a populated conversation list.
- [Search sessions and jump with the quick switcher](../../../docs/state/services/desktop/workspace/search-sessions-and-jump-with-the-quick-switcher.md):
  filtering the session list and restoring results.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/workspace-load.mjs`).

## Observations and assumptions

- Seeds 12 conversations concurrently against `mock.codex()`'s default scenario
  and drives list, search, overview, and split journeys in Chromium.

## Requirements

- **WSLOAD-001**: A populated workspace renders all seeded rows, filters and restores on search, opens clicked conversations, lists items in Agents overview, and splits/closes panes cleanly.
  Required scenarios: workspace-seeded-list-search-overview-and-split-journeys

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/workspace-load.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/workspace-load.mjs`.

## Verification

- `verification/eval/desktop/stories/workspace-load.ts`
