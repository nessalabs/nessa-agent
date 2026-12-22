# Feature: Built Linux app

## User intent

From [#2460](https://github.com/nessalabs/nessa-agent/issues/2460): "Four things those scripts covered have no replacement." The packaged Linux app is started as a person starts it, in its own WebKitGTK windows, so that an update, a turn, an app package and the vault are tried through the parts a stand-in host leaves out.

The behaviour itself is specified in [menu bar panel app](../../../docs/state/services/host/startup/menu-bar-panel-app.md), [launch](../../../docs/state/services/host/startup/launch-and-choose-the-first-surface.md) and [local vault](../../../docs/state/services/gateway/local-vault.md). These rules add no product state.

## Domain

**Core invariants**: the app under check is a debug `.deb` made by the Tauri bundler and unpacked under the world's own directory. When the gateway runtime has been assembled, as in CI, the package carries it and must pass the release's own package check. Its update endpoint is merged in at build time and points at this machine. The shipped `src-tauri/tauri.conf.json` keeps the release endpoint and has no switch that redirects it. Signing keys are made for one build and deleted with it.

**Outside facts**: WebKitGTK's own WebDriver, a display, a private D-Bus session, the unpacked package on disk, the local release server.

**Performance budget**: CI runs the stories with `--tier pr`, so every wait stops at that tier's limit for one check. Without a tier a wait has no limit. Each process carries the world's tag, so the world's sweep is `O(processes)` once.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| APPUPDATE-001 | The panel offers a newer release from the update endpoint. Taking the offer downloads the package, checks its signature against the key in the running build, installs it and restarts as the new version. A package signed by another key is not installed and the running version stays. | `spec-test: verification/eval/desktop/stories/built-app-update.ts`, `spec-test: verification/eval/desktop/stories/built-app-update-refused.ts` |
| BUILTAPP-001 | The built app opens its desktop window on the local gateway, completes a turn, stores a pasted image, refuses command-line arguments, and leaves no process when it is stopped. | `spec-test: verification/eval/desktop/stories/built-app-window.ts` |
| BUILTAPP-002 | An installed app package draws its own bytes in a real window, stops, and is gone after uninstall while another package keeps its bytes. An app host runs one process per app, reaches no network, frees its lock on Stop, opens nothing from changed bytes, and runs a program only while it is granted. | `spec-test: verification/eval/desktop/stories/built-app-packages.ts`, `spec-test: verification/eval/desktop/stories/built-app-host.ts` |
| BUILTAPP-003 | The built app sets up, unlocks and changes the passphrase of the gateway's own vault. A reload keeps it unlocked. Closing the app locks it. A wrong or former passphrase does not unlock it. | `spec-test: verification/eval/desktop/stories/built-app-vault.ts` |

## Scenarios

- `signed-release-installs-and-restarts` (`APPUPDATE-001`)
- `release-signed-by-another-key-is-refused` (`APPUPDATE-001`)
- `built-window-completes-a-turn-and-leaves-nothing` (`BUILTAPP-001`)
- `app-packages-open-stop-and-uninstall-in-real-windows` (`BUILTAPP-002`)
- `app-host-contains-one-app` (`BUILTAPP-002`)
- `vault-lives-and-dies-with-the-built-app` (`BUILTAPP-003`)

## Not covered

The app joins the world's gateway, so starting the gateway inside the package is not exercised. App package windows are opened by `src-tauri/examples/app_package_acceptance.rs`, which uses the app's own package code outside the `.deb`. Dragging a file onto the window is not exercised.

The checks run on Linux. macOS has no WebDriver for WKWebView, so an update there is tried by hand with `node verification/eval/desktop/native-app/update-harness.ts`, which signs and serves a local `pnpm app:build`. The administrator prompt is a stand-in that unpacks the package under the world's directory: the real `pkexec` and `dpkg` database are not exercised. GitHub's hosting, redirects and TLS are not exercised. The release key pair has its own test, `src-tauri/tests/updater_key_pairing.rs`.
