# Browser phase contracts

## User intent

Phases that build the in-app browser need one shared Rust vocabulary so they can
compile, and so they can test against an in-memory host, without waiting on
each other's stores. This note is that vocabulary. It does not open a window,
match a host pattern, or decide who may use the browser.

The state charts for the profile, everyday browsing, the grant, and the effect
are a separate record. This crate does not copy them. It publishes the traits
and the values those phases pass across the boundary, and one pure ledger for
the effect outcome so a lost answer has a single encoding.

## The five seams

```text
P1 wry adapter ──WryHooks──▶ Unsupported, or a decision the adapter applies
P2 P3 P4 P5 ──BrowserHostLifecycle──▶ view residency, document token, applied revision
P4 P5 ──BrowserBridgeHost──▶ tabs, read, screenshot, navigate, act
P2 P3 P4 Settings ──BrowserPolicyProvider──▶ snapshot and allows()
P1b P5 ──HistoryStore, DownloadRegistry, SitePermissionStore, SearchEngineConfig
```

An arrow is a call into the trait. The trait does not call back into a store
the caller owns.

1. **`WryHooks`.** The four native hooks stock `wry` 0.55 does not deliver:
   pop-up `window.close()`, a client-certificate or server-trust challenge,
   a Windows iframe navigation, and evaluation in a named isolated world.
   Every method defaults to `Unsupported`. `Unsupported` is not success and
   not a cancellation: the adapter leaves the platform default in place.
2. **`BrowserHostLifecycle`.** The view registry P2–P5 need without reading
   `preview_pane`. `TabId` is `web:` plus a canonical number. `DocumentToken`
   changes when a document is committed, reloaded, or reopened, and does not
   change on `pushState`. `TabResidency` is `Live`, `Parked`, or `Closed`.
   `close_all_views` / `reopen_all_views` / `apply_policy_revision` are three
   calls. This crate does not decide when a policy diff requires them.
3. **`BrowserBridgeHost`.** The MCP-facing reads and effects. `TabSummary`
   carries an id, a title, and a site. The site has no query and no fragment.
   `list_tabs`, `read_doc`, and `screenshot` are the P4 reads. `navigate`,
   `act`, `open_tab`, `switch_tab`, and `close_tab` are the P5 effects.
   `ReadResult` is capped page text plus a numbered element list, and it can
   say how much was omitted. `present_read` is the one place a read is
   shortened to those caps. `ScreenshotResult` is image bytes that already
   fit the byte and edge caps, with scale metadata. An over-cap image is
   rejected, not sliced. `ActStep` is `Click`, `Type`, `Press`, `Scroll`,
   `Select`, or `WaitForLoad`. `ActBatch` names the steps and whether to read
   afterwards.
4. **`BrowserPolicyProvider`.** A read of the snapshot the host is using:
   `PolicyRevision`, `AgentAccessMode` (`Off`, `LocalGatewayOnly`, `On`),
   whether a proxy is configured, whether an extra CA is configured, and
   `ManagedBy` (the person, or an organization label). `generation` moves
   when that snapshot is published, which is the subscription. `allows` is
   the allowlist hook: the caller asks about one concrete host and port.
   This crate does not parse a policy document and does not match a wildcard.
5. **`BrowserEverydayStores`.** `HistoryStore` (the back/forward stack,
   including the current entry), `DownloadRegistry` (a finished download
   listed once, with the handoff name and destination; a failure is not
   listed as saved), `SitePermissionStore` (one answer per origin and
   prompt), and `SearchEngineConfig` (Google, Bing, DuckDuckGo, or a custom
   `http`/`https` template with one `%s`).

Fakes that implement the five traits are compiled for tests and for the
`test-doubles` feature. They are not a second browser.

## What this crate does not own

| Fact | Owner |
| --- | --- |
| Which host pattern matches, and whether one list covers less | `nessa-host-pattern` and the browser policy document (parallel work) |
| Proxy endpoint, CA bytes, who may publish a policy | The browser policy document and Cedar |
| Whether a chat may use the browser, and remembered grants | Cedar and the permission-rule store |
| The profile, everyday, grant, and effect charts | The state pages for those records |
| The live wry view, and session back/forward | `src-tauri` preview pane. This history list is the persisted one that pane does not keep |
| How typed input becomes a site or a search | `src/desktop/browser/browser-address.ts`. This crate expands an already selected template and does not parse typed input |
| The live `web:N` sequence | `src/desktop/issues/model/project-tabs.ts`. `TabId` parses that spelling |
| Page title length | The preview pane truncates to 300 scalar values. A published title here only rejects a control character |
| Image decode and scale | `nessa-images`, before a screenshot value is built |
| JSON for a policy file | The policy document decoder |

`ConcreteHost` is the host and port a caller asks about. It rejects `*`, so
it cannot express a pattern. The fake compares a host as an exact string.
A real provider answers `allows` by calling the matcher.

`AgentAccessMode` spells `off`, `local_gateway_only`, and `on`. This crate
does not parse a policy file. A document that uses those three spellings can
be copied into the snapshot at the adapter, in one place.

