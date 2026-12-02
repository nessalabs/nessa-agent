---
id: gateway-app-package-transfer
title: Send an app package in parts
kind: statechart
status: implemented
parent: gateway
summary: An app package or page larger than one socket frame goes to the gateway
  in parts (apps.transferBegin, apps.transferWrite), each checked in order and
  the whole against the declared size and SHA-256, and comes back in parts
  (apps.transferRead). apps.starter, apps.review and apps.install name the
  transfer instead of carrying the bytes; the install still verifies the package
  and installs it only when its digest is the one the owner reviewed.
sources:
  - crates/nessa-gateway/src/installed_apps/transfer.rs
  - crates/nessa-gateway/src/installed_apps/application.rs
  - crates/nessa-gateway/src/product/installed_apps.rs
  - crates/nessa-app-package/src/infrastructure/inline.rs
  - packages/nessa-client/src/presentation/apps-api.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/AppPackageTransfer.tla
  config: tla/services/gateway/AppPackageTransfer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T07:40:40.037Z
  config: tla/services/gateway/AppPackageTransfer.cfg
  modelDigest: b71b128cfbbdf4c1d586b255f55e5a9df24e93c5f9376c22db26735aeef1bd9a
  states: 136
  held:
    - TypeOK
    - CompleteIsWhole
    - WithinRoom
    - OnlyReviewedInstalled
    - NoBreach
    - HeldHasOwner
    - UsedOnce
  broke: []
  unchecked: []
---
# Send an app package in parts

A product socket frame holds 64 KiB. An app package travels inline only
while it fits one (44 KiB of package, `MAX_INLINE_BYTES` in
`nessa-app-package`); the package profile itself allows 2 MiB
(`MAX_PACKAGE_BYTES`, the one owner of how large an app may be). Anything
between goes as a **transfer**: bytes the gateway holds for one owner, in
memory, for a short time.

```mermaid
stateDiagram-v2
    [*] --> Receiving: apps.transferBegin {size, digest} / room taken for size
    Receiving --> Receiving: apps.transferWrite at the offset it stands at
    Receiving --> Complete: last part, size and SHA-256 match
    Receiving --> [*]: part out of order, size or digest mismatch / ended
    [*] --> Complete: an answer too large for one frame / gateway holds the package it made
    Complete --> Complete: apps.transferRead of a range short of the end
    Complete --> [*]: its one use / apps.starter, apps.review or apps.install names it, or the read of its last range
    Receiving --> [*]: untouched for 10 minutes, or the gateway restarts
    Complete --> [*]: untouched for 10 minutes, or the gateway restarts
```

## What each transfer holds

- **One owner.** A transfer is the principal's that began it (or the one
  whose answer made it). Every write, read and use asks the Cedar policy
  `apps.transfer.owner` (behind `TransferPolicyEvaluator`), given the
  caller's and the owner's organization and principal; a caller it refuses,
  or every caller when it cannot answer, hears `app_transfer_not_found`, as
  for an id that never existed. Only the
  owner's own window reaches the apps methods (`credential.manage`).
- **Whole or nothing.** Parts are taken in order; a part at any other
  offset ends the transfer. The last part checks the declared size and
  SHA-256; a mismatch ends it. Only a complete transfer is read or used.
- **What it decodes to.** For `apps.starter` the bytes are the page. For
  `apps.review` and `apps.install` they are the JSON of an `AppPackage`,
  the same shape the inline field carries. The gateway's own answers too
  large for a frame (`apps.starter`, `apps.read`) hold that JSON and answer
  `transfer: {transferId, size, digest}` in place of `package`.
- **The review still covers everything.** A transfer's digest only proves
  the parts arrived whole. Install verifies the package again, every asset
  against the manifest, and installs only when the manifest's digest is the
  `reviewedDigest` the owner approved. A part swapped after review changes
  an asset the manifest pins, or the manifest, so the install is refused
  `app_package_invalid` or `app_review_stale`.
- **One use.** Each transfer has one consumer: the method that names it,
  or the read of its last range. That use ends it, whatever the method then
  answers, so a retry sends the bytes again. The room it took is free at
  once; only an abandoned transfer waits out its idle time. (Kept until
  idle instead, every review and install held one for 10 minutes, and a
  few in a row filled the room: the stress run found it.)
- **Room.** At most 8 transfers are held at once across the gateway, each
  at most 3 MiB, the JSON of a package of the whole profile. A begin past
  that is refused `app_transfer_capacity`; nothing is evicted. A transfer
  untouched for 10 minutes ends, and a restart ends them all (they are
  never written to disk); the client then sends the bytes again.

## The client

`@nessa/client`'s `apps.pageStarter`, `apps.review` and `apps.install` always
send their bytes as a transfer, in 32 KiB parts, so one path serves every
size. `apps.starter` and `apps.read` accept either answer and read a
transfer back in parts, checking its size and SHA-256, before handing the
package on. The desktop offers Install as app for an HTML page up to
`MAX_PAGE_BYTES`, the profile less what the starter adds around the page.

## Bounded rule model

Two owners, two transfer ids, room for one transfer, a package of two
parts. A client sends either the reviewed package or another one, and
each part either matches the declared bytes or not. Transfers expire at
any moment (a restart). It checks that a complete transfer holds every
part and only the declared bytes, that no more are held than there is room
for, that a read or use is answered only to the owner and only on whole
bytes, that each transfer is used whole once and that use ends it, and
that only the reviewed package is ever installed. It abstracts
the clock (expiry is any moment), byte values (a part is right or wrong),
and the store's own install steps, which
[installed apps](../../../design/app-resources.md) owns. The negative
controls are in
[app-package-transfer.mjs](../../../../scripts/state-docs/probes/app-package-transfer.mjs).
