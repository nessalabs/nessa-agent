---
id: gateway-provider-scopes
title: Follow several scopes in one provider registration
kind: statechart
status: proposed
parent: gateway
summary: A registration can follow several scopes, each with its own cursor. An
  issue moved between scopes keeps its Nessa issue, the scope it left is scanned
  again, and a scope closes only the mirrors that are in it. GitHub's provider
  follows one scope per repository and finds deletions only by a full scan.
sources:
  - docs/state/tla/services/gateway/ProviderScopes.tla
  - crates/nessa-github-provider/src/domain/sync/cursor.rs
  - crates/nessa-github-provider/src/application/provider.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderScopes.tla
  config: tla/services/gateway/ProviderScopes.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T09:23:33.712Z
  config: tla/services/gateway/ProviderScopes.cfg
  modelDigest: c59f8fa931ec07f5d384fbd527227e80400240f47b0840fd5f4d89d4cdae7851
  states: 1177
  held:
    - CaughtUpMatchesUpstream
    - IdsAreStable
    - KnownKeepsItsId
    - OpenAddressesUnique
  broke: []
  unchecked: []
---
# Follow several scopes in one provider registration

The built-in GitHub provider has one registration per project, `github`, and
one scope per repository, `repository-<numeric id>` (#2283). Each scope syncs
on its own, with its own opaque cursor, as
[saved mirrors](provider-mirror-sync.md) describes for one scope. This page
adds what changes when there are several.

## What GitHub tells us

A repository's issue listing shows the issues in it now, oldest created
first, filtered by update time. An issue transferred to another repository,
or deleted, simply stops being listed: nothing in the old repository's
listing says it left. GitHub keeps an issue's node id across a transfer, so
the provider keeps the same handle and the new repository lists it as a put.

So the provider never sends a `remove`. It answers `cursorExpired` on its own
schedule (after a fixed number of change rounds), and the full scan that
follows is the evidence that an issue is gone.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| Which scope an issue is in | the latest committed put of its handle | never inferred from an older page |
| A scope's cursor | the issue store, per (registration, scope) | the provider reads it back, opaque |
| When a scope must be scanned again | the gateway, on a put that moved a handle out of it, or on `cursorExpired` | |
| When a scope's cursor expires | the provider | the gateway only reacts |

## A page across scopes

```mermaid
stateDiagram-v2
    [*] --> Scanning
    Scanning --> Following: final scan page committed
    Following --> Following: change page committed at the saved cursor
    Following --> Scanning: a put in another scope moved one of this scope's handles out
    Following --> Scanning: cursor expired
    Scanning --> Scanning: a put in another scope moved one of this scope's handles out (epoch bumped, page in flight dropped)
```

- **A put of a handle open in another scope** moves its mirror, keeping its
  Nessa issue, and starts a full scan of the scope it left. That scope's
  listing will never say the issue left, and a page of it read before the
  transfer can commit after the new scope's put: without the rescan, the
  issue would stay shown in the wrong repository once both scopes are caught
  up.
- **A full scan that did not list a handle**, or an explicit `remove`,
  closes the mirror only if its current address is in that scope. A scan of
  the old repository must not close an issue that now lives in the new one.
- A rescan bumps the scope's epoch, so a page of it already in flight is
  dropped when it lands, as any page from an old epoch is.

## Model coverage

The [model](../../tla/services/gateway/ProviderScopes.tla) serves upstream the
way GitHub does: each change moves an issue's update time forward, a change
page lists a scope's issues updated after the cursor as they are when read,
a full scan lists them all, and a transfer or deletion leaves no trace in the
old scope. Pages of both scopes can be in flight at once and land in any
order; a restart drops them. With two scopes, two handles and two addresses
per scope, it checks that once every scope is caught up each issue is shown
where it is (`CaughtUpMatchesUpstream`, except a deletion no full scan has
seen yet), that a handle keeps one id across moves, and that open addresses
stay unique. Cursor expiry, release and selection within one scope are
checked by the [saved mirrors](provider-mirror-sync.md) model, not again here.
The controls drop the rescan of the scope an issue left, and let a scan close
mirrors in other scopes; both break `CaughtUpMatchesUpstream`.
