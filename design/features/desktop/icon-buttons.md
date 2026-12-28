# Desktop icon button contract, hover, and keyboard focus

## User intent

Every desktop icon button uses the unified `.desktop-icon-button` component at
one of the square sizes (`tab` 22 px, `sm` 26 px, `md` 28 px, `lg` 32 px), either
`rounded` or `pill` shape, with an `aria-label` matching its tooltip text and
shortcut or, on a button repeated along a list, the tooltip's action and the
item it acts on ("Close" and the tab's name), no legacy icon-button classes remaining, `--desktop-hover-strong`
background fill on hover, and a visible focus outline on keyboard focus.

Sources, each quoted where a rule below rests on it:

- [Follow focus and route keyboard actions](../../../docs/state/services/desktop/workspace/follow-focus-and-route-keyboard-actions.md):
  keyboard focus on desktop controls renders a visible focus indicator across
  the workspace chrome.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/icon-buttons.mjs`).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  checking every mounted `.desktop-icon-button` in the loaded workspace chrome.

## Requirements

- **ICONBTN-001**: Every visible `.desktop-icon-button` is square at its declared size (22, 26, 28, or 32 px), matches its rounded or pill radius, carries an `aria-label` matching its tooltip and shortcut when enabled, or starting with the tooltip's action and naming the tab or row it acts on, leaves no legacy icon-button classes mounted, fills with `--desktop-hover-strong` on hover, and draws a visible outline on keyboard focus.
  Required scenarios: icon-buttons-contract-hover-and-focus

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/icon-buttons.ts` on a
  local world with the Chromium window. It replaces
  `verification/desktop/scripts/icon-buttons.mjs`.

## Verification

- `verification/eval/desktop/stories/icon-buttons.ts`
