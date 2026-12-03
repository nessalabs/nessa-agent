---
id: gateway-issue-source-sync
title: Choose a project's issue source and run its syncs
kind: statechart
status: proposed
parent: gateway
summary: A new project's GitHub source is stored pending before its channel
  exists and armed after. One runner per project reads the repository,
  folding triggers into one more run. The issue store takes a run's writes
  and its "last synced" mark only while the source version is the one the
  run read, and keeps one mirror per outside issue.
sources:
  - docs/state/tla/services/gateway/IssueSourceSync.tla
  - crates/nessa-issues/src/application/service.rs
  - crates/nessa-issues/src/infrastructure/store.rs
  - crates/nessa-issues/src/infrastructure/issues.sql
  - crates/nessa-gateway/src/product/channel.rs
  - crates/nessa-gateway/src/product/issues.rs
  - crates/nessa-conversation/src/application/service/channels.rs
  - crates/nessa-gateway/src/github_relay/application/live_events.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueSourceSync.tla
  config: tla/services/gateway/IssueSourceSync.cfg
---
# Choose a project's issue source and run its syncs

A project takes its issues from Nessa, or from one GitHub repository, read
only. With GitHub, GitHub owns each issue's title, text and whether it is
open; Nessa owns the work on it. Nessa never writes to GitHub; every call is
a GET through the [GitHub reads](github-reads.md) broker. A **mirror** is
the Nessa issue that stands for one GitHub issue. How a mirror follows its
GitHub issue is [Follow a GitHub issue](issue-mirror-follow.md); how any
issue moves is [the issue lifecycle](issue-lifecycle.md). Issue #1540
tracks the build.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| A project's source, its state (pending or armed) and its **source version** | issue store (`project_sources`) | carry the version they read |
| Which Nessa issue mirrors an outside issue | issue store (unique index on repository id and number) | never decide from an earlier read |
| Whether a sync is running | the project's runner, in memory | ask the runner |
| When the last sync of this version finished, and how | issue store, written under the version fence | show it |

Every key is the owner (organization, owner kind and id) plus the project. Each
person's default channel is called `default`, so a project id alone is
never a key. Every `issue.*` call checks that the caller may use the
project, the same check as the channel.

The version moves on with every change of source, even back to an earlier
one. A to Nessa and back to A is a new setting that an old read knows
nothing about.

## Making a project with a GitHub source

New project sends the chosen source with `channel.create`. The channel's id
already follows from the request id, so the gateway knows it before the
channel exists.

```mermaid
stateDiagram-v2
    [*] --> Pending: source stored under the channel id
    Pending --> Armed: channel made
    Pending --> [*]: create refused, row removed
    [*] --> Armed: channel made, its row removed by a refused create
    Armed --> Armed: source changed in settings
```

While the row is **pending** the project does not exist yet. Nothing syncs
it, and `issue.create` treats it as a GitHub project. A refused create
removes the row; a sweep removes pending rows older than a day. Once the
channel is made, the row is **armed** and the first sync starts. If the
gateway stops between the two, the next `issue.readSource` or `issue.sync`
arms it once the channel shows. Two creates under one request share the
project id, so they take turns, from choosing the source to making the
channel, Nessa's own source included: the second then finds the first's
channel, answers it as a retry, and keeps the source that one chose. The
turn is the gateway's own, so beneath it each step still holds alone: a
refused create could remove or replace the shared row while the other is
making the channel. The one that made it arms the source it asked for in one
transaction, storing that one armed when no row is left or another is
pending; a removal only ever takes a pending row. The channel is therefore never listed without its source, and no sync
writes into a project that was never made.

## When a sync runs

A sync is only ever a wake-up. Whatever woke it, the runner reads GitHub
again and never applies what an event says.

- **The source is armed or set to a repository.**
- **The person opens the Issues layout** on a GitHub project, or presses
  **Sync now**. Both call `issue.sync`, which answers at once; the status
  line follows the sync through `issue.sourceChanged`.
- **A timer**, every 15 minutes per GitHub project, spread out. After a
  restart the first one comes within a few minutes, so a trigger lost in
  the restart is soon made up.
