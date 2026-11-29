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
assignment. Otherwise it answers `issue_stale` with the issue as it stands,
and the thread reads again before deciding anything.

That covers the late write: a lead that read the issue, was replaced, and
then submits; a helper whose issue was closed under it; a lead whose issue
was closed and reopened and handed back to it, whose earlier submit was
about a different round of work.

## In a project that takes its issues from GitHub

A project's issues come from Nessa, or from one GitHub repository, read only.
Nessa never writes to GitHub. In a GitHub project Nessa opens no issue of its
own (`issue_project_external`); `issue.sync` reads the repository's open issues
and brings the project in step, as the tracker (`Actor::Tracker`):

- an open GitHub issue with no Nessa issue linked to it opens one, in Todo
  with nobody on it;
- a linked issue takes GitHub's title, and a closed one is reopened;
- a linked issue no longer open there is closed, which ends its assignments,
  only when the read held every open issue.

Each of those is a person move from the issue's current version, so it obeys
every rule above; one that loses a race with another write is skipped and the
next read tries again. One read runs at a time. Threads, assignments, comments
and Working and Review stay Nessa's.

## Bounded rule model

The model follows one issue, two interchangeable threads, and the person,
up to four accepted changes. It checks that the lead is never also a helper,
that Working and Review always have a lead, that a closed issue has nobody
on it, and that no agent write based on an old version or from a thread no
longer on the issue was ever taken. It leaves out comments (append-only,
never edited), questions (owned by the Decision record), sub-issues, labels
and priority, which are plain versioned fields, and GitHub. It checks safety
on a finite state space only, not the Rust code. The negative controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs).
