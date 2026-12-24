---
id: gateway-issue-lifecycle
title: Move an issue and change who works on it
kind: statechart
status: proposed
parent: gateway
summary: The issues store owns one issue's status and its open
  assignments; every agent write carries the version it read and is taken
  only while it is current and the writer is still on the issue.
sources:
  - docs/state/tla/services/gateway/IssueLifecycle.tla
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueLifecycle.tla
  config: tla/services/gateway/IssueLifecycle.cfg
---
# Move an issue and change who works on it

An issue is a durable piece of work in a project. Threads do the work. The
issues store (`nessa-issues`) is the one owner of an issue's status, its
version, and its open assignments: at most one **lead** and any number of
**helpers**. Whether a thread is running or waiting on the person is the
thread's own fact; the issue never copies it. Issue #1540 tracks the build.

## Status

```mermaid
stateDiagram-v2
    [*] --> Todo
    Todo --> Backlog: park
    Backlog --> Working: hand to a thread
    Todo --> Working: hand to a thread
    Working --> Review: lead submits
    Review --> Working: lead reworks
    Review --> Done: lead finishes
    Working --> Todo: person takes the lead back
    Review --> Todo: person takes the lead back
    Backlog --> Done: person closes
    Todo --> Done: person closes
    Working --> Done: person closes
    Review --> Done: person closes
    Backlog --> Canceled: person cancels
    Todo --> Canceled: person cancels
    Working --> Canceled: person cancels
    Review --> Canceled: person cancels
    Done --> Todo: reopen
    Canceled --> Todo: reopen
```

- Handing the lead to a thread from Todo or Backlog starts the work. Handing
  it on while Working or in Review keeps the status: the old lead's
  assignment ends and the new one opens. A helper handed the lead stops
  being a helper.
- Only the lead moves status. A helper posts updates and asks questions.
- Closing (Done or Canceled), by the person or by the lead finishing, ends
  every open assignment. Those threads keep running as threads; they are no
  longer on this issue, and their next write to it is refused.

## Every write carries a version

Each accepted change moves the issue's version on by one. A thread reads the
issue and writes based on the version it read. The store takes the write only
when that version is still current **and** the thread still holds an open
assignment. Otherwise it answers `revision_moved`, a code with nothing else on
it, and the thread reads the issue again before deciding anything.

That covers the late write: a lead that read the issue, was replaced, and
then submits; a helper whose issue was closed under it; a lead whose issue
was closed and reopened and handed back to it, whose earlier submit was
about a different round of work.

Every write, by a person or by a thread, goes through that one commit. A
person's write names the version too, so two windows open on the same issue
cannot undo each other: the second one is told `revision_moved`.

A write that is taken is never answered as a failure. Its answer is built
only from parts whose size is bounded, so it always fits one frame (see
[Write and read an issue's timeline](issue-timeline.md)).

A thread's reads go through Cedar too. Being on an issue is how the store
finds it, but Cedar decides whether the thread may read it, post to it, move
it or split it. Each decision, permit or deny, is stored with the issue, the
thread, its place and the version it was read at, before the read is
answered or the write is tried. If the decision cannot be stored, the thread
is told the store is unavailable and nothing is written.

## Split off a sub-issue

The lead may split part of its work into a sub-issue. The sub-issue opens in
Todo with nobody on it, in the parent's project, for the person to hand out.
The split names the parent's version the lead last read. The service first
reads the issue and asks Cedar whether this thread may split it. That answer
is only good for the moment it was given, so the store checks again in the
transaction that inserts the child: the parent's version is still the one
named, this thread still leads it, and it is still open. If any of those
moved, nothing is inserted and the answer is `revision_moved`.

```mermaid
sequenceDiagram
    participant Lead as Lead thread
    participant Service as Issues service
    participant Store as Issues store
    Lead->>Service: split issue at version v
    Service->>Store: read the parent
    Service->>Service: Cedar - may this lead split it
    Note over Service,Store: a hand-off, a close or an edit may land here
    Service->>Store: one transaction - parent at v, lead is this thread, open, insert child
    alt all three still hold
        Store-->>Service: child opened, split entry on the parent
        Service-->>Lead: the child
    else any one moved
        Store-->>Service: refused, nothing written
        Service-->>Lead: revision_moved - read again
    end
```

The parent's own fields do not change, so its version does not move, and a
person editing the parent at the same moment is not refused because of the
split. The parent's timeline gets one entry naming the child, written in the
same transaction, so the parent's change number moves (see
[Write and read an issue's timeline](issue-timeline.md)). The version the
split names must be the one the lead read, carried by the `split_issue`
call. A version the service takes from its own read just before the insert
says nothing about what the lead saw: a close, a reopen and a hand-back to
the same lead would let a split based on the earlier round of work land.

The version check alone would be enough, because every change to who works
on an issue moves its version on; the store also checks the lead and the
status so the refusal can say why. A split is allowed in a project that
takes its issues from GitHub: the child is a Nessa issue under a mirror. A
split under a parent already 8 levels deep is refused
`issue_parent_too_deep`.

## Other writes that must be one transaction

- **Opening with a lead.** An issue opened with a lead thread is inserted
  with its lead in one transaction. Opening it first and handing it over in a
  second write would let another write land in between, and the caller would
  be told `revision_moved` about an issue that was in fact opened.
- **Edit evidence.** An issue's `opened` entry carries the values it opened
  with, and every edit records what the field was and what it became:
  title, priority, description, labels and parent each get `from` and `to`.
  The `from` is the stored value the edit replaced, never a value the caller
  sends. The change is worked out from the issue at the version named and
  lands only while that version is current, so nothing can have changed the
  field in between. The timeline, replayed from `opened`, gives the fields
  as they stand.
- **A mirror's title and body are GitHub's.** A person or a thread cannot
  edit them (`issue_mirror_field`); only the tracker does, from GitHub's text
  cleaned on that path (see [the sync](issue-source-sync.md) and
  [Save a provider's issues as mirrors](provider-mirror-sync.md)).
- **Parent links stay a tree, at most 8 levels deep, in one projects.** The
  rules and why each check sits inside the store's transaction are in
  [Place an issue under another](issue-tree.md).

## Bounded rule model

The model follows one issue, two interchangeable threads, and the person,
up to four accepted changes. A split is two steps, the service's check and
then the store's insert, with any other write free to land between them; one
split is in flight at a time, and it carries the version the lead read. It
checks that the lead is never also a helper, that Working and Review always
have a lead, that a closed issue has nobody on it, and that no agent write
or split based on an old version or from a thread no longer leading was
ever taken. That last rule states the store's guard as a property, so only
a weaker guard can break it; the controls show each part of the guard is
needed. A run stops at the first such write. It leaves out comments
(append-only; the store writes a thread's post only while the thread is
still on the issue, checked in the same transaction), questions (owned by
the Decision record), the child issue itself, labels, priority and the
edit evidence, which rest on the version check above, and GitHub. Opening
with a lead is in no model: it is one transaction by construction, and its
test is the done criterion in the plan. Parent links and new top-level
issues in a tracked project are in [Place an issue under another](issue-tree.md).
It checks safety on a finite state space only, not the Rust code. The
negative controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs)
and [issues-core.mjs](../../../../scripts/state-docs/probes/issues-core.mjs).
