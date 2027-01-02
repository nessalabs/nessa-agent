# Architecture

The map of this repository: what the pieces are, where a change goes, and what
must stay true. Read this before your first change. Update it in the same change
that invalidates it.

For extension and dependency rules, see [AGENTS.md](../AGENTS.md),
[coding standards](../CODING_STANDARDS.md), and
[codebase structure](codebase-structure.md).

For lifecycle diagrams and user flows, browse the [system state atlas](state/README.md).
Its component maps lead to scoped statecharts with source and regression links;
this document remains the owner of the implementation ownership map.

Every change must meet the [repository-wide organization gate](../CODING_STANDARDS.md#organization-across-the-repository).
Keep ownership maps, tests, and documentation aligned with the implementation;
this applies equally to host, shell, server, SDK, and supporting scripts.

## The problem

Nessa is two apps in one download. **Nessa** is a regular app with a Dock
icon, an app menu and the desktop window. **Nessa Panel** is the floating chat
panel: on macOS a menu bar extra (`LSUIElement`), a transparent surface summoned
from the tray or a global shortcut, with no Dock icon and no titlebar. On Linux
it is the same panel, reachable from the system tray when the desktop provides
one and from the taskbar otherwise. Both are built from the `nessa-app` crate:
`src/main.rs` runs it as Nessa and `src/bin/nessa-panel/main.rs` as the panel
(`src/roles.rs` says what each role starts). On macOS the panel ships inside
`Nessa.app/Contents/Library/LoginItems/Nessa Panel.app`
([run the menu-bar panel as its own app](state/services/host/startup/menu-bar-panel-app.md)).

The two hard parts are **the window** — placing, sizing, and re-fitting a
chromeless panel across displays without the page's contents jittering during a
resize, with a frost that can be turned off — and **the conversation surface**
— a turn list driven by authenticated gateway conversation commands and bounded
replacement views from the SDK Agent.

## Minimal desktop surface

The desktop window is Nessa's main app window (`pnpm app`). `tauri.conf.json`
declares it hidden, and `src-tauri/src/desktop_window.rs` opens it. A launch
after setup opens it; the panel's Open Nessa app, its tray's Open Nessa and a
click on the Dock icon open it again. Nessa is a regular app from launch to
quit (`Host::configure_app`). Closing the window hides it on macOS, where the
Dock opens it again; elsewhere closing it quits Nessa and leaves the panel
running (`desktop_window::on_close`). The two processes talk over one loopback
connection that the panel listens on and Nessa opens (`src-tauri/src/roles/`,
`src-tauri/src/app_link/`); launching the other's executable is only for
starting it. Each side's link coordinator is handed its launcher, link file
and network as ports (`app_link::LinkPorts`), built where the app is composed.
Each registers only its own commands.
On macOS an overlay titlebar retains the native traffic lights;
the workspace's full-width titlebar places the sidebar toggle beside them, without
a title label or divider. The host centres the native buttons 24px below the
window's top (`platform/macos/traffic_lights.rs`), on the same centre as the
titlebar's controls. It places them by their measured centre rather than a
fixed offset, so a macOS release that redraws the buttons keeps them on the
row. AppKit moves them back to its own spot on some changes without any
notice (a title change does), so it checks them each time the main run loop
is about to sleep and moves only a button that is off the row. `tauri.conf.json` sets no `trafficLightPosition`, so nothing else moves them.
The inset is macOS-only; browser and other hosts use ordinary header padding.
The surface uses the design system's dark theme. Back/forward controls are
disabled because the window keeps no navigation history yet.
On every page the window's top row moves the window and zooms it on a
double-click, except on a control ([its rules](../design/features/desktop/titlebar.md));
`src/desktop/adapters/titlebar.ts` is the one place that does it, with
desktop-scoped capabilities.

`desktop.html` mounts `src/desktop/main.tsx`, which builds the window's
dependencies (`dependencies.ts`) and store (`store.ts`) and renders
`ui/desktop-window.tsx`: the workspace (below) in the layout chosen in
Settings. A new session's pane
shows `ui/home.tsx`, its composer wired to that session through `Home`'s
props: a plain header heading one stack from the top of the workspace with the
greeting and composer, its height coming from the workspace's height alone, so
resizing sideways or sliding a sidebar never moves the greeting or composer.
Nessa ships no header art. A Customize control in the header's corner,
`ui/header-art.tsx`, puts in a picture the person chooses (GIFs
included, checked by `model/header-image.ts` (images only, up to 25 MB, a
typed refusal otherwise), remembered in the webview's IndexedDB by
`adapters/header-image.ts`, and faded into the window at its edges; the picture is
framed by a focal point and zoom, placed by `placeHeaderImage` so it always
covers the header, and adjusted in `ui/header-picture.tsx` by dragging,
scrolling or pinching, the arrow keys and + and −, or its toolbar's zoom
slider, Reset and Done, a new picture opening straight into it, and the
framing remembered in the webview's storage; the picture also lends the
window its colours: `model/image-palette.ts`, self-contained and free of the
DOM, clusters its pixels (read by `adapters/image-pixels.ts`) into five main
colours in OKLab and derives the three theme colours from them, the edge from
the colour both vivid and plentiful, the light from above in its hue, the
light from below from a second hue or an analogous one, neutral for a
colourless picture, all held within the built-in themes' ranges; the palette
shows in the Customize menu, and the theme tints the window, over the
light theme and fading in, unless "Tint app from picture" is turned off; the same picture shows as a quiet, still sliver at the top of each conversation pane — `HeaderSliver`, one decoded file shared by every reader in the window, a GIF moving only in the focused pane — unless Settings › Appearance › Header › "Show picture in conversations" is off), the greeting
by the hour (`model/greeting.ts`)
and the composer (`ui/composer.tsx`), which takes text but cannot send, and says so on its send button, until conversations
are wired in. It stands as one line, + then the text then the model then Send, and
takes two rows while the text, an attachment, or a narrow pane needs them.
`model/composer-layout.ts` holds the three layouts and the default, and
`ui/composer-fit.ts` measures the fit. The model is the design system's
ModelLevelPicker, from the chat gateway's catalog snapshot
grouped by provider (`model/composer-options.ts`): the starred models first, every
model behind All models, and under both a thinking slider with exactly the
effort levels the catalog lists for the model (ADR 302) and Fast where the
catalog records `fastMode`. The desktop follows
the agents with `agents.follow`, so it changes when an installed adapter advertises new choices.
What a composer holds is the workspace store's; `workspace/application/draft-keeper.ts`
keeps it on this device, in the webview's IndexedDB, and a restart brings it back
([kept drafts](state/services/desktop/workspace/composer-draft-keep.md)).
In the desktop app its microphone writes what the person says into the draft
(`src/dictation/` holds the attempt, one in a window, and the small boxes a person
can speak into, which the panel uses too; `src/desktop/dictation/` ties it to the workspace). The host recognizes speech on
the computer (`src-tauri/src/speech/`, with the engine in `vendor/tinyasr`), and
`src/capture/` keeps dictation and voice calls from holding the microphone
together ([dictation](state/services/desktop/chat/dictate-into-the-composer.md)).
Files, a voice call and the chat's access live in the + menu
(`ui/composer-more.tsx`). Choosing Full access raises a red shade under the
composer once (`ui/full-access-shade.ts`), which then fades away.
The menus are solid and hold
no state beyond the page yet. The composer has no rim and does not change when
focused, and its text area grows with what is typed up to 40% of the window. A draft that outgrows the card dissolves it into
a page (`model/page-mode.ts`, which holds the thresholds and their table): the
card's surface, shadow and corners go, the greeting stays as the page's
heading, the text sits on the window beneath it and scrolls, with a thin
translucent scrollbar kept for orientation and dragging, and the toolbar rests at the foot. It opens at seven
lines and closes at three, apart so a draft near one threshold does not flip
the layout, and the change is immediate, with no animation.
The workspace keeps navigation in the window's top row, with New session there
in a layout without a session list, and at the head of the session list in one
with it.
Chats have no tabs: each pane's one header (its name, menu and close) is that
row, and in the window's corner it starts after the navigation, so folding the
sidebar cannot put a pane's actions behind it. The chat surface, the sidebar and
each pane's header picture run up to the window's top edge, the picture behind
the window's controls too. Only what opens in a chat's right panel is a tab,
in the panel's own top row (`workspace/model/chat-panel.ts`).
Column titles clear that group, moving below only where they cannot fit. The side rail (Settings › Advanced › Experimental) is a compact 48px
column below that bar on every host, independent of the native traffic lights.
Its toggle is nessa's mark at the sidebar's foot: wherever the rail is offered,
Studio's square steps aside and the toggle stands in the footer's control-sized
mark slot, on its line just before "nessa Studio"; with the rail open beside the
sidebar it travels past the rail on the drawer's curve.
The toggle remains available with both side columns closed. The workspace sidebar
uses a soft gradient wash without a rounded card, rim or shadow. Its content clears the titlebar while the wash blends into the window's
background. A rail item's full view covers the underlying workspace up to the
window's top, including its cards and chat navigation controls. Each plugin
keeps one top sidebar toggle for its rail, alongside the persistent bottom toggle.
The workspace sidebar uses the window's theme lights for its frameless
gradient. Its content begins below the titlebar row, and folding it slides it
toward its edge on the drawer's curve (`--desktop-drawer`) while what stands
beside it follows.
Corner controls follow one geometry in `styles.css`: each sits the same
distance from its pane's top and side edges, and its corner radius is the pane's
radius minus that distance, so hover shapes are concentric with the pane. The
titlebar's height derives from it (48px), and the native traffic lights are
centred on the same row.
With the left sidebar collapsed, resting the pointer on the window's left
edge slides it in over the content, Dock-style, until the pointer has been away
for a moment; Esc dismisses it. It slides fully solid and never fades: opacity
on its container would switch off the glass's blur mid-transition. Docking the
sidebar (Cmd/Ctrl+B or the toggle) while it is revealed is a handoff: the
revealed copy, sized to the sidebar's own width, stays in place while the
docked sidebar opens beneath it, then goes without animating, so the sidebar
appears simply to stay while the content slides over. The rules are a pure state machine in
`model/edge-peek.ts`, with its state table and tests; `adapters/use-edge-peek.ts`
runs it against the clock. The panel's maximize control sits in the titlebar beside
the panel toggle, over the pane's corner; the panel's 200px minimum always
leaves room for both. Controls must live in the titlebar, not in the panes
beneath it: the titlebar spans the top row and takes every pointer event there.
Maximizing the right panel makes it the window rather than a floating card: no
inset, rim, or corners, and the history arrows step aside; Esc restores it
wherever focus is. The resize glow runs only along the straight part of a
pane's rim, stopping where its corners curve. The ambient light, resize glow,
focus halo, and text selection take their colours from a light theme:
`model/theme.ts` lists the themes (Graphite, the neutral default; Ocean; Ember;
Dusk), and each is three custom properties under its `[data-desktop-theme]`
block in `styles.css`. Settings does not offer them: the window wears
`defaultDesktopTheme`.
A fine grain over the light keeps its falloff from banding.
Inline sidebars explicitly use z-index 0 at all widths so the design system
mobile sidebar stacking level cannot cover the fixed header controls.

Settings (`settings/`, a prototype) opens over the whole window from "nessa
Studio" in the sidebar footer or Cmd/Ctrl+,, and Esc does not close it. A short
glass sidebar lists categories — General, Appearance, Workspace, Models,
Connections, Privacy and permissions, Advanced, About — and each category's page
has a strip of tabs under its title, but for a category whose one tab bears its
own name, as About's does (`showsTabs`; arrow keys, Home and End move between
tabs; the tab last shown in each category is remembered while Settings is
open). Advanced's one tab, Experimental, is the home of previews of features
not settled yet, and says so while none is on offer. Every category,
tab and setting, with its name, description and search keywords, is typed data in
its category's own file under `settings/model/pages/`.
`settings/model/settings-catalogue.ts` puts those files in order and owns search;
`settings/ui/settings-tabs.tsx` maps each category to its page component, each in a
file of its own, and `settings/ui/` renders the rest generically: a match jumps
to its category and tab and briefly lights the row. The sidebar toggle sits
where the app's does and Cmd/Ctrl+B toggles it; with it hidden, a Close
Settings button at the bar's right returns to the app, as "nessa Agent" at the
sidebar's foot does. Light or dark, tint and layout are real; the other settings are local
state that shows their shape, and actions not wired up are shown disabled.

