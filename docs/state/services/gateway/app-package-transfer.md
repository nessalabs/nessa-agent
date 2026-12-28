---
id: gateway-app-package-transfer
title: Send an app package in parts
kind: statechart
status: implemented
parent: gateway
summary: An app package or page larger than one socket frame goes to the gateway
  in parts (plugins.beginTransfer, plugins.writeTransfer), each checked in order and
  the whole against the declared size and SHA-256, and comes back in parts
  (plugins.readTransfer). plugins.createStarter, plugins.review and plugins.install name the
  transfer instead of carrying the bytes; the install still verifies the package
  and installs it only when its digest is the one the owner reviewed.
sources:
  - crates/nessa-installed-apps/src/transfer.rs
  - crates/nessa-installed-apps/src/application.rs
  - crates/nessa-gateway-work/src/installed_apps/packages.rs
  - crates/nessa-gateway-work/src/installed_apps/held.rs
  - crates/nessa-app-package/src/infrastructure/inline.rs
  - packages/nessa-client/src/presentation/app-packages.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/AppPackageTransfer.tla
  config: tla/services/gateway/AppPackageTransfer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T01:11:42.596Z
  config: tla/services/gateway/AppPackageTransfer.cfg
  modelDigest: 0db5c5fdcfaa272de452fa8312d818c4a22269bd665dd3b606f002e9557b4c00
  states: 288
  held:
    - TypeOK
    - CompleteIsWhole
    - WithinRoom
    - OnlyReviewedInstalled
    - NoBreach
    - HeldByOpenConnection
    - UsedOnce
  broke: []
  unchecked: []
---
# Send an app package in parts

A product socket frame holds 64 KiB. An app package travels inline only
while it fits one (44 KiB of package, `MAX_INLINE_BYTES` in
`nessa-app-package`); the package profile itself allows 2 MiB
(`MAX_PACKAGE_BYTES`, the one owner of how large an app may be). Anything
between goes as a **transfer**: bytes the gateway holds for the one socket
connection that sent or asked for them, in memory, for a short time. A
transfer is framing for one large message, not a resource of its own.

```mermaid
stateDiagram-v2
    [*] --> Receiving: plugins.beginTransfer {size, digest} / room taken for size
    Receiving --> Receiving: plugins.writeTransfer at the offset it stands at
    Receiving --> Complete: last part, size and SHA-256 match
    Receiving --> [*]: part out of order, size or digest mismatch / ended
    [*] --> Complete: an answer too large for one frame / gateway holds the package it made
    Complete --> Complete: plugins.readTransfer of a range short of the end
    Complete --> [*]: its one use / plugins.createStarter, plugins.review or plugins.install names it, or the read of its last range
    Receiving --> [*]: untouched for 10 minutes, its connection closes, or the gateway restarts
    Complete --> [*]: untouched for 10 minutes, its connection closes, or the gateway restarts
```

## What each transfer holds

- **One connection.** A transfer lives in the transfers of the socket
  connection that began it (or whose answer made it), and only that
  connection's requests look there. Another connection, even the same
  person's, cannot name it and hears `plugin_transfer_not_found`, as for an id
  that never existed. So there is no question of who may reach a transfer,
  and no policy decision to make or audit: the decisions that matter are
  the methods that make a transfer (the apps methods, admitted as
  `plugins.manage`, and `issues.openSlot`, admitted as `issues.change`)
  and the install, which is audited. Reading back a transfer the
  connection was answered is `plugins.read`.
- **Whole or nothing.** Parts are taken in order; a part at any other
  offset ends the transfer. The last part checks the declared size and
  SHA-256; a mismatch ends it. Only a complete transfer is read or used.
- **What it decodes to.** For `plugins.createStarter` the bytes are the page. For
  `plugins.review` and `plugins.install` they are the JSON of an `PluginPackage`,
  the same shape the inline field carries. The gateway's own answers too
  large for a frame (`plugins.createStarter`, `plugins.getPackage`) hold that JSON and answer
  `transfer: {transferId, size, digest}` in place of `package`.
- **The review still covers everything.** A transfer's digest only proves
  the parts arrived whole. Install verifies the package again, every asset
  against the manifest, and installs only when the manifest's digest is the
  `reviewedDigest` the owner approved. A part swapped after review changes
  an asset the manifest pins, or the manifest, so the install is refused
  `plugin_package_invalid` or `plugin_review_stale`.
- **One use.** Each transfer has one consumer: the method that names it,
  or the read of its last range. That use ends it, whatever the method then
  answers, so a retry sends the bytes again. The room it took is free at
  once; only an abandoned transfer waits out its idle time. (Kept until
  idle instead, every review and install held one for 10 minutes, and a
  few in a row filled the room: the stress run found it.)
- **Room.** At most 8 transfers are held at once across the gateway, and
  4 by one connection, each at most 3 MiB, the JSON of a package of the
  whole profile. A begin past either is refused `plugin_transfer_limit_reached`;
  nothing is evicted. Each transfer takes its share of the gateway's room
  and gives it back when it ends, however it ends. The room holds every
  transfer's bytes and when it was last touched, so a transfer untouched
  for 10 minutes ends, bytes and all, at the next step of any connection,
  even while its own connection stays open and idle; a closed connection ends all of its own, and a restart
  ends them all (they are never written to disk). The client then sends
  the bytes again.

## The client

`@nessa/client`'s `apps.pageStarter`, `plugins.review` and `plugins.install` always
send their bytes as a transfer, in 32 KiB parts, so one path serves every
size. `plugins.createStarter` and `plugins.getPackage` accept either answer and read a
transfer back in parts, checking its size and SHA-256, before handing the
package on. The desktop offers Install as app for an HTML page up to
`MAX_PAGE_BYTES`, the profile less what the starter adds around the page.

## Bounded rule model

Two connections, two transfer ids, room for one transfer across the
gateway, a package of two parts. A client sends either the reviewed package or another one, and
each part either matches the declared bytes or not. Transfers expire at
any moment (a restart), and a connection closes at any moment. It checks that a complete transfer holds every
part and only the declared bytes, that no more are held than there is room
for, that a read or use is answered only to its own connection and only
on whole bytes, that a closed connection holds nothing, that each transfer is used whole once and that use ends it, and
that only the reviewed package is ever installed. It abstracts
the clock (expiry is any moment), byte values (a part is right or wrong),
and the store's own install steps, which
[installed apps](../../../design/app-resources.md) owns. The negative
controls are in
[app-package-transfer.mjs](../../../../scripts/state-docs/probes/app-package-transfer.mjs).
