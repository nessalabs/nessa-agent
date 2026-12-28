# Side chat

## User intent

A person can ask something on the side of a chat without adding to it (Saurav,
2026-12-21: "can we make an option to lets say start a sidechat?"). A side chat
belongs to the one chat it was started from and is gone when it is closed
(Saurav, 2026-12-28: "just remove the side chat plugin altogether … let's
support that natively, so that side chat is just like limited to that particular
chat and just like goes away after I close that. It's like a temporary chat that
forks.").

## Decisions

- A side chat is a fork whose record says which chat it is of. That fact is
  kept by the gateway, made once with the chat and never changed. Everything
  else follows from it: no list names the side chat, its chat's view does
  (`sideSession`), and it ends with its chat. Rejected: a side chat only the window
  remembers, which two windows would disagree about and a restart would turn
  into an ordinary chat; and marking an ordinary chat hidden, which says nothing
  about whose it is.
- A chat has one side chat for each person. Rejected: several, which need a list
  of their own, and then they are chats again. A side chat has no side chat.
- It is shown inside its chat's pane, beside the messages, or under them where
  the pane is narrow. It isn't a pane or a tab, since it can't be anywhere its
  chat isn't. It is Nessa's chat with everything a chat has.
- Closing it deletes it, at once and without asking: it was made to be thrown
  away, and its close button says what it closes. It is an ordinary delete, so it
  stops what runs, erases the messages and leaves the same record.
- Only closing ends it, or its chat being archived or deleted. Closing the
  chat's pane, going to another chat or quitting Nessa leaves it with its chat,
  where it is again when the chat is opened. Rejected: ending it with the
  window, which would lose an answer the person was waiting for.
- The person is shown only what is said in it, not that it was copied (Saurav,
  2026-12-22: "don't show all those previous texts like that before … they don't
  need to know it's a fork … it's a side chat of that chat"). The agent is still
  given what the first chat said.
- A side chat was a plugin before this. Those chats were ordinary chats in the
  list and stay so: they have no record of whose they are, and nothing deletes
  them. Nessa no longer ships the plugin. A copy a person installed stays until
  they remove it, since removing a plugin deletes the chats it made.
- A chat that moves to another machine leaves its side chat where it was. It is
  deleted with the chat like any other.

## Requirements

- **SIDECHAT-001**: Start side chat, in a chat's menu, opens a side chat inside that chat's pane with the composer ready to type in. The first chat gets no message and stays as it was. Its view names the side chat, to the person who started it, until it is closed; closing it deletes it. One chat has one side chat per person: picked again, the menu goes to it, and a second start is refused. A close that is refused keeps it, says so and can be asked again. Anything that opens a side chat by its id opens its chat.
  Required scenarios: opens-inside-its-chat, first-chat-unchanged, one-at-a-time, close-deletes, close-refused, opens-its-chat
- **SIDECHAT-002**: No list, search or Needs you names a side chat.
  Required scenarios: not-listed
- **SIDECHAT-003**: A side chat shows only what is said in it: none of the first chat's messages, and no line that says it was forked. Its agent knows what the first chat said, as many of the newest turns as a copy holds. Its view names the first chat as `sideOf`; an ordinary fork has no `sideOf` and shows what it copied. Before anything is said, its composer asks for a question, not a reply.
  Required scenarios: only-its-own-messages, names-its-chat, plain-fork-unchanged, asks-first
- **SIDECHAT-004**: A side chat is deleted when its chat is archived or deleted. A deletion that stops part way finishes at the next start, side chat included. Nessa started on data from before side chats keeps every chat, and none becomes a side chat.
  Required scenarios: goes-with-its-chat, older-data-kept

## Orderings

| Order | What happens | Test |
| --- | --- | --- |
| Started twice at once, or from two windows | The chat's creation gate lets one in; the other is refused | `spec_sidechat_001_a_chat_names_its_one_side_chat_until_it_is_closed` |
| The answer to a start is lost and the same start is asked again | The side chat it made | the same test |
| Started, then a view of the chat from before it arrives | It stays | gateway-source.test.ts, "stays when a view from before it started arrives late" |
| Closed in one window while open in another | The chat's view stops naming it and the other window lets it go | gateway-source.test.ts, "comes and goes with what its chat's view says" |
| Its chat is deleted while it is open | It is deleted too, before the chat's deletion counts as finished | `spec_sidechat_004_a_side_chat_goes_with_its_chat` |

## Verification

- SIDECHAT-001: `spec_sidechat_001_*` in
  `crates/nessa-conversation/tests/conversation/handoffs.rs`,
  `src/desktop/workspace/adapters/store/side-chat-commands.test.ts`,
  `src/desktop/workspace/ui/panes/side-chat.test.tsx`,
  `src/desktop/workspace/adapters/gateway/gateway-source.test.ts` and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-002: `spec_sidechat_002_*` in
  `crates/nessa-conversation-stores/tests/conversation/store.rs`,
  `src/desktop/workspace/adapters/store/side-chat-commands.test.ts` and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-003: `a_side_chat_names_its_source_and_shows_only_what_is_said_in_it`
  in `crates/nessa-conversation/tests/conversation/handoffs.rs`,
  `a_forks_copied_turns_come_with_the_page_that_reaches_the_start` in
  `crates/nessa-projection/tests/earlier_turns.rs`,
  `src/desktop/workspace/ui/panes/conversation.test.tsx` (asks-first) and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-004: `spec_sidechat_004_*` in
  `crates/nessa-conversation/tests/conversation/handoffs.rs` and
  `crates/nessa-conversation-stores/tests/conversation/store_reset.rs`.
