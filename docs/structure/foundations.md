# Codebase structure: Foundations

Back to [Codebase structure](../codebase-structure.md).

## Organization applies to every change

The [organization standards](../../CODING_STANDARDS.md#organization-across-the-repository)
are required for all languages and layers. Source files, tests, scripts,
configuration, and documentation belong with the feature or boundary they serve.
Use shared locations only for responsibilities that are actually shared.

Keep the feature vocabulary consistent across those locations. Preserve existing
consistency boundaries, give each module a clear map, and update navigation and
callers when moving files. Review the resulting tree and verify affected links
and checks before considering the change complete. A new folder alone does not
establish an architectural boundary.

Upload progress is owned by the conversation application and carries its local
conversation and admitted placement together; see [attachment lifetimes](../design/attachment-lifetimes.md).
The panel carries that target through hashing and the store through staging.
The conversation application mints placements and publishes one resource-usage
snapshot for retention and preview eviction. The immutable resource value carries
byte identity and authoritative metadata together; storage and accounting use
that value's object identity.

Desktop gateway service-label ownership is described in
[desktop host ownership](../design/desktop-host-ownership.md); its application lease
precedes macOS recovery and shared writes, separate from registration locking.

## Today

Nessa has a Rust desktop host (window, tray, settings, OS integration), a React
shell (chat surface, composer, avatar), and a background gateway process.
The conversation vertical has earned the split: the panel is a projection, and
the gateway owns commands through the SDK Agent. New contexts establish the
feature-first, role-below layout immediately, including their module map and test
locations. Existing SDK layout changes are tracked in [the SDK organization task](../todo/sdk-context-first-organization.md).

The pure public [conversation resource contract](../../src/conversation/resources.ts)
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
  diagnostics/            errors a window did not handle, told to the host's log,
                          and development page-console forwarding
src-tauri/src/
  diagnostics.rs          a window's error written to the log, and the debug-only
                          page-to-terminal diagnostic bridge
  host_log.rs             the log of Nessa and Nessa Panel (`{data}/logs/host.log`),
                          their panics included, and the launch-to-gateway-ready
                          samples beside it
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
in [docs/design/eval-suite.md](../design/eval-suite.md), and how to run it is in
[its README](../../verification/eval/README.md). The rule for when a UI change
needs a browser check is
[browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui).

`verification/eval/outside/` is every service outside Nessa as one local
program: rented machines, GitHub, voice, prices and mock agents. `pnpm local` in
nessa-pages starts it
([feature](../../design/features/tooling/outside-world.md)).

`verification/eval/mac-app/` installs a built `Nessa.app` on a Mac that GitHub
throws away and uses it as a person would; `.github/workflows/mac-app.yml` runs
it ([feature](../../design/features/tooling/mac-app-walk.md)).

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

The [coding standards](../../CODING_STANDARDS.md) define the repository-wide gates.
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
4. The right sidebar’s browser tabs use the workspace chat-panel model. Their address bar and native view placement live in `src/desktop/browser/`. The native child webview is owned by `src-tauri/src/preview_pane.rs`. On macOS `src-tauri/src/preview_pane/pointer.rs` lets only the web view on top set the pointer. What an agent's request may do there, and its answer, is decided in `crates/nessa-browser-desk`. Enterprise allowlists are `browser-policy.json` in the profile directory, enforced by `EnforcementGate` in `crates/nessa-browser-policy`. The same file is published into the agent read desk and the effect bridge, and a profile wipe reloads it. Handed an `ElementTarget`, a browser view lets the person pick an element of the page for that target; only the link pop-up hands one on, while its chat is at its side. Any component can mount `BrowserView` and supply an optional stable `BrowserForwardSource`. The Linux gateway checks conversation access and socket ownership in `crates/nessa-gateway-desk/src/previews/`. The desktop owns the laptop listener in `src-tauri/src/preview_forward.rs`. A link pop-up is the same view in a dialog: `browser/model/link-click.ts` decides what a click does, `browser/model/link-preview.ts` holds the one open pop-up, and `browser/live-pages.ts` hands its live page to the tab that keeps it (`browser/model/page-handover.ts`). Each arrangement says where a kept page lands through `LinkLanding`: the project view in `issues/adapters/store/link-landing.ts`, the three-pane view in `workspace/adapters/store/link-commands.ts`. A window a page opens is framed by `browser/popup-window.tsx`; its views are held by `src-tauri/src/preview_pane/popup.rs`. Both kinds of page are swapped for a picture by `browser/use-page-cover.ts`. In the project view a browser tab is drawn by the panes (`workspace/ui/panes/browser-pane.tsx`), and `browser/page-slot.tsx` moves its one mounted view between them. `issues/ui/kept-pages.tsx` mounts every open page once, above the project shown, so a page outlives the place it is drawn in; `browser/browser-residency.ts` decides when a hidden one is let go, and `browser/left-pages.ts` keeps how it looked until its tab is shown again. Native host calls go through `src/host/window.ts`. The one line under the bar (a notice, a site's or an agent's question) is `browser-notices.tsx`, and `browser/model/browser-notice.ts` says which notice it is. Bookmarks are kept by the gateway (`crates/nessa-bookmarks`). `browser/application/bookmarks.ts` shows a change at once by `browser/model/bookmark-changes.ts`, sends it, and carries over the list an earlier window kept; `browser/adapters/gateway-bookmarks.ts` is the way to the gateway. `issues/ui/project-bookmarks.tsx` is the page with all of them, `browser/model/bookmark-rows.ts` says which rows it shows and where a carried one lands, and `issues/ui/bookmark-drag.ts` carries it; `browser/bookmark-button.tsx` saves a page from the bar and from a Recents row's card (`issues/ui/page-row-card.tsx`), and `browser/bookmark-menu.tsx` lists them under More. A card that points at its control is `ui/pointed-card.tsx`. The per-view failure screen lives in `browser-failure.tsx`. The native host observes each renderer’s termination in `preview_pane/content_process.rs`. Enterprise TLS challenges and the passkey fallback are decided in `preview_pane/enterprise.rs`. A swipe between pages is read by `src-tauri/src/preview_pane/swipe.rs` with the page's own answer from `src-tauri/src/browser-swipe.js`, decided by `GestureDesk` in `crates/nessa-browser-contracts`, and given its meaning by `browser/model/page-swipe.ts`; `browser/page-swipe.tsx` draws it. Native host calls go through `src/host/window.ts`. The per-view failure screen lives in `browser-failure.tsx`. The native host observes each renderer’s termination in `preview_pane/content_process.rs`. Enterprise TLS challenges and the passkey fallback are decided in `preview_pane/enterprise.rs`.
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

## Dependency composition

Use the [typed DI foundation](../design/dependency-injection.md). TypeScript constructs
one dependency scope in `main.tsx`, injects effects into Redux thunks, and shares
its session handle with the lifecycle. The desktop window does the same in
`src/desktop/main.tsx`, from `src/desktop/dependencies.ts`, for its own store.
Rust composes `RuntimeDependencies` in
`CompositionRoot`; application-owned traits define replaceable effects. Extend these
patterns for actual backend integrations without adding a service locator.
