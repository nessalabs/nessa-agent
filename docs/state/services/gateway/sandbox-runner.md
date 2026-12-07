---
id: gateway-sandbox-runner
title: "The runner in a team chat's sandbox adopts one term and runs only its runs"
kind: statechart
status: proposed
parent: gateway
summary: "The runner inside an org sandbox instance owns its adopted term and
  its live runs. It adopts only the store incarnation it booted with and only
  upward in epoch, kills runs below a new epoch, takes commands only from the
  adopting connection at the adopted epoch, gives each run a uid no live process
  holds, sends output only for runs at the adopted epoch, kills a run past its
  unacked bound, and snapshots only when nothing runs."
sources:
  - docs/state/tla/services/gateway/SandboxRunner.tla
  - crates/nessa-sandbox-runner/src/domain/runner.rs
  - protocol/internal/sandbox-runner.schema.json
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxRunner.tla
  config: tla/services/gateway/SandboxRunner.cfg
  steps:
    Adopt: "A leader's adopt reaches the runner over that leader's connection."
    Launch: "A leader's launch of a run reaches the runner after that leader's adopt."
    Stop: "The adopting leader stops its own live run."
    Reap: "cgroup.kill lands: every process of the run's uid is gone and the uid is
      free."
    ReapPartial: "cgroup.kill lands but a process outlives the kill deadline: the
      run is gone, cleanup unconfirmed, and the survivor keeps its uid."
    SweepStart: "A tick starts a sweep of a quarantined uid."
    SweepLand: "A sweep lands: it kills every process of the uid and the uid returns
      to the pool."
    Output: "A run's process writes a frame; the runner sends it or drops it."
    Ack: "The adopting leader acks a run's output."
    SnapshotStart: "The adopting leader asks for a snapshot and the runner quiesces."
    SnapshotDone: "The runner has archived the workspace and its native store."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T04:36:20.856Z
  config: tla/services/gateway/SandboxRunner.cfg
  modelDigest: 50b4fc84a26cc391f960ffebab20728208b706d799fd997a171d590406a5a3e3
  states: 1304
  held:
    - TypeOK
    - AdoptOnlyBoot
    - AdoptionNeverFalls
    - NoLiveRunBelowAdopted
    - LaunchOnlyAtAdopted
    - AtMostOneLiveRun
    - UidNeverShared
    - HomeNeverShared
    - SweepOnlyKillsTheGone
    - OutputOnlyAtAdopted
    - UnackedBounded
    - SnapshotQuiet
    - Witness
  broke: []
  unchecked: []
---
# The runner in a team chat's sandbox

One runner runs as root, as pid 1's child, in every org sandbox instance. It
dials the leader at `wss://<public origin>/v1/sandbox-runner`, says `hello`,
and runs what the leader that adopted it asks: turn runs (`launch`) and
background tasks (`startTask`), each as a fresh Unix user. The leader decides
everything about turns; the runner owns only two facts, and the leader learns
them from the runner's frames (`hello`, `adopted`, `started`, `exited`):

