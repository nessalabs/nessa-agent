---
id: enterprise-leave-carry
title: "Keep everyone an organization bound when it leaves"
kind: statechart
status: proposed
parent: enterprise
summary: "A finished leave makes the organization an enterprise of one that
  holds every person the organization bound in the enterprise, every member it
  published before the leave, and every member it handed over while Leaving.
  The organization publishes before it asks to leave, and a removed
  organization can still hand its membership over while Leaving."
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
      authority binds them and records that this organization bound them."
    BindAck: "The bind's answer reaches the organization, which adds the member."
    AddKnown: "An organization admin adds a person the enterprise already knows,
      picked from the directory, with no bind."
    Drop: "An organization admin ends a membership."
    Publish: "The organization publishes its membership, while Joined or Leaving."
    Leave: "The organization's admin leaves once its gateway has published its
      current membership; the store folds that publication into what the
      organization carries."
    Remove: "An enterprise admin removes the organization; the store folds the last
      publication into what it carries."
    Finish: "The authority finishes the leave and makes the enterprise of one from
      everything the organization carries."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T09:35:25.695Z
  config: tla/services/enterprise/OrgLeaveCarry.cfg
  modelDigest: ecef0bec40ab143cffadc1904a7ec2ef4bb5cdb2ee2b403fd700ce6c58dfb589
  states: 452
  held:
    - TypeOK
    - KeepsEveryoneBound
    - OwnLeaveKeepsMembers
    - HandedOverKept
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

The enterprise's store keeps, per organization, every person that
organization bound at a first sign-in. A finished leave carries all of them,
every member of the publication the organization had when it started
leaving, and every member it handed over while Leaving.

```mermaid
stateDiagram-v2
 [*] --> Joined
 Joined --> Joined: bind, add, drop, publish
 Joined --> Leaving: the org publishes, then its admin leaves
 Joined --> Leaving: an enterprise admin removes it
 Leaving --> Leaving: bind, publish
 Leaving --> Left: finished, carrying everyone bound or handed over
 Left --> [*]
```

A bind is two steps. The authority commits the person, and only later does
the organization hear the answer and add the member. A leave can finish in
between. That is why the store records the bind itself and does not wait for
the organization to publish the new member.

An organization admin can also add someone the enterprise already knows,
picked from the directory, without a bind. Only a publication tells the
enterprise about that member. So the organization's gateway publishes its
current membership before it asks to leave, the store folds the last
publication into what the organization carries at the leave or removal, and
a Leaving organization may still publish. A removed organization that cannot
answer leaves behind only the people it added that way since it last
published, and never anyone it bound. The same holds for a person added from
the directory while Leaving, after the organization's last publication: the
organization's gateway publishes on every membership change, so that window
is the time one publication takes.

## Rules

- `KeepsEveryoneBound`: every person the organization bound in this
  enterprise is held by its new enterprise of one.
- `OwnLeaveKeepsMembers`: the organization's own leave carries everyone who
  was its member when it asked to leave, because it published them first and
  the leave folded that publication in.
- `HandedOverKept`: every membership the organization publishes while
  Leaving is carried, even when a later publication no longer lists the
  person.

## Who owns what

- The enterprise's store owns who each organization bound, the kept
  publication and the organization's state. Only it finishes a leave.
- The organization's registry owns its members. It hands them to the
  enterprise only by publishing, with the leave or while Leaving.
- The new enterprise of one owns its copies of the carried person records
  from the finishing commit on.

## What the model shows

- **The store must remember binds.** Without it, a person bound while the
  organization was Leaving, whose answer had not arrived, is left behind.
- **The organization must publish before it leaves.** Without it, a member
  added from the directory since the last publication is left behind by the
  organization's own leave. The authority cannot check this; the
  organization's link holds it.
- **The leave must fold the publication in.** Without it, a publication made
  while Leaving that no longer lists someone takes them back.
- **A handover only adds.** If a later publication while Leaving replaced an
  earlier one, a person the organization handed over and then dropped would
  lose their record, though the organization may add them back before the
  leave finishes.
- **A first model** let a publication after the leave replace the leave's
  membership: a member dropped after the leave was then not carried. A
  second design carried a publication inside the leave request; review found
  that a request could then name two organizations. Now the leave folds the
  kept publication in, and the request carries none.

## Bounded rule model

One organization in one enterprise, one person who can sign in for the first
time and one person the enterprise already knows. A person added from the
directory while Leaving and not yet published when the leave finishes is
outside the rules: nothing told the enterprise about them. The organization's view,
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
| A leave does not fold the last publication into what is carried | `OwnLeaveKeepsMembers` |
| A later publication while Leaving takes back an earlier one | `HandedOverKept` |
| Witness: a leave finishes | `Witness` |
| Witness: a bind is in flight while Leaving | `Witness` |
| Witness: a person added from the directory is carried | `Witness` |
| Witness: a removed organization hands over its membership | `Witness` |
| Witness: a person who is no longer a member is carried | `Witness` |
