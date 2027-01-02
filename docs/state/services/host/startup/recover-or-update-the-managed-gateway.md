---
id: "host-startup-recover-or-update-the-managed-gateway"
title: "recover or update the managed gateway"
kind: "statechart"
status: "implemented"
summary: "The native host starts or reconciles the configured gateway."
parent: "host-startup"
sourceRevision: "8d5c482a3809644a51729d2e1d67fbd02d8590d2"
sources:
  - "src-tauri/src/gateway/application/service.rs"
  - "src-tauri/src/gateway/application/ports.rs"
  - "src-tauri/src/gateway/domain/value_objects/lifecycle_journal.rs"
  - "src-tauri/src/gateway/infrastructure/commands.rs"
  - "src-tauri/src/gateway/infrastructure/macos.rs"
  - "src-tauri/src/gateway/infrastructure/macos/control.rs"
  - "src-tauri/src/gateway/infrastructure/reconciliation_audit.rs"
  - "src/startup/application/gateway-startup.ts"
  - "src/startup/application/gateway-startup.test.ts"
  - "src/panel/ui/use-panel-startup.ts"
  - "src/panel/ui/use-panel-startup.test.ts"
  - "src-tauri/src/gateway_endpoint/application/resolve.rs"
  - "src-tauri/tests/gateway_endpoint/application.rs"
  - "src-tauri/src/gateway/infrastructure/retirement.rs"
  - "crates/nessa-gateway-host/src/core/startup_failure.rs"
  - "crates/nessa-gateway-host/src/core/error.rs"
  - "src-tauri/src/gateway/infrastructure/macos/startup.rs"
  - "src-tauri/src/gateway/infrastructure/linux/unit.rs"
  - "docs/ARCHITECTURE.md"
  - "protocol/defaults/gateway-retirement-refusals.json"
  - "src-tauri/tests/gateway/application.rs"
  - "src-tauri/tests/gateway/infrastructure/startup.rs"
  - "src-tauri/tests/gateway/infrastructure/control.rs"
  - "src-tauri/tests/gateway/infrastructure/generation.rs"
  - "src-tauri/tests/gateway/infrastructure/staging.rs"
  - "src-tauri/tests/gateway/infrastructure/recovery.rs"
  - "src-tauri/tests/gateway/infrastructure/pruning.rs"
diagramLinks:
  Monitor: gateway-startup-observation
model:
  spec: tla/services/host/startup/GatewayDeferredStage.tla
  config: tla/services/host/startup/GatewayDeferredStage.cfg
  steps:
    Init: Start with a registered but uncalled deferred launch holding the label
      lock.
    DropUnmatchedLaunch: Drop the unused launch and its label lock when registration
      did not confirm the service, without asking for a plan.
    AcceptPlan: Acknowledge the stage plan for the admitted attempt and matching
      runtime fingerprint.
    RefusePlan: Refuse the stage plan and drop the unused launch and its label lock.
    PublishEarlyReady: Publish Ready for the current owner and matched service
      before starting the copy.
    SkipEarlyReady: Continue without early Ready when the attempt cannot publish.
    LaunchCopy: Invoke the one-shot launch after the durable plan even if early
      Ready was skipped.
    ReceiveWorkerResult: Receive the worker's success or failure without writing startup state.
    LoseWorkerResult: Treat the closed result channel as a failed publication.
    ReleaseLabelLock: Release the label lock after the worker has reported its result.
    PruneUnderLabelLock: Let another registration prune only once it can take the same label lock.
    RecordCompletion: Try to record the command result for the admitted stage step.
    RecordObservation: Try to record the stage artifact observation after completion was recorded.
    RecordOutcome: Try to deliver the reconciliation outcome after recording the observation.
    SettleAttempt: Settle the attempt and publish a newer Failed snapshot if an
      audit failure supersedes early Ready.
    InterruptStage: Interrupt the process while the durable stage still needs an observation.
    RecoverStage: Observe and close the interrupted stage without relaunching it or
      running stage cleanup.
modelCheck:
  sourceRevision: "ff5a2574322e4a98fd6671ada3163f27aea6c894"
  checker: tlc-1.7.4
  date: 2026-12-29T01:07:41.166Z
  config: tla/services/host/startup/GatewayDeferredStage.cfg
  modelDigest: 2477e83a772cb606ab31bf11d1949776d56a9c95a037b9517c90c41efa39ea1b
  states: 326
  held:
    - AcceptedPlanIsCorrelated
    - ReadyNeedsPlan
    - ReadyNeedsIdentity
    - CopyNeedsIdentity
    - PlanBeforeCopy
    - EarlyDecisionBeforeLaunch
    - CompletionNeedsResult
    - EarlyReadySurvivesCopy
    - FailedAuditReplacesEarlyReady
    - AcknowledgedWorkerFailureKeepsReady
    - NoPruneDuringCopy
    - RecoveryDoesNotReplay
    - RecoveryDoesNotPrune
  broke: []
  unchecked: []
