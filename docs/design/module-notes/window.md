# Notes on the modules of the window

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `src/conversation/application/internal/ids.ts`

A conversation id no conversation on screen already answers to.

The counter alone was trusted to say that, and it is a separate field from
the conversations it names, so nothing in the type stops the two parting
company. No path builds that state today — `emptyLocalTabs` and
`restoreConversationTabs` each advance the counter consistently with the
conversations they return — so this enforces a contract rather than fixing a
reachable fault. It is worth enforcing because the cost of a repeated id is
out of proportion to the mistake: ids key the tab strip, and a repeated key
is a defect the renderer will not refuse.

The conversations are the authority on what is taken; the counter is only
where the search starts, and it moves past what it found, so this stays a
scan of the few ids nearby rather than a walk from zero. With nothing
claimed — the ordinary path — the counter's own answer is taken unchanged.

Restoration also uses this allocator, so a tab replacing one whose callbacks
still run receives a new name (`restored-lifetimes.test.ts`, issue 812).

## `src/conversation/index.ts`

Floating-panel conversation projection.

application/view + usecases -> pure local submission and server-view mapping;
  queries/roster -> the Messages list joined to the open tabs
adapters/store -> supervised UI commands and stale-read fences; the gateway's
                  conversation list, paired catalogue follows, archive and delete (history.ts)
ui -> transcript with sent-image tiles, exact permission choices, queue/stop/retry controls;
      the Messages list of every conversation written in; files the agent
      published, and referenced images, read back verified (held-files.tsx)

A message is text plus image references. Bytes are staged at attach time and
a draft file carries its own upload state; `sendDraft` is the one place that
declines a draft, always with a reason.

The gateway Agent owns work. Local tabs only retain drafts, server identity,
and displayed receipts; closing a tab never stops another surface's Agent.
application/saved-tabs restores remote references under fresh local names from
the existing allocator, fencing retired callbacks (restored-lifetimes tests).
attachFiles owns placement identity; resources.ts exposes immutable resource values.
queries/attachment-resources owns shared original retention classification
and resource-wide preview eviction.

## `src/conversation/testing.ts`

What another context's tests may take from the conversation vertical.

The barrel (`index.ts`) is what product code imports, and it also exports
components, which drag the whole design system into a test that wanted one
predicate. The alternatives are worse: reaching past the barrel into
`adapters/store/slice` and `application/ports`, or mocking it with a copy of
a rule — a copy that keeps passing after the rule changes.

This is the door instead: the store's commands, the scenario substitute, the
typed errors, the hook, and the pure parts of the barrel, with no component
among them. A test that needs the barrel mocked mocks it with this module, so
there is one definition of everything it uses. Product code does not import
this file.

## `src/desktop/adapters/window-zoom.ts`

The window's zoom (`model/window-zoom.ts`): remembered like the window's
other preferences, and put into effect by the host, which zooms the whole
page as a browser does. The page never scales itself: a CSS `zoom` or a
transform would leave every measured length (a drag, a FLIP, a resize) in
a different unit from the styles written back.

Only a native host can zoom its webview. In a browser the browser's own
zoom is the person's, so nothing is bound there and no key is taken
(`useZoomAvailable`).

The zoom in effect is carried on the page's root as `--desktop-zoom` and
`data-zoom`, once the host has applied it. The stylesheet divides by it
the few lengths the host owns in screen points, which the page's zoom does
not scale (the room for the traffic lights, `styles.css`).

## `src/desktop/app-mode/index.ts`

App modes: Simple, the default, and Advanced, where the person picks the
features they want. A surface asks `useFeature(id)` and is told whether to
show it; it never asks which mode is in force.

```text
  Settings › Advanced › Mode ──┐
  (an agent, later, once the   ├──▶ changeFeatures ──▶ stored preference
   gateway's policy allows)  ──┘    (adapters/)        nessa.desktop.app-mode
                                                              │
  sidebar, … ◀── useFeature(id) ◀── featureOn (model/) ◀──────┘
```

`model/app-mode.ts` owns the feature table, what each mode shows, and the
one way the settings change; `adapters/app-mode-preference.ts` remembers
them and hands them to React. A kit component in nessa_ui never reads a
mode: the window passes it what to show.

