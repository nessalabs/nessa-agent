---
id: desktop-talk-permission-handoff
title: Keep ownership of a granted Talk microphone
kind: statechart
status: proposed
summary: Keep a granted track releasable even when Talk aborts between
  permission and capture.
parent: desktop-workspace
sourceRevision: "07f987117749fdf56ca953f8ab11204bf1758c79"
sources:
  - src/desktop/voice/adapters/webrtc-transport.ts
  - src/desktop/voice/adapters/webrtc-transport.test.ts
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/voice/application/voice-controller.test.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TalkPermissionHandoff.tla
  config: tla/services/desktop/workspace/TalkPermissionHandoff.cfg
work:
  - id: close-the-abort-gap
    title: Keep abort ownership across the granted-stream handoff
    anchor: { diagram: 0, node: Handoff }
modelCheck:
  sourceRevision: "07f987117749fdf56ca953f8ab11204bf1758c79"
  checker: tlc-1.7.4
  date: 2026-11-29T22:22:01.863Z
  config: tla/services/desktop/workspace/TalkPermissionHandoff.cfg
  modelDigest: 4cc0c17a4805f0ff7de75abe01d4a38e6c20dafbd63145c383e38a51d272c1cb
  states: 71
  held:
    - EveryTrackAccountedFor
    - RetiredTrackStopped
    - LiveTrackNotStopped
    - NoStalePeerSetup
    - OnlyCurrentConnectionPublished
  broke: []
  unchecked: []
---
# Keep ownership of a granted Talk microphone

This is a proposed prerequisite for [local dictation](../chat/dictate-into-the-composer.md). Pausing or ending Talk must stop the exact track owned by that connection, even if permission has just returned and the connection has not started capture. Repair that handoff before adding the shared microphone lease. This page owns the Talk transport's track lifetime; the [call lifecycle](voice-call.md) still owns conversation events, provider connection policy and speech sends.

## The current gap

In the [WebRTC transport](../../../../../src/desktop/voice/adapters/webrtc-transport.ts), the permission callback removes the abort listener before resolving the stream. The awaiting continuation installs the capture cleanup listener later and does not recheck the already-aborted signal before attaching tracks to the peer. Independent review reproduced the gap. A separate source-based run with controlled browser objects also observed an aborted signal, one track attached to the peer after abort, and zero stops until an injected later setup failure, which stopped it once. No network or native microphone was involved.

The [call controller](../../../../../src/desktop/voice/application/voice-controller.ts) aborts the old attempt on Pause, makes a new attempt on Resume and closes an old connection that returns. The controller cannot close a stream it has not received. In the proposed contract, one attempt-scoped capture owner subscribes to abort before asking. It adopts the exact stream synchronously in the permission callback before publishing a grant to the capture continuation. There is no interval when a delivered stream lacks an abort-aware owner. The continuation checks both the live attempt and its live stream before building a peer or forwarding audio.

```mermaid card=lifecycle title="Track lifetime for one Talk connection attempt"
stateDiagram-v2
    [*] --> Asking: Start or Resume / new attempt with abort-aware owner
    Asking --> Handoff: Grant [live attempt] / adopt exact stream before resolving
    Asking --> Retired: Abort or matching denial / retire without a track
    Handoff --> Capture: Continuation [same live attempt and track] / start peer setup
    Handoff --> Retired: Abort / stop adopted track
    Capture --> Capture: Connection returned [current attempt] / publish
    Capture --> Retired: Abort, setup failure or close / stop own track
    Retired --> Retired: Late grant / stop its own tracks
    Retired --> Retired: Late continuation / do not start peer setup
    Retired --> Retired: Late connection / close its return without publication
    class Asking waiting
    class Handoff waiting
    class Capture working
    class Retired ended
```

The first terminal path stops the adopted tracks. Later paths join or see stopped and may close their own returned connection, but do not stop any track again or release a newer lease. A browser request has one settlement and one stream identity in this model. A stream may arrive for attempt 1 after attempt 2 has its own track; stop only attempt 1's stream. In the eventual shared admission contract, do not acknowledge release until those admitted tracks have stopped. A cancelled pending permission with no adopted stream is not a live capture, but it keeps its late-disposal path.

## Bounded rule model

Two Talk attempts explore permission success or denial, abort before and after the grant, the boundary before peer setup, and a late provider connection return. One stream stands for the tracks owned by that request. This abstracts native scheduling, physical hardware, peer configuration, provider failures and UI. A callback is never assumed to arrive, so deadlock checking is off and there is no liveness guarantee. The dictation model consumes this ownership contract; it does not restage this handoff or certify the existing transport.

On 2026-11-29, the same [Nessa Docs checker](../chat/dictate-into-the-composer.md#verification-and-reproduction) explored 71 distinct states in this unmodified model. All five rules held; none broke or were unchecked. The spec SHA-256 is `9880bbc81f420b80cfc795b2cd07b81a24fd9cfb96ce19979151da7e83f066e0` and the config SHA-256 is `510b69ffc9e100f219fa654c265b087c2897830fdbf41ce524c77b021350a6d1`.

Use **Check rules** on this page for the unmodified baseline. To reproduce the isolated defects against the full checker config, run:

```sh
node docs/state/tla/services/desktop/workspace/TalkPermissionHandoff-controls.mjs \
  "$NESSA_DOCS_CHECKOUT" "$TLC_JAVA" "$TLC_JAR"
```

All five controls broke their expected rules without an unchecked rule: the reproduced listener gap, stopping a newer attempt's track on an old grant, stopping the same adopted track twice, starting stale peer setup after a newer grant, and publishing an old connection after reconnect. The harness checks the witness states, with no mutant receipt written. Independent review found the missing stale-setup invariant and rechecked the fix; real devices remain unqualified.
