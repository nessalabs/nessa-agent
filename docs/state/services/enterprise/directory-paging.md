---
id: enterprise-directory-paging
title: "Search the enterprise directory a page at a time while views change"
kind: statechart
status: proposed
parent: enterprise
summary: "directory.search reads only the view the organization's gateway holds.
  Each page is read from one held view, in key order, and the next page starts
  strictly after the last key sent, so a search never repeats a person, never
  lists someone the held view does not hold, and finds everyone every view
  during it held. The cache applies only a newer view, so a sibling that hid
  never comes back from a view that arrived late."
sources:
  - docs/state/tla/services/enterprise/DirectoryPaging.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-directory.md
  - crates/nessa-enterprise/src/domain/directory.rs
  - crates/nessa-gateway/src/enterprise/directory.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/DirectoryPaging.tla
  config: tla/services/enterprise/DirectoryPaging.cfg
  steps:
    Hide: "The sibling organization turns Hidden or Listed again; the authority
      sends a new view."
    Move: "A person joins or leaves the sibling organization; the authority sends a
      new view."
    Deliver: "A view reaches the gateway, maybe late or out of order; the cache
      applies it only when its revision is higher."
    Start: "A member starts a search."
    Page: "The gateway answers one page from the view it holds now, after the
      cursor, and the cursor moves to the last key sent."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-18T04:46:35.754Z
  config: tla/services/enterprise/DirectoryPaging.cfg
  modelDigest: 45a31b351c20e546d7ef28963bcf29a33796e2c42b49baf2d9ac05bc04d435f2
  states: 208
  held:
    - TypeOK
    - NoDuplicate
    - OnlyHeldPeople
    - NeverBack
    - FoundEveryStablePerson
    - Witness
  broke: []
  unchecked: []
---
# Search the enterprise directory a page at a time while views change

The enterprise authority decides which people each organization's view holds
(`view_for`, [publication](org-publication.md)): the organization's own
members, members of Joined organizations that are Listed, and people the
organization already shares with. The gateway's view cache holds one view and
applies only a newer one ([the view](view.md)). `directory.search` is a read of
that held view and nothing else: the gateway keeps no directory of its own.

## One search

A search asks for pages of 32 people, sorted by name and then by person id.
The answer's `after` names the last row's sort key; the next page asks with
it, and the gateway answers the rows strictly after that key in whatever view
it holds at that moment.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Paging: search starts
    Paging --> Paging: page from the held view, after the cursor
    Paging --> Done: no row left after the cursor
    Paging --> Paging: a newer view applied between pages
    Done --> Paging: search again
```

The cursor also carries the revision of the view the search's first page
was read from; a rename moves a person's key, and how that is caught is
[its own model](directory-renames.md). Here keys never change.

A new view can arrive between two pages. A person the new view adds before
the cursor is not sent in this search, and a person it drops is not sent
again; a person every view during the search held is always found.

## Rules

- `NoDuplicate`: no person comes back on a later page of the same search.
- `OnlyHeldPeople`: a page lists only people the view held at that moment
  holds.
- `NeverBack`: the cache never goes back to an older view, so a hidden
  sibling's people never come back from a view that arrived late.
- `FoundEveryStablePerson`: a finished search found everyone every view held
  during it.

## What the model shows

- **A cursor that counts rows is wrong.** When a view drops someone before
  the cursor, counting skips the next person; when it adds someone, it sends
  a person twice. The cursor names the last key instead.
- **Hiding is a new view, not a filter in the gateway.** The authority stops
  sending a Hidden sibling's people (except people the organization shares
  with); the directory needs no rule of its own for it, only the cache's
  "newer only".

## Bounded rule model

Three people (one of the caller's organization, two of a sibling, one of whom
the caller's organization shares with), pages of one row, at most two changes
after the first view. Views can be late or reordered. The model does not
cover the query text, the view's age (a page is refused when the held view is
older than its maximum age, checked by test) or teams.

## Negative controls and witnesses

`scripts/state-docs/probes/directory-paging.mjs` turns off one guard at a
time.

| Probe | Expected to break |
| --- | --- |
| The cursor counts the rows already sent | `FoundEveryStablePerson` |
| The next page starts at the cursor's key, not after it | `NoDuplicate` |
| A page lists every person, not only the view's | `OnlyHeldPeople` |
| The cache applies a view that arrives late | `NeverBack` |
| Witness: a search finishes across a view change | `Witness` |
| Witness: a search with the sibling Hidden finds the shared person | `Witness` |
