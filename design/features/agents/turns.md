# Turns on every agent

## User intent

A person sends a message and the agent answers it, once, in the chat they
sent it from. When something goes wrong the chat says so and the next message
still works. The sources:

- A message is answered and shown once. A send offered again with the same
  request id, because the window lost the answer, finds the same turn; the
  same words typed again are a new message
  ([session and stream contracts](../../../docs/design/session-and-stream-contracts.md):
  a mutation's `requestId`; "Checking or retrying with its original
  `requestId` finds the same turn").
- A refused or failed message is one logical message (#914): Send again
  sends that message, the older one when there are several, with any image it
  carried put back and held until it has uploaded again
  ([recover a refused or unconfirmed send](../../../docs/state/services/desktop/chat/recover-a-refused-or-unconfirmed-send.md)).
- A turn that fails for a passing reason is tried again by the gateway, up to
  three more times, and the chat shows the person's message once with one line
  above it saying where the retries stand, and at most one failure
  ([retry row](../../../docs/state/services/sdk/retry-row.md)).
- Stop ends the turn and the chat says it was stopped. A Stop saved just
  before the gateway went down is finished after it starts again, and no other
  turn starts in its place
  ([ADR 1034](../../../docs/adr/done/1034-finish-a-captured-stop-after-restart.md),
  [stop recovery](../../../docs/state/services/sdk/stop-recovery.md)).
- A gateway that crashes or restarts mid-turn picks the turn up again, or
  finishes it once, and the window follows
  ([durable sessions and resume](../../../docs/design/durable-sessions-resume.md)).
  The same holds when an app update moves the gateway's files and changes the
  agent's environment between two runs (#1071).
- An agent idle for a while, with nobody looking at its chat, is stopped to
  save memory; the chat keeps everything, and the next message starts the
  agent again on its own session. Outside a cloud workspace, a chat someone is
  looking at is never parked; an agent that cannot resume its session is never
  parked; a thread its agent closed is parked once its turn ends
  ([parking idle agents](../../../docs/design/agent-parking.md)).
- A streamed reply is drawn as it arrives and is whole when read again,
  however long it is or however many pieces it came in
  ([streaming message commit](../../../docs/design/streaming-message-commit.md)).
- A command started in a turn can outlive that turn and still settles the row
  that started it, and its outcome comes back to the chat once
  ([background tasks](../../../docs/state/services/gateway/background-tasks.md)).
- A review the agent withdraws ends its turn, and the next message is taken at
  once, not refused as closed
  ([cleanup proof](../../../docs/state/services/sdk/cleanup-proof.md), #1720).
- A client signed in as the owner connects to the gateway over the product
  profile and is answered `gateway.getHealth` ready, and does so again after the
  gateway restarts
  ([local-auth gateway review](../../../docs/reviews/local-auth-gateway.md):
  "authenticated product connection and health request"; the restart half is
  an assumption, below).

## Observations and assumptions

- Assumption, for Saurav: TURN-013's owner client is answered ready again
  after the gateway restarts. No document states it; the deleted
  smoke-connect check never restarted.
- Checked against mock-agents playing each agent's wire (ACP for Claude,
  Codex, OpenCode and Kiro; the native Codex app-server and Claude stream-json
  under the real adapters). The pinned Claude CLI also runs wherever
  `pnpm eval:prepare` installed it (`agent.realCli`), against a scripted model,
  so no check signs in or spends a plan.
- Durations that a person would wait (idle parking, retry backoff) are set
  short in the world's configuration until the sim clock can warp the gateway;
  the outcome a person sees does not depend on the length.
- The gateway's own records order a chat's events by its sequence numbers;
  checks never order by timestamps.

## Requirements

- **TURN-001**: A message sent in a chat is answered in that chat and shown once, on every agent.
  Required scenarios: plain-reply, first-message-from-a-new-session, first-reply-then-cold-reopen
  Tier: pr
- **TURN-002**: A turn that fails says it failed once, and the next message in the same chat is answered.
  Required scenarios: failed-then-next-answered
  Tier: pr
- **TURN-003**: Stop ends the running turn: the chat says it was stopped, nothing of it runs afterwards, and the next message is answered.
  Required scenarios: stop-running-turn, stop-saved-before-a-restart-stays-stopped
  Tier: pr
- **TURN-004**: A gateway that crashes, shuts down or starts on moved files mid-turn finishes that turn once after it starts again, the agent's resume notice is never shown as the person's message, and the next message is answered.
  Required scenarios: crash-mid-turn, shutdown-mid-turn, restart-with-a-changed-agent-environment
  Tier: merge
- **TURN-020**: How a turn ended is several saves, and the gateway can die after any of them. A turn the agent finished is shown finished and never runs again; a turn a shutdown or a passing failure cut goes on; and either way the turn gets an ending. State page [stop-recovery](../../../docs/state/services/sdk/stop-recovery.md) (model `StopRecovery.tla`).
  Required scenarios: killed-after-the-agent-finished, killed-after-a-cut-turns-result
  Tier: merge
- **TURN-005**: Outside a cloud workspace, an idle chat nobody looks at has its agent stopped, keeps everything it holds, and its next message is answered on the agent's own session; a chat a window shows is never parked; a thread its agent closed is parked once its turn ends and opens again on the next message.
  Required scenarios: parked-then-answered, shown-chat-not-parked, closed-thread-parked-then-answered
  Tier: merge
- **TURN-006**: A turn that fails for a passing reason is tried again and shown as one message with one retry line that lists each reason once; once every try is spent it stays failed, in the window and in the gateway's view.
  Required scenarios: retried-once-shown-once, spent-retries-stay-failed
  Tier: pr
- **TURN-007**: A send offered again with its request id after its turn settled answers that turn and starts no second one.
  Required scenarios: resend-after-settle
  Tier: pr
- **TURN-008**: A streamed reply is drawn while it arrives and is whole when read again, however many pieces it came in and however long the chat; a long chat opened again pages older turns in above without moving what the person reads.
  Required scenarios: reply-whole-live-and-reread, long-chat-pages-in-in-place
  Tier: merge
- **TURN-009**: A command that outlives the turn that started it settles that turn's tool row with its outcome, and brings the outcome back to the chat once.
  Required scenarios: background-command-settles-its-row
  Tier: merge
- **TURN-010**: A review withdrawn while the agent waits on it ends the turn, and the next messages are taken at once and answered.
  Required scenarios: withdrawn-review-then-next
  Tier: pr
- **TURN-011** [property]: Under gateway restarts, agent crashes, Stops, retries, parking and jitter, at rest no chat is left at work and no message is left without an ending; the endings themselves are MIDTURN-003's and the output rule MIDTURN-004's, which the same model run credits.
  Required scenarios: no-chat-left-at-work
  Tier: nightly
- **TURN-012**: Send again on a refused or failed message sends that message, the older one when there are several, with any image it carried put back and held until it has uploaded again.
  Required scenarios: send-again-sends-that-message, send-again-waits-for-its-image
  Tier: merge
- **TURN-013**: A client signed in as the owner connects to the gateway and is answered ready, before and after the gateway restarts.
  Required scenarios: owner-client-connects
  Tier: pr
- **TURN-014**: Subagent tool calls arriving mid-reply are attributed to their parent step and never split the main agent's reply into separate paragraphs in Detailed or Compact view.
  Required scenarios: subagent-tool-calls-do-not-split-reply
  Tier: pr
- **TURN-015**: A Codex turn that fails ends as a failed turn, read as a sign-in or a usage limit where Codex says so, and Codex's error text is never shown as the agent's reply.
  Required scenarios: a-codex-failure-is-a-failed-turn-not-a-reply
  Tier: pr
- **TURN-016**: While the gateway is killed and started again, messages a person sends in several chats stay whole: each one is in its own chat once, in the window and in the gateway, sent again by the person when the window says it was not sent; and a file a turn published is beside its reply and once in the Library.
  Required scenarios: several-chats-through-kills
  Tier: nightly
- **TURN-017**: While the window can't yet say which agent runs a chat, as just after a restart, or a change of its model is on its way, Send is off and says the chat isn't connected yet, in the chat and in the Agents overview. The words stay in their box, and Send comes back by itself.
  Required scenarios: send-waits-for-the-agent
  Tier: pr
- **TURN-018**: A message the agent was never given, and that a newer one or a usage limit left behind, reads "Not sent" under it. When it was words alone, Send again sends it.
  Required scenarios: not-sent-can-be-sent-again
  Tier: pr
- **TURN-019**: The menu-bar panel says "Not sent" under a message as the desktop window does (TURN-018), in place of "Cancelled", and Send again sends its words beside whatever is in the composer.
  Required scenarios: panel-knows-what-to-send-again, panel-says-not-sent, panel-sends-again, only-a-persons-own-words, a-nudge-is-not-sent-again
  Tier: pr
- **TURN-021**: A message may hold 48 KiB of text (49,152 UTF-8 bytes), typed, pasted, sent by an app or by an agent. It is refused only past that, or past 57,344 bytes once its text and what it carries (the person's words and their turn ids, a quoted artifact passage, file paths and names, 192 bytes for each image, uploaded file, passed-on message or pressed button) are written as JSON, which is the most a view of a chat can show whole. A message that is taken reaches the agent whole and is shown whole after its turn and after a restart, and while it waits as long as all that waits fits one view (60,000 bytes); past that the ones that run first leave the queue shown, the view says it is cut, and each is still answered whole. An app's message that is reviewed first stops at what a review holds, 16,000 bytes. A fork or a change of agent carries at most the first 8 KiB of each message. A message past the limit stays in the composer (SENDFAIL-003). What Nessa itself tells an agent (a thread's report, a background task's outcome, a project notice, an issue's brief) still stops at 8 KiB.
  Required scenarios: longest-message-arrives-whole
  Tier: pr

## Plan

- [x] `delete` The check smoke-connect, replaced by TURN-013|owner-client-connects.
- [ ] `records` Turn record readers in `verification/eval/turns/records/`.
- [ ] `stories` Stories for TURN-001 to TURN-010, TURN-012 and TURN-013 on the mock agents.
- [ ] `model-run` The turn model run (send, steer, stop, answer, change model, restart) for TURN-011, replacing conversation chaos.
- [ ] `delete` The old steps reply, fail, stop, restart, drift, park, fresh, providerConversation, settledResubmit, retryRow, retrySpent, stream, long, background and withdraw, the checks smoke-conversation, scripted-scenarios, turn-outcomes and refused-messages, and conversation chaos, with their receipts.
