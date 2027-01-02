# Startup bundle

The desktop window should paint and list its chats from the least code that
can do it. Everything a person reaches only by opening something — Settings,
the Issues layout, Places › Devices, Decisions, a chat's Outputs, Changes and
Decisions views, Share, New project, the link pop-up, the Agents overview,
the chat details card, the vault dialog, approving a computer —
is a **lazy surface**: its code is a chunk of its own, fetched when it is
first drawn or when the window preloads it.

What startup imports from Settings is its providers and gateways, never its
views. A context, or words that startup also shows, therefore live beside the
provider (`settings-wiring.tsx`) or in a module of their own
(`linked-device-words.ts`), not in the file that draws the view.
A view is not exported from an `index.ts` that startup reads either; Settings
imports it from its own file (`EnterpriseTab`). Opening Settings on a tab hands
the asked tab on unread: `settings-surface.tsx` checks it against the catalogue
of settings, which loads with it.

A module named in a vertical's `index.ts` is startup code as soon as startup
imports anything from that `index.ts`, even when only a lazy surface uses it:
Rollup places a module in the startup chunk when a startup module can reach
it. So a view that only lazy code draws is not exported from the index. The
code that draws it imports it from its own file, or from a second entry such
as `src/vault/settings.ts` or `src/desktop/publish/artifact.ts`.

Code with no view waits for its first use as **lazy code**
(`src/desktop/lazy/lazy-code.ts`), which loads by the same rules as a surface
and is preloaded with them: a voice call's transports
(`src/desktop/voice/adapters/lazy-transports.ts`) and an MCP app's server and
conversation ports (`src/desktop/widgets/app/adapters/gateway/server-ports-code.ts`).
The app's view asks for its ports with its own code, so a failure of either is
the view's failure, with the same Try again. A voice call whose transport did
not load is refused with a sentence that says to reopen Nessa.
Live documents (`src/desktop/live-docs/adapters/window-live-docs.ts`) are asked for
as soon as the window is put together, because they send what a closed window left.
When they do not load, a document says that it can't be opened right now.

The question on a chat's message box (`panes/use-chat-ask.tsx`) is asked for as
soon as something waits for an answer. Until its code is there, the box keeps
what the person sends, so words never go out as a message beside a question that
is about to show. When the code did not load, they go out as a message.

A part of a chat that both the window and the panel draw is a **late part**
(`src/conversation/ui/late-part.tsx`): a drawing, and the weather, flight and
pull request cards (`fact-card.tsx`). It fails in its own place and can be tried
again there. The window preloads the cards with its surfaces.

Search (⌘K) stays in the startup code. It takes the keys that follow the
shortcut, and while its code loaded those keys would go to the composer.

The panel page (`index.html`) can also be the setup window.
`src/main.tsx` imports `src/composition/setup-window.tsx`, with the vault
provider and dialog, only for that window, before it renders. A failure to
load it is shown by the page's own error screen.

## What loads when

```mermaid
sequenceDiagram
    participant B as Browser or webview
    participant G as Gateway (web_app)
    participant W as Desktop window
    participant S as Lazy surface
    B->>G: GET /assets/desktop-*.js (Accept-Encoding br, gzip)
    G-->>B: desktop-*.js.br, Content-Encoding br, Vary accept-encoding, immutable
    B->>W: run the startup chunks, paint, list chats
    W->>W: 1.5 s after mount, preload every surface in turn
    W->>S: preload (request)
    S->>G: GET /assets/settings-surface-*.js
    G-->>S: precompressed chunk
    Note over S: ready, drawn in the same commit when opened
    W->>S: opened before its chunk arrived
    S-->>W: suspends behind a null fallback, then draws
```

## One load per surface

`src/desktop/lazy/surface-load.ts` owns whether a surface's code is loaded.
`lazy-code.ts` is its only caller, and `lazy-surface.tsx` draws what that
loads; nothing else asks the bundler for a surface's chunk.

