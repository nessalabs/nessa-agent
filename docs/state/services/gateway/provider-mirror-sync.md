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
  date: 2026-12-17T06:29:14.396Z
  config: tla/services/gateway/ProviderMirrorSync.cfg
  modelDigest: 6ed5e2d325b8427a9426e0ba1ea01a84cb871ccec1e7b30cbe5eb5c9ca721a97
  states: 1744
  held:
    - TypeOK
    - CaughtUpMatchesUpstream
    - CursorNeverAhead
    - IdsAreStable
    - KnownKeepsItsId
    - ActiveAddressesUnique
    - RemovalOnlyFromEvidence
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
    [*] --> Following
    Following --> Scanning: cursor expired, or the registration selected again
    Scanning --> Following: final scan page committed (swap, retire, cursor = scan's)
    Following --> Following: change page committed at the saved cursor
    Following --> Released: registration released
    Scanning --> Released: registration released
    Released --> Scanning: selected again
```

A page names the source version and the cursor it was read from. The store
applies a change page only while both are still current and no full scan is
running, so a page is applied once, in order, and never after a source change.
A restart loses pages in flight and keeps the cursor, so the next sync reads
them again.

- **Put** of a known handle updates that mirror, whatever its address. A
  moved issue keeps its Nessa issue.
- **Put** of a new handle mints one Nessa issue. A handle at a reused address
  is a new issue.
- **Put** that is local-only is skipped and counted in the sync's audit
  record. The cursor still advances. If the item already has a mirror, the
  mirror is withdrawn in the same commit, as a removal is; it keeps its id.
  The model's removal stands for both.
- **Put** whose content read answers `conflict` (the item changed since the
  page) still applies its identity and address from the page and advances the
  cursor; the mirror keeps its last saved content, and a new item stays out of
  lists, until the later put the provider owes for the newer version. A read
  that answers `revoked` (deleted or no longer readable) withdraws the mirror
  as a local-only put does. Neither outcome holds the cursor, so one changing
  or vanishing item never stalls a scope.
- **Removal** on an explicit removal change, or at the end of a full scan.

## A full scan

Selecting a registration again, or `cursorExpired`, starts a full scan from a
null cursor. The provider returns the scope as it is now, not its history,
and a cursor to resume from. The scan's pages go to staging; existing mirrors
keep serving unchanged. The final page's commit swaps staging in at once: each
scanned handle updates or mints its mirror, each saved mirror the scan did not
put is closed, and the saved cursor becomes the scan's. Because the swap is one
transaction, two mirrors never hold one address, and a mirror deleted while
the registration was released is closed rather than left behind.

## A list

The board asks the provider once whether the scope is still readable, then
serves the saved mirrors. A revoked answer serves nothing and records the
outcome, which also stops the next sync until access returns. Withdrawal of
a single item arrives as its removal on the next page. This list rule is
checked by the [issue source sync](issue-source-sync.md) model, not here.

## Model coverage

The [model](../../tla/services/gateway/ProviderMirrorSync.tla) logs every
upstream put and removal, lets a change page and a full scan be in flight at
once, and lets the cursor expire or the registration be released and selected
again at any point. It checks that once caught up the saved mirrors equal
upstream (`CaughtUpMatchesUpstream`), that a handle keeps one id
(`IdsAreStable`), that active addresses are unique, and that a closed mirror
has a logged removal behind it (`RemovalOnlyFromEvidence`). Each scan is one
staged swap, which is what the store does with its pages. Content and
classification are outside the model: a page's identity and address are what
it applies, and a content read that fails as superseded or revoked changes
neither, so the model covers those outcomes as ordinary applied puts or
removals.
