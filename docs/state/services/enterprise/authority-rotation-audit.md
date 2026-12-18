---
id: enterprise-authority-rotation-audit
title: "Record every rotation of the authority's key, with who asked"
kind: statechart
status: proposed
parent: enterprise
summary: "Each run of `nessa enterprise rotate-key` takes the lease, settles
  what a crashed run left, appends who asks before it rotates, and records the
  rotation after. Every append is fenced, so a run that lost the lease writes
  nothing, and a rotation found later is recorded with its ask's initiator or
  with none, never with someone else's."
sources:
  - docs/state/tla/services/enterprise/AuthorityRotationAudit.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-enterprise/src/domain/authority_audit.rs
  - crates/nessa-enterprise/src/infrastructure/sql/mod.rs
  - crates/nessa-enterprise/src/infrastructure/memory.rs
  - crates/nessa-enterprise/src/application/rotation_audit.rs
  - crates/nessa-enterprise/src/infrastructure/signer/authority.rs
  - crates/nessa-server/src/composition/enterprise_command.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/AuthorityRotationAudit.tla
  config: tla/services/enterprise/AuthorityRotationAudit.cfg
  steps:
    Init: "The keyring holds the first key; the audit is empty."
    Lead: "A run takes the lease; the fence rises to its epoch and any other run is
      deposed."
    ReconcileStep: "The run settles each kept rotation with no entry against the
      newest open ask from the same key, or records it as found with no
      initiator, then settles each open ask with no rotation as deposed."
    Ask: "The run appends RotationAsked naming the key it read and its operator."
    Rotate: "The run rotates the keyring from the key it read, if the keyring did
      not move and its epoch holds."
    NotRotated: "The keyring moved or the run was deposed; a run that still holds
      the lease records RotationNotMade."
    AskAfter: "Only with AskFirst off: the run appends its ask after rotating."
    Record: "The run appends KeyRotated naming its ask."
    Refused: "A deposed run's append is refused and the run stops."
    Crash: "The run stops between any two steps."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-18T02:50:03.842Z
  config: tla/services/enterprise/AuthorityRotationAudit.cfg
  modelDigest: 4912d61aba5f31e0b14c3cc28092eb16683e566643f48f23d9fbbfb137691ece
  states: 225
  held:
    - TypeOK
    - EveryRotationAudited
    - InitiatorNeverInvented
    - EveryRotationAttributed
    - AuditNamesOnlyMade
    - DeposedNeverAudits
    - SettledOnce
    - Witness
  broke: []
  unchecked: []
---
# Record every rotation of the authority's key, with who asked

The authority signs every enterprise's views with one key, and an operator
can replace it with `nessa enterprise rotate-key`. Who rotated the key, from
which key to which, and when, is evidence an auditor reads later. This page
owns that record: the authority audit (`AuthorityAuditEntry`, one log for the
whole authority, since one keyring signs for every enterprise). Which key an
organization pins is
[Rotate the key the enterprise authority signs views with](authority-key-rotation.md).

## Who owns what

- **The authority store** owns the audit: its entries in order, each with a
  number the store gives it. It appends only under the store's fence, and
  refuses an entry that would make an impossible history.
- **The deployment secret store** owns the keyring and its kept rotations.
- **A rotate-key run** owns its own step, the key it read and the number of
  its ask.

## One run

```mermaid
stateDiagram-v2
    [*] --> Led: take the lease
    Led --> Reconciled: settle what a crashed run left
    Reconciled --> Asked: append RotationAsked (fenced)
    Asked --> Rotated: keyring written from the key read
    Asked --> NotMade: keyring moved / append RotationNotMade
    Asked --> Stopped: deposed / nothing more appended
    Rotated --> Recorded: append KeyRotated (fenced)
    Rotated --> Stopped: crash or deposed / the next reconcile settles it
```

## Rules

- `EveryRotationAudited`: once no run is in flight and a reconcile ran after
  the last rotation, every rotation made is in the audit.
- `InitiatorNeverInvented`: an audited rotation names the operator who made
  it, or nobody.
- `EveryRotationAttributed`: a rotation an operator ran is never recorded
  without that operator.
- `AuditNamesOnlyMade`: the audit names only rotations the keyring made.
- `DeposedNeverAudits`: no entry is appended under an epoch below the
  store's fence.
- `SettledOnce`: every settlement names an earlier ask from the same key, and
  no ask is settled twice.

## What the model shows

- **Ask before rotating.** A run that rotates first and crashes before its
  ask leaves a rotation the next reconcile can only record with nobody.
- **Reconcile at the start of every run.** A crash after the rotation would
  otherwise leave it out of the audit for good.
- **A settled rotation keeps its ask's initiator.** Stamping the operator who
  happens to reconcile would name someone who did not rotate.
- **Appends are fenced like the keyring.** A run that lost the lease would
  otherwise still write entries under its old epoch.

## Bounded rule model

Two runs, two rotations, three epochs, five audit entries. The keyring keeps
every rotation here; the code keeps `MAX_KEPT_ROTATIONS`, and every run
reconciles before it rotates, so a rotation leaves the kept chain only after
a reconcile has recorded it. The Rust property tests check `restored` and
`reconcile` over every short history.

## Negative controls and witnesses

`scripts/state-docs/probes/authority-rotation-audit.mjs` turns off one guard
at a time.

| Probe | Expected to break |
| --- | --- |
| Rotate first and append the ask after | `EveryRotationAttributed` |
| Never reconcile | `EveryRotationAudited` |
| Name the reconciling operator on a settled rotation | `InitiatorNeverInvented` |
| Let a deposed run append | `DeposedNeverAudits` |
| Witness: a run records its rotation | `Witness` |
| Witness: a crashed run's rotation is settled against its ask | `Witness` |
| Witness: an ask with no rotation is settled deposed | `Witness` |
| Witness: two rotations end audited | `Witness` |
