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
  they remove it, since removing a plugin deletes the chats it made. Until then
  what it starts is an ordinary chat too: only a person's own side chat belongs
  to its chat.
- A chat that moves to another machine leaves its side chat where it was. It is
  deleted with the chat like any other.

## Requirements

- **SIDECHAT-001**: Start side chat, in a chat's menu, opens a side chat inside that chat's pane with the composer ready to type in; started from the chat's row in the list, the list keeps the keyboard. The first chat gets no message and stays as it was. Its view names the side chat, to the person who started it, until it is closed; closing it deletes it. One chat has one side chat per person: picked again, the menu goes to it, and a second start is refused. A close that is refused keeps it, says so and can be asked again. A start that failed halfway is not named, and the next start replaces it. An archived chat starts none. Anything that opens a side chat by its id opens its chat. While its chat is shown so is the side chat, and everything a person does in a chat works in it: approving, answering, stopping, continuing after a usage limit. What is opened from it opens in its chat's panel, a link to one of its messages finds it, and its agent is told it is on screen where its chat is.
  Required scenarios: opens-inside-its-chat, first-chat-unchanged, one-at-a-time, failed-start-replaced, close-deletes, close-refused, opens-its-chat, works-inside
- **SIDECHAT-002**: No list, search or Needs you names a side chat, and neither a voice call's waiting decisions nor the decision helper's view of a project does. What its agent asks the person, a decision, a question or more access, shows in the side chat and is answered there; its own view carries the ask (`sideAsk`), since no list row does. A call can be held in one. A fork an app asks for as a side chat is an ordinary chat, which lists name.
  Required scenarios: not-listed, not-told, asks-inside, an-apps-is-ordinary
- **SIDECHAT-003**: A side chat shows only what is said in it: none of the first chat's messages, and no line that says it was forked. Its agent knows what the first chat said, as many of the newest turns as a copy holds. Its view names the first chat as `sideOf`; an ordinary fork has no `sideOf` and shows what it copied. Before anything is said, its composer asks for a question, not a reply.
  Required scenarios: only-its-own-messages, names-its-chat, plain-fork-unchanged, asks-first
- **SIDECHAT-004**: A side chat is deleted when its chat is archived or deleted, whoever does that. If it can't be, the archive is refused and can be asked again. A deletion that stops part way finishes at the next start, side chat included. Nessa started on data from before side chats keeps every chat, and none becomes a side chat.
  Required scenarios: goes-with-its-chat, archive-refused, someone-elses, cut-short, older-data-kept

## Orderings

| Order | What happens | Test |
| --- | --- | --- |
| Started twice at once, or from two windows | The chat's creation gate lets one in; the other is refused | `spec_sidechat_001_a_chat_names_its_one_side_chat_until_it_is_closed` |
| The answer to a start is lost and the same start is asked again | The side chat it made | the same test |
| Started, then a view of the chat from before it arrives | It stays | gateway-source.test.ts, "stays when a view from before it started arrives late" |
| Closed in one window while open in another | The chat's view stops naming it and the other window lets it go | gateway-source.test.ts, "comes and goes with what its chat's view says" |
| The agent fails to open, or Nessa stops, after a start is recorded | It is not named; the next start deletes it and makes another | `spec_sidechat_001_a_start_that_failed_halfway_is_replaced_by_the_next` |
| A second start while the first one's agent is still opening | The second is refused and the first goes on | `spec_sidechat_001_a_start_whose_agent_is_still_opening_is_not_replaced` |
| A backup asks for a pause while a chat with a side chat is archived or deleted, or a failed start is replaced | The side chat is closed under the admission its chat's request already holds, then the backup gets its pause | `spec_sidechat_004_closing_a_side_chat_does_not_wait_for_a_backup_that_waits_for_it` |
| Its agent asks, or the ask is answered, while the side chat is open | Its view is told again, and the question comes or goes | `spec_sidechat_002_what_a_side_chats_agent_asks_is_told_by_its_own_view` and gateway-source.test.ts, "what its agent asks comes with its own view and goes when answered" |
| Its chat is archived while it starts | The chat's creation gate orders them: archived first, the start is refused; started first, the archive deletes it | `spec_sidechat_004_archiving_while_a_side_chat_starts_leaves_none_open` |
| Archiving can't record the side chat's deletion | The chat is not archived, and archiving again finishes it | `spec_sidechat_004_an_archive_that_cannot_close_the_side_chat_is_refused_and_can_be_retried` |
| Its chat is deleted while it is open | The side chat's own deletion is recorded and retried like any other; the chat's deletion isn't finished until it is recorded | `spec_sidechat_004_a_side_chat_goes_with_its_chat` |
| Nessa stops after the chat's deletion is recorded and before the side chat's | The next start finishes both | `spec_sidechat_004_a_deletion_cut_short_before_the_side_chat_is_finished_later` |
| Its chat went to a group, and another member deletes it | It is deleted too, by that member | `spec_sidechat_004_a_side_chat_of_someone_else_goes_with_its_chat` |

## Verification

- SIDECHAT-001: `spec_sidechat_001_*` in
  `crates/nessa-conversation/tests/conversation/handoffs.rs`,
  `src/desktop/workspace/adapters/store/side-chat-commands.test.ts`,
  `src/desktop/workspace/ui/panes/side-chat.test.tsx`,
  `src/desktop/issues/adapters/store/app-tabs-commands.test.ts`,
  `read_window_says_each_pane_in_words_and_where_the_caller_is` in
  `crates/nessa-agent-tools/src/conversation_tools.rs`,
  `src/desktop/workspace/adapters/gateway/gateway-source.test.ts` and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-002: `spec_sidechat_002_*` in
  `crates/nessa-conversation/tests/conversation/handoffs.rs`,
  `crates/nessa-conversation/tests/conversation/decision_helper.rs`,
  `crates/nessa-conversation-stores/tests/conversation/store.rs`,
  `crates/nessa-gateway/tests/conversation/wire_model_changes.rs` (an access
  request reaches the client),
  `src/desktop/workspace/adapters/store/side-chat-commands.test.ts`,
  `src/desktop/workspace/adapters/gateway/gateway-source.test.ts`,
  `src/desktop/workspace/ui/decisions/decisions-view.test.tsx` and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-003: `a_side_chat_names_its_source_and_shows_only_what_is_said_in_it`
  in `crates/nessa-conversation/tests/conversation/handoffs.rs`,
  `a_forks_copied_turns_come_with_the_page_that_reaches_the_start` in
  `crates/nessa-projection/tests/earlier_turns.rs`,
  `src/desktop/workspace/ui/panes/conversation.test.tsx` (asks-first) and
  `verification/eval/desktop/stories/side-chat.ts`.
- SIDECHAT-004: `spec_sidechat_004_*` in
  `crates/nessa-conversation/tests/conversation/handoffs.rs` and
  `crates/nessa-conversation-stores/tests/conversation/schema_upgrades.rs`.
