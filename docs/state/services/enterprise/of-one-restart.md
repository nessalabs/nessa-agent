---
id: enterprise-of-one-restart
title: "Keep an enterprise of one's people across gateway restarts"
kind: statechart
status: proposed
parent: enterprise
summary: "A gateway's embedded enterprise of one keeps its record in its own SQL
  store, its signing keyring in the deployment secrets, and the organization's
  pinned key, pinned enterprise and last view in the link store, all three in
  the leader's store set. A start refuses, with a stated recovery, when the
  record lacks a person the registry holds, belongs to another enterprise than
  the pinned one, is older than the last view applied, or when the keyring is
  gone while a key is pinned. It founds only when the record is empty and none
  of those hold. The sign-in source follows the deployment's settings at each
  start."
sources:
  - docs/state/tla/services/enterprise/OfOneRestart.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-server/src/composition/enterprise_link.rs
  - crates/nessa-server/src/composition/leader.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/OfOneRestart.tla
  config: tla/services/enterprise/OfOneRestart.cfg
  steps:
    Start: "The gateway checks its three stores and the registry; it refuses on
      mismatch, or opens/founds the enterprise of one, aligns its sign-in
      source, pins key and enterprise, and applies the view."
    Stop: "The gateway stops."
    Rotate: "The enterprise of one rotates its view signing key and the organization
      follows."
    Configure: "The deployment's issuer changes while the gateway is stopped."
    Backup: "The operator copies the record and keyring while the gateway is stopped."
    Lose: "The record or keyring is restored from backup, or a store is lost while
      stopped."
    SignIn: "The pair signs in under the current sign-in source."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T02:51:51.763Z
  config: tla/services/enterprise/OfOneRestart.cfg
  modelDigest: f1183fd9af9145be78b03a6d6e688e87a75f8474c077b36f35afccbd5584343b
  states: 1637
  held:
    - TypeOK
    - PersonStable
    - ViewsApply
    - FollowsPinnedEnterprise
    - ViewNeverGoesBack
    - SourceFollowsSettings
    - RefusesOnlyOnLoss
    - Witness
  broke: []
  unchecked: []
---
# Keep an enterprise of one's people across gateway restarts

Before E3 the embedded enterprise of one was in memory and founded again at
every start, with a fresh signing key. Once a person's principal is their
person id (E3), every conversation, share, issue and ledger row is keyed by
it, so the enterprise of one must keep its people, and its signing key must
stay the one the organization pinned. Its three stores can come back out of
step: one lost, or the record restored from an older copy.

## Start

```mermaid
stateDiagram-v2
    [*] --> Check: gateway starts
    Check --> Refused: record lacks a registry member, or is another enterprise than the pinned one, or older than the last view, or keyring gone while a key is pinned
    Check --> Found: record empty, nothing pinned, registry holds none of its people
    Check --> Align: record holds the enterprise of one
    Found --> Keys
    Align --> Keys: sign-in source set from the settings if it differs (a new revision)
    Keys --> Linked: key opened (made only when none is pinned); key and enterprise pinned if nothing is
```

A refused start names the store pair out of step and the recovery: restore
the matching copies, or reset the deployment's people (alpha: no migration).

## Rules

- `PersonStable`: under one issuer the pair is always the same person.
- `ViewsApply`: a running gateway pins the key its enterprise of one signs
  with.
- `FollowsPinnedEnterprise`: a running organization follows the enterprise
  it pinned.
- `ViewNeverGoesBack`: the organization never applies a view older than the
  last one it holds; a record restored from an older copy does not take it
  back.
- `SourceFollowsSettings`: a running enterprise of one signs people in under
  the deployment's issuer. Switching issuer gives every person new ids under
  the new one, as today's hashed ids do; switching back finds the old ones.
- `RefusesOnlyOnLoss`: the last start refused only if a store was lost or
  restored since the last start that ran, so a deployment whose stores are
  back in step runs again (a check that kept refusing after a re-pin breaks
  it).

## Bounded rule model

One pair, two issuers, three starts. The operator copies the record once,
while the gateway is stopped. Then at most one of: the record restored from
that copy (an empty copy is a lost store), the keyring lost, the link store
lost; or the record and the link store both in the same stop. Revisions stop
at 3.

Not modelled, and why:
- **Keyring rotation and rollback.** `OfOneRestart` models `Rotate` (the
  keyring rotates from `q1` to `q2` while running and the organization pins
  `q2`) and keyring rollback to `q1`. The start check in code is
  `PinnedKeys::reaches`, accepting the pinned key or one reachable through
  kept rotations and refusing any other key.
- **Record restored and link store lost together, after an admin removal.**
  No check can see the removal the copy lacks, so the person comes back
  Active. Accepted, and said in the refusal's recovery advice: restore the
  record and the link store from the same moment.
- **The registry.** It is not in the leader's store set and does not move
  with these three; the members check compares it with the record.

## Negative controls and witnesses

`scripts/state-docs/probes/of-one-restart.mjs`; each control breaks only its
rule, also checked one rule at a time, except that opening another
enterprise's record also takes the view back to that record's revision.

| Probe | Expected to break |
| --- | --- |
| Keep the enterprise of one in memory and found it again at each start | `RefusesOnlyOnLoss` |
| Open a record that lacks people the registry holds | `PersonStable` |
| Open a record of another enterprise than the pinned one | `FollowsPinnedEnterprise` |
| Open a record older than the view the organization applied | `ViewNeverGoesBack` |
| Make a new signing key while the organization pins the lost one | `ViewsApply` |
| Keep the sign-in source the enterprise of one was founded with | `SourceFollowsSettings` |

Witnesses: the gateway restarts; the pair is bound under both issuers; a
start refuses; the organization pins again after its link store was lost;
the gateway runs on a record restored from a copy; the gateway runs at its
last start after two losses.