The window's menus are `ui/menu/`: nessa_ui's dropdown and context menus
behind one set of parts, drawn as macOS draws its own — compact 22px rows on
the shared glass (`--desktop-material-*` in `styles.css`), a soft rounded
highlight in the theme's light, a check column only where something can be
checked, and a chosen item that blinks once as its menu fades. The content
says which kind of menu it is, so a list of `Menu*` items is written once and
shown in either. The look selects any Radix menu that wears
`.desktop-popover`, so menus still built from nessa_ui's parts directly match.
Menus portal outside every surface, so the window also carries the
theme on the document root (`useThemeOnDocument`). Right-clicks the window's
menus do not take open nothing: `adapters/use-webview-menu.ts` keeps the
webview's own menu to editable and selected text, and a development build
keeps it on ⌥-right-click for Inspect Element.

The window's icons are semantic roles resolved through a provider
(`ui/icons/`): `DesktopIconProvider`, `useDesktopIcon` and `<DesktopIcon
name=… />` mirror the planned `NessaIconProvider` contract in nessa_ui's
design-system contract, with its resolution order (the component's own icon,
the nearest provider, its parents, the built-in family) and nested partial
overrides, and are to be replaced by it once nessa_ui ships it. A family owns
artwork and stroke; the consumer owns size, colour and accessibility. Two
families draw every role: Nessa's own 20-unit drawings (the built-in default)
and Lucide. Settings does not offer the choice: `main.tsx` mounts the root
`DesktopIconFamilyProvider`, which draws `defaultIconFamily` unless it is given
another `family`. The home header's
Customize control and picture toolbar draw through it too. The access marks come
from nessa_ui's ComposerAccessModeIcon. Light or dark, workspace layout, tint, motion and the
window's on-or-off preferences are each a `storedPreference`
(`adapters/stored-preference.ts`): remembered in the webview's storage,
applied at once to every reader in the window, falling back when storage
refuses. Brand marks (agents, providers) are not icon roles.

