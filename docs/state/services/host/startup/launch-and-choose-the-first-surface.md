---
id: "host-startup-launch-and-choose-the-first-surface"
title: "launch and choose the first surface"
kind: "statechart"
status: "implemented"
summary: "Nessa checks the launch location, then assembles the native host."
parent: "host-startup"
sourceRevision: "a4d452e00e12a18dc39c1f8f56e421d78dc3f58f"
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
    CopyingApp --> CopyingApp: Renderer rejoins; Nessa-controlled quit and restart refused
    CopyingApp --> InstallResult: Copy or receipt settles
    InstallResult --> Exited: Quit the image copy
    InstallResult --> CopyingApp: Explicit retry after a confirmed failure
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
| Move wins admission before the worker starts | The host publishes an active attempt before it dispatches the worker. Move must name the actionable revision on screen; a delayed click cannot become a retry. |
| Cancel, Restart, or a Tauri exit request wins before Move | The host enters Closing; a later request cannot start a copy or write intent. |
| A copy is admitted, including while queued or writing its receipt | A renderer can rejoin and follow the host's current state. The host refuses Nessa-controlled Cancel, Restart and Tauri exit requests until settlement. |
| The renderer loses its observation, or the running image is ineligible for copying | Check status reads the host again without requesting a copy. If the host has no install authority, only the Finder instructions and Cancel are offered. |
| Intent receipt was not acknowledged, copy and cleanup confirmed failure before publish, or the destination was occupied | This attempt did not install the app. An existing destination is left alone. |
| Copy published and the outcome receipt was saved | Nessa is in Applications. Open that copy separately. |
| The destination, temporary cleanup, or final receipt was not confirmed | The app does not claim success. It retains the unconfirmed result for this process even if the window reloads; check Applications. |
| AppKit terminates the process through the macOS menu, Dock, or logout, or the process is forcibly stopped | No settlement is guaranteed. An intent may be the only record; a complete bundle may already be in Applications. Nessa does not replay the attempt on launch. |

The host captures the read-only bundle identity before showing the prompt. Copying rechecks that identity and stages into the account’s private macOS temporary directory on the same filesystem as Applications. It publishes with a no-replace rename. If copying fails, the prompt tells the person to drag Nessa into Applications in Finder. Interruption can leave an unpublished private temporary directory; an intent without an outcome does not prove that the copy landed. The stage’s private receipt pair records the verified source identity, fixed destination, originating main webview command, and separate publication and cleanup facts when they are known. If a receipt fails, the host log records its checkpoint, whether its rename happened, and any receipt cleanup failure. An outcome failure also preserves both physical bundle facts. The log uses the attempt ID and excludes local filesystem error messages; it does not replace a missing receipt. A publication check is not signature or installed-launch verification.

## Further reading

[Source](../../../../../src-tauri/src/startup.rs) · [Related source](../../../../../src-tauri/src/main.rs) · [Related tests](../../../../../src/startup/ui/startup-refused.test.ts)

## Bounded rule model

Owns required host composition refusal before starting dependent services and choosing refusal versus product surface. The install-specific location guard, platform show/focus outcomes, tray degradation, frontend failed-status fallback and process restart are excluded from the model. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. The historical model receipt retains its earlier scope. The source checkpoint covers the native install check and the typed panel projection; it does not establish signed installed acceptance.
