---
id: proposed-install-ownership
title: Follow the Move to Applications result
kind: statechart
status: implemented
summary: A read can recover an unanswered Move without sending a second Move,
  and a lost connection cannot hide an observed result.
parent: host-startup
sourceRevision: "24632eaf2462dbd70531ed4447000eec8bb2f5fd"
sources:
  - src/startup/ui/install-required.tsx
  - src/host/startup-screen.css
  - src-tauri/src/startup.rs
  - src-tauri/src/startup/install.rs
  - verification/desktop/scripts/load-fallback.mjs
diagramLinks: {}
work:
  - id: recover-unanswered-move
    title: Keep status and native Cancel available while admission is unknown
    anchor: { diagram: 0, node: AdmissionUnknown }
  - id: keep-installed-visible
    title: Preserve Installed across observer loss
    anchor: { diagram: 0, node: Installed }
  - id: inject-admitted-work
    title: Exercise copy and receipt failures after admission
    anchor: { diagram: 0, node: Copying }
model:
  spec: tla/services/host/startup/MacAppInstallRecovery.tla
  config: tla/services/host/startup/MacAppInstallRecovery.cfg
  steps:
    ClickMove: Send a single Move with the revision shown.
    DelayedPriorMove: Deliver a previously queued request from before the failed attempt.
    ReceiveMove: The host evaluates the revision and reserves the attempt before dispatch.
    DeliverMove: The response carries the current host snapshot.
    ControlledCancel: The host accepts controlled close only outside the admitted copy.
    DeliverObservation: The observer returns a sampled snapshot.
    LoseObservation: The observer no longer answers.
    CheckStatus: Retire the old observer and start a read-only check.
    IntentAcknowledged: The injected receipt store acknowledges intent.
    IntentUnavailable: The injected receipt store cannot establish intent, so no copy runs.
    Copy: The injected copier attempts publication and cleanup.
    OutcomeAcknowledged: The injected store acknowledges the outcome record.
    OutcomeUnavailable: The outcome record is not acknowledged; publication remains possible.
    DropWorker: The admitted worker disappears without confirming a result.
modelCheck:
  sourceRevision: "24632eaf2462dbd70531ed4447000eec8bb2f5fd"
  checker: tlc-1.7.4
  date: 2026-11-29T19:16:55.124Z
  config: tla/services/host/startup/MacAppInstallRecovery.cfg
  modelDigest: 50bbb2f936af0e46ff59836e612a40631e1a2750f6647b5ab3bab7caaf834515
  states: 1604
  held:
    - FirstReadCanRecover
    - CheckReleaseCannotMove
    - UnansweredCanRecover
    - TerminalRemainsVisible
    - FailureRetainsExit
    - FailedRetryCueMatchesMove
    - StaleObservationCannotReconnect
    - ReadyCueDoesNotRepeat
    - RetainedFailureReconnectAnnounces
    - AdmittedWorkCanRecheck
    - InstalledRequiresAcknowledgement
    - NoUnreceiptedCopy
    - UnacknowledgedIsUncertain
    - AdmissionAlwaysFresh
    - CopyFollowsIntent
    - CancelCannotInterrupt
    - CancelFencesDelivery
    - CheckNeverDispatches
    - ProjectionNeverRegresses
  broke: []
  unchecked: []
---
# Follow the Move to Applications result

Someone can check or leave a Move that has not answered, without sending another copy request. The native host decides whether a copy has started and whether it can close. The screen keeps the last native result it has seen even when observation stops answering.

