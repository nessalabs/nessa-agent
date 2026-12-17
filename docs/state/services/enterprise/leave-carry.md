---
id: enterprise-leave-carry
title: "Keep everyone an organization bound when it leaves"
kind: statechart
status: proposed
parent: enterprise
summary: "A finished leave makes the organization an enterprise of one that
  holds every person the organization bound in the enterprise and every member
  of the publication it had when it started leaving, and nobody else. The
  organization's link publishes before it asks to leave, so its own leave keeps
  all its members."
sources:
  - docs/state/tla/services/enterprise/OrgLeaveCarry.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/OrgLeaveCarry.tla
  config: tla/services/enterprise/OrgLeaveCarry.cfg
  steps:
    BindCommit: "A person signs in at the organization for the first time; the
      authority binds them and records that this organization carries them."
    BindAck: "The bind's answer reaches the organization, which adds the member."
    AddKnown: "An organization admin adds a person the enterprise already knows,
      picked from the directory, with no bind."
    Drop: "An organization admin ends a membership."
    Publish: "The organization publishes its membership while Joined."
    Leave: "The organization's admin leaves once its link has published its current
      membership; the store folds that publication into what the organization
      carries."
    Remove: "An enterprise admin removes the organization; the store folds the kept
      publication into what it carries."
    Finish: "The authority finishes the leave and makes the enterprise of one from
      exactly what the organization carries."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T10:15:25.956Z
  config: tla/services/enterprise/OrgLeaveCarry.cfg
  modelDigest: 16f5a39a3976d3b29829c30bcba3a911e9eb47ca29a7ff2c205230bf91826ed1
  states: 120
  held:
    - TypeOK
    - KeepsEveryoneBound
    - OwnLeaveKeepsMembers
    - KeepsLastPublication
    - KeepsNobodyElse
    - Witness
  broke: []
  unchecked: []
---
# Keep everyone an organization bound when it leaves

When an organization leaves an enterprise, or is removed, it becomes an
enterprise of one in the commit that finishes the leave. That enterprise of
one is the only writer of its people from then on. Anyone it does not hold
would get a new person id the next time they sign in, and a later rejoin
would then fail, because the enterprise resolves them to their old id.

The enterprise's store keeps, per organization, one set: the people it
carries. A bind by the organization adds the person, while Joined or
Leaving. A join sets it to the people the join listed. A leave or removal
adds every member of the publication the organization had at that moment. A
finished leave carries exactly that set.

```mermaid
stateDiagram-v2
 [*] --> Joined
 Joined --> Joined: bind, add, drop, publish
 Joined --> Leaving: the org publishes, then its admin leaves
 Joined --> Leaving: an enterprise admin removes it
 Leaving --> Leaving: bind
 Leaving --> Left: finished, carrying everyone bound or published
 Left --> [*]
```

A bind is two steps. The authority commits the person, and only later does
the organization hear the answer and add the member. A leave can finish in
between. That is why the store records the bind itself and does not wait for
the organization to publish the new member.

An organization admin can also add someone the enterprise already knows,
picked from the directory, without a bind. Only a publication tells the
enterprise about that member. So the organization's link publishes its
current membership before it asks to leave, and the leave folds that
publication in. A Leaving organization cannot publish: a removed
organization that cannot answer leaves behind the people it added from the
directory since its last publication, and never anyone it bound. Its link
publishes on every membership change, so that window is the time one
publication takes.

## Rules

- `KeepsEveryoneBound`: every person the organization bound in this
  enterprise is held by its new enterprise of one.
- `KeepsLastPublication`: from the moment it starts leaving, every member of
  the organization's kept publication is carried.
- `KeepsNobodyElse`: the new enterprise of one holds nobody else: only
  people the organization bound and members of the publication it had when
  it started leaving. A member dropped before that publication, or a person
  another organization bound, stays behind.
- `OwnLeaveKeepsMembers`: the organization's own leave carries everyone who
  was its member when it asked to leave, because its link published them
  first and the leave folded that publication in. The authority cannot check
  this; the organization's link (ENT-2b) holds it, and the model assumes it.

## Who owns what

- The enterprise's store owns the carried set, the kept publication and the
  organization's state. Only it finishes a leave.
- The organization's registry owns its members. It tells the enterprise
  about them only by publishing, which its link does before a leave.
- The new enterprise of one owns its copies of the carried person records
  from the finishing commit on.

## What the model shows

- **The store must remember binds.** Without it, a person bound while the
  organization was Leaving, whose answer had not arrived, is left behind.
- **The organization must publish before it leaves.** Without it, a member
  added from the directory since the last publication is left behind by the
  organization's own leave. The authority cannot check this; the
  organization's link holds it.
- **The leave must fold the publication in.** The finished leave reads only
  the carried set, so without the fold the published members are lost.
- **Only the leave folds a publication in.** If every publication added its
  members, a member dropped before the last publication would still be
  carried.
- **How it got here.** A first model let a publication after the leave
  replace the leave's membership. A second design carried a publication in
  the leave request, which let one request name two organizations. A third
  let a Leaving organization publish, so a removed organization could still
  widen what it receives after the enterprise admin removed it. Now the leave
  folds the kept publication in, and a Leaving organization cannot publish.
  A publication made while Joined can still list any person the enterprise
  holds, and that person is carried: checking publication members against
  the organization's binds is outside this model and this change.

## Bounded rule model

One organization in one enterprise, one person who can sign in for the first
time and one person the enterprise already knows. The join that sets the
carried set is checked by tests, not this model. The organization's view,
its shares and the other organizations are not modelled; the enterprise
membership model covers which enterprise holds the organization.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| The authority forgets which organization bound a person | `KeepsEveryoneBound` |
| The organization asks to leave with members it never published | `OwnLeaveKeepsMembers` |
| A leave does not fold the kept publication into what is carried | `KeepsLastPublication` |
| Every publication adds its members to what is carried | `KeepsNobodyElse` |
| Witness: a leave finishes | `Witness` |
| Witness: a bind is in flight while Leaving | `Witness` |
| Witness: a person added from the directory is carried | `Witness` |
| Witness: a removed organization leaves a directory-added member behind | `Witness` |
| Witness: a person who is no longer a member is carried | `Witness` |
