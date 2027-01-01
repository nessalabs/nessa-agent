# Mountable Nessa Apps

Status: proposal for [#2362](https://github.com/nessalabs/nessa-agent/issues/2362).
Builds on [application-framework.md](application-framework.md), [ADR 326](../adr/done/326-widgets.md) (widgets), and [ADR 344](../adr/done/344-mcp-ui.md) (MCP Apps).
Checkable rules live in [design/features/desktop/mounted-apps.md](../../design/features/desktop/mounted-apps.md).

## Problem

Today, Nessa has one verified package format (`crates/nessa-app-package`) and one gateway-owned install store (`crates/nessa-installed-apps`), yet user- and agent-built UIs split across two disconnected paths:

1. **Installed Apps** (`src/desktop/installed-apps/`) launch only as detached OS windows (`nessa-app-host`) outside Nessa.
2. **Widgets / MCP Apps** (`src/desktop/widgets/`) mount only inside a single chat message (`inline`) or that single chat's right panel (`panel`, keyed per `sessionId` in `panels[sessionId]`), disappearing when switching conversations.
3. **Top-level sidebar entries** are hardcoded: `sidebarPlaces` (`src/desktop/workspace/model/sidebar-view.ts`) contains only `devices` and `github`, while `shared` and `library` are hardcoded `SidebarTopRows` (`src/desktop/ui/desktop-window.tsx`) — and `IssuesSidebar` (`src/desktop/issues/ui/issues-sidebar.tsx`) renders its own `PlaceRow` list without `SidebarTopRows`.

Any person who wants to assemble a domain-specific workspace inside Nessa — an accountant tracking client filings, a physician organizing case literature, an engineer tracking incidents, or a student organizing courses and exams — must either spawn detached windows or ask for hardcoded product views.

## Core Principle: One Package, One Authority, Multiple Mount Slots

There is **no second mini-app system**, **no second runtime**, and **no second sandbox**.

- **One package:** `PluginPackage` (`manifest.json` + up to `MAX_PACKAGE_ASSETS = 8` static assets within `MAX_PACKAGE_BYTES = 2 MiB` + optional `node`/`bun` server), verified by digest on `plugins.review`, `plugins.install`, and load.
- **One owner:** The local gateway owns the install row (`InstalledAppStore`), mount bindings, app credentials, Cedar capability grants, and app-local state. Desktop never maintains a parallel `localStorage` authority for mounts (Gate 13).
- **One sandbox:** Mounted frames reuse a shared `SandboxedDocumentFrame` primitive under `src/desktop/widgets/app/` built over `widgets/app/sandbox/proxy.html` + `frameTransport` + `appDocument()` + `cspPolicy()` (`src/desktop/widgets/app/model/csp.ts`: opaque-origin `about:srcdoc`, `sandbox="allow-scripts"`, `connect-src 'none'`, `frame-src 'none'`, and internal `__nessa_frame_token__` liveness verification), shared by both `HtmlPage` and `MountedAppPage` (respecting `desktop-verticals.mjs` `widgets ← workspace`). `APP_CONTENT_SECURITY_POLICY` (`crates/nessa-app-package/src/infrastructure/launcher.rs`) applies **only** to standalone `nessa-app-host` (`nessa-app://localhost`) and native mobile `WKWebView`, never to `proxy.html`.
- **Multiple mount slots:** The same installed app can run **standalone** (its own OS window, as today) or **mounted inside Nessa**. An app that asks for the sidebar runs inside Nessa only: it gets no launcher, unless it also asks for something on this computer (INSTAPP-003):

| Slot | Where It Renders | Lifetime | Example Use |
|---|---|---|---|
| `standalone` | Separate OS window (`nessa-app-host`, existing) | Independent process | Always-on secondary monitor dashboard |
| `sidebar_place` | Top-level sidebar row beside `Library` / `Shared with you` across all three layouts (Three Columns, Sessions in Sidebar, and Issues); opens over the content region (`SidebarViewState.view === "app"`) | Persists across chats and projects | Cross-project hub (Today/Semester, Client Filings, Patient Triage) |
| `pane` | A pane among the chats, for each view that lists `pane` ([APPPANE](../../design/features/desktop/app-panes.md)); the workspace's own layout holds it as an `app` item | Until the person closes the pane | A side page beside the chat it helps with |
| `newTab` | The New tab of the app's own place, instead of Nessa's, for the one view that lists `newTab` ([APPTAB-007](../../design/features/desktop/app-tabs.md)) | Until the tab closes or something opens in its place | An app that offers its own ways to begin |
| `focus` | Large over the window with the chat it stands beside at its side, for each view that lists `focus` and that the app put there with `sessions.setCompanion` ([COMPANION](../../design/features/agents/session-companions.md)) | Until the person closes it, the app takes it away, or the gateway restarts | A phone or a preview the chat is working on |
| `project_tab` | Pinned tab merged into a `Project`'s sessions' `panels[sessionId]` right `ChatPanel` | Persists across every session in that project | Per-project tracker (Weak Spots, Case Notes, Sprint Board) |
| `chat_panel` | Tab in one session's `panels[sessionId]` (existing ADR 326/344) | Single session | Tool-call output or ad-hoc review |
| `inline` | Card inside a transcript message (existing ADR 326/344) | Single message | Interactive quiz, approval checklist, form |

## Static vs. Dynamic Apps & Security Boundaries

### Static page apps (Slice 1)
- Loaded via `gateway.read(appId)`. Because `@nessa/client`'s `plugins.getPackage` checks only the RPC transfer SHA-256 and JSON shape, the desktop verifies `sha256(manifestBytes) === review.digest` and every asset's `sha256` and `sizeBytes` in TypeScript before passing HTML to `appDocument()`.
- **Multi-asset resolution under `cspPolicy()`:** `proxy.html` serves only `/proxy.html` (`src-tauri/src/app_sandbox.rs:38`, `src/desktop/widgets/app/sandbox/serve.ts:45`), and `cspPolicy()` (`csp.ts:113-119`) allows `'unsafe-inline'` for `script-src`/`style-src` (not `data:`), and `data:` for `img-src`/`media-src`/`font-src`. Therefore, before `appDocument()`:
  1. Verified relative `<link rel="stylesheet" href="...">` and classic `<script src="...">` references are inlined directly into `<style>` / `<script>` elements (escaping `</style>` / `</script>`).
  2. Verified relative `img` / `media` references are rewritten to `data:` URIs.
  3. Unresolvable relative references, relative font assets, and `<script type="module" src="...">` return a typed `unshowable` refusal rather than silently 404ing or failing CSP.
- **Dynamic apps (`review.server !== undefined`) in Slice 1:** `MountedAppPage` does **not** spawn `node`/`bun`, does **not** inject `window.nessaApp = { server, token }`, and never relaxes `connect-src 'none'`. Attempting to mount a dynamic app renders a typed refusal state (`dynamic_standalone_only`), offering an **Open standalone** button **only** when `InstalledAppsContext.installable` (`canInstallApps()`) is true.
- **`browserSurface` / `vite preview`:** `appSandbox()` (`serve.ts:93`) runs in Vite dev mode; `vite preview` and gateway-served `web_app` (`crates/nessa-gateway/src/web_app/`) currently have `dependencies.pageSandbox === undefined`. When `pageSandbox === undefined`, `MountedAppPage` enters `unshowable("no_sandbox")` cleanly (matching `HtmlPage`), and `Open standalone` is hidden when `!installable`.

- **Calls from a static app's page** go through the frame bridge ([PLUGIN-003](../../design/features/gateway/plugins.md)): `SandboxedDocumentFrame` hears `nessa/call` only from its own frame while a document is in it, and `MountedAppPage` (`useFrameBridge`) sends it on the app's own session, one per app in the window (`AppSessions`), opened with `plugins.issueCredential` on the first call. The credential stays in the window; the page is told its own project, its view and the place it is shown in; in a tab the app asked for, also what that tab shows; in the big view beside a chat, also that chat and what the app said it shows (`nessa/app-context`). It is told only once it has said it listens (`nessa/ready`). `window.openTab` goes the same way, needs a press in the page, and opens beside the app's page: a web page, one of its chats, an artifact in one, or its own page once more (drawn by `AppHomes`, which keeps it loaded) ([APPTAB](../../design/features/desktop/app-tabs.md)).
- **Opening something in the window** from a static app's page is `nessa/open` with a reference ([APPREF-001](../../design/features/desktop/app-references.md)). The page may say `opens: "here"` for its own place or `"beside"`. The frame checks the page has the keyboard, or was just told of a command the person picked (`pickedCommands`), before asking and again before opening; the gateway decides whether the app may (`window.show` on the app's session, sent by the frame bridge); `useOpenReference` opens what this window lists.
- **Asking the person for a folder, a model, an account or access** is `nessa/pick` ([APPPICK-001](../../design/features/desktop/app-pickers.md)). The frame bridge lets each press ask once and keeps which picker is open; `installed-apps/ui/app-pick.tsx` draws the folder window, the composer's model picker or the dialog that connects an account (`settings/ui/connect-account.tsx`) over everything, or opens the Mac's permission guide (`permissions/ui/allow-access.tsx`), and answers with the choice, or null. The gateway is asked only for the plugin's rights before the guide opens, because a choice gives no access.
- **Commands on a chat** are a static app's too ([PLUGCMD](../../design/features/desktop/plugin-commands.md)): the manifest names them, `chatCommandGroups` groups what the installed list says, and `ChatCommandItems` draws them in each menu of a chat. A pick waits in `PickedCommands`, one for a view, until the page in that pane listens; the frame bridge then posts `nessa/command` after `nessa/app-context`. A button in the chat's header and a shortcut are the person's choices, kept in the window's settings (`CommandChoice`); `chosenCommands` joins them with what is listed and says who holds a shortcut's keys.

