# Open, expand, dock, and close the right panel

## User intent

A person toggles the right panel beside a conversation with `⌥⌘B`, sends a
message while the panes make room for it, expands the panel for that chat alone
(showing its tabs or "Nothing open", no chat tab strip, and no sidebar toggle
in the titlebar), docks it automatically when starting a new session with `⌘N`
so the new session opens in sight, restores an expanded panel with `Escape`,
and closes it with `⌥⌘B` so the panes reclaim the full width.

Sources, each quoted where a rule below rests on it:

- [Open, resize, expand, and restore the right panel](../../../docs/state/services/desktop/workspace/open-resize-expand-and-restore-the-right-panel.md):
  the right panel opens beside the split-panes grid, expands over the panes
  without drawing a chat tab strip, docks when `⌘N` opens a new session,
  restores on `Escape`, and restores grid width when closed.
- Tracking issue `#1974` (`#2045`, replacing the `panel` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent so a message can be sent beside the open panel.

## Requirements

- **PANEL-001**: Toggling the right panel with `⌥⌘B` opens and closes it while resizing the split-panes grid, expanding it shows only the panel's tabs or empty note without chat tabs or a sidebar toggle, `⌘N` docks an expanded panel so the new session opens visible and not inert, and `Escape` restores an expanded panel.
  Required scenarios: panel-open-expand-new-session-and-close

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/right-panel.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `panel`.

## Verification

- `verification/eval/desktop/stories/right-panel.ts`
