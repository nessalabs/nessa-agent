---
id: enterprise-authority-leave-finish
title: "Finish an organization's leave once no view still says it is joined"
kind: statechart
status: proposed
parent: enterprise
summary: "The Leave or RemoveOrg commit stores the due time in the record: a
  clock reading taken under the store's write row, plus the maximum age the
  committing replica runs with, plus a margin of four single-clock errors (2 ×
  CLOCK_SKEW_MS). A finish decides from its own clock against that stored time,
  refuses until its clock is past it, and commits under the lease's fence while
  the row is still Leaving. A view is stamped before its read and reads under
  the same write row, so no view signed late or read during the commit outlives
  the due time. A second Leave answers Unchanged."
sources:
  - docs/state/tla/services/enterprise/AuthorityLeaveFinish.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-enterprise/src/domain/change.rs
  - crates/nessa-enterprise/src/domain/record.rs
  - crates/nessa-enterprise/src/infrastructure/sql/mod.rs
  - crates/nessa-enterprise/src/infrastructure/memory.rs
  - crates/nessa-enterprise/src/application/leave_finish.rs
  - crates/nessa-server/src/composition/enterprise_command.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/AuthorityLeaveFinish.tla
  config: tla/services/enterprise/AuthorityLeaveFinish.cfg
  steps:
    Init: "The organization is Joined; R1 holds the lease."
    Tick: "True time moves on by one tick."
    ReadView: "A replica stamps a view from its clock, then reads the row Joined;
      the view is pending."
    SignView: "The replica that read the view signs it, leading or not, at any later
      time."
    HolderAccepts: "The holder takes the late-signed view while its clock finds it fresh."
    CommitLeave: "The leader takes the write row, reads its clock and commits
      Leaving with the due time from that reading and its maximum age."
    RepeatLeave: "A second leave while Leaving writes the due time again."
    Lead: "A replica takes the lease and the fence rises to its epoch."
    Crash: "The leader crashes and loses its wake, its pending read, a resend and
      the lease."
    Rebuild: "The replica's new term reads the Leaving row back from the store."
    Finish: "On a wake the replica reads the row Leaving, its clock is past the due
      time, and it commits Left under the epoch it holds."
    Retry: "The replica lost the finish's answer and sends the same commit again."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T23:48:45.231Z
  config: tla/services/enterprise/AuthorityLeaveFinish.cfg
  modelDigest: c62610c3e7520b97038bb8574752c91383323511e554c36fd5f77ee589f5e501
  states: 1175
  held:
    - TypeOK
    - NoFreshJoinedAtFinish
    - FinishedOnce
    - DeposedNeverFinishes
    - RepeatLeaveChangesNothing
    - Witness
  broke: []
  unchecked: []
---
# Finish an organization's leave once no view still says it is joined

When an organization leaves an enterprise, the authority first marks it
Leaving and later finishes the leave, which makes the organization its own
enterprise of one. Until the finish, a view the authority signed earlier can
still tell a holder that the organization is Joined. The finish must wait
until every such view has stopped being fresh.

