---
id: gateway-sandbox-lifecycle
title: "Wake, sleep and adopt a team chat's sandbox"
kind: statechart
status: proposed
parent: gateway
summary: "The leader's sandbox controller owns one record per team chat. Every
  wake starts a new generation restored from the last committed snapshot; sleep
  commits a snapshot and 'stopping' before it asks the provider to stop; a new
  leader finishes a recorded stop first; the runner adopts only higher epochs
  and kills runs below them; the leader takes an output only from the record's
  generation at its own command epoch."
sources:
  - docs/state/tla/services/gateway/SandboxLifecycle.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-sandbox/src/application/controller.rs
  - crates/nessa-sandbox-runner/src/application/session.rs
  - crates/nessa-conversation-stores/src/infrastructure/sandbox_environment.rs
  - verification/eval/enterprise/stories/pair-sandbox-leader-adopt.ts
  - verification/eval/enterprise/stories/sandbox-lifecycle-provider-and-gateway.ts
  - verification/eval/enterprise/stories/enterprise-sandbox-wake-costs.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxLifecycle.tla
  config: tla/services/gateway/SandboxLifecycle.cfg
  steps:
    Wake: "The current leader records the sandbox waking at the next generation and
      asks the provider to start it."
    Start: "A start ask lands: the instance comes up restored from the committed
      snapshot."
    WakeTimeout: "The controller gives up on a wake, records the sandbox asleep and
      asks that generation to stop."
    Sweep: "The current leader asks the provider to stop a running instance that is
      not the record's generation."
    Hello: "An instance's runner dials; the leader accepts only the record's
      generation and the runner adopts the leader's epoch, killing runs below
      it."
    StartRun: "The leader writes a turn's start record (or adopts an interrupted
      turn) and sends Launch to the runner."
    Deliver: "A Launch reaches the runner, which refuses one below its adopted epoch."
    Write: "A run's process does its turn's work on the instance's disk."
    Output: "A run's output frame reaches the leader, which takes it only at its own
      command epoch on the record's generation."
    EndTurn: "The leader ends its run; the runner kills the turn's processes."
    Sleep: "The leader commits the serving runner's snapshot with 'stopping' in one
      fenced write, then asks the provider to stop."
    StopLands: "A stop ask lands, possibly late and possibly the deposed leader's."
    Settle: "The leader reads the generation at rest and records the sandbox asleep."
    Acquire: "A new leader takes the lease at epoch 2 and rolls a recorded stop
      forward."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:51:34.397Z
  config: tla/services/gateway/SandboxLifecycle.cfg
  modelDigest: ccae475eba3e666ca306e7ab6763466938a24ffafa63d6515d6e38e0807dd826
  states: 1665
  held:
    - TypeOK
    - CommitFromCurrentRun
    - OneRunAtATime
    - NoStopUnderLiveRun
    - CommittedWorkKept
    - NoRetiredKeyAsked
    - Witness
  broke: []
  unchecked: []
---
# Wake, sleep and adopt a team chat's sandbox

A team chat's agents run in its own sandbox, which sleeps when idle. The
leader's sandbox controller is the one authority on the sandbox: it writes
the sandbox record (`SandboxStore`, fenced by the leader epoch) and is the
only caller of `SandboxProvider`. The provider only starts and stops
instances. Our runner inside the instance dials the leader, and the agent's
stream never passes through the provider's API.

```mermaid
stateDiagram-v2
    [*] --> Asleep
    Asleep --> Waking: message or owed turn / record gen+1, ask start(gen)
    Waking --> Awake: runner of gen says hello / runner adopts epoch E
    Waking --> Asleep: wake timeout / ask stop(gen), gen abandoned
    Awake --> Awake: turn runs (one run at a time, cmd epoch E)
    Awake --> Stopping: idle for idle_after / snapshot committed with 'stopping'
    Stopping --> Asleep: provider reads gen at rest
    Stopping --> Stopping: leader change / new leader asks stop(gen) again
    Awake --> Awake: leader change / runner re-dials, adopts E+1, kills runs below
```

## Rules

| Rule | What it means |
| --- | --- |
| `CommitFromCurrentRun` | Every committed output came from the run the leader attributes it to: its own epoch's run of that turn, on the record's generation. An orphan instance (a wake that came up late) and a killed run whose frames were still in flight are both refused. |
| `OneRunAtATime` | At most one run's processes are alive in the chat's sandboxes. A deposed leader's late Launch is refused by a runner that adopted a higher epoch, and adopting kills every run below it. |
| `NoStopUnderLiveRun` | No provider stop lands on an instance serving the current leader's live run, however late a stop ask arrives. Each wake is a new generation, so a stop names an instance no later decision reuses. |
| `CommittedWorkKept` | Every run starts on a disk that holds the work of every turn already done: sleep commits the snapshot before it asks for the stop, and a wake restores that snapshot. |
| `NoRetiredKeyAsked` | No wake asks the provider for an instance key it destroyed. A restore rolls the record's generation counter back with the database and destroys every instance; the key `{sandbox}-{inc8}-g{gen}` names the lease-store incarnation, which the restore renews, so every key after it is new. Checked in scenario `restore` on [sandbox-lost-wake.md](sandbox-lost-wake.md). |