To add a feature, add a row to `appFeatures` and read it with
`useFeature` where it is drawn; Settings lists it on its own.

## `src/desktop/app-mode/model/app-mode.ts`

How much of the app a person sees. **Simple**, the default, shows a fixed,
calm set of features that nobody has to choose. **Advanced** lets the
person choose: each feature has a switch in Settings › Advanced › Mode.

Every feature the mode can hide is one row of `appFeatures`: what Settings
calls it, whether Simple shows it, and whether Advanced shows it until the
person says otherwise. A surface asks only "is this feature on?"
(`featureOn`), never which mode is in force, so a feature can move between
modes, or a new mode can come, without touching what reads it.

```text
  FeatureChange ──▶ applyFeatureChange ──▶ FeatureSettings ──▶ featureOn(id)
  (Settings now,     the one way the           mode + the          what every
   an agent later)   settings change           person's picks      surface reads
```

The person's picks are kept while Simple is in force, so turning Advanced
back on brings them back; they apply only in Advanced.

## `src/desktop/split-panes/adapters/dom/marks.ts`

Every name on the page a host writes for split panes, or reads from them —
published here, once. A host's code and tests derive them where they can,
and spell them where JSX needs a literal attribute; either way they are
held to this set. Each begins `data-split-`, `data-drag-` or `split-panes-`, so
a host's stylesheets, which cannot import this, are held to it by what
they spell: `src/desktop/styles.test.ts` refuses any name of those three
families, written out whole in a host's stylesheet, code or test, or in a
verification script — or read as `dataset.splitX` / `dataset.dragX` — that
is not one of these. A name built at runtime (a template, a joined string)
is not something it can read.

The frame's own names (`data-pane-key`, `data-flip`, `data-flip-id`) are
spread by the host from the grid's `frame` rather than spelled, and FLIP's
`data-flip="slide"` is FLIP's markup; they keep the names FLIP and the
verification scripts have always used.

## `src/desktop/subagents/index.ts`

The desktop window's subagents (ADR 329): the agents a conversation puts
to work, in a panel of its own. It imports the workspace and the widget
contract, and neither imports it (`scripts/architecture/desktop-verticals.mjs`).

```text
  composition (main.tsx, dependencies.ts)
       │ sample source, joined under `sample`, or unread
       ▼
  SubagentsProvider (adapters/react/source-context.tsx)
       │
       ▼
  ui/plugin.tsx ── useWidget ──▶ application/widget-state.ts
       │                              │ preview, listing, source
       ├── SessionAccessory ──▶ ui/subagent-stack.tsx
       ▼
  ui/subagents-panel.tsx ── list, then one child's read-only transcript
       │
       ▼
  application/ports.ts: SubagentSource, joinSubagentSources
       │ implemented, for the sample, by adapters/in-memory/sample-source.ts
```

`model/` is the child as the panel shows it, and the tagline a seed picks.
`application/` is the source, the join, the widget's answer, and which
child a conversation has open — other verticals reach that choice through
`useOpenSubagent`, not the map. The header stack opens the panel without
choosing a child. Counts are the desktop's (`../model/counts.ts`);
times are the workspace's.

## `src/desktop/ui/icons/icon-contract.ts`

The window's icon vocabulary. It mirrors the icon contract in nessa_ui's
design-system contract ("Icon ownership", "React 19 public API"):

| here                   | nessa_ui               |
| ---------------------- | ---------------------- |
| `DesktopIconProps`     | `NessaIconProps`       |
| `DesktopIconComponent` | `NessaIconComponent`   |
| `DesktopIconRole`      | `NessaIconRole`, plus the app's own roles |
| `DesktopIconOverrides` | `NessaIconOverrides`   |
| `DesktopIconProvider`  | `NessaIconProvider`    |
| `useDesktopIcon`       | `useNessaIcon`         |

nessa_ui has not built that contract yet, so it lives here until it does;
then these become its types, with the app's roles as an extension.

A family owns each role's artwork, viewbox, and stroke. The component that
shows an icon owns its size, colour (icons draw in `currentColor`),
animation, `aria-hidden`, and the accessible name of an icon-only control.

