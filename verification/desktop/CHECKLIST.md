# Desktop verification checklist

What we always test and reproduce on the desktop window. Each item names the
contract it holds (and where that contract is written), how to check it — a
script under [`scripts/`](scripts/) or manual steps — and the noise known to
be harmless. Why these exist and when to run them:
[Browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui).
How to run them: [`verification/README.md`](../README.md).

ADR 238 is [`docs/adr/done/238-desktop-workspace-frontend.md`](../../docs/adr/done/238-desktop-workspace-frontend.md);
its sections are cited as _ADR 238 › Section_. The window as a whole is
described in [`docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md) (_Minimal
desktop surface_ and the workspace section).

Every scripted item runs in **Chromium and WebKit** unless it says otherwise.
The app ships in WKWebView; Chrome alone is not evidence.

## Talk microphone handoff

- [ ] **An aborted Talk attempt releases only its own microphone tracks.**
  Abort between permission grant and the capture continuation stops both granted
  tracks before peer setup. Abort while the granted tracks are being read keeps
  the lease busy until the returning list can be stopped. A late grant for the
  old attempt leaves the reconnected attempt's tracks running until its own close. Abort during an
  outstanding answer stops the tracks immediately and refuses the connection
  when the answer returns, whether or not its data channel is already open.
  _Check:_ [`talk-permission-handoff.mjs`](scripts/talk-permission-handoff.mjs),
  with deterministic media and peer fixtures, and the `voice` step of
  `conversation-stress.mjs` for Talk, Pause, Resume and End through the window
  with a scripted provider. Contract: [Talk permission handoff](../../docs/state/services/desktop/workspace/talk-permission-handoff.md).

- [ ] **Real Talk refuses a busy desktop capture before browser effects.**
  A synthetic holder prevents audio construction, permission and peer creation.
  Talk keeps its own lease throughout both track stops, permits a fresh request
  after both are confirmed, and keeps the lease busy when a track throws or is
  still live. _Check:_ the capture cases in
  [`talk-permission-handoff.mjs`](scripts/talk-permission-handoff.mjs).
  Contract: [Desktop capture lease](../../docs/state/services/desktop/capture-lease.md).

## Seeded workspace load

Opt-in. Not part of `run-all`. The contract is
[UI workspace load](../../docs/design/ui-workspace-load.md).

- [ ] **Rendered count matches the generated count** on the Agents overview
  after Show All, on the columns session list for the opening channel, and
  on the sidebar branch after Show all. The collapsed branch is short of
  that channel. The page does not call `conversation.list`.
  _Check:_ `workspace-load.mjs` (defaults: `--mode prod`, the dry run of
  10,000 sessions). Chromium records split and drag frames through
  `lib/perf.mjs` at 4× after calibration. A frame over 50 ms is a finding,
  not a failure of this check. WebKit runs the journeys without that throttle.

## Startup bundle

Opt-in. Not part of `run-all`. The contract is
[startup bundle](../../docs/design/startup-bundle.md).

- [ ] **The window lists its chats from the startup chunks alone, and every
  asset arrives compressed.** Cold loads of a seeded large demo report first
  contentful paint, the first sidebar row, script bytes decoded and sent, and
  Chromium's script time; every script the browser accepted brotli for came
  with `Content-Encoding: br`.
  _Check:_ `startup-load.mjs --network local,remote --coding identity,compressed`
  (`--web <dist>` measures another build on the same seed). The size budget
  itself is CI's `pnpm bundle:check`.

## Alpha startup and stress

- [ ] **Send preserves a team profile chosen after the composer read the sole default.**
  The composer still shows the cached default when Send is pressed. There is one
  completed turn, the gateway keeps the other client's profile, and the composer
  displays that profile after refreshing. An explicit picker choice still binds
  the selected profile.
  _Check:_ [team-chat-profile-picker.ts](../eval/enterprise/stories/team-chat-profile-picker.ts).
  Contract: [Send in a team chat on a profile](../../docs/state/services/desktop/workspace/team-chat-profile.md).

- [ ] **An agent-authored thread report names its agent and keeps that origin.**
  The saved report source matches the child conversation and watched turn, and
  the window shows “Agent report from” with the child's chat pill. An ordinary
  message that imitates the report heading cannot acquire that line. Forking
  through the session row keeps the source in the saved copy, report pill and
  first model's carried history.
  _Check:_ `conversation-stress.mjs` (`delegate`) and
  `src/desktop/workspace/ui/transcript/chat-pill.test.tsx`.

- [ ] **Follower reference replay reaches its captured head.** After background
  turns settle, the verifier replays to a checkpoint candidate, closes that
  source, and captures the default event subscription's current committed head.
  Exact opaque cursor equality proves convergence; otherwise it resumes strictly
  after the applied candidate, preserving every ordered event through idle parking.
  Quiet, an intermediate empty batch, and a matching event count do not prove
  completion. Capture and replay share the existing 60-second overall deadline;
  stalled or ended streams fail, and closure is requested for every source;
  the client's abort gate owns late opens and close acknowledgements. Ordered event identity
  and count assertions remain unchanged.
  _Check:_ `lib/stress-followers.test.mjs` includes late, missing, empty, terminal,
  shared-deadline and late-open controls; `conversation-stress.mjs` uses it.

- [ ] **New user transcript text is visible on its first arrival frame.**
  The new user row starts opaque and rises by 8 px. A new agent row keeps the
  existing fade. In reduced motion both rows render at rest without an arrival
  animation.
  Run `NESSA_CHAT_PAINT_BROWSER=bundled node --test verification/desktop/scripts/lib/chat-paint.test.mjs`
  after installing Chromium and WebKit with `pnpm exec playwright install chromium webkit`.
  The test pauses each engine's animation at its first keyframe and reads the
  production transcript styles.

- [ ] **An open peer transcript shows a follow-up.** Open the granted chat
  after the first copy. Append one marked message on the grantor and confirm
  the retained cache stores it once. The follower's open transcript shows
  that exact message once without reopening the chat. Unsharing removes
  the chat from the follower's list.
  _Check:_ `verification/eval/enterprise/stories/shared-chat-follower-window.ts` in Chromium and WebKit.

- [ ] **Native paired catalogue stress uses the actual protected product child.**
  `conversation-stress.mjs` runs `native_paired_catalogue_stress` while its window,
  background conversations and followers remain active. `--pairedCatalogues` is
  the cycle count (default 1; raise it with the other load knobs). Hidden rows
  exceed the list bound. Replacement, restore, revoke, archive and reconnect
  preserve the independent granted-identity oracle; hidden activity and a former
  receiver's later replacement stay quiet. This native check runs once per
  browser engine; it does not claim that a browser itself holds native credentials.

Opt-in. Not part of `run-all`. It does not change the frame budget and it
does not replace `workspace-load.mjs`.

- [ ] **Cold and warm startup are measured on the sample workspace**, in
  Chromium and WebKit, production build. Cold is a fresh context (Chromium
  disables the HTTP cache). Warm is the second reload after a cache fill.
  The row keeps ready time, Navigation Timing, first contentful paint, heap
  when the browser exposes it, and the longest rAF gap. A missing navigation
  entry or a startup screen still up fails the row. There is no startup
  budget.
  _Check:_ `alpha-perf.mjs` (`startup`).
- [ ] **The layout's pane cap is filled, and one long seeded transcript
  scrolls.** The cap is `paneLimits.maxPanes`. One further split does not
  add a pane. The long transcript is 24 sessions, one transcript of 24
  messages, 4,000 ASCII characters in the plain part. Chromium records the
  refused split and the scroll at 4× CPU throttle. A frame over 50 ms is
  stored and does not fail the row. A pane past the cap, a short fill, a
  split chord that does not arrive, or a transcript that does not overflow,
  fails the row. A missing frame sample does not replace that result.
  _Check:_ `alpha-perf.mjs` (`panes`, `transcript`).
- [ ] **A scripted gateway is stressed only with `--with-gateway`, in
  Chromium and WebKit, columns.** The gateway stores `paneLimits.maxPanes`
  conversations. One of them has four copies of a 4,000-character user
  message; the scripted agent answers each with text. The scroll is
  recorded only after those replies are on the page. A transcript of the
  user lines alone fails the row. Cold and warm each
  ask the host for the endpoint, and the ready mark is that long
  conversation's session row, so the clock includes the list. The same
  window fills the pane cap and scrolls that transcript. `conversation.list`
  has to be complete (`seedHeld`); an incomplete list is not measured.
  This is not a catalogue walk.
  _Check:_ `alpha-perf.mjs --with-gateway` (`gateway-seed`, `gateway-startup`,
  `gateway-panes`, `gateway-transcript`).
- [ ] **Overview, drag, and split budgets stay in `perf-budget.mjs`.** A number
  there that misses 50 ms and matches `#588` / `#606` is that known result.
  The 10,000-session dry run stays in `workspace-load.mjs`.

## Performance budget

_ADR 238 › Context_: "Calm means no dropped frames" — no frame over 50 ms, in a
production build at 4× CPU throttling.

- [ ] **Every budgeted interaction stays under 50 ms per frame**, in both
  layouts: split right, split down, move, close, sidebar toggle, session-list
  toggle, send from a new session, typing, streaming into one of four panes, a
  pane dragged across zones (dropped, and cancelled), the Agents overview
  opened, walked, answered and left, and the composer's model picker opened,
  every model hovered and one chosen with a bar.
  _Check:_ `perf-budget.mjs` (defaults: `--mode prod --throttle 4 --runs 3`).
  Read max and median per row; every over-budget frame carries its Long
  Animation Frame attribution (scripts, forced layout, style-and-layout time).
  The JSON also retains the original sample origin, raw rAF gaps and trusted
  input timestamps/targets to distinguish preparation from the interaction;
  that evidence does not filter frames or change the budget decision.
- [ ] **Frame gaps use callback execution time.** Sampling `performance.now()`
  inside rAF keeps delayed callbacks, the interaction origin and attribution
  on one clock. A nominal frame timestamp must not shorten known blocking work.
  _Check:_ `lib/perf.test.mjs` (delayed timestamps and a zero first timestamp),
  `perf-budget.mjs` (known-cost calibration).
- [ ] **The budget decides on the unrounded frame** (#369). The table rounds
  maxima for display. A 50.1 ms frame fails when that table shows 50; an exact
  50 ms frame and a 49.6 ms frame pass.
  _Check:_ `lib/perf.test.mjs` (`frame budget`).
- [ ] **A base comparison labels a row only when its interval excludes zero.**
  `--base <url>` alternates a fresh base page and a fresh head page, pair by
  pair, on the same host. The difference is the head run's longest frame minus
  the base run's. The median of those differences carries a 95% bootstrap
  interval. The row is a regression when the whole interval is above zero, a
  win when it is below, and no change when zero is inside it, including on an
  endpoint. That label does not fail the row. The 50 ms budget still does, on
  the head runs. The JSON keeps every raw head run, as before, and the base runs.
  _Check:_ `lib/compare.test.mjs`.
- [ ] **Style-and-layout time is a duration on the performance clock** (#369). The
  sample shifts `start`, `renderStart`, and `styleAndLayoutStart` together
  onto the interaction. A zero phase start means that phase did not run, so
  the diagnostic is absent rather than a negative duration.
  _Check:_ `lib/perf.test.mjs` (`long animation frame clock`).
- [ ] **The ambient grain is a baked image, not a runtime noise filter** (#370).
  Its 160×160 PNG tile repeats with 0.06 opacity and normal blending — overlay
  blending would repaint the window under the veil. Keeping the texture in
  `ui/ambient-grain.png` avoids SVG turbulence in the GPU raster path
  (`src/desktop/styles.css`, `.desktop-grain`).
  _Check:_ `smoke.mjs` (`ambient-grain`), both engines/layouts; `perf-budget.mjs`
  checks the unchanged frame budget.
- [ ] **The drifting light is a scaled texture, not a live blur** (#1249).
  Each wash is painted once at 192px and the drift only transforms it.
  A full-size `filter: blur()` on that animation is re-rastered every frame
  in WebKit, and the Agents overview then cannot finish a row per frame
  inside its 10s wait. Show All on a 79-row list still has that deadline.
  _Check:_ `ambient-overview.mjs`, both engines.
- [ ] **The measurement works.** The calibration busy loop slows by roughly
  the throttle rate, and a 120 ms frame of known cost is measured and attributed.
  _Check:_ the `calibration` result of `perf-budget.mjs`; if it fails, no
  number below it means anything.
- [ ] **Each interaction did what it is named for** (a split added a pane, a
  move reordered, an answer removed a request), so a no-op cannot pass as fast.
  _Check:_ `perf-budget.mjs` fails a row with "did not do what it is named for".
- _Harmless:_ `--mode dev` numbers (StrictMode double effects, unminified
  code) are indicative only. A single headless outlier on one run is re-run
  `--headed` and with more `--runs` before it is reported.

## Titlebar safe area

_ADR 238 › The titlebar's safe area_: nothing is painted under the window's
controls — text, icons, images, code, or decorative art — in any frame.

- [ ] **Nothing painted under the traffic lights in any frame** across ⌘B,
  ⌥⌘S, the edge peek, a sidebar edge dragged to collapse and back, a resize
  through the breakpoints, a split and a close, Settings (open, ⌘B, peek,
  leave, and leaving with the sidebar hidden), a layout switch, a scrolled
  transcript, and the Agents overview — at 1440 × 900 and 1000 × 700.
  _Check:_ `safe-area.mjs`. It first proves the sampler catches a label placed
  at (8, 8) (`sampler-control`).
- [ ] **The titlebar's controls and the traffic lights share one row**: the
  controls are centred 24px below the window's top in every frame of ⌘B, rail
  open and closed, and the host centres the native buttons on that same line.
  _Check:_ `columns.mjs --only titlebar-row` for the page;
  `cargo test -p nessa-app --no-default-features --test traffic_lights` for the
  buttons in a real AppKit window (macOS) and the row height the two share.
- [ ] **The pane root stays unscrolled after a long conversation, reviews and
  a split.** Its transcript owns scrolling; the pane clips instead of retaining
  a scroll offset that can move its header above the titlebar (#1184).
  _Check:_ `columns.mjs --only pane-clipping` focuses an overflowing fixture
  with the pane's real styles; `conversation-stress.mjs` (`window`, full seeded
  sequence) records its offset and header geometry beside the list and panes alone.
- [ ] **Column titles sit inline after the controls when they fit, below when
  they do not**, and an inline title never overlaps a titlebar control.
  _ADR 238 › The titlebar's safe area_ (`titlePlacement`).
  ResizeObserver delivery measures only; the latest placement commits before
  the next paint, with no ResizeObserver loop error (#693).
  _Check:_ `responsive.mjs --only column-title`; drag a column edge slowly
  across the flip point by hand and watch for a flicker (the 12px hold).
- [ ] **Pane fitting starts after resize delivery.** Its first measurement may
  start another observer on the grid; it runs on the next animation frame,
  coalesces notifications, and retires with the source/grid. No native
  ErrorEvent or pageerror occurs on first load or 30 viewport changes in
  either layout. _Check:_ `resize-observers.mjs` (Chromium and WebKit), also
  included in `test:e2e:scripted`; the native event is checked separately
  because Chromium does not forward this loop error as a Playwright pageerror.
- [ ] **A column's titlebar action hides at once as it folds and shows once it
  has slid in; a pane's header stays painted as workspace bounds land.**
  _Check:_ manual, with
  `--headed` and a slowed animation (DevTools › Animations at 10%).
- _Harmless (exempt by design):_ titlebar rows themselves, tooltips and the
  hidden title sizer. Decorative art is **not** exempt: the picture band
  (`[data-sliver]`) and the night scene begin after the controls in the corner
  pane, including as workspace bounds change. Nor is the drag's copy: its
  layer clips it below the titlebar row (`drag.mjs`, `copy-under-controls`).

## Drag and drop

_ADR 238 › Drag and drop_ — its table (every phase, every event) and its
zone table are the contract; these are the rules a script holds, in Chrome
and WebKit, both layouts, 1440 × 900 and 1000 × 700:

- [ ] **One aim point: the pointer.** Once lifted, the copy glides until its
  centre is under the pointer and stays there; what the eye tracks is what
  aims. _Check:_ `drag.mjs` (`sweep-across-zones`, follows-pointer).
- [ ] **Every preview stays inside the grid and the window, every frame.**
  _Check:_ `drag.mjs` (`sweep-across-zones`, inside-grid and inside-window).
- [ ] **Panes move one way between zone changes.** _Check:_ `drag.mjs`
  (`sweep-across-zones`, one-way).
- [ ] **Zones are direction-aware**: a sideways sweep near a tall, narrow
  pane's top reaches its side, never above or below. _Check:_ `drag.mjs` (`sideways-top`).
  The receipt separates pointer event time, delivery time and DOM observation.
  Missing observations inside the model's 150 ms rest window fail the check;
  late announcements do not prove a decision made while moving.
- [ ] **A zone holds at its boundary** (another must win by 12px): ±6px
  jitter does not flicker it. _Check:_ `drag.mjs` (`boundary-jitter`).
- [ ] **The zone settles at rest**: approached fast, then still for 300 ms, a
  1px nudge changes nothing; a release after a pause drops on the zone at
  rest. _Check:_ `drag.mjs` (`rest-settles`); unit tests `split-panes/model/drag.test.ts`.
- [ ] **The middle of a tall pane offers Swap.** _Check:_ `drag.mjs` (`swap-in-tall-pane`).
- [ ] **Escape, or a release outside the window, cancels**: the copy flies
  home, the layout is unchanged, nothing is left lifted or transformed.
  _Check:_ `drag.mjs` (`escape-cancels`, `outside-cancels`). If an engine
  delivers no pointer event outside the viewport, the script says it could
  not run — check that release by hand in the app.
- [ ] **A lost pointer ends the press and the drag**: a move and a release
  over a zone after it start and drop nothing. _Check:_ `drag.mjs` (`lost-capture-then-move`).
- [ ] **Any change while carrying cancels at once** — a resize, ⌘W, ⇧⌘A (and
  every other command key, the store changing, Settings): nothing is left
  lifted right after, every pane stays inside the window every frame, nothing
  is painted under the controls, and the release drops nothing. _Check:_
  `drag.mjs` (`resize-mid-drag`, `command-mid-drag`); the rest in unit tests
  (`split-panes/adapters/dom/drag.test.tsx`,
  `workspace/adapters/dom/split-panes-drag.test.tsx`).
- [ ] **Only panes a person can see are targets**: a session carried while
  the overview covers the panes offers no zone and no placeholder, and its
  release changes nothing. _Check:_ `drag.mjs` (`overview-session-drop`, sessions in the sidebar).
- [ ] **A side column is never a target, and the revealed sidebar stays for
  the drag**: a session carried inside the sidebar revealed from the edge
  offers no zone and no placeholder, the reveal does not hide while the button
  is held, and the release changes nothing. _Check:_ `drag.mjs`
  (`peek-session-no-zone`, sidebar layout, both engines).
- [ ] **A pane carried over a docked side column finds no zone**: over the
  docked sidebar and the docked session list, no zone and no placeholder; the
  release there changes nothing. _Check:_ `drag.mjs` (`docked-columns-no-zone`,
  1440 × 900, both layouts).
- [ ] **A press freezes the edge reveal** (`src/desktop/model/edge-peek.ts`,
  its table): pressed within the reveal's 350 ms hide — the pointer just left
  it for a pane's header — it stays every frame of the drag, is no zone, and
  just past its edge a pane is a target; released away, it hides. A release
  the page missed, or the window's blur, ends the freeze. _Check:_ `drag.mjs`
  (`peek-press-while-hiding`); unit tests `edge-peek.test.ts`,
  `use-edge-peek.test.tsx`.
- [ ] **Only a drop that was previewed commits**: down, across and up in one
  task — before the copy is made, or lifted but before any preview — changes
  nothing. _Check:_ `drag.mjs` (`flick`). A release commits the zone shown as
  the button lifts, never one decided again then (a heading aging out as it
  lifts cancels nothing). _Check:_ unit tests `split-panes/model/drag.test.ts`,
  `split-panes/adapters/dom/drag.test.tsx`,
  `workspace/adapters/dom/split-panes-drag.test.tsx`.
- [ ] **A compact card never acquires pane-preview glass.** Cancel and drop,
  with full or reduced motion, neither set the pressing marker nor pulse the
  blur-restoration marker, including the four deferred release frames. The
  displayed swap commits on drop; cancel preserves order; both remove drag
  residue. _Check:_ `drag.mjs` (`compact-glass-release`, Chromium and WebKit),
  `split-panes/adapters/dom/drag.test.tsx`; resource ownership in
  [`pane frame budget`](../../docs/design/pane-frame-budget.md).
- [ ] **Only the primary button carries**: the right button joining the left
  mid-drag ends the drag; nothing is carried after it and its release drops
  nothing. _Check:_ `drag.mjs` (`chord-right-button`).
- [ ] **Nothing carried paints under the window controls.** The compact
  card is clipped below the titlebar during every frame.
  _Check:_ `drag.mjs` (`copy-under-controls`).
- [ ] **No text selection is left behind**, during or after a drag.
  _Check:_ `drag.mjs` (`sweep-across-zones`, `outside-cancels`).
- [ ] **The shown zone commits the same drop outcome.** The target highlight
  identifies the gesture's zone; the model's proposal determines the final
  layout. _Check:_ unit test `panes.test.ts`; `drag.mjs` (`stationary-drag-target`).
- [ ] **The carried card stays compact.** Its row-sized box keeps the same
  dimensions over every target and its centre follows the pointer within 2px;
  its title never stretches. It contains no transcript, image band or composer.
  _Check:_ `drag.mjs` (`compact-drag-card`; `--shots <dir>` saves target views),
  `workspace/adapters/dom/split-panes-drag.test.tsx`.
- [ ] **Live chats stay still during targeting.** Their rects stay within 2px
  of their starting geometry, pane material and body visibility stay unchanged,
  and the highlight marks the hovered half or whole pane. Release commits the
  split; cancellation leaves the layout unchanged and removes owned resources.
  _Check:_ `drag.mjs` (`stationary-drag-target`; every drag check's residue).
- [ ] **Workspace bounds land immediately and leave chats live.** Closing or swapping
  panes keeps their bodies and material visible. The zero-duration workspace
  flight skips geometry snapshots, releases drag previews, and cancels any
  prior flight without delayed body restoration.
  _Check:_ `drag.mjs` (`stationary-layout-flight`, `stationary-drop-commit`),
  `split-panes/adapters/dom/flip.test.tsx` (zero-duration and interrupted flights).
- _Harmless, and not a failure:_ a single read of a title's transforms in
  WebKit that mixes two moments. How the two stretch checks read a title is
  `recordShapeFrames` (`scripts/lib/shape-sampler.mjs`), and why, with the runs and probes, is #365.
  Also harmless: one agreed read of about a percent (both axes within two
  percent of 1, and the two scales within four percent of each other) while
  every running animation on that title shares one start time. That is the
  box and its counter-scale sampled a step apart inside the frame (#254).
  A read whose animations started apart, a larger stretch, or a title with
  no running animation still fails, in both engines.
- [ ] **A zone the fit rule refuses offers nothing; a session already on
  screen offers "Go to Pane".** _Check:_ manual (drag a session from the list
  onto four panes; drag an on-screen session).

## Panes and the fit rule

_ADR 238 › One fit rule for every change of layout_.

- [ ] **Every pane at least 300 × 220 after any change of layout**; a named
  side is that side or nothing (Split Right never silently splits down).
  _Check:_ unit tests in `pane-sizing`; by hand: ⇧⌘N repeatedly at 1100–1400
  px, with and without the overview open — the split is measured against the
  room the panes will have.
- [ ] **The session list's content sits evenly in its column.** Its search
  field and a row's highlight are as far from what is on their left — the
  sidebar's card, or with the sidebar away the window's edge — as from the
  panes on their right. _Check:_ `responsive.mjs --only list-gutter`
  (Chromium and WebKit, sidebar open and closed, including reserved scrollbars).
- [ ] **Side columns fold first for room, and come back when there is room.**
  _ADR 238 › Side columns_ table. _Check:_ `safe-area.mjs --only resize-breakpoints`
  exercises it; watch with `--headed`.
- [ ] **Where even folding cannot fit them, composers go compact rather than
  clip.** _Check:_ `responsive.mjs --only composer-chips` (no control overlaps
  another down to 600 px).
- [ ] **Empty drafts are never listed.** _ADR 238 › Decision_ (`model/`):
  "a draft is never listed". _Check:_ `smoke.mjs` (`draft-unlisted`).
- [ ] **What is typed and not sent survives** a layout change, Settings, and
  the pane showing another session. _ADR 238 › What is typed and not sent_.
  _Check:_ manual.

## Side rail

_Prototype, `workspace/ui/chrome/side-rail.*`, off until Settings › Advanced ›
Experimental turns it on; the rail stands beside the workspace in
`.workspace-window`, not inside it. `columns.mjs` turns it on for its checks._

- [ ] **Off by default, and off means absent**: no rail, no toggle, the
  workspace at the window's edge. _Check:_ `columns.mjs --only rail-off`;
  `smoke.mjs` (Experimental offers the side rail's switch, off).

- [ ] **The panes are one flat surface, not cards.** The chat area reaches the
  window's top, right and bottom edges; no pane draws a fill, rim or shadow of
  its own; a 1px hairline mid-gutter divides two panes, a column's from the
  window's top to its bottom, a row's to the surface's side or the column's
  hairline. Focus changes no pane's fill or elevation (the unfocused header
  dims). Both themes, beside and stacked. _Check:_ `columns.mjs --only pane-level`;
  `conversation-stress` step `window`.
- [ ] **Conversation content stays visible during toggles and when a pane mounts.**
  Pane bodies, including the composer, do not disappear and their fill does not
  darken as bounds land immediately, without a workspace FLIP. Independent
  sidebar and session-list motion remains. _Check:_ `columns.mjs --only content-visible`
  in both engines and layouts. Its split action opens a filled conversation and
  samples the new pane's body and header from their first mounted frame: full
  cumulative ancestor opacity, visible content and unit root/header transform.
  Once that split has settled, each shown night scene has laid out its text
  (`data-scene-ready` and `data-scene-complete`, content-visibility not hidden,
  layers wider than nothing). The wait returns when every shown scene is
  complete, not when the first one is: the pane already open is finished
  while the one just mounted is still taking its frames. The dim layer lays
  out first; rain, the lit layer, and steam lay out on the frame after.
  Drag previews must also retain content; verify
  these with the drag and focus checks when changing their motion.
- [ ] **No two columns overlap**, and nothing sits under the rail, in any
  combination of the rail, the sidebar, the session list and the Agents
  overview, at 1440, 1000 and 760 wide. _Check:_ `columns.mjs --only no-overlap`
  (Chromium and WebKit, both layouts).
- [ ] **Each pane's header is the window's top row**: New Session is in the
  window toolbar only in the layout without a session list (the session list's
  head holds it otherwise); ⌘N still opens a new conversation; each pane's one
  header sits in the toolbar's row; the frameless sidebar wash extends to the
  window top.
  Sidebar content clears the toolbar, with no card rim behind the traffic lights.
  Sidebar and session-list toggles are adjacent, followed by Back and Forward.
  The 48px rail starts its icons
  below the controls on every host. The toggle stays at the bottom-left control
  edge, including when both side columns are closed, and a folded rail has a
  reserved slot beside "nessa Studio" in the
  sidebar footer. With the sidebar shown, Agents draws "nessa Studio" clear of
  the toggle. Devices draws it in the same place, and the toggle does not move.
  _Check:_ `columns.mjs --only shell-chrome,rail-corner` (Chromium and
  WebKit, both layouts; coding standards gate 17).
- [ ] **Under an item's full view the workspace takes no keys**: ⌘B, ⇧⌘A and
  ⌥⌘S change nothing behind it. Its opaque view covers the workspace from the
  rail's edge to the window's other edges, top included. The titlebar stays
  above that view: its free room is the window's drag region, and its one
  control folds and reopens the rail. A point just below the titlebar lands
  in the view, not on a workspace card or chat control.
  _Check:_ `columns.mjs --only rail-view-inert`.
- [ ] **Devices keeps "nessa Studio" and its titlebar for the window**:
  "nessa Studio" stands in the bottom-left corner as in Agents, and the page
  fades out before the window's foot so its cards never sit under the words.
  A press in the titlebar's free room lands on a `data-tauri-drag-region`, so a drag
  moves the window and a double-click zooms it, as over a chat. _Check:_
  `conversation-stress` step `devices` (Chromium and WebKit, `local-auth.yml`).
- [ ] **A chat says where its agent runs**: the heading names This computer,
  Boat workspace, an SSH host or a paired machine, from the lease once there
  is one and from the channel's placement before. _Check:_
  `conversation-stress` step `channel` (a local channel's chat says This
  computer) and `transcript-heading.test.ts`.
- [ ] **Devices adds and manages each kind in place**: one grid of every
  device; Add device offers computer, phone and cloud; Add a phone draws
  Settings' pairing rows as cards and its code modal on top, giving focus
  back on Escape; Boat's page says Connected, Not connected, Locked or
  Unavailable with its one action (Unlock or a live token field); Boat is
  drawn as a boat on its tile and page, floating only while connected; the reach
  button sits in the code's card. _Check:_ `conversation-stress` step
  `devices` (Chromium and WebKit, `local-auth.yml`).
- [ ] **An item's view opens empty, and a slow load shows only text**: no
  loader before 3 s; still loading at 3 s, the kit's `LoadingText` sweeps
  "Loading Files" with no panel or border around it. _Check:_
  `columns.mjs --only rail-loading`.
- [ ] **The top bar clears the traffic lights regardless of the rail**:
  its controls keep their window positions as the rail opens and closes below
  them. _Check:_ `columns.mjs --only shell-chrome,titlebar-row,titlebar-steady`;
  `conversation-stress.mjs` step `rail` also sends and receives with it open.
- [ ] **The titlebar's controls never pass under the window's controls while
  the rail opens or closes**: every frame draws them between where they were
  and where they land. _Check:_
  `columns.mjs --only titlebar-steady`.
- [ ] **Toggling the rail moves things by transform only**: the width lands at
  once and FlipScope plays the columns back, so no frame lays text out again.
  _Check:_ `perf-budget.mjs` (production build) — not yet run for the rail.

## Keyboard and focus

_ADR 238 › Focus follows the focused pane_; keys in
`src/desktop/workspace/ui/layouts/shortcuts.ts`.

- [ ] **The caret lands in the focused pane's composer** after ⌘N, ⇧⌘N,
  ⌘\\ and a pick, ⇧⌘\\, ⌘1–4, ⇧⌘] and ⇧⌘[, and ⌘W. _Check:_ `focus.mjs` (`focus-panes`).
  Wait for the command's expected pane membership, destination, focus mark and
  composer together, with finite motion finished, within the existing 3 s
  settlement budget. The old pane's caret cannot complete a new-pane command.
- [ ] **A fast display still lands the caret after a split.** Frames every
  8ms, the flight still on its own 340ms clock: ⇧⌘N and ⇧⌘\\ leave the caret
  in the new pane's composer. A search of thirty frames ends inside that
  flight. _Check:_ `focus.mjs` (`focus-fast-frames`).
- [ ] **Closing ⌘K without a pick, or Settings, gives focus back** to what
  opened it. _Check:_ `focus.mjs` (`focus-panes`).
- [ ] **A channel's "Your own" writer takes the caret and gives focus back.**
  Choosing Your own, or View, opens the writer with the caret in its field.
  Escape closes it and saves nothing. Focus returns to the row's menu when the
  writer came from the menu (its item is gone by then), and to View when it
  came from View. _Check:_ `conversation-stress.mjs --only style`.
- [ ] **Replacing a workspace layout retires queued focus settlement**: deliver
  all held callbacks after the old workspace unmounts (at least one must have
  been queued); they enqueue zero new frame
  work, and the current layout still focuses its composer. _Check:_ `focus.mjs`
  (`focus-retired-layout`); [frame lifetime](../../docs/design/ui-workspace-load.md#focus-frame-lifetime-730), #730.
- [ ] **Keys during incremental overview rendering use the mounted prefix.**
  The probe is armed before opening and performs End/Down/Home in the same
  callback that observes eligible rows, retaining its own measurements.
  _Check:_ `focus.mjs` (`focus-overview-arriving`), `lib/overview-keyboard.test.mjs`.
- [ ] **Bound workspace keys stay consumed while their actions are unavailable.**
  With the quick switcher open, ⌘N and ⌘W prevent the native default, leave the
  panes unchanged, and retain the switcher. An unbound key remains unconsumed;
  closing the switcher restores ordinary split commands, observed by the exact
  additional pane within the existing 3 s pane-count budget.
  _Check:_ `focus.mjs` (`focus-bound-keys`), [workspace shortcuts](../../docs/design/workspace-shortcuts.md).
- [ ] **A burst of keys leaves a working window**: no error, a focused pane.
  _Check:_ `focus.mjs` (`focus-mash`).
- [ ] **A pane command from the overview**: one that is a navigation leaves
  it even when it changes nothing (⌘ and the focused pane's number, ⇧⌘[ at
  the first pane) and the caret lands in the focused pane's composer; one
  that changes nothing and is not a navigation (⌃⌥← at the edge) leaves the
  overview where it is. _Check:_ `focus.mjs` (`focus-overview`).
- [ ] **Both layouts answer the same keys with the same parts.** _Check:_
  unit test `layouts.test.tsx`; every script runs both layouts.
- _Harmless:_ in dev, StrictMode runs effects twice; if focus looks wrong only
  in dev, confirm with `--mode prod` before reporting.

## Agents overview

- [ ] **An empty Agents view has no enclosing card rim or fill.** The existing
  empty overview case in `overview.test.tsx` checks that its surface stays bare.

Header and group measurements wait for the published `data-overview-listed`
marker, including a reopened list; finite motion finishing does not mean its
deferred rows have all mounted. The sampling order is in
[UI workspace load](../../docs/design/ui-workspace-load.md#verification-sampling-order).

- [ ] **Complete-list drawing has its own result**, independent of focus on a
  mounted prefix: `focus.mjs` (`focus-overview-complete-list`) still requires the
  published marker within 2,000 ms. Focus/navigation waits for a focused mounted
  row (and a mounted successor before Down), without requiring later rows.

_ADR 238 › What fills the content region_ (the overview is workspace state).

- [ ] **It is always offered**: on a fresh profile, with nothing stored, the
  sidebar shows "Agents" (and no separate Needs you or Running rows) and ⇧⌘A
  opens it. _Check:_ `smoke.mjs` (`overview`); unit test `layouts.test.tsx`.
- [ ] **⇧⌘A and the sidebar's Agents entry open it; asked again, it stays.**
  _Check:_ `focus.mjs` (`focus-overview`), `smoke.mjs` (`overview`).
- [ ] **The keyboard walks its items; ⌘↩ allows, ⌘⌫ denies, ⌘R replies**, and
  the caret stays in the overview after an answer. _Check:_ `focus.mjs`
  (`focus-overview`, the walk); `perf-budget.mjs --only overview-answer` (answer lands); ⌘⌫ and ⌘R by hand.
- [ ] **Each request shows its answers when pointed at or reached by the
  keyboard**: at rest a request row shows its title and time,
  its why and its command, and no answers — nor room kept for them: the why
  and the command run on to the time (the row's 12px gap before it, ±4).
  Pointed at, or with the keyboard visibly on it (`:focus-visible`), Deny and
  Allow Once (⌥ turns it into Always Allow where offered) take the time's
  place at its end, sliding in (at once with less motion); the row's height
  and the list do not change. A keyboard-focused row or answer button keeps
  its controls visible and its time hidden while the pointer explores another
  row; both rows can show controls. A row clicked and chosen without visible
  keyboard focus (its peek beside the list) shows none while the pointer is
  on another row or off the list. The
  answers carry no tooltip; each names its chord (`aria-keyshortcuts`);
  labels ≥ 4.5:1. _Check:_ `responsive.mjs --only overview-row-answers`
  (Chromium and WebKit); unit tests `overview.test.tsx`.
- [ ] **An answered request lands where the source now puts it**: no
  label on the row and no ring, box or line around it. Taken, the row waits
  quietly until the source moves its session on (at most 2s; then it shows
  as the workspace holds it). The final group and gap are placed immediately,
  without departing copies, blur, scale or list-item travel; unrelated row
  identities and visibility stay intact. Group changes and inline expansion
  use the same immediate list placement. A mounted conversation stays fully
  opaque through its ancestors from its first frame on opening, answering
  into another session, and inline expansion. Non-conversation affordances
  retain their own motion. Deny follows the same lifecycle. The live
  region says "Allowed: <title>" / "Denied: <title>". Normal and reduced
  motion preserve focus, selection, held/source-delay, refused/new-request,
  and unmount cleanup semantics. _Check:_ `responsive.mjs --only overview-leave`
  (Chromium and WebKit), with its old-owner omission; public unit tests
  `overview.test.tsx`.
- [ ] **The edge between the list and the peek resizes, as the window's
  other edges do**: at rest nothing of it shows — no fill, shadow, border or
  glow over the peek's hairline; near the pointer, or with the keyboard on
  it, the edge light glows along it. Dragged, the boundary follows the
  pointer (+120px moves it 120px); ← / → move it 16px; a double-click restores
  the even split. The list keeps at least 340px and the peek 320px, dragged
  or as the window narrows, and the dragged width holds while the window is
  open (the layer's state, not a stored preference). It is a separator
  (`aria-valuenow`/`min`/`max`) and a tab stop between the list and the
  peek. The peek's content — header, where it stands, the story and the
  reply — is one column centred in the peek at every width (its gaps either
  side equal ±2px, their edges shared ±1px). What the peek says scrolls above its reply pill,
  as a pane's transcript does above its composer (fading 20px at its edges):
  nothing is drawn behind the pill at any scroll, and the last line scrolls
  clear of it. _Check:_ `responsive.mjs --only
  overview-edge` (Chromium and WebKit); its place in the tab order, by hand.
- [ ] **One press answers one request** (_ADR 238 › What fills the content
  region_): a held ⌘↩ answers one; two queued ⌘↩ events stamped within
  250ms answer one, even as the first moves focus to the next request. The
  queued pair uses synthetic DOM events (`isTrusted: false`), records its actual
  timestamps and targets, and tests browser routing and the guard; the held-key
  check keeps real browser input coverage. A held ↩
  on a pane card's Allow Once answers one and sends nothing typed; a double
  click on Deny or Always Allow answers one. _Check:_ `focus.mjs`
  (`focus-answers-overview`, `focus-answers-card`); unit tests `walk.test.ts`,
  `overview.test.tsx`, `approval-request.test.tsx`, `composer.test.tsx`.
- [ ] **Escape, or anywhere else chosen, goes back to the panes** with the
  caret in the focused pane's composer — Escape straight after ⇧⌘A too, before
  the keyboard has landed on a row. _Check:_ `focus.mjs` (`focus-overview`,
  "⇧⌘A then Escape at once").
- [ ] **⌘R keeps the keyboard in the reply pill**: straight after ↓, with
  the words typed at once, every key lands in the pill of the row ↓ went to;
  sending, which moves the row from Needs you to Working and draws its pill
  anew, leaves the caret in that session's pill. _Check:_ `focus.mjs`
  (`focus-reply`, 1440 × 900 and 1000 × 700); unit test `overview.test.tsx`.
- [ ] **Focus the overview loses, it gives back**: whatever takes the focused
  element off the page, if only to put it back — its session changing group
  (`focus-regroup-row`), the peek beneath its row going (`-peek`), its row
  moved within its list (`focus-gives-back-moved`, which also holds the list
  where the person scrolled it: focus is given back on the next frame,
  without scrolling, and not over focus that landed elsewhere first; a moved
  element that is still on the page gets focus itself, so a reply being
  typed in a pill beneath a moved row keeps its caret: `-moved-pill`), the peek beside the list
  going as the window narrows (`-beside`), Show All once nothing is left out
  (`-show-all`), a count leaving the line (`responsive.mjs`,
  `overview-counts`) — the keyboard goes to that session's row, or else the
  current row, or the list, and the arrows walk it. Focus the person moved
  with a press elsewhere stays where they put it, even when the element goes
  in the same task (`focus-regroup-away`); a press that leaves focus where it
  is (the titlebar's drag strip) changes nothing (`focus-regroup-held`). _Check:_ `focus.mjs`, as named;
  unit test `overview.test.tsx`. Focus lost while the window is away
  (another app, or tabbed out of the page) is given back when it returns,
  unless the press that brings the window back puts it somewhere itself:
  _check:_ manual, in the app (a headless page never loses the window), and
  the unit test.
- [ ] **The sidebar marks what is shown**: Agents while the overview is, a
  channel or session only while the panes are. _Check:_ manual.
- [ ] **The header holds its place; only the list scrolls.** The title, its
  counts and the filter stay where they are while the list scrolls to its
  end; the list begins below the header and its top edge fades (a mask)
  rather than cutting a row. "Needs you" is shown only while something
  waits. _Check:_ `responsive.mjs --only overview-header` (Chromium and
  WebKit, at 1440 × 560 so the list must scroll); unit tests in
  `overview.test.tsx` for the empty section.
- [ ] **A count shows its group alone** (_ADR 238 › Showing one group
  alone_): the header's counts are toggle buttons reached from the filter by
  Tab (⌥Tab in WebKit); one chosen lists only its group and reads as pressed
  (`aria-pressed`), no count and not the header moving; chosen again, every
  group is back; with one chosen, the first Escape shows every group and the
  overview stays, the next leaves. With Needs you chosen and every request
  answered, "Nothing needs you" heads the list with the session looked at
  still listed and chosen beneath, under its new heading; once it rests, the
  filter keeping it out, no count counts it; its count, let go at nought from
  the keyboard, gives the keyboard to the list, whose arrows walk it — never
  `<body>`. _Check:_ `responsive.mjs --only overview-counts` (Chromium and
  WebKit, both layouts, its default); unit tests
  `overview.test.tsx` (the counts show one group alone, the footer's count and
  Show All under a group), `commands.test.ts` (the group's table),
  `agents-glance.test.ts`.
- [ ] **The peek tells the turn's story** (_ADR 238 › The peek tells the
  turn's story_): the source's line of what is going on (one line), then the
  person's latest message, "Earlier in this turn · Open" where the turn holds
  more than the peek draws (at most 24 parts), the agent's latest work in
  order, and the request last, each below the one before; a long turn scrolls
  within the peek while the list's header holds; beneath a row (760px wide),
  the story is reached from its row by Tab (⌥Tab in WebKit), keeps its
  scrollbar, and scrolls on PageDown and End without the list moving the
  keyboard away. _Check:_ `responsive.mjs --only overview-story` (Chromium
  and WebKit, both layouts, its default; 1440 × 640, then 760 × 640); unit
  tests `overview.test.tsx` (the peek tells the turn's story; the peek's
  story is bounded), `peek.test.ts`,
  `in-memory-source.test.ts` (the source's line at each beat).


## Widgets

_ADR 326_ ([`docs/adr/done/326-widgets.md`](../../docs/adr/done/326-widgets.md)):
a plugin's view is drawn inline in a message, as a tab in its chat's right
panel, or in the window over the panes; Escape and focus as its _Focus_ and _Escape_ say. The
scripts drive the sample plugin the sample workspace registers
(`src/desktop/widgets/fixture/`), on its session "Widget hosts, every state".

- [ ] **A card opens its widget as a tab in its chat's panel, and the window
  over the panes, and Escape goes back** — a tab in the panel beside the panes,
  no pane added, the caret in its body; the window inside the chat area and
  clear of the session list, the caret in its body; its body and header fully
  opaque and its root/header at unit transform from the first mounted frame,
  because it covers the main chat; the panes as they were after Escape, the
  caret back in the chat's composer.
  _Check:_ `widgets.mjs --only card-panel-window`.
- [ ] **The window is left as the overview is, with ⌘W its own**: its close,
  ⌘W (no pane beneath it closes), a session chosen; ⇧⌘A from it opens the
  overview. _ADR 326 › Places._ _Check:_ `widgets.mjs --only window-left`.
- [ ] **Escape steps back in a view first, and the caret stays in the widget**:
  a detail open in the panel or the window is closed by Escape, the caret falls
  back to the widget's body, a second detail is still Escape's to close; in
  the window the next Escape goes back to the panes; a panel's tab is never
  closed by Escape. _Check:_ `widgets.mjs --only escape-steps`.
- [ ] **What a host cannot draw, it says**: the off and missing cards say the
  hosts' own lines (`hostDraws`, read from the page). _ADR 326 › What a host
  draws._ _Check:_ `widgets.mjs --only off-missing` (`--mode dev`); every row
  of the table, in every place, is `host-table.test.ts` and `hosts.test.tsx`.
- [ ] **Opening a widget in the panel puts the caret in its body; ⌘1 brings it
  back to the chat's composer; the last tab closed hands it to the composer.**
  _ADR 238 › Focus follows the focused pane_, as ADR 326 amends it.
  _Check:_ `widgets.mjs --only focus-keys`.
- [ ] **Escape from a session row leaves the window; from the search, it
  clears the query first and leaves on the next.** _Check:_ `widgets.mjs
  --only escape-row-search` (the search: three columns, which has the list).
- [ ] **With the edge peek shown over the window, Escape dismisses the peek
  and nothing more.** _Check:_ `widgets.mjs --only escape-peek`, run ten times
  in each engine and layout when the peek's Escape changes (it failed 2 of 8
  in WebKit while the peek's listener came an effect after its commit). In
  Settings, a dialog itself, Escape dismisses its own peek and Settings stays:
  `widgets.mjs --only escape-peek-settings`.
- [ ] **Beside the window the sidebar keeps the channel and the focused
  session marked, and the Agents entry unmarked**, in both layouts.
  _Check:_ `widgets.mjs --only sidebar-marks`.
- [ ] **A session row carried over the window finds no target**: no zone said,
  no placeholder, and the release changes neither the panes nor the window.
  _ADR 238 › Drag and drop_, the no-target row. _Check:_ `widgets.mjs --only
  drag-over-window`.
- [ ] **A view is told its place's size**, as the place changes: a card grown
  by its content alone and by a font, the panel laid out and after a window
  resize, the window after a resize — the size in its host context in whole
  pixels, within a pixel of the place's content box. _ADR 326 › The
  contract_ (the host context). _Check:_ `widgets.mjs --only host-size`; it
  fails when the observer stops after its first report.
- [ ] **The panel's tab, head and body fit a narrow, short window**, and the
  window's at the same size: no header overflow, the trail and its tab's close
  inside it, the body with room. _Check:_ `widgets.mjs --only narrow-short` (1000 ×
  560, three panes).

## Subagents

The read-only sample panel (ADR 329, #330, #331, #332): a conversation's
widget opens a list of the agents it put to work, and one child's
conversation. The sample fills the retry-budget session only. No composer.
The same conversation's pane header shows those agents when the preview is
on.

- [ ] **The card opens a tab in the chat's right panel, no pane**, the list in activity
  order with a closed child called closed, and a child opens on its
  transcript. Focus stays in the panel. Expanded, the widget starts below the
  shared window toolbar and covers retained panes with the theme background.
  _Check:_ `subagents.mjs --only panel`.
- [ ] **The transcript follows a new line while it is at the end, and stays
  put when scrolled up.** _Check:_ `subagents.mjs --only panel`.
- [ ] **Escape steps back to the list.** In the panel a second Escape changes
  nothing more; in the window it returns to the panes. _Check:_
  `subagents.mjs --only panel`.
- [ ] **The list fits the panel in a narrow, short window.** _Check:_
  `subagents.mjs --only narrow` (1000 × 560).
- [ ] **The conversation's header shows its subagents, the busiest first.**
  Nothing is drawn for a conversation without them, or with the preview off
  (`subagent-stack.test.tsx`). A click opens it in the chat's right panel. At a narrow width the stack, the header's title and the
  pane's menu sit in the header without it overflowing and without
  overlapping, and the title keeps a positive width inside the header.
  A production Chromium run fails when the open's longest frame exceeds
  50 ms. _Check:_ `subagents.mjs --only narrow` (1000 × 560).
- [ ] **Chat context shows as a column in its own pane.** The header's button
  controls it and is pressed while it shows, and a new session's home offers
  none (`widgets.test.tsx`). In a pane of 40rem or more the column sits beside
  the conversation, inside the pane, 16 to 22rem wide, with nothing under it;
  in a narrower pane it lies over the conversation's right side, at the pane's
  right edge, at most 85% of the pane. A second click hides it. _Check:_
  `subagents.mjs --only context,context-narrow` (1440 × 900 and 1000 × 560).
- [ ] **The card's Open is measured the same way.** A production Chromium
  run at the same size fails when that click's longest frame exceeds
  50 ms. _Check:_ `subagents.mjs --only card-open` (1000 × 560).

## MCP Apps

_ADR 344_ ([`docs/adr/done/344-mcp-ui.md`](../../docs/adr/done/344-mcp-ui.md)),
#349: an MCP server's app is drawn behind a sandbox proxy on another origin,
inline or in its chat's right panel (its fullscreen), one live view at a time,
never over the chat area (#1220), and spoken to over the
`ui/*` bridge. The script drives the fixture app the sample workspace
registers (`src/desktop/widgets/app/fixture/`), on its session "An MCP App,
in its sandbox". Every row of the bridge's design table is a jsdom test
(`app/application/bridge.test.ts`, `app/ui/app-view.test.tsx`).

- [ ] **Actions in a discovered app wait for current finite host motion.**
  A same-origin nested-frame geometry control moves its transformed ancestor
  during mousemove; discovery remains available before motion finishes, and
  settlement on those same handles makes Close receive exactly one trusted
  click. This checks the demonstrated automation gap in #906, not the unproved
  cause of its original teardown failure. _Check:_ `mcp-apps.mjs --only moving-frame`.
- [ ] **It renders in its offered place, told its mode and its call** — the
  card's app live, told `inline`, its call's input and result, its frame as
  tall as the app says; its fullscreen request opens a tab in the chat's right
  panel, no pane, retiring the inline copy and leaving an Open row. The panel
  is the sole app frame, told `fullscreen`, fills its body, and receives its
  own fullscreen request's reply. The Open row focuses that same mount and
  tab. Apps offer no Open in Window action and leave chat panes in place.
  Closing or tearing down the panel retires it and retains the Open row;
  Open starts a fresh panel mount. _Check:_
  `mcp-apps.mjs --only inline,panel,window,teardown`.
  The bridge's L17a regression separately pins the original inline caller's
  exact reply id, mode and sandbox origin before opening can close its real
  transport; posting before retirement does not claim consumption by the
  retired iframe. No replacement frame is used as that caller's receipt.
- [ ] **The real-gateway huddle starts after background turns drain.** An
  expired drain refuses the step within the existing 120-second bound and
  releases the pause. Assertion failures and thrown browser errors capture
  the fixture before cleanup returns to the main conversation. _Checks:_
  `conversation-stress.mjs --only huddle`, `lib/stress-run.test.mjs` and
  `lib/stress-step-evidence.test.mjs`. The same identity/composer selection
  contract applies in both layouts (`lib/stress-conversation.test.mjs`).
- [ ] **`tools/call` is answered for an allowed tool and refused for a hidden
  one**, with the gateway's reason. _Check:_ `mcp-apps.mjs --only tools-call`.
- [ ] **An app's message lands in its conversation as the person's, saying
  which app wrote it** (#390, rows D1, D4, D17 of the desktop's table in
  [`docs/design/mcp-app-calls.md`](../../docs/design/mcp-app-calls.md#an-app-in-its-conversation-the-desktop-390)):
  `ui/message` is answered `{}`, and the transcript gains exactly one message
  of the person's with the app's words, labelled "Sent by show_fixture, from
  nessa-fixture" — wrapped, never cut, so with no `title`; each name in its
  own `<bdi>`; `data-message-app` `server/tool` — above its bubble, over the
  bubble's right edge (within 6 px) and inside the column; the person's own
  messages carry none; another while the sample's reply runs is refused
  (`isError: true`) and adds nothing; `ui/update-model-context` is refused
  "The sample has no model to give context to" (gate 7). The gateway's own
  path is `app-messages.test.ts`, `bridge.test.ts` and `app-review.mjs
  --only message`. _Check:_ `mcp-apps.mjs --only message`.
- [ ] **A request to an origin the app did not declare is blocked by its CSP,
  and the host says so** above the app. _Check:_ `mcp-apps.mjs --only csp`.
- [ ] **The app is on an opaque origin**: no parent or top document, no
  storage, no cookie; the proxy on another origin than the window.
  _Check:_ `mcp-apps.mjs --only isolation`.
- [ ] **An app cannot leave its frame for a page without its policy**: sent
  away by script, by `<meta refresh>`, or after rewriting its document
  (`document.open()`, which erases its reporter), its frame's navigation is
  refused by the proxy's policy (nothing reaches the other site). Either the
  app stays, live, in its own document (WebKit refuses the navigation before
  it leaves), or the frame is taken off the page and the host says it cannot
  show the app: within 5 s with its reporter in place (the reporter's word on
  `pagehide`), and after a rewrite once its frame's load goes unanswered.
  Forged proxy messages change nothing, and a forged report puts none of the
  app's words in the host's chrome. _#349 design, L32 and Sandbox._
  _Check:_ `mcp-apps.mjs --only escape-navigate,escape-refresh,escape-rewrite,forge`.
- [ ] **Every way the app's document is replaced is its departure, and
  nothing else is**: the real proxy, in the host's own frame, handed what the
  host's own builder writes with the host's deadline — another document in
  the frame (a reload, before or after the first load; a rewrite, closed or
  then sent away; a navigation or `about:blank`, even after the app
  dispatched checks of its own making, or had a frame of its own send them
  with `source` patched; a document with no reporter, one answering without
  the token, or one whose own frame answers with it) — reports the app gone
  once and relays nothing of it after (a reloaded document's own scripts
  included); an app left alone (which never hears the check, even having
  patched the event APIs), its links to a fragment of any kind (`<a>`,
  `<area>`, SVG, in a shadow root, `target="_self"`, a spaced `href`) and its
  moves to one by script (WebKit loads the frame for these), a first load
  held by an image the fixture leaves unanswered, going back across a move to
  a fragment (on a page of its own, where an answer to an earlier check,
  coming after a later load, ends no wait), an app forging departures, and a
  third party forging them and the check's answers at every proxy and app
  frame, are not; a host reply with no method of its own, after the app has
  defined `method` and `params` on `Object.prototype`, is not a check, and
  that app's departure is still reported; a `javascript:` rewrite does not
  run in Chromium, and in WebKit it runs and the unanswered load is the
  departure; a deadline no timer can wait loads
  nothing. _#349 design, L32; #388._ _Check:_ `mcp-apps.mjs --only
  departures,departures-back` (dev server: it imports the host's builder; it
  waits past the initialize deadline).
- [ ] **The test server's chart app goes live** (#423): handed to the real
  proxy as the host writes a document, it says `ui/initialize`, reaches
  live, and `#chart` shows the series from the tool result it was sent
  (`alpha 10, beta 20`), not a static page. _Check:_ `mcp-apps.mjs --only chart`
  (dev server: it imports the host's builder).
- [ ] **It is torn down on close**: its panel tab's close takes its proxy and
  app documents with it; an app asking to go is sent `ui/resource-teardown`,
  and its tab closes only once it answers. _Check:_ `mcp-apps.mjs --only teardown`.
- [ ] **In the desktop app** (by hand, `pnpm app`): the proxy loads from the
  `nessa-sandbox` scheme and the fixture app renders in each place.
  _ADR 344._ Not scriptable here: the scripts drive the browser build.
- [ ] **A real server's app works over a real gateway** (#384): in a browser
  preview signed in to a gateway of its own, the test MCP server's review app
  renders inline in the conversation where the agent called `review_rows`, in
  the sandbox; its calls to tools hidden from apps are refused, and it shows
  so; its destructive call waits on a review in the conversation's
  permissions, its origin the app, shown in the window, and the app shows
  the answer to the review's Allow and to its Deny (the card does not offer
  Always Allow); closing the panel tab of a mount with a
  call waiting withdraws the review, the window's card for it goes once it is
  withdrawn, and the inline mount stays. _#349
  design, L14 and L24._ _Check:_ `mcp-apps-gateway.mjs` (needs the gateway
  built and the agent, `--agent claude|codex`, signed in on the machine). The
  refusal of the hidden tool that declares no UI depends on #412.
- [ ] **An app's message and context, with no model key** (#550): with `--scripted`, the review app's message control opens a review; Allow lands the message in the transcript labelled as that app's, and its context control answers success. Chromium and WebKit share the conversation and send the same text, so each engine records execution ids before the click and requires exactly one new send, and the transcript row that was not already shown. The row has a visible caption with the exact sentence “Sent by review_rows, from mcptest”, both names isolated, and the comma on the tool's last line within 1 px of its final glyph. The scripted agent replays one recorded turn, then answers a later prompt with text and no tool call, so the check needs no Claude key and no user model key. _Check:_ `mcp-apps-gateway.mjs --scripted` (`message`, `context`). `messagesArrived` in `gateway-view.mjs`.
  Its message input reuses the release check's trusted-pointer entry before
  one real click. A missing fixture pending state is reported as missing input;
  an Allow is named only if the check actually clicked it. See the
  [sampling order](../../docs/design/ui-workspace-load.md#verification-sampling-order).
- [ ] **One tool call is drawn once** (#418): a harness reports one call as an
  announcement and then updates under its id (Codex three frames, or two
  in the recorded `review_rows` turn; Claude four), and the window draws it as one transcript step and one inline app
  frame, so the app mounts once. _#418 design._ _Check:_
  `mcp-apps-gateway.mjs --agent codex --scripted` and `--agent claude
  --scripted`, `renders`: its step and frame counts (no model, no sign-in: the
  scripted agent replays the recorded frames under the real gateway).

## Composer and approval card

- [ ] **The composer's row is what you set, a hairline, then what acts.**
  Attach, the model's short name (contained in its full name, which stays
  the chip's accessible name), access and thinking; a hairline; Talk and
  Send. No project or computer is offered, and nothing is drawn under the
  card. _Check:_ `conversation-stress` step `composer` (Chromium and WebKit,
  `local-auth.yml`).
- [ ] **A voice call is a rim on the composer's edge, never an orb.** While a
  call is open the rim lies over the composer and takes no presses; where
  the engine draws it (WebGL), the strip beside the card differs with the rim
  and without it and is steady without it, and where it cannot the composer
  wears a still ring (`data-rim="plain"`, never in Chromium). With no call
  there is no rim. With less motion nothing circles and neither brightness
  nor reach follows a voice (`voice/model/rim.test.ts`). Words said or heard
  stay on one line above the composer: the newest are kept, the older run off
  its start, and short words sit centred. _Check:_
  `conversation-stress` step `voice` (Chromium and WebKit, `local-auth.yml`).
- [ ] **Away from its composer, the call's switches are on the pill.** With a
  call open and the desktop window not in front, the pill names the chat and
  its state; its microphone, voice and End are the call's own, and the
  composer follows them. In front again, or with no call, the pill draws
  nothing.
  Opening another chat in the call's pane ends nothing: the call goes on,
  the pill shows over the front window, what is said still reaches the agent
  and the reply the voice, and the chat's name on the pill brings the chat
  back and puts the pill away. Talk in another chat asks before it ends the
  open call (Cancel leaves it, Talk here moves it), and a call that drops
  with its chat in no pane is said in the window, naming the chat. The motion chosen in Settings governs the pill's page as it does
  the window's. _Check:_ `conversation-stress` step `voice` (the pill is a second
  page; the fake host carries the picture and presses as
  `src-tauri/src/call_pill.rs` does). Not checked by a script: the real
  window floating over other apps on macOS.
- [ ] **An agent's command is drawn in the order it runs.** A bidi control in
  the argument (U+202A–U+202E, U+2066–U+2069, U+200E, U+200F, U+061C, and the
  line and paragraph separators U+0085, U+2028, and U+2029) is shown
  as its `\u` escape, so an override cannot present another address; the shown
  JSON parses to the argument that runs. A command that starts with a
  right-to-left letter keeps a left-to-right base, so the tool stays left of
  its argument. The same draw is the card, the overview row, and the peek
  (`shownCommand` in `said.tsx`, `dir="ltr"` on the command's isolate). _#553._
  _Check:_ `command-order.mjs`.
- [ ] **The approval card arranges itself by its own width** at 280, 340,
  420, 600 and 900 px, with a short and a very long command: no word of the
  command broken, no button label wrapped, nothing overflowing.
  _ADR 238 › Decision_ (`ui/`, `approval-request.tsx`).
  _Check:_ `responsive.mjs --only approval-card --shots <dir>`, then look at the shots.
- [ ] **An agent's command is always shown, with what it names above it.**
  The card's row names the sites the command names (each by a globe: no
  site is asked for its icon before the person answers) and the programs it
  names, the shell's own words (`if`, `then`, `do`, `fi`) left out (no row when it would only repeat the command's first
  word); under it the script, one step per line where the card
  follows its quotes and exactly as sent where it does not, then the tool it
  calls and the tool's other input. Copy Command is an icon in the command's
  upper-right corner, visible on hover and keyboard focus (also on touch); it
  copies the original command even when folded. Deny stays left-aligned at
  each card width. A script over six lines
  shows its first four and Show All N Lines; the next approval starts folded.
  A title that only repeats the tool's name is not shown as a reason
  (`approval-card.tsx`, `approval-gist.ts`).
  _Check:_ `transcript.test.tsx`, `approval-gist.test.ts`; `responsive.mjs
  --only approval-card` unfolds a long script before it measures.
- [ ] **An armed review counts down, then the card is the automatic notice**
  (#141): the deadline ring shows the seconds left ("Denies in Ns" in its last
  ten) and is named "If nobody answers within N seconds, this is denied
  automatically.", N goes down while the card is up, and at expiry the
  card is gone and the transcript says "Denied automatically: …". The
  fixture's gateway clock runs a minute ahead of the page's, and N starts no
  higher than the wait: the card counts down from the gateway's `serverNowMs`,
  not the window's clock (ADR 141 › What a person sees). Chromium
  and WebKit. The fixture is `fixtures/approval-deadline/`, dev server only.
  The fixture's expired view carries the deadline notice source and the same
  permission identity, as the gateway projection does; an untyped notice is
  refused by the actual client (`lib/approval-deadline-state.test.mjs`).
  _Check:_ `approval-deadline.mjs`. The card's own widths stay
  `responsive.mjs --only approval-card` at 280 and 340 px.
- [ ] **A clock snapshot is stable across React's consecutive reads even when
  injected time crosses a label bucket**, then one published interval tick
  updates the reader and unmount clears the last timer. The page uses only the
  public `ClockProvider`/`useNow` API; any console or page error fails in both
  Chromium and WebKit.
  _Check:_ `clock-snapshots.mjs` (`fixtures/clock-snapshots/`, dev server).

  | Case | Setup and action | Required browser evidence | Enforcement evidence |
  | --- | --- | --- | --- |
  | CL1 — consecutive reads | Inject `now()` as 999 for its first read, then 1000; render the actual hook in StrictMode. | The published-snapshot hook stays error-free while the old time-derived getter emits React's uncached-snapshot warning in both engines. | Replace the cached getter with `Math.floor(clock.now() / interval)`; the case fails on the warning. |
  | CL2 — published tick | Hold the active 1000 ms timer callback, record committed `999` and its render count, advance to 1000, then invoke that callback. | One tick commits `1000` and increases the DOM render count beyond the recorded baseline. | Remove the listener notification from the callback; the case fails before any new render commits. |
  | CL3 — last reader cleanup | Unmount the last reader after CL2's tick. | Every StrictMode interval start is matched by a stop; the stopped timer cannot publish again. | CL2 asserts the last-reader timer cleanup counts. |
- [ ] **An app's review is drawn, and names the app, not the agent**, in the
  window over a fake gateway (`fixtures/app-review/`, dev server only): at
  rest, a conversation whose turn has ended is not read again; when its app
  calls a destructive tool, the fake opens the review only once the
  conversation has been read twice since the call (nothing in the list row
  moves), and the card is drawn within 8 s, its head "The <server> app wants
  to run <tool>" (`data-origin="app"`); the card offers only the review's
  Allow and Deny (no Always Allow); Allow sends one answer, Allow for
  that review, the card goes, the app's call comes back ok, and the reads
  stop. At the same widths as the card above, with the tool's name short and
  as one word as long as the gateway allows (`maxMcpNameBytes`), the head
  stays inside the card; its row in the Agents overview is named "<title>. The
  <server> app wants to run <tool> <arguments>.", the server and the command
  each between FSI and PDI. _#436_ (`appCall` in
  `gateway-source.ts`, the `callTool` routing in `dependencies.ts`;
  `approvalHead` and `approvalAsker` in `approval-request.tsx`).
  Other conversation, turn or review answers leave the original simulated
  request waiting; its own Deny settles tool and message requests. Answer
  records and callbacks use the SDK method's parameter/result types
  (`fake-gateway.test.ts`, fixture typecheck).
  _Check:_ `app-review.mjs --shots <dir>` (including `target`).
- [ ] **An app's message is reviewed as a message, and lands labelled** (#390,
  rows D9, D17, D18, D19), in the same fixture: a context the app gives is
  taken at once, draws no card and starts no read; the app's message is read
  each round until its review is drawn, its head "The <server> app wants to
  send a message as you" (`data-ask="message"`, `data-origin="app"`) and its
  command the app's tool and `{"text":…}`, the message whole; Allow Once sends
  one answer, Allow for that review, the app is answered ok, the message lands
  labelled "Sent by <tool>, from <server>" over its bubble's right edge
  (within 6 px), and the reads stop; a second message denied is refused and
  lands nothing. With a message as long as the gateway takes
  (`maxMcpMessageBytes`), of words and of one unbroken word, at 280, 340,
  420, 600 and 900 px, the head stays inside the card, the card does not
  overflow, and Allow Once stays reachable (scrolled to, it is what the page
  hits at its centre). The overview row is named "<title>. The <server> app
  wants to send a message as you.", the server's name between FSI and PDI,
  and its tooltips say "Don’t send it" and "Send it once". The label, with
  the app's names short and each as long as the gateway allows, is whole in
  a message column of 280–900 px and in an 800×480 window: no ellipsis, no
  title, no glyph outside it nor past its column, wrapped onto more lines at
  280 px, each name in its own `<bdi>`. With short left-to-right names, and
  with the long-name fixture at a 280 px column, the comma is within 1 px of
  the tool's final glyph on the same line. With names carrying bidi controls —
  a stray PDI then an embedding (`a`, PDI, RLO, `b` and `c`, PDI, PDI, RLE,
  `d`), and an override (`evil`, RLO, `gnp.exe`) — the card's head, the
  gateway's title on the card (each name in its own `<bdi>`), the command's
  tool name (the message's words after it kept), the overview row's
  accessible name and its command, and the landed label show each control
  as U+FFFD, each name isolated, and every character drawn in reading order
  (`shownName` in `said.tsx`, E2-1). (`ask` from the gateway's
  `ReviewAsk`; `approvalHead` and `approvalRequest` in
  `approval-request.tsx`; the `sendMessage` routing in `dependencies.ts`.)
  The real gateway's message path in a browser is #550.
  _Check:_ `app-review.mjs --only message,message-card,message-overview,message-label,message-bidi --shots <dir>`.
- [ ] **An established conversation stages its next model through its existing
  picker, within the same provider.** The picker shows the staged choice
  immediately; the source keeps running its confirmed model until the next
  Send or Retry applies the choice. Picking the source's current model again
  before sending takes the choice back. A message goes only after authoritative
  source recovery confirms the target. A definite refusal drops the choice;
  uncertainty keeps it for the next send to check again. An unsent draft,
  original review and Stop survive the control. No automatic native retry.
  _Check:_ model command/adapter tests; `conversation-stress.mjs`'s actual-window
  model step (default `--modelSwitches 1`, raised `--modelSwitches 6`), both
  harness profiles in focused runs; the next native prompt reports its model.
  Positive model steps follow the existing non-model/preset steps and confirm
  Ask through the real access shield before creating their original review.
  The existing chaos model action additionally races controls and checks no
  pending model change remains; client-only chaos does not replace window proof.
  Window stress opens each known conversation by its exact existing row ID;
  equal titles across engines or conversations never choose the send target.
- [ ] **The model is shown once, in the composer** — not in the pane header
  or the transcript heading. _Check:_ manual (and in shots from `responsive.mjs`).
- [ ] **Composer controls never overlap**, down to the compact form.
  _Check:_ `responsive.mjs --only composer-chips`.
- [ ] **The model and its thinking are chosen in one place**
  (_ADR 238 › The model and thinking picker_): the chip names the model's
  short name and its level ("Opus 5 Medium"); Return on it opens the picker
  with the keys in search; hovering its models changes nothing on the page;
  each model the check names draws one bar per level the SDK catalogue
  publishes for it, None drawing none (_ADR 302_), and no bars where none is
  recorded (Claude Haiku 4.5, whose chip then names no level); one press of a
  bar chooses that model at that level and closes the picker; a model chosen
  by name keeps the person's level, shown as near as it allows (None carried
  from GPT-5.6 Sol shows as Claude Sonnet 5's least, and is None again back on
  GPT-5.6 Sol); Fast beside the chip is offered only where the catalogue
  records it (Claude Opus 5 has it, Claude Sonnet 5 not); a star lists the
  model under Starred, where the picker then opens; Escape gives the keys back
  to the chip; with the system's reduced motion, opening it animates nothing.
  _Check:_ `responsive.mjs --only model-picker` (`--shots <dir>` saves it
  opened and on Starred) and the stress `picker` step; its look by eye in each
  theme, with Claude's colour on its tile and lit bars.
- [ ] **A long chat opens on its newest turns and pages older ones in
  above the reader.** No stand-ins and no heading until the first turn;
  older turns join above the first turn shown without moving what the reader
  is on. Jump to Latest hands scrolling back after an idle jump: in reduced
  motion it lands within 2 px of the end, a fresh wheel gesture moves more
  than 24 px away, and it holds its landing while a wheel stream that began
  before the jump continues.
  _Check:_ `conversation-stress.mjs --only longChat` and `--only launch,long`
  ([paging and jump rules](../../docs/state/services/desktop/workspace/transcript-paging.md)).
- [ ] **Send from a new session arrives in its transcript.** _Check:_ `smoke.mjs` (`send`).
- [ ] **Attachment-only Send clears the selected whitespace draft.** Three spaces
  alone leave Send disabled. After attaching one file and sending, the field
  has zero characters, the composer has zero files, and Home becomes a
  conversation titled by that file. The existing stress `attach` step also
  sends an attachment-only turn, then checks the empty field, the gateway's
  completed input and the file drawn in the transcript.
  _Check:_ `smoke.mjs` (`send-attachment`) and `conversation-stress.mjs` (`attach`).
- [ ] **A new session's home takes its pane's shape.** In a pane under 640px
  wide, or whose room below the title row is under 640px tall, its composer
  docks at the foot as the conversation's beside it
  (same distance from the foot, inset and height, ± 1.5 px), with the
  greeting on and turned off; the header stays as a band from the top of the
  pane (72–150px of picture or scene) with its Customize control — in the
  shortest window too, below the window's home's 520px cutoff — and the
  greeting sits under it at the pane's left at the conversation title's size,
  weight and tracking (issue #320); a larger pane keeps the scene and the
  card. A home appearing,
  large or small, plays no settling; each crossing plays one, by opacity and
  transform alone, and with less motion the composer is there on the next
  frame. Across each crossing the same field keeps its draft, the model
  chosen and an open page, and across a resize the caret keeps its focus and
  position. _ADR 238 › A new session's home takes its pane's shape_.
  _Check:_ `responsive.mjs --only home-shape --shots <dir>`, then look at the
  shots beside the conversation pane.
- [ ] **A closing draft keeps its home until the box goes.** Closing a new
  session that is not the last pane drops the draft and its composer text
  at once and keeps the box. On the next frame that box still shows the
  home, labelled New session, with the unsent text. After the box goes,
  the pane count is what it was before the split. The check makes room for the
  second readable pane before splitting; in columns layout it hides the session
  list. Refusal of a split with no room remains the command's contract.
  _Check:_ `columns.mjs --only draft-held`.
- [ ] **A removed session keeps its unsent reply until the box goes.** The
  source taking an established session out of two panes drops its composer
  text at once and keeps the box. On the next frame that box still shows
  the reply. After the box goes, the pane count is what it was before the
  split. The check reclaims side-column room before typing into the two-pane fixture
  and reveals the session rows before removing it, including at 760px.
  _Check:_ `columns.mjs --only reply-held`.
- [ ] **A message still on its way stays until that box goes.** The source
  removing the session drops the outbox at once, including a send it
  refused. The box still shows that message and the send failure until
  the box itself goes. The sample source takes a send before the next
  paint, so this is the layout test that puts the message on screen and
  then removes the session.
- [ ] **A failed read stays until that box goes.** The source removing the
  session drops the failure at once. The box still shows the read error
  and Try Again until the box itself goes. A transcript that never arrived
  is what the layout test removes.
- [ ] **Stop stays until that box goes while a turn was running.** The
  source removing the session drops the transcript at once. The box still
  shows the turn and Stop, rather than Send, until the box itself goes.
  _Check:_ `columns.mjs --only stop-held`; the fixture reveals the session rows
  again if opening beside folded them away. The layout test removes a
  session whose conversation was showing a running turn.
- [ ] **A model change stays until that box goes.** The source removing
  the session drops the choice and the transcript's model control at
  once. The box still shows that notice until the box itself goes. The
  sample source refuses a model change before the next paint, so this is
  the layout test that puts an acknowledged change on screen and then
  removes the session.
- [ ] **An approval answer stays until that box goes.** The source
  removing the session drops the answer at once. The box still shows
  the refusal until the box itself goes. The sample source takes an
  answer before the next paint and drops the approval from the
  conversation, so this is the layout test that shows the refusal and
  then removes the session.
- [ ] **A pane's close control stays until that box goes.** Closing a
  pane that is not the last drops its key at once and keeps the box.
  The × stays offered until the box itself goes. A press while the key
  is already gone does nothing. The layout test closes one of two
  sessions and still reads both close controls through two frames.
- [ ] **A pane preview stays until the dropped arrangement paints.** An
  accepted swap keeps the preview on the panes the grid has not replaced
  yet. The next two frames still show it. It lets go on the frame the new
  boxes paint. The workspace leaves chats still, so this is the drag test
  that mounts the grid with previews on.
- [ ] **First-message handoff has one composer.** Sending from a new-session
  home replaces it without overlapping composer instances; the reply receives
  the caret and keeps the next draft. The composer glides into its dock and
  the sent words rise into their bubble; reduced motion performs neither flight.
  The native home field's focusout precedes that Enter's pane DOM mutations
  while the original home and field are still connected (ADR 238's handoff order).
  _Check:_ `focus.mjs` (`focus-home-handoff`, `focus-home-handoff-reduced`).
- [ ] **Focus on Customize survives the home becoming small.** Customize
  focused in a new session's home, the window shortened until the home takes
  a small pane's shape: the header stays, and focus stays on Customize.
  _Check:_ `focus.mjs` (`focus-home-scene`).
- [ ] **Any pane's menu chooses the header picture.** From a conversation
  pane's "…" menu, Choose Header Picture… opens the file dialog and the
  picture chosen shows in the panes' bands; a new session's home draws it from
  its pane's top edge, behind the title row — in the window's corner with
  nothing beside it too, behind the window's controls;
  Use Night Scene, offered only with a picture, takes it back; a file that is
  not an image is refused with why, in that pane's header (issue #320).
  _Check:_ `responsive.mjs --only header-picture`, and `safe-area.mjs`.

## Chat details card and focus views

- [ ] **The card sits under the pane's header and ends 12px above the composer, and Outputs works by number.**
  The card opens under its pane's header, ends at least 12px above the
  composer and stays inside its pane. Escape closes it and puts focus back
  on its button. View all opens Outputs on the newest file, whose tab is
  selected and whose Markdown is drawn. A picture picked in the tree opens a
  second tab, in front, decoded at its natural size. Delete closes that tab
  and the first comes back to the front. Save… takes focus, focus stays in
  the view, and the view stays inside the window. ⌥⌘I opens no card while a
  view is open. Show chat puts the chat beside the view without overlap.
  _Check:_ [`chat-details.mjs`](scripts/chat-details.mjs) at 1440×900 and
  1000×600 over `fixtures/chat-details/`, and the `chatDetails` step of
  `conversation-stress.mjs` for the card and Decisions over a real gateway.
  Screens beside the mock: `chat-details-shots.mjs --mock <mock folder>`.
  Contract: [chat details card and focus view](../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md).

## Decisions

- [ ] **A chat only points at its decision; Decisions is where it is
  decided.** The chat says who waits, the question and what the agent
  suggests, and Decide opens Decisions on it. Picking a choice sends
  nothing; Decide sends the label as the person's message, and Decisions
  moves to the next and never offers the answered one again. Escape closes
  it. _Check:_ `conversation-stress.mjs` step `ask`.
- [ ] **The brief shows only what the agent gave.** Situation only with a
  summary; options compared on the facts some choice has; Undo only when it
  differs; what the agent would do after the options. _Check:_
  `decisions-view.test.tsx`, `waiting-decisions.test.ts`.
- [ ] **Accept all ticks only easy-to-undo suggestions.** A can't-undo one
  is shown in the destructive ink and left for the person. _Check:_
  `decisions-view.test.tsx`.
- [ ] **One left edge, readable columns, Decide in reach.** In Chromium and
  WebKit, at the run's size and at 720×560: the agent's line, the question
  and the first radio start within 1px of each other; each choice's column in
  the brief is at least 120px wide (the table scrolls sideways instead); Decide
  sits inside the dialog and the window. _Check:_ `conversation-stress.mjs`
  step `ask` (`measureDecisions`), also run alone in WebKit in CI. Rule:
  [Browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui).
- [ ] **Auto-pick stays in reach while deciding.** Its countdown and Wait for
  me show under the choices in Decisions. _Check:_ `decisions-view.test.tsx`.
- [ ] **An issue's question is answered in the issue.** A short question
  shows its choices with what each does and the suggested one marked, and
  Send waits for a pick; a larger one shows "N choices · X suggests Y" and
  Open decision opens Needs you on it. _Check:_ `issue-decisions.mjs`
  `inline`, `full`.
- [ ] **One answer from either place.** A pick on the issue shows in Needs
  you, and Send on the issue racing Send in Needs you sends one message; the
  entry then reads "Decided <label>". _Check:_ `issue-decisions.mjs`
  `shared`, `sent`; `conversation-stress.mjs` step `issueAnswer`.
- [ ] **Something else binds the comment box to the ask.** It says "Answering
  X in your own words", takes focus, and Cancel or Escape gives it back to
  comments with the person's unsent comment still in it. _Check:_
  `issue-decisions.mjs` `own-words`.
- [ ] **The entry and Activity say what the chat's record says.** Decided,
  Picked for you, Asked again in the chat, or no longer kept; Activity shows
  "You decided X" at the answer's time. _Check:_ `issue-decisions.mjs`
  `activity`, `decided`. Rule:
  [issue-decision-answer](../../docs/state/services/desktop/workspace/issue-decision-answer.md).

## Shared work

- [ ] A directly shared issue keeps its unsent comment through a gateway
  disconnect and reconnect. The comment can be posted once the gateway is back.
- [ ] A chat link in that issue opens the chat on the gateway that shared it.
- [ ] Linked organization members are named even when local IDs collide.
- [ ] Updating a different gateway's share snapshot leaves the open project's
  task feed at one subscription.

_Check:_ `shared-work.mjs` drives all four in Chromium and WebKit.

## Issues: project tabs

- [ ] **A project opens on its lead.** A single click on a project row shows
  the project page with its lead tab in front; a double click brings the lead
  tab front with the caret in its composer. The sidebar has Tasks, Needs you
  when something waits, and Projects with a New project + on hover; no Agents
  row. _Check:_ `issues-board.mjs` `project`, `conversation-stress.mjs` step
  `projectTabs`.
- [ ] **+ or ⌘T opens a New tab whose field or tiles turn it into Tasks, Chats, a new chat, a chat or a browser; ⌘L selects a browser's address.**
  Each is its own tab; closing the front tab shows its neighbour. The tab
  strip names no project and starts clear of the window's controls.
  _Check:_ stress step `projectTabs`.
- [ ] **The Chats tab finds a project's chats again.** It lists them under
  Coordinator, Needs you, Working and Earlier, each row with its agent's
  icon, and its heading shows no count. A click peeks at a chat over the
  list, live, with its composer; J and K step the peek and Escape closes it;
  Open as a tab puts the chat in the Chats tab's place; ⌘-click opens it in
  a tab right of Chats, behind it; the sort orders the list. A chat in a
  tab has no header row: no name, no pane ×, the details and ⋯ buttons in
  the sheet's top-right corner, and the transcript starting within 24 px of
  the sheet's top. Opening another project's chat beside it and clicking
  between the two panes leaves the front tab and the strip as they were. The
  first tab starts at the sheet's left edge. _Check:_ stress step
  `projectChats`.
- [ ] **⌘-click opens a task behind.** On a list row, a sub-task row, a board
  card or "part of #N", the task gets a tab and the front tab stays; clicking
  that tab shows the task's page, and Back goes to the Tasks tab. _Check:_
  stress step `projectTabs`.
- [ ] **Each project keeps its front tab.** Switching to another project and
  back shows the tab that was in front. _Check:_ stress step `projectTabs`.
- [ ] **A board column holds its cards; a click opens one.** A column whose
  cards fit ends at or below its last card; a plain click on a card opens the
  task's page. _Check:_ `issues-board.mjs` `board`, `board-open`, stress step
  `projectTabs`.
- [ ] **⌘N makes a task in the Issues layout.** It opens New task (in a
  project, on its Tasks tab), never a new chat. _Check:_ stress step
  `projectTabs`.
- [ ] **A lead reads as its thread's name.** The card and the owner row name
  the lead's thread, never the "You lead issue #N" brief; an unled task says
  "No one is on this yet." with Hand to an agent. _Check:_ `issues-board.mjs`
  `page`, stress step `projectTabs`.

- [ ] **The content sits in one rounded sheet.** In the Issues layout the
  sidebar and the tab strip stand on the window's frame with no rule under
  either; the content (a tab's body, Tasks, a task page) is one inset sheet
  with rounded corners and a single hairline rim. _Check:_ stress step
  `projectTabs`.
- [ ] **A working lead counts up; a helper shows its plan.** While the lead
  runs, its owner row shows how long the turn has run ("3m 16s") and drops it
  when the turn ends; a helper whose agent posted a plan shows a step bar and
  "done/total". _Check:_ stress step `turnProgress`.
- [ ] **A task page reads like the mock.** A task with no comments goes from
  the owner row straight to Comments and the comment box, with no "No comments
  yet." line, and the box keeps the rail's column (34px in) whatever the rail
  holds, so it never jumps. The Comment button never looks disabled: an empty send puts the
  caret in the box. _Check:_ eval story IBOARD-008
  `task-page-shows-no-empty-lines` (`verification/eval/issues/`) for the empty
  lines; the column, the button's look and the empty send are the visual
  coherence review beside the mock (no story yet, see
  `design/features/issues/issue-board.md` assumptions).

## Settings

- [ ] **Usage & limits shows cost and limit only (USAGE-005).** The teams and
  people tables have four columns (name, Cost, Limit, chevron) on every row,
  "No team" included; no chat or task count shows anywhere on the tab; the
  table does not overflow at a 760 px window. _Check:_ `pnpm eval:coherence`
  (`usage-and-limits` screen check).
- [ ] **Kept terminal programs.** The `settings-terminal-overflow` coherence screen
  shows the notice above the newest page when older programs were omitted.

- [ ] **Live GitHub events are opt-in on the existing account.**
  `github-live-events.mjs` drives the real gateway through Settings in Chromium
  and WebKit: initially off, device sign-in, enable, reload, disable, provider
  refusal without optimistic switch state, retry and disconnect. It asserts one
  repository before disconnect and zero after, refused sign-out when cleanup audit
  fails, concurrent enable/sign-out, and a visible switch at least
  24 × 16 CSS pixels. The separate live row stays at most 100 CSS pixels high at
  1000px width. Its help popup has five bullets, fits 600px and 1000px windows,
  and Escape returns focus to the help button while Settings stays open.
  The loopback GitHub is a provider substitute; cloud
  authorization and private payload delivery are checked separately.


_ADR 238 › Decision_ (Settings is a typed catalogue; modal; its sidebar folds below a page's 420px).

### Linked devices

The scripted socket also answers the real window's automatic `workspace.publish`
with its per-connection revision receipt; unknown methods remain failures.

#462, over the owner pairing routes. The code, fingerprint and orbs are the
UI kit's; this window wires them to `pairing.*` and owns the sentences. The
phone's scanner is not this screen.

- [ ] **With no gateway, Linked devices is pending.** _Check:_ unit test
  `linked-devices-tab.test.tsx`; `linked-devices.mjs` (`pending`).
- [ ] **Linking off, refused, pair, approve, revoke, and an expired code**
  are said in plain words. The switch does not pretend to write config.
  A wire code is not on the page. Pair a device is one row; the code opens
  in a modal that sits inside the settings panel and fits it, with one live
  signal orb (no QR orb) and New code and Cancel. Closing the modal keeps
  the code; Show code reopens the same one and focus returns to the row's
  control. Cancel closes it and focus goes to Pair a device. An expired code
  draws no orb. _Check:_ `linked-devices.mjs` (Chromium and WebKit);
  `conversation-stress.mjs` (`linking`). Rows L1–L21:
  `linked-devices.test.ts`, `linked-devices-gateway.test.ts`,
  `device-key.test.ts`.

- [ ] **A phone-code Cancel survives a quiet poll during its pointer gesture.**
  Modal and hidden-row controls keep the captured invitation; late poll replies
  cannot resurrect it. Replacing A with B removes the pressed A control, and only
  a fresh B gesture may cancel B. Initial/reconciliation reads and mutations keep
  Cancel held. _Check:_ `linked-devices.mjs` (`cancel-during-poll-modal`,
  `cancel-during-poll-row`, `cancel-retarget`), both engines;
  `linked-devices-cancel.test.ts`, `linked-devices-tab.test.tsx`, rows L29–L33.

- [ ] **Settings opens and leaves**; the window under it is inert while open.
  _Check:_ `smoke.mjs` (`settings`); inertness by hand (click under it).
- [ ] **Its sidebar folds for room below a 420px page.** _Check:_
  `responsive.mjs --only settings-fold`.
- [ ] **Pending settings say "Not available yet" once, and their controls
  are disabled** — nothing looks as if it works when it does not. A group
  whose settings are all pending says it once under its card, and each
  disabled control is described by that note (`aria-describedby`); a pending
  row in a group with others says it on its own row. _Check:_ unit tests
  `settings-view.test.tsx`, `settings-controls.test.tsx`; by eye.
- [ ] **A setting for one layout says so elsewhere**: "Show session list" and
  "Keep running sessions at the top" work in three columns; in sessions in
  the sidebar their switches are disabled and say "Three columns only". _Check:_ unit test `settings-view.test.tsx` (per layout).
- [ ] **Segmented choices are one Tab stop each option, for now**: they are
  the kit's `SegmentedControl` (a group of pressed buttons, no arrow keys);
  one Tab stop with arrows waits on its radio-group mode (nessalabs/nessa_ui#120).
  _Check:_ by hand.
- [ ] **Advanced › Experimental is the home of previews**: Advanced sits just
  before About with its flask in both icon families; one line under its
  title says what it is for. Its tab strip follows the catalogue's visibility
  and order, including Experimental and Setup; a single-tab category has no strip. It
  offers each preview as one switch — the subagents preview (on unless
  turned off) and the side rail (off until turned on); General has no Experimental tab; search finds it as "advanced",
  "experimental", "labs" or "preview". _Check:_ `smoke.mjs` (`settings`);
  helper `settings-tabs.test.mjs`; unit tests `settings-view.test.tsx`, `settings-catalogue.test.ts`,
  `icon-provider.test.tsx`; the flask by eye in both families.
- [ ] **Advanced › Setup distinguishes the native app from a browser.** The
  native app offers Replay; a browser offers the app-only hint without a button
  that cannot work. Visiting the tab does not replay setup; Settings' Back
  returns to the panes. _Check:_ `smoke.mjs` (`settings`, browser fallback);
  `setup-tab.test.tsx` (native Replay, pending/refused and browser cases);
  conversation stress (`onboarding`, the native-host replay sequence).
- [ ] **A page's title stands clear of the window's controls**: at 1440 × 900,
  1000 × 700, 760 × 700 and 600 × 700 (sidebar folded) every category's
  title starts at least 16px below the titlebar row; at 1000 × 700 every row
  of General, Appearance, Workspace, Models and Privacy & Permissions (their
  first tabs) is above the fold. _ADR 238 › The titlebar's safe area._
  _Check:_ `settings-page.mjs --only masthead`.
- [ ] **No word shows twice at once**: no tab in a strip is named as its
  category is (General's first tab is Startup); no group's title on screen
  repeats its page's or its tab's name (Workspace › Keyboard's groups are
  Window and Panes and sessions; Linked devices lists Your devices); and a
  card named as its tab (Agents, Providers, Layout, Linked devices) keeps its
  title for assistive technology only. _Check:_ unit tests
  `settings-catalogue.test.ts`, `settings-view.test.tsx` (every page without
  a gateway); Linked devices with a gateway by eye.
- [ ] **Scrolled, the page's bar names it**: once the title has scrolled under
  the bar, the bar shows the page's name small — starting with the column,
  or after the window's controls with the sidebar folded — and it goes when
  scrolled back. _Check:_ `settings-page.mjs --only condense` (1000 × 700,
  600 × 700); `safe-area.mjs --only settings,settings-sidebar-return`.
- [ ] **A page arrives quickly, and at once under less motion**: a category or
  tab change runs at most 300ms of motion, on the masthead and the page only,
  and none under Reduce motion. _Check:_ `settings-page.mjs --only arrive`.
- [ ] **Search lands on the setting**: Enter takes the first result's
  category and tab, brings the setting to the middle of the view and marks it
  for a moment; ⌘F goes to the search field, showing a hidden sidebar first.
  _Check:_ `settings-page.mjs --only search`.
- [ ] **Keyboard focus shows the window's focus ring** on Settings' tabs and
  controls (not a fill). _Check:_ `settings-page.mjs --only focus-ring`
  (WebKit walks with ⌥Tab, as Safari does).
- [ ] **Review notifications ask from Allow.** Access shows the row and
  does not prompt before that button is pressed. _Check:_
  `settings-page.mjs --only review-notices`.
- [ ] **Remembered rules rest without a gateway.** Access shows one
  remembered-rules row, disabled, and says it is not available in this
  window. _Check:_ `settings-page.mjs --only remembered-rules`; unit test
  `permission-rule-rows.test.tsx`.
- [ ] **Claude and Codex native hooks have their own tab and rest without a gateway.**
  Access keeps the common controls above the fold; Native hooks shows
  both rows disabled, with no switch, and says hooks can approve, deny, or
  change a tool call and its result without Nessa asking, and can run
  commands when the agent starts. Search for either hook lands on its row
  in view on Native hooks. OpenCode has no row. With a gateway
  and Claude's choice on, that row's switch is on and says to turn it on
  only for projects you trust, and that the choice applies the next time
  each conversation's agent starts. Claude on but missing from the catalog
  says it isn't set up. A refused change says it could not change. _Check:_
  `settings-page.mjs --only native-hooks,native-hooks-on,native-hooks-unset,native-hooks-failed`; unit tests
  `native-hooks-rows.test.tsx`, `native-hooks-gateway.test.ts`.

### Accounts

- [ ] **Signed in, the GitHub row is the account's picture, @login and
  "Connected".** The picture is GitHub's, by the account's id, through the
  composed `GithubAvatar`; without one, or when it fails, the login's initial.
  Choose repositories and Disconnect are icon buttons that take "Connected"'s
  place under the pointer or keyboard focus, and take no pointer while hidden;
  Reverse and forward Tab move between them (Option+Tab in macOS WebKit to
  include links). They show at all times while an action is in flight or after
  one failed, and on touch-capable screens.
  _Check:_ `conversation-stress.mjs` (`github`); unit tests
  `github-row.test.tsx`, `github-avatar.test.tsx`.
- [ ] **The GitHub sign-in stays out of agent and managed-shell environments.**
  After Connect, both report no Nessa `GH_TOKEN` or git credential helper,
  while a source-authorized `nessa-github.read_repository` returns the requested
  repository. Disconnect removes the saved sign-in; a later agent still has no
  Nessa credential. _Check:_ `conversation-stress.mjs` (`github`, default and
  raised count), `crates/nessa-mcp/src/main.rs`'s command environment test, and
  `crates/nessa-gateway/tests/github/mod.rs`'s read/disconnect tests.
- [ ] **A shell call reads as why it ran.** Nessa's shell tool requires a
  short `reason` with every command and refuses a call without one. The
  chat's tool row shows that reason in place of the tool's name, and the
  command stays under Input; a call saved without one keeps the tool's name.
  _Check:_ `conversation-stress.mjs` (`github`, the shell turn),
  `gateway-steps.test.ts`, `crates/nessa-mcp/tests/stdio.rs`.

### MCP servers: the gateway's MCP servers

#391 PR 3's design (the issue's comments of its state table, rows U1–U31,
U32–U43 from its review, U44–U50 for a list too large to show, and S1–S8,
G1–G9 and F8–F12 for the secret field and names stored more than once):
Settings › Connections › MCP servers manages the gateway's stored MCP
servers over `client.mcpServers`. Each server is one row (tile, name, a short
line, its switch, a ⋯ menu with Edit…, Show Tools… and Remove…); each of
those opens a dialog. Every row is a test of
`settings/model/mcp-servers.test.ts`, `settings/ui/integrations-tab.test.tsx`
or the script below. Gate 13: the window shows no limit the protocol does not
publish, and refuses nothing the gateway would judge.

- [ ] **With no gateway, MCP servers is pending** — the sample preview,
  whose workspace is the in-memory one (U1); the app window and the
  `?gateway` preview have one. _Check:_ unit test `integrations-tab.test.tsx`.
- [ ] **While the list loads, two shared skeleton bars hold its rows and Add is disabled**
  (U3). _Check:_ `integrations-tab.test.tsx` and the `settings-mcp-loading` coherence screen.
- [ ] **Each write is the gateway's, and the list is what is shown** (gate 16):
  added with a variable, one row, its switch on, "Local · 1 variable", and the
  variable's value nowhere in the page — markup or field — after the save
  (U7, U8, U31); inspected, seen running — the test server slow to start
  (`--initialize-delay-ms`), so the running state is read, not raced — with
  Done resting and no corner close, then `show_chart` badged UI and `app_delete_row`
  destructive, complete (U22, U23); the switch
  and the row's ⋯ rest while its save is in flight and show the new list's
  state (U12); renamed, one row, its variable kept, at rest as "Stored" (U10,
  U11); the command is named in the edit dialog, not a field (it is changed in
  config.json); the gateway refuses a kept value under another command, and in
  the window a variable added asks for the stored value again, says why, and
  holds Save until it is typed, then "Local · 2 variables" (U33); a conflict made by
  another writer first is refused, said, the list reloaded, what was typed
  kept and what was not refilled from the reload (U15, U42); removal asked first, nothing
  sent until confirmed, then the row gone (U13, U14), and an inspection
  running as its server is removed says the server is gone; the row's ⋯ rests
  while a write is in flight (U21). Each write is exactly
  one `mcpServers` request and one list after it. _Check:_
  `mcp-servers-gateway.mjs --only empty,add,inspect,toggle,rename,relaunch,conflict,remove`
  (needs the gateway built and an agent's harness installed).
- [ ] **Focus follows what opens and closes** — Add and Edit put it on the
  form's first field; Remove and Show Tools inside their dialog; Cancel,
  Escape, Save and Done put it back on the row's ⋯ (a rename's, on the row
  under its new name, once the list after it is read), or on Add when the
  row is gone. Escape closes the form and the confirm,
  and never Settings. _Check:_ `mcp-servers-gateway.mjs --only focus`
  (`document.activeElement` after each); unit tests `integrations-tab.test.tsx`
  (`focus`).
- [ ] **Arguments and values are kept as typed** — one field per argument,
  so an empty argument and one with a line break are each one argument;
  Enter adds the next argument after it, Shift+Enter is a line break, marked
  under its field; removing an argument or variable focuses the next one, or
  Add (F11, F12). A variable's value is a password field, so a typed value is
  in no accessibility tree; a paste with line breaks is held and never drawn,
  "Pasted value: N lines", a trailing line break pointed out and trimmed only
  when asked, Clear to drop it (S3–S6). A stored value rests as "Stored" until
  Replace; Replace left untouched keeps it; typed and then erased, Save is
  held, said so, until a value is typed or Keep is pressed. A save never
  blanks a stored value (S1, S2, Codex P1). _Check:_ `mcp-servers-gateway.mjs --only secret` (the accessibility
  tree over CDP in Chromium, the ARIA snapshot in WebKit); unit tests
  `mcp-servers.test.ts`, `integrations-tab.test.tsx`.
- [ ] **A name stored more than once is one read-only group** — config.json
  edited to store three servers under one name: "3 servers share this name",
  each read-only with no Edit, Show Tools or switch, and one ⋯ action "Remove
  the first server named …", asked first in those words; each removal takes the
  first stored, focus staying on the group's ⋯ while it lasts, then on the row
  left (G3–G6). _Check:_ `mcp-servers-gateway.mjs --only duplicate-names`;
  unit tests (G1–G9).
- [ ] **What the gateway says is read out** — the notices, each field's
  problem and the inspection's status are live regions drawn before their
  text arrives, a field naming its problem with `aria-describedby`; no
  variable value is in the markup, after a refused save too (U9, U31).
  _Check:_ unit tests `integrations-tab.test.tsx`.
- [ ] **A failed list's notice goes once a list succeeds** — config.json made
  unreadable and the connection dropped, the failure is said; restored and
  dropped again, the list is shown with no notice. A write's "not confirmed"
  stays through the lists after it until the next action. _Check:_
  `mcp-servers-gateway.mjs --only reconnect`; unit tests `mcp-servers.test.ts`.
- [ ] **A list too large to show offers a remove by name** — config.json
  edited by hand to 15 servers with long arguments, under its own 64 KiB, whose
  list will not fit one frame (the gateway refuses it
  `mcp_servers_config_too_large` with a revision): the panel says "The server
  list is too large to show. Removing a server fixes it: enter its name.", the
  name field described by it, no row, no Add, and Remove resting until a name
  is typed; a server removed by name is asked first, nothing sent until
  confirmed, then one remove and one list, and the list shown again without it
  (U44, U45). A save that would push the list past the bound, the file still
  under its own, is refused: the form stays open with "This would make the
  server list too large; remove a server or shorten its arguments.", what was
  typed kept, no notice, nothing listed again and config.json unchanged (U48).
  _Check:_ `mcp-servers-gateway.mjs --only too-large,save-too-large`; unit
  tests `mcp-servers.test.ts`, `integrations-tab.test.tsx` (U46, U47, U49, U50).
- [ ] **Edit opens config.json in the person's app** — the edit dialog's
  "Open config.json" asks the host for the gateway's own config.json (the page
  names no path); the host opens it only when it is a regular file, never
  through a link. The button is there in the app on macOS and Linux, and absent
  in a browser and on Windows, which have no opener. A refusal is said under
  Command. _Check:_ unit tests `integrations-tab.test.tsx` ("Open config.json",
  "no host"); `src-tauri/src/gateway_config.rs` tests. The OS openers
  (`open -t`, `xdg-open`) are owner-run.
- [ ] **A credential without `credential.manage` sees "Only an administrator
  can manage MCP servers", no control, and sends no `mcpServers` request**
  (U2). _Check:_ `mcp-servers-gateway.mjs --only non-admin`.
- [ ] **A remote row shows its URL and consent state, and Authorize and Revoke
  name that server's id and the list revision.** Waiting for consent shows the
  consent URL as a link and does not put a token on the page. _Check:_
  `integrations-tab.test.tsx` ("a remote row shows its consent state") and
  `mcp-servers.test.ts` ("remote authorization"). A consenting remote account
  is an owner-run check and is not in `mcp-servers-gateway.mjs`.
- [ ] **It fits at 800 and 390px** — nothing outside its card, nothing
  clipped (a field's value included: the command wraps), Settings not
  scrolling sideways, the fold held, and under a 420px page a server row's
  actions under its text (U29, U30). _Check:_ `responsive.mjs --only
  integrations-narrow` (whatever the page shows); with a row, the form and the
  inspection open over a real gateway, `mcp-servers-gateway.mjs --only narrow`.
  _Harmless:_ at 390px the window under Settings scrolls 90px sideways (its
  own 480px minimum), reported as `windowScroll`; Settings itself does not.
- [ ] **A server added here reaches a new conversation** (the issue's
  Done-when): added again from the window, its switch on, the agent asked for `show_chart`
  in a new conversation, its app is live and its frame shows the tool result's
  series, once. _Check:_
  `mcp-servers-gateway.mjs --only done-when` (needs the agent signed in on the
  machine). "Once" depends on #418's fix (#421) being in the tree.

- [ ] **The style writer types like the composer.** In How agents talk, the
  Your own writer's field draws at `--desktop-text-read` with a 1.55 line
  height and 12px × 14px padding, never smaller than the dialog's description;
  40 lines keep it within 40% of the window, scrolling inside, with Save still
  in the window. _Check:_ [`style-writer.mjs`](scripts/style-writer.mjs), both
  engines, over the production control and an in-memory gateway
  (`fixtures/style-writer/`).

## Visual coherence

Every screen a branch changes looks like the rest of the window. Rule:
[Visual coherence review](../../CODING_STANDARDS.md#visual-coherence-review).

- [ ] **Rows in one column share their text and icon edges.** _Check:_ `pnpm eval:coherence` (each screen, dark).
- [ ] **A two-line row keeps its icon on the first line.** _Check:_
  `pnpm eval:coherence`.
- [ ] **A row shows at most one action, its ⋯ menu, at rest and on hover.**
  _Check:_ `pnpm eval:coherence`.
- [ ] **Each changed screen matches its nearest existing screen and its mock.**
  _Manual:_ the `visual-coherence-review` agent reads the shots.

## Icon buttons (#632)

One component, `ui/icon-button.tsx`, draws every icon-only control outside
Settings: a box of 26, 28 or 32px, rounded or a pill, named "Label (⌘K)" and
saying the same in its tooltip, filled by `--desktop-hover-strong` under the
pointer, and outlined by `--desktop-focus-outline` under the keyboard.

- [ ] **Every icon button holds the contract, and none of the replaced classes
  is left.** _Check:_ `icon-buttons.mjs` (`contract`, per engine and layout;
  both layouts). Rule: `ui/icon-button.css`.
- [ ] **The pointer fills it with the stronger hover.** _Check:_
  `icon-buttons.mjs` (`hover`).
- [ ] **Keyboard focus on one draws an outline.** _Check:_ `icon-buttons.mjs`
  (`focus`). At the base commit the workspace's resets left these with none.

## Shared controls (#632)

Patterns the window drew several ways, each now one component of the kit
(`@nessa-ui/react`), given the window's inks in one rule. Settings is left out:
it is redesigned on its own branch.

- [ ] **Every key cap is the kit's `Kbd`, skinned once.** 18px tall and at least
  as wide, 11px medium type, `--desktop-radius-xs`, a 7% fill and
  `--desktop-muted` ink — the sidebar's search, the session list's search and
  the quick switcher's rows alike. _Check:_ `shared-controls.mjs` (`keys`, per
  engine and layout, on load and with the switcher open). Rule: `chrome.css` ›
  Keys. At the base commit the session list's and the switcher's keys were
  bare text, unlike the sidebar's cap.
- [ ] **The session list's search and the group captions are the kit's
  (#657).** Columns only — the sidebar layout folds the list, and the check
  holds without measuring it. The search is `SearchField`: 32px tall, 13px
  type, the window's 12px corner, and a missing input fails. A caption is
  `GroupHeader` (11px/600; 16.5px in the list, 27px in the switcher),
  `aria-hidden`, inside a `group` whose accessible name is that caption, so
  the listbox exposes groups and options. _Check:_ `shared-controls.mjs`
  (`list`, per engine). Rules: `session-list.css` › search and group label,
  `quick-switcher.css` › `.workspace-results-group`.
- [ ] **Every list row is one of two components, answering the same way
  (#657).** The sidebar's channels, its Agents entry and "Show all" are the
  kit's `SidebarMenuItem` (`xs`); the sidebar's sessions, the session list,
  the overview's sessions and the switcher's results are the window's
  `ListRow` (`ui/list-row.tsx`), where a row is a listbox's option or its
  trailing detail is as wide as it says. Under the pointer every kind fills
  with `--desktop-hover`, a chosen row with `--desktop-selected`, and an
  unread title weighs `--desktop-unread-weight`; a kit row's name says the
  count or glyph the kit lays beside it, which stays silent, and pointed at
  that glyph the row keeps its fill and receives its click. A channel's settings
  action receives its own click, with the label clear of the trailing band;
  its presence does not make the decorative count or glyph intercept the row.
  A switcher result, whose choice
  follows the pointer, draws no hover of its own. _Check:_ `shared-controls.mjs`
  (`rows`, per engine and layout: on load, in the overview, with the switcher
  open). Rules: `ui/list-row.css`, `source-list.css` › Rows. At the base
  commit no row was either component, and unread weighed 560, 600 or 650 by
  list.
- [ ] **The window's name is one control in every place (#657).** "nessa
  Studio" at the workspace's foot and "‹ nessa Studio"
  at Settings' are `ui/identity.tsx`: a pill the corner controls' size and
  radius, "nessa" and its word in `--desktop-muted`, named, filled with
  `--desktop-hover` under the pointer; Settings' row stands where the
  window's does. _Check:_ `shared-controls.mjs` (`identity`, per engine and
  layout; "‹ nessa Studio" measured inside Settings, over the inert window
  that keeps its own). Rule:
  `ui/identity.css`. Sampling waits for its finite hover transition through
  `waitUntilSettled`, retaining the exact fill assertion. Browser measurement
  ordering is in [UI workspace load](../../docs/design/ui-workspace-load.md#verification-sampling-order).
- [ ] **Every empty state is the kit's `EmptyState`, in the window's type
  (#657).** The session list's, the workspace's failure, an overview group
  shown alone, "Nothing needs you", the right panel's "Nothing open", the subagents
  panel's and a widget's line: a quiet one (`compact`) a faint footnote line
  with its action 12px under it, a titled one at reading size, 600, its
  sentence muted. Where each sits is its surface's. _Check:_
  `shared-controls.mjs` (`empty`: the quiet ones — the session list with no
  match, the right panel's "Nothing open"); `gateway-states.mjs` reads the
  workspace's sentence from the kit's title. The titled ones ("Nothing needs
  you", the subagents panel's) show only with nothing listed, which the
  sample never is: their type is held by #657's before/after shots
  (`evidence/657/empty-*`, `rims-all-clear-*`), not by a script. Rule: `styles.css` › Empty states. Settings' own are left to
  its redesign.
- [ ] **The empty list's New Session and a failed workspace's Try Again are
  the kit's tinted pill (#657).** 28px tall, the kit's full round
  (`shape="pill"`, not the window's 999px pill), filled with
  `--desktop-selected`, and a press scales to 0.97. The old
  `.workspace-button`, a missing button, another corner, another fill, or a
  press that does not scale fails. _Check:_ `shared-controls.mjs` (`empty`,
  columns: the writing channel's one session is archived, then New Session);
  `gateway-states.mjs` (signed out, Try Again). Rule: `ui/pill-ink.css`.
- [ ] **Counts are the kit's `Badge`; lit points are `StatusGlyph`'s (#657).**
  A sidebar row's count is the kit's `Badge` as the row's caption (16px tall,
  at least 18 wide, no border, the needs light for what waits); the session
  list's unread point and the overview's "Needs you" point are
  `StatusGlyph`'s 6px points (`unread`, `needs-you`; `flush` where words start
  at the point, `decorative` beside words that say it). _Check:_
  `shared-controls.mjs` (`badges`, on load and in the overview; an unread
  point and the heading's point must be found);
  `status-glyph.test.tsx` for what each says. Rules: `source-list.css` ›
  `.workspace-badge`, `chrome.css` › `.workspace-status`. At the base commit
  the unread point and the heading's point were drawn by their own rules.
- [ ] **A card set into a surface has one edge (#657).** A code block, an
  agent's command, a widget's card and "Nothing needs you" take
  `--desktop-card-rim`, a 0.5px hairline at 10% of the ink; a pane's glass
  keeps `--desktop-rim`. _Check:_ `shared-controls.mjs` (`rims`: on load, in
  the widget sample, in the overview's peek; a code block, a command and a
  widget's card must be found; "Nothing needs you" shows only with nothing
  listed, which the sample never is: `evidence/657/rims-all-clear-*`). Rule: `styles.css` ›
  `--desktop-card-rim`. At the base commit the four had four edges (1px at
  4%, 1px `--desktop-rim`, 0.5px at 9% and at 10%). Settings' cards are left
  to its redesign; warm edges (a review, the peek's request) are their own.
- [ ] **A session's pane, a widget's pane and the window share one header
  bar (#657).** `panes/pane-header-frame.tsx`: name, spacer, what is added,
  actions, with `headerBar`'s drag attributes; a pane's × keeps its room
  (`ClosePaneButton`). _Check:_ `pane-header-frame.test.tsx`; the markup of
  every header is unchanged from the base (scratch comparison in #657's pull
  request); `drag.mjs`, `widgets.mjs` and `safe-area.mjs` hold the behaviour.
- [ ] **The overview's counts are the kit's `SegmentedControl` (#657).**
  Bare, in the line's own type: none pressed while every group shows,
  `--desktop-hover` under the pointer, `--desktop-selected` pressed, nothing
  moving as one is chosen, and the pressed one chosen again letting go. The
  side rail's lens and Settings' own controls stay with their owners.
  _Check:_ `shared-controls.mjs` (`segmented`); `overview.test.tsx` for
  what each count shows. Rule: `overview.css` › counts.

## Menus and tooltips

_ADR 238 › Interaction and visual rules_ holds the rules; check each by hand,
in both themes, and screenshot what a rule is about (a highlighted item, a
menu near the window's right edge, a pane header on hover).

- [ ] **Every rule in _Interaction and visual rules_ holds.** _Check:_ manual.
- [ ] **Menu rows lead with their icon, 30px high; a check comes before its
  number, and the numbers line up.** In the Agents overview's filter, pressing
  a choice's number picks it and closes the menu. _Check:_
  `conversation-stress.mjs` step `menu` (knob `menus`): the pane's "…" menu
  and the overview filter, with screenshots, in Chromium within the default
  run and alone in WebKit in CI (`local-auth.yml`).

## Motion and reduced motion

_ADR 238 › Decision_, last paragraph ("Motion animates transform and opacity only").

- [ ] **Only transform and opacity animate**; workspace bounds land immediately,
  while independent surface and first-message motion keep their own durations. _Check:_ DevTools › Performance: no
  layout-inducing properties in the animation; `perf-budget.mjs` attribution
  shows forced layout per script.
- [ ] **Calm, no jitter**: nothing moves one way then the other within a
  transition. _Check:_ `drag.mjs` (`sweep-across-zones`, one-way); by eye
  with `--headed` and a slowed animation for the rest.
- [ ] **Reduced motion sets durations to zero** (Settings › Motion, or the
  system's), and script motion follows. _Check:_ `safe-area.mjs --reduced-motion`
  and by hand; with less motion, a drag moves only the copy: `drag.mjs`
  (`reduced-motion`), and `drag.mjs --reduced-motion` for every drag check
  with the system's reduced motion on. The reduced-motion landing recorder
  retains every frame through the expected committed order, within the existing
  3 s settlement budget; intermediate geometry and final residue still fail.
- [ ] **A motion change starts no motion**: switching Settings › Appearance ›
  Motion between Reduced, Full and System replays no entrance on anything
  already shown (CODING_STANDARDS.md › Covers). _Check:_ `covers.mjs --only
  motion-switch`; the stress check's `seeThrough` step.

## Covers

_CODING_STANDARDS.md › Covers; `src/desktop/ui/cover.ts`._

- [ ] **A cover is opaque from its first frame**: Settings, the Agents overview,
  the New channel flow, an item's full view and the connecting splash never
  fade or slide themselves in over what they hide. _Check:_ `covers.mjs --only
  settings-open,motion-switch` samples the cover's drawn opacity every frame;
  `styles.test.ts` refuses an animation or a faded opacity on a cover's root.
- [ ] **What a cover hides moves with it**: with the Agents overview or the New
  channel flow up, ⌘B folds and unfolds the sidebar and every moving part of
  the covered session list and panes starts inside the cover on every frame.
  _Check:_ `covers.mjs --only overview-fold,new-channel`; the stress check's
  `seeThrough` step; `nessa/one-surface` refuses hiding a region by hand.

## Themes, zoom and sizes

- [ ] **Every theme, light and dark, reads** — graphite, ocean, ember, dusk.
  _ARCHITECTURE.md_ (themes). _Check:_ manual screenshots of the same state per theme.
- [ ] **At a small window (960 × 600) nothing is clipped or under the
  controls**, overview and Settings included. _Check:_
  `safe-area.mjs --sizes 960x600`.
- [ ] **The app zooms its own page: ⌘= (or ⌘+) and ⌘- step it, ⌘0 puts it
  back to 100%.** The steps are `src/host/window-zoom.json` (80% to 150%), the
  one list the page steps through and the host takes. The host is asked for
  each zoom once, and again at launch for the one remembered
  (`nessa.desktop.zoom`); the root says a zoom (`data-zoom`, `--desktop-zoom`)
  only once the host has applied it. Nothing runs past the window's edge at
  any step, and the titlebar's first control stays clear of the traffic
  lights, whose room in the page's pixels is divided by the zoom. In a
  browser the keys are the browser's: the window binds none of them.
  _Check:_ `pnpm test:e2e:stress -- --only zoom`; `adapters/window-zoom.test.tsx`;
  `styles.test.ts` (the lights' room). The traffic lights on the zoomed row
  are `src-tauri/tests/traffic_lights.rs` (macOS). _Manual, in the app:_ ⌘=
  three times, then ⌘- back down to 80%: the traffic lights stay on the
  titlebar row's centre at every step, and the window cannot be dragged
  narrower than its layout holds.
- [ ] **Every sidebar row is the one row.** The workspace's channels, Agents
  entry, section labels and the sessions under a channel, and Settings' navigation, take their
  height, icon and type from `--desktop-row-*` (`styles.css`): 32px tall,
  16px icons, 14px words. _Check:_ `styles.test.ts`;
  `pnpm test:e2e:stress -- --only zoom` (the rows as drawn, at 100% and zoomed).

## WebKit parity

- [ ] **Every scripted check passes in WebKit too.** _Check:_ scripts default
  to `--engine chromium,webkit` where it matters; `perf-budget.mjs` is
  Chromium-only (CDP throttling, Long Animation Frames).
- [ ] **A WebKit-only difference is reproduced in the app itself** (Tauri,
  WKWebView) before it is reported as a bug; Playwright's WebKit is close,
  not identical (pointer events outside the viewport differ, for one).
- _Known:_ headless WebKit does not draw `backdrop-filter`: the window's glass
  (tooltips, the revealed sidebar, the model picker) shows as its flat
  fill in headless WebKit screenshots. Judge glass with `--headed` or in the
  app, not from a headless WebKit shot.

## Load fallback

The panel's webview is a stage larger than its window, pinned to the window's
bottom right (`src/panel/adapters/panel-frame.ts`); before the frontend
mounts, `index.html` shows the fallback on that stage.

- [ ] **"Loading" sits inside the visible window and is centred in it once the host reports its size**, on the default frame, a short configured
  height, and a narrow panel; with the size pending or refused it stays inside the bottom-right 320 × 320 and still says "Loading". The screen is a dark field and that word. It does not paint the avatar, a glow, or any image, and nothing on it animates. When the frontend script is not served (the panel with no host, and setup), the calm screen replaces Loading: "Nessa couldn’t start", the code `STARTUP_MODULE`, and Restart and Quit as circular icon actions, still with no avatar. The page URL and the script path stay in the console, not on the screen. Setup centres that stack; the panel starts it at the window's top left. Nothing
  paints over the line, and the page does not scroll. _Check:_ `load-fallback.mjs` (runs the real frontend against
  a fake host whose startup never answers and which fakes `panel_size`).

- [ ] **Opening the Mac app from its disk image offers a compact install prompt.** The heading, Cancel and Move to Applications fit inside the visible panel. No diagnostic code or Restart action is shown. Move calls the host once, and an admitted copy disables Cancel and another Move. Success replaces the action with a short instruction to open the installed copy and a Done button that closes the disk-image copy. _Check:_ `load-fallback.mjs` (injects the native install-required state and copy result).
- [ ] **The install prompt has visible keyboard focus.** Tab reaches Check status before the first snapshot and Move after an actionable snapshot. Each focused primary button shows an offset outline with at least 3:1 contrast against its black surround. _Check:_ `load-fallback.mjs` (tabs through the native install fixture in both engines).
- [ ] **An activation started on Check status cannot become Move.** While the first read is held, the prompt offers Cancel and Check status. If it receives an actionable snapshot between pressing Check and releasing the mouse button or Space, release must not start a copy. A new Move activation still dispatches once. _Check:_ `load-fallback.mjs` (holds the first native reply during separate mouse and keyboard activations).
- [ ] **The installer can recover a lost reply without another Move.** Check status only reads while admission is unconfirmed or the copy is active. Cancel asks the native gate to close and is disabled during a known copy. An Idle heartbeat cannot reopen Move. Unanswered or failed observation cannot hide the confirmed failure and Cancel or the confirmed installation and Done. _Check:_ `load-fallback.mjs` (orders the native command reply and observer independently).
- [ ] **An actionable Failed retry has one live status update.** A fresh read of the retained Failed revision changes the heading and status from Finder fallback to failure plus retry. An older or retired reply does not unlock Move, and a duplicate does not repeat the cue. Move does not take focus or run on release of a held Check key; a new activation sends the retained revision. _Check:_ `load-fallback.mjs` (holds and delivers the native reads in both engines).

## The window's gateway

The desktop app's window reads the local gateway over the panel's credential,
which its host serves it once the gateway is ready (#419). When it cannot, it
says why where the conversations would be.

- [ ] **Signed out says why in the chat area, with Try Again. A startup
  failure covers the window with the calm screen. Neither shows the sample.**
  A gateway refusing the credential says "This window isn’t signed in to the
  local server." The host refusing the credential, the gateway not ready yet,
  and no gateway listening each show "Nessa couldn’t start", the code
  `STARTUP_GATEWAY` from `src/host/startup-refusals.json`, and Restart and
  Quit as icon actions. The log sentences (started without the local server,
  did not start in time or failed, not answering) stay off the screen. The avatar mark is absent.
  While the host is still starting the gateway it holds the window's read of
  the endpoint, up to 15 seconds, so a launch that goes well never shows the
  calm screen. A startup that failed, or one still running past that hold, is
  refused and the credential is never asked for. Signed out, the status sits inside the chat
  area and the window, Try Again is at least 24px tall with nothing over it,
  and no session row or sample plugin is drawn. Try Again reads the index
  again (the status goes while it reads, which no poll does) and connects at
  once though the poller waits, and says the same while nothing changed. Try
  Again is told from the poller by a clock the script holds, not by timing:
  Playwright's clock runs the page's timers, in real time until the host has
  gone unasked for two poll rounds (the unasked spell), when it pauses. With
  no timer firing, a host ask after the click can only be Try Again's own
  connect; with none, Try Again did not connect, or joined a connect still
  in flight, or its connect waits on a page timer, which the paused clock
  holds. That rests on a premise: Try Again's connect reaches its first host
  ask with no page timer, as React's scheduler and IPC promises use none. If
  that stops holding, a correct product fails, never a broken one passes.
  The pause must also come while the poller still waits: under a round short
  of its wait after the last ask (the quiet), at least one refused round is
  still owed. Given that check, a broken Try Again fails, and a connect
  still in flight or a held timer can only make a correct one fail, never a
  broken one pass. It fails when the host is never unasked for two rounds
  within the poller's wait and three rounds more, when the host was asked
  within two rounds of the pause, when the pause came after the poller's wait
  could have ended, when no failed connect came before the click, when Try
  Again could not be clicked, when no ask follows the click, or when Try
  Again did not read the index again. Timing numbers that are missing or not
  positive could not run, and so could a quiet too short for the unasked
  spell and the lead before the pause to fit under it (C0–C4, #419 comment
  5977020094; C5, #419 comment 5978179804). A startup screen's Restart does
  not ask the host for the index; the poller does. Restart and Quit are at
  least 24px tall with nothing over them, and the screen covers the window.
  While signed out, and while the gateway is not ready, the window does not
  ask the host at all for a round short of the poller's wait after its last
  ask, then asks exactly once by three rounds after it: after a failed connect
  it waits out several poll rounds rather than asking the host every second,
  and then tries again on its own. The
  wait, `pollMs × reconnectRounds`, is read from the gateway source's own
  `defaultGatewayTiming` in the page (so the script needs `--mode dev`); the
  unit tests pin the rule, `reconnectRounds + 1` rounds, S10.
  _[Degrade honestly](../../CODING_STANDARDS.md#gates)._ _Check:_
  `gateway-states.mjs` (runs the real frontend as the desktop app, against a
  fake host whose endpoint and credential commands answer per scenario, and a
  fake gateway socket that refuses the credential as `product/socket.rs` does).
- [ ] **A conversation the window listed but could not read says what could not
  be read, in the open transcript and in the Agents peek.** The gateway
  answers the handshake and lists one running conversation, then refuses
  `conversation.read` as `temporarily_unavailable`. The transcript's note says
  "Nessa couldn’t read this conversation just now.", inside the chat area,
  and never the unconfirmed-call sentence. Agents then shows that conversation
  under Working; at a width that holds the peek beside the list, that peek
  says the same sentence, and at a width that does not, the peek opened
  beneath the row does. No console error, page error, or failed request.
  _[Browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui)._
  _Check:_ `conversation-unread.mjs` (the real frontend as the desktop app,
  against the same fake host as `gateway-states.mjs` and a socket that lists
  the conversation and refuses the read).
  _Not in a browser:_ a request row's unreadable. Needs you is a conversation
  whose read already asked the person something, so a first read that fails
  never lands there. `overview.test.tsx` holds that sentence.
- [ ] **A gateway that answers shows its conversations in the main window, and
  a turn made elsewhere without a reload.** Over the host's endpoint and the
  panel's credential (the file the gateway provisioned, which the native host
  reads), the window's socket goes to the host's endpoint, its handshake names
  client `nessa-panel` and is answered with principal `surface:nessa-panel`;
  the window lists the conversation by the title the gateway gives it, with no
  failure status and no sample; opened, its transcript draws the person's
  message and then the agent's reply, each exactly the text the gateway's
  `conversation.read` holds, inside the chat area; and a turn sent from
  another surface under the same credential, once the gateway holds it, is
  drawn in the open transcript as its last two messages, the page not
  reloaded (the gateway source's poller). Every handshake the window makes,
  each reconnect's too, is the first's: the host's endpoint, client
  `nessa-panel`, surface kind `desktop` with an instance, principal
  `surface:nessa-panel`. No console error, page error
  or failed request at any point. In Chromium and WebKit. The reply compared
  is a text-only one (only text parts, plain text, not empty), which the
  window draws as its text alone; an agent that answers otherwise leaves the
  steps "could not run", not failed.
  _[Browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui)._
  _Check:_ `gateway-window.mjs` (runs the real frontend as the desktop app —
  `hostGateway`, `connectDevSession`, the gateway source — against a fake host
  whose endpoint and credential commands answer with a real gateway's, started
  by `lib/gateway-stack.mjs` with a real agent; needs the agent signed in).
  With `--scripted` the same steps run signed out against
  `scenarios/text-reply.json`, including `--mode prod`.
  _Not in a browser:_ the native host's side — readiness, endpoint discovery,
  the credential file read and its refusals — is the Rust host tests'
  (`src-tauri/src/surface_credential.rs`,
  `src-tauri/src/gateway_endpoint/entrypoint/command.rs`,
  `src-tauri/src/gateway/infrastructure/commands.rs`); WKWebView's own IPC and
  the packaged app's `tauri://localhost` origin are the live `pnpm app` run's.
- [ ] **A gateway that answers shows its servers' MCP Apps in the main
  window.** The window, over the host's endpoint, draws the test server's
  `review_rows` app inline once that turn is in the conversation: one frame,
  live, its document the server's. _#574._ _Check:_ `gateway-window.mjs`'s
  `apps` step (dev server; `--mode prod` leaves it out, MCP Apps need the
  dev server's sandbox). With `--scripted` a prompt containing
  "show the server's app" is the text-reply scenario's `review_rows` turn,
  in that page's own conversation. The packaged app's own scheme
  stays the live `pnpm app` run's.
- [ ] **A scenario can ask, fail mid-turn, and wait to be cancelled, and the
  window shows it.** _Check:_ `scripted-scenarios.mjs` (and
  `pnpm test:e2e:scripted`, which also runs `mcp-apps-gateway --scripted` and
  `gateway-window --scripted` in Chromium and WebKit). The agent runs
  `scenarios/window.json`: streamed text, an agent approval answered with the
  review's own allow option (Always Allow is not offered), a tool step, a turn
  that fails after speaking, and a turn that stays cancelled after the
  conversation is closed. The strings come from that file.
  `--mode prod` runs this check and `gateway-window --scripted` against a
  production preview; MCP Apps stay on the dev server. One evidence directory
  per run, and one verdict line.
  _[Browser verification for UI](../../CODING_STANDARDS.md#browser-verification-for-ui)._

## Console errors

- [ ] **Observed resource failures retain exact read and mount identity through
  final reporting (#996).** The dev `gateway-window` apps check requires all
  three factory decorators and a real accepted live read. Only the same Request's
  HTTP200 `net::ERR_ABORTED`, complete consumed EOF, matching length/SHA256,
  original client acceptance and its owning bridge uncanceled and live at the
  original browser observer cutoff qualifies. Request completion is checked
  through the later Node final collection cutoff. Pending, invalid, canceled
  before browser cutoff and duplicate proof bypasses all older size/live patterns.
  _Check:_ `resource-read-regression.mjs` exercises real factories in Chromium
  and WebKit with synthetic HTTP/ports; simulated aborts are explicitly labelled.
  Later successful `resources/read` calls on an already-live bridge qualify
  without another view callback, including concurrent reads. Corrupt, truncated,
  stopped and replaced original-owner reads remain invalid; a live replacement
  cannot lend proof to them. `resource-read-liveness.test.mjs` additionally gates
  both acceptance/view orders and cancellation before and after acceptance.
- [ ] **Opening failure evidence precedes page disposal (#981).** A failed
  gateway app open keeps bounded animation, post-failure RAF, redacted unfinished
  HTTP/RPC state and a screenshot. The original readiness predicate, 3000ms
  animation deadline, failure and subsequent not-run checks stay authoritative.
  _Check:_ `resource-read-regression.mjs`'s finite-animation failure control;
  diagnostics do not attribute the historical failure's cause.

- [ ] **No console error, page error or failed request** while any script
  runs. _Check:_ every script adds them to its failures; `smoke.mjs` reports them
  per layout as `console`.
- [ ] **Stress opens the exact created conversation.** Repeated titles across
  browsers must not redirect its window actions. Use the existing exact-ID row
  selector with the title constraint; a missing ID fails rather than opening
  another same-title row. Preserve the15-second opening/composer deadlines.
  _Check:_ `lib/stress-conversation.test.mjs`, default and raised stress runs.
- [ ] **Home stress settles the conversation created in its focused window.**
  Read its existing selected list row's identity after the UI send; a prior
  same-title row cannot substitute while publication is pending. Require one
  selected matching row, retain its ID for settlement and the final rest sweep,
  and preserve the30-second discovery deadline and three-client/24-create load.
  _Check:_ `lib/stress-conversation.test.mjs` and both-engine default and raised
  `conversation-stress.mjs` runs (#1026).
- [ ] **An unused new Claude context survives a cold restart after old history.**
  In a dedicated channel coordinator selected as Claude through the real UI,
  retain a completed exchange, change its native fingerprint, then restart again
  before any new input. Fresh outer audit identities and focused native request
  traces prove publication and zero new admission; the missing unused ID is
  replaced rather than resumed. The next UI Send completes exactly once while
  that pane retains the old prompt/reply, with no prompt replay. The fixture
  limits native-history checks to this canonical workspace. Restore the isolated
  baseline configuration with an actual restart before later steps.
  _Check:_ `conversation-stress.mjs`'s `drift` step (`drifts`, default and raised
  count), Chromium and WebKit; `lib/stress-native-context.test.mjs` and the
  scripted agent's focused native-history transport tests (#1164).
- [ ] **Stress restart errors belong to the planned gateway outage.** Install
  socket observation before navigation. Only exact owned `/session` refusal/reset
  console occurrences during the action, corroborated by actual socket errors,
  a new receiving connection after the latest observed error that remains live
  through successful existing recovery assertions, may be
  retained as harmless. Older duplicates, later errors, another endpoint or cause,
  missing evidence, failed recovery and overflow stay failures. No permanent
  pattern is installed. Recovery requires the current successor userText and its
  completion together in one existing60-second window poll. _Check:_ `lib/stress-restart.test.mjs` and the default
  and raised `conversation-stress.mjs` runs in Chromium and WebKit (#1024).
  A metadata-upgrade Send first requires a successful workspace subscription
  acknowledgement on this page's replacement live socket. Gateway health,
  another Node client, a challenge or authentication alone cannot substitute.
  Recovery and the click share the original10-second Send-click budget;
  stalled recovery fails without submitting or retrying a message. This
  readiness proof never grants a console exemption: later frames on the same
  socket cannot erase a later console error. _Check:_ the same helper controls
  and the controlled upgrade recovery regression.
  The current WebKit SIGKILL probe records the exact reset dialect
  "The network connection was lost." on both the owned socket and console
  inside this scope, followed by a distinct receiving connection. That exact
  cause uses the same bounded observation owner; it is never a permanent
  console exemption. Before correction, default behavior/followers passed but
  this console check failed (59/60); the focused probe reproduced it (4/5).
  A subsequent current linking-on probe separately pairs "Could not connect to
  the server." on the same owned socket and console before a new receiving
  connection. Its exact refusal dialect uses the same owner; default59/60 and
  observation-only WebKit29/30 failures are retained before that correction.
- _Harmless:_ the first page in a fresh browser asks for `/favicon.ico` and
  gets a 404 (matched by source URL in `lib/selectors.mjs`,
  `harmlessConsole`). Chromium reports a request as failed with
  `net::ERR_ABORTED` in two cases, and `ERR_ABORTED` is not ignored as a
  class (`lib/browser.mjs`, `recordFailedRequest`):
  - a 200 on the page's own origin whose `content-length` was fully
    delivered (`sizes().responseBodySize`). The client's read of
    `/mcp-resources` is the one that shows this (#473). The gateway waits
    for a size report already in flight before it reads the line. Until
    that size is known the line stays an error. Its release step may move
    an unlabelled same-origin `/mcp-resources` abort to harmless only when
    that pane's mount went live and the inline mount stayed live. A
    cross-origin abort stays a failure.
  - a 204 on the page's own origin, whose body is empty and never read:
    the window's sign-in check `/browser/check` (#485).
  With no response, a short body, any other status, another origin, another
  error, or a page with no origin, it stays a failure (rows F1′ and F2–F4).
  Whether the bytes were right is each check's own assertions' to judge
  (`renders` in `mcp-apps-gateway.mjs` for `/mcp-resources`; the conversation
  loading at all for `/browser/check`).
  Harmless lines of either kind are kept in the JSON as `harmless` by
  `lib/page-lines.mjs`, which every `openPage` watches once `run.mjs` has
  bound the check's reporter (`verification/desktop/page-lines.md`). A
  step's result takes the lines so far; close reports what is left as
  `console`. A script does not splice the arrays. Vite's
  `[vite] connecting…` / HMR messages are logs, not errors. A reload caused
  by another edit landing on the dev server mid-run is not a finding —
  re-run.

## Where a conversation runs

- [ ] **The details sheet says where the agent runs and the lease's status, for
  every lease state the gateway publishes, read in full.**
  _Check:_ `lease-details.mjs` mounts the production details sheet over each
  published lease (none, live, ending, ended, interrupted, refused, unreadable,
  and live, lost and refused on an SSH host and on a paired machine), decoded
  by the actual client validator, at 360, 600 and 1440 px. It asserts the
  "Where it runs" rows in order (a refused lease shows only its status, and
  the host it was asked of; an unreadable one claims nothing known; an SSH
  host is named in full; a paired machine is "Paired machine" and the first
  eight hex digits of its key),
  that no value is cut short, and that the section stays inside the viewport.
  Fixture map: [conversation verification](../conversation/README.md).
- [ ] **A new conversation can be put on an SSH host the gateway names, or a
  paired machine connected when it asks, and only then.** _Check:_
  `lease-details.mjs` (`run-on-none`, `run-on-hosts`, `run-on-paired`)
  mounts the production composer tray: with no host there is no "Run on" row;
  with hosts it lists this computer (checked and focused) and each host in
  full, marked SSH, then each paired machine as "Paired machine" and the start
  of its key, marked Paired; a choice is reported by its full name and shown
  on the row, and nothing scrolls sideways. The tray is the only place a host
  is chosen; the gateway refuses a host its `config.json` does not name, and a
  paired machine that is not connected. The fixture owns its viewport height;
  the same checks measure its height and bottom against the viewport (within
  1 px), keeping the tray at its foot without scanning test utilities into the
  production CSS (#929).
- [ ] **Switching where a project runs keeps working sessions where they
  are, and makes the cloud box by itself.** _Check:_
  `conversation-stress.mjs` (`projectPlace`) holds a session working in a
  project on this Mac and ticks Cloud box in its Where it runs: a dialog says
  one session works on this Mac and stays there; Switch signs in through
  Boat's page and, with no box made by hand and no address typed, finds or
  makes the person's box on the stand-in cloud and the project's twin there.
  The held session still works on this Mac, a new chat in the project runs on
  the box in the twin, Delete VM is refused while the project starts there,
  and switching back asks nothing. `cloudbox` makes its box the same way,
  and Settings › Gateways offers no Create Cloud Box. The switch itself is
  modelled in [project place](../../docs/state/services/desktop/workspace/project-place.md).
  `cloudbox` then makes the stand-in cloud's stops slow and asks for a wake
  while one is under way: the wake waits until the VM reads at rest, and the
  woken box still runs after the earlier stop's time has passed
  ([cloud box sleep](../../docs/state/services/gateway/cloud-box-sleep.md)).

## Restored local tab lifetimes

- [ ] **Restoration creates a fresh local tab while preserving its durable target.**
  Finishing the original close affects the original remote conversation; the
  replacement owns its follow and has no old cancellation notice. Same-remote
  and different-remote replacements are measured at 360, 600 and 1440 pixels
  in both engines.
  _Check:_ `local-tab-lifetimes.mjs`; ordering rows LT1/LT6/LT7 in
  [local tab lifetimes](../../docs/design/local-tab-identities.md). Follow,
  stop and close counts are read from the fixture owner
  (`__localTabLifetimes.snapshot` in
  [live owner reads](../../docs/design/live-owner-reads.md)), not from
  attributes the last render copied.

## Committed transcript controls

- [ ] **Unconfirmed history has one notice and no offered controls.**
  _Check:_ `committed-transcript.mjs` mounts the production conversation controls
  and `applyView`; covers partial, stale, unknown and not loaded, complete empty,
  complete without live attachment, and complete with offered authority, including
  re-enable after incomplete history. Server projection tests own execution identity.
  Fixture map: [conversation verification](../conversation/README.md).

- [ ] **Empty display does not authorize saved-tab omission or gateway close.**
  _Check:_ `committed-transcript.mjs` feeds published view states through the actual
  decoder, Redux read projection, saved-tab selection and close thunk. Partial,
  not loaded, stale, unknown and complete-zero preserve one saved reference and
  dispatch zero gateway closes; confirmed complete-empty permits omission and one
  close. A truncated complete-empty view still preserves the reference. Both
  engines and all three widths assert the original local tab closes in every case.

- [ ] **A question answer belongs to the conversation whose fields were shown.**
  _Check:_ `committed-transcript.mjs --mode prod` renders the production
  `ConversationQuestions`, store controls and client serializer in Chromium and
  WebKit at 360/600/1440 pixels. Two conversations share turn/question IDs:
  three offered fields remain operable, an equal-key simultaneous ask retains
  its middle selection, switching transfers zero selections,
  and exactly two serialized actions retain their original targets (valid
  offered choice, then null decline). Source projection/recorder evidence;
  gateway/SDK tests own current-state admission. The primitive and ordering
  table are [question targets](../../docs/design/question-targets.md).

- [ ] **A Markdown table in a reply keeps every word whole and scrolls when wide.**
  _Check:_ `conversation-stress.mjs`'s `table` step (knob `tables`) sends from
  the window's composer; the scripted agent streams a narrow and a wide table.
  Once the last cell is drawn and the reveal has finished, both tables show
  their data rows once each and no short run ("Price", "$16.99", "Runtime",
  "Format") is split across lines, even under the transcript's
  `overflow-wrap: anywhere`. The narrow table fits the reply; the wide one
  scrolls in its own panel, fades its right side (`data-hidden-right`) and
  moves the fade left once scrolled to its end. The gateway's view holds the
  answer exactly as streamed. Chromium in the PR job; WebKit with the stress
  load run. The table itself is nessa_ui's `MessageMarkdown` / `Table`
  (`edgeFade`), with its own story checks.

- [ ] **A run of tool calls draws each call on one time axis, an instant
  call is a dot, and a long name is cut before the bar.**
  _Check:_ `conversation-stress.mjs`'s `trace` step (knob `traces`): the
  scripted agent makes three calls, one failing. The window folds them into
  "Ran 3 tools", which opens to one row per call with its status. Each bar
  starts within 3% of the axis where its call started, is at least as wide as
  it is tall (a call of a few milliseconds is a round dot, never a hairline),
  and ends no more than 0.5 px past the axis. One call is announced under a
  title far longer than its column, as a harness names a web search: every
  row's name ends before its bar's track starts, and the long one is cut
  with an ellipsis while still holding its whole title. A call's card shows
  its input.
  While the run is still at work (the agent holds after its last call), the
  trace alone says so: its line reads "Working", open or folded, the call at
  work is named once in its run, and no live row repeats it below
  (`shownActivity` in `model/transcript.ts`). Chromium in the PR job; WebKit with the stress load run. The trace itself is
  nessa_ui's `ToolTrace`, with its own story checks (`Instant`, `LongLabel`).

- [ ] **The transcript can be read compact: only what was said, with no tool
  runs, and one quiet line while the agent works.**
  _Check:_ `conversation-stress.mjs`'s `transcriptView` step (knob
  `transcriptViews`): Compact is chosen under Transcript in the pane's "…"
  menu, then the scripted agent makes the `trace` turn's calls. While it
  works, the transcript draws no tool run and exactly one live row, which
  reads "Working" and names none of the calls. Once it ends, the reply shows,
  no run does, and the gateway's view still keeps every call. After a reload
  the transcript is still compact (the choice is remembered in the webview's
  storage, one for every pane); choosing Detailed draws the turn's run folded
  as "Ran 3 tools". The views are `model/transcript-view.ts`.

### Onboarding readiness recovery

`node verification/desktop/scripts/onboarding-readiness.mjs` drives the real
setup UI, controller and HTTP adapter in Chromium and WebKit against controlled
HTTP responses that never send headers or never complete the JSON body. It
measures release at the ten-second request deadline (9.9–12 seconds including
browser scheduling), verifies the aborted first request, an enabled and painted
Check again control, and exactly one healthy retry that makes Claude ready.
Both cases require zero page errors. The rule is owned by
`src/onboarding/adapters/agents.ts`; ordering and unit regressions are in the
[adapter tests](../../src/onboarding/adapters/agents.test.ts) and
[setup recovery tests](../../src/onboarding/ui/onboarding-readiness-timeout.test.tsx).

### Runtime copy progress during setup

`node verification/desktop/scripts/runtime-copy.mjs` drives the real setup agent
list in Chromium and WebKit. The fixture moves a `RuntimeCopy` value; it does
not stage a runtime. The host retains the latest report and setup reads it
after subscribing; this fixture supplies the value directly. While the value is `copying`, the progress bar is named
"Preparing the private runtime" and its value follows the reported bytes. A
ready Claude stays enabled, with no `aria-disabled`. Advancing the report
moves the value, and `settled` removes the bar. Claude is still enabled.
Both engines require zero page errors and a painted Claude control. The copy
itself is
[ADR 109](../../docs/adr/done/109-parallel-runtime-staging.md). Signed-Mac
timing remains #562.

### Linux linger at setup

`node verification/desktop/scripts/linux-linger.mjs` drives the real setup UI
and controller in Chromium and WebKit. The fixture supplies the host's linger
answer; it does not call logind. After the shortcut, an offer shows the choice
and does not say the gateway keeps running after logout, and it does not ask
for an administrator. Accepting shows that sentence only when the answer is
`enabled`. Declining finishes setup without a call. A refusal and a failure
name `loginctl enable-linger` and claim nothing. An unsupported host claims
nothing. An account that is already lingering is reported without a call. Both
engines require zero page errors and painted controls. The screen is
[ADR 217](../../docs/adr/done/217-linux-linger-at-setup.md). The live bus is
`scripts/desktop/check-linux-linger.sh`, for user `lt` only. After the PAM
login session ends, the user is `lingering`, `user@<uid>` is active, and
`sleep infinity` is still running. A per-user `systemctl` machine match is
not that proof: it starts the user manager itself. `terminate-user` stops
that manager even when the linger file is present, so it is the negative
control: with linger then disabled, `user@` is inactive and the process is
gone.

### Attachment admission races

`node verification/desktop/scripts/attachments-races.mjs` drives the actual App,
Redux store and Markdown editor in Chromium and WebKit, with controlled native
picker/read, host drop delivery, image HTTP responses and scenario gateway/session
effects. The fixture supplies a digest and session readiness; it exercises no real
gateway, provider or authentication. A healthy Enter
control sends exactly once. Enter during an unresolved native image read sends
zero times, preserves the draft and paints **Attachments still loading**; read
completion allows one send containing the text and one image. A second URL drop
while the first fetch is pending paints **Still reading files** and starts no
second fetch. The JSON reports send, attachment, refusal and page-error counts
for all forty engine/scenario pairs. The `drop-capacity` case begins 64
batches in A/c0, switches to empty B/c0, and checks that the visible 65th-drop
refusal belongs to B. The rejected overflow and unknown results do nothing;
the oldest result attaches once to A, a duplicate does nothing, and B accepts a
new drop after the terminal result frees capacity. Committed feature evidence
for this flow records the source head, Chromium and WebKit screenshots, the
concise matrix output and the source-revert result in
[`attachment-drop-capacity`](evidence/attachment-drop-capacity/README.md).
Overlapping picker requests are
announced and resolved in reverse order across two providers with the same
conversation ID; each readiness tile and returned file stays with the provider
that started it. A late upload success or failure for a closed
parent leaves the replacement parent's shared-resource tile uploading (one rendered
`data-upload="uploading"` tile), per [attachment lifetimes](../../docs/design/attachment-lifetimes.md).
The same-parent remove/re-add cases also retain one uploading tile after an old
success/failure. Shared bytes receive two distinct placement uploads; removing
one aborts exactly one, keeps the other alive, and releases bytes only after the
last parent closes. A Provider replacement gives the new store's `a1` its own
upload: the old completion leaves its single rendered tile uploading, and only
its own reply makes that tile stored. An open original preview disappears when
the owner changes, despite matching local conversation/placement numbers. Unmounting
with three active uploads leaves the fourth queued after a completion; remounting
resumes that sibling. Native SVG bytes retain their MIME type and render a 4px
image from the object URL in both engines. This verifies browser interactions with the
production panel; it does not exercise an operating-system file picker. The
`folder-owner-send` and `folder-owner-drop` keep a same-ID pending folder walk
in A from blocking B's immediate send or next folder gesture; each settled walk
still writes to its captured provider. The JSON reports send, attachment,
refusal and page-error counts for all forty engine/scenario pairs.
`pathless-host-drop` case proves prose and image URLs delivered without a batch
beginning still reach the composer and the destination captured before the image
fetch waits. `browser-picker-fallback` cancels and reopens the native browser input,
then resolves its delayed file change after the provider has changed; the original
owner receives it. Cropped views of both results are retained in
[`attachment-gesture-owners`](evidence/attachment-gesture-owners/README.md).
`conversation-refusals` leaves one refused folder in each of two open tabs,
delivers A's result while B is active, revisits and answers A, and verifies B's
notice remains. The paired screenshots show each tab's own notice. A delayed
host-batch registration test also replaces the provider before the subscription
resolves and verifies the single mounted listener still captures the current
destination; a retained callback after unmount has no effect.
AL24 also covers a terminal refusal followed by a restored-draft retry. In each
engine, the fixture stages a 40 MiB native PNG as a 68 B processed image, refuses
the first send, retries it successfully, then accepts a second 40 MiB image. Both
reupload modes are exercised: the refused bytes remain stored, or the refused
image is staged again. The 80 MiB of originals crosses the 64 MiB sent-preview
cap; checks tied to the send execution IDs confirm the old failed turn becomes a
reference, the older Blob and object URL are released, and the second file remains
available. When the refused reference is no longer held, the transcript shows the
existing **No longer kept** placeholder. The bounded run is
`node verification/desktop/scripts/attachments-races.mjs --only terminal-refusal-preserved,terminal-refusal-reupload`.


## Usage limits (#1075)

`node verification/desktop/scripts/usage-limit.mjs --engine chromium,webkit`
loads `fixtures/usage-limit/`, a dev-server page that mounts the desktop
transcript and the panel transcript on one view. A timed reset that the
schedule accepted says **Auto-resuming** and the same local time on both
surfaces. An unknown reset says **Reset time unknown**. A user action says an
account change is required and does not invent a time. A timed reset the
schedule did not accept, with the preference on, says **Scheduling failed.**
The checkbox label is **Auto-continue this project's threads when limits reset**.
It shows the gateway preference, stays enabled, turns off when the person
unchecks it, and snaps back when that change fails. A pure limit does not say
the turn ended early and does not show the required-work sentence. At 360px
and 1000px the card stays inside its surface.
The scheduling-failure case holds the client clock one minute ahead of the
gateway reset and advances only its injected clock to the translated deadline.
Within 3 seconds both mounted cards change from **Scheduling failed.** to
**Resets** with the original reset time, without a new conversation view
([card clock subscription](../../src/conversation/ui/usage-limit-card.tsx)).

## Provider authentication recovery (#501)

`node verification/desktop/scripts/provider-sign-in.mjs --engine chromium,webkit`
also verifies optimistic sending/failed delivery, accepted pending inputs,
user-only running and output without reviving recovery or duplicating the retry. It
checks both workspace and floating panel against [ADR 501](../../docs/adr/todo/501-provider-authentication-recovery.md): at
360px and 1000px the card fits its pane, height is at most 130px, its button stays
within the card, keyboard activation opens the selected provider once, an
acknowledged launch keeps the card, a failed launch says so, and a newer
transcript removes the card. Both browser engines report geometry, launch counts,
and zero page errors. The raw authentication diagnostic is absent and unrelated
local notices remain. On the panel, an authentication diagnostic folded into
the turn's status stays off the card unless `requiredWorkFailed` is set, in
which case the required-work sentence is shown once beside it. On the desktop,
a local retry that hides the card shows the authentication terminal once, and
a failed retry still shows it.

The same script drives an older failed local submission through a later wire
refusal, a newer local submission after seeing that refusal, repeated replacement
views, and two retained locals superseded by another refusal. Both surfaces read
`src/provider-authentication/model/recovery.ts`: observed execution identity,
including accepted pending inputs, owns recovery rather than array-tail position
or clocks.


## Active message synchronization (#532)

- [ ] Ready active text reaches the desktop DOM plus two animation frames within
  600 ms in Chromium and WebKit, in both layouts. A held summary list and another
  conversation's held read do not delay delivery. One background read per
  conversation, at most four active reads per second, one-second summaries and
  no idle transcript reads. Running/queued text keeps fast polling after an idle
  send even while its summary still says idle (#616). `run-all.mjs --mode prod`
  gives this check its dedicated fixture build. `message-sync.mjs` measures these contracts over the
  production source, store and window with controlled gateway replies. See the
  [ordering table](../../docs/reviews/startup-latency.md#desktop-transcript-delivery-experiment-532).
  Three fresh-page runs report delivery median/max and frame attribution. Chromium
  uses calibrated 4x CPU throttling and checks the 50 ms frame budget through
  `lib/perf.mjs`; WebKit delivery is reported separately without CPU throttling.
  DOM plus frame opportunities do not measure transport, provider startup or compositor paint.

### Retained widget and drag resources (#616)

- [ ] The same inline widget keeps its proxy/app document and local state when
  surrounding transcript parts are added or removed (`message-sync.mjs`, retained-app).
- [ ] Resize removes a suspended returning drag copy in the resize event's turn,
  including a blur followed by resize (`drag.mjs`, return-interrupted).
  [ADR 238](../../docs/adr/done/238-desktop-workspace-frontend.md) owns the flight ordering.

## Confirmed approval-mode publication (#712)

`mode-publication.mjs` starts its own real gateway with the scripted ACP profile
and drives the production panel effects/store/ComposerTray and workspace Source
in Chromium and WebKit. The fixture is served in dev; run-all labels it dev-only
in production. It creates an idle conversation and sends no transcript output.

- A verified Ask-to-Auto commit advances public read revision, updates
  the visible tray through its actual control, and advances the Source transcript
  publication count.
- Repeating confirmed Auto and unchanged reads retain public/panel/Source
  revisions. Returning to Ask advances them again.
- Runtime, capabilities, lifecycle and content remain unchanged across the
  mode-only change. No client-side forced acceptance or fabricated revision is
  used. The check closes its own page, client and gateway stack.

Ownership and negative/recovered cases:
[conversation admission](../../docs/design/conversation-admission.md).


## Panel Messages catalogue follow (#722)

`panel-list-follow.mjs` runs a real private scripted gateway and mounts the
production ConversationList, effects, history store and client subscriptions
in Chromium and WebKit. It is dev-only in run-all. The external caller uses a
second authenticated connection under the same panel principal.

- External create/send, archive and unarchive update the already-mounted list.
  An archived held tab is excluded by explicit archived-list evidence. Catalogue
  deletion removes the remote row; omission alone does not mark a held tab deleted.
- Active and archived initial frames are required before first publication; they
  are independent bounded replacements, not an atomic catalogue snapshot.
- A controlled failure at the archived application port remains visible while a
  real active-list frame adds another conversation. New paired follows recover it.
  This injected outage does not claim to exercise a real gateway fault.
- Leaving closes both target follows; an external change while hidden applies
  nothing. Reopening catches up through two subscriptions. Normal external
  changes retain the original mounted pair; no one-shot list reads occur.
- Small screenshots show the live list and stale notice. The script closes its
  page/client/gateway and deletes its conversations.

The [panel-list ordering table](../../docs/design/record-subscriptions.md#panel-messages-list--issue-722)
owns initial-half, stale-read, command, cleanup, incomplete and retry cases; the
source-level regression tests cover those cases independently.

## Published files (#701)

`published-files.mjs` loads `fixtures/published-files/`, a dev-server page
that mounts the production transcript in the desktop window and in two
420 px panels over a fake gateway. Pictures are read back through the real
attachment client, at 30 ms for each range. The script runs in Chromium and
WebKit and is dev-only in run-all.

- [ ] **Every published file's card stays inside its transcript's column, and
  a picture is painted at its own size, verified.** _Check:_
  `published-files.mjs --only layout --shots <dir>`. In both surfaces, each
  card's left and right edges are within 0.5 px of its column. `noise.png` is
  decoded from a `blob:` URL at 160 × 120 and painted at 160 × 120 CSS px.
- [ ] **A window reads at most two held files at once, and every picture still
  arrives.** _Check:_ `--only queue`. Each surface's peak count of reads at
  the gateway is between 1 and 2, and all eleven pictures end up shown.
- [ ] **A file the conversation no longer keeps says so, with no Retry. A file
  it could not read now offers Retry, and the retry paints it.** _Check:_
  `--only states` (screenshots of both cards).
- [ ] **Save writes the published bytes exactly, under the published name, and
  never through a link in the page.**
  _Check:_ `--only save,save-host`.
  - In a browser, Save `notes.txt` and Save `noise.png` each produce a
    download that is byte-for-byte the published file, with no `a[download]`
    left in the page. Saving a file no longer kept says "Couldn’t save".
  - With the desktop host stood in for, Save begins one host save. Every part
    it sends is at most 1 MiB, the finished file is the published bytes, and
    nothing is given up.
  - The page never inserts an `a[download]` and no download starts.
  - The host's own bounds (1 MiB a part, 64 MiB a file, a save let go after
    60 s idle, the temporary file renamed into place only once whole) are
    asserted on real files by `cargo test -p nessa-app -- saving`.
- [ ] **A conversation with no turn, only a file published while none ran,
  shows that file and not the empty welcome.** _Check:_ `--only empty`.

## Turn outcomes

`turn-outcomes.mjs` loads `fixtures/turn-outcomes/`, a dev-server page that
mounts the desktop window over a fake gateway and the panel's transcript of
the same view. One turn failed before it replied, one was cancelled after a
partial reply, one was left unresolved with no diagnostic, and one is still
running and asking three questions. The view also carries the gateway's
notice that a review was left out. The script runs in Chromium and WebKit
and is dev-only in run-all. Question actions target the conversation pane;
the final removal checks still cover the entire desktop, including Needs you.

- [ ] **A failed, cancelled, or unresolved turn stays visible, with the
  gateway's status and diagnostic apart from a message that was not sent.**
  _Check:_ `turn-outcomes.mjs --only terminals`. The desktop shows Failed
  with "Provider connection lost", Cancelled with "Stopped", and Unresolved
  with no diagnostic. "Check the deploy.", "Halfway", and "Wait." stay.
  Nothing says "Not sent" for those turns.
- [ ] **The gateway's withheld-review notice is shown in its own words, and
  the questions it listed are on both surfaces.** _Check:_ `--only asked`.
  The notice is "A review was left out of this view." Both surfaces show
  "Where should this land?", "When should it ship?", and "Who should hear?".
- [ ] **Answering or skipping a question, or a later frame that no longer
  lists one, drops it on both surfaces.** _Check:_ `--only cleared`. Choosing
  Staging and Answer drops the first question. Skip drops the second. A frame
  that no longer lists the third drops it on the desktop and the panel.

## Tool disclosure scroll

`tool-disclosure.mjs` opens the sample conversations `split-panes` and
`retry-budget` in the desktop window. The rule is
`watchToolDisclosure` in `src/desktop/workspace/ui/transcript/tool-disclosure.ts`
and the state table in `docs/design/transcript-tool-disclosure-scroll.md`.
Chromium and WebKit, both layouts, at 1280×720, so the sample
conversation overflows while its tool header is still on screen at the end.

- [ ] **Opening or closing a tool run at the end of the transcript keeps
  that header's top within 1px and grows the distance from the end.**
  The same header stays within 1px when the reader is at the top.
  _Check:_ `tool-disclosure.mjs --only group-end,group-away`. Anchoring is
  off during the motion. The shot `waterfall-open-<engine>-<layout>.png`
  is that open run: the header's bar, each call's duration bar, and the
  0s–30s axis, with the header still in view. `waterfall-call-<engine>.png`
  is a call's details open under its row. Closing may move the header down
  only by the browser's clamp, and only as far as `scrollTop` decreases.
- [ ] **Opening a call's row at the end keeps that row's top within 1px.**
  _Check:_ `--only step-end`.
- [ ] **Showing the calls folded above a long run keeps that row's top
  within 1px.** _Check:_ `--only earlier` (`retry-budget`).
- [ ] **A growth while the reader is back at the end leaves them within
  24px of it.** _Check:_ `--only follow`. This is after a disclosure, so
  the hold has already let go.

## Transcript notes

`transcript-notes.mjs` loads `fixtures/transcript-notes/`, a dev-server page
that mounts the production transcript in the desktop window over a fake
gateway and in a 420 px panel; the panel applies the same view as its follow
does. The view has the gateway's shape: two turns, and two inputs still
waiting, each listed both as a queued turn and as pending. It has seven
notes: one in each state, from the owner and from someone the conversation
is shared with, one left before any turn, one after a turn the bounded view
left out (older than every turn it keeps), one left between the two waiting
inputs, and one whose text is a single word of over 300 characters. The script runs
in Chromium and WebKit and is dev-only in run-all. The rule it holds is
`placeNotes` and `TranscriptNote` (`src/conversation`), which both surfaces
use.

- [ ] **A note is a row of its own, right after the turn it followed.**
  _Check:_ `transcript-notes.mjs --only placement`. On both surfaces, notes
  and what the turns say read, top to bottom: the note left before any turn
  and the note after the dropped turn, the first turn, its two notes in the
  order left, the second turn, its two notes, the first waiting input, the
  note left after it, and the second waiting input. No note is inside a chat
  bubble or a turn's reply.
- [ ] **Each note says who left it, from where, and where it stands, in the
  same words on both surfaces.** _Check:_ `--only labels`. "Note left by the
  owner, from desktop" or "Note left by someone it is shared with, from
  phone"; no state for a recorded note, then "Waiting for the next turn",
  "Given to a turn", "Not delivered: expired" and "Not delivered:
  sharing changed".
- [ ] **A long note wraps inside its row and nothing scrolls sideways.**
  _Check:_ `--only wrap --shots <dir>`. Every note's left and right edges are
  within 0.5 px of its column, and its `scrollWidth` is at most its
  `clientWidth` + 1. The long note's text runs over more than two lines. The
  columns and the page have no horizontal overflow. The screenshots show both
  transcripts.
- [ ] **A bounded view that left older history out says so above the messages.**
  The fixture's view is truncated and complete. The desktop transcript says
  "Some conversation content is not shown." once, before the first message,
  and does not say the history is unconfirmed. "Here is the plan." appears
  once. _Check:_ `transcript-notes.mjs --only history`.

## Sharing a session (nessa_ui#128, #129)

`share-dialog.mjs` opens the dev server's page with `?gateway` against a
scripted product session that lists one conversation already shared Drive
with one linked device, and answers `conversation.shares` a page at a time,
`.share`, `.unshare`, `credential.list` and `agents.list`. It runs
in Chromium and WebKit. The rules are the gateway's; the dialog's order is
the table in `docs/design/read-grants.md` › "Dialog state and order".

- [ ] **Share… on a session's menu opens one dialog for it, focus inside,
  each grant said in words.** _Check:_ `share-dialog.mjs` (`open`). The title
  names the session; the existing grant reads "Drive · Read-only tools".
- [ ] **A Drive grant is sent as the wire takes it, and listed as the
  gateway reads it back.** _Check:_ `drive`. One `conversation.share` with
  `{ preset: "no_shell" }` and a request id and `expectedPolicyRevision` 0
  (a first grant), and no host list offered (every gateway runs only its
  own agents, ADR 1417); the notice says "Shared."; the new grant reads
  "Drive · No shell"; the notes say what a policy does not stop.
- [ ] **Full tool patterns can still be sent.** _Check:_ `budget`. Both
  pattern lists full (16 and 16), Share able to send; nothing sent.
- [ ] **A refusal is said in words, never a wire code.** _Check:_ `refusal`,
  and every step's scan for codes.
- [ ] **While a change is on its way, and the read after it, the form,
  Share and Revoke are held, and take input again once that read answers.**
  _Check:_ `held` (row D10), which holds the gateway's share answer and then
  its read; the footer says it waits on this conversation's own change
  (`this-session`), and says no reason while the read after it is on its
  way, since the list then predates the share (row D10).
- [ ] **After this window's own change, a failed read leaves the list held,
  not stale and actionable.** _Check:_ `stale` (row D10). The read after an
  Update is refused: the dialog reads as `held`, the form, Share, Change and
  Revoke are disabled, no reason is said and Start Again is not offered; Try
  Again reads the list, which shows Comment, with no reason.
- [ ] **Revoke asks first, then sends one unshare naming the revision it
  read, and the row goes when the list is read again.** _Check:_ `revoke`
  (`expectedPolicyRevision` 2).
- [ ] **A change built on a grant another window changed since is refused
  in words, nothing changes, and Start Again builds on what it holds now.**
  _Check:_ `changed` (rows D5, D10). The phone's grant is changed to Comment
  elsewhere (revision 3) after this window read revision 2; the share naming
  2 is refused `share_grant_changed`, the notice says it "changed since this
  list was read" (no cause named: it may be this window's own change), Share
  is held with the reason `changed`; Start Again shows Comment, and a share
  naming 3 answers "Shared.".
- [ ] **Tab stays in the dialog; Escape closes it and focus is back on the
  session's row.** _Check:_ `focus` (waits for that end state, 3 s).
- [ ] **A pinned session gets that focus on its row in the list's Pinned
  group, its only row.** _Check:_ `focus-pinned` (the sample workspace,
  which can pin; the gateway keeps no pin).
- [ ] **The panel fits the window.** _Check:_ `fit-1200`, `fit-420`; with
  `--shots <dir>`, screenshots of the grants, Drive form, budget, refusal,
  changed refusal and the narrow panel.
- [ ] **With no linked device and nothing shared, the dialog is one line.**
  _Check:_ `empty`. "No linked devices yet." and Link a Device, no Done and no
  Share; the link closes the dialog and opens Settings on Linked devices.

## Session list: pinned first, waiting rows (#1084)

- [ ] **In three columns the sidebar lists channels only; a channel's pinned
  sessions lead its list under "Pinned", each listed once.** _Check:_
  `columns.mjs` (`channels-alone`); Sessions in sidebar still discloses a
  channel's sessions.
- [ ] **A waiting row in Needs you is a plain session row.** No answer
  buttons or question forms are drawn in the list; clicking the row opens the
  chat, where the review or question is answered, and the answered row leaves
  Needs you. _Check:_ `conversation-stress.mjs` (`waitingRow`).

## The window never scrolls sideways (#1084)

- [ ] **The window and the workspace clip, never scroll** (`overflow: clip`),
  so no focus or scroll-into-view moves the columns under their edges; the
  tab strip brings a clipped tab into view by scrolling itself alone.
  _Check:_ `conversation-stress.mjs` (`window`: the chat surface reaches the
  window's right edge after many tabs and steps).

## Session rows: hover, menu, rename, delete, no swipe

- [ ] **Pinning a session closes its menu without painting a detached copy at
  the top-left.** Row-moving actions dismiss immediately when their anchor can
  move; `session-rows.mjs` samples every closing frame in Chromium and WebKit.

`session-rows.mjs` runs against the dev server's in-memory workspace, in the
session list (`session-list.tsx`, `session-row-actions.tsx`). A row takes no
swipe: the mouse drag is the drag to a pane and the context menu is the row's.

- [ ] **Under the pointer, Archive and More take the time's place.**
  _Check:_ `hover`. Away from the row its time shows and no button does;
  under it the two show at 26 px and the time does not.
- [ ] **More holds what the row can do, less the ways to open it; Rename
  edits the title where it stood.** _Check:_ `more`. Rename, Pin (Unpin when pinned), Fork,
  (Share…,) Archive, Delete…; the row keeps its buttons while the menu is
  open; the field takes focus and ↩ keeps "Rain plan".
- [ ] **Delete asks first.** _Check:_ `delete`. Cancel deletes nothing, and
  the menu opens again after the question and stays open; Delete removes the
  row.
- [ ] **The Archive button archives without opening the row.** _Check:_
  `archive`.
- [ ] **A sideways swipe moves no side column.** A two-finger swipe over the
  chat, the sidebar or the session list leaves the sidebar, the list, the rail
  and the right panel as they were, open or folded; one over a session row
  moves nothing either. _Check:_ `conversation-stress` step `swipe`.
- [ ] **A row takes no swipe.** _Check:_ `swipe`. Two fingers left, a long
  swipe left, and right: the row stays where it is, no Archive or Delete is
  uncovered, nothing opens and nothing is archived. A mouse drag does not
  slide the row (it is the drag to a pane) and right-click opens the row's own
  menu. The mouse check waits for the published prepared ghost and then its
  carrying mark before release: an unprepared flick is a click.

## A record the chat could not read

`transcript-unreadable.mjs` loads `fixtures/transcript-unreadable/`, a
dev-server page that mounts the production transcript in the desktop window
over a fake gateway and in a 420 px panel. The view has one completed turn
and two records the read could not apply: one before any turn, and one after
that turn. The script runs in Chromium and WebKit and is dev-only in
run-all. The line is `UnreadablePartLine` (`src/conversation`), which both
surfaces use.

- [ ] **A record that could not be read is one line, and the turn around it
  stays.** _Check:_ `transcript-unreadable.mjs --only line --shots <dir>`.
  On both surfaces the reading order is the line for record 3, "Plan the
  release.", "Here is the plan.", and the line for record 9. Each line says
  "Couldn't read this part of the conversation", has an empty
  `data-unreadable-report`, and contains no button. The empty welcome, the
  whole-chat unread sentence, and the omitted-history sentence are absent.
  The screenshots show both transcripts.

## User attachments in desktop reads — #682

`user-attachments.mjs` drives the production gateway projection and desktop message renderer at 360, 600 and 1440 pixels in Chromium and WebKit. Committed, pending and serialized/reopened image-only, linked-file-only, uploaded-file-only and mixed inputs retain the exact image encoding/size, linked path, and original uploaded-file name, a labelled attachment list and adjacent text. The reference placeholders show no preview or action when bytes are unavailable and fit the surface within 1 pixel of overflow. Reloading the fixture preserves the same metadata. The mapper and browser regressions hold this contract; agent-published file reads/saves remain covered separately by `published-files.mjs`.

The conversation stress `inputFiles` step runs the production Swift phone model through both its prepared-command journal and persistent outbox while background conversations run. It sends PDF, ZIP and text, retries through the same product path and identity, and checks placed bytes, saved references, one turn per identity and visible names. Build `PhoneSyncVerification` in the companion nessa-ios repository and set `NESSA_PHONE_FILES_VERIFIER` to its absolute executable path. Raise `--inputFiles` to repeat it. A missing verifier fails before starting a gateway.

The iOS repository's `phone-files-stress` macOS workflow owns default and raised phone runs against pinned public gateway source, alongside its private Swift product. The gateway's Ubuntu core and nightly jobs explicitly use `--inputFiles 0`; those jobs alone do not verify phone sending. For the full companion check, run `node <nessa-ios>/scripts/verify-phone-files-stress.mjs <gateway-root> <evidence-directory>` with the verifier environment set.

## Compact send recovery (#914)

`refused-messages.mjs` renders the panel's real refusal notice over a store
holding two refused messages, the newer one sent again and taken. It checks
that the older one is offered with Send Again enabled, and that pressing it
sends the older message's own text and leaves no refusal behind. With
`?case=image` the older message carries an image: Send Again puts it back, and
the button stays held while the image waits, uploads, fails and waits again,
and goes live only once it is stored. Both it and
`send-failure.mjs` load a source fixture, so `run-all --mode prod` leaves them
out as dev-server only.

`send-failure.mjs` exercises the real conversation composer and overview reply
pill at 360px and 1000px in Chromium and WebKit. The failure is above the composer,
says **Error sending** with the actual code, keeps the full diagnostic off screen
and sends it unchanged to the injected clipboard port on Copy. Send Again reuses
the refused message; Discard removes it. Clipboard permission failures and panel
retry/unknown-admission identities are also covered by application/component tests.
Native first-use and refused-agent setup use the existing selected-agent readiness,
installer and authentication controls, without automatic message replay. Both
engines exercise download → sign-in → ready on first use; successful setup retires
the ordinary hint, while independent audit failures remain visible.
At 360px the setup card, with a production-sized **Download Claude · 117 MB**
beside **Retry**, keeps both buttons whole inside the card and the
card inside the viewport, within 1 pixel.
While installation waits, both setup and the downloads list display a labelled
indeterminate progress indicator and the known 117 MB archive size in Chromium and
WebKit. Neither supplies a numeric completion value; the indicator fits the 360px
viewport and disappears on completion without replaying installation or messages.
Its visible spinner animates with ordinary motion preferences and stops with
reduced motion.
The fixture’s `?clipboard=native` path uses the real host writer for isolated
native window Copy verification rather than the browser test capture.
At 360px and 1000px in Chromium and WebKit, the setup card's **Close** is its
last action, on **Retry**'s row and to its right, inside the card within 1 pixel.
Switching the refused chat to a ready agent's model removes the card. Switching
back restores it, and **Close** removes it. Neither sends the message again
([KIROSI-005, KIROSI-006](../../design/features/agents/kiro-sign-in.md)). At
360px, Kiro's setup offers **Sign in to Kiro** first, with no key field until
the quiet **Use an API key instead** is clicked, which puts the API key form
beneath it in the card; a click on sign-in opens it once (KIROSI-004). The fixture
learns the gateway's default agent descriptions before it renders, as the
window does.

## Pane placement ownership (#914)

`drag.mjs --only pane-placement-local` checks four real panes in both engines
and layouts: a nonzero column offset remains on its pane root, while all eight
placement properties have their independent initial values in conversation
content. Existing drag checks verify the resulting geometry and identities;
`perf-budget.mjs` measures the actual drop at 4× CPU.

## Remembered permission confirmation (#944)

`scripted-scenarios.mjs --remember --only permission,allow` clicks the published
Always allow in this project option through the real window and isolated gateway
in Chromium and WebKit. The browser must receive one successful action receipt
for its original request, the rule catalogue must contain one new allow rule,
and the provider continues with the scenario's allowed reply. The test revokes
its isolated rule before the next engine. Normal scripted permission checks also
require a confirmed receipt; eventual provider output alone cannot mask a
rejected acknowledgement. SDK ACP tests cover remembered allow and deny, exact
logical attribution and the mapped provider wire option. Service tests keep a
second review pending and require live publication after success or consumption
with a typed failure.

- [ ] **Stopping a parent cancels owned child and grandchild turns by default** (#329).
  `parent-stop.mjs` creates them through the actual source-bound `nessa-agents`
  tools and clicks the window composer's ordinary Stop button. Chromium and
  WebKit assert one cancelled parent turn, cancelled descendants, an unrelated
  turn still running with its queued report-watch turn preserved, and no new parent turn during a 1500 ms report-delivery
  observation, then a later person command releases the retained child report.
  A second isolated gateway sets
  `subagents.stopChildrenOnParentStop:false` and asserts the descendants remain
  running. This runs in `pnpm test:e2e:scripted`; the Rust Stop/report tests own
  controlled races and restart coverage.
  The repeated `conversation-stress.mjs` step also observes the selected native
  session's ACP prompts: withdrawing an older queued report can publish empty
  cancelled history, but a further provider prompt fails even if it produces
  no output. Missing or damaged recording evidence fails the check.

- [ ] **Stress review answers keep their exact command ACK.** The window sends
  the intended conversation/execution/review/permission/option, and its matching
  command receives `applied: true`. Expiry or a lost ACK cannot become success
  merely because the card disappears. Provider completion remains checked by
  the existing final transcript and at-rest checks. _Check:_
  `lib/stress-review-answers.test.mjs` and `conversation-stress.mjs` in Chromium
  and WebKit; [ordering controls](../../docs/design/stress-review-answers.md).

- [ ] **Stress fixtures match their named access scenario.** `full` keeps the
  original successful access-change assertions on a model advertising all three
  modes. `ask-only` clicks Full and requires its exact unavailable refusal,
  retained Ask selection and shield, no new turn or elevated provider command,
  and a real review on the following permission turn. Incompatible model/scenario
  pairs fail setup without fallback. Run defaults and raised counts for each
  applicable profile; label the model and scenario in the evidence.

- [ ] **Layout observations follow actual geometry.** A swipe settles only after
  its finite geometry animations finish, within the original three-second bound;
  repeated pixels during a paused width transition are not settlement. Filled
  conversation slivers remain in 220–520 px panes; the short-home cutoff does not
  hide them. Removal checks reveal and reacquire the visible session row after a
  fold, then retain their next-frame reply and Stop assertions. _Check:_
  `session-rows.mjs`, `responsive.mjs --only list-gutter`, and
  `columns.mjs --only content-visible,reply-held,stop-held --sizes 760x700`.

### One header per chat; tabs only in the right panel

- `columns.mjs --only chat-layout` (Chromium and WebKit): with the side columns
  folded and two panes side by side, rail open and closed, no tab strip is drawn
  for the chats; each pane has one header in the titlebar's row, none of it on
  the window's controls (the cluster on the left, the panel's toggle on the
  right); each pane's picture reaches the window's top edge; and with the rail
  closed the left pane's composer starts past the corner mark.
- `widgets.mjs` and `subagents.mjs`: a card's Open adds a tab to its chat's
  panel, never a pane, the caret in its body; Open in Window and Back to Panel;
  Escape inside the panel steps back and never closes the tab; closing the last
  tab hands the caret to the chat's composer.
- `safe-area.mjs`: nothing but a header's picture is painted under the window's
  controls.
- The `window` conversation-stress step holds one header per chat in the
  titlebar row and the picture to the top edge, beside the session list and
  with the panes alone; the `panel` step holds the expanded panel to its own
  tabs or note, with ⌘N docking it.
- By hand: the traffic lights over the corner pane's picture on a Mac, windowed
  and fullscreen.

### Pending action ownership (#1087)

`user-flow-ordering.mjs` drives production AgentDownloads and useComposer against controlled ports in Chromium and WebKit: Busy and Not confirmed both keep Download absent after an older offers response (0 stale buttons, 1 dispatch), while a newer check restores it (1 button). Sending in A and clearing B leaves B expanded; refusing A while B sends cannot suppress B's own collapse. This is frontend dispatch/presentation evidence, not a claim about physical backend installation. The fixture needs dev mode and no gateway credentials.

The same `user-flow-ordering.mjs` fixture also checks a real permission-rule
Revoke during a focus refresh: 1 pending revoke dispatch, disabled controls
through its post-command reread, then enabled recovery. It does not prove
physical server mutation or ordinary separate-click reachability of the
qualified same-task composer counterexample.

## Pending settings action owners (#1087)

- [ ] **Native-hook saves retain one owner through the fresh read.** Repeated
  inputs cannot dispatch another write while pending; focus/visibility do not
  replace it. A replaced source starts its own read, and retired save/reread
  continuations cannot publish or release its pending action. Same-task repeated
  clicks and controlled provider replacement are qualified component orderings;
  production provider replacement remains unproven.
- [ ] **Allow admits one outstanding notification permission API request.** Its
  button is disabled until settlement; refusal or rejection permits recovery.
  Retired source/view completions cannot invoke replacement waiting-review
  replay. Counts establish API dispatch and callback ownership, not duplicate
  visible OS prompts or authorization bypass.

_Check:_ `settings-action-owners.mjs` (both engines), component regressions in
`native-hooks-rows.test.tsx` and `review-notice-rows.test.tsx`. See
[settings action ownership](../../docs/design/settings-action-owners.md).

## Menu-bar panel: page dots, accent and undo card

- [ ] **The panel's tabs are page dots after the selected chat's name.** Opening
  a chat from Messages adds a dot and names it in the lead. Once widths settle,
  the selected dot is the only bar, wider than every other dot.
- [ ] **A sent bubble wears the chat accent and its rim.** The bubble's
  background is `--nessa-chat-accent`, and its shadow carries
  `--nessa-chat-accent-rim`, both read from the live tokens.
- [ ] **Archiving from Messages leaves an undo row card.** The card names the
  chat and leads with its avatar. Undo unarchives it in the gateway, puts the
  row back, and the card goes.

_Check:_ `conversation-stress.mjs` step `menuPanel` (knob `menuPanels`), in
Chromium within the default run and alone in WebKit in CI (`local-auth.yml`).

## Local vault

- [ ] **Onboarding asks for no passphrase (#1340).** The setup window
  (`index.html?surface=setup`) opens with no vault dialog, whether the vault
  is not yet set up or locked; it is asked for when something first needs it.
  _Check:_ `vault.mjs` (`onboarding-quiet`) waits 3 s after the setup window
  draws and counts `[data-vault-dialog]` as 0, in Chromium and WebKit; the
  conversation stress setup window asserts the same before each onboarding
  replay.
- [ ] **The vault dialog's field and button end at its inset (#1340).** The
  passphrase field and the primary button end as far from the dialog's right
  edge as its words start from the left, within 1 px. _Check:_ `vault.mjs`
  (`session-lifetime`) measures the first setup or unlock dialog in Chromium
  and WebKit.

`vault.mjs` exercises setup strength and confirmation, wrong passphrase refusal,
transient input clearing, concise help, reload without re-unlock, and pipe EOF
locking through the actual gateway and native child. Check keyboard focus and
Later/Escape leave ordinary workspace use available. GitHub protected actions
still require backend admission after a canceled dialog.

The conversation stress notice and launch reloads check the current vault state.
After an earlier gateway restart has sealed it, they wait for the unlock dialog,
enter the disposable passphrase through the UI, and verify unlocked state before
continuing ordinary clicks. Review-notice identity, delivery and at-rest automatic
denial checks still apply. The minimized sequence is seed 2 with one pool step
and one notice step; pool precedes notice, whose page reload used to leave the
vault dialog blocking the main conversation click.

## Where agents run

- [ ] **Every agent runs on this gateway's own machine (ADR 1417).** No composer
  offers Run on, no channel is made or set up with a location, and Settings has
  no auto-stop for VMs, no thread order and no saved logins or ChatGPT
  accounts. A conversation an older build placed on another computer stays listed
  and readable, and a new message to it is refused `environment_not_configured`.
  _Check:_ the conversation stress `channel` step (no location question, no
  placement in the listing) and the eval story PLACE-001
  (`verification/eval/desktop/stories/upgrade-older-places.ts`, the stranded
  conversation).


## Background tasks

- The conversation stress `background` step starts a real local command through
  the MCP relay. Its original waterfall row stays running after the calling turn
  finishes, then settles with the command's actual output. Exactly one internal
  continuation reaches the conversation and no synthetic user bubble appears.
- Check the running and completed row in Chromium and WebKit. Ordinary foreground
  tools still settle when their calling turn ends. No separate task list is added.


### Vault passphrase hardening

- New setup refuses short/common/repeated input while an existing twelve-character
  vault remains unlockable; the vault script drives the real native pipe.
- Passphrase change seals, rejects the old phrase, accepts the new phrase and
  retains explicit recovery guidance after a lost response without replay.
- The conversation stress `passphrases` step changes through Settings, verifies
  Locked, explicitly unlocks, restores its disposable phrase and sends a reply.
  Run default1 and raised3. `vault.mjs`, `conversation-stress.mjs` own these checks.

### Gateway invitations

- [ ] **Focus and command layout follow the new page.** Entry, creation, resume,
  permanent stop and completion focus the visible region; ready creation focuses
  Create, and polling preserves the chosen control. While an exact native status
  response is held, the selected Cancel/Approve remains focusable and ARIA
  unavailable; keyboard activation sends no mutation. Releasing that response
  preserves focus with zero focusout events. The command fits its normal
  surface and a test-constrained 240px surface. _Check:_ `gateway-pairing.mjs`,
  Chromium/WebKit, both layouts; view focus regressions.
- [ ] **Choose before creating a PeerRead code.** Devices → Add device → Gateway
  keeps both true and false immutable after create; recovery reads the saved
  choice and does not reconstruct a code. The normal panel remains an Integration;
  true requires explicit Human sign-in on a separate pairing scope. _Check:_
  `gateway-pairing.mjs`, Chromium/WebKit and columns/sidebar: two choices, one
  Integration refusal without registration, one refresh/recovery, one native
  claim/approval per case. The production scripted runner includes this check.
- [ ] **Active can precede attribution.** A fixture audit insertion failure leaves
  the credential Active and no person link; retry keeps its credential and
  receiver, then the exact Human link commits. There are zero implicit share rows.
  Existing UI credential revoke removes that link. _Check:_ `gateway-pairing.mjs`;
  native admission/cleanup regressions remain the authority for no-share refusal,
  expiry, stale credentials and wire binding.
- [ ] **Permanent activation requires a new pairing.** Preserve the exact stop
  returned by approval. A retryable write offers retry; a permanent conflict
  offers cancellation, with no retry action. The disposable receiver-write collision
  rolls back before canonical cancellation; its reserved credential never
  publishes, no person link is inserted, and the terminal receipt names the Human. _Check:_ `gateway-pairing.mjs` and
  `add-gateway.test.tsx` (including preservation across polls).
- [ ] **Pairing sign-in ends.** Input clears on submission, no token in app storage
  or URL, no managed reconnect, and explicit end/completion closes the temporary
  socket while the panel stays connected. Unit tests cover deadline, pagehide,
  unmount, late connect and rejected commands after close. _Check:_
  `add-gateway.test.tsx`, `gateway-pairing.test.ts` and `gateway-pairing.mjs`.
- [ ] **Ended invitations retire the old session.** A terminal poll discards
  the code and closes the temporary socket. A fresh explicit resume reads status
  again and keeps a scope only for unfinished removal. Aborting any pending
  connection or identity read settles promptly without closing shared panel work;
  a late owned client closes before it exposes a command. _Check:_
  `gateway-pairing.mjs` (terminal poll), `add-gateway.test.tsx` (terminal replies,
  stale pending reads and Finish removal), and adapter abort regressions.
- [ ] **New invitations do not inherit old display facts.** End sign-in after a
  permanent stop, retire its stage through the disposable fixture owner, then
  create and claim a different invitation. Approval remains available. Status,
  code, stop and keyed fingerprint are one selected value; End, pagehide and
  deadline clear it together. _Check:_ `gateway-pairing.mjs`, all three teardown
  regressions in `add-gateway.test.tsx`, and selected-value ordering tests.
- [ ] **Uncertain reads have executable recovery.** One private status send fails;
  the page directs Back/reopen, then fresh sign-in resumes and cancels the same
  invitation without reconstructing a code. Setup and selected-view failures
  share that guidance. _Check:_ `gateway-pairing.mjs`, `add-gateway.test.tsx`.
- [ ] **A conversation continues after both choices.** Conversation stress's
  `gatewayPairings` knob defaults to one true/false/cancel cycle, turns native
  linking off again, and sends another message, retaining background, follower,
  at-rest and console checks. Run both layouts explicitly and raise the count.

### Terminal agents and OSC 7501 overview

- Terminals running Claude Code or Codex show their rounded-square Claude
  (orange) or Codex (white) badge and live OSC 7501 status (`blocked`,
  `working`, `done`, `error`) in the terminal pane header, session list, and
  sidebar channel tree.
- Running or settled Claude/Codex terminals appear in the Agents overview under
  their OSC 7501 group with a live `TerminalPeek`.
- In narrow mode (`< 820px`), `ArrowDown`/`ArrowUp` typed inside the inline
  `TerminalPeek` reach `terminal.input` without moving focus to another
  overview row.
- Pressing `Enter` on a terminal row (or clicking Open in `TerminalPeek`)
  leaves the overview and opens its terminal pane with the agent badge and
  status indicator. `terminal-overview.mjs` owns these checks in Chromium and
  WebKit.

### Layout shift

- A manual check, not part of `run-all` or CI. Slow 4G, cache off, 390×844,
  1440×900, and the shipped window. Chromium records the Layout Instability
  API. WebKit samples layout boxes. Movement inside the region a step just
  named is the interface answering; anything else scores.
  _Check:_ `pnpm check:layout-shift`. The rule is
  `docs/design/layout-shift.md`.

## Teams components

The desktop teams pieces on their dev-only preview page (`/teams-preview.html`).
Contract: [Teams in the desktop window](../../docs/design/teams-desktop.md).

- [ ] **A tree row's hover covers the whole row.** The hovered row spans the
  card edge to edge and draws the window's hover. _Check:_ `teams.mjs`
  (`row-hover`).
- [ ] **Team rows and the team head are one line each.** Every team and
  person row keeps its name on one line, its mark and its right-hand counts or
  ⋯ centred with the name, and the counts inside the row clear of the name.
  The head's `Teams › … › Team` crumb is the title: one line, each crumb part
  centred with the title and the ⋯ button, and a long team name truncates
  before the ⋯. _Check:_ `teams.mjs` (`layout`).
- [ ] **Rename takes focus as the menu closes.** Text typed right after
  picking Rename lands in the field; after the rename ends, focus is on the ⋯
  button. _Check:_ `teams.mjs` (`rename-focus`).
- [ ] **A person's ⋯ shows only while their row is hovered or focused.** At
  rest it is invisible; pointing at the row or reaching ⋯ with the keyboard
  shows it. _Check:_ `teams.mjs` (`person-actions-on-hover`).
- [ ] **A person's Rename takes focus as their ⋯ menu closes.** Nothing else
  focuses the field: it has focus before any key is pressed, text typed
  through the keyboard lands in it, and after the rename ends focus is back on
  that person's ⋯ button. _Check:_ `teams.mjs` (`person-rename-focus`).
- [ ] **A picker is one tab stop and moves with the arrow keys.** The focused
  choice is the checked one; closing the dialog returns focus to ⋯.
  _Check:_ `teams.mjs` (`move-keys`).
- [ ] **A delete the gateway refuses lists what blocks it.** The dialog first
  asks, then shows the work the team still owns once the gateway answers
  `group_owns_resources`. _Check:_ `teams.mjs` (`delete-refused`).

