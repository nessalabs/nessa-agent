# Session row hover actions, More menu, rename, delete, archive, and swipe

## User intent

A session row shows its timestamp at rest and swaps it for 26px Archive and More
buttons on hover; More lists Rename, Fork, optional Share, Archive,
and Delete… while keeping row actions visible; inline Rename persists and returns
focus; picking an item closes the menu without a top-left flash and returns focus;
Pin is listed only where chats can be pinned, which a gateway's cannot; Delete… confirms
before removing and restores focus on Cancel or moves focus on Confirm; Archive
removes without disturbing the open chat; mouse drag starts a pane drag without
sliding the row, right-click opens the row menu, and horizontal wheel swipes do
nothing.

Sources, each quoted where a rule below rests on it:

- [Pin, archive, or close a workspace session view](../../../docs/state/services/desktop/workspace/pin-archive-or-close-a-workspace-session-view.md):
  hover actions, More menu, pinning, archiving, and focus handoff.
- [Find, archive, or delete a conversation](../../../docs/state/services/desktop/chat/find-archive-or-delete-a-conversation.md):
  renaming, archiving, and confirmed deletion of a conversation row.
- Tracking issue `#1974` (`#2045`, replacing `verification/desktop/scripts/session-rows.mjs`).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  with five seeded conversations so both selected and quiet rows exist.

## Requirements

- **SESSROW-001**: Session rows swap timestamp for 26px Archive/More buttons on hover, expose the expected More menu, without Pin, with inline Rename, a menu that closes without a flash, confirmed Delete with Cancel focus return, Archive without changing open session, pane-drag without row sliding, right-click context menu, and inert horizontal wheel swipes.
  Required scenarios: session-row-hover-more-rename-delete-archive-and-swipe

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/session-rows.ts` on a local
  world with the Chromium window and mock Codex. It replaces
  `verification/desktop/scripts/session-rows.mjs`.

## Verification

- `verification/eval/desktop/stories/session-rows.ts`
