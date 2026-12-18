---
id: enterprise-of-one-restart
title: "Keep an enterprise of one's people across gateway restarts"
kind: statechart
status: proposed
parent: enterprise
summary: "A gateway's embedded enterprise of one keeps its record in its own
  SQL store, its signing keyring in the deployment secrets, and the
  organization's pinned keys and last view in the link store, all three in the
  leader's store set. A start founds only when the store is empty and the
  registry holds none of its people, opens the key it pinned, and refuses with
  a stated recovery when a store was lost, rather than minting new people or a
  key nobody pinned. The sign-in source follows the deployment's settings at
  each start."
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
    Start: "The gateway refuses if the store is empty while the registry holds its
      people, or the keyring is gone while a key is pinned; otherwise it opens or
      founds the enterprise of one, sets its sign-in source from the settings,
      opens or makes the key, and pins it if nothing is pinned."
    Stop: "The gateway stops."
    Configure: "The deployment's issuer changes while the gateway is stopped."
    Lose: "One store is lost while the gateway is stopped."
    SignIn: "The pair signs in under the current sign-in source."
---
# Keep an enterprise of one's people across gateway restarts

Before E3 the embedded enterprise of one was in memory and founded again at
every start, with a fresh signing key. Once a person's principal is their
person id (E3), every conversation, share, issue and ledger row is keyed by
it, so the enterprise of one must keep its people, and its signing key must
stay the one the organization pinned.

## Start

```mermaid
stateDiagram-v2
    [*] --> Check: gateway starts
    Check --> Refused: store empty but registry holds its people, or keyring gone but a key pinned
    Check --> Found: store empty, registry holds none
    Check --> Align: store holds the enterprise of one
    Found --> Keys
    Align --> Keys: sign-in source set from the settings if it differs
    Keys --> Linked: key opened (made only when none is pinned); pinned if nothing is
```

A refused start names the lost store and the recovery: restore it, or reset
the deployment's people (alpha: no migration).

## Rules

- `PersonStable`: under one issuer the pair is always the same person.
- `ViewsApply`: a running gateway pins the key its enterprise of one signs
  with.
- `SourceFollowsSettings`: a running enterprise of one signs people in under
  the deployment's issuer. Switching issuer gives every person new ids under
  the new one, as today's hashed ids do; switching back finds the old ones.
- `RefusesOnlyOnLoss`: a start refuses only after a store was lost.

## Bounded rule model

One pair, two issuers, three starts; each of the three stores can be lost
once while the gateway is stopped.

## Negative controls and witnesses

`scripts/state-docs/probes/of-one-restart.mjs`; each control breaks only its
rule, also checked one rule at a time.

| Probe | Expected to break |
| --- | --- |
| Keep the enterprise of one in memory and found it again at each start | `RefusesOnlyOnLoss` |
| Found a new enterprise of one over a lost store while the registry holds its people | `PersonStable` |
| Make a new signing key while the organization pins the lost one | `ViewsApply` |
| Keep the sign-in source the enterprise of one was founded with | `SourceFollowsSettings` |
