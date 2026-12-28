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
- **SHAREDCTL-002**: Every list item of the workspace sidebar (the top rows, pinned files, projects and chats, not the section headings) sits in a list and shows no bullet, in the columns and the sidebar layout. Agents, Decisions and Library are in the top list. The top rows and pinned files keep one left edge and width; rows of the columns layout's top list stand 1px apart, those of the sidebar layout touch.
  Required scenarios: sidebar-rows-show-no-bullets, sidebar-rows-show-no-bullets-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/shared-controls.ts` on a
  local world with the Chromium desktop-host window. It replaces
  `verification/desktop/scripts/shared-controls.mjs`.
- [x] `eval` Stories `verification/eval/desktop/stories/sidebar-rows.ts` and
  `verification/eval/desktop/stories/sidebar-rows-webkit.ts` measure the sidebar's
  rows in Chromium and WebKit.

## Verification

- `verification/eval/desktop/stories/shared-controls.ts`
- `verification/eval/desktop/stories/sidebar-rows.ts`
- `verification/eval/desktop/stories/sidebar-rows-webkit.ts`