```mermaid card=lifecycle
stateDiagram-v2
    state "Admission unconfirmed" as AdmissionUnknown
    [*] --> FirstRead
    FirstRead --> FirstRead: Check status / replace the read without sending Move
    FirstRead --> Prompt: First actionable Idle snapshot
    FirstRead --> Copying: First snapshot shows a copy already admitted
    FirstRead --> Result: First settled snapshot
    FirstRead --> Closing: Cancel accepted by the native gate
    Prompt --> AdmissionUnknown: Move / send displayed revision once
    AdmissionUnknown --> AdmissionUnknown: Same-revision Idle or no answer / allow Check status and native-gated Cancel
    AdmissionUnknown --> Copying: Newer native snapshot says Copying / disable Cancel and Move
    AdmissionUnknown --> Closing: Cancel wins native arbitration / fence the delayed Move
    AdmissionUnknown --> Result: Move reply or observation says settled
    Copying --> Copying: Check status / read without changing the copy
    Copying --> Result: Native worker settles at a newer revision
    state Result {
        [*] --> Settled
        Settled --> Failed: Intent or conclusive copy failure
        Settled --> Installed: Copy and outcome receipt acknowledged
        Settled --> Existing: Destination was not replaced
        Settled --> Uncertain: Result or its receipt could not be confirmed
        state Failed {
            state RetryObservation <<choice>>
            [*] --> RetryObservation
            RetryObservation --> RetryBlocked: Observation not connected
            RetryObservation --> RetryReady: Observation connected / announce retry
            RetryBlocked --> RetryBlocked: Older or retired reply / keep the failure and Check status
            RetryBlocked --> RetryReady: Current observation reaches the retained revision / announce retry
            RetryReady --> RetryReady: Same-revision heartbeat / leave the announcement unchanged
            RetryReady --> RetryBlocked: Observation lost / keep the failure and Cancel
        }
        Installed --> Installed: Old observer fails / retain Done
    }
    RetryReady --> AdmissionUnknown: Explicit Move / send the displayed revision once
    Result --> Closing: Cancel or Done accepted by the native gate
    Closing --> [*]
    class FirstRead,Prompt start
    class AdmissionUnknown waiting
    class Copying working
    class Failed,RetryBlocked,Existing refused
    class RetryReady start
    class Installed done
    class Uncertain uncertain
    class Closing ended
```

## Admission and recovery

Before the first snapshot, the screen offers Cancel through the native gate and a read-only Check status that can replace a held read. Move is unavailable until an actionable snapshot arrives. When Idle arrives, the status region announces that Move is available without moving focus onto the new action. Check status and Move are separate controls: a mouse or keyboard activation started on Check status cannot finish as Move, even if the first snapshot arrives before release.

The renderer keeps the best native snapshot separate from its connection status and the revision it requested. An older snapshot cannot replace a newer one. At the requested revision, Idle or Failed still does not prove the Move was refused: the original command may be queued. The screen offers Check status and Cancel, never another Move at that revision. Check status restarts only observation; a heartbeat at the same revision does not release the request. A renderer reload cannot recall an undelivered command; even if a person explicitly clicks Move again after reload, native admission still checks the revision atomically.

If Cancel reaches the native gate first, Closing rejects delayed Move. If Move reserves first, the same gate refuses Cancel while the worker is queued or copying, even if the renderer has not seen Copying. Once the screen knows Copying, it keeps native-gated Cancel disabled and offers the same read-only Check status whether observation answered previously, is still waiting, or failed. No prior success proves the next observation will answer. These rules cover app-controlled exits, not forced termination or all operating-system Quit paths.

An Installed, Existing, Uncertain, or Closing snapshot is authoritative even if an older observer fails. Failed also keeps the failure context and Cancel unless the person has since sent another Move. A connected observation enables an explicit retry from a revision newer than the last Move request. A replacement read can reconnect at the retained Failed revision, but an older snapshot cannot reconnect the prompt. When retry is available, the heading and existing live region retain the failure and tell the person they can try Move again instead of directing them to Finder. A repeat of the same ready status leaves the live region unchanged. The screen does not move focus to Move or reuse the Check control. No-offer responses retain the Finder fallback; they are not settled copy outcomes.

Ownership of the renderer observer and the native wait are separate. A check retires the previous observer session on screen. At the native offer, each observation replaces the previous wait and wakes it with the retained snapshot. This prevents repeated checks from building up independent long waits. Neither replacement releases the copy worker or gives the renderer permission to retry Move.

