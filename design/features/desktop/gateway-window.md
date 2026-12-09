# Desktop window gateway handshake, list, open, and live turn sync

## User intent

Opening the desktop window over a real gateway authenticates on the host's socket
as `nessa-panel` (`surface.kind: "desktop"`, principal `surface:nessa-panel`),
lists existing gateway conversations by title, opens a conversation to draw its
user message and agent reply inside the chat area, and renders a subsequent turn
submitted by another surface live without reloading the page.

Sources, each quoted where a rule below rests on it:

- [Gateway entry](../../../docs/state/services/desktop/workspace/gateway-entry.md):
  desktop window gateway handshake and surface principal authentication.
- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  listing conversations, opening a transcript, and streaming live external turns.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/gateway-window.mjs`).

## Observations and assumptions

- The window loads `/desktop.html` via `gatewayHost` against a local gateway and
  mock Codex, with an external `people.owner.app()` client submitting turns.

## Requirements

- **GWWIN-001**: The desktop window authenticates to the gateway as `nessa-panel` (`desktop`, `surface:nessa-panel`), lists and opens an existing conversation with its messages inside `.workspace-chat`, and renders a live turn from another client without reload.
  Required scenarios: desktop-window-gateway-handshake-list-open-and-live-turn

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/gateway-window.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/gateway-window.mjs`.

## Verification

- `verification/eval/desktop/stories/gateway-window.ts`
