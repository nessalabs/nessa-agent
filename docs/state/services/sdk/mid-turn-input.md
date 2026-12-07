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
  date: 2026-12-07T05:00:16.452Z
  config: tla/services/sdk/MidTurnInput.cfg
  modelDigest: 112021cc3f4f857fa4e8d4d39c9ceaed3a2881b348ce0e3824e80f0c086a14f2
  states: 1471
  held:
    - TypeOK
    - NoFold
    - NoLeak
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
   - `startedNewTurn`, or `injected` after the turn already ended: the agent
     has the message, outside any turn Nessa holds. The message is
     **interrupted** and a restart is owed.
   - No reply in time: Nessa cannot tell whether the agent has it. The
     message is interrupted and a restart is owed.
4. **A turn that ends normally answers everything that joined it.** A message
   still waiting to be steered when the turn ends goes as the next prompt.
5. **Stop ends everything sent into the turn.** The turn and every message
   that joined it, or waits to, end as cancelled, including one whose steer
   still waits for its reply. Stop also reaches a steer still waiting after
   its turn ended. Output that arrives after Stop or with no turn open is
   dropped, never shown in a later reply and never treated as a broken
   session.
6. **When the agent may still hold input Nessa has ended, restart before
   sending anything else.** A restart is owed after Stop of a turn that had
   any steer, and in the interrupted cases above. The binding closes the
   adapter process, which drops whatever it was going to send, and opens the
   session again from its saved history.
7. **An interrupted message is never sent again as a prompt.** The agent may
   already have it in its saved history. After the restart it is resumed the
   way any interrupted turn is: the SDK's resumption sends a continuation,
   not the text again, so the message is answered once.

A restart costs a few seconds, and only follows Stop after a steer or a rare
race at the end of a turn.

## States and events

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: send the next queued message as a prompt (no steer waiting, no restart owed)
    Running --> Running: message typed / steer it when nothing is open and no steer waits
    Running --> Running: steer reply injected / message joins the turn
    Running --> Idle: prompt answered / joined messages answered, unsent ones queued
    Running --> Stopping: Stop / cancel sent, joined messages cancelled, restart owed if any steer
    Stopping --> Idle: prompt answered cancelled
    Idle --> Idle: steer reply started a turn or injected late / message interrupted, restart owed
    Idle --> Idle: Stop while a steer still waits / message cancelled, restart owed
    Idle --> Idle: restart owed and nothing waits / agent restarted, pipe dropped, interrupted messages resumed
```

## Bounded rule model

[MidTurnInput.tla](../../tla/services/sdk/MidTurnInput.tla) has Nessa's side
(the turn, the steer waiting for its reply, the question it has read, whether
the turn had a steer, whether a restart is owed) and the adapter's side (what
it runs, input it has not taken yet, its steer reply) joined by one ordered
pipe of replies, prompt answers, questions and output. The adapter takes a
steer and writes its reply in separate steps. `Vendor` picks Claude's or
Codex's answers. Three messages: the first prompt, one typed at any moment,
and the next prompt, which is where leaked output would show. Stop can come
at any moment a turn runs or a steer waits.

| Rule | What it says |
| --- | --- |
| `NoFold` | Nessa never sends a prompt while the agent still runs a turn. |
| `NoLeak` | Output Nessa shows in a turn comes from that turn's prompt or a message that joined it. |
| `AnsweredRan` | A message counted as answered was part of a turn the agent finished. |
| `NothingStranded` | When nothing runs, no steer waits and no restart is owed, every message is answered, cancelled, or queued to be sent. |

Two simplifications keep the page's check under its 2,000-state bound: the
pipe holds one item besides the steer reply, and answering a question reaches
the agent at once. [MidTurnInputWide.tla](../../tla/services/sdk/MidTurnInputWide.tla)
drops both (a pipe of three, an answer that travels, two messages typed
during the turn, plus `OneSteerAtATime`) and holds every rule at 11,420 states
for Claude and 16,813 for Codex, checked with TLC directly:
`java -cp tla2tools.jar tlc2.TLC -config MidTurnInputWide.cfg MidTurnInputWide.tla`
(set `Vendor` in the config). A step that folds or leaks ends a run, so a
probe's counterexample stays short.

The probes in `scripts/state-docs/probes/mid-turn-input.mjs` each take one
rule away and are caught: a prompt while a steer waits, a prompt before the
owed restart, no restart after Stop of a steered turn, steering into a
stopping turn, counting a late `injected` as joined, sending a
`startedNewTurn` message again without a restart, keeping the old pipe after
a restart, dropping a message still waiting at the end of the turn, dropping
a `promptRequired` message, and no restart after a steer reply times out.

## Out of scope

The SDK queue's own ordering, the resumption of interrupted turns, and the
person's Stop command receipt have their own pages. The model does not prove
that a restart reopens the session with its history; that is the binding's
existing restore path.
