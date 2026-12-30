---
id: gateway-project-services
title: A project's services
kind: statechart
status: implemented
sourceRevision: "0aab6f87ab8c52faa5d5a05b62b3e5955da807e8"
summary: A server an agent starts is kept by Shepherd, outlives the gateway and
  ends with its chat.
parent: gateway
sources:
  - design/features/gateway/running-services.md
  - crates/nessa-services-core/src/run.rs
  - crates/nessa-services/src/application/services.rs
  - crates/nessa-services/src/application/keeping.rs
  - crates/nessa-services-host/src/keeper.rs
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Stopping
    section: A wish to stop
  - diagram: 0
    node: Running
    section: When the gateway comes back
model:
  spec: tla/services/gateway/ProjectServices.tla
  config: tla/services/gateway/ProjectServices.cfg
modelCheck:
  sourceRevision: "0aab6f87ab8c52faa5d5a05b62b3e5955da807e8"
  checker: tlc-1.7.4
  date: 2026-12-30T08:35:22.459Z
  config: tla/services/gateway/ProjectServices.cfg
  modelDigest: 81a2d453d7f26e4be48c6290dac0d4d57efcb0973d4316eb886b608728cbe914
  states: 919
  held:
    - OneProgram
    - OverIsOver
    - StopIsKept
    - StoppedIsWritten
    - NoneAfterTheChat
  broke: []
  unchecked: []
---
# A project's services

An agent starts a server and the turn goes on. Shepherd keeps the program, and one task
in the gateway keeps the service: its name, its command, its run and what was asked of it.
The rules are in the [plan](../../../../design/features/gateway/running-services.md).

```mermaid
stateDiagram-v2
    [*] --> Starting: asked for, and written down
    Starting --> Running: Shepherd started it
    Starting --> Over: it could not start
    Running --> Over: it ended by itself
    Starting --> Stopping: asked to stop, or its chat is going
    Running --> Stopping: asked to stop, or its chat is going
    Stopping --> Stopping: it did not end in time
    Stopping --> Over: the program is gone
    Over --> Starting: started again, as the next run
```

`Over` stands for ended, failed and stopped, which differ only in what the person reads.
Whether the port answers is looked at and changes nothing else, so neither is modelled.

## A wish to stop

It is saved before anything is ended. A program that is still starting is ended as soon
as it can be, or never starts. A program that does not end in time stays in `Stopping`
and can be asked again. The chat can't go before that.

## A chat that goes somewhere else

A chat moves to another computer only while none of its services run, and starts none while
it moves. A start asks whether the chat still works here, in turn with every other start,
so none slips in after the answer. A chat that is found to have left has its services
stopped. A deleted chat has them stopped, and then removed with their logs.

## When the gateway comes back

Shepherd writes its own record before a program may run, so the next gateway finds each
one that runs by its name. It goes on under the same run, and a wish to stop is carried
out. One that is not found is over. Nothing is started again.

In an update the old gateway may still hold the program for a moment, and may still be
asked to stop it. The next one waits, and reads what is saved again once it has the
program. That decides, not what it read when it came up. A stop it was asked for itself
while it waited is kept too.

## When the end can't be written down

The program is gone, so the window says so. The end stays in memory and is written as soon
as it can be, before anything else about that service. Until then a stop does not answer
that it is stopped, and the service can't be started again or removed.

## Late reports

Each start is the next run. What an older run reports is dropped, so an exit that is
heard late can't end the service that took its place.

## What the model covers

Two runs of one name, one chat, and a gateway that may go twice at any step. What is saved
and what the gateway knows are kept apart, the end may fail to be saved, and a stop may come
to either gateway while the next one waits. It holds that
one name never has two programs, that nothing runs which is shown as over, that a wish to
stop is never lost, that no stop is answered as stopped before that is saved, and that nothing runs for a chat that is gone. It does not cover how
long anything takes, what a program starts in a group of its own, or a chat that moves.
The tests of `spec_services_012` cover the move.
