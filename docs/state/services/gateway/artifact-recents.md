---
id: gateway-artifact-recents
title: Order the Library by when each artifact was last opened or published
kind: statechart
status: implemented
parent: gateway
summary: artifact.opened writes the person's opened mark of an artifact in the
  listing file, from the gateway clock, only when it moves forward by the limit artifact.opened_mark_forward and
  only while the row is listed. artifact.library with sort recent walks rows by
  max(the row's recent_ms, the person's mark), newest first, seq breaking ties,
  with a cursor of that key and seq. A row's recent_ms and a mark only move
  forward, and a new head takes a new seq, so a row only moves toward the front;
  a walk never gives a row twice and gives every row that did not move.
sources:
  - crates/nessa-conversation/src/application/artifact_listing/mod.rs
  - crates/nessa-conversation/src/application/service/artifact_library.rs
  - crates/nessa-conversation/src/application/service/artifact_opened.rs
  - crates/nessa-gateway/src/product/artifact_library.rs
  - crates/nessa-gateway/src/product/artifact_opened.rs
  - crates/nessa-gateway/src/product/read_access.rs
  - crates/nessa-conversation/src/infrastructure/artifact_listing.rs
  - crates/nessa-conversation/src/infrastructure/artifact_listing.sql
sourceRevision: "d851e2c34223c5117743c8a531c9f1cd611649f0"
diagramLinks: {}
model:
  spec: tla/services/gateway/ArtifactRecents.tla
  config: tla/services/gateway/ArtifactRecents.cfg
modelCheck:
  sourceRevision: "544879f7e39425e48c30e266e64586f92fdf9edf"
  checker: tlc-1.7.4
  date: 2026-12-12T22:23:35.641Z
  config: tla/services/gateway/ArtifactRecents.cfg
  modelDigest: 40af4ccc220cf093736af29fd0cf458d3a194d764160370bd439c31c143984bb
  states: 1529
  held:
    - TypeOK
    - WalkNoRepeat
    - WalkMissesNone
  broke: []
  unchecked: []
---
# Order the Library by when each artifact was last opened or published

The Library's Recents tab (the desktop, phase 4) shows the artifacts a
person opened or that were published lately, the latest first. This page
covers the gateway side; the window's call of `artifact.opened` comes with
the desktop. The listing
([Index a catalogue's artifacts for the Library](artifact-index.md)) owns the
rows and who may read them; this page owns the person's opened marks and the
order and cursor of `artifact.library` with `sort: recent`.

```mermaid
stateDiagram-v2
    [*] --> Unmarked: row listed / place = recent_ms
    Unmarked --> Marked: artifact.opened, admitted and row listed / mark = now
    Marked --> Marked: artifact.opened past the forward limit / mark = now
    Marked --> Marked: artifact.opened sooner, or clock behind the mark / nothing written
    Unmarked --> Unmarked: new head / recent_ms = max(recent_ms, recorded_at), next seq
    Marked --> Marked: new head / recent_ms = max(recent_ms, recorded_at), next seq
    Unmarked --> [*]: row deleted
    Marked --> [*]: row deleted / its marks deleted with it
```

## Opened marks

`artifact.opened {conversationId, artifactId}` is for the person's own
window to call when it opens an artifact. The readers
`artifact.library` admits may call it: both ask `library_reader`
(`read_access.rs`), which owns that rule. The chat is admitted with Cedar
`ArtifactRead` for the person, the one authority on who reads a chat.

The mark is written in one listing transaction that checks the row is still
listed. A mark is `artifact_opened(person, conversation, artifact,
opened_at_ms)`, keyed by the person, beside the rows in the listing file. The
time is the gateway's wall clock, never the client's. It is written only when
there is none yet or it moves forward by at least the limit `artifact.opened_mark_forward`
([limits](../../../limits.md)), so opening an artifact again and again
writes once per that span at most, and a clock that
stepped back never moves a mark back. The answer says whether it was
written.

The share lives in another store, so a revoke can land between the admission
and the write. That mark is written but never shown; where marks are shown
and when they go is [artifact-index.md](artifact-index.md#opened-marks). A
new listing file drops every mark: they are a hint for the order, not a
record.

An unpublished artifact never comes back under its id
([artifact-index.md](artifact-index.md), `RemovedStaysRemoved`), so a row
the drain deleted never returns with a lower place to be given twice.

## The order

Each row has `recent_ms`, its place apart from marks. A new row takes its
head's `recorded_at`; a new head takes `max(recent_ms, recorded_at)`; an
unchanged head keeps it. So `recent_ms` only moves forward, also when the
gateway clock stepped back between two versions.

`artifact.library {sort: recent}` walks the rows by key `max(recent_ms, the
caller's mark)`, newest first, with `seq` breaking ties. The cursor is the
file's incarnation, the last row's key (`at`) and its `seq`; a page asked
with another incarnation's cursor is refused, as for `sort: newest`, and a
cursor without `at` (or one with `at` for `sort: newest`) is refused with
`invalid_request`. Each row says the caller's `openedAt` when there is one, and its key as
`recentAt`, so a client merging Recents pages from several gateways merges by
the key the gateway ordered by rather than working it out.
Admission, the filters, the bounds of a page and `whole` are the same as for
`sort: newest`.

A row's place `(key, seq)` only moves toward the front: its `recent_ms` and
the mark only move forward, and a new head takes a new, larger `seq`. So a
row a walk gave stays above the cursor and is not given again, and a row
that moved during the walk lands above the cursor and is seen on the next
page-1 fetch, as with `sort: newest`.

The price is a clock that steps forward: a mark or a head recorded on it
keeps its row at the front of Recents until the row is deleted or the file
is made again, because neither value moves back.

The store reads the order from two indexed parts merged in SQL: rows whose
own `recent_ms` is their key (no mark of the caller later than it), in
`(recent_ms, seq)` order; and the caller's marks later than their row's
`recent_ms`, in `(person, opened_at_ms)` order.

## Rules the model checks

The model follows one reader's Recents walk over two rows, one row a page,
with new heads and opens landing during it at any time, since each write
reads a wall clock that can step back. Admission, the drain, removal and the
file's incarnation are left to [artifact-index.md](artifact-index.md).

| Rule | Meaning |
|---|---|
| `WalkNoRepeat` | A walk never gives one row twice. |
| `WalkMissesNone` | A finished walk gave every row whose place did not move during it. |
| `TypeOK` | Every time stays in its bounds. |

Each negative control in
[artifact-recents.mjs](../../../../scripts/state-docs/probes/artifact-recents.mjs)
breaks a rule: a new head placed by its own `recorded_at` (a clock step back
moves the row behind the cursor); a mark written at every open (a clock step
back moves it back); a cursor of the key alone (rows tied on the key are
lost); and a cursor taken inclusive.

The model leaves out the forward limit's length (one time step stands for
it), other readers (each person's marks are their own and only order their
own walk), and the page size and bounds.

## Evidence

Rules LIBRARY-008 to LIBRARY-010 in
[artifact-library.md](../../../../design/features/gateway/artifact-library.md):
unit tests of the store's marks and recent walk and of the service, and the
eval story `library-recents-after-open` (an open moves an older artifact to
the front of Recents; after its share is revoked the reader sees neither the
row nor the mark).

## Further reading

- [Index a catalogue's artifacts for the Library](artifact-index.md): the
  listing, admission and the mark rules the index model checks.