| Order | Required visible behavior and authority |
| --- | --- |
| Press Check status; actionable snapshot arrives before release | Retire the Check control. Releasing the old activation sends no Move; using the newly shown Move requires a separate activation. |
| First Idle snapshot arrives while Check has keyboard focus | Announce that Move is available without focusing it automatically. Tab can reach the new command. |
| First observation does not answer | Keep native-gated Cancel and replaceable Check status. Do not offer Move without a snapshot. |
| Move waits, observer disconnects, Check status reads the same revision | Keep Cancel and Check status. Neither read nor heartbeat sends Move or claims the copy failed. Another Check status can replace a stuck check while admission is still unknown. |
| Cancel reaches native admission before Move | Native close advances to Closing; delayed Move does not acquire a worker or touch receipts. |
| Move reserves before Cancel, but the renderer still shows recovery | Native refuses Cancel; the current or next observation shows Copying or its settled result. Cancel does not stop an admitted worker. |
| Native Installed reply arrives before an earlier observer rejects | Keep Done and the install instruction; an observer failure cannot replace native evidence. |
| Native Failed reply arrives while a replacement read has not answered | Show the failure and keep native-gated Cancel and read-only Check status. Retry is not offered until observation reconnects on an actionable revision. |
| The replacement read reaches the retained Failed revision | Keep the failure, announce retry once as it becomes available, and offer Move as a separate control without focusing it. An older or retired reply cannot unlock retry; a same-revision heartbeat while connected does not repeat the cue. |
| Native Copying reply arrives while the next observation is held | Keep Check status available without depending on a reported transport error. It can recover Installed without reopening Cancel or Move during the copy. |
| Check status replaces a long native read | Wake the old read with the current snapshot but ignore its result in the retired renderer session. Only one native wait is retained, and no Move is sent. |
| New snapshot arrives before an old reply, or a replaced check returns late | Ignore the lower revision or retired observer, respectively. Only an explicit Move from an actionable and connected newer revision can retry. |
| Native cannot open receipt storage or acknowledge intent | Settle Failed; the injected copier is not called. |
| Copier may have published, but outcome receipt fails or worker drops | Settle Uncertain. Never show Installed or allow retry from that snapshot. |

## Receipt and copy ownership

The retained native offer reserves an attempt before handing it to the blocking worker. Host composition supplies the mounted-source copier and the attempt receipt adapter. The worker opens and acknowledges the intent receipt before invoking the copier. Unavailable storage or refusal to record intent settles Failed without copying. If a copy may have run but its outcome receipt cannot be acknowledged, the worker settles Uncertain without claiming Installed or permitting retry. The physical copy report still distinguishes publication and cleanup for diagnosis. Dropping an admitted worker without a definite outcome also settles Uncertain. The renderer cannot publish, reopen, or cancel the native worker.

## Bounded rule model

The model starts before the first observation returns, with the host at Idle revision zero or Failed revision two and the renderer holding no snapshot. Each trace covers one additional admission, one outstanding Move reply, and one observation sample that can outlive that reply. The Failed start can also receive an old revision-zero request. Check status replaces the outstanding observation sample; a fresh read can then return the same revision. The model permits a Move reply to read the retained state after the worker settles. It uses no fairness. Quiescent states are intentional, so deadlock checking is disabled; none of the rules promises that a command, observer, or worker eventually responds.

The model checks that a Check press cannot authorize a Move release at any reachable projection, including after the first read makes Move available. It checks that the Failed retry cue agrees with the Move affordance, that a same-revision reconnect produces the cue, that an older sample cannot reconnect a retained Failed projection, and that a repeat sample cannot emit an unchanged retry cue. It does not simulate DOM events, focus, or speech. The two-engine browser checks live-region changes and press and release across snapshot changes, and verifies a visible keyboard outline on Check and Move.

The model samples the native state when a Move reply is delivered; it does not model a captured old Move response racing a newer observation. It retires the old observer atomically, so late delivery after replacement needs an executable regression. It checks refusal as a safety property (the gate cannot enter Closing while Copying), not as a distinct response. The seeded Failed start checks an old request followed by a fresh one, not two simultaneous requests, a full retry, or a reload; those rely on the native gate and executable checks. Publication and cleanup classification are owned by the [native install model](move-to-applications.md); this model checks only the admitted worker and receipt ordering around that report.

The checkpoint refresh covers the screen's Failed retry and observation freshness projections. The first-surface choice, native admission, worker and receipts did not change. The original failure traces are preserved in the [frozen review of #1530](https://github.com/nessalabs/nessa-agent/pull/1530#issuecomment-7253526689). This page describes the tested code, not deployed or signed acceptance. The model excludes process restart, native offer absence, worker panic, filesystem and signing behavior, and the operating system's external termination paths. The admitted release-host adapter and browser regressions need separate execution evidence; TLC does not exercise them.

See the [model review and evidence](../../../../reviews/macos-install-ownership.md) for commands, negative controls, and the boundaries checked in the application.
