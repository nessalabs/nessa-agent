---
id: host-startup-observe-the-app-install
title: Follow the Move to Applications result
kind: statechart
status: implemented
summary: The install screen follows native revisions, but two lost-observation
  orderings can hide the right actions.
parent: host-startup
sourceRevision: "32c9a4d4d1a960dd74b3e6b857c30960fb07a74d"
sources:
  - src/startup/ui/install-required.tsx
  - src/startup/ui/startup-refused.tsx
  - src/startup/ui/startup-refused.test.ts
  - src/host/window.ts
  - src-tauri/src/startup/install.rs
diagramLinks:
  Idle: host-startup-move-to-applications
diagramDetails:
  - diagram: 0
    node: Checking
    section: Read without replaying Move
  - diagram: 0
    node: Disconnected
    section: Known observation failures
  - diagram: 0
    node: Copying
    section: Separate a pending click from native evidence
model:
  spec: tla/services/host/startup/MacAppInstallRenderer.tla
  config: tla/services/host/startup/MacAppInstallRenderer.cfg
  steps:
    SampleObservation: The host supplies a snapshot for the outstanding read.
    DeliverObservation: The renderer accepts a read and follows its revision.
    RequestMove: The renderer sends Move and marks its revision pending.
    LoseObservation: The outstanding observation fails.
    CheckStatus: The person starts a fresh read without sending Move.
    AdmitMove: The native gate admits the held request.
    FinishInstall: The native worker settles as installed.
    SampleMoveReply: The command samples the current native revision.
    DeliverMoveReply: The renderer receives the command reply and clears its pending click.
modelCheck:
  sourceRevision: "32c9a4d4d1a960dd74b3e6b857c30960fb07a74d"
  checker: tlc-1.7.4
  date: 2026-11-29T09:25:16.056Z
  config: tla/services/host/startup/MacAppInstallRenderer.cfg
  modelDigest: f4e9b57812124a27a279ef4d22bae6710ca62ad1aeb5acade1992c387d362d7e
  states: 570
  held:
    - DisplayedEvidenceNeverRegresses
    - LocalDuplicateGuard
    - PendingCopyDisablesQuit
    - DisconnectedOffersCheck
    - CloseDoesNotInterruptAdmittedCopy
  broke: []
  unchecked: []
---
# Follow the Move to Applications result

The install screen follows the [native host's copy](move-to-applications.md), shows when it can act, and offers a fresh status read if the connection fails. It does not own the copy. In the reviewed build, two orderings can leave the screen showing the wrong actions even though the host still has the right state.

## Screen lifecycle

This chart follows the displayed state, which can differ from the host's Copying or Installed state. It shows the two known failure paths.

```mermaid card=lifecycle
stateDiagram-v2
    [*] --> Checking: Mount and read current status
    Checking --> Idle: Host reports Idle and no click is pending
    Checking --> Copying: Host reports Copying or Idle at the pending click revision
    Idle --> Copying: Click Move / remember displayed revision
    Idle --> Disconnected: Observation rejects
    Copying --> Disconnected: Observation rejects
    Disconnected --> Checking: Check status / replace the observation
    Checking --> Unavailable: Host returns no offer
    Copying --> Installed: Current native evidence says Installed
    Checking --> Installed: Fresh read confirms Installed
    Installed --> Disconnected: Older outstanding read rejects / Done is hidden
    class Idle start
    class Checking waiting
    class Copying working
    class Unavailable,Disconnected uncertain
    class Installed done
```

## Read without replaying Move

The screen starts a read with no revision, then follows the revision returned by each read. **Check status** starts that read loop again without sending a Move. A renderer reload does the same; it does not reset the native gate. The effect retires its earlier read loop on replacement so that loop cannot publish after cleanup. A response with no native offer shows Finder instructions and Cancel.

## Separate a pending click from native evidence

A Move sends the revision currently displayed and remembers that revision until the command promise settles. With the observation connected, a pending click at or above the displayed revision shows Moving and disables both Move and Cancel. When the host supplies a newer revision, the screen can use it rather than masking it with the older pending click.

Successful Move replies and observation replies can each advance the stored snapshot, but cannot replace it with an older or equal revision. A successful Move reply does not retire the observation loop or change its connection state. The loop stops when it receives Closing or a settled outcome other than Failed; a successful Move reply alone does not trigger that stop.

## Known observation failures

Both orderings were reproduced in Chromium in [review round five](https://github.com/nessalabs/nessa-agent/pull/1530#issuecomment-7253526689) on the checkpoint above. They remain defects, not implemented recovery rules.

| Ordering | What the screen actually does |
| --- | --- |
| Move at Idle revision 0 stays in transit before admission. The read fails, then **Check status** returns Idle at revision 0. | The read restores Connected, so the pending click masks Idle as Copying. Cancel and Move are disabled, and Check status is hidden. Repeated Idle heartbeats do not clear the pending click. The screen can stay this way as long as the Move stays unanswered and observations continue returning Idle. |
| A Move reply reports Installed at revision 2 and the screen shows **Done**. An older read is still outstanding and then fails. | The older read does not overwrite the stored snapshot, but its failure changes the observation to Disconnected. Transport state takes precedence in rendering, so Done is replaced with Cancel and Check status. |

## Bounded rule model

The model follows one mounted screen against a thin native projection: Idle at revision 0, Copying at 1, Installed at 2, and controlled close before admission or after completion. It models sampling and delivery separately for the read and Move reply, keeps the pending click independent from native admission, and includes observation loss, recheck and repeated same-revision reads. It does not model remounts, retired callback delivery, no-offer responses, non-Installed copy outcomes, timers, filesystem work or process interruption. The native owner covers the gate and physical work. Deadlock checking is disabled for terminal or retired paths, and there is no fairness assumption about when a held call returns.

The baseline checks the frozen local display rules and monotonic storage of native evidence, not the two desired rules below. Its duplicate guard concerns the visible Move action; it does not model two clicks before React renders pending state or the separate in-flight reference that guards that case. The [state verification runner](../../../../../scripts/state-docs/README.md) can add each rule independently to the unmodified renderer spec and config. Both are expected to fail:

| Additional rule | Counterexample in the unchanged model |
| --- | --- |
| `RecoveryAvailableWhileAdmissionUnknown` | Read and deliver Idle(0); `RequestMove`; `LoseObservation`; `CheckStatus`; read and deliver Idle(0). `AdmitMove` has not happened. Both recovery controls are hidden or disabled; repeated successful Idle reads leave them in that state. |
| `InstalledSurvivesObservationLoss` | Read and deliver Idle(0); `RequestMove`; `AdmitMove`; `FinishInstall`; `SampleMoveReply`; `DeliverMoveReply`; `LoseObservation`. The poll still follows Idle(0) when the direct Installed(2) reply shows Done, then fails and hides it. |

These are bounded counterexamples to the proposed obligations, not repairs and not new browser runs.
