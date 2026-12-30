---
id: desktop-capture-lease
title: Share the desktop microphone between Talk and Dictate
kind: statechart
status: implemented
summary: A capture request is refused while the desktop owns or is releasing
  another request's microphone.
parent: desktop
sourceRevision: "9d85e5d72f2dd381a7dfa4755f6d30fba26e5db4"
sources:
  - src/desktop/main.tsx
  - src/capture/application/capture-lease.ts
  - src/capture/application/capture-lease.test.ts
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/voice/application/ports.ts
  - src/capture/adapters/microphone.ts
  - src/dictation/adapters/microphone.ts
  - src/dictation/adapters/microphone.test.ts
  - src/desktop/voice/adapters/webrtc-transport.ts
  - src/desktop/voice/adapters/webrtc-transport.test.ts
  - src/desktop/voice/adapters/scripted-transport.ts
  - verification/eval/desktop/stories/talk-permission-handoff.ts
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Reserved
    section: Decide before asking for the microphone
  - diagram: 0
    node: Releasing
    section: Release the exact resource
model:
  spec: tla/services/desktop/DesktopCaptureLease.tla
  config: tla/services/desktop/DesktopCaptureLease.cfg
work:
  - id: prove-shared-capture
    title: Check the shared capture design before integration
    anchor: { diagram: 0, node: Releasing }
  - id: integrate-talk
    title: Integrate the proven boundary with real Talk
    anchor: { diagram: 0, node: Reserved }
    dependsOn: [ prove-shared-capture ]
modelCheck:
  sourceRevision: "9d85e5d72f2dd381a7dfa4755f6d30fba26e5db4"
  checker: tlc-1.7.4
  date: 2026-12-30T01:29:24.354Z
  config: tla/services/desktop/DesktopCaptureLease.cfg
  modelDigest: 7c2d2890c2febc89c6d0b69231c180023958ed9a2e27119a2d821a373d22bf94
  states: 1472
  held:
    - BusyHasNoWork
    - NoQueue
    - OnlyExplicitAdmission
    - OnlyAckIssuesReceipt
    - OnlyDictateControlsFinal
    - FinalDeliveryMatchesAuthority
    - OnlyExactRetire
    - BusyPreservesIncumbent
    - GrantCallbackIsolation
    - CaptureFactsHaveSource
    - DenialCallbackIsolation
    - StopCallbackIsolation
    - AckCallbackIsolation
    - ReservationStaysOwned
    - GrantKeepsExactResource
    - ReleaseStaysOwed
    - OnlyStoppedCanBeAcknowledged
    - ReceiptRequiresConfirmedStop
    - NoFinalBeforeRelease
    - NoWriteAfterRetirement
  broke: []
  unchecked: []
---
# Share the desktop microphone between Talk and Dictate

Real Talk and Dictate use this lease in the desktop window. A competing request gets **Busy** and must be started explicitly again. Nessa Panel has a lease of its own for [holding two keys to ask](../../../../design/features/desktop/hold-to-ask.md): the two apps do not refuse each other the microphone. This page owns the shared lease, not the [Talk permission handoff](workspace/talk-permission-handoff.md), the [call lifecycle](workspace/voice-call.md), or the [dictation result and draft](chat/dictate-into-the-composer.md).

## Decide before asking for the microphone

The [desktop entry point](../../../../src/desktop/main.tsx) creates one synchronous capture arbiter and injects it into real Talk and [dictation](../../../../src/dictation/adapters/microphone.ts). Both ask for the microphone through one [adapter](../../../../src/capture/adapters/microphone.ts), which reserves, asks, and releases. It does not store a second busy flag in a pane or controller. The arbiter orders admission, adoption and release in local calls that do not await or invoke adapter work. **Busy** is a typed result, not an error string or a queued action. It does not pause, cancel or preempt the current owner. A competing adapter can start only by making a new explicit request once the slot is free.