This page owns that wait: the due time the record keeps, the check the finish
makes against it, and what a crash, a new leader or a late signature does to
it. What the link does while the organization is Leaving belongs to
[Publish an organization's members and leave without losing anyone](org-link-leave.md),
which assumes this page's `NoFreshJoinedAtFinish`. How a holder orders and
ages views belongs to [the view](view.md). The store's fence belongs to
[the store write](authority-store-write.md).

## Who owns what

- **The org row in the store** owns the due time. The Leave or RemoveOrg
  commit writes it, a restart or a new leader reads it back, and it is
  cleared at Left. No replica keeps its own copy of it.
- **Each replica** owns its clock, its configured maximum age, its wake and
  its pending reads. A wake only says "look at this row again"; it is not a
  check.
- **The store's fence** decides which replica's finish can commit.

## The leave

```mermaid
stateDiagram-v2
    [*] --> Joined
    Joined --> Leaving: Leave or RemoveOrg / store due time
    Leaving --> Leaving: Leave or RemoveOrg again / Unchanged, nothing written
    Leaving --> Leaving: finish before the due time / refused
    Leaving --> Left: finish, clock past the due time, epoch holds, row still Leaving
    Left --> [*]
```

### The due time

The commit stores the due time as a clock reading, plus the maximum age the
committing replica runs with, plus a margin. The reading is taken inside the
commit's transaction, after the store's write row is held, never when the
leave was asked: a request can wait across reads, retries and the queue for
the write row while other replicas still read and sign Joined views. A view
read takes the same write row, so a view either read before the reading was
taken or sees Leaving. A finish reads it from the
record and compares it with the finishing replica's clock. It never works the
time out again from its own maximum age, so a restart or a new leader with a
different setting cannot move it.

The margin comes from four clock errors. Say every clock is within S of true
time. A view is stamped before its read, and the read comes before the commit,
so its stamp is at most S past the commit in true time. A holder whose clock
runs S slow still finds it fresh until S past its stamp plus its maximum age.
The commit's own clock can be S slow, and the finisher's S fast. Adding those
up, the finish can come four S sooner than the plain sum says, so the margin
is 4S (twice the skew allowed between two clocks).

That only holds when the finish waits until its clock is past the due time.
Freshness counts the last moment as fresh (`now - issued <= max age`), so a
finish allowed at exactly the due time can meet a view in its last fresh
moment. The model finishes only once the clock is past the due time.

### Repeat leave

A second Leave or RemoveOrg while the row is Leaving answers `Unchanged`. It
writes nothing: not the revision, not the due time.

### A view signed late

Signing a view takes no lease, so a replica that lost the lease can still
sign a view it read before the leave, at any later time. That is safe because
the view's stamp was taken before its read: however late it is signed, it
stops being fresh by its stamp plus its maximum age, which the margin covers.
A check of the lease before signing would not help: a pause between the check
and the signature lets the old view out anyway.

### Changing the maximum age

The due time covers views issued under the committing replica's maximum age.
A replica running with a larger one could issue a view that outlives it. So
every replica that serves views must run with a maximum age no larger than
the one the leave commits under. In practice: change the setting only with
serve stopped on every replica for at least the old maximum age.

## Rules

- `NoFreshJoinedAtFinish`: when a finish commits, no view that shows the
  organization Joined, signed or still pending, can be fresh for any holder
  clock.
- `FinishedOnce`: the row becomes Left once, so one enterprise of one is made.
- `DeposedNeverFinishes`: a replica without the lease finishes nothing.
- `RepeatLeaveChangesNothing`: a second Leave writes nothing: no new
  revision and no new due time. This is a design choice (a repeat leave is
  idempotent), not a safety need: a repeat leave runs on the replica with the
  larger maximum age, so a second stamp could only move the due time later.

`FinishesWhileLed` (a replica that keeps the lease while the row is Leaving
finishes it, given fair ticks and a fair wake) is stated in the model as a
progress property. The finite run does not check it: time is bounded there.

## What the model shows

- **What must have expired is the last Joined view.** Comparing the finish
  with the commit time misses a view read just before the commit and signed
  long after it.
- **The margin is 4S, and the finish waits until its clock is past the due
  time.** With 2S, a fast reader, a slow committer and a fast finisher meet a
  view still fresh. With 4S and a finish allowed at the due time itself, the
  same clocks meet a view in its last fresh moment.
- **The due time counts from a reading under the write row.** Counted from
  the time the leave was asked, a request that waits before it commits gives
  a due time that a view read in that wait outlives. Counted from a reading
  under the write row while views do not take that row, a view read between
  the reading and the commit outlives it the same way.
- **The stamp is taken before the read.** Stamped at signing, a view a
  replica read before the leave and signs after it is fresh long after the
  due time.
- **The record keeps the due time.** A finisher that works it out from its
  own smaller maximum age finishes while a view issued under the larger one
  is fresh.
- **The finish checks the due time itself.** A wake can come early, from a
  clock step or an old term; trusting it finishes while a view is fresh.
- **The finish commits under the fence and only from Leaving.** Without the
  fence a replica without the lease finishes; without the Leaving check, a
  finish whose answer was lost and is sent again commits a second time.
- **The fleet's maximum age is bounded by the commit's.** If the replica with
  the smaller maximum age commits while the other served a view under the
  larger, the view outlives the due time.

## Bounded rule model

Two replicas, one holder, one organization. Clock readings are within one
tick (S) of true time and free inside that band. Under the write row the
leave's clock reading and its commit are one step: every step a rule reads (a
view read, another leave, a finish) waits for that row. The control lets
Joined views be read after the reading the due time counts from (a due time
counted from the asked time, or views that skip the row, both do that); the model
runs that as a commit whose reading is up to one tick older than any clock
reads now, after a read in the leave's tick, and one tick is already enough to
break the margin. R1 runs with a maximum age
of two ticks, R2 with one, so two settings are in force at once; R1 starts
with the lease. The fence can rise once.
Only the leader's crash is a step. The model follows one Joined view, read
before the leave in the leave's own tick: an earlier read only stamps older.
Times are kept relative to now and stop moving once no clock can tell them
apart. Views that show the organization Leaving or Left are not followed:
they cannot break these rules. The wake can come at any time. A finish reads, decides and commits in one
step; its answer can be lost, and the replica then sends the same commit
again. The revision is not modeled; a repeat leave's write is. What the
holder keeps, view order and signatures are [the view](view.md)'s; the store
write and its fence are [the store write](authority-store-write.md)'s.

## Negative controls and witnesses

`scripts/state-docs/probes/authority-leave-finish.mjs` turns off one guard at
a time.

| Probe | Expected to break |
| --- | --- |
| Finish on the wake without checking the due time | `NoFreshJoinedAtFinish` |
| Use a margin of 2S, one pairwise skew | `NoFreshJoinedAtFinish` |
| Finish at the due time itself instead of strictly after it | `NoFreshJoinedAtFinish` |
| Let a Joined view be read after the due-time reading (counted from the asked time, or views that skip the write row) | `NoFreshJoinedAtFinish` |
| Stamp a view when it is signed instead of before its read | `NoFreshJoinedAtFinish` |
| Derive the due time from the finishing replica's maximum age | `NoFreshJoinedAtFinish` |
| Let a replica without the lease finish | `DeposedNeverFinishes` |
| Stamp the due time again on a repeat leave | `RepeatLeaveChangesNothing` |
| Commit a resent finish without checking the row is still Leaving | `FinishedOnce` |
| Commit the leave under the smaller maximum age while the larger serves | `NoFreshJoinedAtFinish` |
| Witness: a replica finishes after a crash and a rebuild | `Witness` |
| Witness: the second leader finishes | `Witness` |
| Witness: a view read before the leave, signed late by a replica without the lease, is taken by the holder | `Witness` |
