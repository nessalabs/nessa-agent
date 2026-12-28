# Large HTML page installation as an app and tamper refusal

## User intent

When an agent publishes an HTML output whose package exceeds a single 64 KiB
socket frame, installing it from Outputs via Install as app asks the desktop
host's confirmation dialog with the reviewed digest and persists the exact HTML
entrypoint on the gateway; attempting to install a copy with even one byte
altered after review is refused as `plugin_package_invalid`.

Sources, each quoted where a rule below rests on it:

- [Chat details card and focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md):
  opening a published output in Outputs and triggering Install as app.
- [Open a widget inline, in the panel, or over the window](../../../docs/state/services/desktop/workspace/open-a-widget-inline-in-the-panel-or-over-the-window.md):
  reviewed app package transfer, confirmation digest, and tamper refusal.
- Tracking issue `#1974` (`#2045`, replacing the `largeApp` stress step).

## Observations and assumptions

- The window runs in Chromium with the desktop host bridge (`world.window.host`)
  and a mock Codex agent writing and publishing an HTML file larger than 64 KiB.

## Requirements

- **LARGEAPP-001**: Publishing an HTML page larger than one 64 KiB frame and installing it from Outputs confirms through the desktop host, persists the exact entrypoint bytes and reviewed digest on the gateway, and refuses any post-review byte modification with `plugin_package_invalid`.
  Required scenarios: large-html-page-install-as-app-and-tamper-refusal

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/large-app-install.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  the stress step `largeApp`.

## Verification

- `verification/eval/desktop/stories/large-app-install.ts`
