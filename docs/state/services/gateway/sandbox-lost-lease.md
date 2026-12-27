---
id: gateway-sandbox-lost-lease
title: "A lease whose runner was lost is let go once the sandbox accounts for it"
kind: statechart
status: proposed
parent: gateway
summary: "A turn's lease in a team chat's sandbox when the runner dies or its
  connection drops under it. The conversation keeps the lease's slot, and
  refuses reads and sends, until the environment says the run holds nothing. The
  sandbox answers that only from what the leader knows: the runner's own
  confirmed exit, a hello that no longer lists a lost run with no stop owed, or
  a record that no longer serves the instance. A stop left unanswered is asked
  again when that answer exists, so the chat always opens again and never beside
  the lost run's processes."
sources:
  - docs/state/tla/services/gateway/SandboxLostLease.tla
  - crates/nessa-sandbox-host/src/sandbox_runner/runs.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/creating/open.rs
  - crates/nessa-conversation/src/application/service/ending/close.rs
  - crates/nessa-conversation/src/application/environment.rs
  - crates/nessa-conversation-stores/src/infrastructure/sandbox_environment.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxLostLease.tla
  config: tla/services/gateway/SandboxLostLease.cfg
  steps:
    Crash: "The runner process dies; the run's processes may outlive it."
    Drop: "The runner's connection drops; the runner and the run stay alive."
    Redial: "The runner dials again and is adopted; its hello lists the run if it
      still holds it, and a stop owed to a run it no longer lists is settled."
    OwedStop: "The leader's owed stop reaches the runner, which kills the run and
      says so: the debt is settled."
    Exit: "The run exits and the runner says so, with its cleanup confirmed."
    LostBudget: "No adopted connection for the lost budget: the table ends the run
      as lost and owes its runner a stop."
    Stop: "The lease ends: its run ended, or a person stops the chat."
    End: "The hold's End answers: released when the sandbox accounts for the run,
      otherwise unanswered, and the slot is kept."
    Retry: "The sandbox can account for the run now: the kept stop is asked again
      and the slot is let go."
    SweepAsk: "The runner is gone past its budget: the sweep snapshots the instance
      and records it stopping."
    SweepSettle: "The provider stopped the instance; the record sleeps."
    IdleSleep: "An awake sandbox with no open run sleeps on its own."
    Open: "The conversation's next lease opens."
    OwedStopUnsure: "The owed stop reaches the runner, which cannot confirm the
      kill: the debt is settled and the run is held as an unconfirmed exit."
    UnsureExit: "The run exits and the runner cannot confirm its cleanup: what the
      run started may still be there."
    Reset: "A person resets the sandbox with no run open: the record sleeps at once
      on a new generation and the old instance is destroyed behind it."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T09:43:53.255Z
  config: tla/services/gateway/SandboxLostLease.cfg
  modelDigest: 20c07cf003bc3a253f80a9c7fe956701247155ed09219b6c9deac420f32ad21e
  states: 483
  held:
    - TypeOK
    - NoOpeningBesideTheRun
    - KeptStopIsAskedAgain
    - LostRunnerIsSwept
    - Witness
    - SlotLetGo
  broke: []
  unchecked: []
---
# A lost runner's lease is let go once the sandbox accounts for it

A team chat's turn runs under a lease in its org sandbox (see
[sandbox-turn.md](sandbox-turn.md)). The conversation keeps one slot per open
agent, and lets the slot go only when the lease's physical cleanup is
confirmed: until then a new agent could start beside the processes of the
last one. While the slot is kept, reads and sends are refused as closed.

For a sandbox lease the cleanup answer comes from the leader's run table and
the sandbox record (see [sandbox-runs.md](sandbox-runs.md)). When the runner
dies or stays unreachable past the lost budget, the table ends the run as
lost and owes the runner a stop. At that moment nobody can say whether the
run's processes are gone, so the hold's End is unanswered and the slot is
kept. The answer arrives later, without anyone asking: the controller's sweep
snapshots and stops the instance of a runner gone past its budget, the idle
window puts an awake sandbox to sleep, or the runner dials again with a hello
that no longer lists the run.

```mermaid
stateDiagram-v2
    [*] --> Live: lease opened, run launched
    Live --> Stopping: the run ends (exited or lost), or a stop
    Stopping --> Released: End answered, the sandbox accounts for the run
    Stopping --> Retained: End unanswered, the run may still be held
    Retained --> Released: the sandbox accounts for the run, the stop is asked again
    Released --> [*]: the next lease may open
```

