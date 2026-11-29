---
id: "host-startup-launch-and-choose-the-first-surface"
title: "launch and choose the first surface"
kind: "statechart"
status: "implemented"
summary: "Nessa checks the launch location, then assembles the native host."
parent: "host-startup"
sourceRevision: "515d220956ad60ec5a64b1a5908e0f4de45739d8"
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
diagramLinks:
  InstallRequired: host-startup-move-to-applications
model:
  spec: tla/services/host/startup/HostComposition.tla
  config: tla/services/host/startup/HostComposition.cfg
  steps:
    Classify: Classify the packaged launch location before composing the host.
    Compose: Attempt to assemble the required native dependencies.
    StartGateway: Start the gateway only after successful composition.
    ShowRefusal: Present or reopen the refusal surface.
    ShowReady: Choose the setup or desktop surface after composition.
modelCheck:
  sourceRevision: "515d220956ad60ec5a64b1a5908e0f4de45739d8"
  checker: tlc-1.7.4
  date: 2026-11-29T18:20:14.790Z
  config: tla/services/host/startup/HostComposition.cfg
  modelDigest: 2093521738f2cb47d5032f6722d78b72c2279acc928fdfbd784e59cae512b539
  states: 13
  held:
    - RequiredBeforeGateway
    - InstallLocationNeverComposes
    - RefusalSurface
    - InstallRefusalSurface
  broke: []
  unchecked: []
---
# launch and choose the first surface

When someone opens the packaged Mac app directly from the disk image, or macOS translocates it, Nessa displays a short install prompt with Cancel and Check status while it waits for the first snapshot. An actionable snapshot enables Move to Applications. The host publishes a typed install refusal before composing product dependencies or reconciling the gateway. Cancel closes the disk-image copy; restarting the same copy cannot help.

Otherwise, the native host assembles the dependencies required to start Nessa. If that fails, it opens a refusal screen with retry or quit instead of continuing with a partly assembled app.

A ready host can still have a starting or failed gateway. Tray, sizing and shortcut failures can degrade the surface independently. The frontend asks for host status before mounting product state; a failed status query currently falls back to ready, which can hide that distinction.

```mermaid
stateDiagram-v2
    [*] --> CheckingLaunch: Launch native app
    CheckingLaunch --> InstallRequired: Packaged Mac app opened from a disk image or translocated
    InstallRequired --> InstallRequired: Reopen or app link / present the install prompt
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

The install refusal does not itself copy or launch anything. [Follow the Move to Applications result](observe-the-app-install.md) owns the prompt controls and the status reads. [Move Nessa to Applications](move-to-applications.md) follows the separate attempt owned by the refused host, including unsupported source, cancellation, copy publication, and an occupied destination.

## Further reading

[Source](../../../../../src-tauri/src/startup.rs) · [Related source](../../../../../src-tauri/src/main.rs) · [Related tests](../../../../../src/startup/ui/startup-refused.test.ts)

## Bounded rule model

This model follows one desktop process. It takes one of two launch classifications as an input: an install-refused packaged Mac location, or a launch that may compose the host. It checks that the install-refused branch never invokes composition or dispatches the gateway, that failed composition cannot dispatch it, and that refusal can only show its own surface. The gateway is allowed to remain undispatched after composition when no managed gateway was supplied. Dispatch schedules an asynchronous task; this does not order gateway execution against the first paint. A refusal can be shown again; the chart does not equate availability with successful native window focus. The ordinary ready surface is selected once in this model.

The source checkpoint was reviewed against `launch::compose_macos_launch`, the refusal return and gateway dispatch in `main.rs`, and the location and reopen tests. OS pathname classification, settings failures inside composition, generic restart as a new process, JavaScript module-load fallback, native window focus, and eventual startup are outside this safety model. For the worker and publication that may follow the install prompt, use the linked install model. For matching health and deferred runtime copying on a normal launch, use the [managed gateway model](recover-or-update-the-managed-gateway.md).
