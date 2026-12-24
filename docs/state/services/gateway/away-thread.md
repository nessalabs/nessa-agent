---
id: gateway-away-thread
title: A thread on another machine
kind: statechart
status: implemented
parent: gateway
summary: A thread's files go to its machine before a turn and come home after
  it. Its machine rests when idle, and goes once the thread is done and its
  files are home.
sources:
  - crates/nessa-away-core/src/lib.rs
  - crates/nessa-away/src/application/keeper.rs
  - crates/nessa-away/src/application/steps.rs
sourceRevision: "710371a7caf9ce2a5a44bd9e5db95b524c7414b1"
diagramLinks: {}
model:
  spec: tla/services/gateway/AwayThread.tla
  config: tla/services/gateway/AwayThread.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T02:50:02.640Z
  config: tla/services/gateway/AwayThread.cfg
  modelDigest: 65a936ba1254a88fbd55fe5ca8f327937dbeaa77d54cb6dff921c86af460ecde
  states: 1224
  held:
    - TypeOK
    - NeverMoreThanAllowed
    - NothingRunsUnseen
    - WorksOnTheLatest
    - WorkIsNeverDeleted
    - NeverStoppedAtWork
    - HomeIsTrue
    - DoneMachineGoes
  broke: []
  unchecked: []
---
# A thread on another machine

One chart follows one thread whose turns run on another machine. The thread's
away record is saved before each step it names. A thread does one step at a time.

## The files

```mermaid
stateDiagram-v2
    [*] --> Home
    Home --> Going: a turn runs and the machine is up
    Going --> There: the folder there is open
    There --> There: the agent works
    There --> Returning: no turn runs there any more
    Returning --> Home: the folder here is open
    Going --> Home: these files can't be moved
    Returning --> There: a file changed on the way
    Going --> Home: the person deleted the machine
    There --> Home: the person deleted the machine
    Returning --> Home: the person deleted the machine
```

Which of the two folders is open changes in one step, which the folder move
decides and saves. The record follows it: `Going` and `Returning` mean that it
may have been decided or not, so the same move is asked for again until it
answers.

## The machine

```mermaid
stateDiagram-v2
    [*] --> NotHeld
    NotHeld --> Held: there is room under the maximum
    Held --> Running: made for the first turn
    Running --> Stopped: idle, or files that can't come home yet
    Stopped --> Running: a turn, or files that must come home
    Running --> Deleted: the thread is done, and the files are home
    Stopped --> Deleted: the thread is done, and the files are home
    Deleted --> NotHeld: saved
```

`Held` is the record's word, and is what counts against the maximum. `Running`,
`Stopped` and `Deleted` are the cloud's facts, which `CloudBoxes` owns. A machine
that a person made has no such chart here: a thread only uses it.

When the files can't come home, the machine stops between tries and wakes for the
next one. Its disk keeps them.

## Example: the computer restarts in the middle of a turn

The record says `There`, with the turn that runs there. After the restart no turn
runs here. Nessa stops the one there, saves `Returning` and carries the files
home. The thread's own retry then sends the message again, and the files go back
as they came.

## Rules

| Rule | Meaning |
| --- | --- |
| `NeverMoreThanAllowed` | There are never more machines than the maximum. |
| `NothingRunsUnseen` | A machine that exists is held by a record. |
| `WorksOnTheLatest` | The agent there works only while the newest files are there. |
| `WorkIsNeverDeleted` | Nessa deletes no machine that has files which aren't here. Only a person's own removal gives them up. |
| `NeverStoppedAtWork` | No machine is stopped under a turn. |
| `HomeIsTrue` | A turn that ends with its files home has the newest files here. |
| `DoneMachineGoes` | A done thread always has a step that brings its machine closer to its end. |

## Scenario

Two threads and room for one machine. A turn can be cut off at any point, by Stop
or a restart. A person can delete a machine at any point. A thread can be closed
and written to again. `Scope` stops a run at the first state that broke a rule. It
cuts nothing off the design itself, where no such state is reached.

## Negative controls

| Control | Breaks |
| --- | --- |
| Take a machine without asking for room | `NeverMoreThanAllowed` |
| Let go of the machine before it is deleted | `NothingRunsUnseen` |
| Start the agent before the files arrived | `WorksOnTheLatest` |
| Delete the machine of a done thread without its files | `WorkIsNeverDeleted` |
| Stop a machine while the turn runs | `NeverStoppedAtWork` |
| Save "home" before the files came | `HomeIsTrue` |
| Never bring files home without a turn | `DoneMachineGoes` |

## Left out of the model

What the folder move does with each file is [its own model](https://github.com/nessalabs/workspace-sdk/blob/main/docs/state/folder-move.md).
How a cloud answers is [the machine of a Cloud Box](cloud-box-machine.md).
