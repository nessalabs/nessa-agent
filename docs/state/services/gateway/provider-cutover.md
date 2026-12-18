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
  - crates/nessa-issues/src/infrastructure/issues_from_7.sql
  - crates/nessa-issues/src/infrastructure/mirrors.rs
  - crates/nessa-issues/src/application/mirrors.rs
  - crates/nessa-issues/src/application/sync.rs
  - crates/nessa-gateway/src/providers/github_host.rs
  - crates/nessa-gateway/src/github/application/connections.rs
  - crates/nessa-github-provider/src/infrastructure/lineage_files.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderCutover.tla
  config: tla/services/gateway/ProviderCutover.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-18T00:50:02.197Z
  config: tla/services/gateway/ProviderCutover.cfg
  modelDigest: f546ba509ebe5159783c7960e847a604ffbf0025a93345df355c92ed46f4849b
  states: 1025
  held:
    - TypeOK
    - AdoptOnlyOwn
    - IdsKeptAcrossMoves
    - LegacyIdsKept
    - ClosedOnlyOnEvidence
    - OneMirrorPerIssue
    - RevokedShowsNothing
    - CaughtUpMatchesGithub
  broke: []
  unchecked: []
---
# Switch GitHub sources to the provider, keeping issue ids

Before the switch a GitHub project kept legacy mirrors that name their
GitHub issue by repository id and number. After it, the built-in GitHub
provider (registration `00000000-0000-4000-8000-676974687562`, scope
`repository-<id>`) names each item by a handle. The gateway does not look
handles up on GitHub itself; it lets the provider's first full scan say which
handle is at each address. GitHub never gives a number in a repository to a
second issue, so an address names one issue for good, though the issue can
leave it.

```mermaid
stateDiagram-v2
  [*] --> Legacy
  Legacy --> Pending: switch transaction (source version + 1, scan every scope)
  Pending --> Adopted: first put at its repository and number
  Pending --> Closed: its own scope's scan finished without it
  Pending --> Closed: access to its scope was revoked
  Adopted --> Adopted: put in another scope of the registration (transfer)
  Adopted --> Withdrawn: scan or removal says it left
  Withdrawn --> Adopted: a later put of the same handle
```

## Rules

1. **One transaction.** The store upgrade (`issues_from_7.sql`) turns every
   legacy mirror into a pending adoption keyed by (scope, number), drops the
   legacy links and sync progress and moves each GitHub source to a new source
   version, so the provider's first run is a full scan of each scope. A
   mirror's own GitHub reference is never stored: it is read from the
   provider link, so the upgrade drops the legacy copy from linked work and a
   repository rename leaves one reference, the new one. The same page commit
   carries the repository's name, as GitHub now gives it, into the project's
   GitHub source, under the source-version fence. Nothing
   reads the legacy rows afterwards; until its adoption is claimed or closed an
   issue still reads as the GitHub mirror it was.
2. **Adopt by address.** A put of a handle with no link, at an address with a
   pending adoption, links that handle to the pending issue instead of
   minting one, and keeps the issue's threads, decisions and history. Only the
   exact address adopts: another number in the same repository never does.
   A put of an item already closed on GitHub, with no link and no pending
   adoption, records its handle unshared and opens nothing.
   The adoption keeps the legacy sync's coarse open/closed view of GitHub: if
   the item is still on the same side, the issue keeps the status set here
   (an issue reopened here stays open); only a crossing moves it.
3. **Close on evidence, in its own scope.** A scope's full scan, at its final
   commit, closes the pending adoptions of that scope it did not claim. A
   scan of one scope never touches another scope's adoptions.
4. **A transfer keeps the handle.** When GitHub transfers an issue to another
   repository of the same registration, it gives the issue a new node id and
   number. The provider keeps the item's first handle (it follows the old
   address's redirects, through repositories nobody watched, to the new
   issue), so the put in the new scope moves a
   known link and the issue keeps its id ([provider scopes](provider-scopes.md)
   rule 1). A transfer to a repository outside the registration is a removal.
   For a while after a transfer GitHub still lists the moved issue in its old
   repository; the old scope skips an issue that now lives elsewhere.
5. **Stale pages drop.** A page commits only under the epoch it was fetched
   with; the switch and every rescan raise it.
6. **The gateway's sign-in owns the run.** The provider gets a lease on the
   gateway's GitHub sign-in (`GithubConnections::lease`) and never refreshes
   or saves it. A page commits only while that sign-in still holds, so a
   disconnect, a locked vault or another account ends the run as not
   connected. A `revoked` answer withdraws mirrors only after the gateway
   checks its own token (`renew`): a token it has since refreshed reruns the
   sync with the new one, and a sign-in that is gone withdraws nothing.
   Each owner runs at most one provider process: the owner's turn holds the
   process from the moment it starts until its cleanup is confirmed, so one
   that was not confirmed stopped, or whose run was dropped, makes the next
   run retry its cleanup before it starts another.
7. **Losing access closes what is pending.** When a scope leaves the
   attested set (a confirmed `revoked`), the same transaction that withdraws
   its shared mirrors closes its pending adoptions, since no scan of that
   scope can finish to close them. A pending adoption is held to the same
   release rule as a link.

## What the legacy GitHub sync did, and where it lives now

Every effect of the deleted sync (`GithubIssueSource`, its scan and sweep),
with its owner after the switch.

| Legacy effect | After the switch |
| --- | --- |
| An issue already closed on GitHub never opened a mirror | Kept: a closed GitHub put with no link or adoption records the handle unshared; reopening it on GitHub opens the mirror (`spec_provider_017_a_closed_github_issue_never_opens_a_mirror`) |
| GitHub moved a mirror's status only when it crossed open/closed since last seen | Kept: adoptions carry the coarse `seen`; after adoption the link's seen status (P1) |
| The mirror listed its own GitHub reference once in linked work | Kept, derived: read from the provider link, never stored (rule 1) |
| A repository rename renamed the project's source | Kept: each page commit carries GitHub's name (rule 1) |
| Listing never loaded comments, so no issue could stop a scan | Kept: an item carries only its latest comments, at most 100 (one request; 10, then none, when GitHub's answer is over 4 MiB) and 320 KiB |
| Title and body taken from GitHub; local edits to them refused | Unchanged (`MirrorField`) |
| Labels were never taken from GitHub | Changed: the provider owns labels (P1); a migrated mirror's labels become GitHub's at adoption |
| Out-of-order updates dropped by `updatedAt` | Replaced by page epochs and the source-version fence (rule 5) |
| `TooManyChanges` cap on one scan | Replaced by provider paging and `cursorExpired` rescans |
| Its own token and read budget | Replaced by the gateway sign-in lease (rule 6) |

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
breaks `ClosedOnlyOnEvidence`; `ReleasePending = FALSE` (losing access
withdraws links but leaves pending adoptions) breaks `RevokedShowsNothing`.
