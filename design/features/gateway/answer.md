# Get an agent's answer

## User intent

Saurav, 2026-12-25, on the gaps of the SDK: "find out what are the good primitives
to build and compose on", and "it's not about the page page is just the ui it's about
the primitives that client and server has".

A program sends an agent a message and wants what it answered. It gets that with one
call, however long the agent takes and whatever breaks off in between.

Part of [#2865](https://github.com/nessalabs/nessa-agent/issues/2865).

## Observations and assumptions

- A program had to follow the chat's view or its events and work out by itself when a
  message was done. The view is cut to a size. A turn that ends isn't always the end:
  after a restart the gateway takes it up again, and after a usage limit it may send a
  continuation, which is a turn with another id.
- The gateway already decided this for agents that wait for each other's threads, and
  for workflows, from the saved history. It did not look at continuations.
- A chat's model and agent, a waiting message and the chat list were open to the
  person's own apps and to no plugin's key.

## Decisions

- **One new thing on the server: a turn can be followed.** `turns.followView` tells how one
  message stands, at once (also while the agent still starts) and whenever that changes: `working`, `waiting_for_person` or
  `ended`. `ended` comes with the outcome and the whole final text. It is one more
  [followed thing](following.md), so lost connections, access and its end are not new.
  Rejected: a call that stays open until the answer is there, which holds a place in the
  queue and is lost with the connection; a call that asks once, which every caller would
  put in a loop.
- **`sessions.answer` in the client is only that follow, read to its end.** It sends
  nothing. `sessions.send` does, and its caller names the turn, so a program can ask for
  the answer again at any later time.
- **The gateway decides when a message is finished, in one place**
  ([the model](../../../docs/state/services/gateway/turn-end.md)). The part that reads
  the saved history is the one agents and workflows wait with. What is added is the
  continuation. Agents and workflows still wait for the turn alone: they stop their work
  by its turn, and a continuation would run on after their stop.
- **The outcome keeps the words the history has**: `completed`, `output_limit`,
  `request_limit`, `refused`, `cancelled`, `failed`. An answer that was cut short by a
  limit is not called complete.
- **The text comes in as many changes as it needs** to fit the frames, each a part. The
  client joins them.
- **The four leftover methods get a right and nothing else**: `sessions.setModel`,
  `sessions.setAgent` and `turns.remove` with `sessions.change`, `sessions.followList`
  with `sessions.read`. Each reaches the chats that right reaches. The policy had to
  learn it too: `conversation.choose_runtime` was the owner's alone. A team chat still
  runs on what its profile names, whoever asks. And following the list had to read
  where `sessions.list` reads: a program's chats belong to the person, or to a team they
  were given to, so its own catalogue is empty. It reads those catalogues in part: the
  store gives only the rows of chats made for the program, removals too.
- **Waiting for an answer is not looking at a chat.** An idle agent whose chat somebody
  has open is kept running. One whose answer is only waited for, say for hours until a
  usage limit ends, is parked as usual.
- **`turns.remove` takes back any message that still waits**, as `turns.stop` already
  stops any turn. Rejected: only the caller's own messages, since the same right stops
  the others anyway.

## Rules

- **ANSWER-001**: `turns.followView` tells at once how a message stands, and again when that changes: working, waiting for a person, or ended with its outcome and text. A message that ended long ago is told as ended at once. One that the chat doesn't have ends the follow with `turn_not_found`.
  Required scenarios: a-turn-is-followed-to-its-end, an-ended-turn-is-told-at-once, no-such-turn
  Tier: pr
- **ANSWER-002**: Ended is told only when nothing of the message goes on: not while a restart left it owed, and not while a continuation after a usage limit is to be planned, waits, is being sent or runs. The answer is then the last turn's, whose id is told.
  Required scenarios: a-continued-turn-ends-with-its-continuation, a-continuation-that-never-comes-ends-it, a-limit-that-is-not-planned-yet-is-no-end
  Model rules: gateway-turn-end#EndedForGood, gateway-turn-end#Tells
  Tier: pr
- **ANSWER-003**: The text is what the agent said after its last tool call, whole, from the saved history, however long it is.
  Required scenarios: a-long-answer-comes-whole
  Tier: pr
- **ANSWER-004**: `sessions.answer` gives the outcome, the text and the turn, sends nothing, and goes on over lost connections. A signal ends the wait and leaves the turn running. Waiting for a person is told while it waits. The wait keeps no idle agent running.
  Required scenarios: waiting-keeps-no-agent-running, the-client-waits-for-the-answer, the-client-tells-who-is-waited-for, the-client-stops-waiting
  Tier: pr
- **ANSWER-005**: A turn is followed only by who may read its chat. When that is taken away the follow ends.
  Required scenarios: only-a-chat-it-may-read
  Tier: pr
- **ANSWER-006**: With `sessions.change` a program changes its chats' model and agent and takes back a message that still waits, and with `sessions.read` it follows the list of its chats. Of other chats only with the everywhere rights. It never hears of another chat, not even that one was deleted.
  Required scenarios: a-program-changes-how-its-chat-runs, a-program-follows-its-chats, a-program-gets-an-answer
  Tier: pr

## Checks

- ANSWER-001 to 003: `spec_answer_<number>_…` in
  `crates/nessa-conversation/tests/conversation/resumption/turn_standing.rs`, over the real service.
- ANSWER-006: `spec_answer_006_…` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs` and, over the real store,
  `crates/nessa-conversation-stores/tests/conversation/store.rs`.
- ANSWER-001, 003, 005 and 006 over a real socket:
  `crates/nessa-gateway/tests/product/socket/installed_apps/answers.rs`.
- ANSWER-004: `packages/nessa-client/src/application/answer.test.ts`, and for the agent
  `crates/nessa-conversation/tests/conversation/parking.rs`.
- `pnpm eval --only ANSWER-006` runs a plain program over the client on a real server.

## Cost

While the message runs in an open chat, one look at what the agent still has to do.
Otherwise one read of the chat's saved history for each time the chat changed, at most
four a second, until the end was told; O(the chat's history) each.
