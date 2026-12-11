# Load fallback and macOS install guidance

## User intent

Before the frontend mounts, `index.html` renders `"Loading"` inside the visible
bottom-right panel window (centred once the host reports window size) with no
avatar mark or animations, and shows the calm `"Nessa couldn’t start"` screen
(`STARTUP_MODULE`, Restart, Quit) if scripts fail to load. When the host reports
`install-required`, the guidance screen fits inside the 320x320 panel, tracks
copying and installation snapshots safely across reloads and observer loss, and
prevents accidental activation of Move when Check status transitions.

Sources, each quoted where a rule below rests on it:

- [Observe the app install](../../../docs/state/services/host/startup/observe-the-app-install.md):
  macOS disk-image install observation, read-only recovery, and safe transitions.
- [Move to Applications](../../../docs/state/services/host/startup/move-to-applications.md):
  disk-image install guidance and copy-to-Applications flow.
- [Launch and choose the first surface](../../../docs/state/services/host/startup/launch-and-choose-the-first-surface.md):
  load fallback layout and `STARTUP_MODULE` calm screen.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/load-fallback.mjs`).

## Observations and assumptions

- Runs `/index.html` with a fake Tauri IPC host across panel and setup viewports,
  held-back script routes, and `install-required` host snapshots.

## Requirements

- **LOADFALL-001**: The load fallback stays inside the visible window with zero animations or avatar mark, shows `STARTUP_MODULE` when scripts are held back, and enforces the macOS Move-to-Applications guidance lifecycle.
  Required scenarios: load-fallback-and-macos-install-guidance-lifecycle
- **LOADFALL-002**: Once a window has mounted (the desktop window and the panel or browser window alike), a throw in its tree that no inner boundary catches replaces it with the same `"Nessa couldn’t start"` screen (`STARTUP_PAGE`, Restart, Quit) instead of an empty page; the error and the components it came from are logged, the code button copies the code with that error, and Restart loads the page again in a browser, before mount as after.
  Required scenarios: window-tree-throws-after-mount, restart-reloads-in-browser

## Plan

- [x] `test` `src/startup/ui/root-boundary.test.tsx` (`window-tree-throws-after-mount`), `src/host/load-fallback.test.ts` and `src/host/window.test.ts` (`restart-reloads-in-browser`) for LOADFALL-002. No eval
  story: no product path throws during render on purpose, so a story could only
  inject the throw the unit test already does.

- [x] `eval` Story `verification/eval/desktop/stories/load-fallback.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/load-fallback.mjs`.

## Verification

- `verification/eval/desktop/stories/load-fallback.ts`
