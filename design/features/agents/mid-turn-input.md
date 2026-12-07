# Messages sent into a running turn, and Stop, on every agent

## User intent

A person types while an agent works. The message reaches the agent in the
turn that is running, whichever agent it is, and gets an answer. When the
person presses Stop, the turn and everything they sent into it end, and none
of it shows up later in another reply. Saurav chose this on 2026-12-07: a
message typed mid-turn joins the running turn on every agent, rather than
waiting for the turn to end.

The adapters do not give this on their own. Sent as a second prompt, a Codex
message is folded into the running turn and the first prompt is never
answered. A Claude steer sent while the agent waits on a permission can still
run after Stop. A Codex steer that finds no running turn starts a turn of its
own that no prompt answer ever ends. The statechart and model are
[sdk-mid-turn-input](../../../docs/state/services/sdk/mid-turn-input.md) and
[its Codex page](../../../docs/state/services/sdk/mid-turn-input-codex.md).

## Observations and assumptions

- Seen on real runs on 2026-12-07 with the pinned claude-agent-acp 0.76.0 and
  codex-acp 1.12.0 (codex 0.154.0), and with the mock agents under the real
  adapters. Both adapters advertise `_meta.steering.supported` and answer
  `_session/steering`.
- claude-agent-acp honours `_meta.steering.idleBehavior: "promptRequired"`;
  codex-acp ignores it and answers `startedNewTurn`.
- The adapter writes replies, prompt answers, its own requests and updates on
  one ordered pipe. A permission or question read before a steer's reply was
  open when the adapter took the steer, or could have been.
- Restarting the adapter process drops everything it had not yet written and
  ends anything it was running. The session reopens from its saved history.
- These hold for the pinned versions. A pin change re-runs the agent goldens
  and the mid-turn stress steps before it merges.

## Requirements

- **MIDTURN-001** [model]: Nessa sends a prompt only when no turn is open and no steer waits for its reply, so an agent never holds two prompts.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input-codex#NoFold
  Required scenarios: a-message-typed-mid-turn-is-not-sent-as-a-prompt, a-prompt-waits-for-a-steer-reply
- **MIDTURN-002** [model]: A message typed while a turn runs is steered into it, one steer at a time, on every agent that advertises steering, and never while a permission or question from the agent is open. It goes once that is answered.
  Model rules: sdk-mid-turn-input#OneSteerAtATime, sdk-mid-turn-input-codex#OneSteerAtATime
  Required scenarios: claude-steers-mid-turn, codex-steers-mid-turn, a-steer-waits-for-an-open-permission
- **MIDTURN-003** [model]: Every message gets exactly one ending: answered with the turn it joined, answered as its own next prompt, or cancelled by Stop. A message the agent did not take (`promptRequired`, `startedNewTurn`, or still waiting when the turn ends) goes as the next prompt.
  Model rules: sdk-mid-turn-input#NothingStranded, sdk-mid-turn-input-codex#NothingStranded
  Required scenarios: injected-message-answered-with-its-turn, prompt-required-goes-next, unsent-at-turn-end-goes-next
- **MIDTURN-004** [model]: Output shown in a turn comes only from that turn's prompt or a message that joined it. Output that arrives with no turn open, or after Stop, is dropped and does not end the session.
  Model rules: sdk-mid-turn-input#NoLeak, sdk-mid-turn-input-codex#NoLeak
  Required scenarios: stray-output-after-stop-is-dropped, output-of-a-stopped-turn-never-reaches-the-next
- **MIDTURN-005** [model]: Stop ends the turn and every message that joined it, including one whose steer still waits for its reply.
  Model rules: sdk-mid-turn-input#NothingStranded, sdk-mid-turn-input#NoLeak
  Required scenarios: stop-after-steer-cancels-both, stop-while-steer-waits
- **MIDTURN-006** [model]: When the agent may still run input Nessa has ended (a steer answered `startedNewTurn`, a steer injected after its turn ended, a steer whose reply came after Stop, or a steer that crossed an open question followed by Stop), the binding restarts the agent before it sends anything else. A steer injected while its turn ran, with no question crossing it, followed by Stop, needs no restart.
  Model rules: sdk-mid-turn-input#NoFold, sdk-mid-turn-input#NoLeak, sdk-mid-turn-input-codex#NoFold
  Required scenarios: codex-started-new-turn-restarts, steer-crossing-a-question-then-stop-restarts, plain-steer-then-stop-does-not-restart

## Plan

The work lands in the shared ACP binding from the agent core refactor (seam C,
`crates/nessa-sdk/src/infrastructure/acp`), after that seam merges, so no
agent gets its own copy.

1. Steering support is one standard binding fact read from the initialize
   answer's `_meta.steering.supported`, not a per-profile method. Codex gets it.
2. `steering::outcome` reads `startedNewTurn`. The worker records whether a
   permission or question was read while a steer waited, holds new steers
   while one is open, and keeps a `restart owed` flag set by the cases in
   MIDTURN-006.
3. When a turn ends with a restart owed, the worker ends its attachment with
   a reason the agent restores from, and the message goes back to the front
   of the SDK queue.
4. A message or tool update with no prompt open is dropped instead of
   retiring the worker.
5. The conversation service steers for every agent whose binding supports it.
6. Stress: a conversation stress step per agent (mock Claude and mock Codex)
   that steers mid-turn, stops after a steer, and steers across an open
   permission, and checks each message's ending and that no text crosses
   into the next reply.

## Review decisions

None yet.