| State   | request                    | resolved | rejected |
| ------- | -------------------------- | -------- | -------- |
| idle    | loading, start the load    | stays    | stays    |
| loading | stays (the load in flight) | ready    | failed   |
| ready   | stays                      | stays    | stays    |
| failed  | stays                      | stays    | stays    |

- A surface's code is asked for at most once per window, by the first draw or
  the first preload, whichever comes first.
- Ready and failed are final for the window. A failed surface is not asked
  for again in the same window: in Chromium a failed chunk can stay poisoned
  for the document, so a second import of the same address waits forever
  without a request (#2300), and a chunk that imports it statically is
  poisoned with it. Try again on a load failure reloads the
  window (`reloadWindow` in `src/host/window.ts`), which starts a fresh module
  cache; Try again on a surface that crashed while drawing draws it again in
  place.
- The window never preloads a lazy chunk's scripts with
  `<link rel="modulepreload">`: `build.modulePreload.resolveDependencies` in
  `vite.config.ts` (`preloadedWithLazyChunk` in
  `src/desktop/lazy/preload-dependencies.ts`) keeps only a lazy chunk's
  stylesheets, and the dynamic import fetches its scripts. WebKit keeps a
  failed module preload in its memory cache across reloads, so every later
  import of that address fails at once without a request
  ([WebKit bug 270357](https://bugs.webkit.org/show_bug.cgi?id=270357)) and
  Try again's fresh window could never load the surface. A failed import
  belongs to the page's module map, which a reload replaces. The page's own
  startup preloads stay.
- A lazy chunk's stylesheet is loaded with media that match nothing, and
  matches everything once it has arrived (`lateStyles` in
  `src/desktop/lazy/late-styles.ts` changes Vite's preload helper). While a
  matching stylesheet loads, WebKit reports a size of 0 for everything new on
  the page, so a chat opened in that moment was measured twice in one frame
  and the window logged a ResizeObserver loop. The plugin fails the build
  when Vite's helper no longer looks as it expects.
- A reload is a new page to the host: what the window holds only in memory
  (open panel tabs, a voice call, the host's browser views) ends with it,
  and the window comes back on its saved workspace. A load failure means the
  window's own gateway stopped serving its code, so the window is already
  unusable for that surface; a fresh page is the only way back.

The table is checked exhaustively: `surface-load.test.ts` walks every
sequence of eight events and asserts each rule above.
`lazy-surface.test.tsx` covers the React side: a preloaded surface draws in
the same commit with no fallback, a failure is said in the surface's own
place (`SurfaceBoundary`), a re-render or preload after a failure fetches
nothing, Try again on a load failure reloads the window, and Try again on a
crash draws again without a reload. The eval stories BROWTAB-002 and
MCPHOST-002 refuse a real chunk in Chromium and WebKit and check that Try
again's fresh window loads it.

## No flash, no shift

Every lazy surface's fallback is `null`, and each one is an overlay or a whole
layout, so waiting for its chunk shows nothing rather than a placeholder that
is then replaced. The window preloads every surface 1.5 s after it mounts, so
by the time a person opens one it is ready and draws synchronously. A surface
opened sooner appears when its chunk arrives — on the local gateway a few
milliseconds. Vite resolves a dynamic import only after the chunk's
stylesheet has loaded, so a surface never paints unstyled.

## A way out of a failed surface

`SurfaceBoundary` takes a required `place`. A surface that draws over the
window (Settings, Decisions, Share, New project, a chat's Outputs, Changes and
Decisions views, which are portalled focus views) is `place="overlay"` and
must pass its own `onClose`, and the `container` its dialog is drawn in when it
has one: its failure is drawn fixed over the whole window,
where the surface would have been, and Close or Escape closes it. It is not a
dialog itself, so closing it over an open dialog closes that dialog too. A surface
that fills a box the layout gave it (Places › Devices, the Issues layout) is
`place="inline"` and takes no close: its failure fills that box, the rest of
the window stays reachable, and Try again is offered. The boundary, not its
caller, decides where its failure is drawn, and the type ties a close to an
overlay, so a new surface cannot get either wrong.

## Only what this window runs on

A window runs on a gateway, on the in-memory sample, or on a seeded
in-memory workspace (`model/workspace-backend.ts`). Only the last two need the
sample's code, so `main.tsx` imports `sample-workspace.ts` or
`seeded-window.ts` dynamically, only for that backend, and composes the
window when it arrives (`startWindow`); a gateway window composes at once.
Not with a top-level `await`: an entry that awaits makes Rollup split its
startup code into many more chunks (13 files became 21), each one more
request before the first paint; `createDesktopDependencies` takes the sample's parts as `sample` and
refuses a window with no workspace, gateway or sample. The sample's modules
(`adapters/in-memory/`, `fixture/`) are exported from each vertical's
`sample.ts`, never from its `index.ts`: a barrel the window imports would keep
any of them with a top-level side effect in the startup chunk. The
architecture check (`scripts/architecture/sample-boundary.mjs`) refuses a
production module that imports sample code.

The product schema the client checks every answer against
(`packages/nessa-client/src/generated/product-shapes.ts`) is kept as each
definition's JSON text and parsed the first time that definition is read
(`protocol/product-shape.ts`), not all at once when the window starts. The
file itself, which also lists the codes a method may be refused with, is not
part of the startup, and neither are the rules each method's answer is held to
(`protocol/answer-rules.ts`), which load with it as `entrances/answers.ts`:
each connection attempt loads both while it looks up where
and as whom to connect, and opens its socket once the file is there
(`entrances/load-product-shapes.ts`), so an attempt whose load fails has no
socket to close. Reading one earlier throws. What a window asks before it has
connected, such as the longest page name, is in
`generated/early-shapes.ts`, from `shapesReadEarly` in
`scripts/product-protocol/answer-shapes.mjs`; a page an agent makes and
`@nessa/client/testing` read answers at once and import the whole file
(`protocol/product-shapes-at-once.ts`). A test that reads answers without
connecting imports that file too; the test setup does not, so that code which
reads an answer too early fails its tests.

The table holds only the definitions an answer or an event leads to, and the
few the client reads by name, which `namedByClient` in
`scripts/product-protocol/answer-shapes.mjs` lists. What a method takes is not
in it unless the client checks it before sending. Reading a definition that is
not in the table does not compile; add its name to that list.

## Compression and caching

The build's hashed assets never change under a name, so the gateway serves
them `public, max-age=31536000, immutable`. `scripts/desktop/precompress-web.mjs`
writes a brotli (quality 11) and a gzip copy beside each compressible asset of
1 KiB or more when the copy is smaller; the runtime's `web/` gets them in
`copyWebBundle`. The gateway (`crates/nessa-gateway/src/web_app`) answers an
asset in the first of brotli, gzip that the request's `Accept-Encoding`
allows and the bundle holds, with `Content-Encoding` and
`Vary: accept-encoding`; a copy is never served by its own name. The Tauri
build embeds `dist/` itself, so the copies are made only where a gateway
serves the window.

## Keeping it small

`pnpm bundle:check` (`scripts/bundle-budget.mjs`, run by `frontend:check` in
CI after the build) sums the gzip size of the scripts and stylesheets each
page loads before it runs — its module script, module preloads and
stylesheets — and counts those files, and fails when one passes
`scripts/bundle-budget.json`. New code
that is not needed for the first paint goes behind `lazySurface`; growth that
is meant raises the budget in the same pull request, with the reason.

`verification/desktop/scripts/startup-load.mjs` measures the result on a
seeded demo gateway: first contentful paint, first sidebar row, script bytes
and Chromium's script time, cold, on a local or an emulated remote network.
