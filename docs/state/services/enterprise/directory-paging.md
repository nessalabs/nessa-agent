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
  during it held. A rename moves a person's key, so a page whose view holds a
  person changed after the cursor's view is refused and the search starts again.
  The cache applies only a newer view, so a sibling that hid never comes back
  from a view that arrived late."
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
    Rename: "An enterprise admin renames a person; the record is stamped with the
      new revision and the authority sends a new view."
    Deliver: "A view reaches the gateway, maybe late or out of order; the cache
      applies it only when its revision is higher."
    Start: "A member starts a search."
    Page: "The gateway answers one page after the cursor from the view it holds now,
      or refuses it when a held person changed after the cursor's revision."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-18T03:48:52.303Z
  config: tla/services/enterprise/DirectoryPaging.cfg
  modelDigest: 28d1f792e8a62ce200e971fb22822ad437e47498a949e154105111143a752dda
  states: 1281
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
The answer's `after` names the last row's sort key and the revision of the
view the page was read from; the next page asks with it, and the gateway
answers the rows strictly after that key in whatever view it holds at that
moment.

A name can change: an enterprise admin renames a person, and the authority
stamps the person's record with the revision of that change. A renamed
person's key moves, so a page read on from the old cursor could send them
twice (moved past the cursor) or never (moved before it). The gateway does
not know the old name, so it refuses the page with `directory_cursor_stale`
when the held view is older than the cursor's, or when a person the search
matches carries a record changed after the cursor's revision; the client
starts the search again.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Paging: search starts
    Paging --> Paging: page from the held view, after the cursor
    Paging --> Done: no row left after the cursor
    Paging --> Paging: a newer view applied between pages
    Paging --> Refused: a matching person changed after the cursor's view
    Refused --> Paging: search again
    Done --> Paging: search again
```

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
- **A key that can change needs a revision beside it.** Without the
  refusal, a person renamed past the cursor is sent twice. The cursor carries
  the revision it was read from and the person record carries the revision
  that last changed it, so the gateway can tell, without the old name, that
  a key may have moved.
- **Hiding is a new view, not a filter in the gateway.** The authority stops
  sending a Hidden sibling's people (except people the organization shares
  with); the directory needs no rule of its own for it, only the cache's
  "newer only".

## Bounded rule model

Three people (one of the caller's organization, two of a sibling, one of whom
the caller's organization shares with), two names, pages of one row, at most
two changes after the first view. The model refuses when any held person
changed; the gateway narrows that to people the query matches, since only
they can be sent. Views can be late or reordered. The model does not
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
| A page after a rename reads on from the old cursor | `NoDuplicate` |
| Witness: a search finishes across a view change | `Witness` |
| Witness: a search with the sibling Hidden finds the shared person | `Witness` |
| Witness: a page after a rename is refused | `Witness` |
| Witness: a search started again finishes after a rename | `Witness` |