Preserve gateway-first Talk: the [controller](../../../../src/desktop/voice/application/voice-controller.ts) obtains the existing gateway grant and selects the transport. For Start or Resume, the [real transport](../../../../src/desktop/voice/adapters/webrtc-transport.ts) first checks abort, then reserves before browser permission or any peer setup. The accepted path installs its cleanup before preparing browser effects, so a throw before grant invalidates the exact reservation. Busy returns through the normal transport refusal path with a distinct reason and no permission prompt or peer. On Resume, that path fails the paused call rather than retaining it; to try again the person starts Talk explicitly. Busy does not prevent the preceding gateway request or a minted provider grant. The [scripted transport](../../../../src/desktop/voice/adapters/scripted-transport.ts) uses no microphone and does not consult the arbiter.

Pause and End use Talk's existing close path. Muting changes whether the owned
tracks supply audio; it does not release them or make the slot free. An
explicit Start still replaces the preceding Talk call through the existing
controller, before local admission. Busy does not itself evict the occupant.

```mermaid card=lifecycle title="One capture lease in the desktop composition"
stateDiagram-v2
    [*] --> Free
    Free --> Reserved: Try reserve [eligible live request] / issue fresh reservation
    Reserved --> Owned: Grant [exact reservation] / adopt exact capture
    Reserved --> Free: Denial, timeout or retirement [exact reservation] / invalidate request
    Owned --> Releasing: Stop, close, failure or retirement / request stop of the exact capture
    Releasing --> Free: Release confirmed [exact reservation and stopped capture] / clear lease
    Reserved --> Reserved: Competing request / Busy
    Owned --> Owned: Competing request / Busy
    Releasing --> Releasing: Competing request (Busy) or uncertain cleanup / retain lease
    class Free start
    class Reserved waiting
    class Owned working
    class Releasing waiting
```

## Release the exact resource

A successful reservation has a fresh opaque identity for this attempt, not merely the client name, call, pane or draft. The adapter offers the grant with that identity and an identity for its exact capture. Talk uses the stream object as the handle and attempts to stop only tracks belonging to it. On a current grant, the adapter adopts the stream before enumerating tracks, then records the tracks before resolving permission. The continuation still checks retirement before creating a peer. A callback after retirement may attempt cleanup only on its own grant, not anything looked up from the current slot. Replay of the same request and handle is a no-op even when the handle is still live; it is not a new stale grant. The adapter correlates and deduplicates callbacks, and performs effects outside the arbiter.

Before grant, cancellation or timeout can clear the reservation because no handle was adopted, even if the former platform request can still reply. That request's callback retains responsibility for a late grant; the arbiter does not keep a list of retired requests. After adoption, the adapter moves the exact lease to Releasing and attempts to stop all of its own microphone tracks. Stop evidence belongs to the adapter's captured reservation and resource; the adapter does not look up the current slot to decide what to stop. Acknowledgment uses that same pair with stop already established. It cannot manufacture stop evidence or substitute the current slot's identity. Repeat close, stale or repeated acknowledgments, and acknowledgments for a different resource do not free the slot. Uncertain stop, timeout or caller retirement is not confirmation and cannot clear a releasing lease. For Talk, this confirmation concerns its microphone tracks, not playback, peer closure, provider completion or billing. The arbiter does not exclude capture by another process, or prevent the platform from briefly creating a handle before a late callback attempts cleanup. It is not proof that the physical device indicator is off.

