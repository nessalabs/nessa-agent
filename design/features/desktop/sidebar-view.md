# Sidebar Tasks and Places view

## User intent

The desktop window draws no side rail. Nessa's mark at the foot of the sidebar
flips the sidebar between Tasks and Places: Tasks stays mounted while hidden,
Devices is listed as the current place covering the inert workspace content,
the lit tile moves, and "nessa Studio" stays unchanged. Opening the Agents
overview from Places returns the sidebar to Tasks, and sending a message still
works.

Places is a screen of its own, a separate part of the window (Saurav,
2026-12-12): clicking the sidebar's button, dragging the sidebar's edge or
resizing the window while on Devices must not jump back to the chats, and the
right panel's toggle is not offered there.

Sources, each quoted where a rule below rests on it:

- [Fold, reveal, and resize side columns](../../../docs/state/services/desktop/workspace/fold-reveal-and-resize-side-columns.md)
  and [Desktop verification checklist](../../../verification/desktop/CHECKLIST.md)
  (`ADR 326 › Places`): Places swaps the sidebar list while keeping workspace
  controls and overview transitions (`⇧⌘A`) intact.
- [Show Places as a screen of its own](../../../docs/state/services/desktop/workspace/places-screen.md)
  and its model `PlacesScreen.tla`: "The page is not made of the window's
  columns, so changing them leaves it where it is" and "On a page the titlebar
  shows only the sidebar's button."
- Tracking issue `#1974` (`#2045`, replacing the `sidebarView` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with a mock Codex agent.

## Requirements

- **SIDEBAR-001**: The window draws no side rail and offers no side-rail switch in Settings; Nessa's mark flips the sidebar between Tasks and Places with Devices covering inert workspace content; opening Agents overview from Places returns the sidebar to Tasks; a message sent afterward is answered.
  Required scenarios: sidebar-flips-between-tasks-and-places
- **SIDEBAR-002**: Places is a screen of its own: on Devices the titlebar offers no right panel, maximize or session list button and a right panel left open is not drawn; hiding and showing the sidebar, dragging its edge and narrowing the window keep Devices in front, and the right panel's key is declined there. (The session list key, Escape, declined keys and the dock on the way back for work are checked by `layouts.test.tsx` and `PlacesScreen.tla`.)
  Required scenarios: places-keeps-its-screen
- **SIDEBAR-003**: The chat behind a page (Devices, the Library, Shared with you, a plugin) deleted from another client leaves the page in front; the window falls back to another chat or a new one under it, and work brought in front afterwards still turns back to the chats.
  Required scenarios: chat-behind-deleted-elsewhere, chat-behind-deleted-in-webkit

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/sidebar-view.ts` on a
  local world with the Chromium window and mock Codex. It replaces the stress
  step `sidebarView`.
- [x] `eval` Story `verification/eval/desktop/stories/places-screen.ts` on the
  same world: SIDEBAR-002.
- [x] `eval` Story
  `verification/eval/desktop/stories/page-behind-chat-deleted.ts` and its
  `-webkit` twin: SIDEBAR-003.
- [x] `test` Both layouts in `layouts.test.tsx`: SIDEBAR-003.

## Verification

- `verification/eval/desktop/stories/sidebar-view.ts`
- `verification/eval/desktop/stories/places-screen.ts`
- `verification/eval/desktop/stories/page-behind-chat-deleted.ts`
- `verification/eval/desktop/stories/page-behind-chat-deleted-webkit.ts`
- `src/desktop/workspace/ui/layouts/layouts.test.tsx`