- its **adopted term**: the store incarnation it booted with (from its
  bootstrap token, fixed for the instance's life) and the highest epoch it
  adopted;
- its **live runs**: which runs have processes, under which uid, at which
  command epoch.

The danger is that more than one leader can reach the same instance. A
deposed leader (a zombie) keeps its connection and keeps sending until the
runner drops it, and after a point-in-time restore a leader of another store
incarnation may reach an instance of the old store. Processes misbehave too:
a run's process keeps writing output after it was told to stop, and killing
it takes time.

## Adopting a term

```mermaid
stateDiagram-v2
    [*] --> Dialing: boot (incarnation and generation from the bootstrap token)
    Dialing --> Waiting: connected / hello
    Waiting --> Adopted: adopt at the boot incarnation, epoch >= adopted / kill runs below, adopted{}
    Waiting --> Dialing: adopt below the adopted epoch / close
    Waiting --> Exited: adopt of another incarnation / kill every run, exit 0
    Waiting --> Exited: refused (final) / kill every run, exit 0
    Waiting --> Dialing: refused notLeading / backoff
    Adopted --> Adopted: a higher adopt on a new connection / kill runs below, that connection commands
    Adopted --> Dialing: connection lost / keep runs for 2 x SILENCE_LIMIT
    Dialing --> Dialing: grace spent / kill every run
    Exited --> [*]
```

| State | Event | Guard | Next | Effect |
| --- | --- | --- | --- | --- |
| Dialing | connected | — | Waiting | send `hello` with the bootstrap token (no adoption yet) or the last session token, the adopted epoch and every live run |
| Waiting | `adopt` | incarnation = boot, epoch >= adopted | Adopted | adopted := epoch; this connection commands; every run below the epoch is killed and listed in `adopted.killed`; the egress policy, proxy and workload certificate take effect |
| Waiting | `adopt` | incarnation = boot, epoch < adopted | Dialing | close; nothing changes |
| Waiting | `adopt` | incarnation ≠ boot | Exited | kill every run; exit 0 (the sweep destroys the instance) |
| any | `refused` final (`foreignIncarnation`, `foreignGeneration`, `superseded`, `destroyed`) | — | Exited | kill every run; exit 0 |
| any | `refused` `notLeading`, `protocolMismatch`, `badCredential` | — | Dialing | redial after backoff |
| Adopted | connection lost or silent for `SILENCE_LIMIT` | — | Dialing | keep runs; start the grace of 2 x `SILENCE_LIMIT`, which only a successful `adopt` ends: a connection that says hello and is refused does not restart it |
| Dialing | grace spent | — | Dialing | kill every run |
| Adopted | a command on any other connection | — | Adopted | dropped |

The backoff between dials doubles from 250 ms to 30 s and starts over only
when a connection is adopted. A connection that says hello and is refused,
or one that only hears a keepalive, counts as a failed dial, so a runner the
leader keeps refusing slows down the same way as one that cannot connect
(`Dials` in `infrastructure/leader_socket.rs`).

## Runs

| Run | Event | Guard | Next | Effect |
| --- | --- | --- | --- | --- |
| — | `launch` | from the adopting connection, cmdEpoch = adopted, no live turn run, no snapshot under way, a free uid | Starting | fresh uid and HOME, native state copied in, `started` |
| — | `launch` | cmdEpoch < adopted | — | `launchRefused` `staleEpoch` |
| — | `launch` | a turn run is live or still being killed (its native home is not copied out yet) | — | `launchRefused` `busy` |
| — | `launch` | no uid free | — | `launchRefused` `userPoolExhausted` |
| Live | process output | run live at the adopted epoch | Live | `output` with the next seq; unacked grows |
| Live | process output | unacked past 4 MiB | Killing | kill the run |
| Live | `ack` | from the adopting connection | Live | unacked drops to what is after the ack |
| Live | `stop` | from the adopting connection, cmdEpoch = the run's | Killing | close input, wait the grace, `cgroup.kill` |
| Live | adopt of a higher epoch | run's cmdEpoch below it | Killing | `cgroup.kill` |
| Killing | process output | — | Killing | dropped |
| Killing | every process of the uid gone | — | Gone | copy out, uid back to the pool, `exited` |
| Killing | a process outlives the kill deadline | — | Gone, uid quarantined | copy out, `exited` with `cleanup.confirmed: false`; the uid stays out of the pool and snapshots are refused `busy` |
| Quarantined uid, no sweep under way | every tick | — | — | start one sweep of the uid |
| Quarantined uid, sweep under way | the sweep reports | — | — | confirmed: the uid returns to the pool; not confirmed: the next tick sweeps again |

A uid has at most one sweep under way. A sweep kills whatever holds the uid
when it lands, so a second sweep still sleeping when the first one frees the
uid would kill the next run given it.

A uid comes back to the pool only once no live process has it (zombies do not
count), so a new run never shares a uid with a process of an old one. The
native home `/var/lib/nessa/agents/<agent>` has one owner: a turn is refused
`busy` until the last turn is gone, copy-out included. A background task follows the
same rows with `startTask` and `taskEnded`; it holds the sandbox awake, is not
counted as the turn run for `busy`, and is killed on adopt like a run.

The uids split runs for cleanup and egress attribution, not for trust: every
run in one sandbox acts for the same conversation. So git trusts every
repository in the sandbox (`safe.directory = *`, in a system config the runner
writes and names through `GIT_CONFIG_SYSTEM`). The workspace is root-owned,
and a repository one run made is owned by that run's uid; without this git
refuses both to every later run. The config reaches only turns and tasks, not
the runner's own git.

`snapshot` is accepted only with no live run, task or process. Until it
answers, every `launch` is refused `busy`.

## Model coverage

[SandboxRunner.tla](../../tla/services/gateway/SandboxRunner.tla) follows one
instance with two runs and two uids. Leaders are the environment and the
model's adversary; each speaks over its own connection, adopt first. Three
scenarios are checked side by side:

- `term`: leaders 1 and 2 of the boot incarnation; 2 deposes 1, and 1 keeps
  sending.
- `foreign`: leader 1 of the boot incarnation and leader 3 of a restored
  store.
- `stream`: leader 1 only; outputs pile up until acked, and snapshots.
- `survive`: leader 1 only; a process may outlive its run's kill, and the
  runner sweeps its uid.

The leader-side view of adoption (which generation's runner the leader
accepts, sleep and wake) is [sandbox-lifecycle.md](sandbox-lifecycle.md); this
page is the runner's own machine, which that model abstracts as one step.

| Rule | Meaning |
| --- | --- |
| `AdoptOnlyBoot` | The runner adopts only the store incarnation it booted with. |
| `AdoptionNeverFalls` | The adopted epoch never goes down. |
| `NoLiveRunBelowAdopted` | No run below the adopted epoch is still live. |
| `LaunchOnlyAtAdopted` | Every launch happens at the adopted epoch. |
| `AtMostOneLiveRun` | At most one run is live at once. |
| `UidNeverShared` | A new run never gets a uid a process of another run still holds. |
| `HomeNeverShared` | A launch never starts while another run still owns the native home. |
| `SweepOnlyKillsTheGone` | A sweep never kills a process of a run that is not gone. |
| `OutputOnlyAtAdopted` | Every output frame sent belongs to a run at the adopted epoch. |
| `UnackedBounded` | A live run never holds more than the bound unacked. |
| `SnapshotQuiet` | No snapshot is taken while a process can still write the workspace. |

The model's runs are turns. Background tasks use the same uid rules and do
not own the native home, so `HomeHeldUntilGone` is the turn guard only.

The Rust reducer `nessa_sandbox_runner::domain::runner` is checked against
the same rules by `crates/nessa-sandbox-runner/tests/runner_machine.rs`, which
walks every sequence of events from a small alphabet to a fixed depth.

The walk also checks one rule the model leaves out, because the model has no
lost connection: `ResultsSurviveReconnect`. A run that ends at the adopted
epoch keeps its end frame (`exited`, `taskEnded` or `launchRefused`) and its
unacked output after it is gone, for the last `OWED_RUNS` runs. A
same-epoch adopt replays them before `adopted`, so a leader that reconnects
after a run ended while it was away learns its result. Nothing acks an end
frame, so the runner replays it on every same-epoch adopt, and the leader
takes a repeat as already known. An adopt at a higher epoch drops them: the
new term resumes such turns as successors (contract §10). The same holds for every frame
the leader records: `egressConnection` reports and snapshot results made
while no adopter is reachable are kept (the last `KEPT_REPORTS`) and sent on
the next adopt, before `adopted`. A frame the leader needs to route later
frames is never sent into the void: an MCP stand-in that connects while the
leader is away is refused, as a token or git credential mint is.

Two rules keep the adapters honest about the physical world. Every wait on a
process (its stop grace, its reaping, the end of its output) is bounded, and
when the bound passes the run is reported gone with `cleanup.confirmed:
false` instead of waiting for an event that may never come. The firewall is
default-deny for turn uids and for the runner uid: it names what may pass,
and drops every other packet whatever its protocol. A native home that still
exists when a turn is about to copy in, or when a snapshot starts, is one a
failed copy-out left behind: it is copied out first, and if that fails the
launch is refused `nativeStateCorrupt` and the snapshot fails, so the newest
transcript is never overwritten by an older stored one.

## Negative controls and witnesses

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `foreign` | A runner that adopts any store incarnation | `AdoptOnlyBoot` |
| `term` | A runner that adopts any epoch it is sent | `AdoptionNeverFalls` |
| `term` | A runner that adopts a new epoch but leaves older runs running | `NoLiveRunBelowAdopted` |
| `term` | A runner that takes a launch from any connection at any epoch | `NoLiveRunBelowAdopted` |
| `term` | A runner that launches while a run is live | `AtMostOneLiveRun` |
| `term` | A runner that frees a run's uid when it asks for the kill | `UidNeverShared` |
| `survive` | A runner that frees a uid when its run is gone though a process survived | `UidNeverShared` |
| `survive` | A runner that starts a sweep of a quarantined uid every tick | `SweepOnlyKillsTheGone` |
| `term` | A runner that takes a turn while the last one is still being killed | `HomeNeverShared` |
| `term` | A runner that sends whatever output a process writes | `OutputOnlyAtAdopted` |
| `stream` | A runner that keeps a run whatever it holds unacked | `UnackedBounded` |
| `stream`, one run (narrowed so every other rule is still checked under the cap) | A runner that snapshots while a process lives | `SnapshotQuiet` |
| `term` | Witness: a second leader's adopt is taken | `Witness` |
| `foreign` | Witness: the runner exits on a foreign incarnation | `Witness` |
| `stream` | Witness: a run is killed past the bound | `Witness` |
| `term` | Witness: a uid is used by two runs one after the other | `Witness` |
| `stream` | Witness: a snapshot is taken | `Witness` |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Adopt`: a leader of a restored store reaches an instance of the old store | `AdoptChecksIncarnation` | A runner that adopts any store incarnation | `AdoptOnlyBoot` |
| `Adopt`: a deposed leader's adopt arrives after the new leader's | `AdoptOnlyUp` | A runner that adopts any epoch it is sent | `AdoptionNeverFalls` |
| `Adopt`: a new leader adopts while the old leader's run is live | `KillOnAdopt` | A runner that adopts a new epoch but leaves older runs running | `NoLiveRunBelowAdopted` |
| `Launch`: a deposed leader keeps launching on its old connection | `LaunchAtAdoptedEpoch` | A runner that takes a launch from any connection at any epoch | `NoLiveRunBelowAdopted` |
| `Launch`: a launch arrives while a run is live | `OneLiveRun` | A runner that launches while a run is live | `AtMostOneLiveRun` |
| `Launch`: a new run starts while a killed run's processes still live | `UidHeldUntilGone` | A runner that frees a run's uid when it asks for the kill | `UidNeverShared` |
| `ReapPartial`: a process outlives the kill deadline | `HeldByProcesses` | A runner that frees a uid when its run is gone though a process survived | `UidNeverShared` |
| `SweepStart`: a survivor outlives one sweep while the next tick comes | `OneSweepInFlight` | A runner that starts a sweep of a quarantined uid every tick | `SweepOnlyKillsTheGone` |
| `Launch`: a turn arrives while the last turn is still being killed | `HomeHeldUntilGone` | A runner that takes a turn while the last one is still being killed | `HomeNeverShared` |
| `Output`: a process being killed keeps writing | `DropStaleOutput` | A runner that sends whatever output a process writes | `OutputOnlyAtAdopted` |
| `Output`: the leader stops acking while the process writes | `UnackedBound` | A runner that keeps a run whatever it holds unacked | `UnackedBounded` |
| `SnapshotStart`: a snapshot is asked while a process lives | `QuiesceForSnapshot` | A runner that snapshots while a process lives | `SnapshotQuiet` |