---
# recover or update the managed gateway

The native host starts or reconciles the configured gateway. It reports starting, ready or failed. Ready requires a matching service process and live gateway identity, rather than just an HTTP response.

Panel and setup credential loads check readiness again. The desktop window only reads the ready startup snapshot; it does not reconcile the gateway. While the snapshot is starting, its read is held until it is ready, up to a bounded wait; a failed snapshot, or one still starting when the wait ends, is refused. Recovery observes recorded progress before repeating effects, and old processes must be safely retired. On macOS `launchctl bootout` can return while launchd is still removing the old service, and a start in that moment is refused with error 5, so the unload step ends only when launchd no longer lists the service, or fails after 40 seconds. The record keeps the two apart: what the command answered (accepted, refused, failed, or no answer in time), and then whether the service is still listed. A failure can preserve the existing service for investigation. Browser and unmanaged debug paths have no native service owner. On macOS a service that answers as this build under launchd's process, and runs it from the app bundle, is kept, even when a published copy of the same build exists. Once the service is matched, Ready is published before old copies are removed; removal keeps the per-label lock but yields the journal's writer gate, so quitting does not wait for it. If a removal cannot be recorded, the attempt fails and a newer Failed revision replaces Ready. An attempt about to make its copy removes nothing; after a failed copy, the next registration removes old copies before it tries again, without an early Ready. Configuration-change handling exists as a test path, not a live settings subscription.

```mermaid
stateDiagram-v2
    [*] --> Starting: Managed host start
    Starting --> Ready: Reconciliation and identity probe confirmed
    Starting --> Failed: Typed failure or retained unresolved effect
    Ready --> Failed: Deferred stage or removal audit fails / publish a newer revision
    Failed --> Starting: Panel/setup retry or credential-load reconciliation
    Ready --> Starting: Panel/setup credential load / revalidate service
    state Starting {
        [*] --> RecoveringJournal
        RecoveringJournal --> ReconcilingService: Prior effects observed and settled
        ReconcilingService --> Retiring: Managed replacement needed
        Retiring --> Probing: Cleanup and audit acknowledged / replace exact service
        Retiring --> Preserving: Retirement refused / retain old service
        ReconcilingService --> Probing: Service selected without replacement
        Probing --> Confirmed: Runtime fingerprint and native identities agree
    }
    note right of Ready
        On a macOS bundle launch, Ready may come before
        the deferred copy starts or records its result,
        and before old copies are removed.
        Same confirmed identity keeps ready revision.
        Changed identity, failure and recovery advance it.
        Monitor ignores older revisions.
    end note
    note right of Starting
        Caller joins one independent receipt owner.
        Journal recovery observes effects; no blind replay.
        Unmanaged debug/browser has no native machine.
    end note
```

## Ready before removal

| What happens during removal on macOS | What follows |
| --- | --- |
| Every removal is recorded, including one that failed. | Ready stays at its revision. |
| A plan, result or observation cannot be recorded. | The attempt fails and a newer Failed replaces Ready. |
| The person quits. | The stop uses the gateway already reported ready; it waits for a record being written, not for a removal. Only a try after a failed copy removes before Ready, and quitting then waits for it up to its own limit. |
| Another surface asks for the gateway. | It joins the attempt and returns at once, because the surface wait was released. |
| Another surface asks just as the attempt writes its outcome. | The attempt no longer takes anyone in. The surface waits until it has settled and then starts from what is true: Ready is answered as it is, anything else starts a new attempt. |
| The service stopped between the first check and the observation. | No Ready is published for it, nothing is removed, and the attempt fails. |
| Nessa exits in the middle of a removal. | What is left carries a `.staging-` name, and a later registration removes it. |

[Ready before removal](../../../../../src-tauri/tests/gateway/application.rs) · [Registration](../../../../../src-tauri/tests/gateway/infrastructure/recovery.rs) · [Interrupted removal](../../../../../src-tauri/tests/gateway/infrastructure/pruning.rs)

## Surface observation

The native service and the surface watching it have separate lifetimes. Open the monitor for snapshot/event ordering, local bridge failure, explicit Retry and listener cleanup.

