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

And per source: the **watermark**, a time every change before which has
been applied (the model's `cursor`), and the **scan** under way, if any.

## One read

A scan lists
`GET issues?state=all&sort=created&direction=asc&since=<watermark>`: the
issues changed since the watermark, the oldest created first. That order
never moves under the scan. An issue's creation time is fixed, one changed
meanwhile stays in the listing where it was, and a new one lands at its end.
So the scan's place is a plain count of the entries it has listed, pull
requests included, however many share one second. Its pages need not be one
size: a page too large to take is asked again at a smaller size that starts
at the same place.

The scan records when it began, set back five minutes for the clocks to
differ. Once it has listed everything, the watermark moves to that time,
never to the latest `updated_at` seen, so what changed while it read is
listed again next time. An issue that lost a race moves the watermark no
later than its own change. A run reads ten pages at most and the next one goes
on where it stopped, so the first sync of a large repository takes several
runs. A scan that would list more than 100,000 entries, as after a bulk import,
ends as `too_many_changes` and starts over.

One thing does move it: an entry before the place going away (a deleted or
transferred issue). Every later entry then moves one place back, so the next
page would begin past one never read, and an unchanged issue there would get
no mirror, since the sweep below reads only mirrors. So the scan keeps the
number of the entry it listed last. Right after each page it asks for the
entry just before that page's start. When that is not the one it listed
last, the scan starts over from the beginning of the same listing. What it
already took stands, and listing it again writes nothing for an unchanged
issue. A new entry landing before the place only moves later entries on, and
lists one twice, which changes nothing. Asked after the page, a deletion in
between shows; what it cannot see is a deletion before the page exactly
undone by a newly changed issue landing before the place between the page
and the check.

Each listed issue is one look at it, with its state at that moment:

- no mirror and open: open a mirror, in Todo with nobody on it;
- `seen` was open and it is closed now: close the mirror (Done, or Canceled
  for `not_planned`), unless Nessa already closed it;
- `seen` was closed and it is open now: reopen the mirror, unless it is
  already open;
- the title or text moved: take them. The text is cut to the description
  limit and ends with a link to the issue on GitHub. A person or agent
  cannot edit either (`issue_mirror_field`).

Then `seen` and `seenUpdatedAt` take what was listed. A look is compared with
what was taken, not with when: a look older than the one taken changes
nothing, but one from the same second may differ, since GitHub counts whole
seconds, and it is followed. An issue listed again and unchanged writes
nothing.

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

1. reads that one issue by its own link (`GET repositories/{id}/issues/{n}`),
   and follows what it finds as a listed look would be followed, so a change
   a scan missed is still taken;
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
