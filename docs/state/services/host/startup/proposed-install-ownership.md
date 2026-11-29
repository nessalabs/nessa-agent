---
id: proposed-install-ownership
title: Recover the Move to Applications prompt
kind: statechart
status: proposed
summary: A read can recover an unanswered Move without sending a second Move,
  and a lost connection cannot hide an observed result.
parent: host-startup
sourceRevision: "7500c9d6419767607ca86d36b9e34f4231d5624b"
sources:
  - src/startup/ui/install-required.tsx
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
  spec: tla/services/host/startup/ProposedInstallOwnership.tla
  config: tla/services/host/startup/ProposedInstallOwnership.cfg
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
  sourceRevision: "7500c9d6419767607ca86d36b9e34f4231d5624b"
  checker: tlc-1.7.4
  date: 2026-11-29T10:01:03.718Z
  config: tla/services/host/startup/ProposedInstallOwnership.cfg
  modelDigest: cad5ec949b71cec67c6b3ee5aa1ec51dc77b92ebd97fd664a83b400e42720081
  states: 1576
  held:
    - UnansweredCanRecover
    - TerminalRemainsVisible
    - FailureRetainsExit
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
# Recover the Move to Applications prompt

This proposed change lets a person check or leave a Move that has not answered, without sending another copy request. The native host decides whether a copy has started and whether it can close. The screen keeps the last native result it has seen even when observation stops answering.

```mermaid card=lifecycle
stateDiagram-v2
    state "Admission unconfirmed" as AdmissionUnknown
    [*] --> Prompt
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
        Failed --> Failed: Status read pending or lost / retain failure and Cancel
        Installed --> Installed: Old observer fails / retain Done
    }
    Failed --> AdmissionUnknown: Explicit Move [fresh observation] / send new revision once
    Result --> Closing: Cancel or Done accepted by the native gate
    Closing --> [*]
    class Prompt start
    class AdmissionUnknown waiting
    class Copying working
    class Failed,Existing refused
    class Installed done
    class Uncertain uncertain
    class Closing ended
```

## Admission and recovery

The renderer keeps the best native snapshot separate from its connection status and the revision it requested. An older snapshot cannot replace a newer one. At the requested revision, Idle or Failed still does not prove the Move was refused: the original command may be queued. The screen offers Check status and Cancel, never another Move at that revision. Check status restarts only observation; a heartbeat at the same revision does not release the request. A renderer reload cannot recall an undelivered command; even if a person explicitly clicks Move again after reload, native admission still checks the revision atomically.

If Cancel reaches the native gate first, Closing rejects delayed Move. If Move reserves first, the same gate refuses Cancel while the worker is queued or copying, even if the renderer has not seen Copying. Once the screen knows Copying, it keeps native-gated Cancel disabled and offers the same read-only Check status whether observation answered previously, is still waiting, or failed. No prior success proves the next observation will answer. These rules cover app-controlled exits, not forced termination or all operating-system Quit paths.

An Installed, Existing, Uncertain, or Closing snapshot is authoritative even if an older observer fails. Failed also keeps its message and Cancel unless the person has since sent another Move. Only a connected observation enables an explicit retry from a newer actionable revision. No-offer responses retain the Finder fallback; they are not settled copy outcomes.

Ownership of the renderer observer and the native wait are separate. A check retires the previous observer session on screen. At the native offer, each observation replaces the previous wait and wakes it with the retained snapshot. This prevents repeated checks from building up independent long waits. Neither replacement releases the copy worker or gives the renderer permission to retry Move.

| Order | Required visible behavior and authority |
| --- | --- |
| Move waits, observer disconnects, Check status reads the same revision | Keep Cancel and Check status. Neither read nor heartbeat sends Move or claims the copy failed. Another Check status can replace a stuck check while admission is still unknown. |
| Cancel reaches native admission before Move | Native close advances to Closing; delayed Move does not acquire a worker or touch receipts. |
| Move reserves before Cancel, but the renderer still shows recovery | Native refuses Cancel; the current or next observation shows Copying or its settled result. Cancel does not stop an admitted worker. |
| Native Installed reply arrives before an earlier observer rejects | Keep Done and the install instruction; an observer failure cannot replace native evidence. |
| Native Failed reply arrives while a replacement read has not answered | Show the failure and keep native-gated Cancel and read-only Check status. Retry is not offered until observation reconnects on an actionable revision. |
| Native Copying reply arrives while the next observation is held | Keep Check status available without depending on a reported transport error. It can recover Installed without reopening Cancel or Move during the copy. |
| Check status replaces a long native read | Wake the old read with the current snapshot but ignore its result in the retired renderer session. Only one native wait is retained, and no Move is sent. |
| New snapshot arrives before an old reply, or a replaced check returns late | Ignore the lower revision or retired observer, respectively. Only an explicit Move from an actionable and connected newer revision can retry. |
| Native cannot open receipt storage or acknowledge intent | Settle Failed; the injected copier is not called. |
| Copier may have published, but outcome receipt fails or worker drops | Settle Uncertain. Never show Installed or allow retry from that snapshot. |

## Receipt and copy ownership

The retained native offer reserves an attempt before handing it to the blocking worker. Host composition supplies the mounted-source copier and the attempt receipt adapter. The worker opens and acknowledges the intent receipt before invoking the copier. Unavailable storage or refusal to record intent settles Failed without copying. If a copy may have run but its outcome receipt cannot be acknowledged, the worker settles Uncertain without claiming Installed or permitting retry. The physical copy report still distinguishes publication and cleanup for diagnosis. Dropping an admitted worker without a definite outcome also settles Uncertain. The renderer cannot publish, reopen, or cancel the native worker.

## Bounded rule model

The model starts after initial observation, with Idle at revision zero or Failed at revision two. Each trace covers one additional admission, one outstanding Move reply, and one observation sample that can outlive that reply. The Failed start can also receive an old revision-zero request. Check status replaces the outstanding observation sample; a fresh read can then return the same revision. The model permits a Move reply to read the retained state after the worker settles. It uses no fairness. Quiescent states are intentional, so deadlock checking is disabled; none of the rules promises that a command, observer, or worker eventually responds.

The model samples the native state when a Move reply is delivered; it does not model a captured old Move response racing a newer observation. It retires the old observer atomically, so late delivery after replacement needs an executable regression. It checks refusal as a safety property (the gate cannot enter Closing while Copying), not as a distinct response. The seeded Failed start checks an old request followed by a fresh one, not two simultaneous requests, a full retry, or a reload; those rely on the native gate and executable checks. Publication and cleanup classification are owned by the [baseline native model](move-to-applications.md); this model checks only the admitted worker and receipt ordering around that report.

This is a proposal for the review stack, not a claim about installed Nessa. The starting point is the frozen [review of #1530 at `32c9a4d`](https://github.com/nessalabs/nessa-agent/pull/1530#issuecomment-7253526689). The source checkpoint records the separate correction inspected against this chart. The model excludes process restart, native offer absence, worker panic, filesystem and signing behavior, and the operating system's external termination paths. The admitted release-host adapter and browser regressions need separate execution evidence; TLC does not exercise them.

See the [model review and evidence](../../../../reviews/macos-install-ownership.md) for commands, negative controls, and the boundaries checked in the application.
