---
id: gateway-provider-cutover
title: Switch GitHub sources to the provider, keeping issue ids
kind: statechart
status: proposed
parent: gateway
summary: One transaction turns a project's legacy GitHub mirrors into pending
  adoptions at their repository and number and starts a full scan of every
  scope. The first put at a pending address takes that issue's id; a scope's
  scan closes only its own unclaimed adoptions. A GitHub transfer keeps the
  provider's first handle, so the issue keeps its id across repositories.
sources:
  - docs/state/tla/services/gateway/ProviderCutover.tla
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderCutover.tla
  config: tla/services/gateway/ProviderCutover.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T21:29:18.783Z
  config: tla/services/gateway/ProviderCutover.cfg
  modelDigest: 8dd83deceddd35802bd23da6851f024626932d6f132483b22991d014a1b2d4ee
  states: 258
  held:
    - TypeOK
    - AdoptOnlyOwn
    - IdsKeptAcrossMoves
    - LegacyIdsKept
    - ClosedOnlyOnEvidence
    - OneMirrorPerIssue
    - CaughtUpMatchesGithub
  broke: []
  unchecked: []
---
# Switch GitHub sources to the provider, keeping issue ids

Before the switch a GitHub project kept legacy mirrors that name their
GitHub issue by repository id and number. After it, the built-in GitHub
provider (registration `github`, scope `repository-<id>`) names each item by
a handle. The gateway never holds a GitHub token for issues, so it cannot
look handles up itself; it lets the provider's first full scan say which
handle is at each address. GitHub never gives a number in a repository to a
second issue, so an address names one issue for good, though the issue can
leave it.

```mermaid
stateDiagram-v2
  [*] --> Legacy
  Legacy --> Pending: switch transaction (source version + 1, scan every scope)
  Pending --> Adopted: first put at its repository and number
  Pending --> Closed: its own scope's scan finished without it
  Adopted --> Adopted: put in another scope of the registration (transfer)
  Adopted --> Withdrawn: scan or removal says it left
  Withdrawn --> Adopted: a later put of the same handle
```

## Rules

1. **One transaction.** The switch turns every legacy mirror into a pending
   adoption keyed by (scope, number), sets the source to the provider under a
   new source version and starts a full scan of each scope. Nothing reads the
   legacy rows afterwards.
2. **Adopt by address.** A put of a handle with no link, at an address with a
   pending adoption, links that handle to the pending issue instead of
   minting one, and keeps the issue's threads, decisions and history. Only the
   exact address adopts: another number in the same repository never does.
3. **Close on evidence, in its own scope.** A scope's full scan, at its final
   commit, closes the pending adoptions of that scope it did not claim. A
   scan of one scope never touches another scope's adoptions.
4. **A transfer keeps the handle.** When GitHub transfers an issue to another
   repository of the same registration, it gives the issue a new node id and
   number. The provider keeps the item's first handle (it follows the old
   address's redirect to the new issue), so the put in the new scope moves a
   known link and the issue keeps its id ([provider scopes](provider-scopes.md)
   rule 1). A transfer to a repository outside the registration is a removal.
5. **Stale pages drop.** A page commits only under the epoch it was fetched
   with; the switch and every rescan raise it.

## Known limit

An item transferred between two of the registration's repositories after the
switch but before its old scope's first scan committed has no handle the
provider knows yet; it gets a new issue and its legacy issue closes
(`broken` in the model). A project's GitHub source names one repository
today, so a migrated registration has one scope and this cannot happen to
migrated issues.

## Model coverage

[ProviderCutover](../../tla/services/gateway/ProviderCutover.tla): two items,
two scopes, both items legacy, one move. Negative controls: `KeepHandle =
FALSE` (a transfer mints a new handle) breaks `IdsKeptAcrossMoves`;
`AdoptAnywhere = TRUE` (adopt any pending issue of the scope) breaks
`AdoptOnlyOwn`; `CloseEarly = TRUE` (a scan closes every scope's adoptions)
breaks `ClosedOnlyOnEvidence`.
