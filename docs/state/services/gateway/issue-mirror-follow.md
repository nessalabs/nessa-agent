---
id: gateway-issue-mirror-follow
title: Follow a GitHub issue
kind: statechart
status: proposed
parent: gateway
summary: Each sync reads what changed in the repository since its cursor and
  moves a mirror only when GitHub itself changed since the sync last saw
  it, so Nessa's own close or reopen stands. A deleted issue closes its
  mirror only after its own read and a read of the repository both say so.
sources:
  - docs/state/tla/services/gateway/IssueMirrorFollow.tla
  - crates/nessa-issues/src/application/service.rs
  - crates/nessa-issues/src/infrastructure/issues.sql
  - crates/nessa-server/src/composition/issues.rs
  - crates/nessa-gateway/src/github/domain/repository.rs
  - crates/nessa-gateway/src/github/infrastructure/api.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueMirrorFollow.tla
  config: tla/services/gateway/IssueMirrorFollow.cfg
---
# Follow a GitHub issue

A project that takes its issues from a GitHub repository has one mirror per
GitHub issue ([source and syncs](issue-source-sync.md)). GitHub owns a
mirror's title, text and whether it is open. Nessa owns the work, and may
close a mirror itself: the lead finishes, or the person closes or reopens
it. Nessa never tells GitHub. So the sync must not answer "how do things
stand?" by forcing the mirror to match. It answers "what did GitHub change
since I last looked?" and does only that.

## What the store keeps per link

| Field | Meaning |
| --- | --- |
| repository id and number | the key; a rename does not change it |
| `seen` | open, closed or gone: GitHub's state when the sync last saw it |
| `seenUpdatedAt` | GitHub's `updated_at` then |

And per source: the **cursor**, the latest `updated_at` the sync has
applied.

## One read

`GET issues?state=all&sort=updated&direction=asc&since=<cursor>`, pull
requests skipped, though the cursor moves past them as it does past issues.
A typical run is one page. Each page is asked from where the cursor stands
then, not by its offset from where the run began: an issue changed between
two pages moves to the end of the listing and shifts every offset after it.
Only while the cursor cannot move does the next page go by offset: when a
full page sat wholly in the cursor's own second, or an issue lost a race. A
run that ends inside that second keeps its page, so the next run reads on past
them; one held by a race starts over from the cursor. A page too large to
take is read again as smaller pages that hold exactly the same entries. The
first sync starts from the beginning and pages on over several runs, saving the cursor as it
goes, with no cap on how many issues a repository has. Each listed issue is
one look at it, with its state at that moment:

- no mirror and open: open a mirror, in Todo with nobody on it;
- `seen` was open and it is closed now: close the mirror (Done, or Canceled
  for `not_planned`), unless Nessa already closed it;
- `seen` was closed and it is open now: reopen the mirror, unless it is
  already open;
- the title or text moved: take them. The text is cut to the description
  limit and ends with a link to the issue on GitHub. A person or agent
  cannot edit either (`issue_mirror_field`).

Then `seen` and `seenUpdatedAt` take what was listed, and the cursor moves
to the listed `updated_at`, never to now. `since` counts whole seconds, so
the next read asks from that same second and drops what it already
applied. An issue changed during the read has a later `updated_at` and is
listed again next time. Pages cannot miss one.

```mermaid
stateDiagram-v2
    [*] --> Open: GitHub issue opened, mirror made
    Open --> NessaClosed: lead finishes or person closes
    NessaClosed --> Open: person reopens
    NessaClosed --> NessaClosed: GitHub edits, sync takes title and text only
    Open --> Closed: GitHub closed it
    NessaClosed --> Closed: GitHub closed it
    Closed --> Open: GitHub reopened it
    Closed --> Open: person reopens
    Open --> Gone: deleted, confirmed
```

A lead that finishes moves the mirror to Done while the GitHub issue is
still open; the next sync leaves it. Only GitHub closing and reopening it
afterwards brings it back.

## Issues deleted on GitHub

A deleted issue is never listed again. Now and then the runner sweeps the
open mirrors whose link was not seen gone, a page at a time from a store
query, and for each:

1. reads that one issue by its own link (`GET repositories/{id}/issues/{n}`);
2. if that answers 404 or 410, reads the repository itself;
3. closes the mirror and marks the link gone only when the repository still
   reads.

A 404 may mean the issue is gone, or that the person took the repository
out of the app a moment ago. Without step 2, losing access would close
every mirror swept in that run. A link seen gone is not swept again, so a
mirror the person reopens after that stays open. An issue that answers
`closed` here is left to the read above, which follows only changes. A 301
(transferred) leaves the mirror as it is and counts as skipped.

## A renamed repository

The source stores GitHub's numeric repository id, and links use it. GitHub
answers 301 on the old name. The runner then reads `GET repositories/{id}`
and shows the new name; the source version does not move, and no mirror is
made twice.

## Bounded rule model

The model follows one GitHub issue and its mirror, with up to three of:
GitHub opening, closing, editing, deleting or renaming, the person losing
access to the repository, and Nessa closing or reopening the mirror. Runs
repeat freely, each step a step of its own: the read, applying it, the
sweep's read of the issue, its read of the repository, and the close. It
checks that there is one mirror whatever the repository is called, that
the sync never closes a mirror whose issue was open at its latest look and
stayed open, that it never undoes a close or reopen Nessa made unless
GitHub moved since, and that a cursor that has passed GitHub's latest
change has seen its state. It leaves out access coming back between the
sweep's two reads, in which case one open issue can be closed and comes
back with its next change, as well as answer sizes and the runner, which
the [source model](issue-source-sync.md) owns. It checks safety on a finite
state space only, not the Rust code. The negative controls are in
[issues-source.mjs](../../../../scripts/state-docs/probes/issues-source.mjs).
