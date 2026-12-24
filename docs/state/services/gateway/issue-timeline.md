---
id: gateway-issue-timeline
title: Write and read an issue's timeline
kind: statechart
status: proposed
parent: gateway
summary: Every write gives one new number from its owner's change counter
  to each issue it changes, inside the store's one write transaction, so
  numbers follow the order writes land and no two items share one. A reader pages an issue's timeline, or a project's
  issues, newest first with a `before` cursor and follows new writes with an
  `after` cursor, and no item is missed or shown twice. Every cursor carries
  the store's incarnation, so a recreated store is never read as quiet.
sources:
  - docs/state/tla/services/gateway/IssueTimeline.tla
  - crates/nessa-issues/src/infrastructure/store.rs
  - crates/nessa-issues/src/infrastructure/issues.sql
  - crates/nessa-issues/src/application/service.rs
  - crates/nessa-gateway-work/src/issues/listing.rs
  - crates/nessa-gateway-work/src/issues/changes.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueTimeline.tla
  config: tla/services/gateway/IssueTimeline.cfg
---
# Write and read an issue's timeline

An issue's timeline is its comments and events, written once and never
changed. A busy issue has thousands of them, and a person opening it wants
the newest first. A project's list of issues has the same shape: newest
change first, and it keeps changing while someone reads it. Both are read
the same way, and both rest on one fact the issues store owns: **the order
writes land in**. Issue #1540 tracks the build.

## One number per changed item, in the order writes land

Each owner (an organization and a person or group in it) has one change counter, shared by all
their projects. A write that lands, whether it opens an issue, changes one,
or appends an entry, gives **one new number to each issue it changes**,
taken from the counter in the same transaction that writes it. A split
changes two issues, the parent (its timeline gets an entry) and the new
child, so it takes two numbers. A parent shows how many issues sit under it
and how many of those are done, so a write that moves a child in or out, or
into or out of done, changes the parent too and gives it a number; a child
canceled or edited in place leaves the parent alone. An issue carries the
number of its last change; timeline entries take numbers the same way and
keep them for good.

The store takes one write transaction at a time, so a number taken inside
the transaction is always higher than every number already committed. That
is the property everything below leans on. Two other ways break it:

- A number handed out before the transaction (a database sequence read up
  front, or a counter in memory) can be committed after a higher one, and a
  reader already past the higher one never sees it.
- One number shared by two issues makes a tie. A page cut by its size can
  end between them; the next page asks for numbers strictly below the
  cursor, and the other issue is skipped for good.

One counter per owner, not per project, keeps an owner-wide list in order:
numbers from two projects never collide and never land inside a window the
reader already read.

**Incarnation.** The store is minted with an incarnation id, and it gets a
new one whenever its numbers could start again (a recreated file, a restore,
a migration). Every cursor and every answer carries it. A cursor from
another incarnation is answered "start over"; the reader drops what it
holds and opens again. Without it, a reader holding `after = 5000` asks for
more than 5000 from a store that restarted at 1 and is told, wrongly, that
nothing changed.

## Reading newest first

```mermaid
stateDiagram-v2
    [*] --> Opened: read the newest page
    Opened --> Opened: older page before the cursor
    Opened --> Opened: what changed after the cursor
    Opened --> AllRead: no older page left
    AllRead --> AllRead: what changed after the cursor
```

- **The first read** returns the newest items, up to the page size and the
  answer's byte budget. It hands back two cursors: `before`, the oldest
  item it returned, and `after`, the store's newest number, read in the
  same read transaction. `more` says whether anything older exists.
- **An older page** asks for the newest items strictly below `before`. When
  the budget cuts the page short, it is cut at the old end, and the new
  `before` is the oldest item the page actually returned, never the oldest
  one it would have returned without the budget.
- **What changed since** asks for the oldest items strictly above `after`,
  cut at the new end, and moves `after` to the newest one it returned.
- `more` is worked out by asking the store whether anything older is left,
  never from whether the page came back full: a page the budget cut short
  is not full, and older items may still be there.

On the wire an issue's timeline cursor is the entry's id, which the store
turns back into its number; an id names the same entry in any incarnation.
The list's cursor is the number itself, with the incarnation.

An entry appended while the reader pages back gets a number above `after`,
so it shows up in "what changed since" and never in an older page. An issue
changed while the reader pages back the list moves above `after` too. It
leaves the older pages and comes back once, as it now stands.

```mermaid
sequenceDiagram
    participant Reader
    participant Store as Issues store
    participant Writer
    Reader->>Store: newest page
    Store-->>Reader: items 9 and 8, before 8, after 9, more
    Writer->>Store: split, takes 10 and 11 in its transaction
    Reader->>Store: older page before 8
    Store-->>Reader: items 7 and 6, before 6, more
    Reader->>Store: what changed after 9
    Store-->>Reader: items 10 and 11, after 11
```

## What a page carries

A gateway answer is one frame of at most 64 KiB. Long text is therefore cut
in a page: a comment's body, and the `from` and `to` of a description edit,
come as a short preview with the full size and a `cut` mark. The full text
is one more read by entry. A page always holds at least one item, because
the largest item, with its text cut, always fits next to the largest issue.
The budget only ever shortens a page; the cursors above make that safe.

## Bounded rule model

The model has three items, already numbered 1 to 3, two writers that each
change one or two items under the write lock, at most two new numbers in
all, and one reader whose page holds one or two items as the budget allows.
Pages are ordered by number with ties broken by a fixed order of the items,
as SQL's `ORDER BY ... LIMIT` does. The store may be recreated once while
the reader holds cursors; no write follows that in the run. Writers may
change a new item or stamp an old one again, so it covers the timeline,
where each item is written once, and the issue list, where an issue is
stamped again by each change. It checks that between its two cursors the
reader holds every item as it now stands, that nothing older than `before`
turns up once the reader is told there is no more, and that no item shows
up twice at the same number. It leaves out the byte sizes themselves (the
budget is a free choice of one or two), several readers, which do not
affect one another, and the issue fields. It checks safety on a finite
state space only, not the Rust code. The negative controls are in
[issues-core.mjs](../../../../scripts/state-docs/probes/issues-core.mjs).