The workspace (`src/desktop/workspace/`,
[ADR 238](adr/done/238-desktop-workspace-frontend.md)) is the window's chat
and what it is about: its index — sections hold channels, channels hold
sessions — and sessions open in chat panes that split, stack, move and close.
Two layouts, chosen in Settings › Workspace › Layout
(`adapters/workspace-layout-preference.ts`),
arrange the same parts. *Three columns* (`ui/layouts/three-columns.tsx`) is a
sidebar of channels under the Agents overview's entry, the chosen channel's
session list (its pinned sessions first, then grouped Needs you, Running,
Earlier; searchable; ⌥⌘S folds it — a waiting row is a plain row, and what
it asks is answered in its chat),
and the panes. *Sessions in sidebar* (`ui/layouts/sessions-in-sidebar.tsx`)
is one sidebar — search, the Agents overview's entry, then channels — where a
channel discloses its newest sessions inline, with a quick switcher (⌘K; ⌘\ to open one beside). Both fold their side columns
for room when the window grows too narrow for the panes, and bring them back
when it widens (`model/window-fit.ts`, `src/desktop/model/side-column.ts`).
The two layouts differ only in how the sidebar region is composed; the
workspace shell (`ui/layouts/workspace-shell.tsx`) coordinates everything else
through `use-workspace-window.ts`, and `workspace-layout.tsx` renders it,
the quick switcher included. Back and forward beside the sidebar button walk the
places the window had in front (`model/window-trail.ts`, held by
`use-window-trail.ts`; each region names its places in
`adapters/store/window-places.ts`). Titlebar content starts at the one safe area,
`--desktop-titlebar-safe-start` (the host's window controls and our cluster);
no control or text draws under the window's controls, though a pane's header
picture runs behind them to the window's edge. A column's title sits inline in
the titlebar row, after the controls, where it fits, and on its own row below
where it does not (`src/desktop/ui/column-header.tsx`, the same head for the
session list, the sidebar and Settings' page). ResizeObserver reports update
its width measurements only. One animation-frame callback applies the latest
placement before the next paint, so moving the title cannot resize neighboring
panes within that observer broadcast (#693). The overview's width observer also
commits its arrangement in an animation frame, avoiding a synchronous React
flush that could mount pending neighboring observers during delivery.

The **Agents overview** (`ui/overview/`, ⇧⌘A or "Agents" at the top of the
sidebar, in both layouts, with nothing to turn on) takes the
content region while open, as a layer over the session list and the panes,
which stay laid out beneath it — so a pane command asked meanwhile measures
the room they really have, and first goes back to them. It lists what waits
on the person, what is working and what finished unseen, filtered by
Ongoing/All and a span of time (`model/overview/`), with a peek at the chosen
session: its live activity, this turn's steps, the last thing said, and a
reply pill. Its open state, selection and filter are slice state, so an agent
can drive it (`showContent`, `selectInOverview`, `filterOverview`); the
filter is kept between launches by composition (`RememberedFilter`). An
approval it shows is on screen: answered by the same `approve`/`deny` as a
pane's card (`onScreen`, one rule), and the conversations it shows are read
and kept like a pane's, bounded (`retention.overviewConversations`); a peek is
not reading the session, which stays unread.


Each chat's right panel is owned by `workspace/application/workspace-state.ts`
(`panels`, by session): `model/chat-panel.ts` holds its tabs and the one in
front, and `application/usecases/chat-panel.ts` opens, shows and closes them.
Opening a widget in the panel brings its chat to the front first — its pane
focused, or shown in the focused pane — and asks the window to show the panel
(`panelAsked`); the panel beside the panes always shows the focused chat's.
A chat's panel goes with the chat.


- `model/` is pure: the index's types (`workspace-index.ts`); how a
  window fits the side columns (`window-fit.ts`); why the source refused
  (`failure.ts`); what is kept of what no pane shows (`retention.ts`); a session's conversation, its messages and steps
  (`transcript.ts`), including the widget part a plugin draws in a message and
  `toolWidget`, the rule that gives a tool call with a declared UI one — nothing
  draws it yet; a widget by reference (`widget-ref.ts`, until the widgets
  vertical of ADR 326 owns it); the revision rule every replacement follows
  (`revision.ts`); session grouping, search and time labels; and the new
  session's lifecycle, a draft never listed and kept while a pane shows it or
  something is typed in it,
  and a session the source never began going back to it when its last
  refused message is discarded.
- `application/` owns the `WorkspaceSource` port (`ports.ts`: index,
  transcript, one stream of replacement updates, send, approve, deny, pin,
  archive, mark read, with typed `WorkspaceSourceError` reasons; the stream may
  lose updates, a read of the index is the resync, and the source asks for one
  with a `resync` on its stream when it reconnects or finds a gap) and the pure
  use cases (`usecases/`) over the workspace's state. Every replacement carries
  the source's revision, and the newer one wins in whatever order the stream
  and the reads deliver them (`model/revision.ts`). A message the person
  sends waits in an outbox, shown after the source's conversation, until that
  conversation includes it, so no replacement can lose it; an answer to an
  approval and a model chosen for the next turn wait beside the source's data
  the same way. Pin and archive show when the source's update says so. An
  answer, a pin, an archive and a message carry who asked — the person or an
  agent; the in-memory source records the first three and what became of
  each, and a message when it lets a waiting approval go, while the
  gateway's source records nothing itself — what it sends the gateway
  records as this window's authenticated caller, unable to tell the person
  from an agent, and what it refuses without sending is on no record; each
  command returns its
  outcome to its caller. Every
  call to the source settles; an adapter rejects on a timeout of its own.
- `adapters/store/` is the Redux slice, which only names actions over those use
  cases; `commands.ts`, the one list of commands a person or an agent
  dispatches (plain actions, and thunks where an id, the time or the source is
  needed, implemented by `index-commands.ts`, `pane-commands.ts`, and
  `session-commands.ts`); `effects.ts`, listener effects that read the conversation of a
  session on screen — in a pane or the open overview — and mark one a pane
  shows read, whoever caused the change — a refused read waits for the pane's
  Try again rather than being retried on every update, and is forgotten once
  nothing shows the session, and a read of the index again reads every
  conversation on screen again, setting aside a read asked before it; `hooks.ts`,
  the typed hooks; and `selectors.ts`, narrow per pane and per row. `adapters/gateway/` is the
  port over the gateway's conversations: one-second summary polling and independent
  250 ms active transcript polling, with serialized reads per conversation, with revisions it mints and the views read into the
  workspace's types (`gateway-views.ts`). `adapters/in-memory/` is the
  only home of the sample index and the scripted, streamed replies,
  on timers it owns and cancels. `adapters/store/split-panes-source.ts` is
  the workspace as the split panes' source (below). `adapters/dom/` holds what
  belongs to the page: what the workspace adds to a drag — a session's card,
  the side columns that are never targets (`split-panes-drag.ts`) — keys,
  focus following the focused pane and owning its queued settlement for the mounted
  subscription (`focus.ts`, [frame lifetime](design/ui-workspace-load.md#focus-frame-lifetime-730)), the page's measure of the
  panes' room (`measure.ts`, injected into the commands), the arrival of a
  first message. `src/clock/` owns the shared published clock ticks used by
  conversation and workspace readers. `src/contrast/` owns the contrast of a color
  with black and white, for the browser's toolbar and the station sign on the card.
  `adapters/storage/` keeps the Agents overview's
  filter between launches (`remembered-filter.ts`).
- `ui/` holds each component once — source list (two variants of one
  component), session list, pane grid, pane, pane header, transcript, message,
  tool steps, approval card, quick switcher, empty states, the Agents
  overview, the words for each failure (`failure-copy.ts`) — and
  `layouts/` that only arrange them.

The panes themselves are **split panes** (`src/desktop/split-panes/`,
[ADR 253](adr/done/253-split-panes-component.md)), a module any desktop
surface can wrap; the workspace does. Its `model/` is pure: the pane layout
(`pane-layout.ts`), columns of stacked panes with one focused, each showing an
item the host gives meaning to (the workspace's, a session), whose operations
split, move, swap, nudge, close and even out, capped at four panes and three
columns, an item never shown twice; its pixel rules (`pane-sizing.ts`):
placements as fractions, the box those fractions draw (`paneBox`), the one fit rule every change of layout and every
resize is held to (each pane at least 300 by 220 pixels, taking the host's
spare room where that is what fits it), and edge drags held to it; the frame a pane insert, a scene's first text layout, and a drop's commit each take is [pane frame budget](design/pane-frame-budget.md); where a
drag aims and what a drop does (`drop.ts`); what a press becomes, event by
event (`drag.ts`). A host supplies one `SplitPanesSource`
(`application/ports.ts`) that reads its layout, says when it changes — at
once, so a drag ends the moment anything under it moves — and carries out a
drop, a resize, an equalize or a fit through its own commands, so its rules
(the workspace folds its sidebar for room) keep one owner. `adapters/dom/`
holds FLIP motion (`flip.tsx`, which measures in React's commit phase, so any
dispatch animates), drag and drop carried by the pointer with a live preview
(`drag.ts`, `useSplitPanesDrag`, with what only the host knows given as
options), Tab order, and the names a host may see of the page (`marks.ts`:
`marks`, `classes`, `gridOf`); `ui/` the grid (`SplitPanes`, which hands
each pane a `frame` to spread on the host's own root, and places the
desktop's `ResizeEdge` between panes, the same edge the side columns use)
and its stylesheet. It imports no host.

A pane subscribes to its own session and a row to its own summary, so a
streamed word renders one transcript (`ui/panes/pane-isolation.test.tsx`).
Layout changes land at once and play back with FLIP, by transform only,
except a side column's: the row beside it is laid out at its moving edge; while
panes fly, their blur and deep shadows pause. A new pane fills in the frame
after its shell. Less motion — Settings › Appearance › Motion, or the
system's setting — skips every flight (`data-motion` on the root).

The **right panel** (`ui/chrome/right-panel.tsx`) is a column beside the
panes in both layouts. Its toggle and expand button stand at the titlebar's
end; ⌥⌘B shows and hides it. Its edge resizes it between 260px and 560px,
never more than a third of the window, and dragging the edge past its minimum
folds it. Whether it is open and its width are remembered in the webview's
storage (`model/right-panel.ts`); the side columns are fitted to the room left
beside it, as beside the side rail. Expand covers the workspace, which stays
laid out and inert beneath, until Escape or Restore; expanded is not
remembered. It folds and unfolds on the drawer's curve, instantly with less
motion. Until something opens in it, it says "Nothing open"
([state chart](state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md)).

The workspace layouts read the desktop store, a projection of one
`WorkspaceSource`. Where that source comes from is
`model/workspace-backend.ts`: the gateway's conversations
(`adapters/gateway/`, #248) when the window is given a way to connect, a
seeded in-memory workspace when a browser query names one, and the sample
otherwise. The desktop app's own window
connects to the local gateway under the panel's surface credential (#419):
the host serves it the endpoint and the credential over IPC once the gateway
the host started at launch is ready, holding the read while that startup is
still running (up to `DESKTOP_STARTUP_WAIT`) and refusing it when startup
failed or ran past the hold — it reads the gateway, never starts one (`GatewayReader`, `adapters/host-gateway.ts`) — and
after a failed connect it waits five poll rounds before it tries again, unless
a person asks. A
browser preview opened with `?gateway` connects over the session its origin
signed in to. A browser page without `?gateway` shows the sample — which is
what the verification fixtures open — unless its query names a seeded run.
A window that cannot read the gateway says why
(signed out, or no answer) rather than showing anything in its place. The
pane arrangement is not kept between launches (the chosen
layout is, as a stored preference).
Its stylesheet is separate from floating-panel styles. Vite builds both HTML
entries, and `pnpm app` runs both windows. For native layout previews,
`VITE_NESSA_SAMPLE_WORKSPACE=1 pnpm app` explicitly selects the browser sample
through the environment adapter; packaged builds and non-dev/ci stages reject it.

Browser-only preview: `pnpm desktop:dev`, then open
`http://127.0.0.1:1438/desktop.html`. The strict dedicated port fails if occupied;
it never terminates another worktree's server. `pnpm app:build` packages the
window with the panel. The native minimum width is 800px. In a browser the workspace's content is the
sample unless the page is opened with `?gateway` or names a seeded run (above), and layout persistence is not
implemented. Restart `pnpm app` after changing the Tauri
overlay configuration: the CLI watcher can retain the previous merged config.

This follows Tauri's [window customization guide](https://v2.tauri.app/learn/window-customization/)
and [window configuration reference](https://v2.tauri.app/reference/config/#trafficlightposition).
Overlay keeps `decorations: true` for real native controls and requires an HTML
drag region; its geometry is not the same as a normal titlebar. macOS is the
validated native target. Windows/Linux retain their native decorated titlebars;
a fully custom titlebar on those platforms is outside this minimal surface.

## Code map

**Rust host** (`src-tauri/src/`) — everything that is the operating system's
opinion rather than the product's.

| File | Owns |
| --- | --- |
| `main.rs` | The entry point. Assembles `HostDependencies` in `setup`, wires the tray, shortcut, and window, and hands the bundle on. It never mentions macOS or Linux: OS behaviour is injected through `platform::current()`. |
| `launch.rs` | The desktop executable's empty command-line contract. It refuses the first supplied argument before Tauri or a platform window host is initialized. |
| `startup.rs`, `startup/install.rs`, `platform/macos/install.rs` | The first native surface and the Mac install offer. Startup admits the main panel's revision-bound Move request and owns observation, controlled exit, and receipt settlement. Host composition supplies the copier and receipt store; the macOS adapter retains the read-only bundle and publishes without replacing an item. |
| `composition.rs` | The composition root: the one place the host's outside things are constructed — settings, shortcuts, the surface credential, the agent credential writer and audit, the independent `CredentialSaveTargets` authority derived from the durable namespace, the gateway, the release source — and the bundle every command and menu is given. Before correlation allocation, intent audit, or keychain effect, the save use case compares every field of the writer's claimed target with that canonical authority. Nothing below composition reaches back for a dependency. |
| `updater.rs` | Whether a newer Nessa is published and installing it. `ReleaseSource`, `CheckOutcome`, `Installer` and `Restarter` are its ports; the decisions are pure and tested, and the module header states which adapters are not. |
| `attachments/` | Choosing files to attach, and reading the ones that turn out to be images. Four ports, because they are four different outside things: `FilePicker` is the OS dialog, `ChosenFiles` is the filesystem (a chosen file's kind, length and bytes, which fail the same ways at the same moment), `AttachmentTickets` is the desk that mints and spends the one-shot tickets — the operating system's randomness and clock, and the port that carries the rule that a page cannot name a path — and `ContentTypes` is the platform's type database — Launch Services on macOS, shared-mime-info on Linux, nothing elsewhere — so a `.ico` or `.svgz` is recognised as an image without this app keeping a list of formats. That answer goes where a dropped file's `type` goes, which is what keeps one file from taking two routes. Anything that is not a regular file is refused before it is opened, and both the look and the read have deadlines on their own threads, so a FIFO or a stalled mount cannot wedge the panel. A read is authorised by a one-shot ticket the picker minted, never by a path the page names. The page calls `choose_attachment_files` and `read_attachment_bytes`; the host calls the dialog plugin, so `capabilities/` grants the webview nothing. |
| `surface_credential.rs` | The bundled panel's token: where it lives for a stage, and `CredentialRefusal` for why there is not one. Only the panel, setup and the desktop window may ask (`GatewayReader`); the desktop window only once the gateway is ready. |
| `local_data.rs` | The stage-scoped data root this process reads, mirroring the server's own path rules, and which gateway home (data root and instance) the app uses: the run's in a development build, the settings file's in a packaged one ([gateway home](../design/features/host/gateway-home.md)). |
| `stage_port.rs` | The loopback port the gateway registers for a stage, from `protocol/defaults/gateway-ports.json`. macOS-only, like the registration that reads it. |
| `gateway/domain/`, `gateway/application/`, `gateway/infrastructure/` | One retryable background-service startup owner and its native launchd and systemd-user adapters, injected from `main.rs`. The application publishes revisioned starting, ready, and failed snapshots to bundled surfaces; independent credential loads from a bundled surface reconcile the complete service again while concurrent callers share one attempt, and the desktop window's loads only read a `ready` startup (`GatewayReader`, #419). Domain evidence validates each request cause and initiator, attempt correlation, target, before/after incarnation, and the ordered lifecycle journal from intent through plans, native systemd job attempts, command results, observations, and outcome. One acquisition transaction retains rollback authority across private-root creation, journal-child creation, and retained-directory open. One stage-locked journal session validates live and restored records and acknowledges delivery only after retained-directory synchronization, binding and file-identity checks, and strict read-back. Recovery settles an unfinished attempt without replaying its commands: the journal lists the steps still to settle, and each native adapter records fresh state, adopts only an exact planned target, and closes anything else as failed, keeping unresolved a namespace it does not own or an effect it cannot recognise, and, until a later attempt, one whose launchd state or journal delivery is unavailable. Automatic quit uses the same journal and one absolute deadline with application-owned proof-to-dispatch and outcome-start transitions before every terminal audit attempt. Linux binds the claim to a held pidfd immediately before signaling. The outcome owner catches adapter panic and reports the first delivery failure, retry denial or second failure, and settled physical result as one error. Physical service results and audit delivery remain separate facts. Each adapter verifies the running runtime fingerprint and owns acknowledged update replacement; gateway lifetime remains independent of the desktop. The domain also holds `SearchPath`, the validated `PATH` value; `LoginShellPath` is the port behind which the account's own login shell is read once per host process for the path the agent will be given. |
| `links.rs` | Where a clicked link goes. A pure `decide` allows the app's own origins (`tauri://localhost`, `http://tauri.localhost`, and the dev server in a `tauri dev` build alone), hands `http`, `https` and `mailto` to the OS, and refuses everything else — the panel has no address bar to come back from, and its webview is the one the host's commands are granted to. Applied by a Tauri plugin, because the panel window is declared in `tauri.conf.json`. The module header lists which ways out of a page the navigation policy does not see. Beside the app's origins it allows the frame an MCP App is drawn in — the sandbox proxy's scheme and its `about:srcdoc` — and says what that route opens. |
| `app_sandbox.rs` | The MCP Apps sandbox proxy (ADR 344, #349) on the `nessa-sandbox` scheme (`http://nessa-sandbox.localhost` on Windows): an origin that is never the window's, serving `GET /proxy.html` and nothing else. The window's CSP names it in `frame-src`; `links.rs` lets it load in a frame. |
| `host.rs` | The host/shell seam: event names and the `PanelSize` payload. The frontend lists the same names in `src/host/window.ts`; a test fails if they drift. |
| `panel.rs` | The panel frame: opening size, lower-right placement, show/hide. The tray and the shortcut request a toggle; they do not fit the frame. |
| `desktop_window.rs` | The desktop window, Nessa's main app window: opens it (at launch after setup, from the panel, from the Dock) and decides what closing it does (`on_close`). |
| `roles.rs` | What Nessa and Nessa Panel each start, and how each handles a message from the other. |
| `app_link/` | The messages on the connection between the two apps, the hello that checks the panel build, where each finds the other's executable, the ports its coordinators are handed, the socket and link-file adapters, and the process adapter that launches the other app. |
| `tray.rs` | The menu bar extra (macOS) or StatusNotifierItem (Linux): Open Nessa (the desktop window), Show Panel, and the surface-toggle request. Creating it is survivable: a desktop with no tray still launches. |
| `shortcut.rs` | Registers the global `panel.summon` accelerator from the shortcuts cache. |
| `shortcuts.rs` | Stage-scoped `shortcuts.json` cache: seed from bundled protocol defaults. |
| `settings.rs`, `settings/storage.rs` | The on-disk settings shape (panel geometry) and its defaults, over a `Storage` port that `shortcuts.rs` reads through too. Summon is not here — see `shortcuts.rs`. |
| `platform/` | The OS host. `Host` is the contract — window shaping, and `open_externally` for a link leaving the app; `current()` injects one implementation for the compiled target. Commands `set_frosted` and `panel_size` live here too. |
| `platform/macos/` | Regular activation for Nessa, Accessory for Nessa Panel, `/usr/bin/open` for links, `NSVisualEffectView` frost, WKWebView pin, AppKit live-resize notifications. The panel stays open when focus moves to another app and joins all desktop Spaces, with fullscreen auxiliary behavior enabled. |
| `platform/linux/` | WebKit DMA-BUF prep, `xdg-open` for links, GtkFixed pin, CSS frost (no-op natively), allocate-based live resize, shown on the taskbar at launch. |
| `platform/other/` | Webview fills the window; size events only. |

**Launch** ([justfile](../justfile)) — `just server` / `just dev` (= `just start`: gateway, then the app) / `just app` (window alone) / `just web` / `just release [stage]` / `just release [stage] fast`. The desktop launch tooling resolves one stage for Vite and the host, and packaged frontend assets record that stage for the Rust build to verify before embedding them. Bundle names and Linux WebKit/GTK checks live in the justfile, not a second host layer. Windows recipes are written, not yet run on a Windows box.

**React shell** (`src/`) — everything that is on screen.

| Path | Owns |
| --- | --- |
| `main.tsx`, `store.ts` | Composition root. Mounts the panel, the session lifecycle, and product projections. |
| `clock/` | Shared UI clock publication (`ui/provider.tsx`). Each injected provider and label interval has one stable published revision and subscriber-owned timer lifecycle; conversation and workspace own the labels that consume it. |
| `conversation/` | The conversation vertical. See the table below. |
| `session/` | Authenticated wire session to `nessa-server` via `@nessa/client`, including verified local endpoint discovery, health, and reconnect lifecycle. |
| `panel/` | The floating-window chrome. See the table below. |
| `host/` | Injected host features and the window seam (`window.ts`). |

**Conversation vertical** (`src/conversation/`) — one feature, independently testable.

| Path | Owns |
| --- | --- |
| `model/` | Shared language: `Conversation`, `Turn`, `ConversationTabs` (`conversations` + `activeId`), and `CommandFailure` — why a conversation command did not do what was asked, in the panel's words rather than the gateway's. Discriminated turns and phases. `conversationHistoryEmpty` in `types.ts` owns the explicit complete-empty history decision consumed by saved-tab selection and automatic close; display absence alone is insufficient. No id mill, and no client SDK: the model states product rules in its own terms, and `adapters/gateway/` is where they meet the wire's. |
| `application/local-tabs.ts` | UI-session store shape: the shared tabs plus local id counters. UI-local turn and placement counters (`nextPlacementId`); restoration preserves the placement counter while allocating fresh tab identities. Durable conversation and submission UUIDs remain separate identities. |
| `application/usecases/` | One file per command. Local drafts and tabs, send/steer/queue, stop, permission replies, and replacement-view application. |
| `application/ports.ts` | `ConversationGateway` for local draft and tab operations; `ConversationEffects` for what the panel may ask the product to do, including staging an image's bytes and listing, archiving and deleting conversations; the typed `AttachmentStagingError`, `SubmissionRefusedError` (a message the gateway did not take, so the draft comes back), and `ControlFailedError` (a control it answered with a reason, a `ControlOutcome`, or both — the reason may be absent while the outcome is certain). |
| `adapters/gateway/local.ts` | In-process draft/tab projection. Remote effects live in `adapters/gateway/effects.ts` and use the shared authenticated client; staging is begin, then upload of the original bytes only when a ticket was issued; it answers with the reference the gateway stored, and maps the client's failure codes to the panel's typed reasons. |
| `adapters/store/` | Redux projection and command thunks. Thunks invoke injected effects; reducers apply local UI state and returned views. `history.ts` owns the Messages list's paired active/archived catalogue follow, publication identity and cleanup ([ordering table](design/record-subscriptions.md#panel-messages-list--issue-722)), and archive and delete: the rows with an action out, the conversations known deleted, what the latest action said, and the one archive that can be undone — the table in ADR 182, "In the panel". |
| `application/queries/roster.ts` | The Messages list's rows: the gateway's list joined to the tabs this window holds, and the search over them. |
| `ui/` | Transcript, thinking pill, `useConversation`, and `conversation-list.tsx`, the Messages list with each row's archive and delete. Paints and dispatches. `message-images.tsx` paints a sent turn's images: the local preview when this window has one, a labelled placeholder when only a reference is known. |
| `model/attachments.ts` | Immutable `AttachmentResource` values identify original bytes and preview metadata; independently issued placements own each draft admission and upload state (a stored file carries the gateway's whole returned reference), reference-only image parts, the preview budgets, and the message rules counted over stored references (10 images, 10 MiB together). No per-image byte or pixel limit lives here: that is the gateway's, per model. `messageImages` decides which parts of a message go as image references, or the one reason none can, and `messageFiles` the paths it points the agent at. Which of the two a file takes is `linkedFile`: an image is carried, and anything else the host named a path for is pointed at. A file with neither — a browser gave the bytes and nothing could say where they came from — cannot be sent, and the byte budgets are counted over held bytes alone, so a video attached by path is bound only by how many files a draft shows. `declaredMediaType` names a file the browser gave no type (camera RAW, some HEIC) by its extension, and `previewableImage` says which images a webview can paint. |
| `application/usecases/attachments.ts` | Attach to the originating conversation, remove individual draft files, and own every step of a draft file's upload state; a result for a removed file changes nothing. |
| `application/queries/attachment-resources.ts` | One resource-usage classification across drafts and turns. Needed references take precedence over preview-only references to the same resource. |
| `application/usecases/release-uploads.ts` | Forget a draft's stored images once the gateway conversation that held them has been closed, and evict preview-only resources across all stored references at the preview bound. |
| `application/usecases/upload-failure.ts` | Why an upload failed, in words, and whether a retry could end differently. One owner for both, so the tile and the composer's notice cannot drift apart; exported through the barrel for the panel. |
| `application/usecases/send-draft.ts` | Every local reason a draft is declined, as a pure `declineReason` the store shows and rejects in one place; what a refusal says; and how a submission's outcome lands on its turn. |
| `application/usecases/control-failure.ts` | What a failed conversation control says. The client has one constant for every control — "did not return a trustworthy acknowledgement" — so this speaks wherever that would be false and stays silent wherever it is still true. Which of the three sentences is shown is decided by the `ControlOutcome` (refused, applied, unknown), never by the reason, which only shapes it; a review the gateway left pending is refused under codes this build has no word for. |
| `testing.ts` | What another context's tests may import instead of reaching into `adapters/` or mocking the barrel with a copy of a rule. No component, and not for product code. `src/session/testing.ts` is the session's. |
| `model/identity.ts` | The agent's name, seed, and hue wheel. |

**Session vertical** (`src/session/`) — WebSocket control-plane connection.

| Path | Owns |
| --- | --- |
| `model/` | `SessionPhase`, status copy for the empty state. |
| `adapters/client/` | `connectDevSession` (injected native endpoint and credential loading, authenticated session, health; closes on probe failure) + injected session handle (live client outside Redux). |
| `adapters/store/` | Redux projection of connection status (`hello` / `health` only). |
| `adapters/lifecycle/` | React lifetime plus `supervisor.ts`: fresh connections after typed transient startup failures or exhausted SDK retries, capped backoff, stale callback disposal, explicit retry for terminal errors. No message replay. |
| `ui/use-session.ts` | Hook the panel reads for status. |

Chat adapters receive the composition-owned session handle; they do not open another socket or put the client in Redux. The panel uses `AgentNotification` above the pill for connection recovery and explicit admission retry. Transport recovery only refreshes the conversation; uncertain message receipts retain their submission identities.

**Panel vertical** (`src/panel/`) — the floating window, not the product.

| Path | Owns |
| --- | --- |
| `model/` | `Surface` — frosted or clear. |
| `adapters/` | Host subscriptions: colour scheme, edge reveal, panel frame, frost, remembered surface, compositor flush, config-driven tab shortcuts. |
| `ui/app.tsx` | The chrome: stage, glow, resize handle, tab strip, composer. Renders; no effects. |
| `application/messages-tab.ts`, `ui/use-messages-tab.ts`, `ui/messages-tab.tsx`, `ui/messages-icon.tsx` | The Messages tab: where it sits in the strip, how it opens, is left and closes, and the list it shows, which is the conversation vertical's. |
| `adapters/attachment-resources.ts`, `adapters/dropped-image.ts`, `adapters/dropped-text.ts` | Object-URL and original-byte resources keyed by immutable resource values, consuming the application's published needed/preview classification; remote image reads and external drop representations. `addChosen` is the other way in: a file the host's picker named by path, which this window holds nothing of and which spends none of the budget. |
| `application/upload-image.ts` | The order of one upload — hash the original, then stage it, checking after the wait that the tile is still there — and which waiting images start next (three in flight per window). No image processing, which is the gateway's. |
| `application/attachment-notice.ts`, `ui/attachment-notices.tsx` | Everything the composer says about attachments. One typed refusal per way the panel turns something away, and two subjects that are never ranked against each other: what the draft is holding, and what was just turned away. Both render when both are true, the refusal nearest the composer; one action at most, being the uploads worth retrying or the file picker where choosing again could end differently. The words for a failed upload are the conversation's. Rendered through `AgentNotification`, like every other notice in this pane; no notice is red text beside the composer, and the reading status is a live region mounted before there is anything to read. |
| `ui/attachment-drop-zone.tsx` | The drop zone's bounds and both halves of a drop: what passed, and one refusal naming the rule that refused the rest. A component rather than props on the chrome, so the wiring the report's oversized file travels through is exercised by a test. |
| `adapters/sha256.ts` | The SHA-256 that identifies an upload to the gateway. It reads Web Crypto, so composition injects it and tests substitute their own. |
| `ui/use-attachment-uploads.ts`, `ui/attachment-tile.tsx` | Start an upload for every draft image that has not had one; paint a tile's upload state with its retry. |
| `adapters/use-drop-navigation-guard.ts` | Prevent dropped URLs from navigating the webview. |
| `application/link-notice.ts`, `adapters/use-link-notice.ts` | The sentence for a link the host did not open, and the subscription that carries it. The decision is the host's, in `src-tauri/src/links.rs`; this is what the person reads when a click went nowhere. |
| `ui/use-file-attachments.ts` | Remote pending previews, originating conversation, viewer state, and the last refusal — a typed reason, never a sentence, kept with the conversation it was said to. It is put down by the things that answer it, named as calls rather than worked out from the draft afterwards: files actually attached, a file removed, and `useComposer` reporting a draft that has gone. Local files use synchronous object URLs. Uploading is not its job. `chooseFiles` asks the host's picker for paths and falls back to the page's own file input when there is no host; `pickerRefusal` turns what the host would not hand over into one of this composer's typed reasons, so a selection is never quietly one file short. |
| `adapters/dropped-folder.ts`, `ui/use-folder-drop.ts` | Bounded sequential folder traversal, cancellation, originating draft and pending-send guard. |
| `ui/use-content-drop.ts` | Drop acceptance/routing, separate from rendering. |
| `ui/attachment-preview.tsx`, `ui/attachment-icon.tsx`, `ui/composer-tray.tsx` | Lazy shared file preview, file-kind icons, and the composer's + tray (files, tool approval, sign out). |
| `ui/waveform-icon.tsx` | The voice glyph in the composer. |

The composition root injects an attachment resource store into the panel. Redux
carries immutable resource values and store-issued placement identities, with upload
state on each placement. `src/store.ts` publishes `attachmentResourceUsage` to the
resource store after conversation changes. Drafts and unsettled turns retain original
bytes; terminal failed content without a stored image fallback retains its original
too. Settled stored references, including failed submissions, are preview-only when
no needed reference shares their resource. Preview eviction converts all stored
references for a selected resource together; absent resources release their URLs.
A refused send restores its placement to the draft, so that draft keeps the bytes
needed. Once a subsequent send accepts it, the old failed turn cannot keep the
resource charged to the draft byte budget (AL24 in the resource-query tests).
An evicted stored reference can be unavailable at the gateway and uses the existing
held-file placeholder. The resource store shares the product store lifetime so React
remounts do not invalidate previews. See [attachment lifetimes](design/attachment-lifetimes.md)
and [images in a message](guides/gateway-chat.md#images-in-a-message-panel-and-client).

## Boundaries

Three, and they are all real:

**Host ↔ shell.** They talk over exactly one seam (`src/host/window.ts` on one side,
`host.rs` plus the command handlers on the other). Everything crossing it is an
explicit command or event, never shared state. This is what lets `pnpm dev`
open the UI in a browser with no host at all.

**Product store ↔ host subscriptions.** Conversation state is Redux, so an
agent can dispatch it. Window, pointer, frost, and clocks stay in hooks.
They do not belong in the store, and the store does not import the chrome.

**Owner of a preference.** State has one owner and one direction. The surface
choice is owned by the frontend and reflected into the tray's check mark; the
tray requests, it does not decide. New preferences point the same way, or they
get an ADR explaining why not.

**Desktop host ↔ gateway runtime.** The prepared runtime tree has one fingerprint.
Under its service-label lock, the host copies and verifies the bundle into a
private version directory outside the app. When that generation is already
published, launchd arguments name only that directory, and this process validates
it before the service changes. When it is not published yet, this registration
prepares the data directory and launches the bundled tree by absolute path so
the gateway can bind. The server advertises that fingerprint only when it is
also the packaging digest of the tree it is about to serve, so a bundle
changed after the host read the manifest cannot confirm the old identity,
including when launchd restarts the job. The service-label lock stays with a launch that the
attempt calls only after it has accepted the empty-cleanup `stage-runtime`
plan; a slow or rejected plan never starts the copy. That publication flushes
files on a bounded pool while it hashes the tree, and it still requires a
matching digest and durable files and directories before the exclusive rename.
The attempt writes the plan after its other effects. Ready is published only
after that plan is accepted, and endpoint and credential reads return then,
before the copy starts. Desktop quit against that ready gateway sends the
agent stop without waiting for the copy. While the copy runs, a join onto
that attempt takes the writer gate back for its journal append. The attempt still waits for the copy and records its
real result and observation before the outcome. A failure after that ready
publish carries a strictly newer startup revision. A later registration, in this
process or another, keeps the bundle path while the service answers as this
fingerprint and its definition names the bundle. The service moves to the
published directory when it is next registered while it is not serving.
Replacing or moving the app while that first job is running from the bundle does
not retarget it; a copy that observes the change publishes nothing. Exclusive atomic
publication prevents replacing an existing version, and no search path derives
from either directory — the service runs `nessa`, `node`, and `nessa-mcp` by
absolute path, so neither the gateway's `PATH` nor the agent's contains that
directory. A host process fully validates a published version before first use,
then caches only that exact path, fingerprint, and private root directory
identity; later reconciliation still checks the complete definition and live
process identity without hashing the whole runtime again. Published versions
are retained and never repaired or garbage-collected automatically.
The desktop compares it with health's fingerprint, persisted service generation,
and canonical runtime-instance UUID, requiring the advertised process ID to match
the exact launchd service PID. A generation is reused only for the same complete
on-disk definition while unfenced. Changed or retired definitions receive a fresh
random generation, so configuration reverts cannot reuse a retired identity.
A matching recorded retirement cause forces reconciliation even when health
otherwise matches or cleanup failed; failed bootstrap retries retain an unfenced already-published generation.
A published request targeting the live instance/generation also forces retry when
its result is missing. Requested and actual result generations remain separate;
a rejection without a retirement cause cannot fence an unrelated generation. A
restored fence reuses its original validated principal, lifecycle cause, and
correlation instead of reconstructing attribution from the later upgrade attempt.
Unknown launchctl output fails closed; legacy headerless health additionally
requires a sole matching listening PID.
For a managed update, `crates/nessa-conversation/src/desktop_runtime/` validates the
correlated request, closes conversation admission, joins admitted commands,
attempts owner cleanup, and persists upgrade audit evidence through
`crates/nessa-conversation-local/src/desktop_runtime/`. Only a successful
private result, correlated to that runtime instance and synced with its directory,
authorizes the host to unload the old service. A failed result,
an unavailable loaded service, or a foreign listener preserves the process.
Inactive PID-less registrations are preserved too: an on-disk definition cannot
prove launchd's independently retained program, arguments and environment.
This one-time recovery limitation concerns direct-app registrations already broken
before migration. Once staged, app replacement leaves the registered runtime
intact so its normal managed retirement boundary remains available.
Before bootstrap, the host durably records the exact service, definition, runtime
fingerprint and generation under the service-label lock, together with an exact
bootout contingency for only that target; it retains the registration record
until readiness succeeds.

The journal is the one owner of whether a cleanup is owed. A declared cleanup —
the bootout a bootstrap carries — is owed only once the journal holds its step's
result and observation and that result is not success
(`LifecycleEffectPredicate::is_due`). The deferred `stage-runtime` plan declares
no cleanup, so recovery settles it without replay and without pruning a
directory the staging thread may still hold. The live path asks that rule before
running a cleanup, so a success leaves nothing pending and nothing runs that the
journal could not record. A bootstrap launchd refused has its owed bootout run
and recorded before the failure is reported, beside launchd's own diagnosis; when
the label is loaded but not by the exact healthy target, the bootout refuses and
that refusal is its recorded result. When a step's result or observation cannot be
delivered, nothing is undone then; the next successful registration prunes every
runtime and staging directory it does not retain, and a staged runtime that
matches the next install is reused under the plan `reuse-staged-runtime`.

Restart recovery runs no command. It adopts a bootstrap or readiness step only
when fresh health and launchd PID prove the exact planned target; otherwise it
records what it freshly finds and closes the attempt as failed, keeping whatever
is there for the next registration. An unresolved attempt blocks every later
registration, so a refusal that depends only on state that will not change would
block the gateway for good.

The journal does not record which service manager wrote it. Each platform keeps
its own journal directory and opens it under its own manager (`ServiceManager`,
chosen in `gateway::infrastructure::selection`). Launchd proves a running gateway
with a portable incarnation alone; systemd must also carry the unit's own runtime
evidence. `LifecycleHistory` applies that rule both when a record is appended and
when it is restored, so a writer cannot keep an observation this rule would refuse
on read (`real_file_journal_reopens_what_its_own_manager_wrote`,
`real_file_journal_refuses_to_write_evidence_its_manager_does_not_produce`).

Before closing, recovery settles every step the journal lists as unsettled, in
the journal's order (`LifecycleHistory::unsettled_steps`): a step awaiting its
observation is observed; an unreturned step is recorded indeterminate, because
the interrupted attempt may have returned it unrecorded, except readiness, whose
result recovery decides from the fresh state; a cleanup that result
makes due is recorded as not run by recovery, though the attempt may have run it.
The macOS adapter reaches launchd and health only through the injected
`Launchctl` (status, health, bootstrap, bootout, and the agent-stop and
retirement signals); recovery calls no command on it. Each observation, live
or recovered, means what `LaunchdArtifacts::present` says for that step: the
runtime directory for staging and pruning, the staging directory for staging
cleanup, the plist for publication and retirement, and whether launchd has the
label loaded for bootstrap, unload, adoption and agent stop. An attempt closes at dispatch
when any settled step had not returned, and at observation otherwise.

| Journal | Fresh state | Recovery |
| --- | --- | --- |
| Intent, no plan | Any | Record whether the target is installed or running (and was not the prior), close failed. No plan authorized no effect. |
| Bootstrap or readiness pending, no recorded refusal | Exact planned target, healthy, launchd PID agrees | Settle it and adopt the target; an owed bootout is recorded not run. |
| Bootstrap or readiness pending | Anything else | Settle without running anything, close failed. |
| Unload, staging, publication, retirement, pruning, or staging cleanup pending | Any | Settle it and any cleanup it makes due without running either, close failed. |
| Agent stop pending | Any | Settle it and close with its own outcome (unchanged). |
| Plans settled and observed | Any | Close failed on the last saved observation. A step's observation records only that step's artifact, so it is not compared with a fresh one. |
| A non-launchd effect, or a namespace this host does not own | Any | Refuse and stay unresolved (unchanged). |
A retry may unload an unambiguously PID-less unavailable registration only when that
host-owned record, the desired definition and the complete on-disk definition all
agree. Missing, malformed or contradictory evidence preserves the service. This
lets a failed readiness check retry the host's own new registration without using
the plist alone as authority. A failed bootstrap clears the record only when
launchd positively reports the label unloaded. Restoring an old plist is not a
safe rollback.

## Invariants

Things that must stay true. They are invisible in the code, which is why they
are written here.

- `main.rs` is the app composition root. OS-specific hosts are injected by
  `platform::current()` — one `Host` for the compiled target. Shared modules
  never name macOS or Linux.
- The panel frame is reapplied on every show. Nothing may cache a frame across
  shows — that is the bug this design exists to prevent.
- The page's viewport does not move during a resize. The webview is pinned; the
  window moves over it; the shell is told the window's size.
- The window seam is guarded. Any new host call goes through `src/host/window.ts`
  and no-ops outside Tauri, or the browser workflow breaks silently.
- A settings file missing keys still launches. Any new key has a default.
- Gateway readiness means the expected prepared-runtime fingerprint answered on
  health with the expected service generation, runtime-instance UUID and PID
  matching the exact launchd service.
  A generic HTTP 200 is insufficient.
- Packaged gateway startup has one host owner. It begins independently of either
  webview, exposes a revisioned snapshot plus bundled-window events, and serializes
  retries with credential-load reconciliation. Event callbacks may race the owner,
  so consumers use revisions to discard stale delivery. A successful repeated
  validation of the same readiness identity keeps the current ready revision;
  a changed confirmed identity, a failure, and recovery from a failure advance it.
  Attempt identifiers are allocated before lifecycle admission, and the lifecycle
  lock alone selects the running receipt and its one pending successor. The receipt
  owner is launched independently of the admitting caller.
- launchd restarts the gateway when its process ended unsuccessfully, and only
  then. A failure that starting again cannot fix exits zero on purpose — the one
  status launchd reads as "do not start me again" — but only after the reason it
  could not carry is durably recorded beside its log, because that record is the
  only thing that authorizes the host's one fresh attempt. A record that could
  not be published keeps its non-zero exit and its restarts. Crashes and failures
  that can clear keep theirs too, and so does a managed gateway that merely
  served and was asked to stop: being signalled is not being told to stay
  stopped, and `launchctl bootout` — which unloads the job first — is how that
  service is ended. Only the launch the host registered exits that way, or may
  publish a record or forget one of its own generation; a server nobody
  registered keeps the shared table's exit codes, exits zero when it is stopped,
  and touches neither. The gateway log is bounded at every start, with one
  previous file.
- Gateway updates serialize by launchd service identity. Managed replacement
  requires correlated cleanup and audit acknowledgement; failed retirement never
  authorizes bootout. The pre-protocol gateway has one explicit legacy path.
- Installed agent runtime launches carry an inseparable executable and use
  authority. Every managed spawn records one bounded durable generation before
  process creation; only confirmed no-spawn or process-tree cleanup records its
  release. Superseded artifact removal holds the publication lock, rechecks the
  current artifact, takes the artifact lock without waiting, and requires a
  complete released-generation inventory. Replacement delivery remains unsettled
  until its exact cleanup obligation is durable, and a later replacement requires
  the exact retained settlement receipt.
- Failures at the edges — blur, sizing, tray, viewport — are reported and
  survivable, not fatal. The panel opening unblurred, or without a tray, beats
  the panel not opening.
- Linux is a first-class host. The panel is reachable without a menu bar: the
  taskbar is on, the window opens on launch, and close quits if there is no tray.
- On Linux the webview's grandparent is the GtkWindow. An extra widget in
  between panics inside a GTK callback and aborts the process.
- A component either renders or coordinates, never both.
- There is no `utils` module, on either side.
- Product state an agent must drive lives in the Redux store. Host, DOM, and clocks stay in adapters. See [adr/0001-redux-toolkit-for-product-state.md](adr/done/0001-redux-toolkit-for-product-state.md) and [adr/0003-panel-vertical.md](adr/done/0003-panel-vertical.md).

## Cross-cutting

- **Failure policy:** edge failures degrade the surface, they do not stop the
  launch. Log with the `[nessa]` prefix and continue.
- **Platform code** lives in `platform/{macos,linux,other}` (Rust) and
  `src/host/{macos,linux,browser,other}.ts` (shell), injected through `Host` /
  `HostFeatures`. Shared modules do not contain `cfg(target_os)` or
  `hostKind ===` branches.
- **Nothing in the shell reaches the OS directly.** It goes through the seam.
- **Frost:** native `NSVisualEffectView` on macOS; CSS `backdrop-filter` on
  Linux and in the browser. The macOS CSS path is the one that smears.

## Where to make a change

| You want to change | Go to |
| --- | --- |
| Where or how big the panel appears | `panel.rs` (`frame_on`, `apply_configured_size`) |
| What the tray menu offers | `tray.rs`, plus the frontend if it owns the state |
| The summon shortcut | `settings.rs` for the key, `shortcut.rs` for registration |
| A new persisted preference | `settings.rs` (with a default), then its owner |
| A new host event or payload | `host.rs` and `src/host/window.ts` together |
| Leftover transcript tiles on a layout compositor | `flush_compositor` in `platform/` plus `useFlushOnTurn` in `src/panel/adapters/` |
| The conversation surface (tabs, drafts, empty transcript) | `src/conversation/application/usecases/` (commands), `adapters/gateway/` (local session), `adapters/store/` (projection) |
| Switching a conversation's agent or forking its history | Gateway `conversation/application/service/moving/handoffs.rs`, the `application/agent_switches.rs` contract and `infrastructure/store/agent_switches.rs` journal; SDK `application/agent_execution/sessions/handoffs.rs` owns committed handoff history. See [conversation handoffs](design/conversation-handoffs.md) and [usage-limit continuation](design/usage-limit-continuation.md) for selection invalidation ordering. |
| How a chat behaves in both the window and the panel, such as changing its model | `src/chat-core/` ([rules](../design/features/agents/chat-core.md)); each app keeps its own state and screens |
| Shared clock publication for aging labels | `src/clock/`; conversation and workspace own their label consumers |
| The transcript chrome | `src/conversation/ui/` |
| The panel chrome or composer | `src/panel/ui/app.tsx` |
| Resize jitter, the pinned webview | `platform/{macos,linux,other}/viewport.rs` |
| Native frost | `platform/macos/vibrancy.rs` |
| The border glow | `src/panel/adapters/edge-reveal.ts`, and `platform/*/live_resize.rs` |
| OS-specific window behaviour | `platform/` — add a method on `Host`, implement it in the OS folder |
| Shell behaviour that differs per OS | `src/host/` — add a field on `HostFeatures`, set it on each host |
| Anything that talks to the host | `src/host/window.ts` — and only there |
| Execution/session, tool, permission, and scheduling invariants | `crates/nessa-agent-domain/src/agent_execution/`; see [the domain map](../crates/nessa-agent-domain/src/agent_execution/mod.rs) |
| What an agent needs from outside: ports, session snapshots, errors and records | `crates/nessa-agent-ports/src/agent_execution/` |
| Agent invocation, queueing, and hooks | `crates/nessa-agent-engine/src/agent_execution/`; see the [SDK guides](../crates/nessa-sdk/docs/agent_execution/README.md) |

## Execution domain foundation

The [SDK execution domain](../crates/nessa-agent-domain/src/agent_execution/mod.rs)
owns execution/session identities, immutable prompts and tool values, tool and
permission entities, and a live session consistency boundary. Tools and reviews
belong to that session; scheduling value objects describe admitted invocation
order and lifecycle evidence. Domain code performs no provider, storage, or clock
effects. `InvocationHistory` validates agreement between delivery intent,
scheduling, observations, and local settlement for both recording and restoration.
See the [repository map](structure/agents.md#agent-sdk-foundation) and
[domain tests](../crates/nessa-agent-domain/tests/domain/agent_execution/mod.rs).

Application orchestration and infrastructure effects use these domain rules;
their implemented contracts are described below.

## Agent entry point and local sessions

The [Rust SDK](../crates/nessa-sdk/README.md) exposes `Agent` as the public
invocation/control entry point. It combines an injected `AgentProvider`, typed
hooks, and a `SessionManager` with an exclusive storage lease. In-memory and private
file adapters retain local snapshots. Model capabilities constrain input admission;
negotiated operation capabilities describe native steering and context restoration.

Agent owns sequential queueing, priority boundary steering, native injection,
withdrawal, and idempotent submission recovery. The domain protects execution,
tool, and permission invariants; adapters own provider translation and effects.
Mandatory permission audit remains separate from session snapshots.
The host supplies verified attribution and authorizes commands before SDK access.

The first durable creation consumer is `ConversationService::create_command`,
which uses the SDK `commands::CreationCoordinator` with a lease on the request's
own control stream (one per principal and request) in the shared `RecordStorage`
runtime; creates of one conversation run one at a time in the host. Its non-content binding and original
attempt precede initialization; attempted recovery stays interrupted without
provider reopening. Current target access/deletion remains in the conversation
service. The existing host admission guard spans the full command and terminal
commit. The product socket creates, sends, steers, stops, and reads those
receipts through the same command store; see
[command creation](design/command-creation.md).

Behavior belongs in the [SDK guides](../crates/nessa-sdk/docs/agent_execution/README.md),
especially [Agent/storage](../crates/nessa-sdk/docs/agent_execution/agent.md),
[scheduling/retries](../crates/nessa-sdk/docs/agent_execution/scheduling.md), and
[permissions](../crates/nessa-sdk/docs/agent_execution/permissions.md). The
[structure guide](structure/agents.md#agent-sdk-foundation) maps owning modules.
The gateway now owns a prepared shared Agent for each authorized conversation. The
conversation context owns durable creator/organization metadata and a bounded
read projection; SDK Agent remains the sole scheduler and execution authority.
Usage-limit continuations use the conversation application's scheduled-message
store, separate from ordinary SDK resumption. Its SQLite dataset owns the
preference, continuation rows, and per-model-request causal invalidations. A
native model change records its invalidation before metadata marks that request
applied; replay reads the request receipt and leaves later limits eligible.
The ordering and tests are mapped in [usage-limit continuation](design/usage-limit-continuation.md).
The projection also carries ordered runtime-owned declined-review notices from
persisted invocation events, replacing selection with later local write evidence
by identity without turning it into permission authority or provider output.
The client sends stable-ID commands over its existing authenticated socket.
The floating panel polls current replacement views, displays streaming output and
permission choices, distinguishes provider startup from model thinking, and queues
follow-ups while attachment is pending. Create, read, and queue admission use the
ordinary client command deadline; provider startup settles later through the same
replacement view and durable SDK receipt. Closing a tab detaches a view.
Stop names the captured turn: it withdraws a queued turn or cancels the
active one, and it leaves the attachment open.

See [gateway chat](guides/gateway-chat.md) for configuration, ownership, commands,
limits, and durability. The server stores SDK semantic records in one SQLite runtime at consequential
boundaries and mandatory audit records independently. Historical decline first
saves its original preparation through that same SDK writer; a terminal edge and
idempotent Declined audit then retain separate acknowledgements. Pending receipts
survive an empty owed-work view and restart. Remote End confirms the environment's
physical cleanup; the existing SDK attachment owner separately acknowledges whole
release, including its executable-use guard. Derived reports release no owner.
Unfinished streaming text
can be lost on crash. Reads are bounded current views, not a durable cursor stream.
The shared record database is opened before the gateway listens.

Committed semantic event consumers share the conversation application's
`EventProgress` validator: SDK page construction validates one page, and the
application correlates each reply with its requested start and prior checkpoint
before projection or checkpoint retention. Socket subscriptions and agent tools
use that same continuity owner.

Authorized physical history uses `sessions.getRecordsHead` and
`sessions.listRecords` on that same authenticated `/connection` socket. Each
request passes current credential, receiver-binding and conversation-owner
admission before the server checks the exact SDK stream identity. A tracked
source thread reads one bounded head or page without opening an Agent or writer
lease. The socket reserves one record response per connection and four across
the gateway. Physical source work retains capacity until joined; response
delivery releases its ownership before sending, after encoding and size checks
([R61 and R64](design/authorized-record-reads.md)).
Product JSON/base64 responses have a separate 128 KiB ceiling; other
responses retain their existing limit. Receiver download and semantic-apply
checkpoints belong to the receiving process, not this gateway.

A message refers to an image by digest, media type and size; its bytes never
ride the product socket. `attachments.beginUpload` on the authenticated socket answers
with a single-use, five-minute ticket bound to one file, conversation and caller,
and `PUT /attachments` streams the bytes under it. The gateway verifies the
transfer against the ticket, normalizes an image through an injected port, stores
bytes once per digest, and records that the conversation holds them. The
conversation service accepts only references its conversation holds; the ACP
adapter reads bytes by content through the SDK's image port, and its frame bound
is derived from the message's image budget. Closing a conversation releases its
holds, with audit evidence for every transition. See the
[attachments crate](../crates/nessa-attachments/README.md).
Local held-registration manifest facts and bounded range reads are implemented
through `AttachmentArtifacts`, using the shared tracked read-worker owner; their
retained retirement metadata and later protected-network activation are described
in [artifact sync](design/artifact-sync.md). The hold domain's `RetiredFrom` supplies
the Pending/Held predecessor shared by discard results, reversal audit and saved
retirement. The local port supplies no access grant
and is not yet wired into composed gateway shutdown.

In the desktop local-path composer, attachment handling is decided by type rather than the
gesture that attached it: an image is uploaded and normalised wherever it came
from, and anything else is named. That rule is `declaredMediaType`, and it is
why a file chosen through the host's picker — which reads nothing, so its name
is the only evidence — has its images read back through `read_attachment_bytes`
before they are uploaded.

A desktop file attached by local path does not travel. The gateway, the agent and
the panel are on one machine, so the message names an absolute path and the
agent opens it itself — as a `resource_link` block, which the adapter writes into
the prompt as a link and which the model may then read with its own file tool, or
not. The gateway checks only what makes a path mean the file that was chosen
(absolute, no control character, every component below the root a name) and
deliberately does not ask whether the file is there, what it is, or whether it
is inside the workspace. It checks nothing about markdown: the two strings the
adapter interpolates into that link are constrained where they are built — the
URI percent-encoded to an allowlist, the label backslash-escaped over ASCII
punctuation — rather than by constraining what a person may call a file, after
three successive attempts to name the dangerous characters each missed one. The
agent's own `Read` is in permission `ask`, so the person approves each read and
sees the path they are approving. A message naming files is recorded before it is
admitted, with the paths, the verified caller and the submission — evidence of
the naming, which is intent, and never of a read or even of an admission. An
audit sink that cannot take that record refuses the send. This is local-only
by construction. See [ADR 0013](adr/done/0013-files-by-path-not-by-payload.md).

The phone sends stored non-image references in `uploads`: digest, media type,
size and original name. Conversation admission verifies the exact hold and records
the sender. The SDK persists those facts, then its `ProviderSession` prepares an
ephemeral delivery copy through a conversation/lease-scoped resolver. Local
placement and SSH fetch verify bytes before returning a path; required delivery
evidence precedes native dispatch. WorkPermit arbitrates Stop against native
handoff. Claude, Codex and OpenCode share ACP resource-link encoding; OpenCode
host launch preserves its private-home policy and cleanup. See
[phone file uploads](design/phone-file-uploads.md), issue #1149.

ADRs 0009 and 0011's exact replay and broader collaboration remain proposed work.
Audio and video in a message, and more provider adapters, remain separate
features. Implemented native TLS enrollment is described below. Existing design proposals do not replace the implemented Agent contract.

**Identity/access contracts** (`crates/nessa-auth`) — reusable library, no binary.
Owns domain identities/memberships/credential metadata, boundary DTO validation,
and injected session authentication contracts. Embedded Cedar evaluates product policies through the application port. The local credential backend and guarded `/connection` gateway are implemented.
The auth pairing producer owns exact consent/grant staging, invitation transitions and durable private-state acknowledgement through its injected ports. Its OPAQUE/TLS adapters expose raw cryptographic transport, with application framing left to consumers. The server `device_pairing` consumer implements native enrollment on top of it: the
gateway runtime and listener. The device client is owned by `nessa-sync-client`.
Both consume the JSON codec, framing and enrollment deadline socket in
`crates/nessa-protocol` —
owner create, PAKE claim over TLS, exact-key approval and pinned status recovery.
Exact-key approval is followed by implemented receiver staging and Active
publication. The server application [activation owner](../crates/nessa-device-pairing/src/application/activation.rs)
commits approval, stages the credential, pairs and remembers the stage-correlated
receiver, confirms its current holding, and asks Auth to publish with fresh
admission. Approved and Staging can remain retained when a later step stops;
approval acknowledgement alone does not prove Active publication.
[Status projection](../crates/nessa-device-pairing/src/application/read_status.rs)
reports Active only with the current receiver holding and access epoch.
[Activation regressions](../crates/nessa-server/tests/device_pairing/infrastructure/activation.rs)
cover publication, retry joining, receiver revocation before publication and
current-holding refusal. These are implemented source/test contracts, not a new
native execution claim from this documentation pass.

When `config.json` names `native.listenAddress`, composition restores the
gateway key before any bind, mounts the listener and joins its drain into the
shutdown report, and the owner `pairings.*` product methods drive it; otherwise
nothing native is opened. See [device pairing](design/auth/device-pairing.md)
and the [linked-device journey](state/services/desktop/workspace/linked-devices.md).

See [local authentication](adr/done/0010-local-authentication.md) for setup and current limits. See the [crate guide](../crates/nessa-auth/README.md).

**Local agent credential values** (`crates/nessa-agent-credentials`) — pure
shared domain, no binary or effects. The gateway adapter constructs its
validated private credential and stage/instance namespace through a
caller-owned read port. The canonical keychain names
are infrastructure data in `protocol/defaults/agent-credentials.json`; provider
environment mapping stays in the gateway adapter. Desktop composition writes
validated API keys to the matching login-keychain item through a host-owned port
and records correlated, secret-free intent and outcome evidence. Gateway
composition injects one credential source into readiness, Claude process launch,
and packaged OpenCode cold-open resolution. A standalone explicit OpenCode
runtime instead uses only `OPENCODE_API_KEY` captured when composition starts;
it does not read the stage-scoped store or promise live environment refresh. See the
[crate guide](../crates/nessa-agent-credentials/README.md).

## Shared product contract

**Gateway protocol** (`crates/nessa-protocol`) — library, no binary. What both
ends of a gateway connection agree on: wire frames and generated payloads, the
product DTOs, handshake rules and read codecs, native pairing framing and its
deadline socket. The conversation read model (`SessionView`, plans,
summaries, read scopes) is [`nessa-session-view`](../crates/nessa-session-view/README.md),
and folding committed records into it is `nessa-projection`. The gateway depends on it,
and so does the device client; it depends on neither
([ADR 483](adr/done/483-protocol-and-client-core-crates.md)).

The product contract's shapes, methods, events and bounds are six generated crates,
`nessa-contract-<area>`, with what two areas share in `nessa-product-values`
([codebase structure](structure/tooling-and-protocol.md#the-product-contract-by-area)). Product
DTOs/socket, read-only sync application ports and the gateway's conversation service
(its one mapping of errors to `SessionErrorCode`, which the wire answers by and
MCP app audit records) consume them. The product schema owns their vocabulary; they
contain no routing or IO and are separate from generic protocol frames.

**Device client core** (`crates/nessa-sync-client`) — reusable Rust library and
standalone retained-sync example. Owns device enrollment, private profile/cache,
finite retained reads, a bounded follow over record subscriptions, and an independent protected
product child. The child reuses the canonical pinned OpenProduct handshake and
shared incremental channel, with one bounded request/event pump, original native
IDs and cancellation-independent physical drain. Actual Ready methods gate
request admission; neither metadata nor the child grants credential authority.
The gateway's real paired
process tests consume its public entry point through a dev-dependency. Shared
schemas and framing remain in `nessa-protocol`, the read model in
`nessa-session-view`; the
client graph cannot reach the gateway runtime. See the
[module map](../crates/nessa-sync-client/README.md).

## Gateway authorization

The running gateway mounts one authenticated product flow on `/connection`. Each request checks current credential validity and membership;
product operations additionally require embedded Cedar approval for the action
on the server-resolved gateway resource at operation admission. Admitted handlers
and responses may finish after revocation; later operations read the latest
committed state. Only auth mutations serialize; network writes share no admission mutex. The HTTP `/health` probe returns
only liveness, without product state.

Unpaired waiting-review visibility uses the conversation context's
`review.notice` Cedar action. Its complete decision is delivered through
`SelectReviewNotice` and `ReviewNoticeAudit` before an opaque acknowledged
selection is returned. Product owns whole-snapshot validation/admission and its
UI lifetime. The application-owned
`ReviewNoticeAuditor` bounds and retains admitted attempts independently of UI
or socket lifetime; `DurableReviewNoticeAudit` owns private synced selection
records through one physical worker. Composition injects the sink, clocks and
writer namespace once. Audited selections, admitted replacements and actual
wire delivery are distinct facts; the ordering and failure cases are in the
[conversation ownership map](structure/conversation.md#gateway-conversation-ownership).

Currently the manifest generates method names and requested grants, while the
gateway independently matches strings for handler routing, response lanes, execution capacity and
paired-admission shape. [ADR 921](adr/todo/921-close-product-method-classification.md)
proposes a generated closed method identity and one exhaustive gateway plan. Its
[source catalogue and migration plan](design/product-method-classification.md)
records the proposed cutover. It
is not implemented: current runtime behavior, including unknown-method refusal
and the separate control lane, is unchanged.

The panel authenticates using its distinct private surface credential loaded by
the native host; the desktop window connects under the same credential and
client id (`nessa-panel`), served once the gateway is ready (#419). Both are
answered as principal `surface:nessa-panel`. The handshake also sends the
surface's kind and instance (`ConnectionAuthenticateParams.surface`, generated in
`packages/nessa-client/src/generated/product.ts`), and the gateway records
those on the session log, so a desktop window (`kind: desktop`) is distinct
from the panel (`kind: panel`) even though they share the credential.
`gateway-window.mjs`'s handshake checks (W4′) assert that of every handshake
the window makes. The surface is metadata: it does not grant permissions and
does not replace the principal. The SDK supports injected credential storage and a Node file
source. Composition loads namespace `config.json` and injects registry limits
and session deadlines. Use the
[local SDK/CLI guide](guides/local-auth.md) for gateway access and the
[adversarial review](reviews/local-auth-gateway.md) for validation and limits.

## Secrets an agent uses by name

A key in a message is sent as its name. The window finds it (`src/desktop/secrets`),
the gateway keeps it under that name (`named_secrets` in `nessa-gateway-machines`,
in memory or in the vault) and remembers which chats it was given to. The gateway's
`nessa-secrets` built-in offers `list_secrets`, which tells names only, and
`run_with_secrets`, which runs one command in the chat's folder with the key in its
environment and hides the key in what comes back. Cedar decides each use, and each
use is recorded before it happens. The rules are
[named secrets](../design/features/gateway/named-secrets.md).

The `nessa-bookmarks` built-in offers `list_bookmarks` and `change_bookmarks`: the
steps the desktop's Bookmarks page sends, for an agent that sorts bookmarks. Cedar
lets an agent use them only in a turn its chat's person started. The rules are
[bookmarks](../design/features/gateway/bookmarks.md).

## Agent thread tools

The gateway's `nessa-agents` built-in offers source-bound `create_thread`,
`send_message`, `subscribe` and `stop_thread` tools through the existing MCP
relay. Conversation application admission derives the actor from the live source
turn, Cedar decides owner delegation, and target commands retain their existing
durable receipts and permission handling. Observation polls an independent
committed reader and never opens an Agent. The ownership and ordering table is
[agent thread tools](design/agent-thread-tools.md). `list_threads` shows the
chat that leads a project that project's other chats, and lets it read them.
`ask_owner` asks the
person one decision (a short question, two to four choices with what each
does, a recommendation and why): it is kept on the conversation's summary
until the owner's next message there, whose summary write takes it down, and
every list row the owner reads carries it,
so each window posts a notice and draws a card, and the floating panel adds a
tab with a dot without bringing it forward. `request_access` is an ask Nessa writes
for an agent that needs more access: each window and the panel draw it as a
red card whose Approve is the owner's own access change, then their answer
once the chat runs at it; only a turn the owner started may ask
(`conversation.request_access`). Every setting has a level
(`domain::Setting`) that Cedar's `setting.change` reads to decide what an
agent may change; settings shown in the chat will be its first caller. `read_window` tells an
agent what the person's desktop window shows, which pane is its own, and
whether the focused chat's right panel is open and which widget tab is in
front, from what the window last published over `window.publish`.
`arrange_window`, `show_panel_tab`, `open_thread`, `focus_pane` and
`close_pane` ask that window to change, through the one `control_window` core
the CLI's `window.arrange` and `window.closePane` call too: Cedar
`workspace.control`, an audit of each request and outcome, and the window
carrying it out by its own rules; see
[the window an agent shares](design/agent-window.md).

## Nessa-owned tools over MCP

`crates/nessa-mcp` is the stdio MCP server for Nessa's managed shell tool. Claude's
native file/web tools remain provider-owned. No tool request selects executable
configuration. The gateway holds the connection to each configured MCP server
for each harness session (ADR 344): each provider open gets a stand-in in the
place of each server configured then — `McpServers` owns that live set, which
can be replaced while conversations run — (`nessa mcp-relay`,
`crates/nessa-conversation-local/src/mcp_servers/`, its socket in
`crates/nessa-conversation-local/src/mcp_servers/relay_socket.rs`);
when a harness starts it, the SDK's `nessa_sdk::mcp::McpServers` opens a
session of its own — the server process and the one connection to it — lists
its tools with their MCP Apps `_meta.ui`, reads `ui://` resources, and
forwards the harness's calls over that connection until the stand-in ends, so
an agent and its app share one upstream session and no two conversations
share one. Each session belongs to the conversation its harness was opened
for, by a token the gateway issues for that open and revokes when it ends,
carried in the stand-in's environment. The conversation view fills
`SessionTool.mcp.resourceUri` from the conversation's own session's list. Design and state tables:
[mcp-connections](design/mcp-connections.md).
The shell tool coordinates an injected Shepherd runner and private process audit
through its application ports. See the [MCP server](../crates/nessa-mcp/README.md).

The gateway also serves `nessa-github` as a built-in MCP server, composed beside
thread, background and environment tools. It admits the live source turn through
Cedar before `GithubConnections` uses the current vault generation for a fixed
repository, issue or pull request GET. Cancellation interrupts the generation
lock wait or local HTTP future; a departed generation's answer is refused.
Nessa's sign-in is not placed in provider or managed-shell environments. Raw
`gh` and git commands therefore need separately configured credentials. This
broker remains read-only; the [GitHub read lifecycle](state/services/gateway/github-reads.md)
and [design table](design/github-connect.md) describe its scope and orderings.

## CLI surface

The `nessa` executable runs the gateway with `nessa server`. That command serves
only what was already provisioned; `nessa server --provision-local` additionally
creates the namespace's owner and panel credentials when they are absent, which
is what the desktop app and the `just start` / `just server` developer loop ask
for. Provisioning is a guard, never a rotation. Online `auth token`
and `doctor` commands use the existing authenticated product protocol as the CLI
surface; they do not access the server registry. Offline `auth init --local`
bootstraps first access, and local recovery/provisioning retain their exclusive
registry lock. Cloud selection fails explicitly until its implementation exists.
See the [CLI module map](../crates/nessa-gateway-host/src/cli/mod.rs) and
[local auth guide](guides/local-auth.md).

Owned cold-close recovery consumes SDK resource proof from the existing session
lease stream (`SdkCleanupAcknowledged`), independently of prepared cancellation
and decline audit receipts and physical End. The actual installed SDK lifetime
gate supplies the minted target/session; the writer binds proof to its current
lease. Resource cleanup can precede graph close, and a later lease cannot use
an earlier proof. An unattached history-restoration Agent has no installed gate
and cannot certify that old cleanup. An exact completed opening can instead
establish SDK non-acquisition only if attachment never started, its current lease
correlates, and its actual environment owner acknowledged release. Both cold paths
share this evidence join. See [Parent Stop ownership](adr/todo/329-subagents.md#cycle8-qualification-orderings).

## Hosted GitHub webhook ingress and local relay

`packages/github-webhooks` composes the Workers Free signed receiver, bounded D1
inbox, GitHub identity adapter, Cedar repository policy and SQLite Durable Object
wake-up channels. Native edge limits precede provider work; atomic verified-user budgets and signed-installation storage quotas bound shared capacity. An authenticated page rechecks the GitHub user and current
repository access; an installation is not a user. Per-repository sequence/expiry
watermarks support bounded offline catch-up and explicit gaps. No private payload
is sent over the wake-up socket. Source wire bounds are published in
`protocol/defaults/github-relay-contract.json`.

`crates/nessa-gateway-work/src/github_relay` owns the native consumer and private local
SQLCipher-encrypted inbox, keyed from the session-unlocked local vault. `GithubConnections` remains the sole token owner through its injected vault entry; its injected
credential adapter discovers the App-selected repositories. `LiveEvents` owns
selection changes through one private SQLite transaction, including deletion
evidence, cursor preservation and gap acknowledgement. Its application coordinates
credentials, source and store. An injected selection admission holds the vault
unlock generation through the transaction commit, so a selection begun before
a lock cannot erase bindings restored after the next unlock. The credential
port preserves GitHub's redacted, zeroizing `AccessToken`; each page obtains a
fresh request-scoped copy, released
before persistence or idle watching. Success and body-bearing refusals share one
streamed response bound; watch frame/message limits fit the changed notification
and RFC control frames. Composition starts the optional follower under the serving gateway and exposes
the existing GitHub sign-in and Settings live-events opt-in, alongside local
connect/events/disconnect CLI commands. The packaged host's existing baked
stage selects the compiled table in `protocol/defaults/github-relays.json`.
Production has no dev fallback; a future stage needs its own GitHub App and cloud
resources. The consumer saves event pages/cursors atomically and fences old
connection generations. It imports data without creating conversational authority
or automatically dispatching turns.

The [module map and operations runbook](../packages/github-webhooks/README.md),
[receiver ADR](adr/todo/1107-github-webhook-receiver.md) and
[relay ADR](adr/todo/1117-github-relay.md) own the boundaries and lifecycle.

## Nessa Cloud formats

`nessa-cloud-sealing` owns the bytes of Nessa Cloud's locks for a device and its signatures;
it stores and sends nothing, and `nessa-cloud-contract` owns the shapes it works on.
`nessa-cloud-client` is the one client that signs and sends a device's calls to it. It
knows nothing of the gateway: who is signed in and where keys are kept come through its
ports. The rules are in [`cloud-client.md`](../design/features/gateway/cloud-client.md).

## Following changes

`nessa-gateway-follows` serves every follow of a connection: it asks who may read, reads,
sends one change at a time and says when it ends. A followed thing only knows how to read
itself. The client's loop hides lost connections from its caller. The rules are in
[`following.md`](../design/features/gateway/following.md).

## Publishing pages

`nessa-publish-core` decides and `nessa-publish` carries out publishing an artifact to
Nessa pages, which owns the page. The gateway owns which page an artifact has and the one
switch each request may send. The rules are in
[`page-publishing.md`](../design/features/gateway/page-publishing.md).

## Local vault

`nessa-vault` owns encrypted named entries and the connection-scoped unlock lifetime.
The gateway composes it before agents and GitHub, so onboarding can create it independently.
The native host retains one `nessa vault session` child over anonymous pipes across
window reloads. The child uses `nessa-sync-client::local_product`; the host keeps
its existing Rust toolchain floor. Pipe EOF closes the authenticated socket, whose
unique guard seals the vault even if request work still holds cloned state.
The passphrase never enters command arguments, environment variables or settings.

`nessa-vault-core` owns the rules for passwords, waits after wrong ones and the
recovery code. A password under 15 characters also needs a random key that the
gateway keeps in this computer's key store (`SecretDeviceKeys`), behind the vault's
`DeviceKeyStore` port. `nessa-vault`'s internal `infrastructure/hpke` module seals
the recovery code's lock to an X25519 public key.

`src/vault` owns the setup/unlock dialog and typed UI port. Protected GitHub use
asks that port to unlock; backend Cedar admission and cryptographic availability
remain authoritative. GitHub's token and SQLCipher key use separate named entries
in the encrypted vault. Other existing OS entries are read only for a verified one-time
import; their sources are retired after matching encrypted receipts.
See [the vault lifecycle](state/services/gateway/local-vault.md) and
[ADR 1152](adr/todo/1152-local-vault.md).

### Channel execution placement

A channel independently places its main agent and its worker threads on Local or
Boat. The channel store owns those choices and the current main conversation
identity. The workspace context owns encrypted Boat connection settings and
thread-to-VM allocation receipts. Workspace SDK prepares an attached workspace;
conversation infrastructure carries existing agent leases over SSH, with scoped
MCP relay forwarding and SFTP artifact channels. Authorization remains in the
existing conversation, credential and MCP policies. The gateway never treats a
missing VM as permission to allocate a replacement or fall back to Local.
Receipt-publication failure, including a port panic, enters a target-bearing
recovery path that records evidence independently. A pending new allocation
attempts rollback even if audit delivery fails; existing, replayed or
unrecognized receipt targets are retained. Provider-side thread correlation survives local persistence
failure; unconfirmed cleanup stays uncertain.

Boat admission checks the complete supported agent-credential posture and binds
the immutable provider environment/version identity to the received VM before
workspace authority. Creation rechecks after the provider's name-based create;
reconnect checks before resume and again before SDK open. Private receipt
histories admit only Provisioning then Assigned or Refused, with one further
Assigned-to-Refused transition for later drift. A durably Refused receipt cannot
reconnect or create a replacement; old receipts without proof are retained as
Unverified and cannot execute. Refusal records retain expected/observed identity
and cause independently of the UI. Only an acknowledged pending allocation may
roll back automatically; reconnect and idempotent replay preserve existing VM
data. Storage, audit and cleanup failures remain
separately observable. Provider-side mutation during name-based create remains a
trust boundary; these checks do not attest physical erasure.

The main agent runs when messaged or notified by workers. Cloud wake endpoints,
VM parking, live migration and local-folder mounts are outside this alpha. See
[ADR 1160](adr/todo/1160-boat-workspaces.md) for ordering, failure and lifecycle
contracts, and [workspace verification](../scripts/workspaces/README.md) for the
opt-in provider test.


## Background commands

The optional `nessa-background` MCP tools reuse the authenticated session relay
and conversation tool admission. Shepherd owns a command's process scope; the
conversation application owns the original call binding, durable lifecycle and
internal completion delivery. Status projection updates the existing waterfall
row after the provider turn has ended. Local commands use the gateway's
Shepherd. Boat commands use an independent SSH session to the verified installed
`background-run` helper in that thread's existing VM. The stream retains the
workspace's `InUse` token until it ends; EOF requests VM-side scope cancellation and cleanup.
Other remote placements are refused. See [background tasks](state/services/gateway/background-tasks.md)
for recovery and cleanup limits.
