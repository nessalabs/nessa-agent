---
id: sdk-mid-turn-input
title: Send a message into a running turn, and stop it, the same way on every agent
kind: statechart
status: proposed
parent: sdk
summary: One ACP binding session owns what a person sends while a turn runs. The
  message joins the running turn through the agent's steering request, Nessa
  never sends a second prompt while one is open, Stop ends everything sent into
  the turn, and when the agent may still run input Nessa has ended the binding
  restarts it before sending anything else. This page checks the rules with
  Claude's adapter behaviour.
sources:
  - docs/state/tla/services/sdk/MidTurnInput.tla
  - crates/nessa-acp/src/executions/worker.rs
  - crates/nessa-acp/src/executions/steering.rs
  - crates/nessa-sdk/docs/agent_execution/scheduling.md
diagramLinks: {}
model:
  spec: tla/services/sdk/MidTurnInput.tla
  config: tla/services/sdk/MidTurnInput.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2027-01-02T02:42:20.419Z
  config: tla/services/sdk/MidTurnInput.cfg
  modelDigest: 0eb05a2376d40de041342d73b9ffbc078fd8d43bcf8916c4a076102103d3b4f1
  states: 962
  held:
    - TypeOK
    - NoFold
    - NoLeak
    - NoRegive
    - CancelledNeverRuns
    - AnsweredRan
    - NothingStranded
  broke: []
  unchecked: []
---
# Send a message into a running turn, and stop it, the same way on every agent

A person can type while an agent works. The message should reach the agent
in the turn that is running, get one answer, and go away for good when the
person presses Stop. That is the same for every agent, whatever its adapter
does with a second prompt.

The [Codex page](mid-turn-input-codex.md) checks the same model with Codex's
adapter behaviour.

## What the adapters do on their own

These were seen on real runs of the pinned adapters (claude-agent-acp 0.76.0,
codex-acp 1.12.0 with codex 0.154.0), with the mock agents under them, and in
the adapters' source:

| Case | Claude | Codex |
| --- | --- | --- |
| A second `session/prompt` while a turn runs | queued, run after the first | folded into the running turn: the second prompt answers and the first never does |
| `_session/steering` while a turn runs | pushed onto the agent's input queue and answered `injected` at once; the agent takes it at its next step | sent as `turn/steer`, answered `injected` once Codex has it |
| `_session/steering` while a permission or question is open | pushed at low priority, taken once the question is answered | injected |
| `_session/steering` with no turn running | `promptRequired` when asked for it, nothing started | waits for the last prompt to finish, starts a turn of its own and answers `startedNewTurn`; no prompt answer ever ends that turn |
| `session/cancel` with steered input not yet taken | the turn ends cancelled and the input then runs on its own; its output arrives with no prompt open | |

So a client that sends a second prompt, or that trusts every steer to stay
inside the turn it was sent into, gets a different result on each agent. Only
the adapter knows whether a steer was taken before a cancel, and it does not
say.

## The rules

One binding session (one adapter process, one ACP session) owns all of this.
Nothing above it sends ACP frames.

1. **One prompt at a time.** Nessa sends `session/prompt` only when no turn
   is open, no steer waits for its reply, and no restart is owed. Every other
   message waits in the SDK queue. This keeps Codex from folding two prompts.
2. **A message typed while a turn runs joins it.** It is sent as one
   `_session/steering` request, one at a time, and only while the turn runs
   and no permission or question from the agent is open. A message typed
   after Stop, or while nothing runs, is an ordinary next prompt.
3. **The steer's reply decides where the message went.**
   - `injected` while the turn still runs: it joined the turn and is answered
     with it.
   - `promptRequired`: the agent took nothing; the message goes as the next
     prompt.
   - `startedNewTurn`, `injected` after the turn already ended, or no reply
     in time: the agent may have the message, outside any turn Nessa holds.
     The message ends **failed**, shown as "may not have reached the agent",
     and a restart is owed. A turn still running goes on; the restart comes
     when it ends.
4. **A turn that ends normally answers everything that joined it.** A message
   still waiting to be steered when the turn ends goes as the next prompt.
5. **Stop ends everything sent into the turn.** The turn and every message
   that joined it, or waits to, end as cancelled, except a message whose
   steer still waits for its reply: the agent may have taken it, so it ends
   failed as in rule 3, and closing the adapter makes sure it never runs. When the agent may run
   input past a cancel (a steer still waits for its reply, or Claude was
   steered in this turn) the binding closes the adapter at once instead of
   sending `session/cancel`; otherwise it sends the cancel and waits for the
   prompt answer. An agent that does not answer the cancel within the shutdown
   grace is closed too, so a hung agent cannot keep the turn open; pressing
   Stop again does not extend that wait. Stop also reaches a steer still
   waiting after its turn ended.
6. **A restart is owed only when the agent may hold input Nessa has ended:**
   after either close in rule 5 (which is the restart) and in the failed cases
   of rule 3. Reading a question from the agent owes none, nor does Stop of
   a Codex turn whose steers were all answered. The binding closes the
   adapter as soon as no turn runs, with no backoff, and the next message
   opens it again from its saved history; nothing is sent to the old one.
