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
- A fork may be given its title when it is made (`conversation.fork`), by any
  caller. Rejected: letting plugins rename chats, which would let one rename
  every chat the person has; and a title the gateway makes up for side chats,
  which would teach it about one plugin. A side chat of a side chat keeps the
  one name. A first chat whose title can't be read gives "Side chat".
- A side chat is a relation the gateway keeps, not something the plugin or the
  window works out: `conversation.fork` takes `side`, the copy's record in the
  history says so, and a view names the first chat as `sideOf`. Any plugin can
  make or find one. An ordinary fork is unchanged.
- The person is shown their side chat only, not that it was copied (Saurav,
  2026-12-22: "don't show all those previous texts like that before … they don't
  need to know it's a fork … it's a side chat of that chat. We need to have that
  relationship"). So the view leaves the copied turns out, and no surface has to
  know to hide them. The agent is still given them. Its title says whose side
  chat it is. A person who forks a side chat gets all of it, with the first
  chat's turns, since that is a fork like any other.
- Sharing a side chat shares what its agent knows: reading its transcript
  (`conversation.readTranscript`) gives the first chat's turns, as for any fork.
- A side chat made before this rule is an ordinary fork and still shows what it
  copied.
- It asks for `chats.change.everywhere`, since forking changes what chats there are, and for
  `workspace.change`, which opening a chat needs. Both are the person's to turn off, and the
  page says which one is missing.

## Requirements

- **SIDECHAT-001**: Side chat is listed under Made by Nessa. It adds one
  command to a chat, Start side chat, which opens its page beside the chat.
  The page forks that chat, names the fork "Side chat:" and the first chat's
  title, cut to the longest title a chat may have, and the fork takes the page's place with the
  composer ready to type in. Picked from a row in a list, the list keeps the keyboard, as it does for Open Beside. The first chat gets no message and stays where it was.
  Required scenarios: ships-with-nessa, command-starts-a-side-chat,
  first-chat-unchanged, named-after-its-chat
- **SIDECHAT-003**: A side chat shows only what is said in it: none of the
  first chat's messages, in it or under its title in a list, and no line that
  says it was forked. Its agent knows what the first chat said, as many of the
  newest turns as a copy holds. Its view names the first chat as `sideOf`; an
  ordinary fork has no `sideOf` and shows what it copied.
  Before anything is said, its
  composer asks for a question, not a reply.
  Required scenarios: only-its-own-messages, names-its-chat, plain-fork-unchanged, asks-first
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
- SIDECHAT-003: `a_side_chat_names_its_source_and_shows_only_what_is_said_in_it`
  in `crates/nessa-conversation/tests/conversation/handoffs.rs` (names-its-chat,
  plain-fork-unchanged), `a_forks_copied_turns_come_with_the_page_that_reaches_the_start`
  in `crates/nessa-projection/tests/earlier_turns.rs`, and
  `verification/eval/desktop/stories/side-chat.ts` (only-its-own-messages).
- SIDECHAT-003 asks-first: `src/desktop/workspace/ui/panes/conversation.test.tsx`.
- SIDECHAT-002: `packages/nessa-client/examples/side-chat/page.test.ts`.