### Dynamic apps (Slice 2+, aligned with `application-framework.md` Slice 2/5)
- The gateway owns and starts the single `node`/`bun` process on local IPC (`application-framework.md` "One process").
- Standalone `nessa-app-host` and embedded mounted frames both **attach** to that single gateway-owned row rather than competing for `plugins.issueCredential` (which revokes prior credentials for `appId`).
- Mounted frames never receive a process secret, `127.0.0.1:<port>`, or raw socket name (`application-framework.md` row H1 & E5). Frame RPCs travel `postMessage` → host → gateway → app IPC so `connect-src` stays `'none'` and paired/phone clients work through the gateway + relay.

## Gateway Persistence & Wire Contract (Slice 1)

Mount state is owned exclusively by the gateway (single authority, Gate 13):

- **SQLite migration (`crates/nessa-app-package/src/infrastructure/installed_store.rs` & `installed_store.sql`):**
  - Bump `PRAGMA user_version = 2` and register a `v1 → v2` migration via `Schema::with_upgrades` (`crates/nessa-data/src/local/mod.rs:90`) adding the `installed_app_mounts (app_id TEXT PRIMARY KEY NOT NULL REFERENCES installed_apps(app_id), sidebar INTEGER NOT NULL DEFAULT 0 CHECK (sidebar IN (0, 1))) STRICT` table (updating `validate_shape` accordingly).
  - `InstalledAppStore::remove()` deletes from `installed_app_mounts`, `installed_app_assets`, and `installed_apps` in one transaction so mount state is cleaned up atomically on uninstall.