```mermaid
flowchart LR
    Monitor[Observe gateway startup and retry]
```

## Further reading

[Source](../../../../../src-tauri/src/gateway/application/service.rs) · [Related source](../../../../../src-tauri/src/gateway/infrastructure/commands.rs) · [Related tests](../../../../../src/startup/application/gateway-startup.test.ts)

Desktop host arbitration and its ordering evidence are owned by
[desktop host ownership](../../../../design/desktop-host-ownership.md). A second
participating macOS host is refused before lifecycle recovery and shared writes;
native installed-app acceptance remains separate.

## Bounded rule model

On macOS, the gateway can serve from the app bundle before a copy of that runtime exists on disk. Registration holds the per-label lock and prepares a one-shot launch for that copy. When registration fails, the owner drops the launch at once: no plan, no copy, and the label lock is free, so Failed is published without a wait and Try again starts straight away. When registration returns a reconciled gateway, the attempt owner asks the journal to record `stage-runtime` / `primary` for the acknowledged intent and the same runtime fingerprint. Without acknowledgement the owner drops the launch without starting a copy or publishing Ready. That refusal concerns what the caller was allowed to do, not proof that no journal record survived a failed write or lost acknowledgement. [Registration and lock transfer](../../../../../src-tauri/src/gateway/infrastructure/macos.rs#L1666-L1688) · [Plan admission](../../../../../src-tauri/src/gateway/application/service.rs#L743-L759) · [Fingerprint check](../../../../../src-tauri/src/gateway/domain/value_objects/lifecycle_journal.rs#L1042-L1051)

After plan acceptance, the current attempt can publish early Ready. A port response alone does not establish that match: the managed health identity must agree with launchd's process and the expected fingerprint and generation. The host releases the surface wait and dispatches Ready before it invokes the deferred launch. That is host-side order, not a guarantee that the renderer has received or painted Ready before the worker starts. If the attempt cannot publish early Ready, the accepted plan still takes the copy path. The journal can yield its in-process writer gate on the early Ready path; that does not release the separate label lock, which the worker keeps until it reports its result. [Identity check](../../../../../src-tauri/src/gateway/infrastructure/macos/control.rs#L59-L92) · [Ready and launch order](../../../../../src-tauri/src/gateway/application/service.rs#L700-L733) · [Worker and lock release](../../../../../src-tauri/src/gateway/infrastructure/macos.rs#L1336-L1377)

| What happened | What it means for startup |
| --- | --- |
| The worker returns success or failure, or the result channel closes. | The attempt records an accepted or failed stage command result, then observes the artifact. A worker failure alone does not turn an already matched service into a startup failure if the records are accepted. |
| The stage completion or artifact observation cannot be recorded. | The attempt fails. If it published early Ready, it restores the prior snapshot internally so that the Failed snapshot is published at a newer revision. A later reconciliation outcome delivery failure also prevents final Ready. |
| The process stops with the stage step unresolved. | Recovery observes the recorded effect and closes it without relaunching the copy. This plan declares no cleanup, so recovering it does not prune the stage. Pruning during normal registration is separately protected by the per-label lock. |

[Result handling](../../../../../src-tauri/src/gateway/application/service.rs#L283-L297) · [Completion and observation](../../../../../src-tauri/src/gateway/application/service.rs#L761-L791) · [Outcome delivery](../../../../../src-tauri/src/gateway/application/service.rs#L1702-L1734) · [Stage recovery](../../../../../src-tauri/src/gateway/infrastructure/macos.rs#L335-L359)

The model starts after registration has prepared a deferred launch. It checks plan and identity correlation, that the early Ready decision precedes launch dispatch, and that command result and audit do different jobs. A failed worker with an acknowledged completion, observation and outcome leaves the established Ready revision unchanged; a failed audit replaces early Ready with a newer Failed revision. It treats native reconciliation and the attempt's ability to publish as inputs and assumes the writer gate can be yielded and reacquired.

The lock check covers one other registration that obeys the same per-label lock, not an arbitrary filesystem writer or desktop host admission. The modeled interruption ends this process and leaves an acknowledged stage still awaiting a recorded observation. Recovery models one successful observation and closure of that stage, not other pending effects, an unacknowledged write that nevertheless persisted, or a new retry. The phase is this attempt's publication, not another owner's snapshot. The model also excludes quit dispatch, service retirement and attempt promotion. Deadlock checking is disabled because settlement and recovery may end the bounded trace. There is no fairness or eventual-completion claim, and the model does not execute the native implementation.
