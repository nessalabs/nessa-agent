---
id: gateway-away-place
title: The place of a thread on another machine
kind: statechart
status: implemented
parent: gateway
summary: A thread's place is made before the thread. One that no thread came to
  is taken back, and a thread that was given a place never runs here.
sources:
  - crates/nessa-away-core/src/lib.rs
  - crates/nessa-away/src/application/aways.rs
  - crates/nessa-away/src/application/keeper.rs
sourceRevision: "1ae2ffd364c7be9648cc5fdbbda5f408a97fafd8"
diagramLinks: {}
model:
  spec: tla/services/gateway/AwayPlace.tla
  config: tla/services/gateway/AwayPlace.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-24T04:10:51.660Z
  config: tla/services/gateway/AwayPlace.cfg
  modelDigest: f65bd81f1853b9dc3ea4dfaf358fed0bcc2d76f1f3f7d59fec5c056a878fce18
  states: 41
  held:
    - TypeOK
    - NeverHere
    - OnlyWholePlaces
    - UnusedPlaceGoes
  broke: []
  unchecked: []
---
# The place of a thread on another machine

A place is a folder, a branch, and room for one machine. It is made before its
thread, so that a refusal can reach the agent that asked. The thread can still
fail to be made after that, and then nobody uses the place.

```mermaid
stateDiagram-v2
    [*] --> Making: an agent asks
    Making --> Ready: the folder and the branch are there
    Making --> Leaving: it was never finished
    Ready --> Leaving: two minutes passed and there is no thread
    Leaving --> Gone: the folder and the branch are deleted
    Gone --> Making: the agent asks again
```

Only `Making` and `Ready` count against the maximum of machines. `Leaving` is saved
before anything is deleted. `Gone` stays in the record for good: a thread whose
making was held up that long finds it, and is refused with a reason. Without it,
that thread would look like any other and would run on this computer.

When the thread's making fails right away, nothing can still be making it, so its
place is taken back at once and no record is left.

What happens to the machine and the files of a thread that runs is
[another page](away-thread.md).

## Rules

| Rule | Meaning |
| --- | --- |
| `NeverHere` | A thread that was asked for elsewhere never runs on this computer. |
| `OnlyWholePlaces` | No thread runs in a place whose folder is gone. |
| `UnusedPlaceGoes` | A place without a thread always has a step that brings it closer to its end. |

## Scenario

One place and one thread. The keeper can look at any moment, and the time between
any two steps can be longer than two minutes, as when a laptop sleeps. The agent
can ask again after a refusal.

## Negative controls

| Control | Breaks |
| --- | --- |
| Forget a place once it is taken back | `NeverHere` |
| Delete the folder before saving that the place goes | `OnlyWholePlaces` |
| Leave a place that was never finished alone | `UnusedPlaceGoes` |
