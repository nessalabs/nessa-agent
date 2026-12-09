# Window zoom

## User intent

A person zooms the desktop window in with `⌘=`, out with `⌘-`, and back to
100% with `⌘0`. Each zoom step asks the host once, persists across reloads,
keeps sidebar rows at the one-row size, keeps titlebar controls clear of the
traffic lights, overflows nothing past the window edge, works while Settings is
open, and leaves `⇧⌘A` for the Agents overview.

## Observations and assumptions

- The window runs under the faked desktop host (`world.window.host`) in
  Chromium, signed in as the owner, with a mock Codex agent so a message can be
  sent and answered while zoomed.
- Viewport scaling at each zoom step models how the webview lays out the page
  at `width / zoom` by `height / zoom`.

## Requirements

- **ZOOM-001**: Zooming in twice with `⌘=` asks the host for 110% then 125% once each, keeps sidebar rows at the one-row size, keeps titlebar controls clear of the traffic lights with no edge overflow, answers a message at 125%, reloads at 125% asking the host once, zooms back with `⌘-` and `⌘0` to 100%, works inside Settings, and keeps `⇧⌘A` for the Agents overview.
  Required scenarios: zoom-steps-persist-and-fit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-zoom.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  the stress step `zoom`.

## Verification

- `verification/eval/desktop/stories/window-zoom.ts`
