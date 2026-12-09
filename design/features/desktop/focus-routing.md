# Desktop focus follows focused pane and routes keyboard actions

## User intent

Whenever another pane takes focus — new session, split beside, split down,
pane number shortcuts, next/previous pane, or closing a pane — the caret lands
in the focused pane's composer. Closing the quick switcher without a pick,
closing Settings, or leaving the Agents overview with Escape returns the caret
to the focused pane's composer, while opening the Agents overview lands focus
on an overview row and ArrowDown walks to the next row.

Sources, each quoted where a rule below rests on it:

- [Follow focus and route keyboard actions](../../../docs/state/services/desktop/workspace/follow-focus-and-route-keyboard-actions.md):
  focus follows the focused pane across pane commands, overlays, and overview.
- [Review agents, answer requests, and reply from the overview](../../../docs/state/services/desktop/workspace/review-agents-answer-requests-and-reply-from-the-overview.md):
  keyboard entry, ArrowDown navigation, and Escape exit in the Agents overview.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/focus.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex using `ControlOrMeta+...` shortcuts.

## Requirements

- **FOCUS-001**: Pane creation, splitting, switching, closing, dismissed quick switcher, closed Settings, and Agents overview entry/walk/exit all place keyboard focus on the expected composer or overview row.
  Required scenarios: desktop-focus-follows-focused-pane-switcher-settings-and-overview

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/focus-routing.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/focus.mjs`.

## Verification

- `verification/eval/desktop/stories/focus-routing.ts`
