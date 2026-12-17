---
id: gateway-provider-scopes
title: Follow an issue between a provider's scopes
kind: statechart
status: proposed
parent: gateway
summary: A registration with several scopes follows each on its own cursor. An
  item that moves between scopes keeps its Nessa issue; the scope it left is
  scanned again, and a removal or scan closes a mirror only where its link sits
  now.
sources:
  - docs/state/tla/services/gateway/ProviderMirrorScopes.tla
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderMirrorScopes.tla
  config: tla/services/gateway/ProviderMirrorScopes.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T12:51:06.251Z
  config: tla/services/gateway/ProviderMirrorScopes.cfg
  modelDigest: 93c628de8c3519c8d5b81e1b3663682cfdc178c6468bcff9d45bb6ea9ed9a47e
  states: 1922
  held:
    - TypeOK
    - CaughtUpMatchesUpstream
    - CursorNeverAhead
    - IdsAreStable
    - KnownKeepsItsId
    - ActiveAddressesUnique
    - RemovalOnlyFromEvidence
    - RevokedKeepsNothing
  broke: []
  unchecked: []
---
# Follow an issue between a provider's scopes

The built-in GitHub provider has one registration per project and one scope
per repository. GitHub lists only the issues a repository holds now: an issue
transferred away, or deleted, simply stops being listed, so the scope it left
never sends a removal. A page of one repository read before a transfer can
also commit after the other repository already put the same handle.

## Rules

1. **A put moves the link.** A put of a handle whose link sits in another
   scope moves the link there, keeping the Nessa issue, and in the same
   transaction raises the epoch of the scope it left and starts a full scan
   of it. That scope's page in flight is dropped at its commit. This holds for
   a local-only put too, which records where the item is without showing it.
2. **A removal is local to its scope.** A removal change, or a full scan that
   did not list a handle, closes the mirror only if its link sits in that
   scope.
3. **No evidence, a scan.** A provider that has no evidence of a deletion or
   a move out of a scope answers `cursorExpired` for that scope in time, and
   the scan finds it.

Without rule 1 a stale page leaves an issue shown in the wrong scope for good;
without rule 2 one scope's scan closes an issue that now lives in another;
without recording local-only puts, an item that moved and turned local-only
can be brought back by an older page of the scope it left.

## Model coverage

The [mirror page](provider-mirror-sync.md)'s model, copied word for word as
[ProviderMirrorScopes](../../tla/services/gateway/ProviderMirrorScopes.tla) because a page checks one
spec (`scripts/state-docs/model-copies.test.mjs` keeps the copy equal), with two scopes, two log entries and
removals with and without evidence. Upstream moves never log anything in the
scope they leave; the provider then owes that scope an expiry (`owed`).
