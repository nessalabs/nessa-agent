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
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/steering.rs
  - crates/nessa-sdk/docs/agent_execution/scheduling.md
diagramLinks: {}
model:
  spec: tla/services/sdk/MidTurnInput.tla
  config: tla/services/sdk/MidTurnInput.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T04:46:43.128Z
  config: tla/services/sdk/MidTurnInput.cfg
  modelDigest: ef7add5cf1c88cc2c0a5bb5d6a893d3925619a059aa3cedc192e74c62749460e
  states: 829
  held:
    - TypeOK
    - NoFold
    - NoLeak
    - NothingStranded
    - OneSteerAtATime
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
codex-acp 1.12.0 with codex 0.154.0) and of the mock agents under them:

| Case | Claude | Codex |
| --- | --- | --- |
| A second `session/prompt` while a turn runs | queued, run after the first | folded into the running turn: the second prompt answers and the first never does |
| `_session/steering` while a turn runs | injected; normally runs at once | injected through `turn/steer` |
| `_session/steering` while a permission or question is open | injected at low priority, so it can still be waiting when the turn is cancelled | injected |
| `_session/steering` with no turn running | `promptRequired` when asked for it, nothing started | starts a turn of its own and answers `startedNewTurn`; no prompt answer ever ends that turn |
| `session/cancel` with steered input still waiting | the turn ends cancelled, and the waiting input then runs; its output arrives with no prompt open | |

So a client that sends a second prompt, or that trusts every steer to stay
inside the turn it was sent into, gets a different result on each agent.

## The rules

One binding session (one adapter process, one ACP session) owns all of this.
Nothing above it sends ACP frames.

1. **One prompt at a time.** Nessa sends `session/prompt` only when no turn
   is open and no steer is waiting for its reply. Every other message waits in
   the SDK queue. This is what keeps Codex from folding two prompts into one.
2. **A message typed while a turn runs joins it.** It is sent as one
   `_session/steering` request, one at a time, and only while no permission or
   question from the agent is open. While one is open, the message waits and
   goes once it is answered.
3. **The steer's reply decides where the message went.**
   - `injected` while the turn still runs: it is part of that turn and is
     answered with it.
   - `promptRequired`: the turn had already ended; the message goes as the
     next prompt.
   - `startedNewTurn`: the agent started a turn Nessa never asked for and has
     no way to see the end of. The binding restarts the agent (below) and the
     message goes as the next prompt.
   - `injected` after Nessa has already read that turn's end: the agent is
     running the message outside any turn Nessa holds. Restart, and send it as
     the next prompt.
4. **A turn that ends normally answers everything that joined it.** A message
   still waiting to be steered when the turn ends goes as the next prompt.
5. **Stop ends everything sent into the turn.** The turn and every message
   that joined it end as cancelled, including one whose steer is still waiting
   for its reply. Output that arrives after Stop is dropped, never shown in a
   later reply and never treated as a broken session.
6. **When the agent may still run input Nessa has ended, restart before
   sending anything else.** That is the case after a steer whose reply came
   only after Stop, after a steer that crossed an open permission or question
   (Nessa read the agent's question before the steer's reply), and after
   `startedNewTurn`. The binding closes the adapter process, which drops
   whatever it was going to send, and opens the session again from its saved
   history. Until then no prompt is sent.

The restart costs a few seconds. It happens only in those cases: a steer
that was injected while the turn ran and crossed no question, followed by
Stop, ends cleanly without one, as the real Claude run showed.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: send the next queued message as a prompt
    Running --> Running: message typed / steer it when nothing is open and no steer waits
    Running --> Running: steer reply injected / message joins the turn
    Running --> Idle: prompt answered / every joined message answered, unsent ones queued
    Running --> Stopping: Stop / cancel sent, every joined message cancelled
    Stopping --> Idle: prompt answered cancelled, nothing in doubt
    Stopping --> Resetting: prompt answered cancelled, a steer may still run
    Running --> Resetting: prompt answered, a steer may still run
    Idle --> Resetting: steer reply started a turn or injected after the end
    Resetting --> Idle: agent restarted, its pipe dropped
```

## Bounded rule model

[MidTurnInput.tla](../../tla/services/sdk/MidTurnInput.tla) has Nessa's side
(the turn, the steer waiting for its reply, the question it has read, the
doubt that calls for a restart) and the adapter's side (what it runs, what it
injected, what waits behind a cancel) joined by one ordered pipe of replies,
prompt answers, questions and output. `Vendor` picks Claude's or Codex's
answers to a steer. Three messages: the first prompt, one typed while it runs,
and the next prompt, which is where leaked output would show.

| Rule | What it says |
| --- | --- |
| `NoFold` | Nessa never sends a prompt while the agent still runs a turn. |
| `NoLeak` | Output Nessa shows in a turn comes from that turn's prompt or a message that joined it. |
| `NothingStranded` | When nothing runs and no steer waits, every message is answered, cancelled, or queued to be sent. |
| `OneSteerAtATime` | At most one steer waits for its reply. |

The model keeps three simplifications. A message is typed only while a turn
runs, since one typed while nothing runs is an ordinary prompt. Stop's
`session/cancel` reaches the adapter at once; when the adapter has already
finished, the cancel finds no turn and does nothing, which is the race that
matters. And a step that folds or leaks ends the run, so a probe's
counterexample stays short. An earlier, larger version with a cancel that
travels separately and typing at any time held the same rules at a few
thousand states, outside the page's 2,000-state bound.

The probes in `scripts/state-docs/probes/mid-turn-input.mjs` each take one
rule away and are caught: sending a prompt while a steer waits, steering while
a question is open, ignoring a question read before the steer's reply,
keeping the pipe across a restart, dropping a message still waiting when the
turn ends, and dropping a `promptRequired` message. Not restarting after
`startedNewTurn` is caught on the Codex page.

## Out of scope

The SDK queue's own ordering and the person's Stop command receipt have
their own pages. The model does not prove that a restart reopens the session
with its history; that is the binding's existing restore path.
