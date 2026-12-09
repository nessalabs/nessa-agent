# Desktop window unreadable gateway states and Try Again

## User intent

When the desktop window cannot read the local gateway — signed out (gateway
refuses credential with 4001), host refuses credential (`not-provisioned`),
gateway not ready (`not-ready`), or no gateway listening (`not-listening`) — it
never falls back to sample data: signed-out windows explain why in the chat area
and offer Try Again to re-read immediately, while startup failures cover the
viewport with the calm startup screen, diagnostic code, Restart, and Quit.

Sources, each quoted where a rule below rests on it:

- [Authenticate, reconnect, expire, or revoke a surface session](../../../docs/state/services/host/startup/authenticate-reconnect-expire-or-revoke-a-surface-session.md):
  signed-out status and Try Again re-read behavior on 4001 credential refusal.
- [Gateway entry](../../../docs/state/services/desktop/workspace/gateway-entry.md):
  calm startup screen and refusal codes when endpoint or credential is unavailable.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/gateway-states.mjs`).

## Observations and assumptions

- Runs `/desktop.html` with `gatewayHost` and Playwright WebSocket routing for
  each unreadable-gateway scenario.

## Requirements

- **GWSTATE-001**: Signed-out, unprovisioned, not-ready, and not-listening gateway states render the expected empty status or calm startup screen with zero sample rows, and Try Again triggers an immediate host ask and index re-read.
  Required scenarios: desktop-window-unreadable-gateway-states-and-try-again

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/gateway-states.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/gateway-states.mjs`.

## Verification

- `verification/eval/desktop/stories/gateway-states.ts`
