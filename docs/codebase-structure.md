# Codebase structure

The repository rules live in [AGENTS.md](../AGENTS.md) and the
[coding standards](../CODING_STANDARDS.md). This guide maps those dependency and
ownership rules to Nessa's current modules and changes as the codebase grows.

The [system state atlas](state/README.md) organizes lifecycle reading models by
system, service, feature, and flow. Its Markdown lives in this repository;
the local website that renders it is a separate service.

## Organization applies to every change

The [organization standards](../CODING_STANDARDS.md#organization-across-the-repository)
are required for all languages and layers. Source files, tests, scripts,
configuration, and documentation belong with the feature or boundary they serve.
Use shared locations only for responsibilities that are actually shared.

Keep the feature vocabulary consistent across those locations. Preserve existing
consistency boundaries, give each module a clear map, and update navigation and
callers when moving files. Review the resulting tree and verify affected links
and checks before considering the change complete. A new folder alone does not
establish an architectural boundary.

Upload progress is owned by the conversation application and carries its local
conversation and admitted placement together; see [attachment lifetimes](design/attachment-lifetimes.md).
The panel carries that target through hashing and the store through staging.
The conversation application mints placements and publishes one resource-usage
snapshot for retention and preview eviction. The immutable resource value carries
byte identity and authoritative metadata together; storage and accounting use
that value's object identity.

Desktop gateway service-label ownership is described in
[desktop host ownership](design/desktop-host-ownership.md); its application lease
precedes macOS recovery and shared writes, separate from registration locking.

## Issue provider discovery

The [work area](../crates/nessa-gateway-work/src/issues/trackers.rs) answers the
[provider probe](../protocol/providers/README.md#gateway-probe). The gateway's
[check](../crates/nessa-gateway/src/product/provider_probe.rs) admits it again before
the provider's program runs and before its answer goes out.
The [provider host](../crates/nessa-gateway/src/providers/mod.rs) validates the
handshake. Its local adapter and the local team host start their programs
through one port, [local programs](../crates/nessa-agent-ports/src/local_programs.rs),
which nessa-server answers with the
[process scope agent programs run in](../crates/nessa-server/src/infrastructure/local_programs.rs).
The [socket tests](../crates/nessa-gateway/tests/product/socket/subscriptions/provider_probe.rs)
launch a synthetic child and exercise admission and revocation.

### GitHub as an MCP issue provider

`crates/nessa-github-provider/` is GitHub as the built-in issue provider of
[the MCP provider contract](../protocol/providers/mcp/README.md) (#2283), served
as `nessa issue-provider github` on stdio and composed in
[github_issue_provider.rs](../crates/nessa-server/src/composition/github_issue_provider.rs)
from the one directory the gateway gives it (`NESSA_PROVIDER_DATA`). It replaced
the opt-in v1 GitHub adapter and the in-gateway GitHub mirror's scan (#2283 P6): the gateway starts it per owner from [github_host.rs](../crates/nessa-gateway/src/providers/github_host.rs), hands it the token of the app's GitHub connection (`HandedSignIn`), and saves what it lists as provider mirrors; [the cutover](state/services/gateway/provider-cutover.md) keeps the ids of the old mirrors. An item carries only its latest comments: the last 100 (one GraphQL page, so reading an issue is one request); when GitHub's answer is over the 4 MiB GraphQL bound the read asks again for the last 10, then none (a listing first drops to one issue a page, so it picks the same window as a read of that issue), trimmed further to keep its content under 320 KiB serialized, so no thread can push a scan past the call deadline or a reply past the bound below; a reaction on an older comment answers `gone`. Every tool reply is measured whole, as the serialized JSON-RPC message, against the 1 MiB bound; a reply over it answers `unavailable`. Labels are read up to 100 and assignees up to 20 (GitHub allows 10 assignees); more labels than that are cut.

| Path | Owns |
| --- | --- |
| `domain/scope.rs` | A scope is one repository by numeric id, `repository-<id>`, so a rename or transfer of the repository keeps it. |
| `domain/sync/cursor.rs` | Where a scope's sync stands: a full listing from a null cursor, then passes of the issues updated since the last pass began less five minutes; a new repository name restarts as a full listing; after 96 passes the cursor expires so the gateway runs the full scan that is its only evidence of a deleted or transferred issue ([provider-scopes](state/services/gateway/provider-scopes.md)). |
| `domain/intent.rs` | The record that makes a repeated comment intent the same action: none posts, `sending` is uncertain and never posts again, `posted` answers the same comment ([provider-writes](state/services/gateway/provider-writes.md#on-the-providers-side)). |
| `domain/issue.rs`, `domain/reaction.rs` | An issue as GitHub shows it, and the eight GitHub reactions under their contract keys. |
| `application/provider.rs` | The seven `provider_*` tools over the ports: every item shareable, `gone` for one issue deleted or moved out while the repository still reads, `revoked` when the repository does not, `conflict` for a read at another version. |
| `application/content.rs`, `application/cursor_codec.rs` | The contract issue, `native`, and the version (a digest of everything returned, reactions included); the bookmark as an opaque base64url cursor, anything undecodable expired. |
| `application/sign_in.rs` | The device-flow sign-in through `nessa-github`'s `GithubApi`, saved with its refresh token before it returns, and only if no sign-in or sign-out finished since it started (else it ends `Cancelled`). What each poll and account answer means is `nessa-github`'s (`application/device_flow.rs`), shared with the gateway's own sign-in. |
| `infrastructure/github.rs`, `graph_queries.rs` | GraphQL reads and writes (node-id handles, cursor paging, `reactionGroups`), REST `/repositories/{id}` for the scope; GraphQL errors by type: only `NOT_FOUND`/`FORBIDDEN` is missing (revoked for the listing, gone for a write, re-checked against the repository for a read), `RATE_LIMITED` rate limited. Each provider operation reads the store's sign-in generation once when it starts and every request of it, token refresh included, goes ahead only under that generation, so a write is made as the account that started it or not at all, and a sign-out stops a running provider; a refused token is refreshed once when a refresh token is held. |
| `infrastructure/intent_files.rs` | One file per intent under `intents/`: claimed with create-new before the post, so two processes on one directory cannot both post, then replaced by the posted record; an empty claim reads as sending. |
| `infrastructure/sign_in_store.rs` | The token in the OS credential store, one entry per data directory; nothing in plain text. Every read and write holds `sign-in.lock` in the data directory. The store owns a generation (`sign-in/generation`, beside the lock and outside the secret, so a sign-out cannot reset it) that every sign-in and sign-out bumps; a device-flow save is a compare-and-set on it and a refresh is saved only under it, so a sign-out or new sign-in in another process is never overwritten. This is the provider's own sign-in identity, not the gateway vault's unlock generation (`GithubAccess`). A refresh that GitHub refuses is revoked; one that gets no answer is unavailable. Model: [provider sign-in](state/services/gateway/provider-sign-in.md). |
| `infrastructure/mcp.rs`, `contract.rs`, `issue_details.html` | Newline JSON-RPC within the 1 MiB bound, every tool input and result checked against the built-in contract, and the `issue.details` slot page (no network, host styles). |

[tests/synthetic.rs](../crates/nessa-github-provider/tests/synthetic.rs) runs the
provider through the real GitHub client against a synthetic GitHub on loopback;
[tests/conformance.rs](../crates/nessa-github-provider/tests/conformance.rs) runs the
contract's conformance kit against it.

### The GitHub crates the gateway and the provider share

`crates/nessa-github/` is GitHub in Nessa's own words: accounts, tokens, repository
requests, the device flow's steps, the app's public facts, the ports
`GithubApi` and `GithubAppApi`, and the variables the gateway hands its sign-in to
the provider in. It does no I/O and names none of our crates.
`crates/nessa-github-https/` answers both ports over HTTPS; only nessa-server and
tests name it. `crates/nessa-keychain/` keeps one named secret in this computer's
credential store, with a missing entry distinct from a failure of the store.
`crates/nessa-github-access/` owns the person's sign-in in the gateway, the team's
GitHub App with its installation tokens, and the ports they need.
`crates/nessa-gateway-work/src/github/` answers the ports of the person's store, vault
access and audit, of the app's signature and of background work. nessa-server answers
the app's registry from its secrets, and the app's audit is nessa-mcp-authorization's.
The gateway's own `github` module only passes these
names on to `github_relay`. The provider names none of the gateway.

## Today

Nessa has a Rust desktop host (window, tray, settings, OS integration), a React
shell (chat surface, composer, avatar), and a background gateway process.
The conversation vertical has earned the split: the panel is a projection, and
the gateway owns commands through the SDK Agent. New contexts establish the
feature-first, role-below layout immediately, including their module map and test
locations. Existing SDK layout changes are tracked in [the SDK organization task](todo/sdk-context-first-organization.md).

The pure public [conversation resource contract](../src/conversation/resources.ts)
exports construction/recognition of the immutable resource value and its ownership
snapshot type. The implementation remains in the conversation model/query; resource
adapters use this entry without loading conversation UI. Placements retain that
exact value; byte storage, accounting and preview eviction use its object identity.

## Target shape

```
src/                      composition root (`main.tsx`, `store.ts`)
  conversation/           product vertical (model / use cases / gateway / UI)
  session/                wire session to nessa-server (@nessa/client)
  panel/                  floating-window chrome (model / application / adapters / UI)
  host/                   injected OS features + the window seam
  diagnostics/            development page-console forwarding
src-tauri/src/
  diagnostics.rs          debug-only page-to-terminal diagnostic bridge
  host_log.rs             desktop startup log (`{data}/logs/host.log`) and the
                          launch-to-gateway-ready samples beside it
  host_refusal.rs         typed startup refusals shared with the page
  host_refusal/copy.rs    startup copy consumed by refusals and the load document
  links/policy.rs         navigation decisions; links.rs owns the opener/plugin
  app_sandbox/origin.rs   sandbox origin constants consumed by navigation
  page_load.rs            dev-only page when the document never arrives
  page_load/state.rs      callback-published load facts; no native URL lookup
  <context>/
    domain/               rules, entities, value objects, events
    application/          use cases + ports (traits) the use case needs
    adapters/             storage, OS, IPC command handlers, clock
    contracts/            what other contexts and the frontend may see
src-tauri/examples/
  page_load_acceptance/   disposable macOS Tauri lifecycle, deadline and origin controls
    server/              bounded HTTP control fixture's portable real-socket, fragmented-request and deadline regressions
src-tauri/tests/
  page_load_server.rs     runs the fixture regressions in the desktop host suite
verification/             scripts that drive real browsers against the running app
  eval/                   the evaluation suite: every e2e-like check (src/ core, census/, one folder per area)
crates/nessa-policy-table/ test-only: row tables and @id mutations over a Cedar policy string
crates/nessa-eval-control/ eval builds only: the one reader of an eval world's control folder (sim clock, faults, acknowledgements)
```

Every e2e-like check lives in `verification/eval/`; its contract and census are
in [docs/design/eval-suite.md](design/eval-suite.md), and how to run it is in
[its README](../verification/eval/README.md). The rule for when a UI change
needs a browser check is
[browser verification for UI](../CODING_STANDARDS.md#browser-verification-for-ui).

`verification/eval/outside/` is every service outside Nessa as one local
program: rented machines, GitHub, voice, prices and mock agents. `pnpm local` in
nessa-pages starts it
([feature](../design/features/tooling/outside-world.md)).

The Tauri command layer is an **adapter**, not a home for logic. A
`#[tauri::command]` function should read like: deserialise, call one use case,
serialise. If it contains a decision, that decision belongs in a use case or a
domain object.

The frontend is likewise an adapter. React state models *what is on screen*; it
does not own product rules. When the shell starts encoding a rule ("a turn can
only be cancelled while streaming"), that rule has a home on the Rust side and
the shell reads the result.

Types carry meaning here as much as anywhere: a `SessionId`, not a `String`; a
`PanelWidth`, not an `f64`. The window geometry code in particular is a place
where a wrong number in the right slot compiles happily.

## The absences

The [coding standards](../CODING_STANDARDS.md) define the repository-wide gates.
These additional Nessa-specific invariants must stay true:

1. `domain/` contains no `tauri`, `serde`-transport, async-runtime, or
   filesystem import.
2. `main.rs` is the app composition root, and `composition.rs` is what it
   assembles: `HostComposition`, which registers narrow domain-scoped Tauri
   managed states (`GatewayDeps`, `CredentialDeps`, `VaultDeps`,
   `AttachmentDeps`, `SavingDeps`, `BrowserDeps`, `InstalledAppDeps`,
   `ShellDeps`, and `UpdateDeps`) at startup via `manage_all`. Resolution
   happens at entry points — `setup`, a command's narrow `State<'_, *Deps>`,
   or an event handler that resolves only the slice it needs once at the top —
   and the logic below them takes explicit parameters. OS-specific hosts are
   injected by `platform::current()`; shared modules never construct a macOS or
   Linux host. Live objects (menu items, the summon registration slot, the
   startup settings snapshot) stay managed state: they are not read from
   outside the process and have nothing to substitute.
3. The panel frame is reapplied on every show. Nothing caches a frame across
   shows — that is the bug the design exists to prevent.
4. The right sidebar’s browser tabs use the workspace chat-panel model. Their address bar and native view placement live in `src/desktop/browser/`. The native child webview is owned by `src-tauri/src/preview_pane.rs`. Enterprise allowlists are `browser-policy.json` in the profile directory, enforced by `EnforcementGate` in `crates/nessa-browser-policy`. The same file is published into the agent read desk and the effect bridge, and a profile wipe reloads it. Any component can mount `BrowserView` and supply an optional stable `BrowserForwardSource`. The Linux gateway checks conversation access and socket ownership in `crates/nessa-gateway-desk/src/previews/`. The desktop owns the laptop listener in `src-tauri/src/preview_forward.rs`. A link pop-up is the same view in a dialog: `browser/model/link-click.ts` decides what a click does, `browser/model/link-preview.ts` holds the one open pop-up, and `browser/live-pages.ts` hands its live page to the tab that keeps it (`browser/model/page-handover.ts`). Each arrangement says where a kept page lands through `LinkLanding`: the project view in `issues/adapters/store/link-landing.ts`, the three-pane view in `workspace/adapters/store/link-commands.ts`. A window a page opens is framed by `browser/popup-window.tsx`; its views are held by `src-tauri/src/preview_pane/popup.rs`. Both kinds of page are swapped for a picture by `browser/use-page-cover.ts`. In the project view a browser tab is drawn by the panes (`workspace/ui/panes/browser-pane.tsx`), and `browser/page-slot.tsx` moves its one mounted view between them. Native host calls go through `src/host/window.ts`. The one line under the bar (a notice, a site's or an agent's question) is `browser-notices.tsx`, and `browser/model/browser-notice.ts` says which notice it is. Bookmarks are decided by `browser/model/bookmarks.ts` and kept by `browser/bookmarks.ts` in the window's storage; `browser/bookmark-button.tsx` saves a page from the bar and from a Recents row's card (`issues/ui/page-row-card.tsx`), and `browser/bookmark-menu.tsx` lists them under More. What the gateway is told of open and visited pages is decided by `browser/model/told-pages.ts` and sent by `browser/page-teller.ts`. A card that points at its control is `ui/pointed-card.tsx`. The per-view failure screen lives in `browser-failure.tsx`. The native host observes each renderer’s termination in `preview_pane/content_process.rs`. Enterprise TLS challenges and the passkey fallback are decided in `preview_pane/enterprise.rs`. A swipe between pages is read by `src-tauri/src/preview_pane/swipe.rs` with the page's own answer from `src-tauri/src/browser-swipe.js`, decided by `GestureDesk` in `crates/nessa-browser-contracts`, and given its meaning by `browser/model/page-swipe.ts`; `browser/page-swipe.tsx` draws it. Native host calls go through `src/host/window.ts`. The per-view failure screen lives in `browser-failure.tsx`. The native host observes each renderer’s termination in `preview_pane/content_process.rs`. Enterprise TLS challenges and the passkey fallback are decided in `preview_pane/enterprise.rs`.
5. A settings file missing keys still launches; every new key has a default.
6. Edge failures — blur, sizing, tray, viewport — are reported and survivable,
   never fatal. The panel opening unblurred, or without a tray, beats the panel
   not opening.
7. The page's viewport does not move during a resize, on macOS or on Linux.
8. Linux is reachable without a menu bar: skip-taskbar is off, and the panel
   opens on launch.
9. On Linux the webview's grandparent is the GtkWindow. Nesting the pin
   widget inside tao's vbox panics on click (Tauri unwraps that grandparent
   as a Window) and GTK cannot unwind, so the process aborts.

## The core and what sits on it

Nessa will grow a core — the agent runtime, the turn lifecycle, the transport to
whatever produces replies — and a set of product surfaces on top of it: the
panel, the composer, the tray, whatever comes after.

- The runtime core has no knowledge that a menu bar panel exists. No `if panel`,
  no field only the tray sets, no enum variant named after a surface.
- A surface composes core pieces and adds its own rules. It depends on the core;
  the core never depends on it.
- When a surface needs something the core cannot express, the core gains a
  *general* capability — a port, an event, a parameter naming a concept the core
  already has — and the surface supplies the specific part.
- The test: could this core piece serve a Nessa with no menu bar at all — a CLI,
  a second window, a background run? If not, it has been contaminated.

The same applies inside the host today. `panel.rs` owns the frame; `tray.rs`
owns the menu. The tray does not own conversation state, and it does not decide
preferences — it requests and reflects. Keep new code pointing the same way.

On Linux the tray may not exist. That is an edge failure, not a different
architecture: the panel is still the product, the taskbar is how you reach it,
and `main.rs` is still the only place that decides to show the window because
the tray is missing.

## Rules for the host/shell seam

The one boundary that already exists, and the one most likely to rot silently.

- **One definition of every payload shape, imported by both sides.** Never
  redeclare the shape of a command argument or event on the receiving side. Two
  declarations of the same contract drift with no error anywhere — the compiler
  is happy on both sides right up until runtime. Command signatures and process
  roles (`nessa` / `panel` / `both`) live in `src/host/ipc-contract.ts`
  (`HostCommands`, `HostEvents`), and all Tauri `invoke` / typed `listen` calls
  go through `invokeHost` / `invokeHostBinary` / `listenHost` in
  `src/host/ipc.ts` (enforced by `scripts/architecture/tauri-ipc.mjs`, which
  checks 1:1 parity with `src-tauri/src/lib.rs` and forbids raw `invoke(` calls
  outside `src/host/ipc.ts`). Event names and `PanelSize` live in `host.rs` and
  `src/host/window.ts`; a test in `host.rs` fails if a name on the host is
  missing from the shell.
- **Every new host call goes through the existing seam and no-ops outside the
  desktop host**, or `pnpm dev` breaks quietly for whoever does design work next.
- **Pass the first payload in, do not make the shell ask for it.** State the
  shell needs to paint its first frame should arrive with the shell, not as a
  round trip after mount. Defer anything heavy that is not needed for that frame.
- **Anything per-frame is scaled by elapsed time.** Panel animation, coasting,
  easing, decay — a flat per-tick multiplier runs at double speed on a 120 Hz
  display and produces bug reports that read "feels wrong on my machine". Write
  decay as a power of elapsed time, and velocity as pixels per second.
- **Fake the clock in tests.** Anything timed gets its clock injected, including
  animation and anything that measures itself.
- **Linux is not a later port.** A change that only works behind a macOS
  `cfg` — a tray that is fatal, a size command that errors, a frost that never
  paints, a resize that jitters — is a defect, not a platform gap.

## Failure-first checklist for host code

The general questions are in the skill. What they mean here, before any new code
touching the filesystem, the OS, or another process:

- What if it runs twice — two shows, a double shortcut press, a restart
  mid-write?
- Is this failure fatal or survivable? Match the existing policy: edge failures
  degrade the surface and are logged with the `[nessa]` prefix; they do not stop
  the launch.

Settings writes are the current instance of most of this: a partial write must
not produce a file that fails to load, which is what `serde(default)` plus
writing the full defaults on first launch is buying.

## Frontend specifics

- A component either renders or coordinates, never both. Coordination lives in a
  hook; rendering takes props and has no idea where they came from.
  `src/panel/ui/app.tsx` is the chrome. Conversation UI lives in
  `src/conversation/ui/`. Host subscriptions live in `src/panel/adapters/`.
  Clock-driven labels share the provider-scoped publication in
  `src/clock/ui/provider.tsx`; `src/clock/index.ts` is its public module map.
  Conversation and workspace supply both clocks at their composition roots:
  workspace time, and `monotonicElapsed` for a duration. The provider does
  not read the process clock itself.
- The Messages tab is panel chrome over a conversation list, like the update
  tab: `src/panel/application/messages-tab.ts` owns its place in the strip and
  its transitions, and `src/panel/ui/messages-tab.tsx` puts
  `src/conversation/ui/conversation-list.tsx` in it. The list is the gateway's
  (`sessions.list`), joined to the open tabs by
  `src/conversation/application/queries/roster.ts`; choosing a row shows that
  conversation's own tab or reopens it as one, so a thread is drawn in one place.
- The composer's vertical budget belongs to the composer, not to any notice.
  Five producers say things above the pill — a link that went nowhere, an
  update, the draft's files, the session, the conversation — and none excludes
  the others, so the column used to push the pill out of a short window.
  `src/panel/ui/composer-notices.tsx` owns both halves of that: the room they
  may have, which is a third of the panel and scrolls (`.nessa-composer-notices`
  in `src/styles.css`), and the order they are said in. Nothing is dropped or
  collapsed. The queue badge and the delivery row stay outside the box, pinned
  above the pill, because they are controls rather than statements.
  Two checks hold it up, and they are apart because of where each can run. The
  JSX half is the `nessa/composer-notices` lint rule
  (`scripts/eslint/composer-notices.mjs`, on for the chrome alone, tested by
  `pnpm lint:rules`): it refuses a notice added as a new direct sibling of the
  box or handed to another child that renders it, and a notice inside another
  module is that module's business. The stylesheet half is
  `scripts/architecture/composer-budget.mjs`, which reads every rule that names
  the box and refuses a ceiling deleted, overridden by a heavier selector or a
  media query, beaten by a `min-height`, or left without a scrollbar; it reads
  selectors, not the cascade. It stays pure text because
  `check-architecture.mjs` runs on the Rust jobs with bare Node and no
  `node_modules`, where nothing may import a parser.
The panel Messages list follows the explicit active and archived catalogues in
`src/conversation/adapters/store/history.ts`, through the application-owned
`ConversationEffects.followList` port and gateway/scenario adapters. Its
paired publication and cleanup ordering is in
[record subscriptions](design/record-subscriptions.md#panel-messages-list--issue-722).
Feature tests live beside the history store, gateway adapter and list UI;
`verification/eval/desktop/stories/panel-list-follow.ts` checks that the window's
list follows a chat created, archived, unarchived and deleted elsewhere.

- Product commands live in `src/conversation/application/usecases/`. The store
  is a projection: thunks call injected effects and reducers apply returned views.
  The shared tabs are `conversations` + `activeId`; beside them the
  `conversationHistory` slice holds the gateway's list of conversations, which
  is what the gateway holds rather than what this window has open. A tab's name
  is the gateway's (its view carries it) unless somebody renamed the tab. Local
  id counters live on
  `LocalTabs`, not on the model the future server will share. Other modules
  import `src/conversation` (the barrel), not files under it — `store.ts` is
  the exception, so tests do not pull the design system. Host subscriptions
  stay in adapters. See
  [adr/0002-conversation-vertical-and-gateway.md](adr/done/0002-conversation-vertical-and-gateway.md).
  `adapters/gateway/effects.ts` owns `conversationView`, the published SDK view
  conversion used by gateway reads and browser fixtures, including note rows
  and conversion from server deadlines to the panel clock.
- `src/desktop/model/chat-address.ts` reads and writes the address of a chat,
  `nessa://session/<id>`, and of one message in it, which the server writes
  with `ConversationId::address` and `turn_address`; both are held to
  `protocol/product/samples/chat-address.json`. A reply's own words linked to
  one are drawn by `ChatLink` in
  `src/desktop/workspace/ui/transcript/chat-pill.tsx`. Opening one message
  leaves `turnAsked` in the workspace's state; `ui/transcript/turn-visit.ts`
  finds it, by `model/message-turn.ts`, and shows it once. The same
  model names a message's turn for the copy icon beside it
  (`ui/transcript/message-link.tsx`). Copying and saying that it did is
  `src/desktop/ui/use-copy.ts`, shared with the approval card.
- The desktop window's workspace is its own vertical, nested in the window:
  `src/desktop/workspace/` with `model/` (index, conversations,
  revisions, the history extent a bounded view left out — classified once in
  `src/conversation/model/history.ts` — how the window fits the side columns, failures, retention,
  session groups, the new-session lifecycle, and what a pane shows —
  `pane-item.ts`, a session or a widget, with the one codec to split panes'
  opaque key, and `last-record.ts`, the newest record of an id, which decides
  whether a pane shows a session or a new session's home), `application/` (the
  `WorkspaceSource` port and pure use cases over the workspace's state, including
  each chat's right-panel tabs in `usecases/chat-panel.ts`),
  `adapters/` (the Redux slice, commands — one list in `store/commands.ts`,
  implemented for the index, the panes, and the session in
  `store/index-commands.ts`, `store/pane-commands.ts`, and
  `store/session-commands.ts`, [the split](design/workspace-shell-split.md) —
  effects, typed hooks, selectors, the session a pane still shows after
  the source removes it (`store/remembered-session.ts`), and
  the split panes' source in `store/`; the gateway's source and its mapping
  of conversation views in `gateway/` (its `fake-gateway.ts` keeps SDK-typed
  answer records and captured callbacks for tests and the
  [app-review fixture](design/app-review-verification.md)); the in-memory
  source in `in-memory/`;
  focus, Escape for the widget in front (`widget-escape.ts`), the panes'
  room, what the workspace adds to a drag, first-send motion (`arrival.ts`),
  keys and focus in `dom/`; the
  host callbacks each place gives a widget's view in
  `store/widget-hosts.ts`) and `ui/` (each component once, and `layouts/`
  that only arrange them; `ui/panes/` a session's pane and the window over
  them (`widget-window.tsx`), which share one header bar
  (`pane-header-frame.tsx`); `ui/chrome/panel-content.tsx` a chat's right
  panel, its widgets as tabs;
  `ui/overview/` the Agents overview, with its rules in `model/overview/`;
  the list uses immediate final placement, while `settling.ts` holds an
  answered request until the source catches up, following ADR 238),
  with `testing.ts` the fake source, the store, and the animation frames its
  tests share. A failed, cancelled, or unresolved turn keeps the gateway's
  status and diagnostic on the message, including an earlier authentication
  refusal. While Claude or Codex recovery is showing, the pane omits that
  refusal's terminal. The transcript keeps the mark, so a local retry that
  hides the card shows the failure. OpenCode, an unknown agent, and
  no agent keep the failure, because they have no sign-in card. An independent
  required-work failure on that
  refusal is the protocol's `requiredWorkFailed` flag; the terminal keeps the
  gateway's diagnostic. Questions the view lists, and the
  gateway's `interactionViewError`, are on the transcript; answering a
  question checks it is on screen, then that the view still lists it, then
  sends `answerQuestion`. A second card joins that send when its choices and
  initiator match. A different answer is not sent and is not reported as
  delivered. Those orderings are
  [desktop question flights](design/desktop-question-flights.md). The next frame drops the question. The window has its own store (`src/desktop/store.ts`) and composition
  (`src/desktop/dependencies.ts`). Where its workspace comes from is the
  window's too: the host's gateway, a browser's, a seeded run, or the sample, by
  `src/desktop/model/workspace-backend.ts`, with the desktop app's connection
  in `src/desktop/adapters/host-gateway.ts`. How the window's keys are matched and
  written on this platform is the window's, not the workspace's:
  `src/desktop/model/keyboard.ts`, with the platform read once in
  `src/desktop/adapters/platform.ts`. The shared binding adapter consumes a matched
  chord before running its command; availability does not release native key
  defaults ([workspace shortcuts](design/workspace-shortcuts.md)).
  So is the one id encoder
  (`src/desktop/model/id-encoding.ts`), which writes any string, a lone
  surrogate too, in an alphabet a separator is never part of; whatever joins
  ids into one string encodes them through it. Views select what they show — a pane its own
  session, a row its own summary — and the architecture check refuses a view
  that selects the whole workspace. Settings is `src/desktop/settings/`
  (its map is `index.ts`), a typed catalogue (`model/`) rendered generically
  (`ui/`). Its Integrations tab manages the gateway's stored MCP servers
  (#391): the reducer and its sentences in `model/mcp-servers.ts`, the
  window's client read into them in `adapters/mcp-servers-gateway.ts`, and
  the tab in `ui/integrations-tab.tsx`, given by composition
  (`dependencies.ts`, `main.tsx`) only where the window has a gateway.
  A remote row shows its URL and redacted authorization facts, and
  Authorize and Revoke call `mcpServers.authorize` and `mcpServers.revoke`.
  Settings › Plugins (PLUGIN-017) is one read model over both plugin tiers:
  `model/plugins.ts` turns the installed apps listing, the MCP servers, each
  agent's own hooks and the cookie helpers into cards, and
  `ui/plugins-tab.tsx` reads each through what its owner publishes
  (`useMcpServerList` in `ui/use-mcp-servers.ts`, which Settings › MCP
  servers uses too; `useNativeHooksChoice`; `useCookieHelpers`, over the
  source in `adapters/cookie-helpers-source.ts` that `main.tsx` passes to
  composition only in the desktop app) and sends
  each card that is not an app on to the page that owns it
  (`SettingsOpenTab`). An installed app's page (PLUGIN-022) is
  `installed-apps/ui/app-settings.tsx`, over `installed-apps/model/app-changes.ts`. What the person
  could add (PLUGIN-018) is read by `useAppCatalogue` in
  `installed-apps/ui/use-app-catalogue.ts`, and Add goes through the setup
  sheet of `installed-apps/ui/installed-apps-context.tsx`. The tabs an app's page
  asks for (APPTAB) go through its frame bridge: `installed-apps/model/app-tabs.ts`
  reads the ask and words a refusal, the gateway's `product/app_tabs.rs` answers
  it, and `issues/ui/use-app-places.ts` puts an allowed one in the app's place.
  What it asks the person for (APPPICK) goes through the same bridge:
  `installed-apps/model/app-pick.ts` reads the ask and
  `installed-apps/ui/app-pick.tsx` opens the composer's model picker or the
  folder window. That window is `src/desktop/folder-picker/`: `ui/choose-folder.tsx`
  is what others open, `model/folder-view.ts` owns where it is and
  `adapters/gateway/machine-folders.ts` reads the folders of a computer from its
  gateway (`machineFolders.`).
  What stands beside a chat (COMPANION) is kept in memory by
  `nessa-conversation/src/application/companions.rs`, answered by
  `nessa-gateway-sessions/src/companions/`, and checked against the installed
  views by `nessa-server/src/composition/companion_views.rs`. The window draws its
  button in `workspace/ui/panes/composer-companions.tsx` and the big view in
  `workspace/ui/chat-views/chat-companion.tsx`.
  Nessa's own view there is the simulator (SIMVIEW), `src/desktop/simulators/`:
  `model/phone-session.ts` owns which phone is shown and what was asked of it,
  `adapters/gateway/simulators.ts` asks the gateway, `adapters/browser/phone-picture.ts`
  draws the live picture, and `workspace/ui/chat-views/chat-simulator.tsx` puts it
  beside the chat.
  The tools it lends the chat's agent (LENT) are declared in
  `nessa-app-package/src/domain/lent_tool.rs` and called as the plugin by
  `nessa-gateway/src/product/lent_tools.rs`. Those of Nessa's own view are in
  `lent_tools/simulator.json` beside it, and `lent_tools/as_person.rs` calls them by
  the sign-in of whoever put the view there. The agent's shell reaches them with
  `nessa tool` (`nessa-gateway-host/src/cli/application/lent_tool.rs`) over the relay
  socket, by the pass `ConversationGrants` gives it, and saves a picture in the
  answer to a file (`nessa-gateway-host/src/cli/infrastructure/pictures.rs`).
  `simulators/ui/agent-access.tsx` is where a person says how much is lent.
  An installed app's page turns what it asked for in Nessa on or off
  (PLUGIN-019) through `installed-apps/ui/app-permissions.tsx`, over the states
  in `installed-apps/model/app-permissions.ts`; the cards it shares with the
  setup sheet are `installed-apps/ui/ask-cards.tsx`. An installed app
  Nessa made takes the version Nessa ships from `useAppCatalogue` too
  (PLUGIN-020: `updateFor` in `installed-apps/model/app-catalogue.ts`), and
  Update goes through the installed apps context's `update`. A card's page
  takes the place of the Settings page title (`useOwnHeader`).
  Devices' PeerRead gateway entry (#893) is `devices/ui/add-gateway.tsx`,
  with an explicitly bounded Human reauthentication scope in
  `devices/adapters/gateway-pairing.ts`. Composition injects the connector,
  stage, ids and timers. `devices/ui/gateway-invitation.ts` owns the immutable
  selected page value (status, code, approval result and keyed fingerprint).
  `devices/model/gateway-pairing.ts` formats the enrollment command as one quoted
  JSON argument. The normal panel session supplies the pinned endpoint;
  only pairing methods reach the view. Its orderings are in
  [Same person](design/access-grants.md#desktop-human-reauthentication).
  Linked devices (#462) is the same shape: `model/linked-devices.ts` (its
  sentences in `model/linked-device-words.ts`) and
  `model/device-key.ts`, `adapters/linked-devices-gateway.ts`, and
  `ui/linked-devices-tab.tsx`, which composes the UI kit's settings rows,
  switch, pairing code, fingerprint and orbs. See
  [adr/done/238-desktop-workspace-frontend.md](adr/done/238-desktop-workspace-frontend.md).
  `ui/source-list/overview-quiet.ts` owns delayed sidebar metadata for one
  workspace store and DOM root; `WorkspaceShell` supplies that pair through
  `OverviewQuietProvider`. The shell coordinates (`use-workspace-window.ts`)
  and `workspace-layout.tsx` renders; Settings does the same
  (`use-settings-surface.ts`, `settings-layout.tsx`). The overview owns interaction suppression on
  `.workspace-content`, leaving each region’s independent state intact.

- Widgets are the desktop window's vertical for what a plugin draws
  ([ADR 326](adr/done/326-widgets.md)): `src/desktop/widgets/` (its map is
  `index.ts`) owns the reference (`model/widget-ref.ts`), the states and
  places, and the one table of what a host draws for each
  (`model/host-table.ts`); the registry plugins are looked up in — native
  ones registered in composition, `app` ones (MCP Apps, ADR 344) at run time —
  and a host's Escape (`application/`); the registry's React context and the
  host context read from the page (`adapters/`); the plugin contract and the
  hosts — the card in a message, a widget's body in a pane or the window
  (`ui/`); and the sample plugin composition registers while the sample
  workspace is in use (`fixture/`). The `app` kind's renderer is its own
  responsibility under `app/` (#349): reading a frame's messages into typed
  copies, the CSP built from `_meta.ui.csp`, display modes onto places, the
  host context and one view's lifecycle (`app/model/`); the `ui/*` bridge
  and its ports — the server, the tool calls, the conversation, links,
  downloads, the timers — and the one text an app's message is sent as,
  held to the client's bounds, which the gateway's conversation and the
  sample's both ask (`app-message.ts`) (`app/application/`); the frame transport, the page's
  style variables, where the sandbox proxy is and its frame's sandbox flags
  (`app/adapters/dom/`); the server port over the gateway's
  `client.plugins` and `client.files` (`app-gateway.ts`) — the typed outcomes, the resource ticket redeemed once,
  each mount's release — the conversation port over the same client, an
  app's messages and its model context, sent in the order each mount gave
  them and answered through the server port's one table of the gateway's
  codes (`app-messages.ts`, #390), and the calls an app's widgets name, read
  from a conversation view's MCP tools, with an app plugin registered per
  server (`app/adapters/gateway/`, #384); the proxy itself and the dev server's listener for
  it (`app/sandbox/`, served
  in the desktop app by `src-tauri/src/app_sandbox.rs`), and the build of the client a
  plugin's page is given (`app/sandbox/page-client.ts`, bundling
  `packages/nessa-client/src/entrances/page.ts`); the view the hosts
  draw (`app/ui/`); and a fixture server's app, whose messages land in the
  sample workspace (`app/fixture/`). How an app's
  widgets are named — `mcp:` and the server, and the call's session, execution
  and tool ids —
  is stated once, in `app/model/app-ref.ts`, which the transcript uses. It
  knows no plugin and imports no other vertical. The workspace draws the
  chrome around the hosts and carries out their callbacks with its own
  commands. The desktop's verticals depend one
  way, widgets ← workspace ← subagents ← experiments, each importing only
  those before it; `scripts/architecture/desktop-verticals.mjs` refuses an
  import against that direction, in every form of import it reads, and the
  window's composition (`main.tsx`, `dependencies.ts`), which imports them
  all, is outside the rule.
  A third-party package that runs as a plugin surface or as its own process
  is planned in [the application framework](design/application-framework.md).
  The plan is not built. It starts from this widget host and from the MCP App
  mount, and it reuses the [access grant](design/access-grants.md).
- Subagents are the desktop window's vertical for the agents a conversation
  puts to work ([ADR 329](adr/todo/329-subagents.md)): `src/desktop/subagents/`
  (its map is `index.ts`) owns the child as the panel shows it
  (`model/subagent.ts`, taglines in `model/tagline.ts`), the read-only source
  and the join of several (`application/ports.ts`), what the widget answers
  (`application/widget-state.ts`), and which child a conversation's panel
  shows (`application/selection.ts`, reached from outside through
  `useOpenSubagent`). The sample source
  (`adapters/in-memory/sample-source.ts`) fills the retry-budget sample on
  the injected clock and is joined under `sample` from composition only
  while the sample workspace is in use; a window on another source keeps an
  unread source and does not register the plugin. The panel (`ui/`) is the
  native `subagents` widget: a list and a read-only transcript, in a pane
  and in the window, and the conversation's subagents in its pane header
  (`SessionAccessory`, drawn by the workspace's slot). Counts live in
  `src/desktop/model/counts.ts`. The preview is the window preference
  `useSubagentsPreview`, offered under Settings › Advanced › Experimental.
- What a person does with an artifact in the Library
  ([contract](../design/features/desktop/library-actions.md)) is
  `src/desktop/library/`, whose map is `index.ts`. `model/library-place.ts` owns
  where the Library is, `model/library-folders.ts` what is drawn in which folder
  and what a finished move did, and `model/library-where.ts` what a row says
  about its place. `application/ports.ts` is the folder port, with its stand-in
  in `adapters/in-memory/`. `LibraryProvider` gives a window its folder source,
  chosen in `src/desktop/dependencies.ts`, and `openLibrary` opens the Library
  from another part of the window.
- A window's end of a live document
  ([contract](../design/features/desktop/live-doc-session.md)) is
  `src/desktop/live-docs/`. `model/delivery.ts` owns when to save,
  wait or join again. What is not saved yet is in the sync engine's queue on this
  computer's disk (`@nessalabs/nessa-sync-web`), which
  `adapters/window-storage.ts` opens and `adapters/crypto/typing-lock.ts`
  locks. `adapters/gateway/courier.ts` sends what closed windows left.
  Opening one without a connection
  ([contract](../design/features/desktop/live-doc-offline.md)) is
  `adapters/gateway/kept-copy.ts` over the engine's copies,
  `adapters/storage/kept-docs.ts` for names and unused writer numbers,
  `adapters/host/person-keys.ts` for the key in the keychain, and
  `adapters/gateway/rechecks.ts`, which asks the gateway what may stay.
  `adapters/gateway/standings.ts` says whether a gateway is still set up here, and
  `adapters/gateway/forgetting.ts` deletes what is kept of one that is gone.
  `src/desktop/library/model/library-kept.ts` makes the Library's rows of it.
  `application/ports.ts` is `DocSession`, what a live editor reads.
  `adapters/gateway/` carries it over `client.docs`, and `testing/` has a gateway
  and windows in memory. `model/shown.ts` owns what a
  view shows of a live document
  ([contract](../design/features/desktop/live-doc-view.md)), `ui/use-live-doc.ts`
  follows it, and `ArtifactDocument` in the workspace draws it.
  `adapters/in-memory/sample-docs.ts` fills the sample window.
- What the desktop's Nessa Cloud screens read is two verticals
  ([contract](../design/features/desktop/cloud-contract.md)).
  `src/desktop/publish/` owns published pages and `src/desktop/cloud/` owns
  copies, the account key and usage (each one's map is `index.ts`): pure models,
  the ports in `application/ports.ts`, and stand-ins in `adapters/in-memory/`.
  `cloud/model/held.ts` owns what a screen holds of one port, the last value and
  the one open change, and `useHeld` (`cloud/ui/cloud-sources.tsx`) is how a
  screen uses it. The checks every adapter keeps are in `cloud/testing/` and
  `publish/testing/`. The [Share box](../design/features/desktop/share.md) and a
  page's settings are in `publish/ui/`: `publish/model/share.ts` picks the screen
  for a standing and the next step to private, `openShareBox` opens the box from
  anywhere, and the sidebar's view says which page's settings the Library shows.
  An agent's question before it publishes is an approval drawn by
  `workspace/ui/transcript/publish-ask-card.tsx`. No gateway adapter exists yet, so
  `DesktopDependencies.cloud` is absent outside the sample window, which opens
  each state with `?cloud=<state>`.
  "Who can unlock my things", opening things on a new computer and approving one
  ([rules](../design/features/desktop/who-can-unlock.md)) are
  `src/desktop/account-key/`: pure models of what each standing says and offers,
  the Settings row, and `AccountKeyApprovals`, which draws a waiting approval over
  the whole window.
  The screens for building an app together
  ([rules](../design/features/desktop/building-together.md)) are in
  `publish/ui/builders/`: the Builders tab, the draft strip, the two-changes box
  and the copy box. What they may publish, and over which change number, is
  decided in `publish/model/building.ts`. Their Lightbox states and
  `building-preview.html` draw from `publish/ui/builders/fixture/`.
- `github-issues-preview.html` draws the GitHub issues page from
  `github-issues/fixture/`. The page makes its own feed adapter when it opens
  (`github-issues/ui/use-github-feed-gateway.ts`), so the window starts without it.
- The desktop model picker stages a selection for the next message.
  `workspace/model/model-choice.ts` defines the target, request identity and
  usable selection check shared by the subscription and Retry.
  `adapters/store/session-commands.ts` captures the target on admission and
  drains waiting messages in order. `adapters/store/model-commands.ts` chooses
  the method at first dispatch and settles the matching attempt. A stale
  selection refusal makes Retry refresh the existing conversation subscription.
  Team chats get the target from `adapters/store/profile-commands.ts` and bind
  the profile before submission. `model-commands.test.ts` exercises ordering,
  removal and retry.
  In `adapters/gateway/gateway-source.ts`, each pending read owns its snapshot
  requirement across subscription replacements. `gateway-source-usage-limit.test.ts`
  checks overlaps between preference and selection reads.
  `workspace/ui/decisions/decision-answers.tsx` owns answers across
  the per-chat dialog, viewer and issue entry. Its `useRetryMessage` routes
  an owner answer from the transcript, overview or profile picker through the
  same provider. The outbox keeps the original ask ID and records when delivery
  is uncertain. `observeAnswerDelivery` in `adapters/store/session-commands.ts`
  watches the outbox through direct send, queueing and Retry. The first receipt
  or matching transcript retirement triggers the provider’s decision read.
  `verification/eval/desktop/stories/model-selection-rows.ts` checks waiting
  and retry rows, replacement questions and handoff dividers in Chromium and WebKit.
- The desktop composer's draft is typed in one of two elements, both marked
  `data-composer-field` and owned by `src/desktop/ui/composer-field.tsx`: a text
  box, until the editor that draws pills (`composer-editor.tsx`) has loaded, and
  then that editor. The change waits until it cannot be noticed: nobody has
  focused or scrolled the box yet, or its message was just sent and it has the focus. Focus goes along only in the pane in
  front (`FrontPaneContext`, answered by `workspace/ui/panes/pane.tsx`). Styles, focus and stories find the field by that mark, never
  by its tag. The words that become pills are listed once, in
  `src/conversation/ui/composer-chips.ts`, for the window and the panel.
- The desktop composer's Send and Stop controls have separate DOM identities
  (`src/desktop/ui/composer.tsx`). A gesture that began on one cannot invoke
  the replacement action after a source phase change; the unsent draft stays.
  `composer-action-lifetime.test.tsx` checks both directions and activation
  of the current control under StrictMode. The replayable native-pointer,
  keyboard and focus regression for Chromium/WebKit lives beside its synthetic
  evidence in `docs/reviews/evidence/composer-action-identity-1000/` while the
  shared verification tree is held unchanged.
- The shared desktop light's fixed grain tile lives in
  `src/desktop/ui/ambient-grain.png`, drawn by `.desktop-grain` in the desktop
  stylesheet. It is pre-rendered to keep SVG turbulence out of runtime raster
  work (#370); `verification/eval/desktop/stories/desktop-smoke.ts` checks its image
  format, tile size and compositing in Chromium. The two drifting washes are the
  same idea (#1249): `DesktopAmbient` (`src/desktop/ui/ambient-light.tsx`)
  paints each once into a small texture and the stylesheet scales that
  texture by the drift, so WebKit does not re-blur a full-window gradient
  on every frame. `ambient-overview.ts` checks the overview still finishes
  inside its 10s wait.
- Split panes are a module of the desktop window's, not of the workspace:
  `src/desktop/split-panes/` (its map is `index.ts`) owns the pane layout, its
  sizing, drops and the drag's phases (`model/`, pure), the port a host
  implements (`application/ports.ts`, `SplitPanesSource`), the drag, FLIP and
  Tab order and the names a host may see of the page (`adapters/dom/`,
  `marks.ts`), and the grid and its stylesheet (`ui/`). A host supplies one
  source that reads its layout and carries out every change through its own
  commands, and spreads the grid's `frame` on its own pane root; the
  workspace is that host (`adapters/store/split-panes-source.ts`,
  `ui/panes/pane-grid.tsx`); its flight duration is composed in `styles.css`.
  `flip.test.tsx` covers the zero-duration path and interrupted-flight cleanup;
  `drag.test.tsx` covers preview retirement on that path. Other modules import the barrel, any of the pure
  model's files (a model or use case, which may not import React, must), and
  — from a test — `split-panes/testing`; split panes import no host, only the
  four desktop shared parts the rule names (motion, reduced motion, hold
  still, the resize edge).
  `scripts/architecture/split-panes-boundary.mjs` refuses the rest, in every
  form of import it reads (named, side-effect, `import()`, `vi.mock`,
  `vi.doMock` and `vi.importActual`/`vi.importMock`; not `require()`, path aliases or
  specifiers built at runtime, which the source does not use); a test may
  still read a stylesheet's text by URL.
  A name of the page's a host writes out whole, or reads through `dataset`,
  is held to the published ones by `src/desktop/styles.test.ts`; one built
  at runtime is not read. The resize edge that the grid and the side
  columns share is the desktop's (`src/desktop/ui/resize-edge.tsx`). See
  [adr/done/253-split-panes-component.md](adr/done/253-split-panes-component.md).
- A preview offered under Settings › Advanced › Experimental is a window
  preference that decides only whether the window offers a way in; the
  feature itself lives in the vertical that owns it, as the Agents overview —
  a preview once, always offered now — lives in the workspace.
- Design-system components are consumed, not wrapped "just in case". A wrapper
  with no behaviour is a layer that only forwards.
- Decisions live in `model/` and `application/` and are tested as plain
  functions; rendering is tested as markup through `react-dom/server`. An effect
  that only React can run — one host call per mount, focus placement, cleanup
  on unmount — is tested in a file that opts into the DOM with
  `// @vitest-environment jsdom`, mounts with `react-dom/client` and React's own
  `act`, and wraps in `StrictMode` because `main.tsx` does. The global test
  environment stays `node`: the CI gateway harness copies `vitest.config.ts`
  with a fixed dependency list, and every other test needs no DOM.
  `src/onboarding/ui/use-setup-handoff.test.ts` is the example.
- Host-window interaction goes through one seam (as it already does), so the UI
  runs in a plain browser with the seam no-oping. Keep that property: it is what
  makes design work fast, and it is a real architectural boundary, not a
  convenience.
- Persisted UI preference is state with an owner. The frontend owning the
  surface choice and the tray reflecting it — rather than the tray owning it —
  is the right direction; keep new preferences pointing the same way.
- Frost is a host concern. macOS uses a native effect view; Linux and the
  browser use CSS. The shell picks via `data-host`, it does not reach for
  `backdrop-filter` on the macOS Tauri window.

The state gallery is [Lightbox](https://github.com/nessalabs/lightbox), served
only by the dev server at `/__lightbox/`. Each feature's states sit beside its
code as `*.states.tsx`; `src/desktop/lightbox.setup.tsx` names the themes,
layers and inventory, and `src/desktop/lightbox/` holds what the state files
share: driving the sample window (`window.ts`, shortcuts read from
`workspaceShortcuts`), the failure reasons split by the startup screen
(`reasons.ts`), and the inventory the coverage report counts against
(`inventory.ts`). `npx lightbox coverage` and `npx lightbox shoot --layers` run it.

## Dependency composition

Use the [typed DI foundation](design/dependency-injection.md). TypeScript constructs
one dependency scope in `main.tsx`, injects effects into Redux thunks, and shares
its session handle with the lifecycle. The desktop window does the same in
`src/desktop/main.tsx`, from `src/desktop/dependencies.ts`, for its own store.
Rust composes `RuntimeDependencies` in
`CompositionRoot`; application-owned traits define replaceable effects. Extend these
patterns for actual backend integrations without adding a service locator.

## Agent SDK foundation

`crates/nessa-sdk` is the front of five crates, one per layer or adapter, and
re-exports them under one set of paths. Each groups its source and tests by feature. The
[crate module map](../crates/nessa-sdk/README.md#ddd-layers) is the detailed source
index; the [execution guides](../crates/nessa-sdk/docs/agent_execution/README.md)
own current lifecycle and API contracts.

| Location under `crates/` | Responsibility |
| --- | --- |
| `nessa-agent-domain/src/common/value_objects/` | Shared validated dates, URLs, and token limits. |
| `nessa-agent-domain/src/model_metadata/`, `nessa-agent-domain/src/effective_capabilities/` | Model catalog invariants and immutable admission capabilities. |
| `nessa-agent-domain/src/agent_execution/` | Sessions, execution ordering, tools, permissions, prompts, and the subagent lifetime graph; DDD roles beneath each feature. |
| `nessa-agent-engine/src/agent_execution/agents/` | Public Agent, scheduling, submission retry recovery, and one lifecycle owner for work generations, active work, and shutdown. Resumption saves `InvocationRecord::resumed_from` atomically with admitted successor input; persistence validates its preceding resumable source and exact binding through that same resumption owner before publication or restoration. The retained admission fact is independent of current eligibility; observation, submission retry following and live/historical owed supersession consume the canonical-link decision. Ordinary input never supplies that owner fact; `conformance/resumption/canonical_admission.rs` exercises actual caller-created collisions and restoration. An installed owned lifetime seals descendant admission; `Agent::close` stays attachment-only. |
| `nessa-agent-engine/src/agent_execution/subagents/` | Ownership coordinator for admitted child attempts, retained cleanup owners and tree drains. `publication.rs` owns audit eligibility and durable projection through the write fence; `root.rs` owns admission through ID delivery and unclaimed-result reconciliation. Domain graph and actual Agent gates own lifecycle and runnable admission. Stage-specific publication semantics live in the [ADR329 audit-eligibility table](adr/todo/329-subagents.md#sdk-audit-eligibility-and-owned-root-delivery-628). `supervision.rs` contains injected effect phases after Ready capture; first-owner drain generations and bounded debt follow the [owned settlement table](adr/todo/329-subagents.md#owned-settlement-and-supervision-625-646-649). |
| `nessa-agent-ports/src/agent_execution/providers/` | Injected execution ports and operation capabilities. |
| `nessa-agent-engine/src/agent_execution/hooks/` | Typed invocation callbacks, and running them within a deadline and a thread limit. |
| `nessa-agent-ports/src/agent_execution/agents/` | `AgentError` and the values it holds, which failure can pass (`faults.rs`), attachment phase and failure, and how saved history says a turn is owed or continues another (`saved_turns.rs`, `saved_resumption.rs`). |
| `nessa-agent-ports/src/runner.rs` | What states that the engine did something: evidence constructors and the controls of a provider session. `nessa-sdk` does not offer it. |
| `nessa-agent-engine/src/agent_execution/sessions/` | `SessionManager`: the local session, its writer lease and its retained attachment. |
| `nessa-agent-ports/src/agent_execution/sessions/` | The storage port and its lease, backend-issued load/save bindings and immutable semantic units in `storage/save.rs`, the name of one lifetime of a stream in `storage/stream_incarnation.rs`, snapshot evidence mapped through domain history rules, agreement between an agent turn's initiation and message sender (`authorship.rs`, at admission, incremental input folding and restoration), which apps a message may name (`app_sources.rs`: an MCP tool call of an earlier turn, asked at admission and of restored history), where a steered message stands in its target turn (`steering_position.rs`: target and offset taken at admission and read from saved history in one place), the validated committed transcript state/fold and retained allocation accounting, and the injected streaming commit clock port. `contract_tests.rs`, behind the `contract-tests` feature, holds what every session store promises; nessa-session-store runs it on memory and SQLite, and nessa-postgres on Postgres. |
| `nessa-agent-ports/src/agent_execution/executions/`, `permissions/`, `tools/` | Domain coordination, weak permission authority carriers, attributed decisions, and observation/review projections. |
| `nessa-acp/src/`, and `vendors/` in it | Shared transport lifecycle, and one module per provider for its own configuration and tool translation. Verification shared by more than one provider moves up out of `vendors/`, as ordered session configuration did once Codex and Opencode both needed it. |
| `nessa-mcp-client/src/` | The MCP client: server connections over stdio and HTTP, stand-ins for the tools a harness calls, reading and verifying a server's skills, and app resources. |
| `nessa-mcp-protocol/src/` | What Nessa's own MCP servers answer, with no I/O: the protocol revision (`versions.rs`, also what the client speaks) and the skills methods (`skills.rs`). |
| `nessa-agent-ports/src/agent_execution/mcp_servers/` | What the ACP and MCP adapters both say about MCP servers, below both of them: a configured server and what it may be started with (`server.rs`, `launch.rs`), a remote one and its authorization and HTTP ports (`remote.rs`, `authorization.rs`, `http_exchange.rs`), the gate on a session's calls (`gate.rs`), a tool list read page by page (`listed.rs`), why talking to a server failed (`error.rs`), a grant and the sessions registered under it (`owner.rs`), the ports the client's callers hold (`ports.rs`), and an in-memory client for their tests (`fake.rs`, `test-support`). |
| `nessa-session-records/src/` | What saved session records say, with no database: `physical_record.rs` holds the stream identity, record schema and size limit; `record_streams.rs` is the port through which a program finds, opens and waits for a record stream (`RecordStreams`, `OpenRecordStream`) and hears of a commit (`CommittedChanges`), implemented in `nessa-session-store/src/record_streams.rs`; `stream_fact.rs` cuts one fact into records and puts it together again; `save_group.rs` owns the shared unpublished-unit/completion lineage codec; `snapshot/` serializes explicit evidence; `transcript.rs` folds records into a transcript, with chunked semantic checkpoints. |
| `nessa-session-store/src/` | Memory snapshots, SQLite semantic record persistence, physical source construction, bounded terminal-discovery progress for sync-engine, shared read/write admission and shutdown ownership, the Tokio streaming commit clock adapter, and the ownership snapshot file `ownership.sqlite3`: `nessa-local-storage::physical_operation` owns physical admission and captured cleanup, with an independent Worker per adapter; sibling `ownership/tests.rs` holds queue, cancellation, poison and runtime watchdog regressions; `ownership/settlement.rs` owns the strict typed close-proof/Completion codec and `ownership/tests/settlement.rs` its real reopen and contradiction cases. |
| `nessa-acp/src/json_rpc/`, `nessa-acp/src/process.rs`, `nessa-agent-ports/src/model_metadata_json.rs` | Framing, process supervision, and model catalog parsing. |
| `nessa-agent-ports/src/clock.rs` | The clock every ACP protocol deadline is measured on: `RuntimeClock` from composition, and `clock/manual.rs` (feature `test-support`) in tests, which moves only when the test moves it. |
| `tests/` in each crate | Matching invariant, public orchestration, and storage boundaries. SDK ownership publication interleavings use independent audit gates in `nessa-agent-engine/tests/application/agent_execution/subagents/publication.rs`; pure targeted-discard and absence-token correlation cases remain in `nessa-agent-domain/tests/domain/agent_execution/ownership.rs`, with `ownership/{settlement,settlement_relationships}.rs` children for bounded debt, Completion and retained-history refusals. Public `subagents/{supervision,effects,transfers,settlement,inflight_absence}.rs` children cover effect faults, Ready capture, immutable generations and live admission exclusion. Public ownership SQLite proof/Completion refusal lives in `nessa-session-store/tests/session_storage/ownership_settlement.rs`. Public memory binding/retry/reset observations live in `nessa-session-store/tests/session_storage/memory.rs`; `record.rs` owns public writer/watch/interruption/retry cases, `record_source.rs` owns publication/restored-extension cases, `discovery.rs` owns bounded query ordering/physical faults, `save_group.rs` owns emitted checkpoint contradictions, and `contract.rs` runs the port's shared contract on memory and SQLite. Their boundary fixture module constructs exported immutable data and obtains actual producer receipts. All are rooted from the external public storage integration module; the inherited internal discovery fixture remains separate. ACP tests live in `nessa-acp/tests/acp/` and are included by the library through a test-only path declaration to exercise crate-private controls; Python handlers stay beside those contracts under `fixtures/`. |

Composition chooses models, provider configuration, storage, and the required
permission audit sink. Agent owns admitted work; UI adapters and gateway code call
its application contracts. Keep provider JSON, clock reads, filesystem access,
and processes out of the domain. Do not create empty counterpart modules or split
a live session's tool/permission consistency boundary into independent aggregates.

## Identity and access library

The auth pairing producer keeps invitation/consent values in `domain/pairing/`, orchestration and receiver/private-state ports in `application/pairing/`, and OPAQUE/TLS/private storage in `adapters/pairing/`; the local registry pairing module owns persistence and device proof verification. Its owning tests remain beside the adapters and domain fixtures under `tests/domain/pairing/`. Design: [device pairing](design/auth/device-pairing.md); a peer gateway enrolls through the same flow under its own consent class and principal kind ([peer gateways](design/auth/peer-gateways.md)). The immutable peer-only same-person choice belongs to those consent values. `domain/pairing/value_objects/person_link.rs` validates attribution against exact credential, enrollment and original revocation evidence; `application/pairing/person_links.rs` exposes the effect/source ports. The registry's `pairing/person_links.rs` supplies a coherent serialized cut, and `nessa-conversation-stores/src/infrastructure/store/person_links.rs` owns the separate grant-file link and audit transaction, restart repair and consumed-removal receipts. `store/grant_database.rs` owns the production `<namespace>/access-grants/access-grants.sqlite3` path and version/shape validation for live and read-only snapshot openers; `grants.sql` owns the current schema. Root binds cleanup independently of native listener and agent configuration. Focused regressions live in `tests/device_pairing/infrastructure/person_links.rs`, composed-process `tests/device_pairing/mounted/same_person.rs`, retained peer `tests/peer_gateways/same_person.rs`, `tests/conversation/grant_database.rs`, backup `tests/backup/deletion.rs` and auth `tests/domain/pairing/person_link.rs`.

The native server consumer is the `crates/nessa-device-pairing/` crate. `application/`
holds the owner use cases (`owner.rs`), approval through to an issued credential
(`activation.rs`), cleanup of ended stages (`cleanup.rs`), the receiver port
(`receivers.rs`) and the device status query (`read_status.rs`), whose
projection is `nessa_protocol::pairing::DevicePairingStatus`. What both ends of
a native connection run on is `crates/nessa-protocol/src/pairing/`: the pure
JSON codec (`wire/`), the length-prefixed frame reader both phases use
(`frames.rs`), enrollment framing (`enrollment_channel.rs`), the protected frame
bounds (`limits.rs`), and the deadline-and-wake socket with its shutdown
wake-ups and worker-fault mapping (`socket/`), which reads the monotonic
`nessa_protocol::clock::Clock`. `infrastructure/` holds the protected
product phase after an `openProduct` envelope (`protected.rs`), the gateway runtime
(`runtime.rs`, with the single code-registration worker in `registration.rs`),
connection workers (`connection.rs`), the listener, gateway identity
restore, `owner_commands.rs`, the owner-only handle the
product socket holds, and `owner_admission.rs`, the lease every owner command
holds until shutdown drains it. The crate's `tunnel/` is the public URL a
paired device reaches the gateway through. `alerts/` keeps which alerts a
paired phone asked for, and `phone_alerts.rs` in `nessa-gateway-machines` answers its
calls; [its rules](../design/features/gateway/phone-alerts.md). The receiver port over the
conversation context's `LocalReceiverAuthority` is
`crates/nessa-server/src/composition/conversation_receivers.rs`, so the
conversation crate does not depend on enrollment. The native device client is
`crates/nessa-client-core/src/pairing/client.rs`; the gateway links it for a
peer gateway's side, and gateway tests consume it.
The owner product methods are `nessa-gateway-machines/src/device_linking/`, the
`pairings.waitingChanged` forwarder loop (retry on a passing read failure, stop on
refusal or a closed connection) is `nessa-gateway/src/product/pairing_waiting.rs`, and the
product session over a protected native connection is
`nessa-gateway/src/product/native.rs`; mounting is
`nessa-server/src/composition/native_pairing.rs`, only when `config.json` names a
native listen address. Public tests are under
`nessa-server/tests/device_pairing/infrastructure/`, the owner routes in
`tests/device_pairing/owner_routes.rs`, activation and cleanup in
`tests/device_pairing/infrastructure/activation.rs` and the composed process in
`tests/device_pairing/mounted.rs` (with `product_client.rs`), all registered by
`tests/native_enrollment.rs`, which also registers the protected sessions in
`tests/device_pairing/infrastructure/protected.rs`; the protected connection's
write-wakeup unit test is the crate's `tests/protected_waker.rs`;
codec tests are `crates/nessa-protocol/tests/pairing/wire.rs`, the
frame reader's unit tests are `crates/nessa-protocol/tests/pairing/frames.rs`, the
socket stream's unit tests are `crates/nessa-protocol/tests/pairing/socket/deadline_stream.rs`
and owner admission's are the crate's `tests/owner_admission.rs`;
composition startup and shutdown tests are `tests/composition/native_pairing.rs`.
An account introduction (a phone of the signed-in Nessa Cloud account pairing
without a code) is `application/introduction.rs` (`IntroducePhone`, with the
`IntroductionVerifier` and `IntroductionAudit` ports) over auth's
`application/pairing/introductions.rs` and the registry's
`adapters/local/registry/pairing/introductions.rs`; `runtime.rs` binds it and owns
the introductions-changed generation that `product/socket/forwarding.rs` turns into
`pairings.waitingChanged`; `infrastructure/machine_name.rs` is the host name the
announcer and the Nessa Cloud directory share. Its tests are
`tests/device_pairing/infrastructure/introduction.rs` and the end-to-end
`tests/device_pairing/account_introduction.rs`
([ADR 2111](adr/todo/2111-account-introduced-phone-pairing.md)).
Design: [device pairing](design/auth/device-pairing.md#native-enrollment-consumer-b1),
[owner routes and mounting](design/auth/device-pairing.md#owner-routes-and-mounting-slice-2a)
[activation and credential delivery](design/auth/device-pairing.md#activation-and-credential-delivery-slice-2b)
and [protected reads](design/auth/device-pairing.md#protected-reads-over-the-native-channel-slice-3).

The dialing side of a peer gateway is its own crate, `crates/nessa-peer-gateways/`.
`infrastructure/records.rs` keeps one private record per peer under
`peer-gateways/` and is the enrollment client's store for one enrollment
(`PeerSlot`), naming the gateway's own native key without copying it;
`infrastructure/commands.rs` holds the owner's enroll, list and forget, which
hand their evidence (`application/`, the `PeerAudit` port) to
`infrastructure/audit.rs`, one private file per record under
`peer-gateways-audit/`, and dial through the `PeerConnector` port, whose
TCP adapter is `infrastructure/connector.rs`. `infrastructure/poller.rs`
reads each kept peer's pinned status and what it granted, into a retained
cache beside its record, through `nessa-client-core`'s public `retained`
module, up to `READS_AT_ONCE` peers at once. It scans the peer records
when they change and on the poll interval, not on every tick of a read in
flight. Each cycle holds that peer's
turn; `peerGateways.remove` and `peerGateways.setRelay` take that turn back by stopping that
peer's cycle. `peerGateways.add`, `peerGateways.remove`, and `peerGateways.setRelay` share the
record set, and a command that cannot take it does not stop a read.
Every change a cycle makes is audited through
`PeerCommands::poller_changed`. The
product methods are `nessa-gateway-machines/src/peers`, composed beside native
pairing in `composition/native_pairing.rs`, which starts and joins the poller.
Server tests are `tests/peer_gateways/enroll.rs` and the two-process case in
`tests/device_pairing/mounted.rs`, both registered by `tests/native_enrollment.rs`,
the two-gateway read in `tests/composition/peer_reading.rs`, and the
poller's cadence, the ended cause it keeps when a stop wins the status
wait, and the record of that cause, in the crate's `tests/poller.rs`.
Design: [peer gateways](design/auth/peer-gateways.md#the-dialing-side),
[reading a peer](design/auth/peer-gateways.md#reading-a-peer).

What a machine has (`MachineProbe`, its CPU, memory, disks and GPU) is read by
`nessa-gateway-machines/src/devices/infrastructure/machine.rs` for `machines.getOverview`. The
environment role this binary once had (`nessa env serve`, `env dial`, `env
grant`, its lease protocol and host installer) is retired: every gateway runs
only its own agents ([ADR 1417](adr/todo/1417-gateways-everywhere.md)).

`crates/nessa-auth` is a workspace library with provider-neutral identity,
directory, and offer use cases over `crates/nessa-auth-ports`. See its
[module and collaboration guide](../crates/nessa-auth/README.md).
`crates/nessa-auth-pairing` holds device pairing (`domain/pairing`,
`application/pairing`, `adapters/pairing`) and organization statement signing
(`adapters/org_statement`).
`crates/nessa-auth-adapters` (`layer: "adapters"`) holds the local credential
registry (`local`), embedded Cedar policy evaluators (`cedar`), and offer
policy evaluator (`offer_policy`); only composition (`nessa-server`) depends on
it in production, and it accesses internal store helpers gated behind
`nessa_auth::for_stores` and `nessa_auth_pairing::for_stores`. `nessa-gateway/src/product` owns the guarded wire
profile; composition injects its providers. See
[local authentication](adr/done/0010-local-authentication.md). Hosted identity
providers remain future adapters.

Today the product socket and read-access adapter classify manifest method strings
separately for handler routing, response capacity, execution capacity and paired admission, with
fallbacks for some choices. [ADR 921](adr/todo/921-close-product-method-classification.md)
proposes generated closed method identity and one exhaustive gateway-owned plan
([source catalogue and migration](design/product-method-classification.md));
it is not implemented, and the manifest remains the owner only of wire names,
parameter shapes and requested grants.

`application/credential_registry.rs` owns the secret-free refusal facts and
audit port for a registry authority file that cannot be trusted. The local
registry adapter keeps one content-validation path and translates
private-storage refusals at the same open boundary: it reports the exact path,
the registry-or-lock role, and a bounded syntax, schema, invariant, size, or
storage fault and never rewrites the rejected file. The application derives the
role-specific preserved transition, so a lock refusal does not claim registry
state was read. `adapters/local/registry_refusal_audit.rs` records the target,
before/after meaning, cause, and known initiator outside the untrusted registry.
It creates and publishes only beneath the verified auth root, syncs each parent
after creating its child on Unix, applies the Windows guarantees described
below, and reports a sink failure beside the primary fault.
Server composition supplies whether the open came from gateway startup,
automatic provisioning, or an explicit local command.

`crates/nessa-agent-credentials` is the smaller pure domain consumed by the
gateway credential-source adapter and desktop credential writer. It owns
the immutable validated credential text, API-key/OAuth meaning, the explicit
Claude/OpenCode credential identity, and the durable stage/instance namespace.
It owns no keychain, environment, provider, serialization, or filesystem code;
the gateway keeps those effects behind its own application port. See the
[crate map](../crates/nessa-agent-credentials/README.md).

`crates/nessa-local-storage` owns native OS private-file mechanics shared by the
local auth, SDK session storage, and desktop credential adapters. It has no auth/domain policy
or Tauri dependency; callers inject the resulting adapters through composition.
Its default-off `physical-operation` feature owns shared Tokio admission and
captured-cleanup lifetime in `src/physical_operation.rs`. SDK/server adapters own
independent Worker instances and their typed port conversions. Central mechanic
tests live beside that source; source-included test-only capture/OS fixtures live
in `tests/support/physical_operation.rs`.
Each primitive comes in two forms: a path-based one for a directory whose whole
path the caller trusts, and a `_beneath` one that walks a relative path down
from an already-verified root, refusing anything that is not a private
directory of this user's and never following a symbolic link. A caller whose
tree can be written to by anything else uses the second.
`create_directory_exclusive` creates one new private directory and leaves an
existing path in place. `create_private_directory_tree_beneath` establishes a
nested private tree one name at a time. Unix syncs each parent before descent and the final leaf before
success. Windows revalidates the anchored tree because it has no directory-fsync
equivalent; sinks flush record files before atomic publication. The
[storage owner](../crates/nessa-local-storage/README.md) documents native
publication and flush semantics.
`PrivateDirectory` is the narrower retained-authority API for a store that scans,
locks, opens, and publishes repeatedly in one directory. It preserves the original
root, directory chain, and native identities; each enumeration owns an independent
non-atomic cursor, and every file operation takes one native component. Exclusive
publication refuses occupied names; replacement atomically replaces a name or
publishes an absent name. Both return the still-open destination handle. A failure after
rename retains that published fact separately from its failed acknowledgement, while
a pre-rename cleanup failure stays separate from the primary failure. On Unix the
caller must hold its stable lock across each residual leaf check/effect interval; on
Windows non-delete-sharing handles pin the directory chain. Binding checks are
acknowledgement checkpoints rather than continuous attachment. Windows `sync` only
revalidates binding and does not claim directory durability or arbitrary power-loss
survival. See the [local-storage module map](../crates/nessa-local-storage/README.md#module-map)
and [retained publication design](design/retained-directory-publication.md).
`PrivateDirectory::open_root` retains an existing caller-trusted private root;
`open_directory` carries that captured ancestry into an existing child. Backup
verification uses these read/search acquisitions for manifest reads, enumeration
and body access, including cuts without a records directory. Neither acquisition
creates storage or repairs permissions.

On Unix, `create_private_directory_path` and `PrivateDirectory::open_path` retain an
absolute private store through ordinary locator ancestry. System and account
ancestors may use normal read and execute modes when they are owned by root or the
current user and are not group/other writable; the private leaf remains owned by
the current user at mode `0700`. Creation, parent synchronization, traversal, and
later binding checks all use directory handles without following links.

`crates/nessa-data` is where every context keeps its tables. `src/local/` opens
one private SQLite file: a private directory and file through
`nessa-local-storage`, foreign keys, a rollback journal synced in full,
`secure_delete`, optional encryption, and the context's schema at the version its
definition states. `src/sql/` is `SqlStore`, one fenced store written once for
SQLite or, with the `postgres` feature, Postgres. Both bring an older store
forward by the steps its schema carries and refuse any other version. The
crate owns no context's tables; each context owns its schema and its steps. See the
[data crate](../crates/nessa-data/README.md),
[its rules](../design/features/gateway/data-crate.md) and
[ADR 196](adr/done/196-conversation-metadata-database.md).

`crates/nessa-protocol` is the contract between the gateway and its clients:
what both ends of a gateway connection agree on and nothing only one end does.
It holds the wire frames and generated payloads (`protocol/`), the product
contract's close policy (`product_contract/`), the handshake rules and the capped
read encoder (`product/`), native pairing framing, codec, channel and
socket (`pairing/`), and the monotonic `Clock` port (`clock.rs`). The conversation read model is
[`nessa-session-view`](../crates/nessa-session-view/README.md), and agent names are
`nessa-types`. `nessa-server` depends on it; it depends on neither the gateway nor
any client. See the [protocol crate](../crates/nessa-protocol/README.md) and
[ADR 483](adr/done/483-protocol-and-client-core-crates.md).

`crates/nessa-gateway-endpoint` owns the bound local endpoint, per-process
identity, application publication/discovery ports, and private-file adapters.
Its immutable domain values live under `domain/value_objects/`: `endpoint.rs`
validates the listener and process identity, while `advertisement.rs` enforces
agreement between that endpoint and optional desktop-managed identity. Tests
mirror those responsibilities under `tests/domain/value_objects/`.
File adapters require an already-created, current-user-private data root and
resolve the stage and instance namespace beneath that root without following
links. Server credential provisioning establishes that root on a new install;
an existing permissive or redirected root is refused.
Server composition publishes the actual listener address atomically beside
`gateway.log`; local Rust clients accept it only when every identity field agrees
with a bounded unauthenticated `/health` response. This correlation rejects stale
and mismatched listeners but is not authentication. `nessa-server` and the desktop
host compose the shared ports without depending on one another, and the Node
client is held to the same canonical record by the cross-runtime fixture in
`protocol/fixtures/gateway-endpoint.json`.

Workflows ([rules](../design/features/gateway/workflows.md)) are three crates.
`crates/nessa-workflows-core` has the values, what is missing from a workflow, which
way a run goes, the life of a run and when a workflow starts by itself (`schedule.rs`),
with no I/O. `crates/nessa-workflows` has the use
cases: `application/workflows.rs` is what a caller may do, `tending.rs` keeps each open
run going, `step_work.rs` does one step, `scheduling.rs` starts what is due, and `engine.rs`, `store.rs` and the `Scripts`
and `Agents` ports in `step_work.rs` are what it needs from outside.
`crates/nessa-workflows-keel/src/infrastructure` fills them: `keel/` drives
[keel-rt](https://github.com/nessalabs/keel-rt) and its alarms, `sql/` keeps workflows, when each is due, runs and the
engine's state in one database, and `scripts/` runs a script in a process of its own
(`src/bin/run_script.rs`). `crates/nessa-gateway-work/src/workflows` answers the
`workflows.*` and `workflowRuns.*` calls, asks agents through the conversation
service, asks there what the maker of a schedule may do (`makers.rs`), and gives agents the `nessa-workflows` tools (`tools.rs`); and `crates/nessa-server/src/composition/workflows.rs` wires it. The page is
the plugin in `packages/nessa-client/examples/workflows`: `app/desk.ts` holds its state,
`app/follows.ts` keeps it up to date by following the list, the runs and one run
(`crates/nessa-gateway-work/src/following/workflows.rs` tells them),
`app/writers.ts` asks an agent to write and follows its chat, `app/model` is pure and `app/screen` draws.

`crates/nessa-simulators` uses the iOS simulators of this Mac
([rules](../design/features/gateway/simulators.md), #2978). `domain/` holds the
values and the order of a list; `application/simulators.rs` lets one thing
happen at a time on one simulator, and a stop cut in. The programs it needs are
behind the ports in `application/ports.rs`, and `crates/nessa-simulators-apple`
runs them: `xcrun.rs` asks Apple's Simulator which there are, turns them on
and off and takes a small picture of one, `start_screen.rs` tells Apple's start screen from any other, `node_helper.rs` runs one Node program for each simulator in use, and `picture.rs`
reads the live picture from it. What a Mac lacks and how Nessa installs it
([rules](../design/features/gateway/simulator-setup.md)) is in
`application/installs.rs`, over `xcode.rs` (which Xcode is used), `xcrun.rs` (iOS
and a phone) and `serve_sim.rs` (serve-sim from npm, by its hash); `mac.rs` puts
the programs together.
That program is `packages/simulator-helper`, built into `helper.mjs` there by
`pnpm --dir packages/simulator-helper build`; it
reads the screen and does input through serve-sim, which it loads from a folder.
`crates/nessa-gateway-simulators` answers the `simulators.*` calls
and keeps the record of each turn on and off and each install, and
`crates/nessa-server/src/composition/simulators.rs` wires it. `crates/nessa-simulators-apple/tests/stand-in`
has an `xcrun` and a serve-sim for a machine with no Xcode.

`crates/nessa-compute` rents machines from Boat, Modal and Lambda
([rules](../design/features/gateway/compute.md), #2595). `domain/` holds the
values and the plan of a group; `application/compute.rs` starts, stops and
sweeps groups through the `ComputeProvider` port, `application/jobs.rs` makes
long jobs out of its commands, and `application/audit.rs` is the port their
evidence goes to. `infrastructure/lambda.rs` uses `crates/nessa-lambda-client`
(Lambda's API, with no knowledge of groups) and SSH;
`infrastructure/boat.rs` uses the client cloud boxes have;
`infrastructure/modal.rs` runs Modal's own JavaScript client in Node, once for
each call. That client is `packages/modal-client`, built into
`infrastructure/modal/helper.mjs` by `pnpm --dir packages/modal-client build`.
Machines are recorded only by their tags at the provider. `prices.json` is the
public price list, read from the main branch by
`nessa-gateway-machines/src/compute/infrastructure/prices.rs` and never built in.
`crates/nessa-gateway-machines/src/compute` keeps the accounts in the vault, decides
when one may be connected or let go, runs the sweep and writes the evidence to
`conversations/audit/compute`; `rented_machines` in `nessa-gateway-machines` answers the
`compute.*` methods from it, `crates/nessa-server/src/composition/compute.rs` wires it, and
`composition/machine_tools.rs` beside it is the built-in `nessa-machines` tools an
agent in a plugin's chat uses.

`crates/nessa-images` fits one image to a consumer's limits: it reads the
encoding from the bytes, turns the image upright, scales it down, and converts or
compresses it to PNG or JPEG, or says by type why it could not. It knows nothing
about agents, models, or conversations, does no I/O, and keeps no state. It reads
the common encodings with its own decoders and hands what only an operating
system reads well (HEIC, AVIF, JPEG XL, PSD, camera RAW) to a `PlatformDecoder`:
ImageIO on macOS under `src/platform/`, none yet elsewhere, where those are
refused by type. Two gates stand in front of a system decoder: `src/sniff.rs`
puts to it only bytes that begin like one of those encodings, on every system
and in front of a test's substitute, and the macOS adapter decodes only what
ImageIO itself names as one of them, so a PDF is refused rather than rendered.
`src/budget.rs` holds the one pixel and memory budget every decoder is held to
before a pixel is read, and an image that would pass through unchanged is
decoded whole first (`src/jpeg.rs` reads a JPEG strictly). Tests substitute the
decoder; `tests/memory.rs` covers the budget from headers alone and
`tests/macos.rs` runs the real decoder. The
numbers are the caller's: the gateway takes them, per upload, from the
`imageInput` entry of the conversation's own model in the current catalog
snapshot, the one place image limits are recorded.

## Gateway conversation ownership

First-party phone authorization is [ADR811](adr/todo/811-owner-phone-authorization.md).
`nessa-gateway-machines/src/device_linking/reach.rs` publishes actual authenticated native
discovery. `composition/native_pairing.rs` publishes a wildcard listener as
`native.advertisedAddress` on the bound port. `device_linking/phone.rs` maps the signed
setup/status DTOs, and `product/owner_phone.rs` says whether the phone still is its
owner.
`device_pairing/application/owner_phone.rs` and its infrastructure adapter use
Auth's original-request ledger and the existing activation/expiry/cleanup owners.
`device_pairing/application/read_status.rs` projects exact signed TLS recovery
through the same current original holding owner as read-only pairing.

`conversation/application/owner_phone_policy.rs` retains current signed purpose,
receiver holding and linkage before the shared conversation-access policy may
see a first-party Person. Its Cedar adapter under
`nessa-conversation-stores/src/infrastructure/owner_phone_policy/cedar/` owns only purpose linkage; `access_policy/cedar/` remains the single actual
conversation target and catalogue entry policy owner.
`nessa-conversation-stores/src/infrastructure/usage_limit_policy/cedar/` owns who may change the
gateway usage-limit preference. The source's admitted
reader and caller travel together through bounded catalogue workers. The receiver
profile hash consumes each enforcing bundle's owning sources, so an actual
policy change fences saved read epochs. Server fixtures split mounted discovery,
signed replay/refusal, actual TLS recovery, held late Pair cleanup, native method
effect accounting, catalogue and policy-profile proofs under
`tests/composition/owner_phone*.rs` and `tests/conversation/owner_phone*.rs`.
Review notices receive an application-owned `ConversationMetadataReader` from
product-route composition. Its private repository delegates to the checked
metadata loader, so returned identity is correlated before ownership policy
or publication consumes the record (#918). Unpaired review recipients supply
current membership facts to Cedar's `review.notice` action; paired recipients
retain their conversation-grant admission (#920). Metadata is loaded and
correlated first, then current membership is read immediately before the
synchronous policy decision. A membership read before the metadata await could
retain an admin role after a concurrent demotion.

| Metadata result | Membership when policy is about to run | Review outcome | Regression |
| --- | --- | --- | --- |
| Another identity | Any | Refused before policy | `a_review_notice_refuses_mismatched_metadata_before_policy_or_publication` |
| Correlated live conversation in the same organization | Admin unchanged during the metadata read | Permitted | `review_admission_reads_membership_after_metadata_returns` |
| Correlated conversation owned by someone else | Admin demoted to Member during the metadata read | Refused | `review_admission_reads_membership_after_metadata_returns` |
| Correlated conversation | Membership disabled during the metadata read | Refused before policy | `review_admission_reads_membership_after_metadata_returns` |

An unpaired `review.notice` decision is a selection, not a claim that a socket
received it. `conversation/application/review_notice_selection.rs` owns the
complete checked-metadata/current-recipient/Cedar/independent-audit-acknowledgement
transition. Only that use case constructs an opaque `AuditedReviewSelection`;
product receives its complete typed decision and actual authority revision, not
an unaudited boolean. `review_notice_audit.rs` owns bounded audit admission and
the immutable record shared with that receipt. Admission precedes metadata and
current-session reads. After synchronous Cedar, the admitted owner receives the
complete record without an intervening await; its attempt survives loss of the
publisher that observes it. Product owns whole-candidate validation and UI
admission; it does not reconstruct audit evidence. Recipient identity
and current membership are recorded as facts; the initiator is the system's
review-snapshot refresh, not a person impersonated by that refresh. The decision
retains policy IDs in controlled storage, never in the UI notice.

`ReviewNoticeAudit` and `ReviewNoticeClock` are injected application ports.
`MonotonicReviewNoticeClock` adapts the runtime deadline clock without importing
SDK infrastructure into the application.
`infrastructure/review_notice_audit.rs` implements it with one shared physical
worker, private immutable files, and injected observation time. Acknowledgement
follows file sync and create-only publication, with directory sync where the
platform supports it. On Windows it does not establish directory-entry
durability or survival of arbitrary power loss; the platform boundary is owned
by [local storage](../crates/nessa-local-storage/README.md). The worker retains the physical write
and its admission slot when an async observer disappears; an observation timeout
does not assert rollback or retry the write. Composition closes the shared
application auditor before polling cleanup and observes all admitted selections
under the existing shutdown deadline. A successful audit drain requires every
transferred decision to be acknowledged and every pre-decision admission to end.
The first failure, a lost transferred task, or the shared deadline keeps shutdown
unconfirmed, including when later work succeeds. Abrupt runtime/process loss can
still interrupt delivery; no crash replay of an unacknowledged record is claimed.
The [shutdown order table](design/authorized-record-reads.md#review-notice-audit-shutdown-ownership)
owns those cases. Composition supplies one shared auditor and adapter for all sockets.
Paired readers retain their existing `sessions.history` grant policy path; this
audit boundary concerns the new unpaired `review.notice` decision.

| Audit/publication ordering | Owner and result | Regression |
| --- | --- | --- |
| Concurrent filtering seeks admission | Bounded auditor admits before metadata/current facts; no detached task is queued without a permit | `review_notice_audit_admission_is_bounded_before_decision` |
| Publishers disappear while all audit owners await acknowledgement | Owned attempts retain admission; later selectors cannot bypass the bound until an owner settles | `review_notice_lost_publishers_retain_bounded_audit_admission` |
| Metadata is genuinely absent (`Ok(None)`) | Hidden selection may publish an empty snapshot, with no Cedar decision or fabricated audit record | `review_notice_missing_metadata_is_a_successful_hidden_selection` |
| Metadata read fails, including mismatched identity | Typed Unavailable closes with TemporaryUnavailable before any snapshot, Cedar decision or audit record; a new connection can recover without a board change | `review_notice_metadata_read_failure_closes_before_false_empty_snapshot`, `a_review_notice_refuses_mismatched_metadata_before_policy_or_publication` |
| Current-session read fails, including disabled or unverifiable membership | Typed Unavailable prevents a successful empty replacement before Cedar; no fabricated audit record; a new connection can recover without a board change | `review_notice_current_read_failure_prevents_false_empty_snapshot`, `review_admission_reads_membership_after_metadata_returns` |
| Cedar allows or denies, including Unavailable | Full typed answer, correlated target, recipient and system cause transfer synchronously to the audit owner | `review_notice_policy_decisions_preserve_audit_evidence` |
| Acknowledgement is delayed | Publisher waits; no selected allow enters the UI queue | `review_notice_publication_waits_for_audit_acknowledgement` |
| Durable acknowledgement and its deadline become ready together | A ready acknowledgement wins, preserving a confirmed positive selection | `review_notice_publication_waits_for_audit_acknowledgement` |
| Authority changes during audit acknowledgement | Previously audited selection remains evidence; a fresh current-version check rejects the candidate and reselects before snapshot admission | `review_notice_reselects_after_authority_changes_during_audit` |
| Membership is disabled during audit acknowledgement | Current-session validation closes with authorization-lost; no policy denial or disclosure is fabricated | `review_notice_disabled_recipient_closes_after_audit` |
| Different reviews in one candidate used different authority versions | Discard the mixed candidate; every included selection must agree with the final current version | `review_notice_mixed_authority_batch_is_reselected` |
| Board or shared visibility changes during audit acknowledgement | Publisher discards the candidate and filters the current board/shared state before admission | `review_notice_reselects_after_shared_changes_during_audit` |
| Every tentative selection changes before acknowledgement completes | At most three passes, then a typed temporary-unavailable close; no stale snapshot or unbounded retry | `review_notice_continuous_change_has_bounded_selection_attempts` |
| Admitted snapshot waits for UI capacity, then authority changes | Already admitted snapshot may finish; pending version then produces a fresh audited replacement | `review_authority_updates_survive_waiting_publication` |
| Tombstone commits on another connection during the admission read, then membership becomes Admin | The read's transaction keeps the live row with its old revision; token validation rejects it; the deleted row is not published | `a_tombstone_on_another_connection_during_the_admission_read_does_not_publish_to_a_new_admin` |
| Deletion between the metadata read and the authority read, board still waiting | Live metadata is not combined with the new Admin role | `deletion_between_metadata_and_authority_does_not_publish_to_a_promoted_admin` |
| Deletion after Cedar, before audit acknowledgement | The recorded decision stays the pre-deletion allow; the candidate is not admitted | `deletion_after_cedar_before_audit_ack_drops_admission_and_keeps_the_decision` |
| Visibility changes while token validation waits | The board check after that wait drops the in-flight candidate | `visibility_change_during_token_validation_drops_the_in_flight_candidate` |
| Catalogue incarnation replaced and the revision is reused | Token validation refuses the old incarnation; the deleted row is not published | `replaced_incarnation_with_a_reused_revision_does_not_publish_deleted_metadata` |
| Deletion after the frame is admitted, while UI capacity waits | The admitted notice may still be delivered | `deletion_after_admission_still_delivers_the_admitted_notice` |
| Sink fails, panics, or the injected deadline passes | Typed audit failure prevents the snapshot and closes through the independent control lane; cleanup still runs | `review_notice_audit_failure_closes_without_disclosure` |
| Audit fails while the control lane is full | Publisher completion reaches the connection owner through its retained join handle; close admission may fail, but the owner always stops receiving and tears down | `review_notice_audit_failure_with_full_control_lane_ends_connection` |
| Publisher terminates unexpectedly | Connection owner observes completion, requests temporary-unavailable closure and tears down instead of retaining a silent live connection | `review_notice_publisher_panic_ends_connection` |
| Audit clock panics before admission or in an owned attempt | Typed panic failure closes without disclosure, including after the policy answer was transferred | `review_notice_audit_clock_panic_closes_without_disclosure` |
| Publisher/socket disappears after the decision | Admitted audit attempt continues independently to acknowledgement or its bounded failure | `review_notice_audit_survives_publisher_loss` |
| UI queue is full after audit succeeds | Captured evidence remains delivered while publication waits | `review_notice_audit_precedes_ui_backpressure` |
| Response write fails after audit succeeds | Selection evidence stays durable; no claim of confirmed wire delivery is added | `review_notice_audit_survives_wire_failure` |
| Sink failure and socket loss coincide | Audit failure is observed by the admitted owner even with no response observer | `review_notice_audit_survives_publisher_loss` |
| Physical writer outlives its observer or fails | Shared worker retains its slot and owned input until physical completion; failure cannot acknowledge selection | `review_notice_durable_audit_retains_physical_write` |
| Real storage receives allow, forbidden, no-permit and unavailable answers | Immutable JSON preserves the exact typed decision and policy IDs, recipient and target facts | `review_notice_durable_audit_preserves_typed_decisions` |

Audit acknowledgement is not snapshot admission. After every actual decision has
been acknowledged, the publisher checks the selected authority versions against
fresh current authority and checks the board/shared generations. A changed
candidate is reselected; its earlier immutable audit records remain selections,
not wire-delivery claims. A stable check admits the replacement before it waits
for UI capacity. As with other admitted gateway responses, that in-flight
replacement may finish after a later authority change; the pending watch then
filters the next one. No global authority/write mutex is introduced. The 32
audit owners bound admitted attempts across the gateway; their five-second
capacity and acknowledgement budgets bound observation, not metadata reads,
physical writes, or the lifetime of an already admitted UI response.

The waiting-review board's `WaitingReviews` mutex owns notice contents and both
authoritative versions. Mutations advance the corresponding version while that
state is locked; `current`, `visibility` and `is_current` read that state. The
watch channels only project monotonic wakeups after the lock is released, so
notification backpressure cannot split an admission token from its contents or
hold the state lock. A late projection cannot move a watch backwards. Exhausted
versions cannot validate an audited candidate.

| Board ordering | State/projection result | Regression |
| --- | --- | --- |
| Waiting/clear commits while a watch reader blocks notification | Contents and authoritative generation remain coherent; earlier token is invalid; projection catches up after release | `review_board_snapshot_owns_versions_before_notification` |
| Visibility changes while a watch reader blocks notification | Visibility reads and candidate validation observe the authoritative version before wake projection catches up | `review_board_snapshot_owns_versions_before_notification` |
| Concurrent waiting and visibility updates | Each actual mutation advances its authoritative version; final projection agrees | `review_board_concurrent_mutations_keep_monotonic_versions` |
| Older notification arrives after a newer one | Watch remains at the newer version; a waiter on that version remains pending | `review_board_late_projection_cannot_regress_waiters` |
| Source version is ahead of its wake projection | Waiters check authoritative state and use the projection only to wake; a waiter on the current source version does not spin | `review_board_late_projection_cannot_regress_waiters` |
| Either authoritative version is exhausted | Candidate validation fails closed | `review_board_exhausted_versions_refuse_candidate_validation` |

Review admission and retained visibility have separate owners. Cedar owns each
filter decision. `PermissionMemory` owns board generation and the shared
visibility generation for share/unshare changes; the gateway holds it only as
the `ReviewBoard` and `PermissionRuleCatalog` ports, as one `RememberedRules`, in
`crates/nessa-conversation/src/application/permission_rules.rs`, and
`application/contract_tests.rs` runs the same cases on it and on the stand-in
the gateway's tests use. Each authenticated connection
owns its bounded authority refresh and a local watch carrying the observed
committed authorization revision, seeded once from
`AuthenticatedSession::auth_revision()`. That watch wakes only its own review
publisher. The authority behind `AccessReader` owns committed versions, so a new
visibility fact does not require a second list of relevant fields or a policy
cache. A registry-wide mutation can still advance every connection's observed
revision; each connection refilters its own notices once, rather than publishing
another global wakeup. `review_authority_refresh_wakes_only_its_connection`
checks the separate policy-read counts and unchanged shared visibility.

The publisher emits an initial snapshot and then listens to board changes,
shared share visibility and its local authority revision. Each loop marks the
local watch observed before awaited filtering or publication; a version that
arrives during either await remains pending for the next pass. The shared waits
compare the counters captured by that pass. No second copy of a last-published
revision is needed. Closing the local channel ends its publisher. Invalid sessions keep the existing socket-close
path. No additional polling loop is introduced. The earlier retained-visibility
finding exposed a missing refresh notification; its global implementation then
exposed the wrong notification scope. Authority refresh belongs to the connection,
while conversation sharing belongs to the shared board visibility owner.

Regression sources for this boundary live in
`tests/product/socket/review_notice_audit.rs`: actual publisher/connection tests
exercise selection acknowledgement, coherent whole-candidate admission, caller
loss, UI backpressure and wire failure. The same consumer tests drive the real
private-file adapter through physical-write observer loss, failure and recovery.

| Live connection ordering | Visibility action | Published result | Regression |
| --- | --- | --- | --- |
| Admin demoted before first refresh, or after an observed refresh | Local changed revision invalidates | Foreign notice removed; owned notice retained | `a_live_review_publisher_refilters_after_authority_refresh` |
| Same role at a new committed revision, or member promoted | Local changed revision invalidates | Same owned set refiltered, or foreign notice restored by Cedar | `a_live_review_publisher_refilters_after_authority_refresh` |
| Authentication revision or later version unchanged | No local invalidation | No replacement notice | `a_live_review_publisher_refilters_after_authority_refresh` |
| Two sockets observe one registry revision at staggered refreshes | Each wakes only its own publisher | One filtering pass per connection; no cross-connection duplicate | `review_authority_refresh_wakes_only_its_connection` |
| Shared visibility or board generation changes | Existing shared signal wakes both publishers | Each filters the changed shared state | `review_authority_refresh_wakes_only_its_connection` |
| Local version preloaded before first publisher poll, or arriving during metadata await | Capture latest version; retain later pending version | Initial snapshot, then any required fresh pass | `review_authority_updates_survive_initial_and_pending_metadata` |
| Local version arrives while publication awaits capacity | Retain the pending version | Admitted snapshot finishes, then latest facts are published | `review_authority_updates_survive_waiting_publication` |
| Local authority sender closes | End the publisher | No closed-channel spin | `review_authority_updates_survive_initial_and_pending_metadata` |
| Membership disabled after publication | Existing invalid-session close | Typed authorization-lost close | `a_live_review_publisher_refilters_after_authority_refresh` |

Client permission controls capture related IDs through
`packages/nessa-client/src/domain/permission-target.ts` and consume those
opaque targets in `application/client-chat.ts`. Panel effects and control
arguments carry the same target; the desktop gateway source captures it from its
enclosing read. The factory's tests sit beside it, and panel routing/interleaving
tests live in `src/conversation/adapters/store/permission-targets.test.ts`.
See [permission targets](design/permission-targets.md) for the ordering table and
the distinction between captured intent and server-owned authorization.
[Permission answer receipts](design/permission-answer-receipts.md) distinguishes
the person's logical remember choice from the mapped provider wire option and
records the settled-answer publication contract.
Question answers use the adjacent `domain/question-target.ts`, including
the immutable published ask rendered by `src/conversation/ui/conversation-questions.tsx`.
Client regressions sit beside the factory and panel routing tests live in
`src/conversation/adapters/store/question-targets.test.ts`; see
[question targets](design/question-targets.md) for ownership and orderings.

Client message preparation in `application/prepared-submission.ts` issues copied
`PreparedSubmission` values before effects. `client.chat.send`
(`application/client-chat.ts`) and the older `submit` consume them.
`domain/execution-target.ts` captures read-only conversation/execution intent
for stop/remove from those values or an enclosing view.
`adapters/store/prepared-operation-table.ts` owns the panel's internal prepared
operation table and retention rule; composition's `createPreparedOperationTable`
factory creates one per Redux store. `src/store.ts` injects it into
`adapters/store/slice.ts` thunks and reconciles it on publication, outside
serializable state. Client regressions live in
`presentation/prepared-submission.test.ts`; panel interleavings in
`adapters/store/prepared-operations.test.ts`. See
[prepared submissions](design/prepared-submissions.md) for ordering and ownership.

`crates/nessa-gateway-cloud/src/external_events/` owns optional inbound event admission.
Its `domain/value_objects` bounds delivery identities, `application` rechecks the
binding's current Auth/Cedar authority and asks the existing durable submit owner,
and `entrypoint` verifies bounded signed HTTP envelopes. It creates no listener;
production composition does not mount it. Tests under
`crates/nessa-gateway-cloud/tests/external_events/` drive loopback HTTP through the SQLite
command store and deterministic SDK execution. See [external events](design/external-events.md).

The `nessa-gateway` crate (`crates/nessa-gateway/src/`) is the gateway's request
path: the product socket and its routes (`product`), admission, the HTTP server
(`server`), and the gateway's features (webhooks and the rest).
The `nessa-gateway-host` crate (`crates/nessa-gateway-host/src/`) holds host
startup and process lifecycle: environment loading (`env`), cell supervision
(`cell`), the CLI surface (`cli`), service installation (`host_install`), and
process infrastructure (`core`: logging, launch, shutdown).
`nessa-server` is composition: `composition/` reads configuration, wires the
gateway to its stores and features and starts it, `bootstrap.rs` runs the
process, and the binaries live beside them. `infrastructure/` holds the gateway ports that
only the agent program adapter can answer, because no other crate may name it:
[starting a program](../design/features/agents/agent-programs.md) and running an
account's sign-out. It re-exports the gateway's and gateway-host's modules
under their old paths, so composition code reads as it did. Tests that drive
composition (`composition::cleanup_product`, the restore planner, webhook
delivery through the product cleanup) stay in `crates/nessa-server/tests/`; the
product route fixture they build on is `pub` behind the gateway's
`test-support` feature. The default log filter in `crates/nessa-gateway-host/src/core/logging.rs` names every
Nessa crate the gateway is built from: a filter of named targets drops the rest.

Requests take one way in, [`nessa-gateway-frame`](../crates/nessa-gateway-frame/src/lib.rs),
once their method has moved to an area. `groups.*` has. `answered_by_areas!` in
`crates/nessa-gateway/src/product/areas.rs` lists the moved ones, and the table
says where each kind belongs.
Its rules are [one way into the gateway](../design/features/gateway/gateway-call.md);
its chart and model are [Carry one request through the gateway](state/services/gateway/gateway-call.md).
What an area keeps for one connection, such as a window's view of a terminal, is
in `connection.rs`: [rules](../design/features/gateway/connection-work.md),
[chart and model](state/services/gateway/connection-work.md).

The socket itself is `crates/nessa-gateway/src/product/socket.rs`: it runs a
connection and passes its requests on. Beside it in `product/socket/`,
`sign_in.rs` proves who connects, `standing.rs` asks again what that session may
do now, `writer.rs` puts messages on the wire in their order and in time,
`forwarding.rs` sends what the gateway wants to say on its own,
`connection_work.rs` tells the areas that a connection opened, takes their events
for it and tells them it ended,
`passive_reads.rs` answers record reads and `app_mounts.rs` limits the app
calls of one connection.

| Where | What it owns |
| --- | --- |
| `crates/nessa-gateway-frame-core` | With no I/O: whether a failed end may say that nothing happened |
| `crates/nessa-gateway-frame` | `Caller`, `Handle`, `Routes`, `Lanes` and the order a request goes through them. `feeds.rs` keeps the [live feeds](../design/features/gateway/live-feeds.md): their tickets, limits and ends, which `crates/nessa-gateway-live` serves on `/live`. Its `testing` module, behind `test-support`, has the stand-ins for a handler test |
| `crates/nessa-gateway-live` | The `/live` WebSocket of a live feed: it checks the page, takes the ticket and carries packets until the feed ends. The gateway does not name this crate: `nessa-server` adds its route ([live feeds](../design/features/gateway/live-feeds.md)) |
| `crates/nessa-gateway-simulators` | The handlers of the `simulators.*` calls and the record of each turn on and off and each install ([simulators](../design/features/gateway/simulators.md)) |
| `crates/nessa-gateway-people` | Handlers for groups, people, owners, organizations (`enterprise`, `org_policy`), statements and share offers (`attest`), links and guest visits (`linking`), credentials and browser login codes (`credentials`), shared work and what an enterprise is offered of it (`sharing`), folders shared with a paired device (`folders`), the grants a paired device or a webhook holds on a chat (`chat_grants`, including `grants.follow` via `GrantsFollow`), giving work to another owner (`transfer`), a guest's session (`guest_session`), vouching for a member who visits another organization (`vouching`) and a team's profiles, connectors and GitHub App (`team`) |
| `crates/nessa-gateway-machines` | `devices` (this computer, as `machines.getOverview` tells it), `workspaces` (cloud accounts and Cloud Boxes: rules, ports and the clouds), `cloud_boxes` (what a Cloud Box needs of conversations and sockets), `agents` (which agent programs are here, their accounts, launches and versions), `compute` (the two rented-compute accounts), `remote_gateways` (the gateways on other computers that were added over ssh), `away_keys` (the keys lent to machines made for a thread, who may use them, and the lent key in memory) and `agent_warm_up` (an agent's first launch). `cloud_accounts` answers the requests about Boat, Agent37 and the choice of cloud, `team_setup` those that set up a team gateway in AWS, `rented_machines` those about rented computers, `agent_accounts` those about a person's accounts for an agent, `this_computer` `machines.getOverview` and `machine_folders` `machineFolders.` (the folders of the computer the gateway runs on). `kept_remotes` answers `remoteGateways.`, `cloud_box_methods` `boxes.`, `peers` `peerGateways.`, `device_linking` `pairings.` and `phones.`, `local_vault` `vault.`, `budgets` the limits and the spend read against them, `usage_summary` `usage.getSummary` and `model_accounts` the model keys. `agent_programs` answers `agents.`, gives the readiness and changes that the gateway asks for through its port, and owns `agents.follow` (`agent_programs/follow.rs`, `AgentsFollow`) through `OpensFollows` |
| `crates/nessa-gateway-project-files` | The handlers of the `projectFiles.*` calls and `projects.listBranches`: a project's folder listed, searched and read, and the branches of its repository. `conversation_service.rs` asks who may read the project; the reading is `nessa-changes`' ([rules](../design/features/gateway/sessions-area.md)) |
| `crates/nessa-gateway-sessions` | Handlers for sessions and projects: turns, answers, reads, attachments, reviews, decisions and voice. `area.rs` puts the area together; `door.rs` asks who may touch a chat and `standings.rs` what a caller is now; `product/chat_access.rs` and `product/call_access.rs` in the gateway answer the door; `reading` asks `product/chat_views.rs` for a person's view and list, and `webhook_places` asks `nessa-server/src/composition/sessions_area.rs` (backed by `nessa-webhook-delivery/src/webhooks/places.rs`); `voice` keeps the voice key and the calls; `conversation_service` is the only folder that knows the service, `stand_ins` and `contract_tests` are behind `contract-tests` ([rules](../design/features/gateway/sessions-area.md)) |
| `crates/nessa-gateway-work` | The handlers for the Library's artifacts and folders, for MCP servers, for what a plugin's window asks, for GitHub (including `github_relay` live-event catch-up and inbox) and for a plugin's records, and the store and the audit of plugins. Its handlers for what is inside an artifact, for issues, providers and plugins move here one by one ([work area](../design/features/gateway/work-area.md)) |
| `crates/nessa-github-access` | What connecting, keeping and ending a GitHub sign-in does, for a person and for a team's app, and the ports it needs ([work area](../design/features/gateway/work-area.md)) |
| `crates/nessa-installed-apps` | What installing, updating, setting up and removing a plugin does, and the ports it needs ([work area](../design/features/gateway/work-area.md)) |
| `crates/nessa-gateway-cloud` | Handlers for Nessa Cloud: the account (`methods/account.rs`), webhooks, pages, copies, the account key and live documents. Each group has a struct with its ports and its routes, `methods/its_person.rs` asks whose account it is, and `methods/refusal.rs` says whether a change may have happened. Pages, copies and the account key each have a `refusals.rs` that gives a reason its code. `nessa_cloud/`, `live_docs/` and `external_events/` are what the handlers work with. The gateway does not name this crate: `nessa-server/src/composition/cloud_area.rs` hands it the area's routes, what the area does for a connection, and what it hears when the vault opens ([cloud area](../design/features/gateway/cloud-area.md)) |
| `crates/nessa-gateway-desk` | Handlers for sign-in, the server itself, the browser, terminals and previews. `terminal_methods/` answers the `terminals.` methods, `gateway_methods/` the `gateway.` ones, `window_methods/` the `window.` ones, `browser_pages.rs` what the desktop's browser has open and visited ([browser pages](../design/features/gateway/browser-pages.md)), `local_pages.rs` one request to a page that runs on the computer ([local pages](../design/features/gateway/local-pages.md)), and `references.rs` a chat an app asks to have opened ([desk area](../design/features/gateway/desk-area.md)). `terminal/` is the person's terminals ([terminals](design/terminals.md)); its engine runs in `nessa-terminal-helper`, which names this crate and not the gateway. `host_client/` is `nessa host`, which sets a gateway up on another machine over SSH. Its arguments are read by the gateway's command line. The gateway does not name this crate: `nessa-server` hands it the area's routes and the `/preview/{channel}` WebSocket |
| `crates/nessa-local-pages` | One HTTP request to a page that runs on this computer: `request.rs` what may be sent, `answer.rs` an answer in parts that fit a message, `kept.rs` how many are kept and for how long, `infrastructure/` the loopback connection and the ports this process listens on ([local pages](../design/features/gateway/local-pages.md)) |
| `crates/nessa-relay` | Out-of-band TCP relay (`relay`, `nessa relay serve` and gateway relay accept legs) and HA leader relay (`leader_relay`, standby forwarding and leader endpoint) adapters |
| `crates/nessa-sandbox-host` | Sandbox runner hub (`sandbox_runner`: WebSocket route, runner frames, egress policy, turn-token/git-credential minting, MCP channels, and runs) and local team host (`local_team`: turn gate, unix-socket token helper, and local team runs) adapters |
| `crates/nessa-webhook-delivery` | Outbound webhook delivery adapter (`webhooks`): admission against current credential and share facts, principal share, canonical record source, and the serial `WebhookRuntime` that drives delivery |
| `crates/nessa-host-release` | Which Nessa build another machine may install: the signed manifest of a release, checked against the updater's key. `nessa host` and Cloud Boxes both ask it, and it reads no network |
| `crates/nessa-processes` | What the operating system says about a process: its parent, start, account and folder; and a process with everything it starts as one group: held until it is recorded, asked whether it still runs, and ended |

```text
Request ──Lanes──▶ Admitted ──Gate──▶ Caller + params ──Handle<M>──▶ answer or refusal
                                                                           │
                                                       Wire ◀──one message─┴─one record──▶ Ends
```

The frame has three ports and the gateway supplies them. `Gate` reads the session
again and asks Cedar, once for each request. `Wire` makes the message. `Ends`
keeps the record of how a request ended.

`nessa-server` puts an area together and hands its `Routes` to `nessa-gateway`,
which never names an area's handlers. Until a file's handlers have moved, they
name the area's use cases, listed as `toRemove` in
`scripts/architecture/crate-layers.json`. An area holds only the ports it uses and never depends
on another area. It decodes nothing, limits nothing and asks no policy: the way
in did that before a handler runs. `nessa-gateway` still answers
the methods that have not moved.

A lane is a pool of places shared by every socket, kept apart so one kind of
work can't hold up another:

| Lane | Why it is apart |
| --- | --- |
| Controls | What ends or answers work is never behind ordinary requests: closing, stopping, cancelling and answering a turn, reading a long review or question before answering it, releasing an app, and ending an enrollment |
| Record reads | A read of a record may wait on the disk or on its pending reply |
| Upload begins | Beginning an upload sweeps tickets, reads holds and writes audit records |
| Artifact reads | A range may wait for the file store's own read slots |
| Change reads | git runs over the owner's repositories and may be slow |
| Deletions | A delete may start the agent to ask about its record of a session, and take minutes |
| App calls | No pool in the frame: the conversation service counts them and holds each until it ends |

[`nessa-agent-core`](../crates/nessa-agent-core/src/fate.rs) owns what became of
a message sent to an agent: whether the agent may have been given it, and whether its
work is owed. `fate` folds one message and the turns that resumed it, one saved step
at a time, with Kani proofs in `src/fate_proofs.rs`; `messages` adds what later
messages do to it and forgets the ones that can change nothing. In nessa-agent-ports,
`agents/saved_turns.rs` reads saved records as those steps, and `agents/faults.rs` says
which failure can pass; `agents/resumption.rs` in nessa-agent-engine acts on the answer. The comparison
of whole records with single steps is
`crates/nessa-agent-engine/tests/application/agent_execution/fates.rs`.

[`nessa-conversation-core`](../crates/nessa-conversation-core/src/selection.rs)
owns the pure decision to accept a native model change, recover its effect,
hand the chat to a new session, or keep the prior model. Its Kani proofs
live in `src/selection_proofs.rs` and its exhaustive table test in
`tests/selection.rs`. The conversation service gathers facts and carries out
the decision under the submission lock. It also owns
[`ConversationId`](../crates/nessa-conversation-core/src/conversation_id.rs), so the
crates that store files, artifacts and webhook deliveries by conversation name it
without the wire contract.

`nessa-changes` answers in its own types and reads a repository only through its port
`RepositoryReader`. `nessa-changes-git` is that port over the `git` program and plain
file reads; only nessa-server names it. What the wire says about a change, and the
published shape a guide must fit, are in nessa-conversation's `changes_wire`, which the
gateway and the agent tools both use. Its `SchemaGuideShape` is the port `GuideShape`.
The guides themselves are kept in nessa-conversation-stores' channels store, so backups
and erasure carry them.

`nessa-chat-ports` (`crates/nessa-chat-ports/src/lib.rs`) sits in the `ports` layer and
owns the narrow contract between `nessa-conversation` and extracted chat parts:
`ChatFacts` (admission, shared `OwnerMoves` steady hold, retirement, clock, running status,
lease-bound write execution, folder, owner lookup, policy admission, library listing,
project owner, listed projects, writing app) and `ChatParts` (owner change, chat deletion,
project leave, owner deletion, view decoration, linked artifact reads, revision/app-save
hooks, and project-emptiness hooks), plus `FolderFiles` and `ArtifactKind`.

`nessa-chat-artifacts` (`crates/nessa-chat-artifacts/src/`) sits in the `use cases` layer
and owns `ChatArtifacts`: artifact storage, comments, library listing and facets, folders
and places, live document saves, agent file publishing/editing/reading, and the wire
helpers `artifact_wire` and `library_wire`. It depends on `nessa-chat-ports` (never
`nessa-conversation`) and implements `ChatParts` over `Arc<dyn ChatFacts>` (answered by
`ChatFactsHost` in `nessa-conversation`, keeping zero `Arc` cycles).

The `nessa-conversation` crate (`crates/nessa-conversation/src/`) groups durable
conversation ownership and access (domain) and shared Agent orchestration
(application), with what they lean on: the MCP servers a conversation's agents reach (`mcp_servers`,
whose HTTP route is in nessa-gateway), the desktop
runtime's retirement, the timer, and the lease protocol fingerprint (`env`).
nessa-server and nessa-gateway re-export it as `crate::conversation`; adapters
over nessa-server's own `config.json` lock (`composition/pool_settings.rs`,
`composition/boat_runtime_settings.rs`) stay there. Its tests live beside it in
`crates/nessa-conversation/tests/`; the fixtures nessa-server's tests share are
`pub` in nessa-conversation-stores behind its `test-support` feature, and the
test hooks they call are behind nessa-conversation's. A change to the gateway's routes or composition no longer rebuilds the
conversation code.

`nessa-conversation-stores` (`crates/nessa-conversation-stores/src/infrastructure/`)
answers that crate's ports: the metadata, grant, message and rule stores, the
audits, the Cedar policies and the environments agents run in. Only nessa-server
names it in a program. It uses nessa-conversation's public items, and
`crates/nessa-conversation/src/for_stores.rs` holds the few made public for it.
Tests of nessa-conversation that still need a real store take the crate's
`src/shared.rs` in under `cfg(test)`, because a dev-dependency would build that
crate twice, with two sets of types. `scripts/architecture/crate-includes.json`
counts those files and the number only falls. The stores' own tests are behind
the `own-tests` feature, so they run in their crate only.

`nessa-mcp-servers` (`crates/nessa-mcp-servers/src/`) is the `use cases` crate for stored
MCP server rules, stand-in admission, resource ticket digests, team stand-in sessions,
and `McpServerSettings` over its ports (`application/ports.rs`, `application/settings.rs`,
`application/team.rs`, and `domain/`).

`nessa-conversation-local` holds what those ports need from this computer apart from
the stores: `mcp_servers/infrastructure/` (the relay, built-in server loop, conversation
grants, stored server config store, live set, inspector, resource ticket store, team
relay, session apps, and tool UIs), `mcp_servers/config_files.rs` (`config.json` and its
lock, both opened without blocking and refused unless they are regular files),
`mcp_servers/settings_audit.rs`, `mcp_servers/relay_socket.rs` (the relay's Unix socket,
whose `<socket>.lock` decides which gateway holds it, and the `mcp-relay` command's end),
`mcp_servers/http.rs` (HTTP to a remote MCP server) and `desktop_runtime/` (the retirement
files). Only nessa-server names it (and tests in `[dev-dependencies]`). So
nessa-conversation and nessa-gateway open no MCP socket and keep no MCP infrastructure
file of their own, and a change here compiles only this crate and nessa-server again.

The conversation service (`crates/nessa-conversation/src/application/service/`) has one
folder per use case. A new method goes with the use case it serves. `service.rs` keeps
what all of them share: the service's state, how it is built, and who may see a chat.
State that one use case alone needs is in that folder's own struct, such as
`SendingState` in `service/sending.rs`. Its fields are private to the folder, so another
use case asks through a method and the compiler refuses anything else. `Inner` in
`service.rs` holds only what two or more use cases need.

| Folder | What it does |
| --- | --- |
| `creating/` | Makes a chat, its threads and its first agent: who it is, how it talks, where it runs |
| `sending/` | Takes a message to its turn and the turn to its end: receipts, schedules, notes, reports, carrying on after a restart |
| `tools/` | Answers what an agent or an app calls during a turn: browser, folders, terminals, windows |
| `reviewing/` | Asks the person and keeps the answer: decisions, project rules, auto-pick, voice |
| `sharing/` | Lets other people, teams and apps use a chat, and keeps a team's profiles and connectors |
| `moving/` | Changes a chat's agent, model, folder, channel or owner, and keeps the channels themselves |
| `ending/` | Ends what a turn started and parks idle agents. The Stop command is a turn's own, in `sending/mutation.rs` |
| `reading/` | Lists, names, archives, follows and reads chats, their folder's changes with the guide to them, and what the gateway is doing |
| `publishing/` | Thin `ChatParts` bridge, session-coupled `revise`/`save_for_app` facades, and `publish_page` |

The conversation's summary,
the bounded view and its projection, catalogue metadata and the read-scope checks
are the read model in `crates/nessa-session-view/src/`, which a device
reads with too; the projection's tests drive the service and stay in
`tests/conversation/projection.rs`. A conversation reopens on its committed agent unless the selection owner authorizes a pending handoff after audit, so
`composition/agent.rs` builds fixed providers for configured bundled agents.
`composition/opencode_profile.rs` owns one static OpenCode decision shared by
configured/default selection, image limits, readiness, and provider creation.
Packaged composition either selects the Opencode program `HostRuntimes`
resolved, with a stage-scoped API key, or refuses the policy; standalone composition preserves its explicit
command, arguments, model, tools and budgets and captures `OPENCODE_API_KEY`
once when composition starts. `composition/current_agent.rs` joins that static
decision to a fresh launch and credential observation for each readiness call
and cold slot. Packaged observations resolve the program `HostRuntimes` found and the current
stage-scoped API key; standalone observations retain the captured environment
credential. An existing live slot keeps the generation and executable-use
authority it already owns. `SessionAgentSource` is the application port
between those decisions and the service. Yesterday's
conversations still reopen on their recorded agent even when it is not today's
default. `product/conversation.rs` builds a person's view and list;
composition supplies the agents, storage and audit.
Passive physical record reads follow a separate path in this conversation
context: `application/record_read/` invokes fresh receiver admission before
SDK metadata identity lookup, and `infrastructure/record_read/` checks the
owner-produced exact scope, opens one expected SDK source per operation, and
joins its worker on a tracked thread before storage shutdown. Composition
`root.rs` owns the ordered cleanup report; `core/shutdown.rs` carries typed
reader deadline/drain and conversation cleanup failures back to the process. The product
`record_read/` codec validates pages through sync-engine and caps encoded
replies; `product/socket.rs` reserves independent record capacity. Physical
source work retains its ownership until joined. Delivery ownership ends after
encoding and size checks, before the first sink call, or when the response drops
([R61 and R64](design/authorized-record-reads.md)). The existing
one-per-socket permit is shared with that physical lease, so delivering a read
timeout cannot admit another source while the original worker remains live.
`nessa_local_storage::read_workers` owns
tracked blocking source threads, sticky faults and the retained join-all drain
used by record/catalogue infrastructure and attachment range reads. It grants no
source permission or socket capacity. Its lifecycle tests live beside it in
`crates/nessa-local-storage/src/read_workers/tests.rs`; record-specific admission tests stay with their
source adapter. Attachment adapters consume this owner when activated.

`conversation/application/service/sending/scheduled_messages.rs` owns continuation planning and delivery; `infrastructure/scheduled_messages.rs` and its SQL dataset own preference receipts, history fences, and per-selection-request causal invalidation. The submitting fence also retains bounded command identity and the canonical digest shared with ordinary submit. Deletion scrubs payload and grant identifiers while retaining these non-content facts for exact command-receipt recovery. `service/moving/model_changes.rs` and `service/moving/handoffs.rs` commit invalidation before marking a model or agent selection applied. The invalidation kind keeps model and agent requests in distinct namespaces; an old request retries its recorded invalidation rather than targeting a later limit. The dataset is new in #1075 and stays at version 1; earlier development copies are recreated, without a migration.

The scheduled-continuation application and durable-adapter recovery regressions
live in `crates/nessa-conversation/tests/conversation/scheduled_messages.rs`, loaded by
the service module so they can force its lease and retry boundaries.

Conversation handoffs use `conversation/application/service/moving/handoffs.rs` for
switch and fork orchestration, `application/agent_switches.rs` for the durable
switch contract and selection resolver, and `infrastructure/store/agent_switches.rs`
for its metadata journal. `service/creating/opening_resources.rs` keeps a failed
opening's lease, agent and actor until `application/environment.rs` confirms
release and the end records. `service/reading/history.rs` reads committed history through the
first observed head for settlement, command replay and artifact lookup. Tests
in `tests/conversation/model_changes/committed_history.rs` and the gateway
socket tests share the record-backed fixture in `tests/conversation/cold_history.rs`.
A native fallback transfers the request from
`model_requests` to `agent_switches` in one transaction. The service tests
live in `tests/conversation/model_changes/selection.rs` and
`tests/conversation/handoffs.rs`. Reopen and fault injection checks live in
`tests/conversation/store/model_changes.rs`. Guarded team admission is tested
in `tests/conversation/team_profiles.rs`. The gateway checks the wire envelope
in `crates/nessa-gateway/tests/conversation/wire_model_changes.rs` and socket
replay in `crates/nessa-gateway/tests/conversation/gateway_selection.rs`. SDK `application/agent_execution/sessions/handoffs.rs` owns handoff
identity, folding, and carried-history assembly; domain
`agent_execution/prompts/value_objects/carried_history.rs` owns bounded carried
values, including typed agent origin for copied inputs. Snapshot `agent_source.rs`
shares source serialization between initiation and carried history. Public origin
rejection tests live in `tests/infrastructure/session_storage/authorship.rs`.
The [handoff design](design/conversation-handoffs.md)
maps these owners to their regressions; usage-limit invalidation belongs to
the existing scheduler owner before an applied switch is committed.

`conversation/application/metadata_target.rs` correlates existing metadata loads and creation acknowledgements with the requested identity before ownership, selection, grant admission or effects. Created receipts additionally match the admitted full immutable proposal; Existing retains original creator evidence. Current mode intent/terminal/retirement tests live in `tests/conversation/approval_mode.rs`, with unchanged-preset publication/recovery in `tests/conversation/approval_mode/unchanged.rs`; creation receipt tests in `tests/conversation/creation_metadata.rs`. Projection owns selection/runtime replacements and their revision; no display-history or paging API is added.

Named record-read owners: `conversation/application/record_read/read.rs` owns passive read orchestration, its port/types, and the step and time budgets a cold read gets; `nessa-conversation-stores/src/infrastructure/record_read/source.rs` owns tracked read lifecycle, `operation.rs` owns physical execution, both over the `RecordStreams` port, so a program build does not compile the conversation stores again after a change to the session store; `product/record_read/dispatch.rs` owns routing and typed outcome presentation, with `wire.rs` the codec. Their mod.rs files contain module documentation/declarations/reexports. Infrastructure tests live under `tests/conversation/record_read/`.
`product/following/` holds the gateway's side of every follow ([its rules](../design/features/gateway/following.md)): `connection.rs` a connection's follows and their limit, `outlet.rs` and `delivery.rs` the frames the single writer in `socket.rs` takes, one in flight per follow, `writing.rs` writes one of them, and `access.rs` asks who may read. Session follow sources live in `crates/nessa-gateway-sessions/src/following/`: `view.rs` is the source of a chat's view, read through the same fold as `sessions.get` ([its page](state/services/gateway/follow-view.md), [what a view shows](design/record-subscriptions.md)), `turn.rs` that of how one message stands ([when it has ended](state/services/gateway/turn-end.md)), `list.rs` that of the chat list ([its page](state/services/gateway/follow-list.md)), and `trying.rs` waits for a busy store. `conversation/application/live_changes.rs` wakes a reader on live facts that are not records. The client side is `packages/nessa-client/src/application/following.ts` and `connection-follows.ts`, with one small file per followed thing in `presentation/`. Socket tests are `tests/product/socket/following/`, with paired reads in `tests/product/socket/subscriptions.rs` and scoped-list privacy tests under `subscriptions/paired_lists.rs`; `paired_lists/stress.rs` owns seeded catalogue histories and `paired_lists/settlement.rs` gates final reply-summary publication to test their completion boundary. The desktop workspace's gateway source (`src/desktop/workspace/adapters/gateway/gateway-source.ts`) follows chats this way and polls nothing.

Usage-limit preference commands in the workspace source and classic panel's
`src/conversation/adapters/gateway/effects.ts` complete after their existing
follow owners apply fresh snapshots, each from a view told after the command. Workspace ordering regressions live in
`gateway-source-usage-limit.test.ts`; panel regressions stay in `effects.test.ts`.

`crates/nessa-gateway-sessions/src/following/events.rs` is the source of a chat's saved events. `conversation/application/service/reading/event_read.rs` owns target admission, shared `EventProgress` correlation of reader outputs with their start/prior checkpoint, and the metadata-only projection from the SDK reader; it never opens an Agent. Event consumers share that continuity validator before publishing data or retaining checkpoints. Socket regressions are `tests/product/socket/following/events.rs`; shared continuity and projection regressions are `tests/conversation/event_read.rs`.

Share grants ([share grants](design/read-grants.md)): `conversation/domain/value_objects/share_access.rs` is what a grant lets its holder do — a capability set (`read`, `read+comment`, `read+comment+drive`) and, for drive, constraints checked for shape and size; `conversation/application/share_grants.rs` owns whether a reader may read a conversation — a session whose credential `PairedDevices` names as a paired device reads only what it was granted, whatever its capabilities, and an owner's phone is not one — and the owner's share commands; `nessa-conversation-stores/src/infrastructure/store/share_grants.rs` keeps the grant table and its journal in a separate versioned grant file attached to the metadata connection and states the one SQL predicate the catalogue pages with; `product/read_access.rs` asks it for `sessions.get` and every view subscription batch, admits a device's grant-scoped list and observation while preserving peer refusals. `nessa-gateway-people/src/chat_grants` answers `grants.set`, `.unshare`, `.shares` and `grants.follow` (`follow.rs`, `GrantsFollow`), mapping capabilities and constraints between the wire and the domain; `composition/areas.rs` in the server gives it the registered webhooks. A Drive turn proceeds only while `hold_revision` still finds that grant at the admitted revision. The permit is that `(conversation, receiver)` pair and is removed when the last one drops. A native steer drops the first permit after the save, compares the revision again, and keeps the second until the provider operation starts, releasing it before the response wait.
The live slot owns a prepared SDK `Agent` before provider attachment. It captures
caller-attributed attachment authority, returns create/read/queue commands without
waiting for runtime readiness, and retains one bounded task that joins readiness
before starting the SDK-owned attachment. The SDK scheduler remains the only queue
on both sides of attachment. Replacement views project its `Waiting` and `Starting`
phases as `starting`, and retain typed, bounded late attachment failures.
Tests follow those responsibilities under `crates/nessa-conversation/tests/conversation/`.
A message retains image and uploaded-file references by digest, never inline
file bytes: the service asks its
`ConversationAttachments` port whether this conversation holds each one before it
accepts the message, and `close` releases what the conversation holds in the
closer's name, reporting a failed release without hiding a failed agent close.
The [attachments context](#attachments) implements that port.
A message may also point at files already on the execution machine by path.
For these linked files nothing is uploaded, so there is no hold to check
and no ownership to verify, and the whole of what the gateway checks is that the
path means the file that was chosen, through the SDK's `LinkedFile` — absolute,
no control character, no component that a URI would drop or resolve away. It
checks nothing about the markdown link the agent is handed the path inside;
`prompt_content.rs` owns that, by encoding the two strings it interpolates
rather than by naming characters a path may not hold. What it records instead is who
pointed the agent there — `ConversationFileLinkAudit` and its
`DurableConversationFileLinkAudit` adapter, one record per conversation and
submission, committed before the message is admitted and written only for a
submission the agent has not already seen — a repeat is the SDK's to settle, and
recording one would let a conflicting retry write evidence naming paths it never
delivered. The record is evidence of the naming, which is intent: not a read,
not a delivery, not even an admission. A sink that cannot take it refuses the
send, and a sink already holding different paths for that submission refuses it
too. See [ADR 0013](adr/done/0013-files-by-path-not-by-payload.md).
A list of conversations is read without opening one, and without reading anybody
else's: `sessions.list` asks `ConversationListing` for the caller's own
conversations, newest first and one past the bound. `sessions.listAll` asks
the same store's catalogue, one page at a time in creation order, when that
list is not the whole catalogue. The page size is the catalogue's. It does not
raise the list bound, and it does not open a provider. `LocalConversationStore`
(`infrastructure/store.rs`) answers it, and is the repository and the
`ConversationSummaries` store too: ownership records, tombstones and summaries are
tables of one private SQLite file, `conversations/metadata.sqlite3`, defined
once in `infrastructure/schema.sql` and opened by `crates/nessa-data`
([ADR 196](adr/done/196-conversation-metadata-database.md)).
Its `export_facts` reads that file with the access-grants file attached: live
grants, and grants whose latest journal row is a revoke.
A waiting decision in `owner_decisions` links an attempted answer to its
execution and caller. `application/service/tools/agent_tools.rs` reconciles that
link with committed SDK history under the summary lock. The command
coordinator owns [replay](design/agent-thread-tools.md).
The receiver journal is a different file, `receiver-access/receiver-access.sqlite3`
under the namespace: retirement treats `conversations/` as conversation data,
so the journal is not kept there.
The same store implements `ConversationCatalogue` for owner-scoped current
metadata reads. Its per-owner head and per-conversation creation/change revisions
are committed with the visible write; a retained tombstone is a catalogue deletion
marker. The finite pass order is in [conversation catalogue](design/conversation-catalogue.md).
`application/catalogue_watch.rs` owns payloadless owner-scoped change interest,
which only wakes the follows of a list;
`infrastructure/catalogue_changes.rs` bounds and coalesces actual registrations.
`LocalConversationStore` publishes after visible metadata transaction commits,
inside the retained blocking owner. SDK `sessions/committed_changes.rs` and
`session_storage/record_changes.rs` separately own record interest and publish
outer save completions and reset receipts. Neither producer starts
a read or changes receiver progress. [Committed change watches](design/committed-change-watches.md)
owns their registration/recheck and accounting contract. Their one consumer is
the product socket's follows (`product/following/`), which
register them as wake sources.
`infrastructure/catalogue_source.rs` adapts that port to sync-engine's
`CatalogueSource` through a bounded blocking worker bound to one authenticated
caller and exact scope. The worker owns a Tokio runtime so metadata reads can
use a blocking slot independently of the caller. Its stream ID derives from
that caller's organization and principal; linked transport belongs to #260.

A summary holds each conversation's title, last line said and time, derived by
`domain/value_objects/conversation_summary.rs` — the one
owner of those rules — when a message is accepted and when a reply completes. A
summary is a projection, so a failed write is logged and the command stands; the
`archived` flag it also carries, and a title a person renamed it to, are a
person's decisions, so `archive`/`unarchive` and `rename` fail visibly instead. `delete` is a consequential transition: a tombstone the
repository owns (a `deletions` row) fences the identity before the agent
is stopped, a `ConversationDeletionAudit` record (`infrastructure/deletion_audit.rs`,
`audit/deletion/`) is committed before history is erased, and the SDK record history is
erased under a lease the delete holds. Before that, the agent is asked to delete
its own session: `ProviderSessionErasers` (`application/provider_sessions.rs`) is
the one authority, a registry keyed by agent and filled at one site in
`composition/agent.rs`, and each agent's handler lives in its own SDK module
(`claude_acp`, `codex_acp`, `opencode_acp`) over the shared ACP exchange in
`acp/sessions/deletion.rs`. The ownership record and every audit store
are kept; see [ADR 182](adr/done/182-conversation-deletion.md).
The floating panel uses injected conversation effects and the client; neither
owns SDK scheduling. Its `application/saved-tabs.ts` restores durable references
with fresh local identities from the existing allocator; old callbacks retain the
retired tab name ([local tab lifetimes](design/local-tab-identities.md)).
See [gateway chat](guides/gateway-chat.md).

Image input follows the same split. `@nessa/client` owns the wire: the
`AttachmentUploadTransport` port in `ports/attachment-upload.ts`, its
`fetch` adapter in `transport/`, and `application/client-files.ts`. The
conversation vertical owns a draft file's upload state and the
`stageAttachment` effect, which answers with the reference the gateway stored;
the panel owns the original bytes and the order of one upload. Image conversion
and its limits belong to the gateway, so no TypeScript module scales, converts,
or compresses an image. A test outside a context imports that context's
`testing.ts` — the store's commands, the scenario substitute, typed errors, and
the pure parts of the barrel — rather than its internals, and mocks the barrel
with it when the barrel's components cannot be resolved.

## Agent runtime warm-up

`crates/nessa-gateway-machines/src/agent_warm_up/` owns the one-time preparation of the
configured agent runtime: which runtime is being prepared (domain), running it
through one open and close and committing that evidence (application), and the
completion record and audit files in the data directory (infrastructure). It is
given disposable session storage and the message commit clock together through
`WarmUpSessionPorts`; the application owns neither concrete adapter.
started by composition once the gateway is listening, so the operating system's
first-execution scan is paid in the background rather than inside a user's first
message. The application terminal keeps preparation, physical launch ownership,
audit delivery, and completion-record delivery as separate facts. The
conversation context joins settlement through its own `RuntimeReadiness` port
without blocking command responses, which `composition/warm_up.rs` connects;
the two contexts do not depend on each other. Composition coordinates one
automatic OpenCode run at a time: released failures may be retried, while
unconfirmed cleanup retains its owner and fences another automatic launch. The
conversation's freshly resolved provider always supplies the authoritative
request result. Tests live under `crates/nessa-gateway-machines/tests/agent_warm_up/` and
the composition seam under `crates/nessa-server/tests/composition/`.

## CI test execution

[`scripts/cargo-test-parallel.mjs`](../scripts/cargo-test-parallel.mjs) owns the
combined Cargo test build and bounded binary execution. The Windows server
library runs in a parallel job; its complement owns doctests. Linux/macOS keep
the complete selection. The [execution map and failure table](../scripts/cargo-test-parallel/README.md)
link unit, real-process and workflow-contract coverage; `scripts/ci-result.mjs`
owns the required-check decision.

## Cloud development preparation

[`scripts/cloud-startup.sh`](../scripts/cloud-startup.sh) owns Cloud setup and
maintenance. Setup runs `bash scripts/cloud-startup.sh setup "$PWD"` and installs
that recipe plus the canonical native installer and UI preparation module into
`/opt/nessa-cloud`.
Maintenance runs `bash /opt/nessa-cloud/bootstrap.sh maintenance "$PWD"` against
the task checkout; the cached executable survives a branch that predates its
source. Installed artifact hashes are checked against their setup record.
The recipe verifies the owned Node 24 and
repository pnpm, stable Rust, the UI revision and concrete declared package entries, offline
pnpm/Cargo dependencies and installed Playwright executables before fetching missing
capabilities. The native
package list and installed-package check remain with
[`install-linux-build-deps.sh`](../scripts/desktop/install-linux-build-deps.sh).
Its [startup fixture](../scripts/cloud/startup.test.mjs) exercises cold preparation,
warm reconciliation, clean login/child shells, missing components and failed receipts.

It also owns `just` (pinned by `just_version`, built from crates.io into the
cloud root), which the public launch recipes and `scripts/launch-order.test.mjs`
run, and sets `NESSA_BROWSER_CHANNEL=bundled` so the desktop checks use
Playwright's Chromium without `--channel bundled`: no Google Chrome is installed.

Where the network refuses Playwright's download hosts (`cdn.playwright.dev`,
`playwright.download.prss.microsoft.com`), the recipe falls back to the Chromium
the sandbox already ships in `PLAYWRIGHT_BROWSERS_PATH`: it links that build under
the revision this checkout's Playwright expects in `<cloud root>/browsers`,
points `PLAYWRIGHT_BROWSERS_PATH` there through `<cloud root>/browsers.sh` and
records `browsers=sandbox-chromium`. WebKit has no stand-in, so WebKit checks
(`pnpm eval --engine webkit`) need those hosts
allowed. Only a download refused with a 403 falls back; a stall, an apt failure
or any other install error fails preparation. Once a run gets both of
Playwright's browsers, it removes the links and `browsers.sh`.

Claude Code cloud sessions with only this repository run the recipe from the
SessionStart hook in `.claude/settings.json` (`.claude/hooks/session-start.sh`),
which hands `env.sh` to the session. A session with several repositories loads
no repository hooks; its cloud environment's setup script runs the recipe
instead, against the attached checkout:

```bash
#!/bin/bash
for repo in /home/*/nessa-agent "$HOME/nessa-agent" "$PWD"; do
  [ -f "$repo/scripts/cloud-startup.sh" ] && break
done
bash "$repo/scripts/cloud-startup.sh" setup "$repo" || echo 'Nessa cloud setup failed' >&2
```

The sandbox runs as root, so the tests that assert a refused permission or a
foreign owner fail there and pass in CI; that is not a missing tool.

The bootstrap persists the selected PATH in one owned helper. It records a
container-minted identity, preexisting identity/previous receipt, actual entry
mode, task source, provisioning source/hashes and per-step reuse in
`/opt/nessa-cloud/preparation.json` only
after successful verification. A repeated setup can reuse capabilities too;
`mode=setup` is never relabeled as maintenance. Correlating the identity between
actual platform invocations distinguishes reused owned state from a fresh run;
these receipts do not promise that the platform will resume a cache. Toolchain
updates beyond the required Node line, stable Rust channel and packageManager pin
are explicit provisioning work rather than an unconditional update on each chat.

Preparation has these ownership and failure boundaries; the bootstrap's colocated
tests hold the observed outcomes rather than inferring readiness from file presence.

| Starting state | Owner and transition | Evidence after the attempt |
| --- | --- | --- |
| No prepared state | Repository recipe installs its runtime artifacts, verifies capabilities, then mints the successful state identity | Setup receipt names the task and provisioning source plus actual outcomes |
| Verified tools and dependencies already exist | Same recipe checks capabilities and uses offline dependency resolution | Same identity, a new timestamp and recorded reuse; the entry mode stays the mode actually invoked |
| Task branch predates bootstrap source | Setup-installed, hash-checked bootstrap/native/UI owners supply maintenance; task checkout supplies its pin and manifests | Provisioning identity stays separate from the task commit |
| One tool, dependency or browser capability is missing | Its existing owner repairs it; Playwright owns both browser executables and their Linux dependency closure | A success receipt follows the capability check, including actual browser launch and local page assertion |
| Node 24/npm version probes succeed but npm lacks an install-only dependency | Node capability check executes offline, script-free dry-run install and uninstall commands in an isolated empty package before reuse and after extraction | Repair precedes pnpm replacement; failed repair preserves prior success |
| A private npm/pnpm/Rust probe cannot be allocated or materialised | Fixture setup exits the bootstrap directly; it does not return a missing-capability result to a repair caller | Fixture errors do not initiate tool replacement and previous success stays unchanged; actual tool-command failures retain the existing repair path |
| Rust metadata lists installed components but compiler, Cargo, formatter or Clippy is unusable | Stable Cargo checks, format-checks and lints an isolated dependency-free crate offline; a failed capability resets and reinstalls the stable toolchain, then repeats the same checks | Only actual capability success records Rust reuse or installation; failed repair preserves the prior receipt |
| pnpm reports the pinned version but its import worker is missing | Owned pnpm must install a tiny local tarball offline into a private package/store and the imported module must return its known value; failure uninstalls/reinstalls pnpm through owned npm and repeats the probe | Version-only and zero-exit-without-import cases cannot count as reuse or successful repair |
| Cloud startup sees a ready borrowed UI checkout or vendor parent | Installed canonical UI owner checks `requireOwned`; its one borrowed-root classifier also drives existing preparation, which detaches a checkout link or refuses a borrowed parent | Private readiness is verified again before success; default read-only checks can still inspect borrowed frozen input without effects |
| Pinned UI checkout lacks a declared package entry file, or that file is empty/not a regular file | UI preparation owner derives required files from package manifests; its offline check refuses reuse and its existing preparation builds them | `ui=prepared` only after the final owner check passes; no arbitrary content-integrity claim |
| A package declares wildcard exports or typesVersions targets | The concrete-file check skips patterns, retains required direct entries and preserves typesVersions fallback groups | Patterns are not treated as literal files; no wildcard-output completeness claim |
| A typesVersions substitution lists concrete fallback alternatives | Its ordered alternatives form one requirement; the first existing nonempty regular target satisfies it, while mappings with patterns remain outside the concrete-file check | A valid later target is accepted; a fully concrete group with no ready target is rejected |
| Browser repair stalls | Bootstrap bounds the Playwright-owned repair to 45 minutes with a 30-second forced-stop grace | Timeout exits unsuccessfully and preserves the prior success receipt |
| A warm install runs the UI preinstall hook with a missing vendored dependency | Offline configuration is inherited by nested pnpm; missing dependencies force the explicit online fallback | A fetching attempt records `dependencies=fetched`, including nested UI resolution |
| Checksum, dependency operation or readiness fails | Bootstrap exits unsuccessfully before publishing another success | Earlier receipt keeps its own timestamp; changed tool files are not claimed to be rolled back |
| UI readiness is lost during dependency preparation | Final check calls the installed UI owner again | No new success receipt; the earlier timestamp remains |
| Installed recipe or UI owner no longer matches setup hashes | Installed-artifact check refuses maintenance | No new preparation success; setup is the owner that can publish a replacement recipe |
| A prior receipt lacks an observation field | Receipt projection records that field as unknown; capability checks still decide preparation | Available prior facts are retained; only verified completion publishes a new receipt |
| Platform invokes setup again | Idempotent setup performs the same capability checks | Reused identity/assets and `mode=setup` remain distinct facts; no maintenance or platform cache claim is invented |

## MCP tools

`crates/nessa-mcp/src/mcp.rs` owns stdio transport and routing. Nessa-owned tools
live under their feature name with domain, application and infrastructure owners;
`shell/` contains command validation, runner/audit ports and the Shepherd adapter.
All additional Nessa tools use this MCP boundary. See the
[server guide](../crates/nessa-mcp/README.md).

Nessa is also an MCP client, holding the connection to each configured server
for each harness session (ADR 344, [design](design/mcp-connections.md)). The
SDK owns the client: `domain/mcp_apps/` (tool UI and UI resource values, their
bounds), `domain/mcp_skills/` (SEP-2640 Agent Skills value objects, YAML
frontmatter parser, manifest/digest verification, and static `SkillCatalog`),
and `infrastructure/mcp/` (`connection` for ids, answers and
cancellation, `stand_in` for what a harness sees, and for keeping a
forwarded `tools/call` result's `structuredContent` for the ACP worker to
attach, `servers` for the live configured set (replaced whole, read at each
opening), the open sessions and their tool lists, and a session opened once
for no conversation (`open_once`, a host's look at a server), `skills` for
SEP-2640 wire codecs and the shared server-side JSON-RPC dispatcher used by
`BuiltInServer` and `nessa mcp`, `process` for a
server's process group, `wire` for MCP's JSON, and `http` for remote identity,
bounded JSON/SSE body and recovery ownership over injected `http_exchange`.
HTTP replacement handoff and immutable peer-reply binding use `connection`'s
bounded FIFO with ordinary admission permits and reserved HTTP control capacity;
`http` owns provisional/validated binding claims
and the modern POST authorization/status policy shared by startup and recovery;
[ADR 392](adr/todo/392-remote-mcp-servers.md) maps its orderings to
`http_progress`, `http_task_panic` (a custom-adapter panic in a reply reader,
legacy stream, server stream, or recovery), the owning `http_shutdown`
close-fence tests, `connection_end`
for the Connection-private State/watch admission snapshot, `post_streams`
and their shared `post_body` test fixture, tested in
`tests/infrastructure/mcp/` against in-process and process fixtures. `crates/nessa-mcp-servers/src/` owns the stand-in rules, the session token and
the resource ticket, and a user's server as stored with the edits made to
the stored list (`domain/configured_server.rs`); `crates/nessa-conversation-local/src/mcp_servers/infrastructure/`
owns the relay and the `mcp-relay` command's own part (beside their socket in
`nessa-conversation-local`), the grants that tie each stand-in to its conversation
(each the owner's own grant, carrying what its stand-ins forward), the store an MCP App's
resources wait in behind their tickets, and the view's tool UI lookup; and
`crates/nessa-gateway/src/mcp_servers/entrypoint/` owns `GET /mcp-resources`, where a
ticket is redeemed through `ResourceTicketRedeemer`. Managing the stored servers —
`mcpServers.list`, `.save`, `.remove` and `.inspect`, their wire in
`nessa-gateway-work/src/mcp_servers` (which fits an inspection to the frame's bound) — is
`nessa-mcp-servers/src/application/settings.rs` over its ports (`application/ports.rs`),
with the adapters in `nessa-conversation-local/src/mcp_servers/infrastructure/`:
`stored_servers.rs` (the one reader and writer of `agents.mcpServers`), `config_store.rs`
(`config.json`'s edits and the lock's bounded wait, over the `ConfigFiles` port),
`live_set.rs` (the live set over the `McpServerSet` port, and `LaunchSettings`, the one
place a stored server becomes a launch), `inspector.rs` (one server started once with
`McpOnceOpener::open_once`, read within its bounds, then stopped; tested against real
processes in `crates/nessa-conversation-local/tests/mcp_servers/inspect.rs`) and
`nessa-conversation-local/src/mcp_servers/settings_audit.rs`
([design](design/mcp-connections.md#managing-the-stored-servers)); in
`@nessa/client` they are in `client.plugins`, its refusals in
`application/mcp-servers-error.ts` and its answers checked by
`protocol/mcp-servers-validate.ts`;
`crates/nessa-mcp-authorization/` (crate `nessa-mcp-authorization`) owns one remote server's consent, token
generation, refresh and revoke (ADR 392): the domain statechart, the
owner that fences a URL change before the live set is replaced, HTTPS
discovery and token calls, the loopback callback, and the non-secret
record beside the sealed token files. The optional local-storage
`physical_operation` capability serves `FileRecords` and `FileAuthorizationAudit`
with one physical slot per instance;
`records/tests.rs` and `audit/tests.rs` exercise actual file effects and input cleanup.
Manual ignored real-file benchmarks live under each crate’s `tests/` owning
`session_storage` feature, or in `crates/nessa-mcp-authorization/tests/`, and link production
libraries without private test probes. The [bounded persistence ordering table](design/bounded-physical-persistence.md)
names the adapter lifecycle boundary. `mcpServers.authorize` and
`mcpServers.revoke` are the product methods. An app call that the remote
refuses, cannot reach, or answers with insufficient scope is
`mcp_unauthorized`, `mcp_unreachable`, or `mcp_insufficient_scope`, not
`mcp_server_unavailable`.
`composition/mcp_transport_authorization.rs` in nessa-server answers the
client's `RemoteAuthorization` port with that owner.
`composition/mcp_servers.rs` takes the configured servers
into `McpServers`, the one owner of the live set, gives every provider open
the stand-ins for that set as it is then (`StandIns`, an
`McpServerSource`), gives the agents the grants, and builds the relay —
on Unix even with no server configured — and the ticket store, before any
agent is built, and builds the settings over the live set. The relay admits
each stand-in against the set's digests at its hello, then opens only what it
admitted (`McpOpener::open_as`). The digest it compares is keyed per gateway
process (`domain::ConfigurationKey`) over a server's command, arguments and
environment, its fields chosen once by `infrastructure::launch_digest`. The policy an MCP App's calls are held to is
`mcp_servers/domain/app_call.rs`, its session port's adapter
`mcp_servers/infrastructure/apps.rs`; the calls' flow, and an app's
messages and model context (#390), are the conversation service's
(`conversation/application/service/tools/app_calls.rs`, with the reviews, held
contexts and messages in flight in `app_reviews.rs` and the ports in
`mcp_apps.rs`), their audit
`nessa-conversation-stores/src/infrastructure/mcp_app_audit.rs` — with every held context's
drop written by the one recorder in `nessa-conversation-stores/src/infrastructure/context_drops.rs`,
which composition stops after the conversations — and their wire methods
`nessa-gateway-work/src/mcp_apps` ([design](design/mcp-app-calls.md)). `PUT /attachments` and `GET /mcp-resources` share
one origin rule, CORS and preflight (`server/entrypoint/origin.rs`); in
`@nessa/client` they share `application/gateway-http.ts` (the origin, the
deadline clock, and how one request ends), and an app's calls are
`client.plugins`, with its page read by `application/client-files.ts` over the `McpResourceTransport` port in
`ports/mcp-resource-fetch.ts` and its `fetch` adapter in `transport/`. The SDK's ACP binding reads a provider open's MCP servers
once (`McpServerList` in `acp/sessions/config.rs`, beside the one owner of
the server rules, `StdioMcpServer::problem_in`), holds the open's grant
(`acp/sessions/stand_ins.rs`), and puts its environment in every MCP server
entry; its worker attaches the grant's forwarded results to the completed
calls they answer, and the arguments kept when each call was accepted to
the update that names that call (`acp/sessions/forwarded.rs`). The desktop's
`workspace/adapters/gateway/tool-widget.ts` reads a gateway tool into the
transcript's `widget` part. The MCP server list is not part of the
restoration fingerprint (`acp/sessions/identity.rs`, ADR 344).

`src/conversation/adapters/agent-stream/` maps replacement gateway projections to
Nessa UI AgentEvent/TranscriptBuilder. `ui/agent-transcript-view.ts` derives one
turn-level activity row from the shared Transcript; `ui/turn-activity.tsx` opens
its ordered thought and tool detail. Neither parses provider wire formats.
Runtime-owned declined-review notices use their own ordered `local_notice` part
and stable execution-scoped identity. A stopping refusal names the rule and the
tool in that sentence. A hook that ends the turn or closes the session names the
tool and the hook's reason, as a hook notice. A deadline that settled its review
is a deadline notice. A review notice, a hook notice, and a deadline notice
may share one decimal; `noticeKind` says which decision the part is. Admission
checks each identity inside its own type. The gateway upserts selection with its later
local write evidence before the agent-stream adapter renders it; it is not a
permission decision, provider message, tool failure, or execution status.
`ui/transcript.tsx` renders a turn's terminal status once at row level,
independently of whether that turn contains text. The desktop transcript
keeps that status and the gateway's diagnostic as separate marks
(`workspace/model/transcript.ts`).

### Packaged gateway lifecycle

The shared LaunchAgents/systemd service directories retain their existing safe
read/search modes while Nessa definition files remain private ([ADR 688](adr/688-shared-service-directory-permissions.md)).
Claude directory saves share the gateway's serialized publication owner, including
durable rollback. Its owned transaction retains `Arc<Gateway>` and the injected
settings store through native receipt settlement even when command waiters drop;
[publication regression corpus](../src-tauri/tests/gateway/application/claude_publication.rs)
covers installed-command, durable, live and journal agreement. Linux replacement
validates the actual prior configuration
and reuses a generation only for the complete desired command ([ADR 689](adr/689-linux-service-definition-replacement.md)).

- `pnpm desktop:smoke` runs the `NATIVESMOKE-001` story
  (`verification/eval/desktop/stories/native-window-smoke.ts`): the desktop
  window mounts, completes a turn and opens and ends a terminal with no errors.
  It runs in Chromium with a fake desktop host. The built Linux window and its
  WebKitGTK engine are covered by `BUILTAPP-001`.
- `pnpm eval:native` (`verification/eval/src/native-build.ts`) packages an older
  and a newer `.deb` with signing keys made for that build and puts them in
  `target/eval/native`. The stories of the
  [built Linux app](../design/features/desktop/built-linux-app.md) start the
  older one through `verification/eval/desktop/native-app/`: the update, a turn,
  app packages and the vault. The `linux-desktop` job runs them.
  `src/host/load-fallback.test.ts` owns the embedded fallback's surface and
  window-size rules in the frontend jsdom gate, and
  `verification/eval/desktop/stories/load-fallback.ts` measures where it lands
  on a stage larger than the window, in Chromium.
- `scripts/desktop/stage.mjs` resolves one named stage for the Tauri command and its Vite child. Vite records the stage beside the assets it builds; `src-tauri/build.rs` resolves Tauri's effective base, platform, and `TAURI_CONFIG` layers and reads that record from the `build.frontendDist` Tauri will embed. It refuses a frontend whose stage differs from the host bundle stage, and the host accepts only an equal runtime `NESSA_STAGE` override.
- `scripts/desktop/prepare.mjs` selects runtime preparation on macOS and Linux;
  Windows leaves it disabled.
  `runtime-layout.mjs` owns the executable names used by assembly, signing, and
  bundle verification. `prepare-runtime.mjs` owns the shared native-target check,
  locked ACP harness installation, model data, and manifest publication after
  platform finalization and fingerprinting. `prepare-node.mjs` owns the pinned,
  hash-verified Node archive and safe extraction of Node plus its license for both
  platforms. Its cache objects are named by the pinned digest and published once
  from a verified private stage. Existing invalid, oversized, or nonregular
  objects are preserved and refused with their exact path; preparation never
  repairs or removes them. Exclusive publication coordinates cooperating build
  processes, while a same-user process with cache write access can still replace
  an object after one invocation has returned. `prepare-macos.mjs` supplies Apple signing; `prepare-linux.mjs`
  requires native x86_64 GNU/Linux and probes each executable without starting a
  service. A Linux build bundles that prepared resource into a `.deb`, exactly
  what a Linux release builds, and refuses `--bundles` and `--no-bundle` before
  compiling. `verify-linux-bundle.mjs` checks the runtime inside the `.deb` this
  build wrote; it is the Linux counterpart of `verify-macos-bundle.mjs`.
  `install-linux-build-deps.sh` is the one list of Ubuntu packages that CI and
  the release build against. Native Linux CI uses the explicit Ubuntu release
  baseline, with its Rust cache keyed by distribution to avoid reusing binaries
  built against a newer glibc; `ci-harness.test.mjs` checks that agreement and
  retains the `desktop:smoke` command. Its bare-Node
  [prerequisite reader](../scripts/desktop/workflow-prerequisites.mjs) checks
  any run block that mentions a desktop build against the earlier shared installer in the
  same job. Literal non-Linux hosted runners and exact step guards can
  exclude Linux; unresolved runner expressions cannot. The reader checks
  the repository's block job and step layout; it does not expand matrices,
  follow indirect scripts or parse shell, so a mention in an echo, comment
  or heredoc counts as a build.
  `release-assets.mjs` names what each
  release target publishes and its updater key: one per macOS architecture,
  and `linux-x86_64-deb`. Windows has no preparation.
- `scripts/desktop/runtime-fingerprint.mjs` identifies that complete prepared tree, including model data and installed ACP dependencies; its adjacent tests cover content, layout, and relocation.
- `src-tauri/src/gateway/application/` is the single owner of retryable startup, its revisioned projection, retained cleanup candidate, and automatic-quit dispatch authority. `gateway/domain/value_objects/lifecycle_journal.rs` validates the immutable `Intent`, `JoinedRequest`, `EffectPlan`, `EffectCompletion`, `Observation`, and `Outcome` chain with contiguous sequence, one namespace and target, operation-specific agreement between old identity, desired target, label and cleanup scope, increasing observation versions, and a distinct physical result. No outcome can settle a plan whose primary completion or observation remains unresolved, and terminal cleanup must agree with the physical result. `gateway/infrastructure/reconciliation_audit.rs` acquires the private config root, journal child, and retained directory as one transaction, retaining exact rollback authority for each newly created component until the retained binding succeeds. It then holds one stage-wide lock while it validates every final record, writes deterministic immutable names, and derives a delivery receipt only after retained-directory sync, binding and exact file read-back. Before a current attempt opens, the host settles the sole restored intent or missing observation/outcome; each native adapter decides which fresh state it closes on (the domain requires only an observation for an intent with no plan), and recovery retains the exact pending step and completion. The journal lists the steps an interrupted attempt must settle; macOS recovery settles them without running any command, adopts only an exact planned target, and otherwise closes failed, reading launchd and health through the injected `Launchctl`. Every launchd read and command in the macOS adapter goes through that one seam — status, health, bootstrap, bootout, and the agent-stop and retirement signals — with `NativeLaunchctl` as the production adapter; the stale, legacy and unavailable registrations leave through one journaled `unload_service` step. A published generation is validated inside the acknowledged `reuse-staged-runtime` plan. An unpublished generation prepares its data directory before the plan; Ready is published only after the empty-cleanup `stage-runtime` plan is accepted, and endpoint and credential reads return then. Desktop quit against that ready gateway does not wait for the copy. While the copy runs, a join onto that attempt takes the writer gate back for its journal append. The copy starts after that, and the attempt records its real completion before the outcome. Recovery of that plan settles it without replay and without pruning a directory the staging thread may still hold. Newly created private ancestry is rolled back deepest first only while each retained name still has its original identity and remains empty. Bootstrap likewise predeclares an exact bootout contingency. Each contingency is owed only when the journal holds its step's result and observation and that result is not success; the live path runs it only then, after fresh proof for a bootout that the intended target still owns the label, and runs nothing after a failed delivery. The next successful registration prunes what an interrupted attempt left, and a matching staged runtime is reused under `reuse-staged-runtime`. LaunchAgent definitions are converted through pipes, written to exclusively reserved private files, and published with anchored replacement before the directory durability fact is recorded. Quit records `DesktopQuitPolicy`/`DesktopHost`, carries one monotonic deadline through lock acquisition, dispatch, and each terminal-outcome delivery attempt; the outcome owner retains a returned error or panic, any retry denial or second failure, and the settled physical result together. The session atomically consumes a matching identity/version proof immediately before `launchctl`; manager acceptance and the fresh post-command observation remain separate. Concurrent startup callers still share one receipt owner, while physical reconciliation and audit delivery remain independent facts. `gateway/infrastructure/commands.rs` exposes startup state only to bundled windows (`BUNDLED_WINDOWS`), and owns `GatewayReader`: who may read the endpoint and the surface credential, the desktop window only once startup is ready (#419). The macOS adapter distinguishes managed, legacy, and foreign processes and requires the expected health fingerprint, generation, runtime-instance UUID, and launchd PID before readiness. `macos/generation.rs` allocates service generations; unfinished bootstrap authority remains in the same stage lifecycle journal.
- `src-tauri/src/gateway/infrastructure/linux/` owns the packaged Linux systemd user service. It refuses hosts without the account user manager, the owned `UnitPath`, the root-owned non-symlink `/usr/bin/env` launcher, or pidfd support before admitting an intent, and it repeats the UID, desktop-injected XDG config/data/state roots, pidfd prerequisite, manager owner, and path authority checks before native effects. Every refusal before intent acknowledgement states that Nessa made no service change. Linger is not required: the unit runs while its user is signed in. Linux lifecycle journals live under `XDG_STATE_HOME` (or `~/.local/state`), while definitions and immutable runtimes remain under their XDG config and data roots. It publishes a private immutable runtime and an acknowledged rendered-definition digest, plans data-directory creation, then publishes an identity-checked `default.target.wants` link and confirms enablement through `GetUnitFileState`. The unit passes the configured data root as `NESSA_DATA_DIR`; the server adds the stage and instance, so both sides name the same data directory. An installed exact owned unit that is inactive/dead with no process and no endpoint advertisement — a server that recorded a startup failure it will not retry and exited zero — is admitted like a fresh install with its installed bytes as the prior definition; on that path and a fresh install, each definition, reload, and start effect first confirms the unit is absent or has no process; every other installed unit without a corroborated endpoint is preserved. Definition and link publication predeclare transaction cleanup, run it even when completion delivery fails, retain cleanup failure beside the audit failure, and remove only the exact owned unpublished temporary. Start and stop use non-replayable `fail` jobs: the returned manager owner, unit, operation, mode, object path, and numeric job ID must agree with the plan and matching `JobRemoved` signal. Audit delivery failure after enqueue cannot cancel terminal waiting or fresh observation. The command result and a fresh typed physical state are separate facts: start succeeds only for the exact active target with native manager, invocation, PID, definition, endpoint, and link evidence, judged once the forked server advertises, the unit leaves `activating`/`running`, or the ready deadline passes, while stop succeeds only for absent or inactive/dead state. Replacement keeps the old link and runtime, journals the retirement request identity, opens a process handle through the injected pidfd seam immediately after snapshot A, requires the gateway's durable request/result acknowledgement tuple, then checks snapshot B and liveness immediately before signaling that held process. Quit uses the same seam and carries the handle through corroboration to the consume-once proof and signal. Recovery uses the admitted definition digest rather than current candidate inputs, records closed systemd states, closes an intent with no plan on whatever it freshly observes because no plan authorized no effect, closes settled plans on their last durable observation, treats an exact owned render of another target as a definition not yet replaced, never replays an unacknowledged D-Bus enqueue, and preserves ambiguous names and identities for diagnosis.
- `src-tauri/src/linger/` owns the Linux setup offer. It is not part of systemd reconciliation: registration does not read or set linger. `show` is the only logged-out claim, and it follows the latest logind read ([ADR 217](adr/done/217-linux-linger-at-setup.md)). The live adapter runs only as the ignored `linger_live` test, for the throwaway user `lt`, when `NESSA_LINGER_ACCEPTANCE=1`.
- The agent's `PATH` is decided, not inherited, and every gateway decides it for itself. `crates/nessa-login-shell` holds the value, `SearchPath` (absolute entries only, bounded, no control characters, and `excluding` the staged runtime directory so Nessa's bundled `node` never shadows the one a project pinned), and the adapter, `AccountLoginShell`, which asks the shell named in the account record rather than inherited `SHELL`. zsh is asked `-i -l -c` once, since for zsh that reads `.zshenv`, `.zprofile`, `.zlogin` and `.zshrc`; bash is asked both `-i -c` and `-i -l -c`, because no single bash reads `.bash_profile` and `.bashrc`, and the answers are combined (macOS puts the login answer first to match Terminal, Linux the interactive one); any other shell gets `-l -c`, which is also the fallback when nothing else read the login files. The shell runs from the account's home with a cleared environment, `TERM=dumb`, no stdin, its own session and process group, a 5 s deadline per probe inside one 10 s budget, a bounded read, and random markers around each printed value; a shell past its deadline is killed with its group and reaped. Besides `PATH` it prints the values of the provider selector and plumbing variables the agent descriptors list (`LaunchFacts::shell_environment`) and, for credential variables, only whether each is set. `HostEnvironment` in `crates/nessa-gateway-machines/src/agents/application/host_environment.rs` owns the capture and its generation: one capture at a time, a Re-check cancels and joins the running one first, a superseded answer is dropped. `crates/nessa-server/src/composition/agent.rs` gives the ACP child the captured `PATH` followed by the gateway's own entries, or the gateway's own `PATH` while no capture is ready; MCP servers and the background-task runner get the startup capture, which startup waits for once, bounded by the budget. The desktop host's SSH hosts use the same adapter for the `PATH` they run `ssh` with.
- `protocol/defaults/gateway-exit-codes.json` is why the gateway process stopped, said across the process boundary. `crates/nessa-gateway-host/src/core/exit_code.rs` maps each `RunError` to a code from that table — the match is exhaustive, so a new fatal error does not compile until it has one — and `Termination::report` exits with it; `RunError::Registry` keeps the credential-registry failure typed rather than flattened into a string so it can choose its own, and `RunError::Dataset` does the same for a gateway-scope store holding what this build cannot read — conversation metadata at another version or not a database, a browser-session journal replay refuses (`datasetRefused`, never retried; [ADR 202](adr/todo/202-versioned-local-datasets.md)). A receiver journal that is absent while an enrollment still owes cleanup is `receiverJournalMissing`, also never retried, and is not reported as damaged data. `src-tauri/src/gateway/infrastructure/macos/startup.rs` includes the same bytes and reads the code back from what `launchctl print` reports as the service's last exit. It never parses the log: a message can be reworded, a line can belong to an earlier run in the same append-only file, and a healthy launch mentions the same subsystems a failing one does. The log tail goes to the app's log as evidence and decides nothing.
- Not every failure is worth restarting for, and launchd cannot be told which. Its only exit condition is `KeepAlive: { SuccessfulExit: false }` — restart unless the process exited with status zero — with no condition on *which* non-zero code, verified against launchd on macOS 26 rather than read off the man page alone. So `crates/nessa-gateway-host/src/core/restart.rs` decides, on the typed fatal error, whether starting again could end differently: a configuration this build cannot parse, a credential registry it cannot read and a prepared runtime that is missing or not the one the registration was fingerprinted against cannot, while a held registry lock, a taken port, I/O and anything whose only evidence is prose can.
- Exiting zero to stop those restarts is not a diagnostic decision, because nothing will start the service again afterwards except the desktop host's next reconciliation, and the only thing that authorizes *that* is `logs/gateway-startup-failure.json`. So `core/error.rs` publishes the record — durably, under its own name, directory synced — and only then chooses the ending: published means exit zero, and a publication that failed keeps the non-zero code from the shared table, because launchd going on retrying is the old loop and survivable while a silent exit zero is a service nobody can start again. A credential-registry refusal audit is separate evidence: its success never authorizes zero, and its failure stays beside the original registry fault while the managed recovery record independently decides the ending. `core/launch.rs` decides who may do any of this: `Launch::Managed` is resolved once at the process edge from the command launchd is configured to run plus the service generation only the host's plist sets, and only it bounds the log, publishes a record, or forgets one — and only one its own generation wrote. A `nessa server` someone runs in the same data directory while diagnosing exactly this problem is `Standalone`: it keeps the table's non-zero exit codes, so scripts and other supervisors still read a failure as one, and it leaves the registration's recovery evidence untouched. `macos/startup.rs` corroborates the record against the registration being reconciled before it decides anything: it ends the readiness wait for a process launchd is not going to replace, and it is what lets the host boot out and retry a service that gave up, which is otherwise loaded and dead forever even after its cause is repaired. The reason and the exit code it carries must agree with the shared table, or it describes no run the server could have had. A record shown in a sentence is corroborated too, but decides nothing.
- Zero is also what a process that served and was asked to stop would ordinarily exit with, and under this `KeepAlive` that would permanently disable the service: a gateway killed from Activity Monitor or with `kill` would never come back, and only a hand-run `launchctl bootout` could make it startable again. So `core/ending.rs` gives a managed launch's clean stop the table's `stoppedOnRequest` code instead, and launchd brings it back a throttle interval later — which is what it did before the exit status meant anything. `launchctl bootout`, which is how that service is actually stopped, unloads the job before the status is read, so the service that is meant to stop still stops; both were verified against launchd on macOS 26. A standalone server still exits zero when someone stops it.
- Once the ending is reported, `crates/nessa-server/src/bootstrap.rs` waits three seconds at most for blocking work that is still running and then exits without it. A call into the system can wait for a person: a Keychain read that macOS asks about returns only when the prompt is answered, and no timeout around it ends the thread it is on. The gateway's own shutdown runs before this, with its own limits; whatever blocking work is still running then gets these three seconds, and the log says when that wait ran out.
- `crates/nessa-gateway-host/src/core/log_file.rs` keeps `gateway.log` within a size bound at every start: over the limit, the contents go to `gateway.log.1` and the log is emptied in place. launchd opens that file itself and hands the process the descriptor, so renaming it would strand both descriptors on the renamed inode and leave `gateway.log` missing until the next spawn; emptying the same inode keeps them. launchd opens `StandardOutPath`/`StandardErrorPath` with `O_APPEND` (verified: `F_GETFL` reports `0xa` on fds 1 and 2 of a launched job), so the next write lands at the new end rather than back at the old offset. Only the process whose own stderr is that file rotates it, matched by device and inode. A single long-lived run can still outgrow the limit before its next start; there is no rotation thread. The subscriber asks for colour only when stderr is a terminal, so a log launchd wrote carries no escape sequences.
- Every advisory file lock is released by unlocking, never by closing alone. An `flock` belongs to the open file description, so a subprocess forked while one is held inherits a descriptor onto that same description and keeps the lock until it execs — `O_CLOEXEC` closes the descriptor there, not at the fork. Closing ours would leave the file locked by a `uuidgen` or a `launchctl` that has no interest in it. `NamespaceLock` (gateway reconciliation), `Journal` (browser sessions), `RegistryLock` (credentials) and the SDK's session `Lease` each unlock on drop for that reason, and `control.rs` has a test that reproduces the shape with `dup` rather than a fork to race against.
- One gateway per stage and instance is enforced three times over, and each layer catches what the one above it cannot. launchd allows one loaded service per label, and the label carries the stage and instance. The per-label reconciliation flock in `Library/Application Support/Nessa/gateway-locks/` serializes two hosts reconciling the same label. The credential registry's own lock — taken with `try_lock_exclusive` and held for the life of the store, over a registry that is itself per stage and instance — refuses any second gateway process, including a hand-started `nessa server` that launchd knows nothing about. That refusal has its own exit code (`alreadyRunning`), because reported as a registry fault it reads as corruption when it is the exclusion working.
- An update never runs two gateways at once. A stale managed service is asked to retire over `SIGUSR2`, must durably acknowledge with matching identity before anything else happens, and is only then booted out; the replacement is bootstrapped after that. A retirement that is not acknowledged returns an error with the old service still running, rather than booting out on a hope.
- `startup.rs` reads `launchctl print`'s exit fields in the shapes launchd actually prints, checked against it rather than assumed: `last exit code = 0`, `(never exited)`, a bare number, a sysexits number annotated as `78: EX_CONFIG`, `last terminating signal = Segmentation fault: 11` (which replaces the exit code line rather than joining it), and `last exit reason = JETSAM_…`. A missing program is launchd's own `78: EX_CONFIG`, not the 126 or 127 a shell would report, so that is what names an unlaunchable runtime. A signal outranks an exit code, and a signal line that cannot be read resolves to unknown rather than falling back to a code it contradicts.
- Readiness stops waiting once three consecutive half-second checks agree the process exited and was not replaced, well inside launchd's five-second restart throttle, so a crash loop reports in about a second and a half instead of at the seventy-five-second deadline. A live process may take sixty seconds to answer and still succeeds. The port, launchd and the clock reach it through `ServiceWatch`, so the timing is tested rather than asserted: a fake advances a virtual clock when the loop sleeps and records the instant of every `launchctl print`. That covers a slow-but-healthy start keeping its whole deadline, a crash loop giving up inside two seconds, a process returning between deaths restarting the count, and the subprocess staying spaced at the liveness interval rather than running every poll. Changing any of the three constants fails those tests. The panel gets one sentence, naming the cause when the server named one, and the exit status, log tail and readiness message go to the app's log. An exit line the host cannot read resolves to unknown, which never shortens the wait; the deadline is unchanged for a process that is alive.
- `src-tauri/src/gateway/infrastructure/macos/staging.rs` copies the bundled runtime to private immutable per-label/fingerprint directories, removes removable bundle-supplied extended attributes, syncs both cloned and byte-copied files, and verifies full-tree parity with the packaging digest before the exclusive rename. A published generation is validated before any service change. An unpublished generation is launched from the bundle first; the server advertises that launch's fingerprint only when the tree digest matches it. Its copy is published after that service is up, once the empty-cleanup `stage-runtime` plan is accepted, and surface readiness does not wait for the copy to finish. The copy is one `clonefile` of the source tree, then one thread sealing each directory (mode `0700` and the same extended-attribute normalization as a file) and each file, then `sync_all`; a volume that cannot clone copies one file at a time. Progress counts files whose `sync_all` has returned and is a host event separate from gateway startup. The host retains the latest report, and a bundled window that subscribes afterwards reads that snapshot. The injected launchd adapter remembers a successful validation only for the exact path, fingerprint and private root directory filesystem identity, so later reconciliation does not hash the full tree again; a different or replaced generation is validated normally. Existing versions are retained. A published generation's launchd arguments name that directory; an unpublished generation launches from the bundle, and its copy starts only after the data directory is prepared and the empty-cleanup `stage-runtime` plan is accepted. No search path derives from it — the gateway addresses `nessa`, `node`, the ACP entry and `nessa-mcp` absolutely, so the staged directory is on neither the service's `PATH` nor the agent's. Tests cover cache identity, cross-language Unicode/framing parity, private permissions, symlinks, rejected special entries, normalized file and directory metadata, corrupt/existing versions and interrupted attempts.
- `src-tauri/src/gateway/infrastructure/macos/pruning.rs` collects the staged versions nothing can be running, under the same per-label lock, once the service has advertised its identity. `removable` is the whole rule and is pure: a published fingerprint directory goes only when it is neither the registered nor the running version and neither an unanswered retirement request nor an unacknowledged fence names it. `RetirementEvidence` carries `retired` for exactly that distinction: admission fencing needs only a recorded cause, while collection needs to know whether the old gateway finished and was booted out. An interrupted `.staging-` attempt goes because holding the lock means nobody is staging; every other name is left alone. `RuntimeVersions` is the directory seam, so the rule is tested without a filesystem and the real `LabelDirectory` revalidates each entry as a directory this user owns before removing it. No single entry can stop the pass: a refused removal, an entry the directory will not yield, and an entry with no valid text name are each reported and stepped over while the recognised versions beside them are still collected. Only a directory that cannot be listed at all ends the pass. What is reported is typed rather than a message string, so each line says what actually happened: a path appears only for an entry a removal was really attempted on, and a lossy rendering of an unusable name is never presented as somewhere to look. Failures are reported with their path and never reach registration's result. Reconciliations that return an error collect nothing, because the version they were replacing may still be running.
- `crates/nessa-conversation/src/desktop_runtime/` owns validated upgrade correlation, the admission-and-cleanup retirement use case; its private request/result/audit files are in `crates/nessa-conversation-local/src/desktop_runtime/`. A managed old gateway stays alive until it has durably acknowledged retirement; launchd performs replacement only after that acknowledgement.
- `crates/nessa-server/src/composition/desktop.rs` bootstraps private local access and injects bundled provider paths. Before desktop health is published, the configured fingerprint must be both the manifest field and the packaging digest of the tree being served. Managed OpenCode launch resolution remains live in `composition/current_agent.rs`.
- `settings.stopAgentsOnQuit` controls agent cleanup on desktop exit; launchd owns gateway lifetime independently.
- `settings.onboarding.completed` records that first-run setup finished. `src-tauri/src/lib.rs` opens the setup window only when it is false. `panel::finish_setup` owns the whole handoff and its order — summon Nessa Panel (`ToPanel::SetupFinished` on the link, which launches the panel app when it is not running and waits until the message is on the connection), record completion, close the setup window — in the Nessa process that outlives that window; a panel that cannot be reached abandons the handoff and writes nothing, while a refused write is logged and the close still happens. `src/host/window.ts`'s `finishSetupWindow` is a single invoke of it, carrying only whether setup was finished or left (`isOnboardingCompleted`), and maps the reported steps onto the `SetupHandoff` outcomes. `src/onboarding/application/setup-recovery.ts` decides what the setup window shows when it is still there afterwards: a panel that never came up offers the handoff again, a panel that came up over a window that would not close offers only that window's close. The `Destroyed` handler in `lib.rs` is a safety net for dismissal and crashes, not the handoff's cleanup path. The debug-only tray item, in Nessa Panel, asks Nessa (`ToNessa::RestartSetup`) to clear the flag through `panel::restart_onboarding`.

### Updating the app itself

- `src-tauri/src/updater.rs` asks the release endpoint in `tauri.conf.json`
  (`plugins.updater`) once per launch, spawned from the end of `main.rs`'s `setup`
  so it cannot delay the panel or first-run setup. Its `offer` is the whole rule
  and is pure: only a newer published version produces anything, while being
  current and a check that did not complete both produce nothing at all. A failed
  check is expected (an offline machine) and goes to stderr, never to the screen.
- The panel is the only surface, and the tray has no update item at all. A found
  release is kept in `updater::Announced` and sent to the panel window alone
  (`host::UPDATE_AVAILABLE`); the panel also asks for it on mount through
  `updater::available_update`, because the check can finish before that page has
  listeners — or while the panel is closed, in which case the update simply waits
  there. Both read the one value the host holds. No dialog, prompt, or window is
  involved, and setup is a different window, which is what keeps the check safe
  to run while setup owns the screen.
- `src/panel/application/update-surface.ts` owns everything the panel decides:
  the notice above the composer, the tab the install opens, the download's line,
  and the dismissal. It is pure and tested beside itself. Dismissal is scoped to
  a version and to a launch — it lives in the panel's own memory and is never
  written down, so a newer version notices again and the same one does not until
  the app restarts. `src/panel/adapters/use-update.ts` is the wiring: three host
  subscriptions, the question on mount, and the invoke that starts the download.
- The check, the download, and the install all run in the host process, so the
  webview neither calls the updater nor reaches the endpoint: `install_update`
  is an app command, so no capability grant and no `connect-src` entry exist for
  it. `src-tauri/capabilities/` stays as it was.
- Progress comes from the plugin's own chunk callback, throttled by
  `updater::worth_reporting` to one event per whole percent — or, when the server
  declares no length, one per 256 KiB — so a real artifact does not send
  thousands of IPC messages at a bar with a hundred positions. A download the
  server did not measure draws an unmeasured bar rather than a made-up
  percentage.
- A refused install is the one update failure that reaches the screen, because it
  is the one somebody asked for: `host::UPDATE_FAILED` turns the tab's line into
  a plain statement and a retry, and the update goes back in its slot so the
  retry has something to download. A refused *check* stays on stderr.

#### Watching the update flow locally

One recipe. It publishes nothing and needs no release build.

- **`NESSA_FAKE_UPDATE=<version> pnpm app` — the decision, with no network.**
  A debug build reads the variable and answers the check from it instead of
  asking the endpoint, so the panel's notice offers 9.9.9 within a second of
  launch, with no server, no artifact, and no signing key. It is the inner loop
  for `updater::offer`, the notice, the tab, and the dismissal.
  `updater::simulated` is the whole rule: a `major.minor.patch` of digits is
  announced, an unset or empty value is an ordinary run, and anything else is
  reported on stderr and falls through to the real endpoint — the value becomes
  the notice's own text, and "Update available / banana" claims something no real
  check could have found.

  Nothing is faked beyond the answer. There is no release behind the offer, so
  taking the install downloads nothing, installs nothing, and restarts nothing;
  it travels the same `UPDATE_FAILED` path a refused download does, so the tab
  says so rather than sitting at nought per cent. Everything this path needs
  — `SIMULATED_UPDATE`, `simulated`, `SimulatedReleases`, `SimulatedUpdate`, and
  the two call sites — is `#[cfg(debug_assertions)]` and is not compiled into a
  release build at all, the same shape as `tray.rs`'s `SHOW_SETUP_ITEM`. A
  shipped app that can be told an update exists is one an attacker can tell that
  to. The tests are gated the same way; `cargo clippy -p nessa-app --all-targets
  --release -- -D warnings` is what proves the release arm still builds clean
  with none of it present.

  It does not touch the endpoint, the manifest, the download, the signature, or
  the install. It is the panel and the decision, nothing else — including the
  tab's refused state, which is the one part of a real download it can show.

#### Verifying the updater before a release exists

This needs a gate, because the updater has one failure that cannot be repaired after
shipping: if `plugins.updater.pubkey` is not the public half of the key releases
are signed with, every shipped build rejects every update forever and the only
remedy is a manual reinstall by every person who installed it. No later release
can fix it, because no later release can be installed.

- `src-tauri/tests/updater_key_pairing.rs` is the key-pair gate, and it is fast
  and automatic. It signs a fixture with the release private key through
  `pnpm tauri signer sign`, then verifies that signature against the pubkey read
  out of `tauri.conf.json` — read, not copied, so the gate cannot drift from what
  ships. It verifies through `minisign-verify`, a `[dev-dependencies]` entry and
  the same crate `tauri-plugin-updater` resolves to at runtime, decoding the
  base64 wrappers and allowing legacy signatures exactly as the plugin's
  `verify_signature` does; a pass is the real verifier saying yes. Nothing about
  it is compiled into the app. `scripts/desktop/config.test.mjs` still checks the
  key's *shape*, which a well-formed key from the wrong pair passes.

  A *mismatch* fails everywhere, unconditionally. The private key is absent from
  an ordinary `cargo test`, and that prints a loud multi-line skip naming what
  went unverified rather than a quiet pass. Wherever the key is present — above
  all the release workflow, which holds it as `TAURI_SIGNING_PRIVATE_KEY` — set
  `NESSA_REQUIRE_UPDATER_KEY_PAIRING=1` and the absence becomes a failure too, so
  a release cannot be built on a runner where the secret silently went missing.
  A release job must run this test with that variable set before it bundles.

- `scripts/desktop/updater-manifest.mjs` holds the `{os}-{arch}` target key the
  plugin looks up, the manifest fields and the artifact locations.

  Redirection is a build-time `--config` merge and nothing else. The shipped
  `tauri.conf.json` keeps the GitHub endpoint and gains no switch: a setting that
  redirects the updater is a setting an attacker can redirect it with.

  `APPUPDATE-001` runs the download, signature check, install and restart in the
  packaged Linux app. On macOS they are tried by hand: run `pnpm app:build`, then
  `node verification/eval/desktop/native-app/update-harness.ts`, which signs and
  serves that build and prints the command for the older one. Its `--check-only`
  serves a manifest with nothing behind it for a dev run.

  What the gate does not cover: that the release workflow signs with the key the
  gate was run against (run the gate *in* that workflow), and GitHub's release
  hosting, redirects, and TLS, which only a published release exercises.

The first update from a gateway that predates retirement acknowledgement uses a
single explicit legacy bootout after its sole listening PID matches the exact
loaded launchd service PID. A listener
found only by port is never stopped. Later updates exchange correlated records in
`gateway-upgrade/` under the running gateway's namespace, fence new conversation
commands, join admitted commands, close owned agents, record the transition, and
then replace the service definition. Failed or contradictory acknowledgement
preserves the old process. An admitted retirement cause fences admission even when cleanup or audit fails;
that evidence forces a stale-service retry and, with one exception, never
authorizes bootout. A result that did not retire names why, as `refusal` from
`protocol/defaults/gateway-retirement-refusals.json`. The exception is
`data_missing`: nothing the gateway started still holds resources, by the SDK's
own cleanup fact, and the gateway's conversation data is gone. The host then stops the
old service itself: launchd unloads it under its own plan,
`unload-unretirable-service`, and systemd stops the unit with its ordinary stop
step (ADR 221). A pending
request for the live instance/generation also forces retry if result publication
failed; stale requests for other instances or generations do not. Successful
results retain the original validated lifecycle principal, cause, and correlation as durable retirement fences;
fresh requests never delete them, and the host syncs a correlated success before
bootout. Installation failure preserves the desired registration and any loaded
replacement for forward recovery, without restoring an old definition or stopping
an unretired new process. UI retry starts reconciliation again rather than
reusing an earlier startup error.

### Automated dependency guard

`pnpm architecture` checks frontend vertical imports and explicit Rust imports and
qualified references in SDK, auth, server, MCP, and desktop gateway
domain/application modules. Domain references cannot reach application DTOs,
adapters, runtime libraries, or OS effects; application modules
cannot reference concrete infrastructure/composition. Imports, expressions, types,
and attributes use the same boundary policy; comments and literals are masked.
The guard and its negative fixtures run in CI with bare Node. Standalone Tauri
discovery excludes local agent worktree copies. The retirement-refusal protocol
agreement test lives in `src-tauri/tests/gateway/infrastructure/retirement_refusal.rs`,
outside its domain value. This is a source-level path check, not a Rust module
resolver: macro expansion, names reached through aliases or transitive re-exports,
lifecycle ownership, and semantic DTO relationships still require compilation
and review.

`scripts/check-runtime-dependencies.mjs` separately follows Cargo's resolved
package IDs from the server, SDK, auth, local-storage, data, images, and MCP packages.
It rejects reachable Tauri desktop-framework packages under the default and
all-feature workspace configurations, including renamed and transitive edges,
while allowing the unrelated desktop application graph. Cargo metadata includes
dependencies for every target, with the features of every member joined. Each
package is therefore held to what `cargo tree` says it builds on its own, so a
feature only the server turns on, or another crate's test dependency, is not
counted against a client. The check and its Cargo fixture run once in the
platform-independent `gateway-contract` job with bare Node and Cargo.
`scripts/architecture/database-free-crates.mjs`, run by the same check, asks
Cargo about nessa-session-records alone and refuses a database, one of our I/O
tools or an adapter anywhere below it. It also refuses the session store
anywhere below nessa-client-core.

### New-context layout from day one

Use `context/domain`, `context/application`, and `context/infrastructure` for new
Rust features. Application owns ports/DTOs and orchestration; infrastructure
translates external protocols and effects. Keep UI and transport entrypoints as
outer adapters. The existing TypeScript vertical uses `model`, `application`,
`adapters`, and `ui` for those responsibilities.

Create concrete owners and module maps even for a small first feature. Layout
is not a reason to invent a domain entity, generic runtime, or registry: a host
integration with no domain rules can begin with application and infrastructure.
Place each next real rule in its prescribed role rather than leaving everything
in one catch-all file. New MCP shell code is the small Rust example; the desktop
gateway context demonstrates an application port with native adapters. Older SDK
paths remain current until the coordinated TODO updates all consumers.

## Outbound webhook foundation

The outbound [webhook foundation](design/webhook-delivery-implementation.md)
is the `crates/nessa-webhooks` crate: immutable delivery and destination
values in `domain/value_objects`, message/transport ports, registrations and the
outbox port in `application`, and JSON, HMAC, DNS, HTTPS and the private outbox
in `infrastructure`. Its tests use the same layer names under the crate's
`tests/`. The parts that meet the conversation context live in
`crates/nessa-webhook-delivery/src/webhooks`: admission, the principal share, the
canonical record source and the runtime. There, `application/admission.rs` combines current credential
effect holds, principal grant revision holds, checked conversation metadata and
the existing conversation Cedar evaluator. Credential mutation fences live in
the auth registry; principal/resource fences remain in the grant store.
`application/outbox.rs` publishes the persistence port and limits.
`infrastructure/outbox` owns the private database: `store` owns the lifetime lock
and bounded physical operations; `schema` publishes and validates every owned SQLite definition against its one SQL schema; `stored` validates restored
identity and scope; `cursor` decodes complete cursor values for startup and live
reads; `audit` owns closed typed historical records and validates transitions
through the domain owner; `codec` owns the current serialized values; `capacity` owns
accounting; `queue` advances source cursor and delivery together; `journal` owns
state/audit commits, source-change context and retirement; `publication` writes
immutable audit files and exact acknowledgements; `restoration` exhaustively
correlates every audit variant with retained facts and owns delivery-history
validation before effects; `retirement` retains bounded secret-free original
identity/stop facts and the exact retirement audit identity through lost
acknowledgement; `source_reset` owns immutable original reset facts and first-capture
membership (`source_reset/store.rs`) and bounded reference retention; `registry`
persists installation target facts. `infrastructure/outbox/stop.rs` is the single
bounded retained stop codec shared by live, retired and audit state.
`application/registration_stop.rs` consumes the actual held Auth fact and derives
the lifecycle projection; it grants no delivery permission and is not a command
supervisor. Auth owns retained revocation decoding separately from its
current-credential binding. `application/registration.rs` asks the
existing auth owner to issue and correlates the returned credential/transition,
then installs under a current credential hold. `infrastructure/outbox/intents.rs`
retains bounded immutable private proposal/configuration facts across uncertain
auth and installation acknowledgements; they supply no permission verdict.
The installed registration references that original intent, and transactional
retirement deletes the private configuration together with the registration. Tests are
the crate's `tests/infrastructure/outbox.rs`, with shared reset ownership cases in
`tests/infrastructure/outbox/source_reset.rs`.
`composition/webhooks.rs` loads private registration configuration;
the server's `webhooks/infrastructure/runtime.rs` owns public issue/revoke/grant commands and shutdown.
`runtime/delivery.rs` composes canonical principal reads, contiguous durable
queueing, fresh dispatch admission and signed HTTPS. It finds the chats a
registration may deliver through `ShareGrants::principal_conversations`, a
bounded list of candidates and not permission to read them: each one is admitted
afresh before its records are read. `composition/root.rs` starts
that worker after fallible startup and joins it through product cleanup.
The server's `tests/webhooks/infrastructure/product{,_delivery}.rs` exercises public product
commands with disposable authorities and an isolated TLS recipient. Whole-feature
review, source-matched platform CI, browser and conversation stress qualification
remain incomplete; mounted fixtures alone do not establish readiness. The outbox
does not supply permission or open a listener.

## Browser sessions

Browser sign-in lives in three places. `crates/nessa-browser-sessions` is the use case:
`application/` signs a browser in, reads and ends its session through the port
`SessionStore`, asks the port `TrustedOrigins` whether an origin may hold one, and keeps
the waiting login codes; `domain/value_objects/` owns the session state, its exact
HTTP(S) origin and its rolling idle lifetime. `crates/nessa-browser-session-store` keeps
the sessions and why each one changed in a bounded SQL journal, and in memory for tests.
`crates/nessa-gateway/src/browser_session/entrypoint/http.rs` translates cookies and
requests. `nessa-server` opens the journal, and
`composition/browser_sessions.rs` says which refusals stop the gateway for good. The entrypoint's module map
exports handlers and origin checks. Composition enables plain browser HTTP only
for a dev/CI gateway bound to numeric loopback. Server
composition chooses storage. The product socket retains mandatory authentication
and per-operation authorization for both native and browser sessions. Browser
storage retains only the credential ID, bound origin, and idle-lifetime evidence;
the auth registry resolves current identity and access state on every admission.

## Agent readiness

`crates/nessa-gateway-machines/src/agents/` answers which coding agents could actually
start here, before there is a session to authenticate with.
`AgentId` — which carries the one name an agent is known by outside the
server, because configuration, this route, the socket and the conversation
records on disk must all spell it the same way — is `nessa_types::agents`,
since a device reads that name too. `domain/value_objects/` owns the host's
three-way `HostAnswer`, and the `Readiness` rule that turns two answers into one
thing to tell the person;
`application/` owns the `AgentProbe` port, whose typed `ProbeFailure` keeps "not
signed in" apart from "could not tell", the `ReadAgentReadiness` use case that
only asks and maps, and `AgentReadinessCache`, which keeps the last answer: only
the gateway (at start and on each `HostRuntimes` change) and the authenticated
`agents.listRuntimes` read start a probe, one at a time, and the
unauthenticated route reads what is kept, never starting one
([agent readiness cache](state/services/gateway/agent-readiness-cache.md));
`infrastructure/local.rs` asks this machine about every configured agent, owning
only the order sources are asked in and what an unanswered source means, with the
launch files and config directories resolved once in composition;
`infrastructure/claude.rs` and `infrastructure/codex.rs` each hold
what is true of that agent alone — where it keeps a credentials file, whether it
has a keychain item or answers for its own store by being run — and
`infrastructure/credentials.rs` holds what makes a file a sign-in, which is the
same for both, so a third agent
gets a third sibling rather than a branch inside either; the gateway's `server/entrypoint/agents.rs` owns the wire
vocabulary and the cross-origin rule for `GET /onboarding/agents`, and answers a
reading it could not obtain with 503 rather than an invented readiness.
The gateway names no part of this crate. It asks through its own port,
`product/shown_agents.rs`: whether an agent is known, what is listed, how ready each
is, and when that changes. `nessa-server`'s `composition/shown_agents.rs` answers it with the
listing and the readiness cache here, which reads through `LocalAgentProbe`. Tests under
`tests/agents/` split domain rules, application orchestration, the shared
reader's bounds, the local probe's failure modes, what makes
a file a sign-in, and each agent's own conventions; the gateway's
`tests/server/agents.rs` holds the HTTP boundary, over a stand-in for the port, and
`tests/agent_programs/readings.rs` in this crate the words each agent is told as.

OpenCode readiness and cold opening instead share `composition/current_agent.rs`.
Each managed call reads one exact managed launch and one scoped credential
snapshot; a standalone call combines its explicit launch with the environment
credential captured at composition time. Readiness maps that evidence without
carrying the secret, and a cold slot builds an owned provider from a fresh
observation. The blocking effects have one bounded lane whose native task retains
its permit after caller timeout or cancellation. The actual executable-use
admission remains in the SDK immediately before process spawn.

The same context defines `AgentCredentialSource`; one local adapter reads
standalone Claude environment credentials before the Nessa login-keychain item,
while preserving API-key versus OAuth meaning. Desktop composition writes a
validated API key to that same durable stage/instance account through its own
application port and records secret-free intent and outcome evidence. Its values
and account namespace come from
`nessa-agent-credentials`; `protocol/defaults/agent-credentials.json` is the one
infrastructure mapping for the Security.framework service and the Claude and
OpenCode item names. `CredentialedClaudeProvider` is the provider adapter that
reads the same injected source as readiness on a blocking worker for each process
open. Packaged OpenCode reads the source once per observation and accepts only
an API key, which it supplies to that owned process generation. Standalone
OpenCode never reads that source; it uses only the environment value captured
by its static profile.
Neither adapter puts the source value in settings, plist, arguments, audit records,
or logs.

## Export cut

The gateway's export cut and deletion inventory (#271, the capture half of
#272) is the `crates/nessa-backup/` crate; paths below without a crate are
in it. What meets the conversation context is in `crates/nessa-server-backup/`,
under `src/backup/`: `gateway.rs`
(`capture_namespace`, the sources over the namespace's stores),
`outbox.rs` (both outboxes), `admission.rs` (the conversation service's
admission lock) and `committed.rs` (`CommittedInventory`, the
`FenceCapture` the conversation context calls), with the tests that drive
a whole namespace in `crates/nessa-server-backup/tests/backup/`. The ordering table is
[the export cut](design/export-cut.md). `domain/` says what a cut may hold
and which stores it names. `application/` holds the conversation service's
admission lock only while it pins each store and appends fences already
committed, then releases it and reads, macs, and publishes from those
snapshots. `infrastructure/` reads the namespace, including `device/outbox/` and
`environment/outbox/` under each directory's `outbox.lock`, within the files and bytes one lease may keep, and writes the bundle. After a deletion, unshare, credential revocation, or pairing cancellation commits, the gateway records that fence through `infrastructure/cedar` without taking admission and without publishing a bundle. The Cedar decision is appended to `backup/inventory-decisions.jsonl` before the log is written. The
mac key stays beside the deletion inventory and is not part of the bundle.
`domain/restore.rs` decides quarantine paths, the seal, fence omission, and
which deferred line an open must match. `application/restore.rs` runs stage,
accept, and open. `infrastructure/quarantine.rs` writes the partial directory,
reads record JSON, and streams one deferred conversation. It keeps the
ancestor directory open and runs the lock, the partial tree, the session
publish, and source retirement through that handle. A checked session or
sealed file stays on the handle that was written until publication links
its name.
`infrastructure/cedar` permits a person or the gateway surface to stage, accept,
or fetch when the cause is operator, and forbids a device, peer, environment
peer, or worker. The ordering table is
[quarantined restore](design/quarantined-restore.md).

The separate `nessa-backup-verify` binary in `crates/nessa-server-backup` enters through
`backup_verify_main.rs` and `backup_verification.rs`, without gateway bootstrap.
`entrypoint/arguments.rs` parses explicit input paths; `application/verification.rs`
authenticates and streams the supplied cut through read-only ports;
`domain/verification.rs` owns validated cut metadata; `application/verification_format.rs`
owns the typed decoding port and authentication offsets. `infrastructure/manifest_decode.rs`
and `deletion_decode.rs` own persisted grammars, shared by live storage and the injected
`ExportFormat` verification adapter. The directory and
key readers live in `infrastructure/verification.rs`. Tests follow these owners
under `nessa-backup`'s `tests/verification*.rs`; `nessa-server-backup`'s `tests/backup_verifier.rs` exercises the
actual binary. [Standalone verification](design/backup-verification.md) defines
the limits and the remaining restore contracts (#270).

`backup_plan_main.rs` and `restore_planning.rs` in `crates/nessa-server-backup` expose the separate
`nessa-backup-plan` inspection command. `application/restore_planning.rs` forwards
the application's format port to the verifier; composition supplies the shared
`ExportFormat`. It reports omissions, unresolved prerequisites and unimplemented
quarantine/import ordering; it acquires no activation or destination capability.
`backup_output.rs` owns JSON output for both offline commands.
`nessa-backup`'s `tests/restore_planning.rs` and `nessa-server-backup`'s `tests/backup_restore_plan.rs` cover the
application decoder refusals and actual process. [Offline restore planning](design/offline-restore-planning.md)
defines that command's boundary; #324 storage changes remain separately owned.
`nessa-server-backup`'s `tests/backup/restore.rs` covers quarantine, acceptance, audit failure, and the
oversized-session drill. The plan command does not call those use cases.

`backup_restore_main.rs` and `restore_command.rs` in `crates/nessa-server-backup` are
`nessa-backup-restore`: stage into `destination/quarantine`, accept onto the
empty `destination/live`, list deferred conversations, and open one.
`application/gateway_restore.rs` is the accepted-live check, the credential
and outbox refusal, and the deferred open `sessions.get` calls first.
A namespace pointer that is not an accepted live restore refuses gateway
startup. `nessa-server`'s `tests/backup/gateway_restore.rs` is that drill.

## Attachments

[Phone file uploads](design/phone-file-uploads.md) describes #1149's stored
references and dispatch boundary. SDK `prompts/value_objects/uploaded_file.rs`
owns original-file identity and bounds; `providers/input_files.rs` defines the
resolver port. `ProviderSession` prepares only the delivery copy. The server's
`conversation/application/input_files.rs` owns lease-scoped orchestration and
truthful automatic-delivery evidence; `nessa-conversation-stores/src/infrastructure/input_files.rs`
implements retained local placement. SSH reuses the existing lease fetch/inbox.
Both phone journals and product views retain original references. SDK lifecycle
WorkPermit remains the sole authority for preparation cancellation and native handoff.

The phone file-input adapter separates capability dispatch in
`crates/nessa-conversation-stores/src/infrastructure/input_files.rs` from Unix
retained-handle placement in `input_files/unix.rs`. The selected shared workspace
root is acquired by `nessa-local-storage::PrivateDirectory::open_shared_root`;
its locator ancestry stays caller trust, while root ownership and binding remain
checked. Private delivery-copy tests live in
`crates/nessa-agent-domain/tests/domain/agent_execution/uploaded_delivery.rs`.

`crates/nessa-app-package/` validates held static app packages and owns the
portable manifest contract. The JSON reader is in `infrastructure/manifest.rs`.
`domain/static_package.rs` requires canonical asset paths, an exact declared
HTML entrypoint, and matching byte counts and SHA-256 digests. The owned record
uses the validated extension app identity from `nessa-types` and preserves the
verified bytes. See the [package contract](../crates/nessa-app-package/README.md).

`crates/nessa-artifacts/` (crate `nessa-artifacts`) owns artifacts: their
versions, their bytes, the chats that link to them, the answer each request was
given and the record of every change. `application/store.rs` is `ArtifactStore`,
the order of steps between two ports it owns: `ArtifactRecords`, one database
transaction per change, and `ArtifactBytes`, one file per version under a name
used once. `infrastructure/sql/` is the records on SQLite and Postgres through
`nessa-data`, `infrastructure/files.rs` the bytes in a private directory. Behind
the `test-support` feature, `infrastructure/memory/` stands in for both and
`infrastructure/faults.rs` makes either port slow, offline, deposed, malformed,
absent or unsure of its outcome. `domain/comments.rs` is what a comment may be
and how a page of them is cut. `domain/heading.rs` reads a document's
first heading. `crates/nessa-artifacts-core/` decides what a write, a link and a
chat's deletion do, and whether a heading or the name is the title, with no I/O
and Kani proofs. The rules are in the [artifact store feature](../design/features/gateway/artifact-store.md).

An app's records ([plugin records](../design/features/gateway/plugin-records.md))
follow the same layers: `nessa-apps-core/src/record.rs` decides revisions, limits
and cursors, `nessa-app-package/src/domain/record.rs` holds keys and values,
`infrastructure/record_json.rs` checks that a value is JSON, and
`infrastructure/record_store.rs` keeps them in the installed-app database.
`nessa-installed-apps/src/records.rs` is the use case, `record_changes.rs` beside it wakes
who follows them,
`nessa-gateway-work/src/records.rs` the page's methods, and
`nessa-server/src/composition/record_tools.rs` the built-in `nessa-records` tools
an agent in the app's chats uses. Packages built in other repositories and shipped
with Nessa are in `nessa-app-package/shipped/`.

`crates/nessa-attachments/` (crate `nessa-attachments`) owns the files a
conversation uploads so its messages can refer to them. The HTTP upload route
(`http.rs`) and the adapters that meet the conversation context
(`conversation.rs`) stay in `crates/nessa-gateway/src/attachments/`. `domain/value_objects/` describe a file
(`Attachment`: digest, `MediaType`, size, which must all agree), the verified
`Caller` behind an action, and one `UploadTicket` with its five-minute
`TicketLifetime`; `domain/entities/` owns the `Hold`, one conversation keeping
one stored file and remembering the file that was uploaded to produce it;
`domain/aggregates/` owns the `TicketBook`, where single use, expiry, replacement
by the same request made again, withdrawal, and the bounds on outstanding
tickets (in all, per organization, per conversation) are decided together. `application/` owns
`AttachmentService` and its ports: `AttachmentStore` and `StagedUpload` for
bytes, `AttachmentAudit` for evidence, `ImageNormalizer` for turning an uploaded
image into the one that is kept, `ConversationOwnership` for asking who owns a
conversation without opening an agent, `TicketSecrets` for randomness, and
`UploadBody` for a transfer however it arrives. `infrastructure/store.rs` keeps
bytes once per digest under `attachments/blobs/` and one record per hold under
`attachments/holds/<sha256(organization)>/<conversation>/`, private, with every
name derived rather than copied from input and one lock ordering every change.
Holds live until their conversation is closed or deleted, and a hold written
for a conversation deleted while its bytes were still arriving is taken back;
`audit.rs` commits one private record per transition; `conversation.rs` and
`images.rs` implement the conversation context's `ConversationAttachments` and
the SDK's `UserImageSource` on top of this context. `entrypoint/http.rs` is
`PUT /attachments` and its preflight: it authenticates nobody, acts only on a
ticket the authenticated socket issued, streams the body, and answers with the
stored reference. `crates/nessa-gateway-sessions/src/attachments` answers
`attachments.beginUpload` and `attachments.writeUpload`.
`product/file_access.rs` reads a held file for `artifacts.read`, which
`nessa-gateway-work/src/artifacts/files.rs` answers.
Composition builds the store once in `composition/attachments.rs` and hands out
the service (shared by the socket and the route through a narrow `FromRef`), the
conversation port, and the image source; it is composed only when an agent is.
The normalizer is an argument of that factory: `infrastructure/normalizer.rs`
fits every upload that says it is an image to the selected model's `imageInput`
limits from the SDK catalog, through `crates/nessa-images`, reading the encoding
from the bytes and never from the declared type. Composition also hands it the
running system's image decoder, which is the one thing here that reads outside
this process, so a test can put a decoder that refuses, answers nonsense, or
stops dead in its place. A model with no recorded limits has no image prepared
for it, and `ImageNormalizer::offers_images` says so before a ticket is issued:
an `image/*` `attachments.beginUpload` on such a gateway is refused with
`image_input_unsupported` rather than answered with a ticket for bytes no
message could name.

`domain/value_objects/artifact_id.rs` derives an immutable held-registration
identity from its saved minted generation. `application/artifacts.rs` owns the
local `AttachmentArtifacts` facts/range/drain port and immutable range/byte types.
`domain/entities/hold.rs` publishes `RetiredFrom`, the Pending/Held predecessor
consumed by successful discard outcomes, reversal audit and saved retirement.
`infrastructure/hold_record.rs` owns the typed Pending/Kept/Retired saved codec;
`store/artifacts.rs` scans exact identities incrementally and archives retirement
metadata. `store/source.rs` consumes `nessa_local_storage::read_workers` with one shared,
nonwaiting manifest/range slot. The source is local and not composed into protected
transport or gateway shutdown. State order and remaining activation boundaries
are owned by [artifact sync](design/artifact-sync.md).
`src-tauri/src/attachments/` is the desktop half: the file a person picks, as
a path rather than as bytes. `FilePicker` is the operating system's own dialog,
`ChosenFiles` is the filesystem — a chosen file's kind, length and bytes —
`ContentTypes` is the platform's own type database, `AttachmentTickets` is
the desk the one-shot tickets are minted at and spent, `DragBoard` is the drag
pasteboard, and `Readiness` is the chooser that decides who can fetch a file
that is not on this disk yet. Separate ports, because they are separate outside
things: a dialog needs a window server, a disk answers about a path, a type
database is Launch Services or shared-mime-info answering about a format, a
ticket needs the operating system's randomness to mint and its clock to expire,
a pasteboard belongs to a drag session and is gone when that session is, and a
cloud service answers about a placeholder on its own schedule. The length and the contents stay together because they are the
same disk answering at the same moment, and only one double can stage a file
that turns out longer than it claimed. The ticket desk is a port for the same
reason and one more: it is where the rule that a page cannot name a path lives,
so a substitute has to be able to stage the two refusals no real desk can be
made to produce on demand — a ticket presented twice, and one presented too
late. All of them are built in `composition.rs` and injected.

The content type is what keeps the product rule honest. A dropped file is typed
by the platform through the browser; a picked one had nothing to type it, so it
was classified from a 24-entry extension table and every format the platform
knew and the table lacked — `.ico`, `.jpe`, `.svgz`, `.jp2`, `.xbm`, `.tga`,
`.dib` — uploaded when dropped and travelled as a path when picked. Now both
routes ask the platform first and fall back to the table, which is one call with
one set of inputs. macOS is untested and Linux has never been run; that is
stated in the module header too.

Dropping is the host's too, for one reason: `dragDropEnabled: true` is the only
way a dropped file's path can be known, and turning it on costs the webview
*every* HTML5 drag event rather than only the ones carrying files — wry's
listener returns `true` and the drop never reaches the DOM. So the page receives
no drag or drop events at all in the app, and `attachments/dropping.rs` supplies
what it lost: dropped files go through the same `describe_each` a picker
selection goes through, dragged text and web-page images are read off the drag
pasteboard (`attachments/dragged.rs`, snapshotted on `Enter`, because the
session's payload is gone by the time a drop event reaches a handler), a dropped
folder is walked here under `MOST_FOLDER_FILES` and `MOST_FOLDER_ENTRIES`
instead of by the page, and a `dragging` event tells the panel when to draw the
drop target.

Both gestures name themselves through `Announce::began`. A drop receives a
host-minted `Batch` when it lands; a `+` selection receives a `Batch` that wraps
the panel's validated picker request ID, registered before the command starts.
That identity travels through the picked event and every readiness event, so
overlapping picker calls need no invocation or delivery order assumption.
Unknown and retired batch names have no destination and are ignored instead of
falling back to the active tab. The
[attachment gesture design](design/attachment-gestures.md) records the panel's
destination ownership and race table.

A **drop** gives one of three answers, and two of them land on a draft: the
files and the refusal. Both travel back on the `Dropped` with the name attached,
and the panel routes both by it. The third is dragged text, which goes to the
focused composer and names no draft — so a drag carrying no paths is never
announced, and the name it is given anyway is never looked up. That is
`attach_begun_by`, and it is a rule with a test rather than a condition inside a
function that needs a window.

A **`+`** captures the whole destination at the gesture boundary: the Redux
store, conversation ID, resource manager, and attach command. It registers a
picker request ID before invoking the host and uses the captured destination
for the returned files. Readiness events use that same request ID to find their
captured destination, even if another picker started or settled in between.
`gesture: "picked"` remains part of the event contract; its seam is in
`readiness.rs`.

The name exists because an attach can be three quarters of a minute behind its
gesture, and by then the open tab is no evidence of anything. Picker readiness,
returned files, refusals, and drops keep the destination captured for their
gesture; an older completion cannot clear a newer pending operation. A drag of
text is deliberately not named: it pastes into the focused composer and never
looks a name up.

`attachments/readiness.rs` is the seam for a file that is not readable yet. A
file iCloud is keeping answers a `stat` with a real name, type and length and
has nothing behind it, and a path handed over for one of those is a path the
agent fails to open some minutes later with nothing on screen to explain it.
Handlers claim a file by asking the operating system what it is keeping — the
dispatch is on the file's *state*, never on its type, since the type already
decides the route and must go on deciding only that — and each owes a bound, a
typed outcome, and no history: once the bytes are here it is an ordinary local
file. There is an iCloud handler and a refusal; other File Provider extensions
are dataless in the same way and are not handled, because whether they
materialise on read is theirs to decide and nothing here can find out. While a
file is being readied the panel shows a named tile that does not claim the file
is attached and holds the send, and it goes on any outcome.

Nothing that is not a regular file is opened, and both the look and the read
carry deadlines on plain threads rather than the blocking pool, so a FIFO or a
stalled mount costs one thread instead of wedging the panel for the session. A
read is authorised by a one-shot ticket the picker minted, not by a path the
page names.
`attachment` and `attachment_bytes` are the whole rule and are pure: an absolute
path with its final component and its length, or bytes within the bound, or a
typed `NotAttached` refusal. A path that is not valid UTF-8 is refused rather
than lossily renamed, a file past `LARGEST_ATTACHMENT_BYTES` is refused before
it is allocated, and one unusable file refuses the whole selection instead of
shortening it silently; cancelling is an empty answer, not a failure. The page
calls `choose_attachment_files` and, with the ticket it answered with,
`read_attachment_bytes` through `src/host/window.ts`, and the host calls the dialog plugin, so
`src-tauri/capabilities/` stays as it was — the same arrangement as
`install_update`.

The reading exists because the file's type decides its route and the gesture
never does. An image is uploaded and normalised however it was attached, so the
images among a picker's answers are read back before they are staged, while
everything else travels as the path alone. `src/conversation/model/attachments.ts`
owns that decision in `declaredMediaType`, which for a file nobody opened has
only the name to go on.

Holds live until their conversation closes; what expires on its own is an unused
ticket. Tests under `tests/attachments/` split domain rules, the service over
doubles, the real store on a real filesystem, audit records, the adapters, the
HTTP boundary, the wire mapping, the socket and router, and the facts this
context and the published protocol schema must agree on (`agreement.rs`).

## Copying send diagnostics

`src/conversation/ui/send-failure.tsx` receives clipboard writing from composition
through `ClipboardProvider`. `src/host/window.ts` selects the official Tauri
clipboard plugin in native windows and the browser Clipboard API in previews.
The native capabilities grant only text writing to `main`, `setup` and `desktop`;
`scripts/desktop/clipboard-permission.test.mjs` checks the local window scope
and excludes clipboard reading. The shared control retains the full diagnostic
for an explicit Copy action and reports write failure without claiming success.

## Agent runtimes and the catalog

`crates/nessa-catalog/src/` (crate `nessa-catalog`) owns the agent catalog
snapshot: `domain/` holds the runtime rules per agent, `infrastructure/` parses
`catalog/runtimes.json` and `catalog/revision.json`, and `application/catalog.rs`
publishes numbered snapshots and the launch admission guard.
`infrastructure/prices.rs` writes each snapshot's price table to
`<namespace>/catalog/prices/<digest>.json` before a team turn is stamped with
that digest, and is the egress's `PriceSource`: the in-process egress and
`nessa egress serve` both price a turn's requests with the table its digest
names. In nessa-gateway-machines,
`agents/application/host_runtimes.rs` is the port for which installed program
each agent runs and `agents/application/local_host_runtimes.rs` implements it:
`agents/domain/runtime_resolution.rs` decides over the probed candidates, and
`agents/infrastructure/runtime_probe.rs` checks each file and asks its version.
`crates/nessa-server/src/composition/host_adapter.rs` builds every packaged
launch from the resolved program and admits it at spawn under the catalog
guard. Its `host_adapter/discovery.rs` follows the local desktop's admitted
runtime and owns refresh timing and publication. Composition injects
`host_adapter/installed_models.rs` through the worker's `ModelDiscovery`
port. That adapter builds the launch with the default account's current
credential and asks the agent program for its model choices.
The SDK's `infrastructure/acp/vendors/discovery.rs` reads model
choices without a prompt using the adapter's profile. The catalog service
merges those choices after validating configured models and prices, then
publishes through the same audit and admission gate as an override.
`agents/application/gateway_catalog.rs` holds the snapshot and
the per-process gateway epoch, `agents/application/runtime_commands.rs` holds
the Re-check budget and the pin command. `agent_programs/` in
`nessa-gateway-machines` answers the `agents.*` methods, and its `ShownAgents` is
what both `agents.list` and `agents.follow` show. It asks for the gateway's own
restart through the port `GatewayRestart`, which nessa-server fills in.
An admin's pin lives in `launch-sources.json` beside the mock choice
(`agents/{application,infrastructure}/launch_sources.rs`); HostRuntimes reads
it and nothing else writes it.
`crates/nessa-https-archives/` (crate
`nessa-https-archives`) holds the bounded HTTPS download into a staged file, the
check of one whose size and hash are known ahead (`pinned.rs`), and
`install_tls_backend`, which installs *ring* as the process TLS provider when
none is installed; most gateway HTTPS clients call it, and a few still install
*ring* themselves. `HttpsArchives` stays on HTTPS, follows a bounded redirect
chain, and stops a body at the length the caller passes; a staged archive is an
open file rather than a path, so what is hashed is what is unpacked.
`ui/selected-agent-setup.tsx` supplies native panel/desktop first-use hints and
refusal recovery through one provider. `ui/agent-api-key-save.tsx` keeps the
existing API-key save audit warning visible after a successful save retires its
form, shared with onboarding. It reuses readiness;
sign-in and Retry are explicit and never replay a message. Every step draws
`provider-authentication/ui/agent-mark-card.tsx`, the agent's mark and a few
words with its actions, the same frame the expired sign-in card draws; a
needed sign-in adds its key form and notes under the title row. Which
card shows is one pure rule, `model/setup-frame.ts`. An agent whose
description says `ownSignIn` (it runs on the login its terminal command makes
when no key is kept) offers that sign-in first, and its key form only behind a quiet "Use an API
key instead" (directly, when the host cannot open the sign-in). The
card's Close hides it in this view only. After a refused message,
the desktop dock's `RefusedAgentSetup`
(`src/desktop/workspace/ui/send-failure.tsx`) shows the card for the agent of
the chat's next model, so a switch to a ready agent removes it ([Kiro sign-in](../design/features/agents/kiro-sign-in.md)). Native
readiness resolves the host-assigned gateway endpoint within its bounded read.

`composition/host_adapter.rs` hands a wrapped agent's checked program to the
bundled Node adapter in its environment override. `CurrentAgentResolver` reads
the settled host runtime status for readiness and cold provider construction.
Existing conversations retain their provider generation. A keyed agent signs in with its
kept key first. When there is no key and its descriptor's `own_sign_in` is set,
it signs in with its own login instead. The gateway vendor part
(`agents/infrastructure/vendors/kiro.rs`) asks whether that login is there, in
the environment the agent program's `own_login` gives, and the launch hands the
login folder, found the same way, to the binding (`sign_in_folder`). Each open of a keyed agent
records whether its binding carries the key or the login, so a share's billing
follows the running process.

## Command-line surface

The panel and desktop CSS entrypoints compile Nessa UI's source with automatic
Tailwind scanning disabled. Their explicit `@source` roots include `src/`; the
shared package registers its components and composites. Backend writes therefore
do not enter the CSS watch graph. `scripts/tailwind-sources.test.mjs` exercises
the real Vite/Tailwind pipeline and HMR socket in disposable roots, checking
backend exclusion and positive app/shared UI updates in the existing script suite.
The post-hook fence orders Tailwind's direct full document reload; ordinary CSS
updates preserve document lifetime and are exercised explicitly alongside the
backend event. The UI-edit assertion matches the Vite-owned event timestamp and imported stylesheet
identity, so an earlier or unrelated module update cannot substitute for it. The
original intermittent packet remains unattributed.

Pinned UI preparation is owned by `scripts/ensure-nessa-ui.mjs`, with filesystem
and subprocess-seam regressions beside it in `scripts/ensure-nessa-ui.test.mjs`.
The calling checkout's `.vendor/nessa_ui` clone owns dependency installation and
package build artifacts. Preparation replaces a borrowed vendor link without
changing its target and refuses a symlinked `.vendor` parent before effects;
`nessa-ui-revision` remains the revision owner. The offline check reads the current
vendor and its nonempty regular package entry files derived from the pinned
manifests without preparing it. Missing entries direct the caller to the same
preparation owner; the check does not certify arbitrary content corruption or
private bundle chunks. See [the UI dependency](../README.md#the-nessa-ui-dependency).

Developer worktree lifecycle is owned by `scripts/worktree.sh`. Manual sibling
worktrees and Claude Code's nested worktrees use different naming namespaces,
but both keep Cargo output in a real `target/` directory inside the checkout.
`scripts/worktree-target.test.mjs` covers creation, legacy migration, cleanup,
removal, invalid links, hook reopen behavior, and A/B/A artifact provenance.
The optional `sccache` process cache is the cross-checkout reuse boundary; Cargo
target directories are not shared by the recipe. `scripts/cargo-target.mjs` is
the one resolver used by scripts that build and then execute an artifact, so an
explicit `CARGO_TARGET_DIR` selects the same output for both steps.
The worktree clean command separately resolves that effective value and permits
deletion only when it is the invoking checkout's ordinary local target.

The `nessa-server` crate builds the `nessa` executable. In `nessa-gateway-host`,
`cli/entrypoint/` parses commands, `cli/application/` coordinates token
requests through its gateway port, and `cli/infrastructure/` implements the
bounded local WebSocket adapter. nessa-server's `composition/cli.rs` wires the
adapter, clock, identities and stdout/stderr. `nessa doctor` adds `timings`
from `nessa-gateway`'s `core/local_timings.rs`, read from the log directory on this
machine and not sent. The gateway appends first-token samples
through `product/turn_timing.rs`.
`LISTCOST-001` records the chat list's WebSocket frames.
Tests mirror those responsibilities under `crates/nessa-gateway-host/tests/cli/`. `AUTHSMOKE-001` checks the
sign-in session, credentials and browser protection, and `TURN-001` drives a
conversation with attachments; both are stories in `verification/eval/`. Offline bootstrap
remains in `composition/auth_command.rs`; it requires explicit `--local` selection.
Cloud auth is reserved but not implemented. See [local auth](guides/local-auth.md).

### Product wire generation

`protocol/product/meta.json` and `protocol/product/areas/{shared,people,machines,sessions,work,cloud,desk}/{schema,manifest,names,method-facts,surface-hints}.json`
own product transport shapes, `x-passiveReadTiming` phase budgets, method/event declarations,
names, method facts, and surface hints (with generated per-area `surface-catalog.generated.json`
files alongside each product area). `scripts/product-protocol/load-product.mjs` is the single
JavaScript loader that assembles the sharded files and rejects duplicate keys across areas.
`crates/nessa-product-values/build.rs` assembles `meta.json` and `areas/*/{schema,manifest}.json`
in pure Rust at build time and exports `nessa_product_values::schema::{V1_JSON, MANIFEST_JSON}`.
Generation publishes the read/delivery phases and their sum with
the client allowance to both languages. The socket consumes those phases;
TypeScript passive APIs and the default Rust example consume the request floor.
Actual API/socket timing and larger-response correlation evidence lives in
`packages/nessa-client/src/presentation/passive-read-deadlines.test.ts`.
The generator and check
entrypoints in `scripts/` use `scripts/product-protocol/` for external Rust type
mapping and the resolved sync-engine's machine-readable `wire_contract` export.
`scripts/product-protocol/outputs.mjs` lists the generic and product outputs.
The generators use these paths to publish files, and the pre-push planner uses
the same inventory to select the drift check.
`wire-shape-schema.mjs` admits the reachable current wire grammar before
`rust-wire-shapes.mjs` emits Rust from admitted forms. Adjacent compiler tests
compare actual generated Rust with Ajv; generation fixtures enforce refusal
before publication. Both suites run in the existing product protocol check.
Annotated identifier byte caps derive from that owner; generator `--check`
refuses a stale schema. The adjacent core-contract tests run through the existing
product protocol check. Cargo's reported target directory owns artifact location;
the export builds in its `wire-contract` subdirectory.

`protocol/product/meta.json` (`names`) and `protocol/product/areas/*/names.json`
list every method, event and permission, the client
call of each method, and the words a name may use
([one set of names](../design/features/gateway/product-names.md)). A method or
event without a row there fails the product protocol check.
`scripts/product-protocol/names.mjs` holds the rules, and `names-input.mjs` reads
what they compare.

`protocol/product/meta.json` (`manifest`) and `protocol/product/areas/*/manifest.json`
currently generate method-name constants, the
advertised ready-method list and grant lookup. It does not generate a closed Rust
method identity or prove gateway dispatch. [ADR 921](adr/todo/921-close-product-method-classification.md)
proposes that identity while keeping routing, response lanes, execution capacity and paired-admission
shape in the gateway.

The pure `crates/nessa-product-codecs/src/owner_phone.rs` mapper is shared by
server phone routes and native preparation. It consumes Auth's immutable source,
context/request constructors and complete consent publication.
`nessa-auth-pairing`'s `application/pairing/owner_phone_private.rs` and
`adapters/pairing/private_state/owner_phone.rs` reserve and restore original keys
under the existing private directory/operation/publisher owner. The core
`pairing/owner_phone.rs` consumes these ports without network, preserving the
original signed proof and refusing missing/incomplete restoration. Matching
fixtures live in Auth `tests/adapters/private_state/owner_phone.rs`, core
`tests/pairing/owner_phone.rs` and `crates/nessa-product-codecs/tests/codecs/owner_phone.rs`.
Auth's `application/pairing/owner_phone_adoption.rs` publishes the explicit local
adoption port and independent acknowledgement/failure receipts.
`adapters/pairing/private_state/owner_phone/adoption.rs` validates the actual
original, binds its immutable public lineage, then publishes its pending/issued
record. One shared public-field codec and joint relationship checker govern cold
selection; cold getters acknowledge the named original, while adoption validates
all offered selectors before its first acknowledgement. Generic enrollment writers
remain excluded from original scopes. Actual storage regressions live in
`tests/adapters/private_state/owner_phone_adoption.rs`. These Auth owners implement
local historical adoption. Core `pairing/owner_recovery.rs` consumes the same
combined private owner for actual pinned compact recovery, complete original/echo/
disclosure correspondence, explicit settlement and actual saved-record correlation.
`retained/owner.rs` structurally separates failed recovery from completed remote
facts and later independent settlement/purge failures; `retained/device.rs` runs
both inside the existing physical worker/permit. Current reader/product selection
uses the same freshly reloaded, correlated issued record. Generated Apple bindings
and app Send remain consuming integration work.

### One type per gateway method

`crates/nessa-product-values` holds what a gateway method is: `Method`,
`ErrorCode`, `SharedRefusal`, `Applied`, `ProductLane` and `NoParams`. It has no
IO, no runtime and none of our own crates below it.
`src/methods.rs` in the method's area crate implements `Method` once per
manifest method, and `packages/nessa-client/src/generated/product-methods.ts` is
the client's static barrel aggregating the per-area method maps under
`packages/nessa-client/src/generated/areas/*/methods.ts`.
`scripts/generate-product-protocol.mjs` writes the generated Rust and TypeScript
files through `scripts/product-protocol/rust-contract.mjs` and
`scripts/product-protocol/ts-contract.mjs`, using `method-types.mjs` for method
row shapes, `method-facts.mjs` to check `protocol/product/areas/*/method-facts.json`
(what a method changes, what a repeat does, and which errors are its own) for
`product-method-rules.ts` and `areas/*/method-rules.ts`, `method-groups.mjs` for
which group and action each method is from `protocol/product/areas/*/names.json` (and
which a plugin may call) in `product-groups.ts` and `areas/*/groups.ts`, and
`method-errors.mjs` for the enum each handler takes its codes from: the error
type of a method that does not list its own, and the limit for one that does.
Rules: [method contract](../design/features/gateway/method-contract.md).

### The product contract by area

The gateway's API is six crates, one per area: `crates/nessa-contract-people`,
`-machines`, `-sessions`, `-work`, `-cloud` and `-desk`. Each holds that area's
shapes and errors (`shapes.rs`), methods and their names (`methods.rs`), event names
(`events.rs`) and bounds (`limits.rs`). The TypeScript client mirrors the same
area split under `packages/nessa-client/src/generated/areas/{shared,people,machines,sessions,work,cloud,desk}/`
(`types.ts`, `shapes.ts`, `methods.ts`, `method-rules.ts`, and `groups.ts` per
product area), aggregated by static top-level barrels (`product.ts`,
`product-shapes.ts`, `product-methods.ts`, `product-method-rules.ts`, and
`product-groups.ts`). Every file in them is generated, so there is nothing to
edit there: change `protocol/product/` and run `pnpm protocol:generate`. No
area crate or area client module names another product area.

A shape goes to the area whose methods and events use it. One that two areas use goes
to `crates/nessa-product-values` and `packages/nessa-client/src/generated/areas/shared/`,
with what the connection itself speaks. `protocol/product/areas.json` places only
what use cannot: a shape no method names, a bound, and the connection's events.
A line there that says what use already says is refused.
`scripts/product-protocol/areas.mjs` decides, `rust-contract.mjs` writes the
Rust files, and `ts-contract.mjs` writes the TypeScript area files and static
top-level barrels.

`crates/nessa-gateway/src/product/method_list.rs` is the one list of all methods: the
decoded params, the grant each needs and what the gateway advertises.
`crates/nessa-product-codecs` holds the reads, the phone sign-in, and an app window's
name and its server's error, which several crates translate the same way. The close policy (`ConnectionOutcome`) stays in
`crates/nessa-protocol/src/product_contract/`; the frames in its `src/protocol/`.
The conversation's error codes are mapped once, in
`crates/nessa-conversation/src/application/error_code.rs`, and both wire responses and
MCP app audit records use that mapping. Rules:
[method contract](../design/features/gateway/method-contract.md).

### Record read benchmark

`crates/nessa-server/examples/record_read_bench.rs` times SDK saves and cold
and warm reads through `NessaRecordReadSource` after a storage restart, printing
one JSON report. It is a measurement tool, not run in CI; the
[steps per admitted read](design/bounded-terminal-discovery.md#steps-per-admitted-read)
cite its numbers.

### TypeScript client

`packages/nessa-client/src` is split into layers. `CLIENT_FOLDERS` in
`scripts/eslint/client-layers.mjs` says what each may import, and lint holds
source files to it. Tests may cross layers.

| Folder | Holds |
| --- | --- |
| `generated/`, `protocol/` | The wire types and their checks (`generated/areas/*` sharded by product area behind static `generated/product*.ts` barrels) |
| `domain/` | Rules and values that need no connection, such as targets, stages and the [step of one call](state/services/client/call.md) |
| `ports/` | What the client needs from outside, and the errors an adapter may raise. `ports/testing/` has the fakes, and the wire tests that the fake and the WebSocket both pass |
| `application/` | Connecting, reconnecting, sign-in and what a refusal means |
| `transport/` | The WebSocket, HTTP and private file adapters |
| `presentation/` | `client-groups.ts` makes the [groups](../design/features/client/groups.md) from the generated table. |
| `entrances/` | Picks the real adapters. The only folder that does |
| `exports/` | Per-area public re-export barrels (`shared`, `people`, `machines`, `sessions`, `work`, `cloud`, `desk`) aggregated statically by `index.ts` |

The two HTTP ports, `ports/attachment-upload.ts` and `ports/mcp-resource-fetch.ts`,
share these terms. An adapter rejects only when no answer arrived. The status
always comes back. An upload body comes back only when it was small JSON, and a
resource body only for a `200`, cut off one byte past `maxBytes`. The caller of the
port decides what either means. After an abort, the ticket may
or may not be spent. A ticket is a secret and is never logged.
`application/client-files.ts` is that caller, at `client.files`.

The client has four entrances. `entrances/session.ts` puts a connected session
together, and `entrances/connected-client.ts` makes the client from it: `connect` for
everyone, and `connectWindow` for our own windows, which adds what only they use.

| Import | File | For |
| --- | --- | --- |
| `@nessa/client` | `index.ts`, `entrances/connected-client.ts` | Programs outside Nessa, in any host: connecting, the groups, the contract's types and the errors. Reads no files. Needs a credential, or a source for one, and a URL outside `dev`. In `dev` the URL falls back to `defaultUrl` |
| `@nessa/client/node` | `entrances/node.ts` | Node: the same, and it finds the local gateway and its credential file. A plugin's own server gets this one as `@nessa/client` (`scripts/desktop/app-client-bundle.mjs`) |
| `@nessa/client/page` | `entrances/page.ts`, `entrances/page-client.ts` | A plugin's page. It speaks to its window only, has no socket, and stays under a size limit |
| `@nessa/client/internal` | `entrances/internal.ts`, `entrances/guest-reach.ts` | Our own apps in `src/` and the evaluation suite, which never import `@nessa/client`. All of `@nessa/client`, and the parts we don't promise to others: `connectWindow`, limits, guest reach and hosted sign-in. `scripts/eslint/client-entrance.mjs` holds each side to its entrance |

`defaultUrl` uses port 7421, the `dev` port in
`protocol/defaults/gateway-ports.json`. An installed Nessa owns 7420.
`entrances/connected-client.test.ts` holds the two together.

### Device client core

`crates/nessa-client-core` owns native device enrollment and retained sync.
Its [module map](../crates/nessa-client-core/README.md) connects the pairing
client, `read_only_sync` layers, executable composition, and matching tests.
The gateway links this crate without its `cli` feature, which holds the
example's command line and the retained-sync composition behind it; gateway
tests enable it as a dev-dependency (ADR 483, amended). The portable package
gate refuses any client dependency path to `nessa-server`, including renamed
and transitive edges. Both ends depend on `nessa-protocol` for shared rules.

The public `product` library owns an independent bounded protected pump over the
same canonical pinned TLS/OpenProduct handshake. `src/protected.rs` and its
deadline stream own shared incremental framing; `src/product/ports.rs` supplies
injected socket, independent interrupt and versioned wake ports. The original
request/ticket and settlement handles in `src/product/session.rs` retain capacity
through physical completion and final observer release; `src/product/worker.rs`
is the sole serialized writer/reader. Matching real TLS evidence is under
`tests/product/`. Actual Ready methods gate admission; this transport grants no
new credential purpose and changes no method payload schemas or cached authority.

The public `retained` library selects owner-device or granted-peer catalogue reads
through the existing source authorizer. `retained/follow.rs` is the live
`sessions.followView` feed on a new pinned session to the same gateway; it does not write
the checkpoint `RetainedCache::read` still copies. `retained/saved.rs` maps saved scope,
catalogue pages and transcript/progress/deletion values through the existing
private cache and passive projection, with no CLI, second fold or receiver.
Scope discovery and each page have separate snapshots; pages carry their actual
scope/progress/generation for consumers to compare. `retained/device.rs` composes
the existing enrollment worker and purge policy, collecting status/purge effects
inside physical admission and exposing original durable purge receipts separately.
The native adapter below provides generated Swift binding and linked library
execution. `retained/phone.rs` is the phone publication lease and catalogue
presence: a stamp reads only its lease instance and bound receiver, and a missing catalogue row
is not a tombstone. `retained/artifact.rs` fetches one held file through the
existing range owner and reports local integrity separately from a gateway
confirmation. Busy-range retries wait on an injected pause; `ThreadPause` is
the operating-system wait, and session composition supplies it. The product iOS application is not in this repository.
`src/outbox/` keeps a typed phone
send before `sessions.send` and reads `sessions.getReceipt` before any
later send; its ordering is [phone outbox](design/phone-outbox.md). The phone
application and the desktop saved-tabs caller are later.

### Retained read-only example

`crates/nessa-client-core/examples/read_only_sync.rs` starts the standalone example
through `crates/nessa-client-core/src/composition/mod.rs`. Its `profile.rs` child admits the
bounded private profile and opens the device's private enrollment state; its
`device.rs` child pairs and reads the pinned enrollment status. Its `online.rs`
child admits each run by that status, composes the protected native session's
facades and the private cache after actual authenticated discovery; the
existing finite drivers own work. For `follow` it also adapts that connection,
driver and cache to the session port of `application/follow.rs`, the bounded
loop of one `sessions.followView`, whose newest view the session keeps in
`infrastructure/gateway/view_follow.rs` and whose lines
`entrypoint/follow.rs` writes.
Paths in this module map are relative to `crates/nessa-client-core/src/` unless
a crate is named. The `read_only_sync/entrypoint/`
owns argument parsing and JSON output; its `online.rs` presents separate captured
checks, confirmed durable progress, transport and core/cache refusal evidence; `online/causes.rs` owns their sanitized
typed JSON presentation. `application/driver.rs` schedules finite
core passes, `application/offline.rs` owns the saved-read port, and
`application/reset.rs` exposes attributed reset receipts, and
`application/device.rs` turns a pinned status into a read or, through the
record store it gives the enrollment client, a purge before the record goes. The private
SQLite adapter under `infrastructure/cache/` retains catalogue values, SDK
checkpoints, pending physical records and their atomic progress. Offline
transcript views use the shared bounded passive projection,
`nessa_projection::projection`; `infrastructure/cache/purge.rs` deletes a receiver's rows with the
receipt that fences it. Cache/command evidence lives under
`crates/nessa-client-core/tests/read_only_sync/infrastructure/`; the [example design](design/read-only-sync-example.md)
names ordering and resource evidence. Real paired-credential client/gateway
process, restart, output loss and authority-order evidence lives under
`crates/nessa-server/tests/composition/read_only_online.rs`, with canonical gateway provisioning and
client/encoder support in its `read_only_online/fixtures/` children. The
`read_only_online/semantic.rs` acceptance corpus uses `fixtures/semantic.rs` to
produce real SDK Agent decisions through the gateway service and its canonical
record/metadata stores. Its `semantic/storage.rs` child delegates the real writer
and captures only successfully confirmed producer candidates. Public fold replay
and checkpoint continuation compare with those independent snapshots; cached
committed reads separately check incremental/full parity. The public core follow
command resumes the rich prefix through passes woken by followed views. Independent native
core processes compare retained views,
progress, live suffixes and deletion after restart. Pure parser
and JSON presentation evidence lives under `crates/nessa-client-core/tests/read_only_sync/entrypoint/`,
the status decision's and the follow loop's under `crates/nessa-client-core/tests/read_only_sync/application/`,
the session's follow evidence in `crates/nessa-client-core/tests/read_only_sync/gateway/session/follow_view.rs`, and the
code-line reader's in `crates/nessa-client-core/tests/composition/read_only_device.rs`.
The five-mode saved-output race is in the client's
`tests/read_only_sync/infrastructure/saved_output.rs`, beside the private cache
hook and production formatter; the gateway retains a real public-API saved-output
check.
`tests/read_only_sync/gateway/session/random_reads.rs` runs the public retained
read over real connections to a stand-in gateway whose chats are added, edited,
deleted, taken away and given back between and during reads, with refusals, lost
connections and reopened files, and checks that the saved list and one chat's
records end up equal to the gateway's.
`crates/nessa-server/examples/protected_sync_bench.rs` is a non-CI harness that runs the same flow
against a real `nessa server` and real client processes and reports timings and
bytes on the wire as JSON. [Two-window chat latency](design/multiplayer-latency.md)
records measured send-to-paint times on the owner and retained routes. `CHATSPEED-001`
times the owner route. `ENTLOAD-002` checks that two windows stay in step.
`crates/nessa-client-core/examples/weak_link_measure.rs` prints the #262 schedule
report. `read_only_sync/domain/link.rs` decides who may copy; `read_only_sync/application/link.rs`
runs one page only after that decision. The example copies the records of
a session saved in a real store into the private cache, unpaced and at 8,000 payload bytes per second,
then reopens the cache. `tests/support/weak_link_records.rs` saves and reads them, so the
crate's own code names no record store. The table is [weak-link scheduling](design/weak-link-scheduling.md).
One recorded run is [weak-link-measurements.json](design/weak-link-measurements.json).

The client incoming wire admission uses `packages/nessa-client/src/protocol/unique-json.ts` for decoded object-key uniqueness before `parseWireMessage` delegates grammar/value conversion to JSON.parse.

### Durable creation command owners

`agent_execution/commands/creation.rs` owns immutable creation bindings and
progress in `nessa-agent-ports`, and their effect order in `nessa-agent-engine`. `commands/mutation.rs` owns the same
per-request stream for submit and exact-turn Stop. `infrastructure/session_storage/creation.rs`
implements that lease, one stream per principal and request, with the existing SQLite runtime; it does not
modify the conversation semantic record writer. The host consumers live under
`conversation/application/service/creating/creation.rs` and `service/sending/mutation.rs`, sharing
the existing creation helper, metadata/deletion authority and admission guard.
The socket admits `sessions.create`, `sessions.send`, `sessions.steer`,
`turns.stop` and read-only `sessions.getReceipt` through that store.
Tests mirror those owners under `nessa-session-store/tests/session_storage/creation.rs`,
`nessa-conversation/tests/conversation/creation_commands.rs` and
`nessa-conversation/tests/conversation/mutation_commands.rs`. The state table is in
[command creation](design/command-creation.md). The phone send both sides share
is [phone send](design/phone-send-contract.md).

Product shutdown is part of normal host cleanup in `composition/root.rs`. After
native pairing is signalled to stop, `cleanup_product` first calls
`ProductRouteState::close_sockets`, so every authenticated product socket closes
`temporary_unavailable` and its client may retry. It then closes review-notice
audit and MCP server admission, and polls the record and catalogue reader drains
and the review-audit drain under one shared deadline. Audit deadline
observation records an unconfirmed result without claiming physical release;
reader drains keep their existing physical joins. Composition then
carries their outcomes through conversation/storage, MCP and the native join
in the same `ShutdownReport` (one `Outcome` per cleanup owner and a derived
stage, in `core/shutdown.rs`). Interleaving tests are
`tests/composition/reader_shutdown.rs` and `tests/composition/review_notice_shutdown.rs`,
using `HostProductFixture` in `tests/product/socket/host_fixture.rs`; the MCP
stage through the same cleanup — `composition/mcp_servers.rs::stop` draining
stored-server changes before the servers stop — in
`tests/composition/mcp_shutdown.rs`. The separate-process replay-to-live tests,
with the example's own `follow` on two paired devices, are in
`tests/composition/read_only_online.rs`, with the gateway's `live` mode in its
`fixtures/gateway.rs`.


## Provider authentication recovery

`src-tauri/src/provider_authentication/` owns the trusted-window login launch
command in `commands.rs`, the closed provider values and injected
`ProviderLogin` port in `contracts.rs`. Platform-owned adapters live in
`src-tauri/src/platform/{macos,linux,other}/provider_login.rs`; the existing
platform selection seam re-exports the adapter injected by composition. macOS
opens Terminal; Linux and other hosts report unavailable. Named tests live in
`src-tauri/tests/provider_authentication/commands.rs` and
`src-tauri/tests/platform/{macos,linux,other}/provider_login.rs`; `mod.rs` maps
ownership and declares/re-exports these modules. The provider enum chooses each
CLI's default login command. macOS keeps a bounded 120-second wait for first-use
Automation consent. The effective bundle's Apple Events entitlement and purpose
are checked by `scripts/desktop/terminal-automation.mjs`, called from the existing
macOS release verifier; its regression tests include missing effective declarations.
Tauri merges the declared `src-tauri/Info.plist` and signs with
`src-tauri/Entitlements.plist`.
`AgentError::authentication_required` reads the explicit adapter-owned refusal;
the ACP worker translates its protocol’s reserved authentication code into that
variant. Generic provider errors keep their numeric code and diagnostic.
`crates/nessa-projection/src/projection.rs` publishes it through one
`authentication_refusal` owner: a retained provider report owns dispatched
outcomes; without a report, the primary typed terminal startup cause survives
queue audit/storage wrappers. Independent failure notices remain separate. SDK
new/resume contracts and public Agent queue/storage restoration live in
`crates/nessa-acp/tests/acp/contracts/{codex,agents}.rs` and
`crates/nessa-agent-engine/tests/application/agent_execution/agents/initialization.rs`.
Live/restored projection regressions live in
`crates/nessa-projection/tests/projection.rs`. The desktop
maps the refused execution identity and latest published input across dispatched
and pending inputs, then draws
the shared `src/provider-authentication/ui/provider-sign-in.tsx` (on the
`agent-mark-card.tsx` frame), with its
workspace Redux controller in `workspace/ui/transcript/provider-sign-in.tsx`.
`src/provider-authentication/model/recovery.ts` owns recovery eligibility for both
surfaces: the refused execution must be the latest published input, and no retained
local submission may have begun after observing that input. Local sends retain
that observed identity (null before any input); repeated views preserve it.
An older delivery failure cannot hide a newly observed refusal. A local send made
after observing a refusal retires its recovery even if delivery fails, and the
pane shows the refusal's terminal that the card had replaced; `ui/transcript/transcript.test.tsx` and the
provider-sign-in browser fixture exercise both states and the accepted queued,
running and output transitions.
The floating panel carries the same typed fact through `applyView` and replaces
that turn's error divider with the shared card. It shows the required-work
diagnostic beside the card only when that turn's `requiredWorkFailed` is set.
Its App receives the login action from composition. The card imports neither a store nor a host. See [ADR 501](adr/todo/501-provider-authentication-recovery.md)
for states and the Claude internal-error limitation.

The panel's causal recovery integration test is
`src/conversation/adapters/store/authentication-recovery.test.tsx`: local send,
retry and replacement use cases followed by the real transcript renderer.

## Isolated Rust test completion

[`scripts/rust-test-support/`](../scripts/rust-test-support/README.md) owns the
shared test-only direct-child watchdog used by SDK ownership-fault tests and
native-device owner-original preparation tests. Startup and test execution have
separate bounded deadlines; channel completion inside the child follows actual
work. Captured diagnostics, exact test execution and kill/wait remain parent
checks. This infrastructure changes no product lifecycle or statechart.

## Container process cleanup acceptance

[`scripts/process-cleanup/`](../scripts/process-cleanup/README.md) owns the opt-in
Linux PID-namespace acceptance harness: pinned runtime image, direct-child
supervisor, four-case Docker orchestration and its substitute-runner tests.
The [cleanup state](state/services/sdk/runtime/stop-cancels-owned-work-and-confirms-process-cleanup.md#linux-container-acceptance-630)
owns its ordering table. Production SDK cleanup remains in
`crates/nessa-acp/src/process.rs`.

## Native device foreign adapter (in development)

`crates/nessa-device-client` generates C/Swift declarations over the no-CLI shared
client core. `src/saved.rs` owns foreign historical selectors and immutable
snapshot handles; it delegates cache/fold/progress decisions to the existing
retained owner. `src/infrastructure.rs` provides injected platform clocks at the
foreign construction boundary. Tests follow the same feature in `tests/saved`.
The `bindgen` binary is optional host tooling, not a native runtime dependency.
`src/session.rs` coordinates one physically admitted private scope and delegates
status/purge/binding/read decisions to core. Its clock/socket/entropy inputs are
injected; `src/native_session.rs` and `src/failures.rs` own immutable foreign
representations. Public intent fields delegate to Auth's immutable historical
correlation, and saved cursor restoration delegates Id validation to sync;
neither creates authority. Admission/failure/correlation tests live in `tests/session`.
`src/native_product.rs` owns immutable actual product Ready/ticket/completion/event
views, delegating wire bounds, request IDs, pump lifecycle and permit accounting to
core. `src/session.rs` registers the original product child before start and joins
it before private-state disposal, including teardown-only poisoned-lock recovery.
The pure `SessionProduct` holder keeps the injected native clock independently of
the parent; the foreign relative wait captures one absolute deadline for core.
`src/native_owner_phone.rs` maps bounded unique discovery through the canonical
protocol owner and exposes immutable original preparation proof. Initial/restore
calls share the same combined private store and delegate durable key/signature
production to core; no network enrollment, issued credential or Ready is invented.
`tests/session/owner_original.rs` holds actual FS publication/admission/close with
injected entropy/socket counters; `tests/session/owner_proof.rs` crosses actual cold
private state and the public foreign proof/error/close-observation boundary.
`SessionCloseObservation` derives release under the existing driver lock after
actual join/destruction, independently of retained Product/Damaged errors; an
unknown poisoned empty slot stays unconfirmed. No new mutable cleanup flag exists.
`src/serialization.rs` owns the shared capped saved/product JSON-copy writer;
`tests/product/serialization.rs` covers exact limits and canonical growth without
changing captured native facts.
`tests/product/parent.rs` and `tests/product/fixtures.rs` exercise actual pinned TLS,
private-scope retention and escaped foreign facts/permits. These additions do not
compose Swift product waiting. `src/native_owner_recovery.rs` exposes immutable
pinned recovery and independent exact local adoption failures, without a seed,
bearer or parent lease. `SessionStatus` distinguishes current ReadOnly and original
OwnerPhone outcomes; missing original state cannot fall through to ReadOnly.
`tests/session/owner_recovery.rs` crosses actual private FS, pinned compact TLS,
contradictory valid saved records, held publication/close, reader refusal recheck,
terminal purge/removal and actual product Ready. Authorization/app Send and the
changed generated Apple ABI remain separate integration gates.
The admitted `local_enrollment` publication transfers an owned private-record seed to
the Auth native identity adapter and returns only public key/pin/intent and optional
issued selectors. `tests/session/local_enrollment.rs` covers records, failures,
reopen/retry and private admission/drain; Auth's TLS adapter owns the shared key
representation conversion. The server's
`tests/composition/read_only_online/native_session.rs` drives the actual paired
gateway and the optional generated Swift probe under `crates/nessa-device-client/tests/swift`.
Its `native_session/clock.rs` holds controlled elapsed time and a failing wall-time
watchdog for refusal and budget ordering; the contract is in
`docs/design/native-session-verification-997.md`. `NativeSession::open_with_clock`
accepts the protocol clock at composition; `open` keeps the production default.
Core's `retained/active.rs` validates fresh status against the current immutable
issued record before product selection. Release Apple packaging is verified.
`NativeSession` binds a `PhoneLease` to the issued receiver and refuses a
replaced stamp before a saved read or held-file fetch. A successful purge
releases the lease even when the status has no observation. Catalogue presence and
artifact freshness are on that same session. A local match reports the session
clock. This module does not supply native
authority from a panel token or an arbitrary saved cache target. Physical-device
execution remains unverified.

`swift/NativeSessionWorker.swift` is the generated API's dispatch adapter: one
admission reserved before enqueue, a per-call stop latch and a cancellation-independent
close task. Per-operation capture overloads translate bounded immutable snapshots
inside that same admission, including serialization/decoding. Verification holds
actual private scope locks through physical calls and captures until drain.
Its original prepare/restore/recovery calls use that same parent admission;
close capture preserves native-confirmed physical release independently of a
historical failure. `swift/NativeProductWorker.swift` dispatches the actual product
child. Ready and events each admit one waiter and refuse a second as busy.
`swift/ProductSubmitLane.swift` runs one submission hand-off at a time and keeps
later submissions waiting in arrival order until that hand-off returns; it does
not refuse them and it does not wait for the reply. Native tickets
settle on an independent concurrent wait lane; their captures retain native count/byte
permits, original UInt64 identity and typed settlement. Synchronous close wakes
native I/O before physical drain joins those captures. Neither wrapper allocates
transport IDs, implements request deadlines or copies private device keys.
`scripts/build-native-device.sh` generates a local Apple Swift package/XCFramework
from a frozen checkout; generated declarations remain build output, not hand-edited
source. The phone publication lease, catalogue presence and held-file fetch are
the retained repository this package exports. A product iOS application is not
in this repository, and physical-device execution remains unverified.

## Telemetry and turn origins

[ADR 1491](adr/todo/1491-one-telemetry-dispatcher.md). `crates/nessa-telemetry/`
knows nothing about Nessa: `domain/event.rs` is the generic `Event` (name,
time, attributes, shape), `application/telemetry.rs` the one `Telemetry`
dispatcher and `application/sink.rs` the `Sink` port, and
`infrastructure/otel.rs` (feature `otel`) the OTLP/HTTP sink.
`application/run.rs` is one piece of work with an id, what it raises
(`domain/fact.rs`, `domain/run.rs`) goes to the same dispatcher, and
`infrastructure/run_log.rs` keeps it in `logs/runs.log` on this computer
([every piece of work has a run](../design/features/gateway/runs.md)).
`infrastructure/service_call.rs` (feature `http`) sends a call to our cloud
with the run's id. Nessa's names
for what is told live with what they describe: `nessa-conversation`'s
`application/turn_telemetry.rs` (the `nessa.turn` span) and
`application/service/reviewing/decision_traces.rs` (the `decision` span), emitted by the
submission path in `application/service/sending/submit.rs` and by
`infrastructure/observed_audit.rs`, which wraps each agent's execution audit
and emits only what was written. `infrastructure/gen_ai_telemetry.rs`
forwards the SDK's GenAI spans inside each turn's span; `nessa-server`'s
`composition/agent.rs` installs it per binding through
`LocalTraceStore::set_exporter` when telemetry is on and the store does not
capture content. Where each send came from is audit, not
telemetry: `infrastructure/turn_origin_audit.rs` over the shared
`infrastructure/evidence_record.rs`. `nessa-server`'s
`composition/telemetry.rs` turns sinks on from `config.json` and flushes them
at exit; the gateway socket passes its handshake client id to each send
(`product/socket.rs` `Places::client`).

## Agent thread tools

`crates/nessa-agent-tools/src/conversation_tools.rs` (in the `nessa-agent-tools` adapter crate) adapts the built-in MCP tools to the
conversation application. Its sibling `transcript_tools.rs` binds transcript
and attachment reads to the calling chat, or to another chat of the project it
leads; `project_tools.rs` lists those chats, from
`crates/nessa-conversation/src/application/service/reading/project_view.rs`, with the state that
`crates/nessa-projection-core/src/chat_state.rs` derives. `application/service/reading/transcript.rs`
serves these reads and the product methods from committed history, the
public turn projection and conversation-scoped attachment holds.
`crates/nessa-projection/src/transcript.rs` owns the page cursor, text
search and bounded turn representation. `application/service/creating/identity.rs`
combines the same lineage with current settings and visible SDK delegation
relationships for `whoami`. `conversation/application/service/tools/agent_tools.rs`
resolves the source actor and calls the existing Cedar access evaluator before
using ordinary target command/read paths. `application/agent_tools.rs` owns
admission evidence and its audit port; `infrastructure/agent_tool_audit.rs`
persists it. The built-in collection in relay composition keeps these tools
independent of optional environment commands. See the [ordering and ownership
contract](design/agent-thread-tools.md). `read_window` reads the
windows `nessa-gateway-desk/src/window_methods/` keeps for each connection — panes and the
focused chat's right panel — in
`application/workspace_windows.rs` (domain shape in
`nessa-workspace-windows/src/window.rs`), through
`service/tools/workspace_windows.rs`. The window tools (`arrange_window`,
`show_panel_tab`, `open_thread`, `focus_pane`, `close_pane`) call
`control_window` there, which sends a `WindowAction`
(`nessa-workspace-windows/src/action.rs`) to the window and records it with
`application/window_control_audit.rs` (`infrastructure/window_control_audit.rs`
persists it); see [the window an agent
shares](design/agent-window.md).

Gateway parent/child Stop orchestration lives in
`conversation/application/service/creating/owned_threads.rs` (ordinary empty-child
preparation), `service/ending/parent_stop.rs` (durable exact target selection, supervision and confirmed
Stop history reconciliation after process loss),
and `service/sending/thread_report_admission.rs` (validated admitted delivery chains through SDK
canonical successors, exact Stop receipt facts, and person admission delivery fences).
Stop checks the existing person Submit receipts across each complete chain before
selecting its current execution; report settlement consumes that same chain view.
They reuse the SDK ownership graph and existing command receipts.
Creation recovery observes principal-scoped receipts through the same joined
command reader, then holds the original command lease while the coordinator
records verified pre-initialization absence. `owned_recovery.rs` exercises the
actual Accepted/Attempted crash prefixes and rejected discovery evidence.
SDK recovery/quota boundaries live under
`nessa-agent-engine/tests/application/agent_execution/subagents/capacity/preparation_recovery.rs`.
`nessa-conversation-stores/src/infrastructure/ownership_audit.rs` persists coordinator transition
evidence through the ordinary durable audit owner. Namespace
`composition/runtime_config.rs` owns `subagents.stopChildrenOnParentStop` and
`subagents.maxLiveThreads` (the live thread cap `owned_threads.rs` checks under
the thread admission lock; see [Worker pool preferences](design/worker-pool-preferences.md)).
It also owns `subagents.maxMachines` and `subagents.machineIdleSeconds`, the limits of
[threads on other machines](#threads-on-other-machines).
The pool order lives in config.json (`pool`), is saved by `pool_settings.rs` and read by `application/placement.rs`.
The real coordinator/SQLite regressions live in `tests/conversation/parent_stop.rs`;
`tests/conversation/parent_stop/confirmed_recovery.rs` kills a process between
native cancel acknowledgement and turn settlement, retaining exact command authority.
It also rejects the final decline write or loses its acknowledgement through real
SQLite, then checks retry, settlement and reopening. `resumption.rs` flushes the
existing session owner's retained evidence before recovery completes or its durable
unfinished mark clears. `conformance/resumption/cleanup_proof_panics.rs` exercises
retirement save construction, poll and drop faults for start, abandonment and
Authorized-close through that same writer. `lifecycle_cleanup_proof.rs` polls the
new evidence boundary behind an admitted proof writer before any audit effect.
`conformance/close_reports/owned_root.rs` keeps bare SDK roots Closing until the
same provider's actual executable-use release receipt, independently of audit;
its late-receipt matrix covers Final/Suspend without inventing child capacity.
`conversation/leases/cleanup_counts.rs` checks each actual backend cleanup identity
across late End acknowledgement and a later opening, including duplicate/missing
cleanup counterexamples. The SDK session manager distinguishes an applied scheduling
decision from its persistence acknowledgement; the decline owner audits that actual
decision and retains independent persistence and audit failures.
`verification/eval/turns/stories/thread-stop-reaches-child-and-grandchild.ts`
presses the ordinary Stop button.

`nessa-server/src/composition/github_tools.rs` serves fixed repository, issue
and pull request GETs as a separate built-in MCP server. It uses the same live
source-turn admission before `nessa-github-access/src/connections.rs` reads the
current sign-in. `nessa-github/src/domain/repository.rs` owns validated path segments
and operations; `nessa-github-https/src/api.rs` fixes the GitHub host, request
deadline, redirect policy and body bound. Provider opens and managed shell
commands receive no Nessa GitHub credentials. See the [GitHub sign-in and
broker contract](design/github-connect.md).

## Background tasks

`composition/background_tools.rs` exposes source-bound start, status and cancel
through the existing MCP relay. `conversation/application/service/sending/background_tasks.rs`
coordinates admission, native-call binding, detached execution and internal
continuation. Its runner, store and argument-decoder ports live in
`conversation/application/background_tasks`; immutable lifecycle transitions live
in `conversation/domain/background_task`. `infrastructure/background_tasks`
implements transactional current-state/audit persistence, the local Shepherd
adapter. The service decorates existing tool rows; frontend transcript code
retains their background identity while the turn ends. Every task runs on this
gateway's own machine ([ADR 1417](adr/todo/1417-gateways-everywhere.md)).
See [the lifecycle](state/services/gateway/background-tasks.md).

## GitHub webhook ingress and relay

`packages/github-webhooks` owns the hosted receiver and authenticated delivery
boundary: feature-first `webhooks/` and `relay/`, each with domain, application
ports and infrastructure. `composition/worker.ts` wires GitHub, Cedar/WASM, D1,
clock, crypto and hibernating Durable Object adapters. Migrations own the atomic
inbox, expiry watermarks and bounded audit metadata. Tests run the bundled Worker
with real local D1 and Durable Objects.

The native `crates/nessa-gateway-work/src/github_relay` context mirrors its own feature
vocabulary: domain identities/order, application catch-up and ports, and
infrastructure adapters for the existing `GithubConnections` token owner,
HTTPS/WebSocket and encrypted SQLite. `application/catch_up.rs` obtains the
existing zeroizing credential for each page request; `transport.rs` owns bounded
success/refusal bodies and protocol-sized WebSocket frames/messages. `infrastructure/vault.rs` obtains the inbox key through the injected `VaultSecret` of `nessa-vault`; `nessa-gateway-work/src/github/token_vault.rs` uses a separate vault entry for sign-in. `nessa-keychain` holds this computer's vault key and is the legacy import adapter. `nessa_data::local::open_encrypted` owns SQLCipher and the atomic plaintext upgrade. `application/live_events.rs` coordinates opt-in
and `infrastructure/selection.rs` commits selection changes and cleanup evidence.
`nessa-gateway-work/src/github/standing.rs` serializes enable/disable with sign-out;
`settings/ui/github-row.tsx` presents that state. Composition
owns optional lifecycle and CLI output. Tests under `crates/nessa-gateway-work/tests/github_relay` exercise
real SQLite, failures, competing consumers, identity isolation and reconnect
fencing. No provider DTO chooses a conversation or actor.

The packaged host retains build-stage ownership. The compiled public stage table
and shared bounds are `protocol/defaults/github-relays.json` and
`github-relay-contract.json`; the Worker deployment map supplies isolated configs.
[The runbook](../packages/github-webhooks/README.md) and
[ADR 1117](adr/todo/1117-github-relay.md) describe limits and operations.

The optional `crates/nessa-gateway-cloud/src/nessa_cloud` context owns signing in to
Nessa Cloud, taking incoming webhooks from its inbox there, this computer's row in the account's
list of devices and phone introductions
([contract](design/nessa-cloud.md)). `domain/` has the account and the sign-ins the
gateway keeps, `application/connections.rs` signs in and out through
`nessa-cloud-client`, `sign_ins.rs` hands the sign-in to those who work under it, and
`webhooks/` owns the webhook addresses, how far this gateway is in the inbox and what was set aside. `infrastructure/` has
the vault entries
`nessa-cloud.sign-ins` and `nessa-cloud.device` (`vault_store.rs`),
and one `nessa-cloud.webhook-inbox.<account>` for each account
(`webhooks/infrastructure/vault_hooks.rs`), opening webhooks with this device's own
key through `nessa-cloud-sealing`, constant-time provider signature verification and `<= 16 KiB` extraction,
`ResumeSession` + `EventBinding::admit` turn delivery,
`directory/{domain,application,infrastructure}` (`NessaCloudDirectory`, which
keeps this computer's name and address in the account's list of devices, and
`DeviceRemover`, which ends another device's sign-in),
`usage/` (`CloudUsageReader`, which reads Nessa Cloud's record of
the signed-in account and keeps nothing,
[rules](../design/features/gateway/nessa-cloud-usage.md)),
`infrastructure/phone_introduction.rs` (the phone
introduction verifier and audit native pairing binds; a phone that signs with its
own key is looked up through the directory's `AccountDevices` port), ephemeral
`/nessa-cloud/callback` listener, and durable private audit records under
`<namespace>/conversations/audit/nessa-cloud`. The crate's `methods/account.rs` and
`methods/webhooks.rs` answer `cloud.*` and `webhooks.*` without exposing
stored tokens or keys;
`nessa-server/src/composition/nessa_cloud.rs` composes them; and
`src/desktop/settings/{adapters,ui}/` renders the sign-in dialog
and `Settings › Connections › Webhooks`.

The app contract for Library items, live docs, pages, copies, the account key
and usage ([feature file](../design/features/gateway/nessa-cloud-app-contract.md))
has one handler file per area in `product/`: `artifacts.rs`, `docs.rs`,
`publish.rs`, `page_people.rs`, `page_builds.rs`, `copies.rs`,
`account_key.rs` and `cloud_usage.rs`; `folders.*`, `mcpServers.*` and `github.*` are in `nessa-gateway-work`. Until an area is built its file answers
through `not_available.rs`; `tests/product/socket/not_available.rs` holds one
row per method.

The phone's side is `crates/nessa-client-core/src/nessa_cloud`
([rules](../design/features/gateway/phone-cloud-account.md)): `NessaCloud` signs
in through the website's device page, lists and removes the account's devices
and introduces the phone, all over `nessa-cloud-client`. `domain/record.rs`
(`PhoneRecord`) decides what each step does to the phone's one keychain item, and
`application/book.rs` (`Book`) is the only one that reads or writes it. Tests are
its `tests/nessa_cloud/`.
`pairing/client.rs::introduce` sends the signed introduction over TLS pinned
to the gateway's native key (`tests/pairing/introduce.rs`), and
`retained::dial_pinned` dials a gateway known only by its relay.
`crates/nessa-device-client/src/native_nessa_cloud.rs` is the UniFFI surface
(`NativeNessaCloud`, `NativeCloudComputer`), with
`NativeDeviceSession::introduce` (`tests/session/introduce.rs`).

## Nessa Cloud formats

- `crates/nessa-cloud-contract`: the generated copy of the contract in nessa-pages
  (types and test values). `generated/` is never edited; `tests/copy.rs` holds it to
  its digest.
- `crates/nessa-cloud-sealing`: the bytes of locks, sealed parts, signatures and
  approval numbers, held to the contract's test values by `tests/vectors.rs`. Its
  README maps each file to the library it uses.
- `crates/nessa-cloud-client-core`: after each try of a call, try again, wait or stop,
  and whether the change may have happened; when a socket pings and when silence ends it.
  No I/O. `*_proofs.rs` hold the Kani proofs.
- `crates/nessa-cloud-client`: the one client for Nessa Cloud, for a gateway and a phone.
  `domain/` has the token, addresses and what a device signs; `application/client.rs`
  tries, `signed_in.rs` calls for one sign-in and renews its token, `signing_in.rs` and
  `devices.rs` are the device routes, `socket.rs` is a socket that ends with its sign-in,
  `socket_worker.rs` keeps it open, `ports.rs` names what a caller supplies. `infrastructure/http.rs` and `web_socket.rs`
  send (feature `http`), `stand_in/` is the service in memory,
  which checks every signature and fails on demand (feature `stand-in`). Rules:
  [cloud-client.md](../design/features/gateway/cloud-client.md).
- `crates/nessa-account-key-core`: what a device decides about the account key, with no
  I/O: letting a device in, which record to believe, the next upkeep step. Each
  `*_proofs.rs` holds the Kani proofs of the file beside it. Rules:
  [account-key.md](../design/features/gateway/account-key.md).
- `crates/nessa-account-key`: runs those decisions. `application/keys.rs` keeps the key,
  `approvals.rs` lets devices in, `upkeep.rs` and `lock_again.rs` finish what a change
  left, `artifact_keys.rs` makes and shares artifact keys, `ports.rs` names what a caller
  supplies. `infrastructure/cloud.rs` calls the key service through `nessa-cloud-client`; `stand_in.rs` is one in memory
  that can fail on demand (feature `stand-in`). `application/signed_in.rs` is the
  one owner of "this sign-in still counts": work holds its pass, and signing out waits
  for it ([how](state/services/gateway/sign-in-door.md)). `keeper.rs` runs the background work and the app's changes;
  `infrastructure/sqlite.rs` keeps the device's encrypted database and `vault_codes.rs`
  its recovery code. Its README says how to use it.
- `crates/nessa-gateway-cloud/src/nessa_cloud/account_key`: device names, and the adapters from
  the gateway's sign-in, history and clock. `methods/account_key/` answers the app,
  `nessa-server/src/composition/account_key.rs` composes it. Rules:
  [account-key-connection.md](../design/features/gateway/account-key-connection.md).

## Following changes

- `crates/nessa-gateway-follows`: the one engine that tells a caller what changes, and
  `Followed`, the port a thing implements to be followed. `contract_tests.rs` holds the
  tests every such thing passes. Rules: [following.md](../design/features/gateway/following.md).
- `crates/nessa-gateway/src/product/following`: what puts the engine on a socket. `access.rs`
  asks for permission and meters reads (`AreaFollowAccess`, `MeteredFollowSource`), `outlet.rs`
  writes, and `connection.rs` handles `follows.stop` and dispatches every `*.follow` method
  through registered `FollowOpeners` (`WorkFollows` in `nessa-gateway-work`, `SessionFollows`
  in `nessa-gateway-sessions`, `AgentsFollow` in `nessa-gateway-machines`, and `GrantsFollow`
  in `nessa-gateway-people`). `asker.rs` says who asks: a person's connection or one with a
  plugin's key.
- `crates/nessa-gateway/src/product/app_session/`: a connection with a plugin's key.
  `serving.rs` runs its calls one at a time beside its follows, `following.rs` asks its
  rights for them, and `socket/app_writer.rs` writes both. `missing.rs` works out which
  right a refused call lacks.
- `crates/nessa-issues/src/domain/asked.rs`: the ids that a request gives to an issue or
  a comment, so that a repeat finds it. Rules:
  [managed-work.md](../design/features/gateway/managed-work.md).
- `packages/nessa-client/src/application/following.ts` is the loop a caller reads, and
  `connection-follows.ts` keeps all of a connection's follows for it. `gateway-follows.ts`
  builds both for a program and for a plugin's page. `answer.ts` reads the follow of one
  message to its end. Rules: [answer.md](../design/features/gateway/answer.md).
- `src/desktop/installed-apps/model/frame-follows.ts` decides what the window carries of a
  page's follows.

## Publishing pages

- `crates/nessa-publish-core`: the decisions of a publish and the bounds of a page's
  name and note, with no I/O. `publish_proofs.rs` holds the Kani proofs.
- `crates/nessa-publish`: publishing, going back, access and take-down for pages on
  Nessa pages. `application/` has the steps and ports, `infrastructure/` the calls
  through `nessa-cloud-client`, the SQLite ledger and a stand-in for the service; `tests/pages/` runs over
  both.
- `crates/nessa-gateway-cloud/src/nessa_cloud/publish`: the signed-in account, artifacts,
  audit files and the agent's question. `methods/pages/` answers the app, and
  `crates/nessa-server/src/composition/pages.rs` builds it.
- `crates/nessa-conversation/src/application/agent_pages.rs` is the port behind the
  `publish_page` tool; `service/publishing/publish_page.rs` asks the person.

## Reusable local vault

- `crates/nessa-vault-core`: password, waiting and recovery-code rules, no I/O, with
  Kani proofs beside each.
- `crates/nessa-hpke`: seals bytes to an X25519 public key; used by the vault's
  recovery lock and the gateway's webhook inbox.
- `crates/nessa-vault`: domain passphrase/name/secret and recovery values;
  application repository, clock, entropy, key-store and audit ports plus lease
  lifecycle; `named_secret.rs`, one entry handed out alone (`SecretStore`,
  `VaultSecret`); infrastructure Argon2id, authenticated encrypted file, saved count of
  wrong passwords and bounded secret-free audit journal. Its README
  maps the shared contract and regression tests.
- `crates/nessa-gateway-machines/src/local_vault`: the `vault.*` methods, the guard that
  closes a connection's vault session, `OnVaultOpened` (what waits for the vault to open),
  the verified legacy import and its OS source adapter, and the key-store entry holding
  this computer's vault key. `composition/vault.rs` constructs it independently of providers;
  `composition/vault_session.rs` owns the bounded anonymous-pipe command bridge.
- `crates/nessa-gateway-machines/src/named_secrets`: keys kept under a name for agents
  (`secrets.*`), those in memory and the vault entry `named-secrets`, with their policy
  and record. `composition/secret_tools.rs` in `nessa-server` is the `nessa-secrets`
  built-in that runs a command with them.
- `src/desktop/secrets`: finds keys in a message (`model/find-secrets.ts`), the step above
  the composer (`model/secret-step.ts`, `application/secret-step-run.ts`, `ui`) and the
  gateway adapter. All of the step loads after the window opens (`ui/secret-step-parts.ts`);
  `application/secret-step-door.ts` holds a message sent before that. `settings/ui/saved-key-rows.tsx` lists them under Settings › Security.
- `src-tauri/src/vault`: typed host connection port, retained child adapter and
  trusted-window command. Host composition injects endpoint and credential ports.
- `src-tauri/src/doc_keys`: the keychain entry with the key for what this
  computer keeps of live documents, one for each gateway, and the
  trusted-window command `person_key`.
- `src/vault`: application dialog controller, gateway/native adapters, and UI.
  `settings.ts` is what Settings draws from it; each window hands `VaultProvider`
  the dialog, so the desktop window can load it when it first opens.
  No UI or RPC exposes stored secrets. The `vault-*.ts` stories
  in `verification/eval/desktop/stories/` drive the dialog in a browser, with a
  stand-in vault or a built gateway; they do not cover the native lease.

## Channel workspaces

`crates/nessa-gateway-machines/src/workspaces/` owns Boat connection settings and VM
allocation receipts: `domain` contains values and failures; `application` orders
allocation through Settings, Assignments, Provider and RecoveryAudit ports in
`application/workspaces.rs`; `infrastructure`
implements encrypted vault settings, private receipt files, and the Boat
provider adapter `infrastructure/boat.rs` over workspace-sdk `BoatMachines`
(create, admission checks, ready, stop, roll back) with the SDK workspace
connection behind `infrastructure/ssh.rs`. `domain/workspace.rs` owns legal
receipt histories. `domain/environment.rs` owns immutable environment identity,
the environment name Nessa admits (`EnvironmentIdentity::admits`) and bounded
refusal evidence; the SDK checks provider state and VM receipts, and the
adapter maps its refusals into these values. `assignments.rs` retains proof and terminal
refusals in private histories, while old receipts are read only as Unverified.
Tests live in `tests/workspaces`; real-provider
verification lives in `scripts/workspaces`. Composition maps recovery evidence into the
existing durable EnvironmentAudit store; failed receipt publication retains its
VM target independently of the assignment writer and initiating observer.

Ordinary VM lifetime preferences use the existing gateway `config.json`, through
the `RuntimeSettings` port and the Boat-specific `ConfigBoatRuntimeSettings` adapter
in `boat_runtime_settings.rs`. The adapter shares
`ConfigJson` publication and locking with other settings editors; only Boat
credentials use the vault. Requested/outcome records in `boat-runtime-audit`
retain the scoped choice and publication result. Runtime settings and their
audits participate in the existing configuration and environment-audit backup cuts.
The pure `crates/nessa-conversation/src/settings.rs` rule resolves typed
choices from broadest to most specific: an absent choice inherits its parent,
while a present choice wins
even when its value is explicitly nullable. Storage schema, scope identity,
authorization and publication remain with each setting's owning feature.

Conversation placement and main-agent identity remain in `conversation`.
Its platform-neutral placement contract owns the workspace retention bound;
the operational catalogue and Unix cache consume that same definition.
Its lifetime values identify the global or channel target and use the shared
inheritance rule for the current default and channel override. A future parent
scope supplies another ordered choice when its identity exists; the resolver
does not invent a project hierarchy. `workspace_runtime_config.rs` reads the pair from
one document. The shared channel store resolves membership before allocation;
the Boat adapter applies the selected lifetime on VM creation and archived resume.
`application/artifact_channels.rs` is the port
for artifact streams. `channels.sql` owns the current schema; its two forward
migrations preserve Local defaults and add the main replacement journal.

The desktop composes a narrow Boat settings gateway into `BoatRow`; the shared
`boat-runtime-control` edits the global default there and per-channel overrides
from `workspace/ui/channel-settings`, the project settings window: one file per
page, with Where it runs inside General. Its Model and Who does what rows use
the chat's own `ui/catalogue-model-picker.tsx`. Channel draft
placement is a projection sent to the gateway, and navigation uses the gateway's
current main conversation ID. See [ADR 1160](adr/todo/1160-boat-workspaces.md) and
[lifetime settings](adr/todo/1168-boat-vm-lifetime.md).

## Live documents

People and agents edit one Markdown document at once through
[`nessa-docs`](../crates/nessa-docs/src/lib.rs). Its rules are
[live documents](../design/features/gateway/live-docs.md); its charts are
[Edit a document together](state/services/gateway/live-doc.md),
[Versions and agent edits of a live document](state/services/gateway/live-doc-versions.md) and
[Save a whole document into a live one](state/services/gateway/live-doc-whole.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-docs-core` | With no I/O: the versions a document owes, where an edit's words are, when a version is due, and the limits |
| `crates/nessa-docs/src/application/session.rs` | One open document: its versions and agent edits, over the sync engine's `LogSession`, which is the only writer of its change log |
| `crates/nessa-docs/src/application/host.rs` | What the engine needs from here: `DocLog` and `DocAccess` as its store and its access, and what a write says about versions |
| `crates/nessa-docs/src/application/merge.rs` | `DocMerge` as the engine's merge |
| `crates/nessa-docs/src/application/service.rs` | Which documents are open, making owed versions, tending each document on its own, and which ones to look at again |
| `crates/nessa-docs/src/application/ports.rs` | `DocLog`, `DocVersions`, `DocAccess`, `DocMerge` and `DocClock` |
| `crates/nessa-docs/src/infrastructure` | The SQL change log, versions in the artifact store, the one text of a document in the engine's Yrs merge, and the wall clock |
| `crates/nessa-docs/src/stand_ins` | An in-memory version of every port, with faults a test can order |
| `crates/nessa-docs/src/application/tending.rs` | What runs beside open documents: recovery at start, and the tick |
| `crates/nessa-chat-artifacts/src/live_documents.rs` | What a chat saves into a Markdown document: the caller's words for `LiveDocs::save`, and its refusals in the chat's. It also tells the chats that show a document of each new version |
| `crates/nessa-gateway-cloud/src/live_docs` | One connection's open documents: their live ids, the parts of their state, and the events it is sent. `access.rs` asks the access policy about the artifact's owner |
| `crates/nessa-server/src/composition/live_docs.rs` | Opens the change log and builds `LiveDocs` on the gateway's artifact store |
| `crates/nessa-gateway-cloud/src/methods/docs` | The `docs.*` methods over that. `seat.rs` is what is kept for one connection |

```text
methods::docs ──▶ live_docs::DocDesk, ConversationService (edit_artifact, publish_file, artifacts.addVersion)
       │ call
       ▼
application::LiveDocs ──one for each open document──▶ application::session
       │ asks                                              │ decides with
       ▼                                                   ▼
application::ports                                    nessa-docs-core, nessa_sync::shared_log
  DocLog       ◀── infrastructure::SqlDocLog, stand_ins::MemoryDocLog
  DocVersions  ◀── infrastructure::ArtifactVersions, stand_ins::MemoryVersions
  DocAccess    ◀── nessa-gateway live_docs::ArtifactAccess, stand_ins::MemoryAccess
  DocClock     ◀── infrastructure::WallClock, stand_ins::ManualClock
```

A session ends when its document is deleted, when a save does not come back
as saved, or when nobody is left; the next caller opens another.

`crates/nessa-docs/tests/fixtures/yjs-edits.txt` is what
`node yjs-edits.mjs 12` in that folder prints with `yjs` 13.6 installed: runs
of two real Yjs windows, each update in hex, then `=` and the text both end
with, then `+` and the whole document.

Versions stay with the artifact store and access with its policy; this crate
only asks for them. A gateway that does not open the artifact store, as on a
shared deployment, builds no `LiveDocs`, and `docs.*` answers
`not_supported`.

## Documents shared with people outside

[`nessa-shared-docs`](../crates/nessa-shared-docs/src/lib.rs) carries a live
document's edits to the page's room in Nessa Cloud and back, moves the content
when a page goes public or private, and hands the page's key to who joined. Its
rules are [shared documents](../design/features/gateway/shared-docs.md); its
charts are [carrying edits](state/services/gateway/shared-doc.md),
[switching](state/services/gateway/shared-doc-switch.md) and
[handing out the key](state/services/gateway/shared-doc-keys.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-shared-docs-core` | With no I/O: the next step of a switch, whose key to give or take back, and how long to wait |
| `crates/nessa-shared-docs/src/application/shared_docs.rs` | One carrier for each shared page: starting, stopping, settling after a switch |
| `crates/nessa-shared-docs/src/application/carrier.rs` | One connection to a room: joining and everything it hears |
| `crates/nessa-shared-docs/src/application/send.rs` | What goes to the room: changes, saved copies, replacements, cursors |
| `crates/nessa-shared-docs/src/application/desk.rs` | The owner's seat in the live document, and how a document's room is filled after a switch |
| `crates/nessa-shared-docs/src/application/page_side.rs` | What a document and an app do alike as the page's owner: its keys, the next step of a switch, reading and putting content |
| `crates/nessa-shared-docs/src/application/app_mover.rs` | An app's page: reading the room before a switch and filling the new one |
| `crates/nessa-shared-docs/src/infrastructure/app_moving.rs` | Running the app script's `movedCopy`, copied in `app-script/`, in QuickJS with limits |
| `crates/nessa-shared-docs/src/application/key_keeper.rs` | Who has a page's key, one step at a time for each page |
| `crates/nessa-shared-docs/src/application/follower.rs` | Follows the gateway's record of shared pages |
| `crates/nessa-shared-docs/src/domain` | What each refusal and end asks for, and a key's name |
| `crates/nessa-shared-docs/src/infrastructure` | The live service over HTTP and a socket, and the account key |
| `crates/nessa-shared-docs/src/stand_ins` | The live service and the other ports in memory, with faults a test can order |
| `crates/nessa-gateway-cloud/src/nessa_cloud/shared_docs` | Which pages are followed, read from the publishing ledger and the artifact store, settling one for publishing, and `BuilderKeys` for the people who build together |
| `crates/nessa-server/src/composition/shared_docs.rs` | Starting it, once the account key, the live documents and the ledger are there |

## Building one app together

Several people publish one app from their own computers through
[`nessa-builders`](../crates/nessa-builders/src/lib.rs). Its rules are
[building one app together](../design/features/gateway/page-builders.md); its
charts are [Build one app together](state/services/gateway/page-builders.md) and
[Test one draft together](state/services/gateway/page-draft.md).

| Where | What it owns |
| --- | --- |
| `crates/nessa-builders-core` | With no I/O: whether a version has a release in it, what taking the live version in does, when a merge waits, and when a draft may go live |
| `crates/nessa-builders/src/domain` | Page links without their name, the one file of a page, digests and request ids, and the problems |
| `crates/nessa-builders/src/application` | `PageBuilders`: standing, taking in, copies, drafts, people and saves. The ports are in `ports.rs` |
| `crates/nessa-builders/src/infrastructure` | The contract's requests and answers over `PagesWire`, the SQL record of releases and of requests, the audit files, and `stand_in` with faults a test can order |
| `crates/nessa-gateway-cloud/src/methods/pages/people.rs`, `builds.rs` | The `pages.*` requests of builders, mapped to `PageBuilders` |
| `crates/nessa-gateway-cloud/src/methods/pages/refusals.rs` | What a page refusal tells the app: which limit was reached, whether the pause is for everybody, and whether the change may have happened |
| `crates/nessa-gateway-cloud/src/methods/pages/building.rs` | Opens one sign-in for each request and gives it to every part the request uses: the wire, the shelf, the release maker, the keys and the page views |
| `crates/nessa-gateway-cloud/src/nessa_cloud/builders` | The builders' ports in the gateway: `shelf.rs` over the artifact store, `wire.rs` over the signed-in account, `maker.rs` over publishing, `keys.rs`, and `gate.rs`, where publishing asks whether a version may go live |
| `crates/nessa-server/src/composition/pages.rs` | Puts publishing and `PageBuilders` together, over the leader's `page-builders.sqlite3` |

```text
page_people, page_builds      publishing
       │ call                     │ may_go_live, made, who_published
       ▼                          ▼
application::PageBuilders ──decides with──▶ nessa-builders-core
       │ asks
       ▼
application::ports
  Pages           ◀── infrastructure::WirePages ──▶ PagesWire ◀── OneSignIn, StandInPages
  Shelf           ◀── ArtifactShelf, StandInShelf
  ReleaseRecords  ◀── infrastructure::SqlReleaseRecords
  KeptRequests    ◀── infrastructure::SqlReleaseRecords
  PageKeys, KeyTurn ◀── shared_docs::BuilderKeys, PageKeysNotReady, StandInKeys
  ReleaseMaker    ◀── PublishedReleases, StandInMaker
  BuildersAudit   ◀── infrastructure::DurableBuildersAudit
```

`PageBuilders` as the server makes it belongs to nobody: what needs a sign-in in
its wire, shelf, maker and keys is refused. A request gets its own from
`PageBuilding::for_one_sign_in`. Publishing asks through the gate, which puts in
only the wire of the sign-in publishing already has. The keys of private pages
look the sign-in up themselves, so `KeysOfOneSignIn` holds the request's pass
while they work. Signing out waits for it, refuses new work meanwhile, and stops
a read that takes too long ([KEYRUN-013](../design/features/gateway/account-key-connection.md)).

Which artifact is a page's is publishing's record; the shelf asks it and keeps
no copy. The methods answer `not_supported` on a gateway that has no Nessa
Cloud or could not open its records, and publishing puts nothing live while the
gate has nobody to ask. The keys of private pages come from shared documents;
when those could not start, `PageKeysNotReady` refuses what needs a key.

## Keys of cloud machines

[`nessa-machine-keys`](../crates/nessa-machine-keys/src/lib.rs) keeps which keys
of cloud machines were given up, in SQLite on one computer and Postgres for a
team. It is the `IRetiredKeys` that workspace-sdk's `CloudMachines` asks. The server
opens it for Cloud Boxes. Its
rules are [keys of machines that were given up](../design/features/gateway/machine-keys.md).

[`nessa-cloud-box-core`](../crates/nessa-cloud-box-core/src/lib.rs) decides, with
no I/O, what each answer of the cloud means for a Cloud Box (`life.rs`), and
whose each machine on an account is (`whose.rs`). `workspaces/application/cloud_boxes`
in `nessa-gateway-machines` saves and carries out what it decides: making and waking
(`bring_up.rs`), sleeping, removing, and the sweep of each account. Its rules are
[the machines of Cloud Boxes](../design/features/gateway/cloud-box-machines.md).

## Threads on other machines

[`nessa-away-core`](../crates/nessa-away-core/src/lib.rs) decides, with no I/O, the
next step of a thread whose turns run on another machine: where its files are and
whether its machine is held. [`nessa-away`](../crates/nessa-away/src/lib.rs) carries
the steps out. `application/aways.rs` admits a thread and runs a turn, `steps.rs`
performs one step, `far_turn.rs` sends the turn to the other gateway and reads it
back, and `keeper.rs` looks at every such thread after a turn and after a restart.
Its adapters are the thread's git worktree (`worktrees.rs`), the folder move of
workspace-sdk (`carrier.rs`), and the lease and agent port (`environment.rs`,
`provider.rs`), so that the conversation service runs such a thread as any other. `nessa-conversation`'s
`application/other_machines.rs` is the port it is asked through, and
`nessa-server/src/composition/away.rs` puts them together, with the machines of
`CloudBoxes` (`away/box_machines.rs`). `nessa serve-folder` is
the other end of a folder move. Its rules are
[threads on other machines](../design/features/agents/away-threads.md).

A whole chat that moves is in the same crate, since it carries its files the same
way. `application/chats/moves.rs` is the side of the computer where the chat began,
and `copies.rs` that of the box. `wire.rs` turns their calls into typed answers,
`presentation/` answers `sessionPlaces.*` and `sessionCopies.*`, and `chat_records.rs` keeps
where each chat runs. The next step is
[`nessa-away-core`'s](../crates/nessa-away-core/src/chat.rs) `ChatPlace::next`.
`moved_chats.rs` is what the conversation service asks before it opens a chat and
what it tells that one was deleted, which `ChatMoves::forget` then finishes. The service lets a chat go and takes it back in
`service/moving/leaving.rs` and `arriving.rs`, and `nessa-session-store` packs and
unpacks a history (`history_copy.rs`, `history_file.rs`). Its rules are
[moving one chat to the cloud and back](../design/features/agents/chat-move.md).

A chat on this computer that was asked to work in its own copy uses the same worktrees.
`application/own_copies.rs` makes the copy before the chat is, keeps a record of it
(`copy_records.rs`) and clears it when no chat came or the chat was deleted.
`infrastructure/working_copies.rs` is how `nessa-conversation` asks, through the port in
`application/working_copies.rs` there. Its rules are
[a chat that starts from a branch](../design/features/gateway/chat-base.md).

A chat that is handed to another person uses the same record and the same file.
`domain/chats.rs` names the two kinds, handed off and received, which no order between
machines changes, and `unpack_history_as` in `history_file.rs` takes a history in under
an ID of the receiver's own. [`nessa-handover-core`](../crates/nessa-handover-core/src/lib.rs)
decides, with no I/O, the next step of each side from how the invitation stands, and its
tests try both computers in every order. `parcel.rs` in `nessa-cloud-sealing` is what a
parcel is sealed and signed as, and `parcels.rs` in `nessa-account-key` locks, signs and
opens one with the people's account keys. `application/chats/handovers.rs` in
`nessa-away` does the steps, `parcels.rs` there seals and sends a packed history, and
`presentation/handovers.rs` is what the window calls, `handovers.*`. How the invitation
stands is asked of Nessa Cloud each time, through `InvitationDesk` in
`handover_ports.rs`, which
[`composition/away/invitation_desk.rs`](../crates/nessa-server/src/composition/away/invitation_desk.rs)
connects. Its rules are
[handing a chat to a person and back](../design/features/agents/handover.md).

A chat on a box uses a folder on this computer through `application/folders/`:
`calls.rs` on the box holds what its chats want, `runs.rs` here fetches it and answers,
and `presentation/folder_calls.rs` is the call between them, `folderCalls.*`. What may
be done is decided and done in `nessa-conversation`
(`application/service/tools/linked_folders.rs`), over the same folder access that a
paired peer's folder has. The agent's tool is `mcp_servers/linked_folder_tool.rs`, and a
person links folders through `nessa-gateway-people`'s `folders/links.rs`. Its rules are
[linked folders](../design/features/agents/linked-folders.md).

In the window, `src/desktop/workspace/model/chat-place.ts` says which gateway runs a chat,
`model/chat-rows.ts` makes one row and one conversation from what this computer and the box
say of it, `adapters/gateway/chat-places.ts` reads where chats are, `adapters/store/chat-move-commands.ts`
moves one with the steps in `cloud-steps.ts`, which a project's switch uses too, and
`ui/chrome/chat-place.tsx` and `cloud-sign.tsx` show it.

A chat handed to a person is `model/handover.ts` there: who may write, what is offered and
what is said. `adapters/gateway/handovers.ts` reads what is handed over and who asks, over
the same `followed-list.ts` as the places, and `adapters/store/handover-commands.ts` gives
the orders. `ui/handover/` is the bar, the dialogs and the menu items, and
`src/desktop/handovers/` the Handoffs of a project, a tab of its
New tab, with a sidebar row for the layouts that have no New tab.

## Cloud copies

A computer's encrypted copies in Nessa Cloud are made, removed and read by
[`nessa-copies`](../crates/nessa-copies/src/lib.rs). Its rules are
[encrypted copies](../design/features/gateway/cloud-copies.md). The
sending is the sync engine's publisher and the reading its `ShelfReader`, both in
`nessa_sync::publishing`.

| Where | What it owns |
| --- | --- |
| `crates/nessa-copies-core` | With no I/O: the files that fit in a copy |
| `crates/nessa-copies/src/application/engine` | The sync engine's ports: which artifacts are wanted, packing and sealing one, the cloud as a shelf, the store and the sign-in |
| `crates/nessa-copies/src/application/copies.rs` | `Copies`: the engine's publisher, and what wakes it |
| `crates/nessa-copies/src/application/control.rs` | What a person asks for: turning copies on and off and leaving an artifact out; and stopping at sign-out |
| `crates/nessa-copies/src/application/engine/opening.rs` | Whether a copy from the cloud is trusted, for sending, locking again and reading |
| `crates/nessa-copies/src/application/lock_again.rs` | Locking or signing a copy again for a new key, also for another computer's copies |
| `crates/nessa-copies/src/application/reading.rs` | Listing and reading copies over the engine's reader, and what a person is told when it fails |
| `crates/nessa-copies/src/application/ports.rs` | `CopyService`, `CopyKeys`, `CopySource`, `CopiesStore`, `SignIns` and `CopyClock` |
| `crates/nessa-copies/src/application/sealing` | What a part and the details are sealed as |
| `crates/nessa-copies/src/infrastructure` | The cloud over HTTP, the SQL store and the wall clock |
| `crates/nessa-copies/src/stand_ins` | A cloud that keeps the contract's shelf, keys and artifacts in memory, with faults a test can order |

What an artifact says stays with the artifact store and its keys with the account
key; this crate only asks for them. In the gateway:

| Where | What it owns |
| --- | --- |
| `crates/nessa-gateway-cloud/src/nessa_cloud/copies/application/keeper.rs` | When the copies look again, and that signing out ends them |
| `crates/nessa-gateway-cloud/src/nessa_cloud/copies/infrastructure` | The copies' ports, answered by the sign-in, the account key and the artifact store; `locks.rs` lets the account key lock copies again |
| `crates/nessa-gateway-cloud/src/methods/copies` | The `copies.*` methods, and who may use them |
| `crates/nessa-chat-artifacts/src/artifact_wire.rs` | A copy's comments, in the shape `artifacts.listComments` has |
| `crates/nessa-server/src/composition/cloud_copies.rs` | Puts these together, over the leader's `cloud-copies.sqlite3` |

## Issues

[nessa-agent#1540](https://github.com/nessalabs/nessa-agent/issues/1540).
Durable pieces of work in a project, each with one lead thread and any number
of helpers, and an append-only timeline. The statechart is
[issue-lifecycle](state/services/gateway/issue-lifecycle.md), backed by
`docs/state/tla/services/gateway/IssueLifecycle.tla`. Everything lives in
`crates/nessa-issues/`, layered as the other crates are: `domain/` (values,
ids, `external.rs` for outside trackers, `issue.rs` for every move an issue
can make, `entry.rs` for the timeline), `application/` (the `IssuesService`
and the ports it needs), and `infrastructure/` (`LocalIssueStore` over
`issues.sqlite3` beside the conversations, the Cedar policies that decide what
a thread may write, and the wall clock). Every write names the version it was
based on and the store refuses it, in the same transaction, when the issue
moved on; a thread's post is written only while it still holds an open
assignment.

`crates/nessa-issues-wire/` turns issues into what a caller is sent and back; the
issue tools of an agent use it too.

The rest of the gateway reaches issues in a few places:
`crates/nessa-gateway-work/src/issues` (every `issues.*` method except
`issues.follow`), `nessa-gateway`'s `product/issue_access.rs` (whose issues a caller
reaches), `product/tracker_access.rs` (a tracker's program: its pages, its board and
closing its items) and `nessa-server`'s
`composition/issues.rs`, which opens the store and leaves the methods
answering `unavailable` when it cannot. Removing the feature is removing
those, the crate, and the `issues.*` entries in `protocol/product/`.
