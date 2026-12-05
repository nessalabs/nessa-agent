---
id: gateway-sandbox-runs
title: "The leader keeps one table of the runs in a team chat's sandbox"
kind: statechart
status: proposed
parent: gateway
summary: "The leader's run table is the one authority for the state of every
  turn and task it runs in an org sandbox. It takes a runner's frame only from
  the current connection of the run's key at the run's command epoch, hands
  output to the harness once and in order, sends only on an adopted link, keeps
  unacked input bounded and resends it on every adopt, and ends a run once:
  exited, refused, superseded by another generation, not listed by the adopting
  runner, or lost past the budget."
sources:
  - docs/state/tla/services/gateway/SandboxRuns.tla
  - crates/nessa-sandbox/src/domain/runs.rs
  - crates/nessa-gateway/src/sandbox_runner/runs.rs
  - crates/nessa-sandbox/tests/run_table.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxRuns.tla
  config: tla/services/gateway/SandboxRuns.cfg
  steps:
    Hello: "A runner instance dials and says hello, listing the runs it holds."
    Adopted: "The runner replays an end it owes and says adopted; the table resends
      what the run still needs or ends it lost."
    Close: "The connection closes."
    Elapse: "The lost budget passes with no adopted link since the close."
    Tick: "The table's tick ends a run whose link is gone past the budget."
    Launch: "A turn opens the run and the table launches it."
    Write: "The harness writes an input."
    Read: "The harness reads an output frame; the table acks it."
    Stop: "The leader stops the run."
    Produce: "The run's process writes output."
    Exit: "The run's process exits; the runner owes its end."
    Restart: "The runner restarts and forgets its runs."
    Honest: "The runner sends a frame on its current connection."
    Forged: "A frame of an older connection or of another epoch arrives."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T07:52:29.968Z
  config: tla/services/gateway/SandboxRuns.cfg
  modelDigest: 740044d00874137260120956c052c4147e6916aab420e9d75438f0c0857b0502
  states: 1772
  held:
    - TypeOK
    - DeliveredIsPrefix
    - EndAbsorbs
    - InputAppliedOnce
    - UnackedInputBounded
    - SendsOnlyOnAdoptedLink
    - NoGhostRun
    - LostOnlyWhenUnheld
    - Witness
  broke: []
  unchecked: []
---
# The leader's run table for a team chat's sandbox

A team chat's turns run in its org sandbox (see
[sandbox-turn.md](sandbox-turn.md)), and so do its background tasks. The
leader runs each of them as a run: the lease id names a turn's run, a fresh
id a task's. The runner owns the processes (see
[sandbox-runner.md](sandbox-runner.md)); the leader owns everything it
decides about a run, in one place: `nessa_sandbox::domain::runs::RunTable`,
one per sandbox. It is a reducer. The hub feeds it every frame of the
sandbox's runner (`RunnerFrames`), the harness feeds it writes, reads and
stops, and the table answers with effects: frames to send, output to hand
to the harness, an end to tell. `SandboxRuns` in the gateway holds the
tables and does the effects; nothing else keeps run state.

The danger is that the runner's frames arrive from places the table must
not believe. A runner that restarted dials again and numbers its output
from scratch. Frames of the previous connection still arrive after a new
one says hello. After a reset, the next generation's runner dials while the
old one's frames are in flight. A run of the same name may come back at
another epoch after a leader change. And the runner replays what it sent
since the last ack, and the end it owes, every time it is adopted.

## One run

```mermaid
stateDiagram-v2
    [*] --> Unlaunched: open (run, kind, key, cmd epoch)
    Unlaunched --> Launching: launch, sent on the adopted link of the key
    Unlaunched --> Ended: launch with no adopted link of the key (lost, unsent)
    Unlaunched --> Ended: stop (never launched)
    Launching --> Live: started
    Launching --> Stopping: stop
    Live --> Stopping: stop (grace, kill)
    Launching --> Ended: launchRefused
    Live --> Ended: exited / taskEnded
    Stopping --> Ended: exited / taskEnded
    Launching --> Ended: lost
    Live --> Ended: lost
    Stopping --> Ended: lost
    Ended --> [*]: forget
```

`lost` is one of: the hello of another key (superseded), an adopt whose
hello did not list the run and no end was replayed before it (not held),
`adopted.killed` naming it, an output frame past the next expected one
(gap), a launch the hub could not send, or no adopted link of the key for
the lost budget (unreachable). An ended run takes no frame.

## Frames the table takes

Every runner frame comes with the connection it arrived on and that
connection's key. The table takes it only when the connection is the
link's current one, the run's key is the connection's key, and the frame's
command epoch is the run's. Anything else is dropped and counted, never
applied.

