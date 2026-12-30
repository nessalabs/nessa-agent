# Layout shift check

Status: proposed. This is not an architecture decision record. It does not
change a boundary, a stored format, or a dependency direction, and it is
reversible. [ADR numbering](../adr/README.md#what-does-not) leaves that kind of
choice in the pull request. It is written down here because the check has
invariants a later run has to keep, and because the fixes are not allowed to
hide the jump.

An issue was not opened first. This agent's GitHub client cannot create
issues. The pull request is the place the decision is argued.

## What was found

Read from the current tree, before a throttled measurement. The measurement
is what confirms a row; a row that the script does not record is not a fix.

The desktop app is one window, not a URL router. Pages a browser can open
without a gateway credential:

| Page | What it is |
| --- | --- |
| `desktop.html` | The desktop window. In a browser with no `?gateway` it mounts the in-memory sample workspace (`workspaceBackend`). |
| `transcript-preview.html` | The real transcript over fixed turns. A dev preview, not a shipped bundle. |
| `messages-preview.html` | The panel's Messages tab over fixed conversations. Same. |
| `index.html` | The panel. In a browser it paints the access-token sign-in after startup (`BrowserSignIn`). The signed-in panel needs a gateway session. |
| `output.html` | The output window. Without the desktop host it settles on an empty file. |
| `call.html` | The call pill. Without a host picture it draws nothing. |
| `ask.html` | The bar shown while the ask keys are held. Without a held key it draws nothing. |
| `card.html` | The card over other apps. Without a card it draws nothing. |

The signed-in panel, a real gateway transcript, and a host-backed call or
output file are not reachable without a credential. The script does not ask
for one and does not type one. Those surfaces stay in the report as not
exercised. The sample workspace streams a scripted reply (`in-memory-source`),
which is the stand-in for sending a message and watching agent output.

Measured on Chromium at 1440×900, Slow 4G, cache off, before the title fix:
one load shift, score 0.0048, at 168.9 s. A `section.workspace-list` column
and the row under its title moved up 36 px. 36 px is
`--desktop-column-title-block` at `--desktop-text-display: 20px`. The column
title starts on the below row and the first measurement, a frame later, moves
it inline when it fits. That frame is the jump. The same run's live-time
wait recorded no shift. After the opening read, the load shift is gone.

What else the source suggested, and what the same run did with it:

- The column title is the shift the run recorded. It is fixed by reading
  the row's widths before the first paint (`column-header.tsx`). The below
  row is still the state before that read, so a column that has not been
  laid out keeps a title. The first painted frame is the measured row. An
  empty box is not stored: recording "below" from it would make the first
  real width a later change, and the column under the title would glide.
- Geist and Geist Mono are imported with `font-display: swap` and no
  metric-matched fallback. On this dev server the module graph arrives
  after the font, and the run recorded no font swap. No override is added
  from a guess.
- The live elapsed label is `tabular-nums` and the wait for its length
  change recorded no shift. No width is reserved from a guess.
- Session times are already `tabular-nums`. Copy confirmation on an approval
  command is absolutely positioned. Message and settings entrances animate
  `transform` and `opacity`, which the Layout Instability API does not
  count. Scrollbar gutters are stable on the transcript, the session list,
  and Settings, and `body` on the desktop is `overflow: hidden`. None of
  these get a change unless a recording shows a jump.
- The desktop window's configured size is 1100×760
  (`src-tauri/tauri.conf.json`, label `desktop`). The panel's is 420×900
  (label `main`). Verification's large window is 1440×900. A phone width is
  not a shipped window; it is still measured.

## Invariants

1. A shift is content that moves when the person did not move it. Opening
   Settings, switching a tab, expanding a row, or the transcript growing
   because a reply the person just asked for is arriving are the interface
   answering. A font swap, a late banner, a button that resizes on its own,
   or a count that pushes its neighbor is a shift.
2. A fix makes the final box known before the late content arrives: reserved
   space, explicit dimensions, a fallback whose metrics match the font, a
   fixed width for a number, a skeleton the same size as the content. Hiding
   the page, fading the jump, or delaying the render is not a fix.
3. Chromium throttles the network to Slow 4G (latency 562.5 ms, the download
   and upload of that preset), disables the cache, and throttles CPU 4× at
   390×844. WebKit has no CDP throttle. It uses a fresh context, so the cache
   starts empty, and delays each request by the same 562.5 ms. Its report says
   that throughput is not limited. A fix's note quotes both engines.
4. Every page is measured at 390×844 and at 1440×900. Each page is also
   measured at the size it ships: desktop 1100×760, panel and the panel
   previews 420×900, the call pill 336×48, the output window 960×720.
5. Every shift is logged with its time, its score, and the elements that
   moved, named by selector. The report does not include rendered text.
   JSON and Markdown are both written. The process exits 1 when the unexpected
   session score is above the threshold (default 0.1), or when an unexpected
   shift moves an interactive element by at least 8 px. It exits 2 when a page
   could not be measured and the threshold held. Chrome's score is the Layout
   Instability session window. That API often names the container, so the
   move limit reads the sampled position of the controls themselves
   (buttons, links, fields, tabs, menu items), and only when that sample is
   within 100 ms of an unexpected Layout Instability entry. A sample with
   no such entry is the offset chain settling, not a shift the browser
   recorded. WebKit has no such API; it
   samples layout boxes (offset, not transform) and scores those moves with
   the same session window. The two numbers are not interchangeable, and the
   note says which is which. The diagnostic log keeps 400 position changes.
   A later change at or above the movement limit is still recorded. Dropping
   a smaller change after that makes the WebKit score incomplete, and that
   run exits 2.
6. The observer is installed before navigation. Shifts from the first byte
   until the first flow step are unexpected, including a font that swaps while
   the page is still settling. Waiting for fonts is not the start of the score.
7. A shift is expected only when a flow step is in progress, the step named a
   region, and every moved element was inside that region. A click or a key
   pardons that region for 500 ms. The send step is different: the scripted
   reply's first text arrives at 1600 ms, so the 500 ms bound does not apply
   to it. While that step is in progress, only growth inside the focused
   transcript and its activity line is expected, until the reply settles.
   Opening or closing the overview pardons the overview layer and
   `.workspace-content`. The layer is the surface the key just opened. The
   content is what the cover skips, and that layout resumes when the cover
   lifts. The cover writes each skipped box's size first,
   because size containment would drop it, and the stylesheet's
   `contain-intrinsic-size: auto none` keeps that size when nothing else
   wrote one. The sidebar is not in that region. A node that has already
   left the document is inside the region only when removal stamped that it
   was. The removal observer watches `document`, so it is installed before
   `<html>` exists. An empty box is not that stamp. A sidebar control that disappears
   during the overview is still unexpected. The live-time
   step names no region. A glyph may change. Any
   element whose position changes stays unexpected. `hadRecentInput` does not
   pardon a shift.
8. One cause is fixed once, in the component that owns it. The check uses
   `openPage` and `preparePage` for the cache, the throttle, and the observer.
   `openPage` gained `video` (Playwright starts recording when the context is
   created) and `settle: false` (so a font that arrives during settle stays
   inside the score). Navigation uses the same `readyTimeout` as the selector
   wait: Playwright's 30 second default ends before the dev server's module
   graph arrives on Slow 4G. This check waits six minutes. Selectors live in
   `lib/selectors.mjs`.
9. The check is a manual tool. It is not a CI job and it is not part of
   `pnpm verify:desktop`.

The session score is the largest window of unexpected shifts that are under
one second apart and at most five seconds long.

## Decision

Add `pnpm check:layout-shift`, implemented as
`verification/desktop/scripts/layout-shift.mjs` on the existing verification
browser and dev server. It writes
`verification/desktop/evidence/layout-shift/runs/<label>/` (gitignored) and
can place before and after side by side with ffmpeg.

Fix only causes the before run records. Re-run the same command with a new
label and keep a before/after frame for each fix.

## Alternatives

| Alternative | Why it lost |
| --- | --- |
| Copy `shifts.cjs` from emilkowalski/skills beside the repo and give it its own browser launch. | This app has no URL router. Verification already owns the browser, the dev server, and the selectors. A second launch would be a second owner of those decisions. |
| Put the check in required CI. | It needs a browser, a throttled network, and minutes. The user asked for a manual tool, and verification checks are not CI gates. |
| A numbered ADR. | Nothing here is costly to undo, and no issue number is available from this client. |
| `font-display: block`, `optional`, or a fade until the font arrives. | That hides the jump and makes the first paint later. |
| Type fallback `size-adjust` by eye. | A guessed override moves the jump. If the before run shows a font swap, the overrides come from the latin variable files the app imports, and a test fails when the CSS and the files disagree. |
| Reserve a height for a streamed reply. | The reply's height is not known ahead of time. Growth inside the transcript the person asked for is expected. Growth outside it is a shift and is fixed at its cause. |
| Change `openPage` so every check records video and throttles the network. | Those belong to this check. Video and skipping the font settle are opt-in. The throttle stays in this check's `preparePage`. Callers that do not pass `readyTimeout` still navigate with the 30 second default. |

## What the check drives

The sample URL is `desktop.html` with an empty query: no `?gateway` and no
`?seeded`. On that page, at each of its widths, after the load:

- The session whose activity has already lasted 38 seconds
  (`split-panes`, "Editing workspace-panes.tsx") is opened if it is not the
  focused pane. That open pardons the pane for 500 ms. The step then clears
  its region and waits, at most 50 seconds, for `elapsed` to change length
  (`9s` to `10s`, `59s` to `1m 0s`, or `1m 9s` to `1m 10s`). The reply that
  was just typed is not the clock under test: a fresh send clears the
  activity line before the label reaches either boundary.
- Settings opens, then the Workspace and Advanced categories and one tab in
  each. The region is `.settings`, for 500 ms.
- The Agents overview opens, a row is chosen, and it closes. Opening and
  closing pardon the list and the panes the cover stands over, for 500 ms.
  Choosing a row pardons the overview layer and the list and panes until the
  overview has left, or 500 ms when it stays. On a throttled phone the staged
  leave outlasts 500 ms, and the rows are already detached when they report.
  Removal stamps the region they were in, and that stamp is what pardons
  them. The sidebar is not pardoned.
- A message is sent and the scripted reply streams. The region is the focused
  transcript and its activity line, until the reply settles.
- A session row's menu opens. The region is that row and the menu, for
  500 ms. Hovering the row trades its time for its actions; that swap is the
  hover.
- The signing sample's Copy control is activated. The step names no region.
- The quick switcher opens and closes. The region is its dialog, for 500 ms.

These pages are loaded and reported, with no flow, at 390×844, at 1440×900,
and at the shipped size named above:

| Page | Shipped size |
| --- | --- |
| `transcript-preview.html` | 420×900 |
| `messages-preview.html` | 420×900 |
| `index.html` (signed-out sign-in) | 420×900 |
| `index.html?surface=setup` | 420×900 |
| `icon.html` | 420×900 |
| `output.html` | 960×720 |
| `call.html` | 336×48 |
| `ask.html` | 420×280 |
| `card.html` | 420×280 |

The script does not submit the token field. `call.html` draws no picture
without the host, and `output.html` settles on the empty file without one.
A signed-in panel, a real gateway transcript, and a host-backed call or
output file stay in the report as not exercised.

## Consequences

The first full run is slow: Slow 4G latency applies to every module of the
dev server, and the cache is off. A warm of the dev server loaded 1590
modules, so one page can take a few minutes before it paints. `--pages`
reruns one page. A production build is a later flag, not the default, because
the dev server is what a person has running.

A fallback font can leave a one-pixel difference on a string whose widths do
not match the average. The after run is what says whether that remainder is
still a jump.

Surfaces that need a gateway stay unmeasured until someone runs the check
with a session they created themselves. The script may gain a `storageState`
path later. That file stays gitignored, and the script still never reads a
password.
