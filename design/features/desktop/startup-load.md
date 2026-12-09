# Desktop cold startup first row and resource budget

## User intent

Opening the desktop window cold in a fresh browser context renders the first
session row and seeded conversation cleanly from the gateway, loads its script
bundles with zero page or console errors, and exposes valid Chromium
performance metrics.

Sources, each quoted where a rule below rests on it:

- [Show the chat list from its first frame](../../../docs/state/services/desktop/workspace/show-the-chat-list-from-its-first-frame.md):
  cold-load first session row presentation.
- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  initial workspace hydration from the local gateway.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/startup-load.mjs`).

## Observations and assumptions

- Runs `/desktop.html` via `gatewayHost` in a fresh Chromium context with CDP
  Performance metrics enabled.

## Requirements

- **STARTLOAD-001**: Cold-loading the desktop window renders the first session row and seeded conversation with valid script and heap metrics and zero page or console errors.
  Required scenarios: desktop-cold-startup-first-row-and-resource-budget

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/startup-load.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/startup-load.mjs`.

## Verification

- `verification/eval/desktop/stories/startup-load.ts`