Output is numbered per run. The table hands frame `next` to the harness and
moves `next` on; a frame below `next` is a replay and is dropped (and
re-acked if the harness already read it); a frame past `next` means bytes
were lost and the run ends lost, with a stop to the runner. The harness's
read is the ack: the runner holds at most its unacked bound, so a slow
reader slows the process and never the table.

Input is numbered and kept until acked. Input written before `started` is
held and sent at `started`; on every adopt of the run's key the table sends
everything still unacked, in order, and the runner applies each number
once. A write past the unacked input bound is refused full, and the writer
waits for an ack.

## The link

There is one link per sandbox: the connection that last said hello, its key,
whether it was adopted, and the runs its hello listed. The table sends only
on an adopted link of the run's key. When the link closes the table notes
when; an adopt clears it. A tick past the lost budget with no adopt since
ends every open run lost.

A run the leader abandons (its harness dropped it) gets a stop with no
grace on the next adopt of its key that lists it.

## Model coverage

[SandboxRuns.tla](../../tla/services/gateway/SandboxRuns.tla) follows one
run on key 1 at command epoch 1. Runners are the environment: each speaks
over its own connection, says hello, replays an end it owes and is adopted,
sends output in order from after the last ack, and applies inputs once each.
Scenarios checked side by side:

- `output`: output, its acks and its replay after a reconnect.
- `input`: input, its acks and its resend, and a stop.
- `restart`: the runner restarts and forgets the run.
- `supersede`: the next generation's runner dials.
- `budget`: the link closes and the lost budget passes.
- `stale`: frames of an older connection and of another epoch arrive.

| Rule | Meaning |
| --- | --- |
| `DeliveredIsPrefix` | The harness gets the output of the run's own process, every frame once and in order. |
| `EndAbsorbs` | A run ends once, and an end is final. |
| `InputAppliedOnce` | The run's process takes every input once and in order. |
| `UnackedInputBounded` | The leader keeps no more unacked input than the bound. |
| `SendsOnlyOnAdoptedLink` | Every frame the leader sends goes on an adopted link of the run's key. |
| `NoGhostRun` | A launched run on an adopted link of its key is one its runner holds or owes an end for. |
| `LostOnlyWhenUnheld` | A run is ended lost only when its runner no longer holds it, or past the lost budget. |

The Rust reducer is checked against the same rules by
`crates/nessa-sandbox/tests/run_table.rs`, which walks every sequence of
leader and runner events from an adversarial alphabet (stale epochs, a
foreign key, an old connection, replays, gaps, closes, restarts) to a fixed
depth, over a million sequences.

## Negative controls and witnesses

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `stale` | A table that takes frames from any connection | `DeliveredIsPrefix` |
| `stale` | A table that takes frames of any command epoch | `DeliveredIsPrefix` |
| `output` | A table that delivers a replayed output frame again | `DeliveredIsPrefix` |
| `input` | A table that sends before the link is adopted (the runner then holds a run its hello did not list) | `SendsOnlyOnAdoptedLink`, `LostOnlyWhenUnheld` |
| `restart` | A table that keeps a run the adopting runner did not list | `NoGhostRun` |
| `budget` | A table that loses a run as soon as its link closes | `LostOnlyWhenUnheld` |
| `input` | A table that takes input past the unacked bound | `UnackedInputBounded` |
| `input`, at most two ends | A table that takes an end after the run ended | `EndAbsorbs` |
| `output` | Witness: every output frame is delivered | `Witness` |
| any | Witness: a run ends with its process's exit | `Witness` |
| `restart` | Witness: a run the restarted runner forgot ends lost | `Witness` |
| `budget` | Witness: a run ends lost past the budget | `Witness` |
| `supersede` | Witness: another generation supersedes the run | `Witness` |
| `input` | Witness: the process takes input | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Forged`: an older connection's output arrives after a new hello | `CheckLink` | A table that takes frames from any connection | `DeliveredIsPrefix` |
| `Forged`: output of the run's name at another epoch arrives | `CheckEpoch` | A table that takes frames of any command epoch | `DeliveredIsPrefix` |
| `Honest`: the runner replays output after a reconnect | `DropRepeats` | A table that delivers a replayed output frame again | `DeliveredIsPrefix` |
| `Restart`: the runner restarts and forgets the run | `LostByListing` | A table that keeps a run the adopting runner did not list | `NoGhostRun` |
| `Close`: the connection closes and comes back within the budget | `BudgetBeforeLost` | A table that loses a run as soon as its link closes | `LostOnlyWhenUnheld` |
| `Adopted`: the runner replays an end it already sent | `AbsorbEnd` | A table that takes an end after the run ended | `EndAbsorbs` |
