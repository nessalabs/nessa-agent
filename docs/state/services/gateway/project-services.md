---
id: gateway-project-services
title: A project's services
kind: statechart
status: implemented
sourceRevision: "b46971f53b23a01563762e0cd88d9761d99bba18"
summary: A server an agent starts is kept by Shepherd, outlives the gateway and
  ends with its chat.
parent: gateway
sources:
  - design/features/gateway/running-services.md
  - crates/nessa-services-core/src/run.rs
  - crates/nessa-services/src/application/services.rs
  - crates/nessa-services/src/application/keeping.rs
  - crates/nessa-services/src/application/slot.rs
  - crates/nessa-services-host/src/store.rs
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
  date: 2026-12-30T08:52:34.886Z
  config: tla/services/gateway/ProjectServices.cfg
  modelDigest: 94c2d903a93cc664fd3842ee55df2400b50ec4ad28bc358e29b7ea7259fcb449
  states: 887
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

One gateway at a time has the services. It holds a lock beside their file for as long as
any of its work may still write, so in an update the next one reads what is saved only when
nothing of the old one is left. Shepherd may still say that a program is held. The gateway
then tries again, and a stop it is asked for meanwhile is carried out once it has the program.

## When the end can't be written down

The program is gone, so the window says so. The end stays in memory and is written as soon
as it can be, before anything else about that service. Until then a stop does not answer
that it is stopped, and the service can't be started again or removed.

## A name used again

What is written down names the service itself, not only its chat and name. One made under
the name of a removed one starts again at its first run, and is another service in the
record. A refused start names no service when there was none of that name.

## Late reports

Each start is the next run. What an older run reports is dropped, so an exit that is
heard late can't end the service that took its place.

## What the model covers

Two runs of one name, one chat, and a gateway that may go twice at any step. What is saved
and what the gateway knows are kept apart, the end may fail to be saved, and a stop may come
while the next gateway takes its programs back. It holds that
one name never has two programs, that nothing runs which is shown as over, that a wish to
stop is never lost, that no stop is answered as stopped before that is saved, and that nothing runs for a chat that is gone. It does not cover how
long anything takes, what a program starts in a group of its own, or a chat that moves.
The tests of `spec_services_012` cover the move.