- **A live GitHub event**, when the person has turned on
  [live events](../../../design/github-connect.md) and an `issues` event
  for the repository lands. Live events are off by default, so they only
  make a sync sooner.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Waiting: a trigger
    Waiting --> Waiting: another trigger joins the same read
    Waiting --> Reading: read begins
    Reading --> Idle: not armed, Nessa, or GitHub refused
    Reading --> Applying: changes listed
    Applying --> Applying: a trigger asks for one more run
    Applying --> Waiting: done and one more run was asked for
    Applying --> Idle: done
```

Triggers fold together. Before a read begins, a new trigger is the same
read. Once it has begun, it may already have passed the change, so the
runner notes one more run. Ten triggers during a run make one more run.
There is one runner per owner and project, so a long read in one project
never holds up another, a person's new issue, or a change of source.

## What the store checks in each write

The runner only saves work. The store checks these in the same transaction
as the write:

- **Source fence.** Every write a run makes, and its "last synced" mark and
  outcome, name the source version the run read. Once it has moved on, the
  store takes none of them and the run ends. Comparing the repository name
  instead is not enough: after A, Nessa, A, an old run would mark the new
  setting synced although nobody read it.
- **One mirror per outside issue**, keyed by GitHub's numeric repository
  id and the issue number, so a renamed repository keeps its mirrors.
- **A person's link is a reference, never a mirror.** Only the sync makes
  mirror links. A person can link any GitHub issue from their issues; the
  sync never adopts such an issue, and nobody can unlink a mirror's own
  link (`issue_mirror_field`).
- **No top-level issue of Nessa's own in a GitHub project.** `issue.create`
  reads the source, pending included, in the insert's transaction. A
  split's child under a mirror is a Nessa issue and is allowed: its parent
  is the mirror. Issues a project had before it switched to GitHub stay.

```mermaid
sequenceDiagram
    participant P as Person
    participant R as Sync runner
    participant S as Issue store
    R->>S: read source A at version 4
    P->>S: set source to Nessa
    S-->>P: version 5
    P->>S: set source to A
    S-->>P: version 6 and wake the runner
    R->>S: open mirror of A1 at version 4
    S-->>R: refused, the source moved on
    R->>S: mark synced at version 4
    S-->>R: refused
    R->>S: read source A at version 6
```

## Changing the source

`issue.setSource` never waits for a sync. It moves the version on and
answers; a running sync finds its later writes refused. A new repository
starts unread. Mirrors of an old repository keep their links and are no
longer followed. Switching to Nessa stops syncing; switching back starts it.

## What the window shows

`issue.readSource` answers the source and its sync status. One calm line
under the project's name:

| State | Line |
| --- | --- |
| Pending | nothing; the project is not listed yet |
| A sync is running | Syncing with owner/repo |
| First sync still paging | Syncing with owner/repo, 300 read so far |
| Last one finished | Synced 3 minutes ago |
| No GitHub sign-in | Not connected to GitHub, with Connect |
| GitHub refused, or has no such repository for this sign-in | Can't read owner/repo, with Choose repository |
| GitHub did not answer, or rate limit | Last synced 2 hours ago, retrying |

A failed sync keeps the issues as they are and the last good time.

## Bounded rule model

The model follows one project from New project on: the pending row, the
channel being made or refused, arming, its runner, and repositories A and
B that each hold an issue numbered 1, with up to two of: a change of
source and a trigger, plus one top-level issue the person tries to open.
It checks that a project has one mirror per outside issue, that a run
writes a mirror of a repository only while the project takes its issues
from it, that "synced" for the current setting follows a read of it, that
no sync writes into a project that was never made, that a channel is never
listed without its source, that no top-level issue of Nessa's own is opened
in a GitHub project, and that the runner is never idle with a trigger
nobody read for. Each read lists the repository's issue; what it lists and
how a mirror follows it is the [follow model](issue-mirror-follow.md). One
owner and project stand for all, since keys never cross owners. It checks
safety on a finite state space only, not the Rust code. The negative
controls are in
[issues-source.mjs](../../../../scripts/state-docs/probes/issues-source.mjs).