## `src/desktop/ui/icons/index.ts`

The window's icons: semantic roles resolved through providers to a family's
drawings. A mirror of nessa_ui's planned icon contract, kept here until the
design system ships it (see `icon-contract.ts`).

```text
icon-families ──▶ icon-provider ──▶ icon-resolution ──▶ icon-contract
      │                 │
      ▼                 ▼
 lucide-icons      nessa-icons (the built-in default)
```

An arrow points from a module to one it depends on. `icon-families` maps
each family id to its drawings and mounts the root provider from the
remembered choice.

## `src/desktop/ui/menu/index.ts`

The window's menus: nessa_ui's dropdown and context menus, whose rows the
kit's menu recipe draws — the item's icon leading, a check and any
shortcut trailing — on a solid card with the theme's light for the
highlight, and a chosen item that blinks once as the menu fades.

```text
callers ──▶ menu-parts ──▶ @nessa-ui/react/dropdown-menu
                │      └──▶ @nessa-ui/react/context-menu
                ▼
            menu.css ──▶ the popover surface in styles.css (.desktop-popover)
```

An arrow points from a module to one it depends on. A menu is a
`DropdownMenu` or `ContextMenu` root with its trigger and content; the
content says which kind it is, so the `Menu*` parts inside — items, labels,
separators, submenus — are written once and render in either.

The look lives in `menu.css` and selects any Radix menu that wears
`.desktop-popover`, so a menu still built from nessa_ui's parts directly
looks the same; these parts add the kind switching and the chosen blink.

## `src/desktop/ui/surface-switch.ts`

The one way the window animates from one live view to another: a theme
repainting every colour, a view standing in for another in the same place.

Two live surfaces animated on their own clocks — one fading in over another
that keeps painting, one sliding while the other jumps — show both at once,
labels over labels (CODING_STANDARDS.md, "Covers"). A switch here is one
coordinated transition instead: the browser photographs the window, makes
the change, photographs it again, and crossfades the two pictures
(`::view-transition-*` in `styles.css`). No
live layer is ever drawn through another, and nothing under the pictures
can be seen.

With reduced motion, or a webview that has no view transitions, the change
lands at once. `nessa/one-surface` refuses `startViewTransition` anywhere
else.

## `src/desktop/widgets/app/fixture/fixture-app.ts`

A fixture MCP App: a document that speaks the `ui/*` bridge by hand, as the
spec shows an app can without an SDK (*Transport Layer*), and puts what it
hears where a test or `verification/desktop/scripts/mcp-apps.mjs` can read
it. It is the app of the fixture server (`fixture-plugin.ts`).

