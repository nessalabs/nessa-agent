# Desktop window launch and slow launch while gateway starts

## User intent

Reloading the desktop window while the host is still starting the local gateway
covers the window with a quiet `"Connecting"` splash — hiding any empty workspace
or vault unlock dialog and never showing the failure startup screen — even when
startup outlasts the host's initial hold (`still-starting`), and lists the
conversation and answers follow-up messages as soon as the gateway is up.

Sources, each quoted where a rule below rests on it:

- [Launch and choose the first surface](../../../docs/state/services/host/startup/launch-and-choose-the-first-surface.md):
  host startup handoff and connecting splash before gateway readiness.
- [Startup observation](../../../docs/state/services/host/startup/startup-observation.md):
  `still-starting` hold behavior without showing a fatal startup refusal screen.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/stress-steps/launch.mjs`).

## Observations and assumptions

- Runs `/desktop.html` via `gatewayHost` with `STARTING` sessionStorage coordination
  against a local gateway and mock Codex.

## Requirements

- **GWLAUNCH-001**: Reloading while the host reports the gateway starting (both within the initial hold and after a `still-starting` timeout) keeps the `"Connecting"` splash covering the window with no startup failure screen, then lists the conversation and answers a follow-up turn once the gateway is up.
  Required scenarios: desktop-window-launch-and-slow-launch-while-gateway-starts

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/gateway-launch.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/stress-steps/launch.mjs`.

## Verification

- `verification/eval/desktop/stories/gateway-launch.ts`
