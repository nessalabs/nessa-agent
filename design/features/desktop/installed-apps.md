# Install, run and remove an app from Settings

## User intent

A person adds an app from Settings › Plugins and decides on its setup sheet
whether it goes on this computer. Set up keeps exactly the package the
sheet was opened for; Cancel keeps nothing. The sheet replaced the system's
own Install dialog (PLUGIN-004). An installed app
is an app of its own: it gets a launcher, opens in its own window, stops, and
uninstalls without touching any other app.

Sources, each quoted where a rule below rests on it:

- [Deliver installable Nessa desktop apps end to end (#1446)](https://github.com/nessalabs/nessa-agent/issues/1446):
  "Settings → Workspace → Apps lists installed apps with Open or Stop and
  Uninstall, plus Create. Create goes directly to the native Install/Cancel
  dialog showing the package digest, without a Settings preview"; "prove
  **Approve** installs the exact reviewed bytes and **Cancel** writes
  nothing"; "Stop and uninstall; verify the second app and normal Nessa still
  work"; "bind approval to the exact verified package and consume it once".
  Where it says Workspace → Apps and Create, PLUGIN-022 now rules: the app's
  page is in Plugins, and no form creates one.

- [`keepOnlyInstalledApps`, the window's host seam](../../../src/host/window.ts):
  "Stops and removes every launcher whose app is not in `appIds`, the
  gateway's list read after the last change, so an uninstall that failed
  halfway or one made from another client leaves no app behind."

## Observations and assumptions

- The setup sheet is the window's; what it accepted and the launchers are
  the desktop host's. The check
  runs the served desktop window under the faked desktop host
  (`world.window.host`), which records what the window asked of it and
  keeps what the sheet handed it. That the real host verifies the
  bytes and runs `nessa-app-host` is its own unit tests' and the Linux
  native smoke's, not these rules'.
- What the gateway kept is read through the owner's client
  (`plugins.list`, `plugins.getPackage`), and what it recorded through the apps
  audit journal (`audit.apps`), as written.

## Requirements

- **INSTAPP-001**: Add opens the setup sheet for the package's digest and draws no app in Settings; Cancel installs nothing and records no install; Set up keeps exactly the package the sheet named, records the install, and places its launcher with that digest.
  Required scenarios: cancel-keeps-nothing, install-keeps-reviewed-package
- **INSTAPP-002**: Open hands the host the package the gateway kept and the app's page says it is running; Stop ends it; Uninstall removes that app and its launcher only, and an app uninstalled from another client loses its launcher the next time Settings reads the list.
  Required scenarios: open-stop-uninstall-one

## Verification

- `verification/eval/desktop/stories/app-install-cancel.ts`,
  `app-install-kept.ts` and `app-open-stop-uninstall.ts`, under the faked
  desktop host; they replace the stress step `apps`.
