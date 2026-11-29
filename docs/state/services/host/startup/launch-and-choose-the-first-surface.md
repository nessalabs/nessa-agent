---
id: "host-startup-launch-and-choose-the-first-surface"
title: "launch and choose the first surface"
kind: "statechart"
status: "implemented"
summary: "Nessa checks the launch location, then assembles the native host."
parent: "host-startup"
sourceRevision: "44c20dadca1979e6e7a94c2992a94785f57a5321"
sources:
  - "src-tauri/src/launch.rs"
  - "src-tauri/src/launch/location.rs"
  - "src-tauri/src/startup.rs"
  - "src-tauri/src/startup/install.rs"
  - "src-tauri/src/platform/macos/install.rs"
  - "src-tauri/src/main.rs"
  - "src/main.tsx"
  - "src/startup/ui/startup-refused.tsx"
  - "src/startup/ui/install-required.tsx"
  - "index.html"
  - "src/startup/ui/startup-refused.test.ts"
diagramLinks: {}
model:
  spec: tla/services/host/startup/HostComposition.tla
  config: tla/services/host/startup/HostComposition.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:30.119Z
  config: tla/services/host/startup/HostComposition.cfg
  modelDigest: 22932d13c33519ace0af84259b157192a5dbf5916331598a6c046e170bb5b1a0
  states: 9
  held:
    - RequiredBeforeGateway
    - RefusalSurface
  broke: []
  unchecked: []
---
# launch and choose the first surface

When someone opens the packaged Mac app directly from the disk image, or macOS translocates it, Nessa displays a short install prompt with Cancel and Move to Applications. The host publishes a typed install refusal before composing product dependencies or reconciling the gateway. Cancel closes the disk-image copy; restarting the same copy cannot help.

Otherwise, the native host assembles the dependencies required to start Nessa. If that fails, it opens a refusal screen with retry or quit instead of continuing with a partly assembled app.

A ready host can still have a starting or failed gateway. Tray, sizing and shortcut failures can degrade the surface independently. The frontend asks for host status before mounting product state; a failed status query currently falls back to ready, which can hide that distinction.

```mermaid
stateDiagram-v2
    [*] --> CheckingLaunch: Launch native app
    CheckingLaunch --> InstallRequired: Packaged Mac app opened from a disk image or translocated
    InstallRequired --> Exited: Cancel
    InstallRequired --> InstallRequired: Reopen or app link
    InstallRequired --> CopyingApp: Move to Applications
    CopyingApp --> InstallResult: Copy or receipt settles
    InstallResult --> Exited: Quit the image copy
    CheckingLaunch --> Composing: Normal launch
    Composing --> Refused: Required dependency refused
    Refused --> Composing: Try again / restart app
    Refused --> Exited: Quit
    Composing --> Ready: Required dependencies available
    state Ready {
        [*] --> ChoosingSurface
        ChoosingSurface --> Setup: Onboarding incomplete
        ChoosingSurface --> Desktop: Onboarding complete
    }
    note right of Ready
        Host composition readiness only.
        Managed gateway begins independently.
        Panel mounts its own session lifecycle.
    end note
```

## Copying Nessa to Applications

The panel asks for the copy only after a click and does not pass a source or destination path. The host uses its running bundle and the fixed Applications target. It does not replace an existing item, grant itself extra permissions, launch the new copy, or change the gateway during copying.

| Before and event | What the host can say afterward |
| --- | --- |
| Install prompt shown; no click, or Cancel | Nothing was installed. Cancel closes the copy on the disk image. |
| A copy is in flight; a second request or an ordinary quit arrives | The current copy continues. A second copy is not admitted and the app does not quit until the copy settles. |
| Intent receipt could not be saved, copy failed before publish, or destination was occupied | This attempt did not install the app. An existing destination is left alone. |
| Copy published and the outcome receipt was saved | Nessa is in Applications. Open that copy separately. |
| The destination, temporary cleanup, or final receipt was not confirmed | The app does not claim success. It retains the unconfirmed result for this process even if the window reloads; check Applications. |

The host captures the read-only bundle identity before showing the prompt. Copying rechecks that identity and stages into the account’s private macOS temporary directory on the same filesystem as Applications. It publishes with a no-replace rename. If copying fails, the prompt tells the person to drag Nessa into Applications in Finder. A force-quit or crash can leave an unpublished private temporary directory; an intent without an outcome does not prove that the copy landed. No abandoned attempt is automatically replayed. The stage’s private receipt pair records the verified source identity, fixed destination, originating main webview command, and separate publication and cleanup facts when they are known.

## Further reading

[Source](../../../../../src-tauri/src/startup.rs) · [Related source](../../../../../src-tauri/src/main.rs) · [Related tests](../../../../../src/startup/ui/startup-refused.test.ts)

## Bounded rule model

Owns required host composition refusal before starting dependent services and choosing refusal versus product surface. The install-specific location guard, platform show/focus outcomes, tray degradation, frontend failed-status fallback and process restart are excluded from the model. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. The historical model receipt retains its earlier scope. The source checkpoint covers the native install check and the typed panel projection; it does not establish signed installed acceptance.