What it does, by `data-fixture` control: `call-allowed` calls a tool the
server lets apps call, `call-hidden` one it does not; `fetch` asks the
network for a page no CSP of its declares; `fullscreen` asks for the
fullscreen mode; `message` sends its conversation a message as the app
(`ui/message`) and `context` gives the model context
(`ui/update-model-context`, #390); `close` asks the host to tear it down, and it answers the
teardown a moment later, as an app saving its work would; `navigate`,
`refresh`, `rewrite` and `forge` try what its sandbox must refuse. What it heard is
in `data-fixture-*` attributes on its body.

## `src/desktop/widgets/app/model/tool-call.ts`

The tool call an app was made for, and what of it the app has been told
(MCP Apps, *Data Passing*). The rules of the spec, as one function over
what was sent and where the call is now:

- `tool-input-partial` only while the input is incomplete, and never once
  `tool-input` is sent;
- `tool-input` at most once, with the complete arguments;
- `tool-result` at most once, and never before `tool-input`;
- `tool-cancelled` at most once, whatever was sent before it.

A call that ended before the view was ready is held and told in that
order when it is (`toolNotifications` is asked again on `initialized`).
A result cannot come without its arguments: a finished phase holds them.
A running call may not yet: `tool-input` waits until they are known, and
a finished call whose view never carried any holds `{}` so the result
can follow.

## `src/desktop/widgets/index.ts`

The desktop window's widgets (ADR 326): what a plugin draws, in a message,
in a chat's right panel, or in the window over the panes — the contract, the
registry the plugins are looked up in, and the hosts that draw them. It
knows no plugin, and imports no other vertical: the workspace imports it,
never the other way (`scripts/architecture/desktop-verticals.mjs`).

```text
  composition (main.tsx, dependencies.ts)
       │ native plugins, once ──▶ application/registry.ts ◀── app plugins, at run time
       ▼                                │ looked up by id (adapters/react/registry-context.tsx)
  WidgetRegistryProvider                ▼
                           ui/widget-answer.tsx ── plugin.useWidget(id) ──▶ WidgetAnswer
                                        │ asks model/host-table.ts what to draw
                                        ▼
           ui/inline-widget.tsx (a message's card), ui/widget-body.tsx (the panel's, the window's)
                                        │ the plugin's view, given its place, the host
                                        ▼ (ui/plugin.ts: WidgetHost) and the host context
                                  the workspace's chrome around them
```

An arrow points the way a plugin, or its answer, travels. `model/` holds
the pure parts: the reference, the states and places, and ADR 326's table
of what a host draws for each; `application/` the registry and a host's
Escape (`escape-stack.ts`), with no React in either; `adapters/` the
registry's React context and the host context read from the page; `ui/`
the contract a plugin implements and the hosts. `fixture/` is the sample
plugin composition registers while the sample workspace is in use.

`app/` is the `app` kind's renderer (ADR 344, #349), the hosts' view for an
MCP App, laid out the same way:

```text
  ui/widget-body.tsx, ui/inline-widget.tsx ──▶ app/ui/app-view.tsx ── one bridge per view
                                                   │ the proxy's <iframe>, on the sandbox origin
                                                   ▼
  app/adapters/dom/frame-transport.ts ── this frame's window and origin only ──▶ app/model/messages.ts
                                                   │ a typed copy of each message
                                                   ▼
  app/application/bridge.ts ── app/model/lifecycle.ts, tool-call.ts, host-context.ts, places.ts, csp.ts
                                                   │ the app's requests, by port
                                                   ▼
  app/application/ports.ts: the server (#348), the calls, the conversation, links, downloads, timers
```

The first arrow is what draws what; the rest point the way a message
travels, but the last, which points from a port to what implements it. The
proxy is `app/sandbox/proxy.html`; `app/fixture/` is a fixture server's app,
registered beside the sample workspace.

## `src/desktop/workspace/adapters/dom/measure.ts`

The room the panes have on the page: the pane grid's box as laid out, and
what the sidebar would give up if it folded. The one place the window is
measured for a change of layout, handed to the commands from composition
(`WorkspaceDependencies.measure`), so a split asked for by a key, a menu,
a drop or an agent is held to the same room.

Layout sizes only (`offsetWidth`, `offsetHeight`): a pane flying by FLIP
is drawn with a transform, and a change asked for mid-flight must be
measured against where things are, not where the motion shows them. The
panes stay laid out under the Agents overview, so what is measured while it
is open is the room they have.

The room last read is what a click places into, so the click does not lay
the page out. The grid and the sidebar are watched after that read: a
resize or a sidebar toggle writes the room again from the layout that
just happened, and a later click sees the geometry on screen.

## `src/desktop/workspace/adapters/dom/parked.ts`

Whether a column that slid away has finished sliding and can be parked:
out of reach and skipped by style, layout and paint.

Taking a big subtree out of reach changes what every descendant inherits
(`inert`, `visibility`), so the browser restyles all of them in that one
frame. Doing it on the key that folds the column made that frame miss the
budget, and doing it as the slide ends made the last frame miss it too
(#1177). Parked, the column is also `content-visibility: hidden`, set in
the same style change, so its descendants are skipped rather than
restyled. The column parks once its own transform transition has ended,
so the slide still paints its content all the way out. With no transition
(reduced motion, a column that starts away, a test DOM) it parks on the
next frame. Coming back unparks it in the same commit. Focus inside it
leaves on the fold's commit, as `inert` used to make it
(`useFocusLeavesOnFold`), so nothing types into a column on its way out.

## `src/desktop/workspace/adapters/store/access-commands.ts`

The composer's access command: the shield's choice, carried to whoever owns
the session's access (`usecases/access.ts`). A session the source has not
begun holds it for its first message. One begun asks the source at once,
while the agent is at work too: the gateway changes a running turn's access,
so the very next tool call is decided at the new mode. Only when the source
cannot take it during that turn (a message queued behind it, say) is it held
as pending, and asked again once a conversation arrives with no turn at work
(`effects.ts`, `applyPendingAccess`). Any other refusal shows the source's
mode again, and says why.

```ts
await store.dispatch(chooseAccess({ sessionId, mode: "full", initiator: "person" }))
```

## `src/desktop/workspace/adapters/store/paint-with-panes.ts`

A painted read of the workspace. The click that opens a pane folds the
sidebar in the same dispatch (`arranged`). Rendering the window for that
dispatch, and painting the fold on the next frame, each missed the frame
budget: the click was the window's render, and the next frame restyled
the session list.

A change that arrives with a new number of pane columns, or the same
number in a new shape (a swap, a drop, a pane moved under another), is
painted on the third frame, which is when the grid paints the new boxes
(`split-panes/ui/split-panes.tsx`). The next frame shows scene text that
was already laid out. The session list's measure and its tab stop wait
one frame more (`listPaintFrame`), so that commit does not restyle the
list. The count and the shape are recorded as painted on the box frame,
so a command that puts the old arrangement back waits for the grid again.
A change that does neither — a person's toggle, a focus move between
panes already open — is painted in the turn it happens. The value a row
or a pane compares is its own boolean, so a focus move renders the rows
that gained or lost it.

## `src/desktop/workspace/application/usecases/window.ts`

What the window shows, as its agents are told it: the one reading of the
workspace's state into a `ShownWindow` (`model/shown-window.ts`), and the
layout saying it is on screen.

```text
state ─▶ shownWindow ─▶ arrangement (null: nothing is said)
                    ├─▶ sidebar, session list: drawn now (`drawnColumns`)
                    ├─▶ showing: panes | agents | widget (`content`)
                    ├─▶ panel: drawn (`panelOpen`), the focused chat's tabs and front
                    └─▶ columns ─▶ panes: share %, focused, item
                                        item: listed session ─▶ conversation
                                              draft ─▶ draft
                                              widget ─▶ widget
```

## `src/desktop/workspace/model/failure.ts`

Why the source did not do what it was asked, as the workspace holds it: a
message marked not sent, an answer to an approval asked again, a
conversation or the index that could not be read. State keeps the
reason, never a sentence; the words a person is shown for each are the
UI's (`ui/failure-copy.ts`).

`unavailable`: not done now, or not known to be — no answer came, so the
call may or may not have been done, or the source answered "not now" and
did nothing; either way trying again is right, so a message is sent again
under its id and the source's updates say what happened. `unknown-session`: the source holds no such session, archived
ones included, and begins none under an archived id. `not-waiting`: the
approval or question was already answered, or never asked. `not-supported`: the source
has no such thing to do — a pin, or an answer it does not offer — so it
did nothing, and asking again changes nothing. `signed-out`: the window
could not connect because the gateway refused its credential — or, in a
browser preview, because this origin has no session to present — so the
request refused was not sent (a first message's conversation may already
have been created before the connection closed); asking again changes
nothing until it is signed in again.

`not-started`: this window was opened with no local server, so no chat
credential exists yet. `not-ready`: the host's startup of the server failed.
`still-starting`: that startup was still running when the host stopped
holding the window's read; no failure, so no startup screen, and the retry
clock connects once it is up.
`not-listening`: the server is not answering. `wrong-stage`: this window
and the server were asked for different stages; the two values are
`StageMismatch`, beside the reason, because a reason cannot carry them.

## `src/desktop/workspace/model/gateway-id.ts`

Composite gateway identity and status model (ADR 1417, #1419).

Every entity exposed to the Desktop workspace (section, channel, session,
terminal) belongs to one gateway. Local gateway IDs pass through unchanged
so single-gateway callers and existing layouts remain untouched; remote
gateway IDs are canonically qualified as:

```text
  gw:<encodeId(gatewayId)>:<encodeId(rawId)>
```

Because `encodeId` never emits `:` and is canonical (`model/id-encoding.ts`),
two gateways can each own `"default"`, `"gateway"`, or identical terminal IDs
without colliding in workspace state, split panes, or routing tables (G10).

## `src/desktop/workspace/model/overview/agents-glance.ts`

What the agents overview shows at a glance, and in what order: the
sessions waiting on the person first, then those working, then those that
finished and have not been looked at, then — when the filter lets idle
sessions through — the rest, earlier. Everything here is ids and counts,
so a view renders again only when a session changes group or place, never
for a streamed word.

A request the person has just answered is **held** in its place among the
waiting until its settle has played, even though the source already moved
the session on: the list re-flows once, when the settle ends, rather than
the row jumping into "Working" under the pointer.

The person can narrow it to one **group** — only what needs them, only
what is working, only what finished, only what is earlier — by choosing
its count in the header. The counts stay what the filter lets through, so
every other group can still be chosen from the same line; only the list
narrows, and what it says it keeps out is what the filter keeps out of
that group.

## `src/desktop/workspace/model/overview/peek.ts`

A peek at a session without opening it tells its turn's story, top to
bottom: what the person last asked, then what the agent did and said
since, in the order it happened — its steps, its edits, its words — and
what it is doing now. Read from the session's conversation; nothing here
is kept apart from it, and nothing is summarised: what is going on, in a
line, is the source's to say (`SessionSummary.now`).

A peek is a glance, drawn afresh for each session the keyboard lands on,
so it draws a bounded part of the turn: its latest `peekParts` parts —
steps, paragraphs, code, lists — and says there is more above, which the
session shows in full. A widget is not one of them: a plugin's view is the
session's to draw, so it is dropped before the parts are counted. Nor is a
file the agent published, whose card — and the bytes it reads back — is
the session's too. Nor is a note somebody left in the conversation, or a
record this read could not apply, which are no part of the turn.

## `src/desktop/workspace/ui/overview/overview-layer.tsx`

Where the Agents overview is drawn: a layer over the session list and the
panes, which stay laid out beneath it — out of reach, at the size and
scroll they had — so the room a pane command measures is the
panes' own whether the overview is open or not, and coming back lays
nothing out again. The layer is on the page with the workspace, open or
not, so its width — whether the peek fits beside the list — is known
before the overview opens, and its first frame is laid out once.

Escape is installed on the commit that opens, before paint, so it leaves
even though the list is not drawn yet (`overview.test.tsx`).

Opening is four paints (`overview.test.tsx`). The commit sets the content
and `data-open` only. The next frame marks the glass
(`data-overview-glass`), which quiets the sidebar's rows. The frame after covers the list and the panes
(`data-overview-covered` on the workspace, `data-covered` on this layer).
The frame after that mounts the overview. Leaving lifts the cover and drops
the overview in that commit (`overview.test.tsx`).

Leaving it — Escape, Open, or going anywhere else — gives the keyboard
back to the focused pane's composer after the cover lifts and the target
has had its paint (`focus.ts`, `focus.test.tsx`).

## `src/desktop/workspace/ui/row-focus.ts`

Where focus goes when the row holding it goes: archived, deleted, here or
on another device, from a menu, a button, a swipe or a question. One rule
for every way a row leaves, owned by the list it leaves: the same session's
row if the list draws it again (its session moved group), else the row now
at its place, or the last when it was the last, so the list's keys keep
working.

The list keeps focus itself while focus is in it (`useRowFocusKept`). A
menu or a question a row opened is drawn outside every list, so the row
notes its place as it opens one (`rowPlace`). As it closes, focus goes
back where it was; when that was the row or nothing, it goes by that place
(`focusRowPlace`): to the row, or past it when it went meanwhile, and only
ever in the list it was asked from. A dialog that outlives that menu, such
as Share, looks the session's row up when it closes (`focusSessionRow`).
A row inside an inert ancestor, such as a folded sidebar, cannot take
focus, so the lookup skips it.

## `src/desktop/workspace/ui/transcript/approval-gist.ts`

What an agent's command touches, read from its words so the card can say
it at a glance (`approval-card.tsx`): the programs it names and the sites it
names. The command itself stays the authority, and the card always shows
it: the gist only points at parts of it. A program can run another that
no word names (`rg --pre`, a hook, a file the same command wrote to a
folder on `PATH`), so the gist never claims to list everything it runs.

A command arrives as the agent's shell words (`cargo test -p gateway`) or
as a tool and its JSON input (`mcp__nessa__shell {"command":"curl …"}`).
A tool whose input carries a shell script — a `command` string, or a
`["bash", "-lc", "…"]` list — is read as that script; any other tool is
only its name.

The reading is a sketch, not a shell. It follows plain words, quotes,
escapes and the operators between programs (`;`, `&&`, `||`, `|`, `&`, a
newline); where it meets anything else — a substitution, a subshell, a
heredoc, a comment, an ANSI-C quote, a quote left open — it is not
`lined`, and the script is shown exactly as sent.

## `src/desktop/workspace/ui/transcript/said.tsx`

Words the window says about something it did not name itself — an MCP
App's server and tool (#390) — kept as words and names apart, so each name
is isolated from the words around it wherever it is shown: a name written
right to left cannot reorder the sentence it sits in, nor run into the name
beside it (Unicode bidi isolation). Drawn, a name is a `<bdi>` (`Saying`);
in an attribute, such as an accessible name, it is set between FSI and PDI
(`spoken`), the same isolation in plain text.

Isolation holds only while the name cannot end it, nor turn its own letters
round: a PDI in a name closes the `<bdi>` early, and the embedding after it
runs on over the words that follow; an override (U+202E, RLO) shows
`evil`, RLO, `gnp.exe` as `evilexe.png`. So every bidi control a name
carries — the embeddings and overrides (U+202A–U+202E), the isolates
(U+2066–U+2069), the marks (U+200E, U+200F, U+061C), and the line and
paragraph separators (U+0085, U+2028, U+2029) — is shown as
U+FFFD, the replacement character, before the name is isolated
(`shownName`): seen, and doing nothing. A sentence that repeats those names
(`naming`) isolates each of them the same way, and leaves every other word.

## `src/icon-preview.tsx`

A dev-only surface for choosing the app icon, served at /icon.html by
`pnpm dev`. It is not part of the production bundle — only index.html is.

The direction is in design.md: a soft fluid wash, grain, and the agent's
circular painting on top. No line work — the component's `contours`, `waves`
and `rings` were all rendered here against these palettes and rejected on
sight, so `pattern="none"` is not an oversight.

This composes the real `GradientSurface` rather than a mock, so the shipped
icon has something exact to match. It cannot *be* the shipped icon: that is
rasterised by resvg, which runs no CSS.

Everything is drawn at three sizes, because a wash that reads beautifully at
224px can collapse into a coloured square at 16px — which is the whole reason
the tray icon is a different painting today.

## `src/onboarding/ui/setup-chrome.tsx`

Setup's own chrome: the way back and the way out — round glass buttons
floating in the window's top corners, Back on the left and Close on the
right, where a sheet on a phone keeps them.

It belongs to the window rather than to the step, so a control that is
always there is not re-mounted by every step. It comes in with the pane once
the window has formed (`styles.css`): over the glow, buttons hanging in
empty space gave the shape away before the light did. Escape leaves from the
first frame. While the finished window flies into the menu bar neither is
drawn, as there is nothing left to go back to or close.

Drawn window controls were never convincing — they have to reimplement every
state the system already draws, and the one that could not do anything had to
either look broken or lie. Two quiet marks ask for none of that.

## `src/onboarding/ui/setup-gate.tsx`

What is on screen when setup is over and this window is still here.

What it says and which ways out it offers come from `setupRecovery`, because
the two endings that reach here are different news: a panel that never came
up can be tried again, and a panel that is already up cannot — there the one
thing left is this window, and offering a retry would summon what is standing
behind the sentence.

The close is always here. This window is undecorated: it has no title bar and
no close control of its own, so a screen without that button is a window
somebody has to kill.

A close that itself fails changes nothing but the note. The screen stays,
with its buttons still on it, rather than throwing out of an event handler
and taking the last controls with it.

## `src/panel/application/composer-expansion.ts`

Whether the panel takes an expansion change the composer proposes: `next`
the state proposed, `submitted` whether a submit proposed it (the UI reads
that from the composer's reason).

The composer offers to close its full-pane editor on every submit, because
sending is normally the end of writing. Submitting is not sending: the
gateway may be away, the draft may be files only or larger than the gateway
accepts, and in each the message is still in the editor and still needs
somewhere to be read. The composer cannot know which happened — the call it
makes to send is the same call either way — so the offer is declined for
every submit and the panel closes the pane itself once the draft has
actually gone (see `useComposer`).

Every other reason is the person leaving the pane, or the composer having to
take it away, and is always taken. Declining those would strand somebody
inside an editor whose exits had stopped working.

## `src/panel/ui/update-tab.tsx`

The update, once somebody has taken it: where it is going, what the release
said, and how far the download has got.

It restarts the app by itself when the download completes, so there is no
second confirmation here and no control to press. The one thing that can need
a decision is a refusal, and that replaces the bar with a sentence and a
retry.

The content is a card rather than text laid straight onto the tab. The panel
has a transparent surface mode in which it is only a tint over the desktop
(see `styles.css`), and `--foreground` over somebody's wallpaper is not text.
Everything in the panel that has to stay readable there carries its own
`--card` surface — the notice above the composer, the detail sheet, the
active tab pill — so the tab does the same thing rather than a new one.

The card is centred in the tab and its foot holds the state, so the four
things this tab can be showing — downloading with notes, downloading without
them, refused, and the moment the bar is full — are the same shape with
different contents, rather than a page that stops a fifth of the way down.

The bar is a `progressbar` with its values on it while the server declared a
length, and a bar with no value at all — which is what ARIA means by an
indeterminate one — when it did not. A live region was the alternative and is
worse: a percentage that changes a hundred times would be announced a hundred
times, over whatever else is being read. The two endings are the parts worth
interrupting for, and only the refusal is one this tab shows — success is the
app restarting.

## `src/desktop/widgets/app/sandbox/proxy.html`

The sandbox proxy for MCP Apps (MCP Apps 2026-01-26, *Sandbox proxy*).

Served on an origin of its own, never the window's: by a listener of its
own in the browser build (`app/sandbox/serve.ts`) and by the
`nessa-sandbox` scheme in the desktop app (`src-tauri/src/app_sandbox.rs`).
The window frames it with `sandbox="allow-scripts allow-same-origin"`.

It decides no policy: the host writes it (`app/model/csp.ts`). It says it is
ready; it applies the policy the host hands it to its own document, before
anything else, so its `frame-src` holds the app's frame wherever the app
navigates it; it loads the one document the host hands it into the app's
frame, with `sandbox="allow-scripts"` (an opaque origin: the app reaches
neither this document, nor any other app's, nor storage), which inherits
the policy and carries it too; and it relays messages between the two. What
it enforces itself is the relay: only the host (its parent) and the app (its
frame) are heard; nothing is relayed before the document; methods under
`ui/notifications/sandbox-` are the host's and this proxy's — none is
relayed from the host to the app, and of the app's only the CSP reporter's
is passed on; and the app's departure, after which nothing more is relayed
and the frame is removed. The departure is the proxy's own reading of the
frame (design L32). Each document of the frame says which it is — its
reporter, first in it, mints an id the document cannot read and says it
at once and in answer to each numbered check (only one the browser
delivered from this proxy) — and the first is pinned: a document naming
itself as another (a reload) is a departure. At every `load` of the frame,
heard here where nothing the app runs can reach, the proxy sends a check;
a document that does not answer it as the pinned one by the time the host
gives (an error page, a blank one, a rewritten one) is a departure. A
`load` alone is not one: WebKit fires one for a move to a fragment. Every
answer carries the token this proxy minted for the frame and wrote into
the reporter alone, as does the reporter's word on `pagehide` (the browser
no longer names the sender of a document that has gone), which says it
sooner while the app leaves the reporter in place. What its own policy
blocks, it reports the same way.
`verification/desktop/scripts/mcp-apps.mjs --only
escape-navigate,escape-refresh,escape-rewrite,departures,departures-back,forge`
holds each.
