# External catalogue create, archive, unarchive, and delete follow

## User intent

When another gateway surface creates, archives, unarchives, or deletes a
conversation, the desktop window's conversation list follows each change live
without reloading.

Sources, each quoted where a rule below rests on it:

- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  live conversation list synchronization across external callers.
- [Find, archive, or delete a conversation](../../../docs/state/services/desktop/chat/find-archive-or-delete-a-conversation.md):
  archive, unarchive, and delete visibility in the active list.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/panel-list-follow.mjs`).

## Observations and assumptions

- Uses `people.owner.app()` as an external gateway caller while observing live
  list updates in the Chromium desktop-host window.

## Requirements

- **PANELLIST-001**: External conversation create, archive, unarchive, and delete operations update the desktop window's active conversation list live without reload.
  Required scenarios: external-catalogue-create-archive-unarchive-and-delete-follow

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/panel-list-follow.ts` on a
  local world with the Chromium desktop-host window and mock Codex. It replaces
  `verification/desktop/scripts/panel-list-follow.mjs`.

## Verification

- `verification/eval/desktop/stories/panel-list-follow.ts`