Dictate Stop seals input and requests release. Once the matching acknowledgment frees the slot, a different capture can start even while the former dictation has a live final pending or has been retired. For example, Dictate can Stop, then Cancel before confirmation. Talk still gets Busy until the exact handle stops and is acknowledged. An explicit new Talk request can then take the slot; a final from the retired dictation cannot write to its draft. The [dictation result owner](chat/dictate-into-the-composer.md#commit-to-the-draft-not-to-send), not the arbiter, decides whether a final can write. A newer lease neither grants nor revokes that authority.

## Decision table

Each row is a regression case for real Talk or Dictate.
App-local decisions use their actual arrival order at the arbiter. A retired
reservation does not own a slot when the callback returns its handle. Its
cleanup tries to stop only those tracks and warns if it cannot confirm them.
That uncertainty does not change a newer slot. If adoption wins first,
retirement leaves the slot occupied until confirmed cleanup.

| Event order | Required outcome |
| --- | --- |
| Talk gateway grant, then transport already aborted | No reservation, browser permission request or peer. The gateway path is unchanged. |
| Dictate holds a reservation, owns capture or awaits cleanup; real Talk starts or resumes | After its gateway grant, Talk gets Busy before browser permission or peer work. The existing owner is unchanged. |
| Real Talk holds a reservation, owns capture or awaits cleanup; Dictate starts | Dictate gets Busy without a capture request. A Busy outcome never runs later by itself in either direction; a fresh command can try again. |
| Scripted Talk with a free or occupied slot | Scripted Talk does not reserve or release capture and does not ask the browser. |
| Exact denial, synchronous setup failure, timeout or cancellation while reserved | No adopted handle; free the slot. An old denial cannot clear the replacement reservation. |
| Cancel before grant, accept a new owner, then receive the old grant | Attempt cleanup only on the exact old handle, once. Warn if cleanup cannot be confirmed. Do not resolve a usable grant or change the new owner's lease or tracks. |
| Grant, then abort before the continuation; or replay the same grant | The adopted tracks are already under cleanup ownership before abort. The continuation cannot start a peer after retirement. The same handle replay does not stop a live handle or stop a retired one again. |
| Close or Stop after adoption, then uncertain cleanup or an early, wrong or duplicate acknowledgment | Keep the exact release obligation; competing requests remain Busy. A stale acknowledgment after reuse cannot free the newer slot, even while the newer owner is releasing. |
| Dictate seals input, stops the exact capture and acknowledges it | Free the lease. A fresh Talk request can take it before the still-live final arrives. Delivering that final still writes while Talk reserves, owns, releases, or has already released its own capture. |
| Dictate retires before or after confirmation, then delivers final | Retirement does not settle the lease. It stays busy until exact confirmation and is reusable after it; a late result cannot write, even when Talk now owns capture. |

## Bounded rule model

The model chooses either one Talk and one Dictate attempt in either order, or two successive Talk attempts with the same client kind and different identities. A Busy command does not allocate a token; it records the refusal separately from the explicit request that can reserve later. The same-kind schedule focuses on the successor's identity and skips competing commands. A delivered capture has one opaque handle per accepted request. Stop and acknowledgment accept independent request and handle inputs, so both old and crossed pairs can arrive. The model treats retirement and timeout before grant as the same invalidation and assumes successful stale-handle cleanup in that grant action. The fixtures exercise that successful case and uncertain cleanup of an adopted lease; they do not model an unconfirmed stop for a stale, unadopted grant.

Each modeled event is checked against its inputs and the state before it
ran. The model records confirmed stop evidence separately from the physical
track facts. Only an exact stop event can add an adopted pair to that
evidence. A stop cannot issue a receipt; only the matching acknowledgment
can do that, and its pair must already have confirmed stop evidence. An
uncertain-cleanup event can neither change track facts nor add confirmation.
Dictation derives final eligibility from its own sealed input, exact receipt
and unretired result. An acknowledgment from any capture changes no result
authority. The model's other history markers identify witness paths; they
do not authorize actions.

This is a safety check with no fairness or liveness claim. Permission and release can remain unanswered, so deadlock checking is off. The model starts at capture admission; it does not model gateway minting, abort checks before entry, scripted Talk, browser continuation scheduling, peer failures, the draft mutation itself, other processes or hardware. The linked Talk and Dictate models retain responsibility for the underlying permission handoff and draft identity. The lease does not select an engine or add a native lock or cloud path.

## Real Talk integration

The Talk slice constructs one browser-independent arbiter in
desktop composition. The real transport and dictation receive it. The
shared adapter uses the granted stream object as the lease's handle. It records the handle before
reading the tracks, so an abort during that read starts release and lets the
returning track list finish it. A grant repeated for the same reservation
and stream is ignored. For an adopted lease it attempts each
track stop, and acknowledges only if every stop succeeds and reports
`ended`. If a stop throws, a track remains live, or the track list cannot be
read, no acknowledgment is sent, and the person is told once that the
microphone may still be on, whoever held it. Talk's local cleanup still retires
the connection. There is no automatic retry or release timeout for that
unconfirmed lease.

The browser fixture substitutes audio construction, microphone
streams, peer setup, and the answer, so it does not request a microphone
or contact a provider.

The focused suite passed 113 unit tests and 16 browser checks across
Chromium and WebKit. Removing the confirmation gate let another request
construct audio and ask for permission after uncertain cleanup. Moving
audio construction into the Busy branch also broke the browser checks.
Removing ownership before track enumeration stranded the lease in both
engines, and removing stale-grant deduplication caused a duplicate
track read in the unit test. The final runs used the restored source.
Production smoke passed 32/32 across both engines and layouts. Scoped
scripted Talk stress passed 5/5 per engine against disposable gateways; it
does not exercise WebRTC.

```sh
pnpm exec vitest run src/capture src/desktop/voice
node verification/eval/src/run.ts --only TALK-001
```

## Verification and reproduction

On 2026-11-30, the pinned Nessa Docs renderer
`35faf58ca47d19841cdc27f9c253fc4a0a297358` ran TLC 1.7.4 with pinned Temurin
21.0.13+9. Within the 2,000-state and 20-second bounds, the baseline held
all 20 rules over 1,472 distinct states, with none broken or unchecked.
The spec SHA-256 is
`64834f41e3968bb1291ad9f36673f15330b34b9f016cd8b92e38340dd14a75fd` and the
config SHA-256 is
`79a65dbcdb5fe44ee4099cce98213db322834d1ae98b966790188172e288bd0c`.
The unchanged Dictate and Talk permission baselines also held (12 rules and
1,582 states; five rules and 71 states, respectively), and their existing
30 and five controls reproduced. Their stored checkpoints and receipts were
not changed.

All 33 capture controls broke their expected rules, and all 17 ordered
witnesses reached their target states with no rules left unchecked. One
malformed mutant was corrected and rerun in isolation; the other case
definitions and the baseline inputs did not change.

Use **Check rules** on this page or run the baseline and controls from the
repository root. Point the commands at the pinned renderer checkout and its
installed Java and TLC binaries, following the
[state documentation check instructions](../../../../scripts/state-docs/README.md).
The controls run only on temporary copies
and assert the expected rules and ordered trace states; no mutant receipt is
written.

```sh
node scripts/state-docs/check.mjs --models --page=desktop-capture-lease
node scripts/state-docs/probe-models.mjs --page=desktop-capture-lease
node docs/state/tla/services/desktop/DesktopCaptureLease-controls.mjs \
  "$NESSA_DOCS_ROOT" "$TLC_JAVA" "$TLC_JAR"
```

Independent review found that an earlier model accepted a receipt when an
uncertainty event had fabricated the track's stopped state. The corresponding
negative control broke `CaptureFactsHaveSource` on the unauthorized track
change and `ReceiptRequiresConfirmedStop` when the resulting receipt still
had no confirmation. Its positive counterpart reached a distinct stop event
first: while the slot was still Releasing and had no receipt, the exact
stop added its pair to the confirmed evidence. Only the next exact
acknowledgment recorded the receipt and freed the slot. Independent
re-review checked the fix against the Talk handoff and found no remaining
stop-provenance finding. The bounded proof is about the design; the earlier
synthetic browser checks exercise the real Talk adapter wiring separately.
