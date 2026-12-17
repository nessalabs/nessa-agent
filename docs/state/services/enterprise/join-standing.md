---
id: enterprise-join-standing
title: "Keep standing decisions when an organization joins"
kind: statechart
status: proposed
parent: enterprise
summary: "When an organization alone in its enterprise of one joins a served
  enterprise, the store reads each of its people's standing there at commit and
  refuses the join while the destination holds any of them less restricted, so a
  suspension or removal made after the acceptance is never undone."
sources:
  - docs/state/tla/services/enterprise/JoinStanding.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/JoinStanding.tla
  config: tla/services/enterprise/JoinStanding.cfg
  steps:
    SetOne: "An admin of the enterprise of one suspends, restores or removes a person."
    SetDest: "An enterprise admin of the destination suspends, restores or removes a
      person."
    Prepare: "The organization's admin signs an acceptance listing its people."
    Join: "The store commits the join unless a listed person is less restricted in
      the destination than in the enterprise of one at that moment."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:52:36.317Z
  config: tla/services/enterprise/JoinStanding.cfg
  modelDigest: 0ac1b590471c4f55bd58b792be3ca11e3b5431c42a0d7ca867d1ee4f0800c722
  states: 1147
  held:
    - TypeOK
    - JoinKeepsStanding
    - Witness
  broke: []
  unchecked: []
---
# Keep standing decisions when an organization joins

An organization alone in its enterprise of one can join a served enterprise
that already knows its people. Both enterprises keep a standing for each
person: Active, Suspended or Removed. When the organization joins, its
enterprise of one retires and the destination's standing is the only one
left.

The join must not undo a decision. If the organization suspended someone
after its admin signed the acceptance, and the destination holds that person
Active, joining would quietly restore them.

```mermaid
stateDiagram-v2
 [*] --> Alone
 Alone --> Accepted: the org admin signs an acceptance
 Accepted --> Accepted: either enterprise changes a standing
 Accepted --> Joined: no listed person is less restricted in the destination
 Accepted --> Accepted: refused, standing_relaxed
```

The store answers who holds the organization inside the join's own
transaction, and that answer carries each person's standing in the
enterprise of one. Order of restriction: Active, then Suspended, then
Removed. The join is refused with `standing_relaxed` while any listed person
ranks lower in the destination. An enterprise admin of the destination
suspends or removes them first, then the organization tries again.

## Rules

- `JoinKeepsStanding`: at the join, every person is at least as restricted in
  the destination as the enterprise of one held them.

## Who owns what

- Each enterprise's store owns its own standings.
- The destination's store owns the join decision, and reads the enterprise of
  one's standings at commit, not from the acceptance.

## What the model shows

- **The holder answer must carry standing.** With person ids only, a suspended
  person joins as Active.
- **Standing is compared at commit.** Compared as of the acceptance, a
  suspension made after the admin signed is undone.

## Bounded rule model

Two people, one enterprise of one and one destination. Identity matching,
invites and the acceptance's other checks are in the enterprise membership
model; they are not repeated here.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| The holder answer carries only person ids | `JoinKeepsStanding` |
| Standings are compared as of the acceptance | `JoinKeepsStanding` |
| Witness: an organization joins | `Witness` |
| Witness: a person suspended in the enterprise of one joins | `Witness` |
| Witness: a removed person joins, removed in the destination too | `Witness` |
| Witness: the destination is stricter than the enterprise of one | `Witness` |
