---
id: gateway-provider-mirror-sync
title: Save a provider's issues as mirrors
kind: statechart
status: proposed
parent: gateway
summary: Each committed provider page writes its issues into the issue store as
  mirrors, one per provider handle, together with the cursor and under the
  source version fence. The board lists the saved mirrors after one scope check,
  so a list costs one provider call instead of two per card.
sources:
  - docs/state/tla/services/gateway/ProviderMirrorSync.tla
  - crates/nessa-issues/src/application/provider.rs
  - crates/nessa-issues/src/infrastructure/sources.rs
  - crates/nessa-gateway/src/product/provider_board.rs
  - crates/nessa-gateway/src/providers/board.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderMirrorSync.tla
  config: tla/services/gateway/ProviderMirrorSync.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T05:52:26.076Z
  config: tla/services/gateway/ProviderMirrorSync.cfg
  modelDigest: d9feaa4ce0d250b5c2505dd57c60c7f4f994a2065a0cccffe3d70ab8ed2e92c9
  states: 643
  held:
    - TypeOK
    - SavedIsLogPrefix
    - CursorNeverAhead
    - IdsAreStable
    - KnownKeepsItsId
    - ActiveAddressesUnique
    - RemovalOnlyFromEvidence
    - ReplayEndsWithTheLog
  broke: []
  unchecked: []
---
# Save a provider's issues as mirrors

The first provider board ([issue source sync](issue-source-sync.md#provider-selection))
saved only handles and versions, at most 32, and read every card from the
provider twice on each list. A real tracker has hundreds of issues and a
request budget, so the board now saves shareable issues the way the GitHub
mirror does. Issue #2283 tracks the cutover this enables.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| Which Nessa issue stands for a provider handle | issue store (`provider_links`, unique per project, registration and handle) | never mint from an earlier read |
| The cursor, and every mirror write of the page that moved it | issue store, in one transaction under the source version | carry the version and cursor they read |
| The issue's shared fields (title, body, state, labels) | the provider, copied at commit | read the saved copy |
| Provider-specific extras (`native`) | the provider, saved as sent | the desktop renders them by provider kind |
| Whether the scope is readable now | the provider, asked once per list and per sync | show the outcome |

## A page

```mermaid
stateDiagram-v2
    [*] --> Fetched: changed page for the saved cursor
    Fetched --> Committed: version and cursor still current
    Fetched --> Dropped: version moved or cursor moved
    Fetched --> Dropped: restart
    Committed --> [*]
    Dropped --> [*]
```

A page names the source version and the cursor it was read from. The store
applies it only while both are still current, so a page is applied once, in
order, and never after a source change. A restart loses pages in flight and
keeps the cursor, so the next sync reads them again.

- **Put** of a known handle updates that mirror, whatever its address. A
  moved issue keeps its Nessa issue.
- **Put** of a new handle mints one Nessa issue. A handle at a reused address
  is a new issue.
- **Removal** only on an explicit removal change. A missing row, partial page
  or failed read removes nothing.

## A list

The board asks the provider once whether the scope is still readable, then
serves the saved mirrors. A revoked answer serves nothing and records the
outcome, which also stops the next sync until access returns. Withdrawal of
a single item arrives as its removal on the next page.

## Model coverage

The [model](../../tla/services/gateway/ProviderMirrorSync.tla) folds the
upstream change log and checks that the saved mirrors always equal the log up
to the cursor (`SavedIsLogPrefix`), that a handle keeps one id
(`IdsAreStable`), that active addresses are unique, that removal needs
evidence, and that a list is served only while the scope answered readable
for the current version.
