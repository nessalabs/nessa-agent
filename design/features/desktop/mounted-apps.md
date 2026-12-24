# Mount installed Nessa apps inside the desktop sidebar

## User intent

A person installs a Nessa App once and chooses whether to open it in its own
window or pin it into Nessa's sidebar beside Library. A pinned static app opens
inside Nessa's existing sandboxed frame, inherits Nessa's light/dark theme
tokens, stays mounted across chats, and disappears cleanly if uninstalled.

Sources:

- [Mountable Nessa Apps (#2362)](https://github.com/nessalabs/nessa-agent/issues/2362)
- [Mountable Nessa Apps design doc](../../../docs/design/mounted-apps.md)

## Observations and assumptions

- Mount flags (`mounted_sidebar`) live in the gateway's `InstalledAppStore`
  (SQLite v2), read and mutated through one `InstalledAppsProvider` in the
  desktop window.
- Mounted static pages render through the shared `SandboxedDocumentFrame` over
  `widgets/app/sandbox/proxy.html` + `cspPolicy()` after client-side SHA-256
  verification against `review.digest`.
- Dynamic apps (`review.server !== undefined`) are refused cleanly in Slice 1
  with an **Open standalone** fallback gated on `canInstallApps()`.

## Requirements

- **MNTAPP-001**: `nextSidebarView` handles `showApp`, `closeApp`, and
  `appRemoved`, clears `appId` on every non-`app` transition, returns the same
  state when `showApp` targets the already-open `appId`, and never calls
  `dockPanel()` on `closeApp` or `appRemoved`.
  Required scenarios: show-close-remove-app
- **MNTAPP-002**: `InstalledAppStore` migrates v1 → v2 preserving installed
  packages, persists `mounted_sidebar` via `apps.setMounted`, and removes mount
  state atomically on uninstall.
  Required scenarios: store-v1-to-v2-upgrade, set-mounted-and-uninstall
- **MNTAPP-003**: `MountedAppPage` verifies manifest and asset SHA-256 digests,
  inlines relative stylesheets/scripts and `data:` images, refuses dynamic apps
  and unresolvable/font/module assets cleanly, treats transient `apps.read`
  errors as retryable without pruning the pin, and renders via
  `SandboxedDocumentFrame` with `proxyReady` timeout and Nessa theme token
  injection.
  Required scenarios: static-mount-ready, dynamic-refusal, digest-mismatch-refused, transient-error-keeps-pin
- **MNTAPP-004**: The official `student-workspace` sample app in
  `packages/nessa-client/examples/student-workspace/` separates planned Do-Date
  from immutable Hard Due-Date, splits compound brain dumps by course/professor,
  spoiler-blurs cited sources during active recall, and packages cleanly as a
  static `AppPackage`. Its page folds carried work into one Today list, and
  its focus timer stays bound to the task it was started on and reads the
  clock.
  Required scenarios: student-workspace-core, student-workspace-package, student-workspace-today, student-workspace-focus

## Verification

- `src/desktop/workspace/model/sidebar-view.test.ts`
- `crates/nessa-app-package/tests/installed_store.rs`
- `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs`
- `crates/nessa-gateway/tests/product/socket/installed_apps.rs`
- `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`
- `packages/nessa-client/src/presentation/apps-api.test.ts`
- `packages/nessa-client/examples/student-workspace/workspace.test.ts`
- `packages/nessa-client/examples/student-workspace/app/model.test.ts`
- `packages/nessa-client/examples/student-workspace/app/focus.test.ts`
- `verification/eval/desktop/stories/mounted-app-sidebar.ts`
- `verification/eval/desktop/stories/mounted-app-sidebar-webkit.ts`
