# Feature: An agent passes on the person's exact words

## User intent

Saurav, 2026-12-25, asked for a better lead, with tools that are general ones
made of primitives. When a lead hands work to another chat, it retells what the
person asked, so details get lost, and the other agent cannot tell the person's
words from the lead's reading of them
([issue 2931](https://github.com/nessalabs/nessa-agent/issues/2931)).

## Observations and assumptions

- A lead's job already told it to quote the person exactly. Only the agent's
  care held that, and the receiver had no way to see it.
- `read_turn` follows a message back to the person's words
  ([THREAD-003](threads.md)). The receiver has to think of calling it, and it
  reaches only the message that started the sender's turn.
- The words are copied, not linked: a message a person sent never changes, and
  the receiver keeps what it was given when the first chat is deleted.
- They go with the message, not as a note in the chat: a note waits for the next
  turn a person starts, and an agent's message is not one.
- One copied message is at most as long as a message may be, 48 KiB, and is never
  cut, since the receiver is told it is exact.
- **Left out:** the files and images of the person's message. The words go
  without them, and the tool says so to the agent.
- **Left out:** threads on another machine. A message goes there as one text, so
  the words would no longer stand apart from the sender's.
- **Left out:** the person's messages in other chats. A lead gets those with
  step 3 of its plan.
- **Left out:** the words in the short history a chat is given after a fork, a
  switch of agent or a fresh session. The agent reads them with
  `read_transcript`, as it does a message's files.

## Requirements

- **WORDS-001**: `send_message` and `create_thread` take `attach`, one to four turns of the calling chat, or `current` for the turn that is running. Nessa copies what the person wrote in each and sends it in the order given, in one message with the agent's own.
  Required scenarios: lead-passes-on-exact-words
  Tier: pr
- **WORDS-002**: Only text that the person the turn runs for wrote in that chat is copied. Nessa decides who wrote a turn as `read_turn` does ([THREAD-003](threads.md)). A turn started by an agent, a plugin, an app, an outside event, a workflow, an automatic answer, Nessa or someone the chat is shared with, a turn of another chat, one without text and one named twice are refused with the turn named, and then no thread is made and nothing is sent. Together the copied messages hold at most 48 KiB; past that the call is refused with the turn that no longer fits.
- **WORDS-003**: The receiving agent is given the words apart from the sender's message, marked as the person's and copied by Nessa, each with its turn. Nothing in either can pass for the other. Only an agent's message can carry them: a saved one of anyone else that does is corrupt.
- **WORDS-004**: The words are saved with the message. The chat shows them above it as quotes, and `read_transcript` and `search_transcript` read them.
- **WORDS-005**: A retry under one `requestId` is the same message only with the same words. A passive note takes none, and neither does a thread on another machine: the call is refused before anything is made or sent.
- **WORDS-006**: A turn that carries words and is run again after a restart or a failure carries the same words. A turn of the person's that was run again gives the words of the message they sent.

## Plan

- [x] `unit` WORDS-001, WORDS-002, WORDS-004 and WORDS-005:
  `crates/nessa-agent-tools/tests/conversation/person_words.rs`.
- [x] `unit` WORDS-003: what the agent is given, in
  `crates/nessa-acp/tests/acp/executions/prompt_content.rs`; the saved form, in
  `crates/nessa-session-records/src/snapshot/records.rs`.
- [x] `unit` WORDS-004: the quotes, in
  `src/desktop/workspace/ui/transcript/transcript.test.tsx`.
- [x] `eval` Story `verification/eval/turns/stories/words-lead-passes-on-exact-words.ts`
  on a local world with mock Claude and mock Codex.
- No model: the words are read and sent inside one call, whose order with a
  retry is
  [the first message's](../../../docs/state/services/gateway/create-thread-first-message.md).
