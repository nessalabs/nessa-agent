---
id: gateway-provider-mirror-sync
title: Save a provider's issues as mirrors
kind: statechart
status: proposed
parent: gateway
summary: Each committed provider page writes its issues into the issue store as
  mirrors, one per provider handle, together with that scope's cursor and under
  its epoch fence. The board lists the saved mirrors after one scope check, so a
  list costs one provider call instead of two per card.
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
  date: 2026-12-17T08:57:54.746Z
  config: tla/services/gateway/ProviderMirrorSync.cfg
  modelDigest: d511430603a636cd847616a1a66a0ff82be276b05e0a67f420b2826c74f1a9ef
  states: 1352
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
| Which Nessa issue stands for a provider handle, and where the item was last put | issue store (`provider_links`, unique per project, registration and handle) | never mint from an earlier read |
| A scope's cursor, scan and epoch, and every mirror write of the page that moved them | issue store (`provider_scopes`), in one transaction under the source version and the scope's epoch | carry the epoch and cursor they read |
| The issue's shared fields (title, body, state, labels) | the provider, copied at commit | read the saved copy |
| Provider-specific extras (`native`) | the provider, saved as sent | only the provider's slot page reads them |
| Whether a scope is readable now | the provider, asked once per list and per sync | show the outcome |

## A scope

A registration has one or more scopes (GitHub: one per repository). Each
scope follows its own cursor, scans on its own and has its own epoch; the
[scopes page](provider-scopes.md) checks what happens when an item moves
between them.

```mermaid
stateDiagram-v2
    [*] --> Scanning: registration selected
    Following --> Scanning: cursorExpired, or a commit took a mirror out of this scope
    Scanning --> Following: final scan page committed (swap, close, cursor = scan's)
    Following --> Following: change page committed at the saved cursor
    Following --> Released: registration released
    Scanning --> Released: registration released
    Released --> Scanning: selected again
```

Every move into Scanning and every release raises the scope's epoch. A page
names the source version, the scope's epoch and the cursor it was read from.
The store applies a change page only while all three are still current and
the scope is not scanning, so a page is applied once, in order, and never
after a source change or a rescan. A restart loses pages in flight and keeps
the cursor, so the next sync reads them again.

## A change page

- **Put** of a known handle updates its link and mirror, wherever the link
  was. A moved issue keeps its Nessa issue.
- **Put** of a new shareable handle mints one Nessa issue.
- **Put** at an address another handle's open mirror holds closes that
  mirror, keeping its issue: the address is the new handle's now, so the old
  item left it. A handle at a reused address is a new issue.
- **Put** that is local-only records where the item is and shows nothing. It
  is counted in the sync's audit record and the cursor still advances. If the
  item already has a mirror, the mirror is withdrawn in the same commit; it
  keeps its id.
- **Put** whose content read answers `conflict` (the item changed since the
  page) still applies its identity and address and advances the cursor; the
  mirror keeps its last saved content, and a new item stays out of lists,
  until the later put the provider owes for the newer version. A read that
  answers `gone` (deleted or no longer readable) withdraws the mirror as a
  local-only put does. Neither holds the cursor, so one changing or vanishing
  item never stalls a scope.
- **Removal** closes a mirror only if its link sits in this scope.

## A full scan

Selecting a registration again, `cursorExpired`, or a commit that took a
mirror out of the scope starts a full scan from a null cursor. The provider
returns every item in the scope as it is now, each with its own
classification, and a cursor to resume from. The scan's pages go to staging;
existing mirrors keep serving unchanged. The final page's commit swaps
staging in at once: each scanned handle is applied as a put, each link that
sits in this scope and the scan did not list is closed, and the saved cursor
becomes the scan's. Because the swap is one transaction, two mirrors never
hold one address, and a mirror deleted while the registration was released
is closed rather than left behind.

## A list

The board asks the provider once whether the scope is still readable, then
serves the saved mirrors. A revoked answer serves nothing and records the
outcome, which also stops the next sync until access returns. Withdrawal of
a single item arrives as its removal or local-only put on the next page. This
list rule is checked by the [issue source sync](issue-source-sync.md) model,
not here.

## Model coverage

The [model](../../tla/services/gateway/ProviderMirrorSync.tla) logs every
upstream put and removal per scope, keeps a page in flight while anything
else happens, and lets a scope's cursor expire or the registration be
released and selected again at any point. This page checks it with one scope,
three log entries and one expiry or release; the [scopes page](provider-scopes.md)
checks the same model with two scopes. It checks that once caught up the open
mirrors equal upstream's shareable items (`CaughtUpMatchesUpstream`), that a
handle keeps one id (`IdsAreStable`), that open addresses are unique, and
that a mirror closes only on evidence (`RemovalOnlyFromEvidence`). A restart
is a page that never commits, which the model already allows.
Content is outside the model: a page's identity, address and classification
are what it applies, and a content read that fails as superseded or
gone is an applied put or a withdrawal.
