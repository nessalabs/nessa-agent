---
id: host-startup-move-to-applications
title: Move Nessa to Applications
kind: statechart
status: implemented
summary: The Mac host admits one explicit copy at a time and reports what it can
  confirm.
parent: host-startup
sourceRevision: "8546ee545619c49f03b516a28566d0bf6c675e59"
sources:
  - src-tauri/src/main.rs
  - src-tauri/src/startup.rs
  - src-tauri/src/startup/install.rs
  - src-tauri/src/platform/macos/install.rs
  - src-tauri/tests/platform/macos/install.rs
diagramLinks:
  Copying: proposed-install-ownership
diagramDetails:
  - diagram: 0
    node: Idle
    section: Admit a request at its revision
  - diagram: 0
    node: Copying
    section: Record intent, copy, clean up and record the outcome
  - diagram: 0
    node: Uncertain
    section: Interpret the result
  - diagram: 0
    node: Interrupted
    section: Close and interruption
model:
  spec: tla/services/host/startup/MacAppInstall.tla
  config: tla/services/host/startup/MacAppInstall.cfg
  steps:
    Admit: The host reserves the current revision before dispatching a worker.
    RecordIntent: The worker attempts to save a private intent record.
    StartCopy: The worker starts filesystem work after acknowledged intent.
    PreflightOccupied: Preflight finds an existing item and leaves it untouched.
    StageCopy: The worker stages and checks the bundle in a private directory.
    OccupyDestination: Another writer creates an item at the Applications destination.
    PublishExclusively: The worker renames the staged bundle into the vacant destination.
    VerifyPublication: The worker checks whether the staged bundle reached the destination.
    CleanupStaging: The worker attempts to remove the private staging directory.
    RecordOutcome: The worker attempts to save the copy and cleanup result.
    SettleAfterAudit: The host publishes the result of the attempt.
    Close: An accepted controlled exit fences off future admission.
    OSInterrupt: Termination interrupts the process without promising settlement.
    Relaunch: A new process starts with no live attempt.
modelCheck:
  sourceRevision: "8546ee545619c49f03b516a28566d0bf6c675e59"
  checker: tlc-1.7.4
  date: 2026-11-29T17:55:01.119Z
  config: tla/services/host/startup/MacAppInstall.cfg
  modelDigest: 56c4581828733fb86d743ea3c4c7b70e53780f248ee12e8cdc1fe37917e5c394
  states: 979
  held:
    - AdmissionIsRevisionBound
    - CloseDoesNotAbandonWorker
    - IntentPrecedesCopy
    - NoReplacement
    - CleanupPrecedesOutcomeAudit
    - OutcomeAuditPrecedesSettlement
    - SettlementDescribesEvidence
    - NoReplayAcrossProcesses
  broke: []
  unchecked: []
---
# Move Nessa to Applications

When Nessa opens from an install-required location on a Mac, **Move to Applications** can copy the running bundle to `/Applications/Nessa.app`. The native host decides whether it can copy and owns the result. It leaves an existing item alone and does not open the newly installed copy for you.

## Host lifecycle

The [first-surface decision](launch-and-choose-the-first-surface.md) selects the install-required path before starting product services. This chart follows an install offer within that path, not normal startup or installing in Finder.

```mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle: Capture an eligible source
    Idle --> Copying: Move at the current revision / reserve before dispatch
    Idle --> Closing: Controlled exit wins before Move
    state Copying {
        [*] --> Queued
        Queued --> BeforeCopy: Attempt to save intent
        BeforeCopy --> Preparing: Intent acknowledged
        Preparing --> Staged: Stage bundle and check its binding
        Staged --> VerifyPublication: Exclusive rename succeeds
        Staged --> Cleanup: Publication refused or uncertain
        VerifyPublication --> Cleanup: Check destination identity
        Cleanup --> AfterCleanup: Record the cleanup result
        Preparing --> AfterCleanup: Cannot prepare a staged copy
        AfterCleanup --> AfterAudit: Attempt to save outcome
    }
    Copying --> Installed: Verified publication and cleanup / outcome acknowledged
    Copying --> Existing: Destination occupied / cleanup confirmed and outcome acknowledged
    Copying --> Failed: Intent refused or audited failure before publication
    Copying --> Uncertain: Worker lost or effect, cleanup or audit unconfirmed
    Failed --> Copying: Explicit Move at the new revision
    Installed --> Closing: Done or controlled exit
    Existing --> Closing: Cancel or controlled exit
    Failed --> Closing: Cancel or controlled exit
    Uncertain --> Closing: Cancel or controlled exit
    Copying --> Interrupted: Process termination outside the controlled gate
    Interrupted --> Idle: Open an eligible source again / new process and no replay
    class Idle start
    class Queued waiting
    class Copying working
    class Installed done
    class Existing,Failed refused
    class Uncertain,Interrupted uncertain
    class Closing ended
```

