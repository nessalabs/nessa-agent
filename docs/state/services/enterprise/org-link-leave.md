---
id: enterprise-org-link-leave
title: "Publish an organization's members and leave without losing anyone"
kind: statechart
status: proposed
parent: enterprise
summary: "The organization's link binds every member its view does not list as
  its own, then publishes its members at the registry revision it read. An
  admin's leave holds the registry still from that read until the leave's
  answer, so the leave commits with everyone published or bound. While Leaving
  the link keeps binding new members, and the authority finishes a leave no
  sooner than the view's maximum age after it committed, so the new enterprise
  of one holds every member."
sources:
  - docs/state/tla/services/enterprise/OrgLinkLeave.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
  - crates/nessa-enterprise/src/link/application.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/OrgLinkLeave.tla
  config: tla/services/enterprise/OrgLinkLeave.cfg
  steps:
    Add: "An organization admin adds a member; the registry revision rises."
    Drop: "An organization admin ends a membership; the registry revision rises."
    StartPass: "The link reads the registry (an admin's leave also holds it still),
      sends a bind for every member its view does not list as its own, or
      publishes at once when there is none."
    Hear: "The link reads one answer, drops one for an older pass, and moves on:
      binds answered, publish; published, done or ask to leave; left or not
      joined, Leaving."
    GiveUp: "No answer came in time: the pass ends and lets the registry go."
    Deliver: "A late or reordered request reaches the store, which carries a bound
      person while Joined or Leaving, keeps a newer publication, and folds it in
      at the leave."
    Finish: "No sooner than the view's maximum age after the leave committed, the
      authority makes the enterprise of one from what the organization carries."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T17:59:34.085Z
  config: tla/services/enterprise/OrgLinkLeave.cfg
  modelDigest: 663db86a00021d26aef74c03991ca37d2b0de493b7d7717d9b0bad84ba623c40
  states: 647
  held:
    - TypeOK
    - AnsweredLeaveKeepsMembers
    - LeaveKeepsEveryMember
    - Witness
  broke: []
  unchecked: []
---
# Publish an organization's members and leave without losing anyone

The organization's registry owns who its members are. The enterprise owns who
each person is: their id, found from a sign-in binding. The organization's
**link** is the part of its gateway that tells the enterprise about its
members, and asks to leave.

## One pass

Each time the registry moves (and once at start), the link makes one pass:

1. It reads the registry: the members, their roles, the teams and the
   organization's rule, all at one registry revision.
2. For each member, it works out their binding from the enterprise's sign-in
   source (in the view) and the member's sign-in subject.
3. It binds every member its held view does not list as a member of this
   organization. A bind answers the person's id, minting one for a new
   person, and the authority adds the person to what this organization
   carries. A member the view already lists is found in the view.
4. It publishes the members, admins, teams and rule, numbered by the registry
   revision it read.

The link keeps no map of its own from a member to a person: the enterprise
record is the one owner of that, and the link reads it from its view or from
the bind's answer in the same pass. The registry revision is the publication
revision, so it rises with every change, survives a restart, and an older
publication that lands late is dropped by the store.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Binding: registry moved, members not listed as ours
    Idle --> Publishing: registry moved, every member listed
    Binding --> Publishing: every bind answered
    Publishing --> Idle: published (or older, dropped)
    Publishing --> Asking: published, and this is the admin's leave
    Asking --> Leaving: left
    Binding --> Idle: no answer in time
    Publishing --> Idle: no answer in time
    Asking --> Idle: no answer in time (the leave may still land)
    Publishing --> Leaving: not joined (the leave landed)
    Leaving --> Leaving: registry moved / bind the new members
    Leaving --> [*]: the authority finishes the leave
```

## The admin's leave

An admin's leave is a pass that holds the registry still (its fence) from the
read in step 1 until the leave's answer. Inside it the link binds, publishes,
waits for the publication to commit, and only then asks to leave. No member
can be added or dropped in that time, so the leave commits with every member
either published or bound, and the store carries them all.

If no answer comes in time, the pass lets the registry go. The leave may still
land later. The next pass learns it from a refused publication (`not joined`)
or from its refreshed view, whichever comes first: the link keeps no state of
its own for this, it reads the organization's state from the held view after
every write, so a restarted link knows it too. From then on the link only
binds: while Leaving, the store still takes a
bind and carries the person, and a Leaving organization cannot publish.

The authority finishes a leave no sooner than the view's maximum age after it
committed (contracts section 10). The link refreshes its view and makes a pass
well within that time, so by the finish it has bound every member it has. The
authority's wait is
[`NoFreshJoinedAtFinish`](authority-leave-finish.md#rules), the source of
this model's `FinishAfterMaxAge`.

## Rules

- `AnsweredLeaveKeepsMembers`: a leave the link heard back from inside its
  hold commits with every member published or bound, so it would carry them
  even if the authority finished it at once.
- `LeaveKeepsEveryMember`: the new enterprise of one holds everyone who is a
  member when the leave finishes.

## What the model shows

- **"Members when the leave committed" is the wrong projects.** A leave whose
  answer was lost can land after the link let the registry go. A member added
  and dropped in between was a member at the commit but is gone at the
  finish. What matters is who is a member when the enterprise of one is made.
- **An old leave can land inside a new hold.** If an admin asks again after a
  timeout, the first leave can commit while the second pass is still binding.
  That is a late leave, not the answered one, and the link handles it the
  same way: it learns it is Leaving and binds.
- **Publishing first is not enough on its own.** Without the hold, a member
  added between the publication and the leave is neither published nor
  bound when the leave commits.

## Bounded rule model

One person who can be added and dropped, at most two registry changes, two
requests and one answer in flight. A request or answer can be late or
reordered; the link gives up waiting at any moment, so a late answer stands
in for a lost one. The model replaces time by
its consequence: the authority finishes a leave only once the link has no
pass left to make and no bind in flight. It does not cover teams, roles or
the rule (they travel in the same publication), the view's signature and age
([the view](view.md)), what the store keeps per organization
([leave carry](leave-carry.md)) or the ordering of publications
([publication](org-publication.md)).

## Negative controls and witnesses

`scripts/state-docs/probes/org-link-leave.mjs` turns off one guard at a time.

| Probe | Expected to break |
| --- | --- |
| The link publishes members without binding them first | `LeaveKeepsEveryMember` |
| The leave is asked without a committed publication | `AnsweredLeaveKeepsMembers` |
| The registry may change during the admin's leave | `AnsweredLeaveKeepsMembers` |
| A Leaving link stops binding new members | `LeaveKeepsEveryMember` |
| The authority finishes the leave at once | `LeaveKeepsEveryMember` |
| Witness: a leave finishes | `Witness` |
| Witness: a leave finishes with a member | `Witness` |
| Witness: a member the last publication did not list is kept by a bind | `Witness` |
| Witness: a leave lands after its pass gave up | `Witness` |
| Witness: a bind is in flight while Leaving | `Witness` |
