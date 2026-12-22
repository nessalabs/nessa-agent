# Side chat

## User intent

A person can ask something on the side of a chat without adding to it (Saurav,
2026-12-21: "can we make an option to lets say start a sidechat?"). It is a
plugin, made only from what any plugin has, so it also shows that those pieces
are enough.

Sources:

- [Plugin views, chat access and chat actions (#2454)](https://github.com/nessalabs/nessa-agent/issues/2454)
- [Plugin commands](plugin-commands.md), [references](app-references.md),
  [full chat access](../gateway/plugin-chat-access.md)

## Decisions

- A side chat is a fork: the chat's turns are copied, and it goes on by itself.
  It is an ordinary chat of the person's, in the same project, and stays in
  their list. Nothing of it goes back to the first chat.
- The plugin draws no chat. Its page forks the chat it was told of and asks the
  window to show the fork in its own place, so the person gets Nessa's chat with
  everything it has. Rejected: a small chat drawn by the plugin, a second look
  for the same thing.
- What it needed that no plugin could do went into the reference primitive, for
  every plugin: opening in the page's place (APPREF-003), and opening for the
  person who has just picked its command (APPREF-004).
- It asks for `allChats`, since forking changes what chats there are, and for
  `tabs`, which opening a chat needs. Both are the person's to turn off, and the
  page says which one is missing.

## Requirements

- **SIDECHAT-001**: Side chat is listed under Made by Nessa. It adds one
  command to a chat, Start side chat, which opens its page beside the chat.
  The page forks that chat, and the fork takes the page's place with the
  composer ready to type in. Picked from a row in a list, the list keeps the keyboard, as it does for Open Beside. The first chat gets no message and stays where it was.
  Required scenarios: ships-with-nessa, command-starts-a-side-chat,
  first-chat-unchanged
- **SIDECHAT-002**: While it works, the page says so. When the person went
  elsewhere before the fork was ready, the page offers to open it and takes
  nothing in front. When the fork or the opening is refused, it says what
  happened and what to turn on, or offers to try again. Trying again after an
  answer that never came asks for the same fork, so it never makes two. A chat
  picked while another is starting is the only one the page opens, and the same
  chat picked again while it starts makes no second one.
  Required scenarios: waits-for-the-list, person-went-elsewhere,
  says-what-to-turn-on, retry-makes-one-fork, picked-twice-makes-one, newest-pick-opens

## Verification

- SIDECHAT-001: `spec_plugin_018_*` in
  `crates/nessa-app-package/tests/shipped.rs` (ships-with-nessa),
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-002: `packages/nessa-client/examples/side-chat/page.test.ts`.
