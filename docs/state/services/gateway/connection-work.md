---
id: connection-work
title: Keep work with the connection it belongs to
kind: statechart
status: implemented
sourceRevision: a3a09f11bdd91938b5041aadf85b6dfe33ae94d8
parent: gateway
summary: An area hears that a connection opened, tells it events in order, and
  lets go of everything it kept when the connection and its last handler have
  ended.
sources:
  - crates/nessa-gateway-frame/src/connection.rs
  - crates/nessa-gateway-desk/src/terminal/hub.rs
  - crates/nessa-gateway-desk/src/terminal_methods/connection.rs
  - crates/nessa-gateway-desk/src/terminal/view_queue.rs
  - crates/nessa-gateway/src/product/socket.rs
  - crates/nessa-gateway/src/product/socket/connection_work.rs
  - docs/state/tla/services/gateway/ConnectionWork.tla
model:
  spec: tla/services/gateway/ConnectionWork.tla
  config: tla/services/gateway/ConnectionWork.cfg
  steps:
    Open: The socket opens and each area keeps something for this connection.
    Start: A handler starts and asks the area what it keeps for this connection.
    Watch: The handler asks for events, such as a terminal's output.
    Happens: Something happens that the connection should hear of.
    Tell: The area hands its oldest event to the socket, once there is room.
    Write: The socket writes its oldest event.
    End: The connection ends. The socket takes no more events for it.
    Closed: The socket stops writing.
    Finish: The handler ends.
diagramLinks: {}
modelCheck:
  sourceRevision: "a3a09f11bdd91938b5041aadf85b6dfe33ae94d8"
  checker: tlc-1.7.4
  date: 2026-12-23T16:30:48.803Z
  config: tla/services/gateway/ConnectionWork.cfg
  modelDigest: ff2f4f8238c289a6b3f0c4d2524054ea875e844a40d1765832b24f9600d7333d
  states: 608
  held:
    - TypeOK
    - OnlyItsOwn
    - HoldersKeepIt
    - InOrder
    - NoneLostUnknown
    - Bounded
    - NothingLeftBehind
    - NothingAfterTheEnd
  broke: []
  unchecked: []
---
# Keep work with the connection it belongs to

Some methods belong to the connection they came in on. `terminals.attach` starts
output that only this window may get, and that stops when the window goes. This
page follows what an area keeps for one connection, from the moment the socket
opens until nothing of it is left. The socket tells
every area of every connection. Terminals, windows and live documents keep
something for one. How a request is allowed and
answered is
[Carry one request through the gateway](gateway-call.md).

```mermaid
stateDiagram-v2
    [*] --> Kept: connection opens / keep something for it
    Kept --> Kept: event happens / tell it when there is room
    Kept --> Gone: connection ends [no handler holds it] / let go
    Kept --> Held: connection ends [a handler still holds it] / forget its id
    Held --> Gone: the last handler ends / let go
    Gone --> [*]
```

```mermaid
sequenceDiagram
    participant W as Window
    participant S as Socket
    participant A as Area
    W->>S: connect
    S->>A: connection 7 opened for this person
    A-->>S: a guard to drop when it ends
    W->>S: show terminal T
    S->>A: handler starts, on connection 7
    A->>S: output of T, waits when there is no room
    S->>W: output of T
    W--xS: the window closes
    S->>A: drops the guard
    Note over A: nothing kept for 7, output stops
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the connection is open, and its id | The socket |
| What waits to be written, how much, and the event numbers | The socket |
| What is kept for a connection, and until when | `PerConnection` in the frame |
| Which events to tell, and which were skipped | The area |
| Whether a person may do something | Cedar, asked for each request. The area gets no session to decide with |

## What each event does

| Event | While open | After it ended, a handler still runs | After both ended |
| --- | --- | --- | --- |
| A handler starts | It gets what is kept | It finds nothing and refuses | The same |
| A handler asks for events | They start | They start, and stop with the handler | Can't occur |
| Something happens | It waits its turn. With no room in the area, the area notes that it skipped it | Written to nobody | Can't occur |
| No room on the socket | The area waits with its event | The wait ends and says the connection is gone | Can't occur |
| A handler breaks | Its request is answered with an error, and the connection goes on | No effect | Can't occur |
| The sign-in ends | The socket ends the connection by its own rule | No effect | No effect |
| The area breaks while it is told of a connection or lets go of it | The other areas are still told. This area keeps nothing, so its methods refuse | The other areas still let go, and the socket closes | No effect |
| The gateway stops | Each connection ends | The handler ends with the process | No effect |

## Rules the model holds

- `OnlyItsOwn`: a connection hears only what its own requests asked for. This is
  why an id is never used twice: a late handler would find the next connection.
- `InOrder`: events are written in the order they happened.
- `NoneLostUnknown`: while the connection is open, each event is written, on its
  way, or known to the area as skipped.
- `Bounded`: neither the area nor the socket holds more than it has room for.
- `NothingLeftBehind`: once the connection and its handlers ended, the area
  keeps nothing for it.
- `HoldersKeepIt`: what a running handler started stays until that handler ends,
  also when the connection or another of its handlers ends first.
- `NothingAfterTheEnd`: a connection that ended is told nothing more. While it
  closes, the socket may still write what it had already taken.

An event may be written before the answer to the request that caused it. Neither
the model nor the code promises an order between the two. A view's output is safe,
because the client makes room for it before it asks. A list is not: an answer that
is older than the news has to be dropped by the client. When a slow connection is ended
is the socket's rule and is not modelled: here a connection may end at any time.
Neither is an area that never tells what it has.

The events in the model are one stream, such as one view's output. "The list
changed" is different: only the newest counts, so several become one, and it may
pass output that waits. What a view hears last, that the terminal helper ended, is
kept outside the queue when the queue is full and is told after everything in it.
A view that is shown again no longer hears its old ending.

The model has two cases, since they do not touch. One is about whose work it is
and how long it stays: two connections, open together or one after the other, and
three handlers, two of them on the same connection. The other is about events on
their way: one connection, three events, room for two in the area and for one on
the socket.
