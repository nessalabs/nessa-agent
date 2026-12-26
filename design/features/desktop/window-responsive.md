# Desktop responsive layout across widths

## User intent

Resizing the desktop window across narrow and wide viewports preserves a new
session home's draft across shape transitions, prevents composer controls from
overlapping across split panes, folds and unfolds the Settings sidebar at narrow
and wide widths, and keeps the Agents overview header above its scroll region
with Escape clearing active count filters before leaving the overview.

Nessa draws no header art of its own: a new chat and a conversation are plain
until the person adds a picture, and plain again once they remove it. A new
chat's header carries a Customize button, where a picture is added, framed and
removed. It sits at the header's bottom right, clear of the window's own controls along the top edge
at every size the desktop window allows (800x480 and up).

Sources, each quoted where a rule below rests on it:

- [Personalize the home, header, and composer](../../../docs/state/services/desktop/workspace/personalize-the-home-header-and-composer.md):
  home shape crossings preserving draft text and composer layout.
- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md):
  responsive sidebar folding in Settings and workspace.
- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  overview header layout and two-step Escape filter clearing.
- Saurav, 2026-12-25: "the customize and add are overlapping with one another.
  Can we move that to bottom right of that header".
- Saurav, 2026-12-25: "by default just remove that? I don't want that header.
  Maybe if users want, we already give them the option to include their own",
  and "Let's not remove the ability for them to add their own headers. We can
  keep that as is".
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/responsive.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex across narrow and wide viewports.
- A picture's header starts above a plain one's, so a place measured from the
  header's top differs between the two and between a pane whose title row is
  above the home and one whose title row lies over it. The bottom edge is the
  same distance below the button in all of them, and one rule in
  `src/desktop/styles.css` places the button from it.

## Requirements

- **RESP-001**: New-session home drafts survive shape crossings, composer controls never overlap across widths, Settings folds and unfolds its sidebar by width, and the Agents overview header stays above its list with Escape clearing count filters before exiting.
  Required scenarios: desktop-responsive-composer-chips-settings-fold-home-shape-and-overview-header
- **RESP-002**: In a project's new chat nothing is drawn in the header until a picture is chosen, and again once it is removed. With no picture and with one, at wide and narrow widths and with the sidebar open and closed, Customize sits at the header's bottom right, clear of the titlebar's Add and of the greeting, takes the pointer, and opens its menu inside the window.
  Required scenarios: customize-sits-bottom-right-clear-of-add

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/window-responsive.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/responsive.mjs`.
- [x] `eval` Story `verification/eval/desktop/stories/header-customize-place.ts`
  on the same world, in a project with one new chat.

## Verification

- `verification/eval/desktop/stories/window-responsive.ts`
- `verification/eval/desktop/stories/header-customize-place.ts`
