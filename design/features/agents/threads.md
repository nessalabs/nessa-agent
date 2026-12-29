# Threads an agent starts, and channels

## User intent

An agent can hand work to other threads, wait for them or be woken by their
reports, follow a message back to the person who asked, and stop or close the
threads it made. A channel groups a project's chats around a coordinator. The
person stays in charge: Stop reaches everything their turn started. The
sources are [agent thread tools](../../../docs/design/agent-thread-tools.md)
(ADR 329, #330, #331) and [channels](../../../docs/design/channels.md):

- `create_thread` makes a thread and sends it its first message in one call,
  at the access asked for when that is within the calling chat's; a retry
  with the same `requestId` makes no second thread and sends nothing twice
  (agent thread tools, "Making a thread").
- `send_message` in queued or steering mode reports back when its turn ends,
  as a new turn in the sender's chat; a passive note starts no turn and is
  never reported. Waiting in one `subscribe` call for the turn it sent takes
  the reply there, and no report follows (agent thread tools, "Reports back").
- `read_turn` follows a relayed message back to the person's exact words and
  the device they sent from (agent thread tools).
- `close_thread` closes the calling thread once its turn ends, or a thread
  the caller created; any other thread is refused. A closed thread stays
  parked until a new message opens it (agent thread tools, `owner.close_created`).
- A report waits while its parent chat has a usage-limit continuation to
  send, and follows the resumed turn
  ([usage-limit continuation](../../../docs/design/usage-limit-continuation.md)).
- One chat may hold only so many reads of other threads at once; past it
  some wait and the rest are refused, and a later read is taken (agent thread
  tools, "Observation and cancellation").
- Stop in a parent chat stops the threads it owns, and theirs, at once, and
  restarts no report (#329, [parent stop](../../../docs/state/services/gateway/parent-stop.md),
  [parent stop children](../../../docs/state/services/gateway/parent-stop-children.md)).
- A channel made from the sidebar's + always has a coordinator, and the window
  offers no way to turn it off. The gateway still keeps the setting for a client
  that asks (`projects.setCoordinator`): switched off, the channel keeps the chat but opens at an
  ordinary thread; on again, it is the same coordinator chat (channels, "Its
  coordinator", #1509).
- A request names a channel, never a folder; a folder the agents may not work
  in is refused when the channel is made (channels).
- An agent reads a change in its channel's repository and writes a guide for
  it; Nessa writes nothing into the repository, and a guide for an older
  version is refused ([change review](../../../docs/design/change-review.md)).
- An agent's plan shows in the chat as a list of its steps where the agent
  set it, and as a Plan pill above the composer once that list scrolls out of
  view (nessa-agent#1662).
- The threads an agent started are listed in the chat's Subagents panel, and
  opening one shows its transcript (#330, #331; ADR 329, proposed).
- Saurav, 2026-12-14, on a reply that said "Started thread `00a1baaa`":
  "whenver the model creates or rferences a thread in the UI we should show a
  pill to that thread and ask the model to also reference the thread a
  certain way", and "we already have something like this for response" (the
  thread report line's pill). THREAD-012 and THREAD-013 rest on it: one
  pill, `ChatPill`, wherever a chat is named.

## Observations and assumptions

- **Assumption, for Saurav:** the Subagents panel lists threads in activity
  order, calls a closed one closed, and an opened transcript follows new lines
  unless the person scrolled up (THREAD-011). Only the old check says so.

- Only a turn the person started may use the thread tools; a turn a report
  starts cannot hand out more work (`owner.agent_tools`; SWARM rules cover the
  multi-thread behaviour under faults). One exception: a project's lead may
  message the project's other chats in it
  ([project messages](project-messages.md)).

## Requirements

- **THREAD-001**: An agent that hands work to a thread is woken by that thread's report, once, with the thread's outcome and final reply, shown as one line whose pill opens the thread.
  Required scenarios: report-wakes-the-sender
  Tier: pr
- **THREAD-002**: An agent that waits in one subscribe call for the turn it sent gets the reply there, and no report follows. Known gap: a turn that ended before the call has already queued its report, which still follows.
  Required scenarios: subscribe-takes-the-reply
  Tier: pr
- **THREAD-003**: A thread follows a relayed message back to the person's exact words and the device they sent from. An agent can also [send those words with its message](person-words.md).
  Required scenarios: read-turn-reaches-the-person
  Tier: merge
- **THREAD-004**: An agent closes its own thread or one it created, never another; what then happens to the closed thread is TURN-005's.
  Required scenarios: close-own-thread, close-created-thread, close-other-thread-refused
  Tier: merge
- **THREAD-005**: Reads past a chat's limit wait or are refused, and a later read is taken.
  Required scenarios: reads-past-the-limit
  Tier: merge
- **THREAD-006**: Stop in a parent chat stops its running threads and their threads, and no report starts another turn.
  Required scenarios: stop-reaches-child-and-grandchild
  Tier: pr
- **THREAD-007**: A channel made with its coordinator on opens at the coordinator chat, listed first and told its job; off, the channel opens at an ordinary thread; on again, it is the same coordinator chat.
  Required scenarios: coordinator-on-off-on, made-with-coordinator-off
  Tier: merge
- **THREAD-008**: A channel cannot be made on a folder the agents may not work in; one made on a chosen folder has its first chat answered there.
  Required scenarios: refused-folder, chosen-folder
  Tier: merge
- **THREAD-009**: An agent reads a change in its channel's repository and writes a guide the person sees on Changes; an edit makes the guide stale and clears the file's Reviewed mark, and the repository is unchanged by Nessa.
  Required scenarios: guide-written-and-read, edit-makes-the-guide-stale
  Tier: merge
- **THREAD-010**: An agent's plan shows in the chat at the end of the turn that set it, below the work still running, with each step's status and note, folded to five steps around the one that matters now; every turn keeps its own last plan, and a refused update keeps the last good one. The newest plan shows as a Plan pill centred over the composer while its card is out of view, until it is finished with the agent idle or the person starts a later turn; resting on or pressing the pill floats the plan above the composer when the card is more than half a screen away, pressing it scrolls a nearer card into view, and a pill dismissed comes back on the next visit.
  Required scenarios: plan-shows-in-chat
  Tier: merge
- **THREAD-011**: The chat's Subagents panel lists the threads its agent started in activity order, calls a closed one closed, and opens one's transcript, which follows new lines unless the person scrolled up.
  Required scenarios: subagents-listed-and-opened
  Tier: merge
- **THREAD-012**: Every agent is told, in Nessa's own instructions at launch, to name a thread in its reply by its full threadId in backticks, exactly as a Nessa tool gave it and never shortened, so the chat can show it as that thread's pill.
  Required scenarios: agent-told-to-name-threads
  Tier: pr
- **THREAD-013**: A thread an agent names is that thread's pill, which opens it: a full threadId the reply writes, in backticks or not, and the step of a call to Nessa's thread tools, from the `threadId` it was given or, for `create_thread`, the `threadId` it answered, so a thread the agent made shows even where the reply does not name it. An id the window has no chat for stays text.
  Required scenarios: started-thread-is-a-pill
  Tier: pr
- **THREAD-014**: `create_thread` makes a thread and sends it its first message, whose turn names the calling turn; a retry with the same requestId answers the same thread and turn, and another message under it is refused.
  Model rules: gateway-create-thread-first-message#FirstMessageOnce, gateway-create-thread-first-message#TruthfulAnswer, gateway-create-thread-first-message#NoMessageWithoutThread
  Required scenarios: create-sends-first-message
  Tier: pr
- **THREAD-015**: `create_thread`, `send_message` and `list_threads` answer each thread's `link`, `nessa://session/<threadId>`, and say how a reply links its own words to it, in place of the id in backticks (THREAD-012). They say it, not the launch text, because the launch text is part of how a saved agent session is recognised. A chat's address is written in one place on the server and read in one place in the window, and both are held to the same samples.
  Required scenarios: tools-hand-out-the-link
  Tier: pr
- **THREAD-016**: Words a reply links to a chat's address are drawn as those words, with the chat's agent mark before them and the chat's real title on hover, and pressing them opens that chat (beside, with Command or Control held). The address means a chat on the server the reply's chat runs on, or on the one that chat began on. This holds for the desktop window's own transcripts; elsewhere the words stay plain. An address that names no chat the window has, or no place at all, leaves plain words, and no `nessa:` address reaches the browser. A press only opens: it sends and changes nothing.
  Required scenarios: own-words-open-the-chat
  Tier: pr
- **THREAD-017**: `read_transcript` and `search_transcript` give each saved turn a `link`, `nessa://session/<threadId>/turn/<turnId>`, with `/reply` after it where the turn was answered, and say how a reply links its own words to it. Signs in a turn's id are percent-encoded, so the address holds inside a Markdown link. Copied fork text has no turn of its own and no link. A link that would push the answer past its size bound is left out, the oldest turns' first.
  Required scenarios: turns-hand-out-their-link
  Tier: pr
- **THREAD-018**: Pressing a link to one message opens its chat as THREAD-016 does, brings that message into view and marks it briefly. When it is among earlier turns not read yet, they are read until it is there, and the chat says it is looking. A turn that was sent again is the message it became, and a turn with only one half is that half. When the message can't be found the chat stays open at its latest and says so. The reader scrolling or pressing in the chat ends the search. It happens once per press: opening the chat again another way does not bring it back.
  Required scenarios: finds-the-message, goes-to-the-message, message-opens-in-window
  Tier: pr
- **THREAD-019**: A chat's menu has Copy Link, which puts the chat's address on the clipboard. The address holds no server name: it opens where the reader's window knows that chat.
  Required scenarios: copies-the-link
  Tier: pr
- **THREAD-020**: Pointing at a message in an open chat, or moving the keyboard to it, shows a copy icon: beside the person's own message, under an agent's reply that has ended. It puts the message's address on the clipboard, `nessa://session/<threadId>/turn/<turnId>`, with `/reply` for a reply, and shows for a moment that it did or could not. Pressed, that address opens the same message (THREAD-018). A message that is not a turn yet, a note and copied fork text have none. It takes no room of its own, so nothing moves when it shows.
  Required scenarios: names-the-message, copies-a-message-link, message-link-copied-in-window
  Tier: pr

## Plan

- [ ] `stories` Stories for THREAD-001 to THREAD-011.
- [x] `unit` `spec_thread_012_agent_told_to_name_threads_by_full_id` in
  `crates/nessa-server/tests/conversation/launch_configuration.rs`.
- [x] `unit` The thread a call names, in
  `src/desktop/workspace/adapters/gateway/gateway-steps.test.ts`.
- [x] `eval` Story
  `verification/eval/desktop/stories/thread-agent-told-to-name-threads.ts` on
  a local world with mock Claude, which echoes the system prompt it was given.
- [x] `unit` `spec_thread_015_tools_hand_out_the_link` in
  `crates/nessa-conversation/tests/conversation/agent_tools.rs`, and the
  shared samples `protocol/product/samples/chat-address.json`, read by
  `src/desktop/model/chat-address.test.ts`.
- [x] `unit` The linked words, in
  `src/desktop/workspace/ui/transcript/chat-pill.test.tsx`.
- [x] `eval` Story `verification/eval/turns/stories/thread-linked-by-own-words.ts`
  on a local world in Chromium and WebKit with mock Codex.
- [x] `unit` A turn's link in `crates/nessa-conversation/tests/conversation/project_view.rs`,
  and its size bound in `crates/nessa-conversation/src/mcp_servers/transcript_tools.rs`.
- [x] `unit` Finding and showing one message, in
  `src/desktop/workspace/model/message-turn.test.ts` and
  `src/desktop/workspace/ui/transcript/turn-visit.test.tsx`; Copy Link, in
  `src/desktop/workspace/ui/session-list/session-list.test.tsx`.
- [x] `unit` Copying one message's link, in
  `src/desktop/workspace/model/message-turn.test.ts` and
  `src/desktop/workspace/ui/transcript/message-link.test.tsx`.
- [x] `eval` Story `verification/eval/turns/stories/thread-message-link-copied.ts`
  on a local world in Chromium and WebKit with mock Codex.
- [x] `eval` Story `verification/eval/turns/stories/thread-message-linked.ts`
  on a local world in Chromium and WebKit with mock Codex.
- [x] `eval` Story `verification/eval/turns/stories/thread-named-as-pill.ts`
  on a local world with the Chromium window and mock Codex.
- [x] `eval` Story `verification/eval/turns/stories/thread-create-sends-first-message.ts`
  (THREAD-014) on a local world with mock Codex.
- [ ] `delete` The old steps delegate, await, watch, close, provenance, parent-stop, coordinator, channel, changes and agentPlan and the checks parent-stop and subagents, with their receipts.