## What the model leaves out

An instance the provider kills on its own (eviction, crash) loses the work of
the run in progress since the last snapshot; the implementation snapshots at
every turn end as well as on sleep, which the model does not show. Background
tasks are a second kind of run under their own Unix user and are killed on
adopt like turn runs. The fence on the record store and the deposed leader's
refused record writes are modelled in [deployment-leader.md](deployment-leader.md);
here the deposed leader only has effects in flight.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The lost-wake and restore adversary actions are on [sandbox-lost-wake.md](sandbox-lost-wake.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Deliver`: a deposed leader's launch command lands late | `AdoptOnlyUp` | A runner that adopts any epoch it is sent | `OneRunAtATime` |
| `Acquire`: a new leader takes the lease while the old runs keep running | `KillOnAdopt` | A runner that adopts a new epoch but leaves older runs running | `OneRunAtATime` |
| `Output`: an output frame of an old run arrives after the adopt | `OutputEpochChecked` | The leader commits an output whatever its command epoch | `CommitFromCurrentRun` |
| `StopLands`: the deposed leader's stop lands after the leader change | `FinishRecordedStop` | A new leader re-attaches a sandbox whose stop was recorded | `NoStopUnderLiveRun` |
| `StopLands`: a late stop for an earlier wake reaches an instance of the same name | `NewGenPerWake` | Every wake reuses one instance name | `NoStopUnderLiveRun` |
| `Sleep`: the provider discards the instance's disk at the stop | `SnapshotBeforeStop` | Sleep without committing a snapshot first | `CommittedWorkKept` |

## Negative controls and witnesses

Probes in `scripts/state-docs/probes/sandbox-lifecycle.mjs`.

| Probe | Expected to break |
| --- | --- |
| A runner that adopts any epoch it is sent | `OneRunAtATime` |
| A runner that adopts a new epoch but leaves older runs running | `OneRunAtATime` |
| The leader commits an output whatever its command epoch | `CommitFromCurrentRun` |
| Sleep without committing a snapshot first | `CommittedWorkKept` |
| A new leader re-attaches a sandbox whose stop was recorded | `NoStopUnderLiveRun` |
| Every wake reuses one instance name | `NoStopUnderLiveRun` |
| Witness: an output is committed | `Witness` |
| Witness: a run adopted after a leader change commits output | `Witness` |
| Witness: the second turn runs on a woken generation | `Witness` |
| Witness: the deposed leader's stop lands after the leader change | `Witness` |

## Checks on two replicas

A runner dials one address for its whole life, so on a pair of replicas that
address has to reach whichever one leads. `NESSA_SANDBOX_RUNNER_URL` names it
for the `local-process` provider; unset, a runner dials the server that
started it. The checks put a small forwarder there that hands each new
connection to the current leader.

- The two-replica step `sandboxAdopt` runs a turn in a sandbox, kills the
  leader while a second turn runs, and expects the new leader to finish that
  turn at a higher epoch on the same generation and the same runner process,
  and to run one more turn there.
- The chaos actions `sandboxCrash` (the runner is killed), `lostStart` (the
  provider's next start never comes up) and `runnerZombie` (the runner is
  stopped across a leader change and woken under the new leader) run in any
  order with `leaderKill`. After each, the chat's next turn completes, its
  sandbox is awake, and exactly one runner is alive: on a later generation
  after a crash, two generations on after a lost start, and on the same runner
  exactly when the generation is unchanged after a zombie.

## Checks on one gateway

The eval story `verification/eval/enterprise/stories/sandbox-lifecycle-provider-and-gateway.ts` first drives the provider alone (create,
stop, start, snapshot, restore, crash, destroy), then makes the same moves
through a gateway from the desktop window:

- Park: once a turn settles, the chat's slot is ended and no agent process is
  left in the sandbox. Only the runner stays.
- Stop: pressing Stop while a turn runs ends that turn uncompleted, leaves no
  agent process, and leaves the sandbox awake on the same generation.
- Resume: the gateway is killed and started again. The next turn runs on the
  same generation and the same runner process, the agent opens the session it
  had before the restart with `session/resume`, and a file written to the
  workspace before the restart is still there.

To find a process left in a sandbox, the step reads each process's working
folder from `/proc`. A gateway marks itself not dumpable, so its folder cannot
be read even by the same user. Run as root, the step reads a sandbox process
(user `nobody`) as that user. Run as another user, a process whose folder it
cannot read is not a sandbox process: the agents a runner starts are dumpable
again after `exec`, and the runners are counted by their pid files.
