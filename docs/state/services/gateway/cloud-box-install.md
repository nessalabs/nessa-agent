---
id: "gateway-cloud-box-install"
title: "Install the gateway's release on a new cloud box"
kind: "operation"
status: "implemented"
summary: "A new Cloud Box starts from the plain workspace image. The gateway
  that makes it reads its own release's signed host manifest, hands the VM one
  URL and sha256, and the VM installs only bytes that match, switching in only a
  complete tree, before the box's gateway starts."
parent: "gateway"
sources:
  - "crates/nessa-host-release/src/lib.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/box_release.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/cloud_boxes.rs"
  - "crates/nessa-gateway-machines/src/workspaces/infrastructure/local_box_host.rs"
  - "docs/guides/headless-gateway/install-cloud-box"
  - "docs/guides/headless-gateway/nessa-gateway-bootstrap"
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudBoxInstall.tla
  config: tla/services/gateway/CloudBoxInstall.cfg
  steps:
    Init: A VM was just made from the workspace image.
    Fetch: Read the release's host manifest and signature; the network may forge them.
    Check: The signature verifies with the app's updater key and the manifest names
      this build's version, or any version for a build with no release of its
      own.
    Hand: Hand the VM the checked bundle's URL and sha256.
    Download: The VM downloads the bundle; the bytes may be tampered with.
    Unpack: The bytes match the handed sha256 and are unpacked beside any earlier tree.
    Switch: A completely unpacked tree is switched in.
    Start: The helper starts the box's gateway from the switched-in tree.
    Enroll: The box answers its address and credential.
    Fail: Any step fails before the gateway starts and the VM is removed.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T02:47:55.317Z
  config: tla/services/gateway/CloudBoxInstall.cfg
  modelDigest: 64cb087e5be1ce850e45d98091ff967be9a148d8b57802d7d8a3e44023766df5
  states: 20
  held:
    - TypeOK
    - OnlyCheckedShaHanded
    - InstalledOnlyGenuine
    - RunsOnlyCompleteGenuine
    - EnrolledRuns
    - FailedLeavesNoVm
  broke: []
  unchecked: []
---
# Install the gateway's release on a new cloud box

A Cloud Box used to start from a Boat snapshot with the gateway baked in, so
every change to what runs in a box needed a new snapshot made in someone's
Boat account and pinned in the code. Now a box starts from the plain
workspace image, and the gateway that makes it installs its own release in
it, the same host bundle `nessa host add` puts on an SSH machine. Nothing is
built per release and nothing is pinned: a box runs the version of the
gateway that made it, or, when that build was never published (a local or
unreleased build), the latest published release.

## Current behavior

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Released: read host-manifest.json and its signature
    Released --> Refused: bad signature, other version, no linux-x86_64 bundle
    Released --> Made: VM made from the workspace image
    Made --> Installed: helper and gateway.env put, bundle downloaded, sha256 matched, unpacked, switched in
    Made --> Removed: any install step fails
    Installed --> Running: helper create starts the gateway and its tunnel
    Installed --> Removed: create fails
    Refused --> [*]
    Removed --> [*]
    Running --> [*]
~~~

| Step | What happens |
| --- | --- |
| Release | Before any VM is made, the gateway downloads `host-manifest.json` and `host-manifest.json.sig` from its own release (`v<version>` on GitHub) and checks the signature with the updater key in `src-tauri/tauri.conf.json`. The manifest must name this build's version and a `linux-x86_64` bundle. Only when that release does not exist (404) does it read the latest published release instead, with the same signature check, taking whatever version that is. Any other failure, a bad signature included, refuses the create: a forged or broken answer never sends it elsewhere. |
| Put | The helper (`nessa-gateway-bootstrap`) and `gateway.env` this gateway was built with go to `~/.nessa-box/bin/` and `~/.nessa-box/`, each written beside and renamed into place. |
| Install | `install-cloud-box` runs in the VM as its own user with the bundle's URL, sha256 and version and the pinned `cloudflared` URL and digest (`tunnel-releases.json`). It downloads the bundle, refuses bytes whose sha256 differs, unpacks into `versions/<version>-<sha8>.new`, marks it complete, renames it into place and points `runtime` at it. A tree already marked complete is reused. `cloudflared` is installed only when its digest matches. |
| Create | The helper starts the gateway from `~/.nessa-box/runtime` as before. |

Any failure from the VM's creation to the first `create` removes the VM, as
before. Wake, drain and reopen run the helper from its new place.

## Model coverage

[`CloudBoxInstall.tla`](../../tla/services/gateway/CloudBoxInstall.tla)
covers one box's first start: a forged manifest, tampered bytes, a crash
between unpacking and switching, and a failure at any step.

| Invariant | Holds that |
| --- | --- |
| `OnlyCheckedShaHanded` | The VM is handed only a sha256 from a manifest whose signature and version were checked. |
| `InstalledOnlyGenuine` | No tree other than the released one is ever switched in. |
| `RunsOnlyCompleteGenuine` | The gateway starts only from a completely unpacked released tree. |
| `EnrolledRuns` | A box answers its address only once its gateway runs. |
| `FailedLeavesNoVm` | A failed create leaves no VM behind. |

Negative controls (`scripts/state-docs/probes/cloud-box-install.mjs`) each
break the expected rule:

- hand the sha256 without checking the signature
- unpack without comparing the bytes to the sha256
- start from a tree still being unpacked
- fail without removing the VM

Excluded: the HTTP transfers themselves, the release's own publication (the
host bundle model owns it) and a box's later updates, which recreate the box.
The code is tested in `nessa-host-release` and `box_release.rs` (signature, version and bundle
refusals), `cloud_boxes.rs` (a failed install removes the VM) and by the
stress check's `cloudbox` step, which installs a bundle into a stand-in VM
through the same helper and installer.