7. **A message that may have reached the agent is never sent again.** The
   agent may already hold it in its saved history, so sending it again
   would answer it twice.
8. **Output with no turn open is never shown in a later reply.** Once a
   restart is owed it is dropped. Without one, the binding takes it as an
   agent it cannot trust and closes it, which fails no message.

A restart costs a few seconds, and only follows Stop after a steer or a rare
race at the end of a turn.

### How a reader sees a message's ending

The model gives a message that joined a turn its ending when that turn ends
(`Settle` makes it `Answered` or `Cancelled` with the turn). The conversation
view records that ending once, on the turn: the message keeps the status
`injected` and names the turn it joined (`steeringTarget`), and its ending is
that turn's. No `turn.ended` event is written for it. So a reader asks one
question, "has the turn that answers this message ended?", and never waits
for an ending of the message's own. The verification scripts ask it through
one function, `answeringTurn` / `messageEnded` in
`scripts/mcp-test-server/evidence.mjs`; a message that joined a turn still
running has not ended. The view lists only its newest turns, so it lists a
joined message only beside the turn it joined: the two leave the window
together ([window page](mid-turn-input-window.md), MIDTURN-008). A message sent while
the agent waits on a review is not steered (rule 2): the gateway answers it
`queued`, and it runs as its own turn after the review.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: send the next queued message as a prompt (no steer waiting, no restart owed)
    Running --> Running: message typed / steer it when nothing is open and no steer waits
    Running --> Running: steer reply injected / message joins the turn
    Running --> Idle: prompt answered / joined messages answered, unsent ones queued
    Running --> Stopping: Stop, agent cannot outlive a cancel / cancel sent, joined messages cancelled
    Running --> Idle: Stop, agent may outlive a cancel / adapter closed, joined messages cancelled
    Stopping --> Idle: prompt answered cancelled
    Stopping --> Idle: no answer within the grace / adapter closed, turn cancelled
    Idle --> Idle: steer reply started a turn, injected late, or timed out / message failed, restart owed
    Idle --> Idle: Stop while a steer still waits / adapter closed, message cancelled
    Idle --> Idle: restart owed and nothing waits / agent restarted, pipe dropped
```

## Bounded rule model

[MidTurnInput.tla](../../tla/services/sdk/MidTurnInput.tla) has Nessa's side
(the turn, the steer waiting for its reply, the question it has read, whether
the turn had a steer, whether a restart is owed) and the adapter's side (what
it runs, input it has not taken yet, its steer reply) joined by one ordered
pipe of replies, prompt answers, questions and output. What the agent already
holds survives a restart, so a message given to it twice is caught. The
adapter takes a steer and writes its reply in separate steps. `Vendor` picks
Claude's or Codex's answers. Three messages: the first prompt, one typed at
any moment, and the next prompt, which is where leaked output would show.
The person can type or press Stop at any moment.

| Rule | What it says |
| --- | --- |
| `NoFold` | Nessa never sends a prompt while the agent still runs a turn. |
| `NoLeak` | Output Nessa shows in a turn comes from that turn's prompt or a message that joined it. |
| `NoRegive` | A message the agent may already hold is never given to it again. |
| `CancelledNeverRuns` | A message shown as cancelled is not waiting in the agent to run, unless the agent's own cancel covers it. |
| `AnsweredRan` | A message counted as answered was part of a turn the agent finished. |
| `NothingStranded` | When nothing runs, no steer waits and no restart is owed, every message is answered, cancelled, failed, or queued to be sent. |

Two simplifications keep the page's check under its 2,000-state bound: the
pipe holds one item besides the steer reply, and answering a question reaches
the agent at once. [MidTurnInputWide.tla](../../tla/services/sdk/MidTurnInputWide.tla)
drops both (a pipe of three, an answer that travels, two messages typed
during the turn, plus `OneSteerAtATime`) and holds every rule at 3,360
distinct states for Claude and 7,339 for Codex, checked with TLC directly:
`java -cp tla2tools.jar tlc2.TLC -config MidTurnInputWide.cfg MidTurnInputWide.tla`
(set `Vendor` in the config). A step that folds or leaks ends a run, so a
probe's counterexample stays short.

The probes in `scripts/state-docs/probes/mid-turn-input.mjs` each take one
rule away and are caught: a prompt while a steer waits, a prompt before the
owed restart, a plain cancel after Claude was steered, steering into a
stopping turn, giving a failed message again after the restart, counting a
late `injected` as joined, sending a `startedNewTurn` message again without
a restart, keeping the old pipe after a restart, dropping a message still
waiting at the end of the turn, dropping a `promptRequired` message, no
restart after a steer reply times out, and ending an unanswered stop without
closing the agent.

## Out of scope

The SDK queue's own ordering, the resumption of interrupted turns, and the
person's Stop command receipt have their own pages. The model does not prove
that a restart reopens the session with its history; that is the binding's
existing restore path.
