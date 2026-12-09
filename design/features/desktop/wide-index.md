# Wide conversation index replay and delta frames

## User intent

Reloading the workspace over more conversations with long previews than fit in a
single 64 KiB socket frame keeps one open session socket, streams the index as a
multi-frame `conversation.listed` replay starting with `replace: true`, requests
`channel.list` once alongside the replay, opens the oldest conversation from the
list, and delivers a subsequent rename as a small incremental delta frame without
walking `conversation.observe`.

Sources, each quoted where a rule below rests on it:

- [Show the chat list from its first frame](../../../docs/state/services/desktop/workspace/show-the-chat-list-from-its-first-frame.md):
  multi-frame `conversation.listed` replay and incremental delta updates.
- [Load, browse, and resynchronize the workspace](../../../docs/state/services/desktop/workspace/load-browse-and-resynchronize-the-workspace.md):
  single session socket and parallel `channel.list` load on workspace reload.
- Tracking issue `#1974` (`#2045`, replacing the `wideIndex` stress step).

## Observations and assumptions

- The window is the gateway's web window in Chromium, signed in as the owner,
  seeded with 120 conversations whose previews force a multi-frame replay.

## Requirements

- **WIDEIDX-001**: Reloading over 120 wide chats keeps a single open `/session` socket, delivers `conversation.listed` as a multi-frame replay starting with `replace: true`, calls `channel.list` once before replay completion, opens the oldest chat, and sends a subsequent rename as a small non-replace delta frame (`<= 4096` bytes) without calling `conversation.observe`.
  Required scenarios: wide-index-replay-frames-oldest-open-and-small-rename-delta

## Plan

- [x] `eval` Story `verification/eval/desktop/stories/wide-index.ts` on a local
  world with the Chromium window and mock Codex. It replaces the stress step
  `wideIndex`.

## Verification

- `verification/eval/desktop/stories/wide-index.ts`