`ManagedBy::Organization` carries the label the provider already chose to
show. It rejects an empty label, a label over 200 characters, and a control
character or surrounding whitespace, so the settings row cannot be blank.
The document's own name rule stays with the document.

## Effect order

`settle` is the one encoding of an effect's outcome. The real host calls it.
The fake calls it. A record is keyed by `RequestId`.

| Record now | Attempt | Record after | Effect runs |
| --- | --- | --- | --- |
| none | delivered | `Ok` for that request, ran | yes, once |
| none | refused | `Refused` for that request, not ran | no |
| none | deadline, or lost before anything ran | `Unconfirmed`, not ran | no |
| none | lost after it ran | `Unconfirmed`, ran | yes, once |
| settled for this request | any later attempt | the same record | no |
| settled for another request | any attempt | the other record, untouched | no |

`Refused` is only produced for an attempt that did not run. A record that
ran cannot become `Refused`. `Ok` carries the request id it belongs to.

Before the fake chooses an attempt, `admission` looks at the call in this
order: a deadline that has already passed is `Unconfirmed` and nothing runs,
even if the document token would also mismatch; then a grant revision the
host has not applied, an unknown tab, a tab that is not live, and a document
token that is not the approved one, are `Refused` and nothing runs.
`pushState` does not change the token, so it does not refuse. A committed
navigation, a reload, and a reopen do.

`Deadline` is a `nessa_timer::Moment` the caller already read. This crate
does not read the clock.

## Caps

Every bound the constructors enforce is named in `crates/nessa-browser-contracts/src/caps.rs`.
Page text and an isolated-world result are each 48 KiB. A read lists at most 200
elements. A screenshot is at most 1_500_000 bytes and a long edge of 2_000 px.
A publication lists at most 32 tabs and names any remainder. An act batch is
at most 16 steps. A history stack keeps the newest 50 entries and names how many older entries
were dropped. An organization
label is at most 200 characters, the same room the policy document's name
uses, so the snapshot can carry that name without a second length.

## Requirements

- **BCON-001**: A hook the adapter did not set returns `Unsupported`, and a hook it did set returns that decision. `Unsupported` is not `Close`, `Cancel`, `Allow`, or a script result.
  Required scenarios: stock-hooks-are-unsupported, unset-hooks-stay-unsupported
- **BCON-002**: The document token changes when the document is committed and when views that were live or parked are reopened, and it does not change on `pushState`.
  Required scenarios: push-state-keeps-token, reopen-mints-token
- **BCON-003**: `close_all_views` then `reopen_all_views` brings back only the views that were live or parked, leaves an already closed tab closed, and `applied_policy_revision` is the revision last passed to `apply_policy_revision`.
  Required scenarios: close-reopen-applied-revision
- **BCON-004**: A published site rejects a query and a fragment. Navigating to a page that has either publishes the site without them.
  Required scenarios: site-rejects-query-and-fragment, navigation-site-omits-query
- **BCON-005** [property]: For every attempt and every already settled record, `settle` keeps a settled record, never reports a ran effect as `Refused`, and `Ok` names its own request. A resend does not run the effect again. A passed deadline does not run it, and is `Unconfirmed` even when the document token also mismatches. A document or revision mismatch that is still in time is `Refused` and does not run. A tab that is not live is `Refused` and does not run. A lost answer after a run is `Unconfirmed`, not `Refused`.
  Required scenarios: lost-answer-is-unconfirmed, resend-does-not-run, deadline-does-not-run, document-mismatch-refuses, revision-mismatch-refuses, closed-tab-refuses
- **BCON-006**: Page text and the element list can be built only inside their caps, and a remainder is a count on the value. Screenshot bytes and the long edge can be built only inside their caps. A tab publication over the cap names how many tabs were omitted, and its active tab is one of the tabs it contains.
  Required scenarios: capped-read-and-screenshot, publication-names-omission
- **BCON-007**: Publishing a snapshot moves `generation` and is what `snapshot` returns. `allows` answers the hosts the provider was given, and a concrete host cannot be a wildcard.
  Required scenarios: publish-bumps-generation, allows-is-the-hook
- **BCON-008**: A history snapshot restores the stack and the entry it was on. The stack keeps the newest 50 entries and says how many older entries were dropped. A finished download appears once in the saved list. A failed download does not. A permission answer is returned for that origin and prompt only.
  Required scenarios: history-survives-restart, history-keeps-newest-cap, download-listed-once, permission-is-per-site
- **BCON-009**: Google, Bing, and DuckDuckGo expand through the same template rule as a custom engine. A custom template must be `http` or `https`, with one `%s`, and no userinfo. The query is percent-encoded into that placeholder.
  Required scenarios: known-engines, custom-template-rejected, query-is-encoded

## Plan

- [x] `crate` `crates/nessa-browser-contracts` with the five traits, the shared values, `settle`, `admission`, and in-memory fakes behind `test-doubles`.
- [ ] Phases wire a real wry adapter, the preview pane, the policy document, and the stores to these traits. Those phases are not this change.

## Verification

- `prop_bcon_005_settled_answer_never_changes` in `crates/nessa-browser-contracts/src/bridge/ledger.rs`.
- `spec_bcon_*` tests in the crate, named by the scenarios above.
