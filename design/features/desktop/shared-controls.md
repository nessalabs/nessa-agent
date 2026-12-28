# Desktop shared UI controls contract

## User intent

Shared UI patterns across the desktop window — the `"nessa Studio"` footer
identity in the workspace and Settings, right-panel empty states, quick-switcher
key caps, sidebar and session list rows, and the Agents overview segmented
counts — each use their shared `@nessa-ui/react` kit or `ListRow` component and
conform to the window's measured token scale.

Sources, each quoted where a rule below rests on it:

- [Window preferences](../../../docs/state/services/desktop/workspace/window-preferences.md):
  shared window token scale and chrome surfaces.
- [Show the chat list from its first frame](../../../docs/state/services/desktop/workspace/show-the-chat-list-from-its-first-frame.md):
  sidebar and list row components and selection styling.
- [Open, resize, expand, and restore the right panel](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md):
  right-panel empty state presentation.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/shared-controls.mjs`).

## Observations and assumptions

- Runs in the Chromium desktop-host window against a local gateway and mock
  Codex, resolving CSS custom properties via a probe on `[data-surface]`.

## Requirements

- **SHAREDCTL-001**: Identity buttons, empty states, `Kbd` key caps, sidebar/list rows, and the overview’s group heading buttons match their component slots and window token scale. The identity row's icon stands as far from the window's left edge as from its bottom edge, on a row as tall as the titlebar, in the workspace and in Settings, with no line above it.
  Required scenarios: shared-controls-identity-empty-state-keycaps-rows-and-segmented

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/shared-controls.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/shared-controls.mjs`.

## Verification

- `verification/eval/desktop/stories/shared-controls.ts`