- **Wire shape (`protocol/product/manifest.json` + generated Rust/TS types):**
  - `InstalledPlugin` carries `mountedSidebar?: boolean` (omitted when `false`).
  - New method `plugins.setPinned { requestId, appId, sidebar: boolean } -> { requestId, app: InstalledPlugin }`, gated by the same `plugins.manage` grant as `plugins.install`/`plugins.uninstall` and recorded in `audit.apps` (`MountChangeRequested` before mutation, `MountChanged` / `MountChangeFailed` after).
- **Single desktop reader/writer (`InstalledAppsProvider`):**
  - Lift `plugins.list()`, the `changes` mutation-epoch fence, `setMounted`, `uninstall`, and `keepOnlyInstalledApps` into `InstalledAppsProvider` (`src/desktop/installed-apps/ui/installed-apps-context.tsx`) so Settings, Sidebar rows, and `MountedAppPage` all read one reactive owner.

- **The client in the page** ([PAGECLIENT](../../design/features/gateway/plugin-client.md)): the `nessa-page-client` Vite plugin (`src/desktop/widgets/app/sandbox/page-client.ts`) bundles `packages/nessa-client/src/entrances/page.ts` to one script. `MountedAppPage` hands it to `SandboxedDocumentFrame`, which writes it before the page's own HTML, so `window.nessa` is this build's client. Its `PageSession` speaks `nessa/call` where `ManagedSession` speaks to a socket; `pageMessages` in `@nessa/client` owns the names both sides use.

