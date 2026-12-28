---
id: gateway-agent-runtime-update
title: Update an agent's CLI from Nessa
kind: statechart
status: implemented
summary: "agents.updateRuntimes has each agent's own program bring itself up to
  date: one update per agent, one updater at a time, recorded before it runs and
  again once HostRuntimes has looked at the program afterwards. The mark on the
  agent's status says how it goes and is always taken off."
parent: gateway-agent-runtime-status
sources:
  - crates/nessa-gateway-machines/src/agents/application/runtime_updates.rs
  - crates/nessa-gateway-machines/src/agents/application/local_host_runtimes.rs
  - crates/nessa-gateway-machines/src/agents/domain/runtime_resolution.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/runtime_probe.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/update_audit.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentRuntimeUpdate.tla
  config: tla/services/gateway/AgentRuntimeUpdate.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-28T22:30:03.643Z
  config: tla/services/gateway/AgentRuntimeUpdate.cfg
  modelDigest: 5092ef1ee9fb180843bb5e96d883d4bbd7df00c292491c4fcb0c86ea2d4de181
  states: 873
  held:
    - TypeOK
    - OneUpdaterAtATime
    - RecordedBeforeItRuns
    - RunsOnlyWhatIsWanted
    - NoUpdaterWithoutOwner
    - RunningOnlyWhileItRuns
    - UpdatedMeansFoundReady
    - UpdatedMeansRecorded
    - Witness
  broke: []
  unchecked: []
---
# Update an agent's CLI from Nessa

The primitive is small: an agent's own program can bring itself up to date.
The catalog says with which arguments (`update` in `runtimes.json`), and
HostRuntimes says which program and whether there is a version to go to.
`agents.updateRuntimes { agent?, requestId }` under `agents.manage` starts it
for one agent or for every agent that can be updated, and answers at once with
the generation each update began at. How it goes is read where everything else
about the program is read: the `update` mark of the agent's status.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Free
    Free --> Queued: update asked for [a version to go to] / record the request, mark running
    Free --> Free: request not recorded / mark not_recorded, run nothing
    Queued --> Updating: its turn [still the same program, version and target] / run the program's own updater
    Queued --> Looking: its turn [a pin, a catalog or a new file changed that] / run nothing
    Updating --> Looking: it ends, or its time is up / HostRuntimes generation + 1
    Looking --> Recording: the program is looked at again
    Recording --> Free: outcome recorded / take the mark off, or say what went wrong
    Recording --> Free: outcome not recorded / mark not_recorded
    class Free start
    class Queued waiting
    class Updating working
    class Looking working
    class Recording working
~~~

## What can be updated

| The program Nessa found | What happens |
| --- | --- |
| Ready, too old or a blocked version, below the newest version Nessa supports | it updates itself: to the newest there is, or to an exact version where the catalog sets an upper limit and the updater takes one |
| At or above that limit, or with a limit its updater can't aim at | nothing. An update never goes back and never leaves what Nessa supports |
| Missing, unusable, hidden behind an older copy, or still being looked for | nothing. The status says what to do |
| Provided by this workspace | `agent_runtime_managed` |

## The mark

| `update` | Meaning |
| --- | --- |
| absent | nothing to update |
| `possible` | an update can be asked for |
| `running` | asked for and not over yet, also while it waits for another agent's |

| `updateTrouble` | Meaning |
| --- | --- |
| absent | the last update ended well, or there was none |
| `failed` | the updater failed or did not run, or the gateway stopped while it ran |
| `timed_out` | the updater was stopped after ten minutes with everything it started |
| `not_enough` | the updater ended well and the program still can't be used |
| `not_recorded` | a record could not be written |

The two are apart because one does not follow from the other: an updater that
removed the program and then failed leaves trouble to tell and nothing to
update.

The next look at the program (Re-check, a new pin, a restart) takes a mark of
trouble off, because the status then speaks for itself.

## What it does to chats

Nothing. A running chat keeps the process it has; the next one starts the new
program, which was checked like any other
([launch](host-agent-runtime-launch.md)). There is no fence: an agent that is
opened while its program is replaced is refused by the identity check when the
file is not the one that was looked at, and looked at again.

## How the updater runs

It gets the environment an agent is launched with, without credentials, the
person's own folder and no input to read. It has ended when the processes it
started have ended too, so it never overlaps the
next agent's updater; what is left when its time is up is stopped and told as
`timed_out`. One that asks a question
gets no answer and ends, or is stopped.

## What the record says

`updated` only when the same program has another version than before;
`unchanged` when it has the same one (it was up to date, or did nothing);
`another_program` when a pin moved the agent to another copy meanwhile;
`not_run` when nobody wanted it any more at its turn;
otherwise the trouble. The updater's own end is recorded beside it, with
`not_wanted` for an update that did not run at its turn and `interrupted` for
one the gateway stopped. What was found afterwards is left out when nothing
was looked at again. A gateway that stops or restarts itself takes no new
update, stops the ones it has and records them before it goes.

## Rules

| Rule | Invariant |
| --- | --- |
| RUNUPD-024 One updater runs at a time, and one per agent | `OneUpdaterAtATime` |
| RUNUPD-024 An updater runs only after its request was recorded | `RecordedBeforeItRuns` |
| RUNUPD-023 An update that nobody wants any more when its turn comes does not run | `RunsOnlyWhatIsWanted` |
| RUNUPD-025 No updater runs on after the gateway that started it stopped or restarted itself | `NoUpdaterWithoutOwner` |
| RUNUPD-025 The running mark is there exactly while the update is, also when its task dies | `RunningOnlyWhileItRuns` |
| RUNUPD-025 An update counts as done only when the program was looked at again and is ready | `UpdatedMeansFoundReady` |
| RUNUPD-025 An update counts as done only once that is recorded | `UpdatedMeansRecorded` |

Bounds: two agents, two presses, one failure (a record that can't be written,
or a task that dies) and one stop. A restart forgets the marks, and the
start looks at every program. An updater that outlives a gateway that was
killed is not modelled: it can end after that look, and the identity check
notices the new file at the next launch.