There is one owner of the answer: `SandboxRuns::accounted` in the gateway.
The hold's End and the later accounting of an earlier lease both read it, so
they cannot disagree. It answers "not held" only when:
- the runner reported the run's exit with its cleanup confirmed;
- the run never launched, or an adopting hello did not list it;
- the sandbox record is asleep or gone, so the next lease runs in another
  instance. After the sweep or the idle window the old instance is stopped.
  After a person's reset the record sleeps first and the old instance is
  destroyed behind it (the controller's sweep asks again until it is gone);
  the next generation shares no instance, workspace or runner with it;
- the record is awake, the adopted runner's hello does not list the run, and
  the table owes no stop for it.

An exit whose cleanup the runner could not confirm is not such an answer.
The run table remembers that run against its instance after the entry is
let go, and answers "unknown" for it until the record leaves that instance,
whatever a later hello lists. So that chat stays closed until its sandbox
sleeps, at most the idle window.

One close reads the answer once for both of its halves. If the hold's End
answers after the agent's own cleanup could not, the close asks the agent's
cleanup again within the same budget, so the two cannot split.

A kept slot waits on the hold's `accounted` future, which resolves when that
answer exists, and then asks the stop again, as the gateway and not as the
person whose stop was kept. Each slot has one such wait, however many stops
find it kept. An ask that still does not confirm while the hold's End is
unanswered waits for the answer again, a few times at most; after that the
stop is left to the person's close, as in every other environment. The wait ends with the
gateway or once its slot is gone. Nothing polls the conversation: the sandbox
publishes a change whenever its record or a link changes, and the wait reads
the answer again on each change and on the run table's tick.

A lease that ends as lost is closed for good. The turn that was running ends
once, interrupted, and is not run again; the next message opens a new lease
on the next generation, restored from the snapshot the sweep took.

The runner's word about a run is taken even after the table gave the run
up. A confirmed exit of a run that is owed a stop settles the debt and takes
the run off the adopted listing, so the chat opens again at once. An
unconfirmed one moves the run to the remembered set above. Without this a
later hello, which never lists a run that exited, would read as "gone".

The model checks one safety rule, `NoOpeningBesideTheRun`, and one liveness
rule, `SlotLetGo`: under fair steps every lease's slot is let go. The two
defences that liveness needs each also have a safety rule a control can break:
`KeptStopIsAskedAgain` and `LostRunnerIsSwept`.

| Probe | Expected to break |
| --- | --- |
| End answers released whatever the sandbox knows | `NoOpeningBesideTheRun` |
| A kept stop is never asked again | `KeptStopIsAskedAgain` |
| No sweep for a runner gone past its budget | `LostRunnerIsSwept` |
| An exit the runner could not confirm counts as gone at once | `NoOpeningBesideTheRun` |
| The exit word of a run already given up on is dropped | `NoOpeningBesideTheRun` |
| Witness: a slot is kept with its End unanswered | `Witness` |
| Witness: the next lease opens after a crash | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Crash`: the runner dies and the run's processes outlive it | `AnswerOnlyAccounted` | End answers released whatever the sandbox knows | `NoOpeningBesideTheRun` |
| `LostBudget`: the run is given up on while the slot is kept | `RetryWhenAccounted` | A kept stop is never asked again | `KeptStopIsAskedAgain` |
| `Drop`: the connection drops and the runner never dials again | `SweepLostRunner` | No sweep for a runner gone past its budget | `LostRunnerIsSwept` |
| `OwedStopUnsure`: the runner cannot confirm the kill of a run already given up on | `WordSettlesGivenUp` | The exit word of a run already given up on is dropped | `NoOpeningBesideTheRun` |

## Bounds this design accepts

- After its runner dies, a chat stays closed until the lost budget and then
  the sweep have passed (90 s and 60 s unless the deployment sets
  `NESSA_SANDBOX_LOST_RUNNER_MS` and `NESSA_SANDBOX_SWEEP_MS`). The leader
  cannot tell a dead runner from a slow network before the budget, and
  opening the chat earlier would start a second run beside processes it
  cannot account for.
- A message that races the end of a wake budget is refused once more
  ("Machine unreachable", "Send again"); the message sent again wakes the
  next generation. The gateway does not send it again on its own, because
  the person sees which message was not delivered.

