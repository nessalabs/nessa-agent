---
id: desktop-talk-permission-handoff
title: Keep ownership of a granted Talk microphone
kind: statechart
status: implemented
summary: Keep a granted track releasable even when Talk aborts between
  permission and capture.
parent: desktop-workspace
sourceRevision: "6a1224fb1ed6aae75f7871af09348c5d7a74c23c"
sources:
  - src/desktop/voice/adapters/webrtc-transport.ts
  - src/desktop/voice/adapters/webrtc-transport.test.ts
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/voice/application/voice-controller.test.ts
  - verification/desktop/scripts/talk-permission-handoff.mjs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TalkPermissionHandoff.tla
  config: tla/services/desktop/workspace/TalkPermissionHandoff.cfg
work:
  - id: close-the-abort-gap
    title: Keep abort ownership across the granted-stream handoff
    anchor: { diagram: 0, node: Handoff }
modelCheck:
  sourceRevision: "17661192a5b65f7c8c84da06ee0d6ef141ffb873"
  checker: tlc-1.7.4
  date: 2026-11-30T00:34:07.890Z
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

Pausing or ending Talk attempts to stop its own microphone tracks, even if
permission has just returned and peer setup has not started. It cannot
confirm release unless all those tracks report that they ended. This page
owns the Talk transport's track lifetime; the [call lifecycle](voice-call.md)
still owns conversation events, provider connection policy and speech sends.
The [desktop capture lease](../capture-lease.md) separately owns real Talk's
local admission and the proposed arbitration with Dictate.

## When permission arrives during Pause or End

The [call controller](../../../../../src/desktop/voice/application/voice-controller.ts)
aborts the old attempt on Pause, makes a new attempt on Resume and closes an
old connection that returns. The controller cannot close the stream before
it has received the connection. The
[transport](../../../../../src/desktop/voice/adapters/webrtc-transport.ts)
installs the attempt's abort listener before asking the browser and keeps it
through connection setup. The grant callback records the stream's tracks
before resolving permission. The continuation checks whether that owner has
retired before building a peer. If an answer arrives after abort, the transport
does not wait for the data channel to open or return a connection.

```mermaid card=lifecycle title="Track lifetime for one Talk connection attempt"
stateDiagram-v2
    [*] --> Asking: Start or Resume / new attempt with abort-aware owner
    Asking --> Handoff: Grant [live attempt] / adopt exact stream before resolving
    Asking --> Retired: Abort or matching denial / retire without a track
    Handoff --> Capture: Continuation [same live attempt and track] / start peer setup
    Handoff --> Retired: Abort / attempt stop of adopted tracks
    Handoff --> Retired: Track enumeration fails / report setup refusal, leave release unconfirmed
    Capture --> Capture: Connection returned [current attempt] / publish
    Capture --> Retired: Abort, setup failure or close / attempt stop of own tracks
    Retired --> Retired: Late grant / attempt stop of only that grant's tracks
    Retired --> Retired: Late continuation / do not start peer setup
    Retired --> Retired: Late connection / close its return without publication
    class Asking waiting
    class Handoff waiting
    class Capture working
    class Retired ended
```

The first terminal path attempts to stop the adopted tracks, clears playback,
and closes that attempt's peer and audio context if they were created. If it
cannot enumerate the tracks or confirm that every stop ended its track, it
warns and leaves the adopted lease Releasing. Later terminal paths find the
attempt retired. A pending browser permission request can outlive cancellation.
A late, unadopted grant gets one cleanup attempt on its own tracks; failure
warns without changing the successor's lease. The browser promise settles
once. It may never settle at all.

## Implementation evidence

The previous transport removed its permission abort listener before resolving
the grant. In Chromium and WebKit, a microtask between that callback and the
capture continuation left both fixture tracks live, created one stale peer and
attached two tracks to it. A separate answer-delay case stopped both tracks
but remained pending in the data-channel wait after abort. With the repair,
the first case stopped each track once, with zero peer creations or track
attachments. The answer-delay cases stopped each track once at abort and refused
the late result, whether the channel was still connecting or already open.
The reconnect case refused the first attempt before either grant, stopped the
late grant's tracks, and attached both exact tracks from the replacement's
stream to its peer. Those new tracks stayed live until close; a later abort
or repeated close did not stop them again. Both browsers failed the reconnect
case when refusal was delayed until grant or when the replacement received
no tracks.

```sh
node verification/desktop/scripts/talk-permission-handoff.mjs
pnpm exec vitest run src/desktop/voice
```

The browser fixture ran all four cases in both engines against the actual
transport with synthetic tracks and peers. All 107 voice unit tests passed,
including controller coverage of Pause, Resume and late connection closure.
The conversation stress check's `voice` step uses the real window and a
scripted realtime provider for Talk, Pause, Resume and End. It passed in
Chromium and WebKit, each with its own disposable gateway and vault; it
does not exercise the WebRTC adapter. Neither check qualifies physical microphone
indicators, native permission or live provider audio. This review covers
the Talk transport handoff, not shared-lease arbitration or the
rest of the call model.

## Bounded rule model

Two Talk attempts explore permission success or denial, abort before and after the grant, the boundary before peer setup, and a late provider connection return. One stream stands for the tracks owned by that request. The model assumes the attempted track stop succeeds; it abstracts native scheduling, physical hardware, peer configuration, provider failures and UI. A callback is never assumed to arrive, so deadlock checking is off and there is no liveness guarantee. The dictation model consumes this ownership contract; it does not restage this handoff or certify the existing transport.

On 2026-11-30, the Nessa Docs checker at
`35faf58ca47d19841cdc27f9c253fc4a0a297358` ran TLC 1.7.4 and explored 71 distinct
states in this unmodified model at the historical model receipt's source
`17661192a5b65f7c8c84da06ee0d6ef141ffb873` (2,000-state
and 20-second bounds). All five rules
held; none broke or were unchecked. The spec SHA-256 is
`9880bbc81f420b80cfc795b2cd07b81a24fd9cfb96ce19979151da7e83f066e0` and the
config SHA-256 is `510b69ffc9e100f219fa654c265b087c2897830fdbf41ce524c77b021350a6d1`.

Use **Check rules** on this page for the unmodified baseline. To reproduce the isolated defects against the full checker config, run:

```sh
node docs/state/tla/services/desktop/workspace/TalkPermissionHandoff-controls.mjs \
  "$NESSA_DOCS_CHECKOUT" "$TLC_JAVA" "$TLC_JAR"
```

All five controls broke their expected rules without an unchecked rule: the
reproduced listener gap, stopping a newer attempt's track on an old grant,
stopping the same adopted track twice, starting stale peer setup after a newer
grant, and publishing an old connection after reconnect. The harness checks
the witness states, with no mutant receipt written. Independent review of the
landed model found the missing stale-setup invariant and rechecked it. The
implementation review traced the same orderings in the browser fixture and
the controller's stale-connection closure; the model does not certify devices.
