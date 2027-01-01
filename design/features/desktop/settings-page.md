# Settings page masthead, condensing bar, arrival motion, search, hooks, and focus ring

## User intent

Opening Settings from the `"nessa Studio"` footer or shortcut renders every
category masthead clear of the titlebar row across window sizes, keeps common
pages above the fold at 1000x700, condenses the scrolled page title into the top
bar without overlapping controls, animates arrival within 300ms (or not at all
under reduced motion), routes search and `ControlOrMeta+F`, presents review
notices, remembered rules, and native hooks on their tabs, and draws the focus
ring on keyboard-focused tabs and switches.

Settings opened with its shortcut while a chat is open as a pop-up works from
the first press and the first scroll, and the pop-up waits underneath: it is
still there, with the keyboard back in it, when Settings closes.

Sources, each quoted where a rule below rests on it:

- [Open, search, and change desktop settings](../../../docs/state/services/desktop/workspace/open-search-and-change-desktop-settings.md):
  Settings entry, search, masthead, condensing header, and keyboard navigation.
- [Configure native hooks](../../../docs/state/services/desktop/workspace/configure-native-hooks.md):
  Native hooks tab separation and trust warning.
- [Enable review notices](../../../docs/state/services/desktop/workspace/enable-review-notices.md):
  Privacy and permissions Access tab review-notices control.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/settings-page.mjs`).

## Observations and assumptions

- Runs against a local gateway and mock Codex in the Chromium desktop-host
  window, plus a secondary reduced-motion context for arrival checks.

## Requirements

- **SETPAGE-001**: Settings masthead clearance, above-the-fold fit, condensing scroll title, arrival motion budget, search routing, Privacy and permissions tabs, nessa Studio footer toggle, and keyboard focus rings all hold.
  Required scenarios: settings-masthead-condense-arrival-search-hooks-studio-and-focus-ring
- **SETPAGE-002**: With a modal pop-up open, Settings takes the pointer, the wheel and the keyboard from its first frame; nothing pressed in it, Escape included, closes the pop-up, a dialog opened in it looks and closes as usual, and closing Settings gives the keyboard back to the pop-up.
  Required scenarios: settings-over-popup-chromium, settings-over-popup-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/settings-page.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/settings-page.mjs`.
- [x] `eval` Stories `settings-over-popup-chromium.ts` and
  `settings-over-popup-webkit.ts`, one flow in
  `verification/eval/desktop/settings-over-popup.ts`.

## Verification

- `verification/eval/desktop/stories/settings-page.ts`
- `verification/eval/desktop/stories/settings-over-popup-chromium.ts`
- `verification/eval/desktop/stories/settings-over-popup-webkit.ts`
