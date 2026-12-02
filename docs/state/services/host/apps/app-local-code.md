---
id: host-app-local-code
title: Run an installed app's own program only with this computer's yes
kind: statechart
status: implemented
parent: host
summary: A dynamic app's program runs on this computer only while this computer
  granted local code for the exact bytes that run. The grant lives in the
  launcher's grants.json, written only by Nessa; the app host checks it before
  it starts the program and ends the program when it goes.
sources:
  - docs/state/tla/services/host/apps/AppLocalCode.tla
  - crates/nessa-app-package/src/infrastructure/cedar/policies.cedar
  - src-tauri/src/installed_apps.rs
  - src-tauri/src/app_launchers.rs
  - src-tauri/src/bin/nessa-app-host/main.rs
  - src/desktop/installed-apps/ui/installed-apps-tab.tsx
diagramLinks: {}
model:
  spec: tla/services/host/apps/AppLocalCode.tla
  config: tla/services/host/apps/AppLocalCode.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T08:35:03.440Z
  config: tla/services/host/apps/AppLocalCode.cfg
  modelDigest: 67a68df2026fbb500559e78acc755714bb7ea8070bedf4b05e647da701af12ac
  states: 68
  held:
    - TypeOK
    - ProgramOnlyWhenGranted
    - CredentialOnlyWhenGranted
    - UninstallLeavesNothing
    - RevokeTakesEffect
  broke: []
  unchecked: []
---
# Run an installed app's own program only with this computer's yes

A dynamic app (one whose manifest names a `server`) runs its own program
with Node.js or Bun while it is open. That program can use the computer as
the person can. So it runs only when this computer said yes to it, for the
exact bytes that run, and a yes for the gateway (which conversations the app
may read or start) is not a yes for running code here.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| The app and its bytes | the gateway (`apps.*`) | Nessa places a launcher from them |
| Local code granted, for which digest | Nessa, in `grants.json` | the app host only reads it |
| Whether those grants let these bytes run | Cedar (`app.localCode.granted`) | the host before it starts the program and while it runs; Nessa before it hands a credential |
| Whether the program runs | the app host | Nessa asks it to stop |
| The app's credential | the gateway issues, Nessa hands it to the launcher | the program reads it |

## Statechart

```mermaid
stateDiagram-v2
    [*] --> NotGranted: installed from elsewhere
    [*] --> Granted: Install pressed in this computer's dialog
    NotGranted --> Granted: Settings switch on, Yes in the dialog
    Granted --> Revoking: Settings switch off
    Revoking --> NotGranted: grant written away, credential removed, app stopped
    Granted --> NotGranted: new bytes installed from elsewhere
    state Granted {
        [*] --> Off
        Off --> Page: Open
        Page --> Program: grant names these bytes, credential handed
        Program --> Off: Stop
        Page --> Off: Stop
    }
```

- **Installed from elsewhere** (the CLI, an agent, another device): this
  computer was never asked, so nothing is granted. Open shows the app's
  window with a sentence saying its program is not allowed to run here, and
  where to turn it on. No program starts and no credential is written.
- **New bytes** keep nothing: a grant is pinned to the digest it was given
  for, so an update from elsewhere needs a new yes.
- **Turned on** in Settings asks its own dialog ("Let it run its own
  program?", with what that program can do) and grants the bytes that dialog
  named; the app is stopped first, so it starts again under the new grant.
  Settings then hands it a credential.
- **Turned off**: Nessa writes the grant away first, then removes the
  credential file and stops the app; Settings revokes its credentials at the
  gateway. The app host watches the file, so a program still running ends by
  itself even when the stop times out.
- Every change is kept in the grants audit journal (see
  [app desktop grants](app-desktop-grants.md#audit)).
- **Uninstall**: stops the app, removes the launcher and its grants, and
  uninstalls on the gateway, which ends the app's credentials.
- A static app (no `server`) never runs anything, whatever was granted.

## Model

`AppLocalCode.tla` checks: the program runs only for bytes granted local
code (or in the moment after a revoke before the host sees it), no
credential is on disk or live for code nobody granted, uninstall leaves
nothing, and a revoke always ends the program and the credential.
