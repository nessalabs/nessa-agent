---
id: desktop-permission-rule-revocation
title: Revoke a remembered permission rule
kind: statechart
status: implemented
summary: A revoke owns its row controls through acknowledgement and a fresh list
  read; focus refreshes cannot reopen a pending action.
parent: desktop-workspace
sourceRevision: "4d718da047acbcf200c10feab62cb45b097ee939"
sources:
  - src/desktop/settings/ui/permission-rule-rows.tsx
  - src/desktop/settings/ui/permission-rule-rows.test.tsx
  - src/desktop/settings/adapters/permission-rules-gateway.ts
  - docs/design/user-flow-ordering.md
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Ready
    section: Read ownership and repeated inputs
  - diagram: 0
    node: AwaitingAck
    section: Revoke owns its acknowledgement and reread
  - diagram: 0
    node: Rereading
    section: What the result proves
  - diagram: 0
    edge:
      from: Mounted
      to: Retired
      label: Unmount or source replacement / invalidate request owner
    section: Retirement and physical effects
model:
  spec: tla/services/desktop/workspace/permission-rule-revocation.tla
  config: tla/services/desktop/workspace/permission-rule-revocation.cfg
modelCheck:
  sourceRevision: "4d718da047acbcf200c10feab62cb45b097ee939"
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:56.762Z
  config: tla/services/desktop/workspace/permission-rule-revocation.cfg
  modelDigest: f1bcc9bd46d25600284e2d487154892a9313c90d14262c092225768ac1337b65
  states: 37
  held:
    - RereadMeaning
    - RetainedMeaning
    - NoEarlySuccess
  broke: []
  unchecked: []
---
# Revoke a remembered permission rule

Settings → Privacy and permissions → Access lists remembered tool rules for a workspace. Revoke removes a selected rule through the gateway. While that operation is pending, the row controls remain disabled through both its acknowledgement and the list read that follows.

This chart follows the mounted desktop component's request owner. It controls frontend dispatch and presentation. Server authorization, durable rule mutation and any agent work already admitted remain separate owners.

```mermaid
stateDiagram-v2
    [*] --> Absent: No gateway source
    [*] --> Mounted: Source supplied
    state Mounted {
        [*] --> Reading
        Reading --> Ready: Current read succeeds / publish rules
        Reading --> Unread: Current read fails
        Unread --> Reading: Focus or visible event / read again
        Ready --> Reading: Focus or visible event [no revoke owned]
        Ready --> RevokeOwned: Revoke [ready list and no revoke owner] / capture request identity
        Reading --> RevokeOwned: Revoke [retained ready list] / retire earlier read
        state RevokeOwned {
            [*] --> AwaitingAck
            AwaitingAck --> Rereading: Current typed outcome / request fresh rules
        }
        RevokeOwned --> Ready: Reread settles [same request] / publish outcome and available evidence
        RevokeOwned: Focus or visible event keeps current request
    }
    Mounted --> Retired: Unmount or source replacement / invalidate request owner
    Retired --> [*]
```

## Read ownership and repeated inputs

The component owns an identified Read or Revoke request. Reading in this chart is request progress, not a promise that rows disappeared: a background read can retain the ready list, whose Revoke action can supersede that read. A later background read replaces an earlier read, and an earlier reply cannot overwrite it. Starting a revoke replaces the read owner, so a read already in flight cannot clear the pending action when it returns.

A synchronous admission check on this request owner coalesces repeated Revoke callbacks before React has rendered the disabled button. Disabled controls display the owned operation; their rendered state is not the sole dispatch guard. The same pending owner protects every rule button until settlement.

## Revoke owns its acknowledgement and reread

A focus or visible event while the current owner is Revoke starts no competing read. It does not enqueue another check for replay. The revoke's required post-command reread supplies the current evidence instead. Keeping one owner through both awaits prevents an unrelated read from enabling another mutation or discarding the original command outcome.

This is the correction for the audit counterexample: focus returned a ready list while the first revoke was pending, enabling a second frontend dispatch with a different request ID. The reproduction does not establish duplicate physical backend effects. [PR1–PR5](../../../../design/user-flow-ordering.md#permission-rule-revoke-versus-background-reads) records the ordering contract.

## What the result proves

A failed or unconfirmed revoke is followed by a read. If the read still lists the rule, the view says it is still remembered. If the read omits it, the view says it is no longer listed. If the read fails, the view says the list could not be read again. The diagnostic alone does not select any of those facts.

A successful applied acknowledgement with an unavailable reread can remove that known revoked rule from the retained list, without claiming the rest of the list is current. The existing adapter translates transport failures into typed outcomes. An operation that never settles retains its local owner; this component has no separate timeout or physical termination guarantee.

## Retirement and physical effects

Unmount or source replacement invalidates the request identity. A late revoke outcome cannot publish into the replacement or initiate an obsolete follow-up read. A reread already started before retirement can still finish but cannot publish afterward.

Retiring the component does not cancel an admitted gateway revoke. There is no cancellation port here. A new source owns its new list and controls independently; the chart's final marker does not mean the old server operation was undone.

## Evidence

[Component regressions](../../../../../src/desktop/settings/ui/permission-rule-rows.test.tsx) cover focus and visibility refresh, post-command read ownership, an earlier background read, source replacement, unmount and repeated same-task clicks. Existing cases retain the distinct acknowledgement/reread combinations above.

The Chromium [ordering fixture](../../../../../verification/desktop/evidence/user-flow-ordering/README.md) mounts the production component. The baseline permits a second frontend dispatch after focus; the fixed owner retains one pending dispatch and enables recovery after settlement. WebKit and real gateway integration remain separate, unrun gates in this environment.

## Bounded rule model

One rule and two source bindings separate revoke acknowledgement from reread truth. Acknowledgement can be lost while the next read proves absence. This bound omits read failure copy and backend Cedar policy. A new revoke clears its previous report in the model, matching a fresh pending presentation. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order. Regression sources are evidence of intended behavior; this documentation change does not claim their execution.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section remain outside verification.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.

[Remembered app access](revoke-remembered-app-access.md) is a separate owner with different stale-read and audit boundaries; this page’s rule model does not cover app-trust removal.
