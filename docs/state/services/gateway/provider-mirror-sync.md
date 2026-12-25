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
  - crates/nessa-issues/src/application/mirrors.rs
  - crates/nessa-issues/src/infrastructure/mirrors.rs
  - crates/nessa-issues/src/infrastructure/issues_from_6.sql
  - crates/nessa-issues/src/domain/mirror.rs
  - crates/nessa-gateway/src/providers/mcp.rs
  - crates/nessa-gateway/src/product/provider_board.rs
  - crates/nessa-gateway/src/providers/board.rs
  - scripts/providers/mcp-scripted-provider.mjs
sourceRevision: "95d434223d4c07f739a881ce2bde1082e9b6a62d"
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderMirrorSync.tla
  config: tla/services/gateway/ProviderMirrorSync.cfg
modelCheck:
  sourceRevision: "7826019629252296cef071ef1bdb499ce595f913"
  checker: tlc-1.7.4
  date: 2026-12-17T12:51:04.793Z
  config: tla/services/gateway/ProviderMirrorSync.cfg
  modelDigest: 48e9a99525a9677a12f1569de7bb3fd712454a5fa664e8c7e6363552b1873f59
  states: 1906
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
classification, and a cursor to resume from. Each scan page commits its puts
as a change page would, under the scan's epoch, and records every handle it
listed in staging (`provider_scan_items`). Nothing closes until the final
page: its commit closes each link that sits in this scope and the scan did
not list, saves the scan's cursor as the scope's and empties staging, in one
transaction. A mirror deleted while the registration was released is closed
rather than left behind. Applying a scan page's puts early is what a change
page carrying the same puts would do; the model applies the whole scan at
the final commit, and the store tests check the early puts
(`spec_provider_024_cursor_expired_scan`, `spec_provider_024_reselect_full_scan`).

## As built

- A mirror is an ordinary issue row; `provider_links` ties it to its
  registration and handle and keeps its address, version, `native` (at most
  64 KiB, as sent), web link and the provider's own workflow state name.
- A withdrawn or closed mirror keeps its id, its link stops being shared and
  its issue is canceled, as a GitHub mirror gone from GitHub is. A later
  shareable put shares it again and takes the provider's status.
- A put that moves a mirror's version without changing any shared field
  still bumps the issue's version (`Issue::renewed`), so whatever watches the
  issue, such as an open slot page, sees the provider's new version.
- A local-only put of a handle the store does not know is skipped and counted;
  nothing is kept of it.
- The gateway speaks MCP over the provider process the probe starts
  (`NESSA_ISSUE_PROVIDER_PROTOCOL=mcp`, scopes whitespace-separated in
  `NESSA_ISSUE_PROVIDER_SCOPE`). It validates every result against its own
  copy of `protocol/providers/mcp/v1.json`; a result the schema refuses, a
  frame over 1 MiB or a `native` over 64 KiB closes the session. A sync reads
  at most 20 pages per scope and asks admission before each commit; the next
  `issues.syncSource` goes on from the saved cursor. Each sync's counts (opened,
  followed, withdrawn, skipped, pages, rescans, expired cursors, stopped
  scopes) go to the probe's audit record.
- The issue backup copies the whole issue database, so links, `native` and
  scope cursors are in it.
- `scripts/providers/mcp-scripted-provider.mjs` is the provider the gateway
  tests and the eval story run. It keeps no state: every call reads
  `world.json` in its working directory (`items` by handle, an append-only
  `log` of puts and removals that number cursors index, a `floor` below which
  cursors expire, a `page` size, `revoked` scopes, the scope's
  `capabilities`, and `lose`, a write tool whose next call takes effect and
  then exits without answering). It records `comments` by intent, the
  `posted` bodies, `reactions` by target, how many writes it was `sent` and
  how many `calls` of each tool it took. `pages` lists its slot pages by
  `ui://` URI, `bumpOnWrite` makes each applied write move the item's version
  as the contract asks, and `delay` holds a tool's answer for some
  milliseconds. A check changes the provider's world between syncs by
  rewriting that file.

- Status follows the provider only when the provider changed it: the link
  keeps the provider's normalized status as last seen, and a new put moves the
  issue only when that status differs, through the person moves (close,
  cancel, reopen, park, unpark). `working` and `review` stay the lead's, so a
  new mirror opens them as `todo`. A withdrawal forgets the seen status, so a
  later share reopens the issue.
- A local-only or `gone` put names its address too: it frees that address
  from any other mirror, withdraws its own mirror, drops the provider content
  kept on its link (`native`, url, state), and moves the link to its scope,
  rescanning the scope it left.
- Only the last change per handle in one page is applied.
- Times are the issues clock's milliseconds. The sync's audit fills page by
  page, so a sync cut off by the exchange timeout still records what it
  committed. The built-in GitHub sync then ends as `paging` and runs again at
  once from the saved cursor; with no page committed it ends as `unreachable`
  and waits for the next trigger or the timer.
- `provider_open` releases every shared mirror whose scope is not attested or
  whose registration is not the current one, and drops scan rows of scopes
  from another source version.

## A list

The board asks the provider once whether its scopes are still readable
(`provider_open` for each), releases the mirrors of any scope it is no longer
configured with (as a sync does), then serves the saved mirrors. A scope that
answers `revoked`, to a list or to a sync, is fenced: every mirror in it is
withdrawn in one commit (keeping its issue id), its cursor and scan rows are
dropped, and what is in flight for it is dropped by epoch. The list serves
nothing and the source records `not_signed_in`. Once access returns the scope
is scanned in full and its items are shared again under the same ids.
Withdrawal of a single item arrives as its removal or local-only put on the
next page.

Opening one mirror's discussion makes the same scope check, then reads that
mirror's saved handle and version live (`provider_read`, then a final
`provider_visible`) and serves its body and comments on that card. Revoked,
gone or local-only answers `not_allowed`; anything else that fails answers
unavailable. Comments are never saved.

Mirrors are ordinary issues, so the provider's content must not outlive its
grant anywhere an issue is read. A withdrawal therefore also replaces the
shared fields in the issue row (title, description, labels) with a fixed
"No longer shared by its provider" title and an empty body, and cancels it;
only Nessa's own work on the issue (threads, decisions, comments) stays.

Every list and sync saves its outcome on the source (`complete`, `paging`,
`not_signed_in` or `unreachable`) under the source-version fence, so
`issue.source.read` reports how the last sync ended.

## Model coverage

The [model](../../tla/services/gateway/ProviderMirrorSync.tla) logs every
upstream put and removal per scope, keeps a page in flight while anything
else happens, and lets a scope's cursor expire or the registration be
released and selected again at any point. This page checks it with one scope,
three log entries and one expiry or release; the [scopes page](provider-scopes.md)
checks the same model with two scopes. It checks that once caught up the open
mirrors equal upstream's shareable items (`CaughtUpMatchesUpstream`), that a
handle keeps one id (`IdsAreStable`), that open addresses are unique, and
that a mirror closes only on evidence (`RemovalOnlyFromEvidence`: deleted,
local-only, moved, or its scope revoked), and that once the gateway has seen a
scope revoked no mirror in it stays open, not even from a page that was in
flight (`RevokedKeepsNothing`). The provider may revoke a scope and grant it
again at any point. A restart
is a page that never commits, which the model already allows.
Content is outside the model: a page's identity, address and classification
are what it applies, and a content read that fails as superseded or
gone is an applied put or a withdrawal.
