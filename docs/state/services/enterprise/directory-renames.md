---
id: enterprise-directory-renames
title: "Search the enterprise directory while people are renamed"
kind: statechart
status: proposed
parent: enterprise
summary: "A rename moves a person's place in enterprise.searchPeople's order, and the
  gateway cannot know the old name. Every cursor of one search keeps the
  revision of the view its first page was read from, and a later page is refused
  when the held view is older than that or holds a matching person whose record
  changed after it, so a search never repeats a person and finds everyone who
  stayed in view."
sources:
  - docs/state/tla/services/enterprise/DirectoryRenames.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-directory.md
  - crates/nessa-enterprise/src/domain/directory.rs
  - crates/nessa-enterprise/src/domain/change.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/DirectoryRenames.tla
  config: tla/services/enterprise/DirectoryRenames.cfg
  steps:
    Hide: "The sibling organization turns Hidden or Listed again during a search."
    Rename: "An enterprise admin renames one of the sibling's people, stamping the
      record with the new revision."
    Start: "A member starts a search, or starts again after a refusal."
    Page: "The gateway answers one page after the cursor, or refuses it when a held
      person changed after the search's revision."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-18T04:46:36.834Z
  config: tla/services/enterprise/DirectoryRenames.cfg
  modelDigest: d50d5e7b62b9c6c69a041d75286ad81336e8717b08bcbbbebfa2bf71b483c467
  states: 1633
  held:
    - TypeOK
    - NoDuplicate
    - FoundEveryStablePerson
    - Witness
  broke: []
  unchecked: []
---
# Search the enterprise directory while people are renamed

`enterprise.searchPeople` sorts people by name and then person id, and each page
starts strictly after the last key sent ([paging](directory-paging.md)). An
enterprise admin can rename a person, which moves their key: a person moved
past the cursor would be sent twice, and one moved before it would never be
sent. The gateway holds only the current view, so it cannot see the old name.

The authority stamps a person's record with the revision of the change that
last touched it (bind, rename, suspend, restore, remove). Hiding and listing
an organization again changes which people a view holds, not their stamps.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Paging: search starts
    Paging --> Paging: page after the cursor; the cursor keeps the search's revision
    Paging --> Refused: a matching person changed after the search's revision
    Paging --> Done: no row left after the cursor
    Refused --> Paging: search again
```

## Rules

- `NoDuplicate`: no person comes back on a later page of the same search,
  whatever names they had on each page.
- `FoundEveryStablePerson`: a finished search found everyone every view held
  during it.

## What the model shows

- **Refusing is what keeps everyone found.** Reading on after a rename can
  skip the renamed person, who moved before the cursor.
- **The revision belongs to the search, not the pages.** If each cursor
  carried its own page's revision, a person renamed while their organization
  was Hidden would come back, after it is Listed again, with a stamp older
  than the cursor's, and be sent a second time.

## Bounded rule model

Three people (one of the caller's organization, two of a sibling, one of whom
the caller's organization shares with), three names, pages of one row, at
most three changes during a search. Views apply as soon as they are made
(late views are [paging](directory-paging.md)'s subject). The model refuses
on any held person; the gateway narrows that to people the query matches,
since only they can be sent.

## Negative controls and witnesses

`scripts/state-docs/probes/directory-renames.mjs` turns off one guard at a
time.

| Probe | Expected to break |
| --- | --- |
| A page after a rename reads on from the cursor | `FoundEveryStablePerson` |
| Each cursor carries the revision of its own page's view | `NoDuplicate` |
| Witness: a page after a rename is refused | `Witness` |
| Witness: a search started again finishes after a rename | `Witness` |