## Admit a request at its revision

Only the main webview in install-required startup can use the Mac install commands. An offer also needs a captured read-only source and a config root for this launch stage. Without an offer the commands return no snapshot, and the [install screen](observe-the-app-install.md) gives Finder instructions rather than offering a copy.

At revision 0 the host is Idle. An explicit Move at the matching revision changes Idle or a conclusively Failed result to Copying and increments the revision before queuing work. The same gate refuses a duplicate, a stale revision, a request while Copying, and a request after Closing, Installed, Existing or Uncertain. A refused revision returns the current snapshot, not a second job. The command samples the snapshot after dispatch, so its reply can report a settled attempt if work finishes quickly.

The observation command only reads. It returns the current snapshot for an initial read; a long read waits for a new revision, a replacement read, or a ten-second timeout. Replacement wakes the superseded wait with the retained snapshot. The host does not use renderer connection state to decide admission or completion.

## Record intent, copy, clean up and record the outcome

Host composition supplies the mounted-source copier and the private receipt adapter to the retained offer. The admitted worker opens the receipt, writes and acknowledges intent, then invokes that copier. If it cannot acknowledge intent, it stops before copying, even if the intent file was renamed into place. The worker copies from the captured bundle into a private staging directory on the same filesystem as Applications. It checks source identity and the staging binding, uses an exclusive rename to publish, and checks the resulting destination identity. An item that arrives after destination preflight still cannot be replaced by the rename.

Publication changes the filesystem before the worker knows its result. A rename or subsequent check can leave publication uncertain. Temporary directory cleanup has its own result; it can fail even if publication succeeded. The worker attempts the final audit with both results before it settles the gate. The two private records use an attempt identifier and identify the source, destination, and initiating main webview command. A receipt failure logs its checkpoint, rename and receipt cleanup evidence, and the copy and staging cleanup facts if available. A log entry is not a substitute for an acknowledged receipt.

## Interpret the result

| Host result | What the host can say |
| --- | --- |
| Installed | Publication was verified, staging cleanup succeeded, and the outcome receipt was acknowledged. Open Nessa separately from Applications. |
| Existing | An item already occupied the destination, cleanup was confirmed or unnecessary, and the outcome was acknowledged. Nessa left the item alone. |
| Failed | The worker stopped before the physical copy for lack of acknowledged intent, or it confirmed and audited failure with no publication and no outstanding cleanup. Only this settled result permits an explicit retry at the new revision. |
| Uncertain | The worker reservation, publication, staging cleanup or outcome receipt was not confirmed. The app may already be present. Check Applications rather than assuming the copy was absent. |

## Close and interruption

The refusal screen's quit and restart commands and a Tauri exit request consult the same gate. If Copying has won, the native gate refuses controlled exit during the queue, physical work, cleanup and audit. If controlled exit wins when no copy is active, it enters Closing and fences out a delayed Move. A renderer failure or remount does not cancel native work.

AppKit termination paths and force-stop can bypass the controlled gate. They do not promise a result or staging cleanup. A published bundle or intent without outcome can remain. Opening the eligible source again starts at Idle with a fresh in-memory gate; the host does not use earlier receipts or staging files to resume work. If someone explicitly asks to Move again, a bundle left by the prior process is an existing destination, just like any other item at that path. Opening the installed copy instead is a separate launch.

## Bounded rule model

The model checks safety for two admitted attempts total, across at most two process lifetimes. All internal worker stages project to the single native Copying revision. Rejected requests have no effect on the model; a changed revision, wrong origin or closed gate cannot enter through admission. A later process can receive a fresh explicit command, but outstanding work from the earlier process is not revived. The model tracks the live attempt's report and the destination separately; on termination it discards the report fields without erasing a published bundle. It does not model a receipt archive. The live receipt states distinguish acknowledged, renamed but unacknowledged, and not published.

The model allows independent destination occupation, an ambiguous rename, failed verification and cleanup, lost copy evidence, and interruption at each modeled worker stage. It does not model arbitrary external removal or replacement after publication, low-level path and signature validation, receipt contents or directory mechanics, process-loss behavior inside an atomic modeled step, poll timing, every macOS exit route, or actual disk durability. Deadlock checking is disabled for the bounded terminal states; no fairness or eventual completion is asserted. The [renderer model](observe-the-app-install.md) separately checks read-only recovery and retention of native evidence.

The checkpoint covers the command boundary, gate, native worker and platform adapter, with source tests read as evidence of intent. The admitted offer tests substitute storage opening, intent and outcome failure, receipt panic, and a slow copier through the worker and observation path. The model does not exercise the adapters or establish signed Mac acceptance. The [state verification runner](../../../../../scripts/state-docs/README.md) checks the abstraction and its isolated negative controls, not executable app code.
