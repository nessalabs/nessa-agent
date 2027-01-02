---
id: gateway-turn-sharing
title: Whose change it was, in a copy two chats share
kind: statechart
status: implemented
parent: gateway
summary: A turn that was alone in the chat's own copy owns every change in it.
  As soon as another chat's agent may have worked there, it owns only the files
  its agent reported.
sources:
  - design/features/gateway/turn-changes.md
  - crates/nessa-changes/src/application/turns.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/TurnSharing.tla
  config: tla/services/gateway/TurnSharing.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2027-01-02T08:22:16.286Z
  config: tla/services/gateway/TurnSharing.cfg
  modelDigest: 04003dd0e3adf22961d50b746b9fb1da6a0363b1bba566406f25868ca6b898d5
  states: 384
  held:
    - TypeOK
    - NothingOfOthers
    - AloneIsAlone
  broke: []
  unchecked: []
---
# Whose change it was, in a copy two chats share

A chat and its threads can work in one copy of a project. [Keeping a turn](turn-snapshots.md)
compares the files before and after it. That is the turn's own work only when nobody
else's agent ran there meanwhile.

```mermaid
stateDiagram-v2
    [*] --> Starts: a message is sent
    Starts --> Alone: the agent runs, and nobody else's does here
    Starts --> Beside: the agent runs, and another chat's does too
    Alone --> Beside: another chat's agent starts here
    Alone --> Beside: Nessa stopped, and Git shows another turn from that time
    Alone --> Beside: where another running turn works is not known
    Alone --> OwnsAll: the turn is kept
    Beside --> OwnsReported: the turn is kept
    OwnsAll --> [*]
    OwnsReported --> [*]
```

Where a turn works takes a moment to read, and its agent can start before that is known.
So a turn is listed as running from the first moment, without a place. A turn that ends
meanwhile waits two seconds for the place. Then it counts as having had company, and so
does the one without a place.

In a project folder, where the person works too, a turn never owns more than what its
agent reported.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingOfOthers` | A turn that owns every change had no other chat's agent writing beside it. |
| `AloneIsAlone` | A turn is only limited to its reported files when another chat sent a message too. |

## Scenario

Two chats with one turn each, in one copy. Each place can become known at any moment, also
after the agent started. Nessa stops once and forgets what it saw.

Nessa stops only when the start of every running turn has been written. A turn without one
leaves nothing in Git, so nobody could know of it afterwards. This is assumed, not checked.

## Negative controls

| Control | Breaks |
| --- | --- |
| Count a turn as alone without asking where the other one works | `NothingOfOthers` |
| Forget a turn that was kept before the other one's folder was known | `NothingOfOthers` |
| Trust what was seen in memory after Nessa stopped | `NothingOfOthers` |
