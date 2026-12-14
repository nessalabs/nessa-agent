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
- One chat may hold only so many reads of other threads at once; past it
  some wait and the rest are refused, and a later read is taken (agent thread
  tools, "Observation and cancellation").
- Stop in a parent chat stops the threads it owns, and theirs, at once, and
  restarts no report (#329, [parent stop](../../../docs/state/services/gateway/parent-stop.md),
  [parent stop children](../../../docs/state/services/gateway/parent-stop-children.md)).
- A channel made from the sidebar's + has a coordinator unless the person
  turns it off; switched off, the channel keeps the chat but opens at an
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

## Observations and assumptions

- **Assumption, for Saurav:** the Subagents panel lists threads in activity
  order, calls a closed one closed, and an opened transcript follows new lines
  unless the person scrolled up (THREAD-011). Only the old check says so.

- Only a turn the person started may use the thread tools; a turn a report
  starts cannot hand out more work (`owner.agent_tools`; SWARM rules cover the
  multi-thread behaviour under faults).

## Requirements

- **THREAD-001**: An agent that hands work to a thread is woken by that thread's report, once, with the thread's outcome and final reply, shown as one line whose pill opens the thread.
  Required scenarios: report-wakes-the-sender
  Tier: pr
- **THREAD-002**: An agent that waits in one subscribe call for the turn it sent gets the reply there, and no report follows.
  Required scenarios: subscribe-takes-the-reply
  Tier: pr
- **THREAD-003**: A thread follows a relayed message back to the person's exact words and the device they sent from.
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
- **THREAD-007**: A channel made with its coordinator on opens at the coordinator chat, listed first and told its job; off, the channel opens at an ordinary thread; on again, it is the same coordinator chat. The built-in Conversations channel's coordinator behaves the same.
  Required scenarios: coordinator-on-off-on, made-with-coordinator-off, conversations-channel-coordinator
  Tier: merge
- **THREAD-008**: A channel cannot be made on a folder the agents may not work in; one made on a chosen folder has its first chat answered there.
  Required scenarios: refused-folder, chosen-folder
  Tier: merge
- **THREAD-009**: An agent reads a change in its channel's repository and writes a guide the person sees on Changes; an edit makes the guide stale and clears the file's Reviewed mark, and the repository is unchanged by Nessa.
  Required scenarios: guide-written-and-read, edit-makes-the-guide-stale
  Tier: merge
- **THREAD-010**: An agent's plan shows in the chat with each step's status and note, folded to five steps around the one that matters now, keeps the last good plan when an update is refused, shows as a Plan pill centred over the composer only while that list is out of view, brings the list back when the pill is pressed, and a pill dismissed comes back on the next visit.
  Required scenarios: plan-shows-in-chat
  Tier: merge
- **THREAD-011**: The chat's Subagents panel lists the threads its agent started in activity order, calls a closed one closed, and opens one's transcript, which follows new lines unless the person scrolled up.
  Required scenarios: subagents-listed-and-opened
  Tier: merge
- **THREAD-012**: `create_thread` makes a thread and sends it its first message, whose turn names the calling turn; a retry with the same requestId answers the same thread and turn, and another message under it is refused.
  Model rules: gateway-create-thread-first-message#FirstMessageOnce, gateway-create-thread-first-message#TruthfulAnswer, gateway-create-thread-first-message#NoMessageWithoutThread
  Required scenarios: create-sends-first-message
  Tier: pr

## Plan

- [ ] `stories` Stories for THREAD-001 to THREAD-012.
- [ ] `delete` The old steps delegate, await, watch, close, provenance, parent-stop, coordinator, channel, changes and agentPlan and the checks parent-stop and subagents, with their receipts.
