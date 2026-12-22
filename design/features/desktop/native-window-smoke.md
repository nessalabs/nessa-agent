# Feature: Desktop window smoke

## User intent

From [launch-and-choose-the-first-surface.md](../../../docs/state/services/host/startup/launch-and-choose-the-first-surface.md): the desktop window mounts its workspace cleanly against the local gateway and completes a turn with zero uncaught page or console errors.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| NATIVESMOKE-001 | In Chromium with a stand-in host, opening the desktop workspace against the local gateway mounts `[data-workspace]` and completes a user turn with zero console or page errors. | `spec-test: verification/eval/desktop/stories/native-window-smoke.ts` |

## Scenarios

- `desktop-window-mounts-and-completes-turn-with-zero-errors` (`NATIVESMOKE-001`): open the desktop Chromium window against `world.local()`, wait for `[data-workspace]`, send a turn via the composer, verify the reply renders, and assert zero window errors.

The packaged app in its own window is [Built Linux app](built-linux-app.md).