## `@nessa/client`, app rights, and Voice Parity Roadmap

The app access half of this roadmap is built another way: a method carries a
`right` in the Product manifest and the app's credential holds rights
([rights by group](../../design/features/gateway/plugin-rights.md)). The list below
is the state this plan started from.

1. **Current state (verified in `crates/nessa-auth`, `crates/nessa-gateway`, `crates/nessa-app-package`):**
   - `AppCapability` is closed to 6 conversation-only ops (`list`, `read`, `create`, `subscribe`, `stop`, `send`; `MAX_REQUESTED_CAPABILITIES = 5` in `static_package.rs:16`).
   - `crates/nessa-gateway/src/product/app_session.rs:53-64` rejects (`not_allowed`) every method outside the 10 `APP_METHODS` (`conversation.*`).
   - Cedar `@id("app_call.shape")` (`policies.cedar:325-335`) forbids `channel`, `environment`, `linkedFiles`, and `fullAccess` on app-created conversations.
   - `plugins.list` and `plugins.getPackage` currently require `plugins.manage`, blocking paired/read-only remote clients.
   - **Voice** (the client's `voice` group) only wraps RPCs (`voice.getStatus`, `voice.startCall`, `voice.callTool`); WebRTC (`src/desktop/voice/adapters/webrtc-transport.ts`) is desktop-only, `nessa-app-host` deletes `RTCPeerConnection`, and `voice.startCall` returns an ephemeral OpenAI Realtime `clientSecret` that must **never** be handed to an untrusted app frame.
2. **Required protocol & Cedar evolution (Slices 2–3):**
   - Raise `MAX_REQUESTED_CAPABILITIES` and add explicit `AppCapability` variants for `channels`, `artifacts`, `issues`, `sessions.followView`, and `apps.kv`, with matching Cedar policies and `app_session.rs` dispatchers.
   - Split `plugins.list` / `plugins.getPackage` off `plugins.manage` so a reader can be given them without administration, while keeping `DeviceRead` default-denied without explicit per-app `receiver_id` grants.
   - **Host-mediated Voice:** Mounted apps never touch `clientSecret` or `RTCPeerConnection`; instead they invoke a Cedar-gated host action (`nessa.startVoiceCall({ sessionId })`), and `src/desktop/voice/` (or the mobile native voice host) runs the WebRTC session.

## Mobile / Phone Rendering via Gateway + Relay (Slices 2–3)

- **Static apps on phone:** `NessaNative` / `NativeProductWorker` (`crates/nessa-device-client`) already supports `plugins.getPackage` + chunked `plugins.readTransfer` (32 KiB chunks within `NativeSocket`'s 64/128 KiB bounds up to `MAX_PACKAGE_BYTES = 2 MiB`). The owner's phone may call both, as its owner. It verifies `review.digest` via `verify_inline_package()`, caches verified bytes by `(gateway_id, app_id, digest)` so static apps work even when the desktop sleeps (`away`), and renders them in a dedicated non-persistent `WKWebView` (`WKURLSchemeHandler` on `nessa-app://`, `APP_CONTENT_SECURITY_POLICY`, `NO_PEER_CONNECTIONS`, `safeAreaInsets` `HostContext`, and `WKScriptMessageHandler` bridging `postMessage`).
- **Confused-deputy guard:** App bridge calls from the phone must never execute under the phone's `OwnerPhoneReadWrite` authority; app-scoped operations go out on the app's own session (the frame bridge, [PLUGIN-003](../../design/features/gateway/plugins.md)), so they are evaluated under the app's principal and `app_call.*` Cedar rules; no person-session method calls as an app.
- **WASM:** UI rendering uses native `WKWebView` / Android `WebView` (not WASM). Adding `'wasm-unsafe-eval'` to CSP optionally allows `.wasm` modules inside static packages for portable offline compute (spaced repetition, calculators, local parsing) while persistent state stays in gateway-owned `apps.kv` / SQLite mirrored to `RetainedCache`.

## Architecture & Single Authorities

| Fact / Decision | Single Owner | Never Duplicated In |
|---|---|---|
| Installed packages, verified digests, and mount flags | `crates/nessa-app-package` (`InstalledAppStore` v2) + `InstalledApps` in gateway | Desktop `localStorage` / `storedPreference` |
| Desktop reactive inventory & mount mutations | `InstalledAppsProvider` (`src/desktop/installed-apps/ui/installed-apps-context.tsx`) | Separate `gateway.installed()` polling in Settings or Sidebar |
| Active sidebar view (`tasks \| places \| shared \| library \| app`) & open `appId` | `src/desktop/workspace/model/sidebar-view.ts` (`nextSidebarView`) | Ad-hoc component state or overlays |
| Sandboxed HTML frame, CSP, link handling, and theme/token injection | `SandboxedDocumentFrame` over `widgets/app/sandbox/proxy.html` + `csp.ts` | A second custom `<iframe>` renderer in `installed-apps/` |
| What an app may call | Cedar policy + `PluginRight` grants on the app's integration principal | Frontend `if` checks |
| An installed app's session in this window, and its credential | `AppSessions` (`installed-apps/adapters/app-sessions.ts`) over `model/app-session-share.ts` | A credential per frame, or anything posted into the frame |
| Voice WebRTC transport & ephemeral `clientSecret` | `src/desktop/voice/` (or mobile host) | Untrusted app frames |

## SidebarViewState & Window Chrome Contract

### Exhaustive `SidebarViewState` Transitions (`sidebar-view.ts`)

`SidebarViewState` gains `view: "tasks" | "places" | "shared" | "library" | "app"` and `appId: string | null` (invariant: `appId !== null` iff `view === "app"`).

| Event | From `view === "app"` (`appId: A`) | From any other view | Side Effects |
|---|---|---|---|
| `{ type: "showApp", appId: B }` | If `A === B`, return `state` identically; else `{ ...state, view: "app", appId: B, shared: null }` | `{ ...state, view: "app", appId: B, shared: null }` | None (`place` preserved) |
| `{ type: "closeApp" }` | `{ ...state, view: "tasks", appId: null, shared: null }` | Return `state` | Does **not** call `dockPanel()` |
| `{ type: "appRemoved", appId: X }` | If `A === X`, `{ ...state, view: "tasks", appId: null, shared: null }`; else return `state` | Return `state` | Does **not** call `dockPanel()` |
| `{ type: "workspaceMoved" }` | `{ ...state, view: "tasks", appId: null, shared: null }` | Existing behavior (`appId: null`) | Calls `dockPanel()` |
| `{ type: "flip" }` / `{ type: "pick" }` / `{ type: "showShared" }` / `{ type: "showLibrary" }` | Clears `appId: null` and transitions per existing reducer | Existing behavior (`appId: null`) | None |

### Chrome, Safe-Area, Layouts, Tokens, and `ShownWindow`
- **All three layouts:** In `ThreeColumns` and `SessionsInSidebar`, mounted rows render via `SidebarRow` (`--desktop-row-*` tokens, `styles.test.ts` compliant) with one `⋯` menu holding `Open Beside` (when the view can show in a pane) and `Unpin from sidebar`. In `IssuesSidebar` (`issues-sidebar.tsx`), mounted rows render via `PlaceRow` (`[data-row]`, `30px` row grid, arrow-key traversal preserved) beside `<PlaceRow glyph="library" ...>`, calling `sidebar?.dispatch({ type: "showApp", appId })`.
- **`PlaceContentProvider` & `PlacePage`:** `PlaceContentProvider` accepts an `appView?: (shown: ShownApp) => ReactNode` renderer, used by the page over the content and by `AppPane` alike, (since `DesktopWindow` mounts `PlaceContentProvider` above `useSidebarViewState`). `PlacePage` sets `aria-label` to the mounted app's label (not `"app"`) and keys `<SurfaceBoundary key={appId}>` inside `renderMountedApp` so render errors in one app cannot trap another.
- **Full-bleed mounted surface & collapsed-sidebar safe-area:** `.place-view[data-place="app"]` renders edge-to-edge (`top: 0; margin: 0; border-radius: 0`) beside Nessa's sidebar with zero host-injected Close bar; when `[data-sidebar="closed"]`, it shifts to `top: var(--desktop-titlebar-height)` so macOS traffic lights and the `Show Sidebar` control never overlap the app's top bar. Loading and refusal states keep an opaque `var(--background)` backing (`data-cover="place-view"`) using `@nessa-ui/react`'s `EmptyState` / `FailureState` / `FailureArt`.
- **CSS token delivery in Slice 1:** `SandboxedDocumentFrame` reads the host's active semantic tokens from `[data-surface]` / `document.documentElement` and injects them via a sanitized `<style id="nessa-host-tokens">:root{color-scheme:...;...}</style>` into `appDocument()` on mount, plus posts JSON-RPC 2.0 `{ jsonrpc: "2.0", method: "nessa/host-context", params: { theme, tokens } }` notifications on theme changes so plain static HTML apps track light/dark mode automatically without requiring MCP `ui/initialize`.
- **Keyboard & navigation:** Consistent with `PlaceView` (`layouts.test.tsx:781`), `Escape` does not leave a mounted app page; users return to tasks or other views directly via Nessa's sidebar (or `Show Sidebar` when collapsed).
- **`ShownWindow` & Gateway scope:** When `SidebarViewState.view === "app"`, `ShownWindow` (`window-publisher.ts`) stays untouched (matching `places`/`shared`/`library`). Slice 1 mounts are scoped to the local gateway (`dependencies.installedApps`).

## Gate 15 Lifecycle & Error Ordering (`MountedAppPage`)

| State | Event | Next State | Guard / Rule |
|---|---|---|---|
| Any | `pageSandbox === undefined` | `unshowable("no_sandbox")` | Checked before `gateway.read` |
| `loading(appId, rev)` | `readOk(rev, pkg)` + TS SHA-256 valid + `server === undefined` + assets resolved | `mounting(appId, rev, html)` | Stale `rev` ignored; `server !== undefined` -> `refused("dynamic_standalone_only")`; invalid hash or unresolvable asset -> `unshowable` |
| `loading(appId, rev)` | `readErr(rev, code)` | `not_installed` if `code === "plugin_not_installed"`, else `unavailable(code)` | Transient errors (`unavailable`, `busy`, `plugin_transfer_not_found`, offline) **never** prune the mount pin |
| `mounting(appId, rev, html)` | `proxyReady` -> host posts `resourceReady` | `ready(appId, rev)` | 15s `proxyReady` deadline -> `unshowable("timeout")`; `proxy.html` runs `appCheck` internally |
| `ready(appId, rev)` | `appLeft` (crash/reload) | `unavailable("crashed")` | Offers explicit `Reload` (increments `rev`) |
| Any | `appId` changes | `loading(nextAppId, rev + 1)` | Cancels prior `rev`, tears down prior `frameTransport` |
| Any | Authoritative `plugins.list()` `ready` snapshot (with `since === changes.current` epoch fence) omits `appId`, or `plugins.uninstall` succeeds | Dispatch `{ type: "appRemoved", appId }` | Never prunes on `unread` or failed list reads |

## Delivery Slices

- **Slice 1 (this branch, `#2362`):**
  1. Gateway `InstalledAppStore` v2 (`mounted_sidebar`) + `plugins.setPinned` RPC + single `InstalledAppsProvider` owner.
  2. `SidebarViewState` `"app"` view (`showApp`, `closeApp`, `appRemoved`), `PlaceContentProvider` `appView`, `IssuesSidebar` `PlaceRow` parity, and `SandboxedDocumentFrame` shared by `HtmlPage` and `MountedAppPage` (with TS digest verification, relative asset inlining, `linkScript`, and theme token injection).
  3. Official Nessa-themed **Student Workspace Sample App** in `packages/nessa-client/examples/student-workspace/` deriving its light/dark palette from injected Nessa semantic tokens and restricting the pale diffuse wash (`design.md:52-54`) to the empty/header ground — shipping both a typed core with unit tests and a self-contained static `PluginPackage` (`manifest.json` + `index.html`) ready to install and mount in Slice 1.
- **Slice 2:** Dynamic app single-process attach (`application-framework.md` Slice 2/5), frame RPC proxy, `Channel.pinnedTabs` merged into `panels[sessionId]`, and paired/phone relay access (`plugins.list`/`plugins.getPackage` + `apps.call`).
- **Slice 3:** Section CRUD (`projects.*`), mutable `Channel.icon`/`color`/`notes`, extended `AppCapability` domains (`channels`, `artifacts`, `issues`, `apps.kv`, host-mediated `voice`), Host-Action Bridge, and `.nessa-app` export/import.
