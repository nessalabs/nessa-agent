---
id: "client-call"
title: "One call across a lost connection"
kind: "statechart"
status: "proposed"
summary: "A call tells its caller one thing, repeats only when the contract
  allows, and says whether the work may have been done."
parent: "client"
sources:
  - "packages/nessa-client/src/domain/model/call.ts"
  - "packages/nessa-client/src/domain/model/call.test.ts"
  - "packages/nessa-client/src/application/managed-session.ts"
  - "packages/nessa-client/src/transport/wire-session.ts"
diagramLinks: {}
model:
  spec: tla/services/client/Call.tla
  config: tla/services/client/Call.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:04:21.285Z
  config: tla/services/client/Call.cfg
  modelDigest: f431fe77373aee4a9c0ebd134915e0cdb23a14a702ddd18711fe40199b84fbc8
  states: 872
  held:
    - TypeOK
    - ToldOnce
    - RepeatsAreBounded
    - OnceIsSentOnce
    - DoneOnce
    - NoMeansNotDone
    - AnsweredMeansDone
    - RepeatsStayOnOneGateway
  broke: []
  unchecked: []
---
# One call across a lost connection

A caller asks for one thing and is told one thing: an answer, a refusal, or that the call failed. When the connection drops after the request was sent, nobody on this side knows whether the gateway did the work. The contract says what may happen next. A method marked `safe` or `remembered` is sent again on the next connection, with the same request ID. A method marked `once` is not.

Each failure says whether the work may have been done. `no` is a promise: nothing was done and nothing still will be. `unknown` means it may have been.

This chart follows one call. [Managed connection](connection.md) owns reconnecting, and is the only thing that opens a connection. [Wire requests and command uncertainty](commands.md) covers the older calls that a caller retries by hand.

```mermaid
stateDiagram-v2
    [*] --> Sent: Call [connected]
    [*] --> Ended: Call [not connected] / failed, no
    Sent --> Ended: Answer for the newest send
    Sent --> Ended: Refusal / keeps no only on the first send
    Sent --> Waiting: Connection lost [may repeat and sends remain]
    Sent --> Ended: Connection lost [otherwise] / unknown
    Waiting --> Sent: Connected to the same gateway / send again, same request ID
    Waiting --> Ended: Connected to another gateway, or closed for good / unknown
    Sent --> Ended: Cancelled or out of time / unknown
    Waiting --> Ended: Cancelled or out of time / unknown
    Ended --> [*]
    note right of Ended
        The first ending wins. Later answers,
        cancels and timers do nothing.
    end note
```

## Events and order

| Event | Not started | Sent | Waiting for a connection | Ended |
| --- | --- | --- | --- | --- |
| Call, connected | send it | | | |
| Call, not connected | fail, `no` | | | |
| Answer to the newest send | | answered | | nothing |
| Answer to an earlier send | | nothing | nothing | nothing |
| Refusal | | refused: what the gateway said, but `unknown` once there was an earlier send | | nothing |
| Connection lost | | wait if it may repeat, otherwise fail | nothing | nothing |
| Connected, same gateway and person | | | send again | nothing |
| Connected, another gateway or person | | | fail | nothing |
| Closed for good | | fail | fail | nothing |
| Cancelled, or out of time | nothing sent: fail, `no` | fail | fail | nothing |

A method that changes nothing always says `no`. The time limit covers the whole call, waits and repeats included.

## Why a refusal can still be unknown

Say a rename is sent, the connection drops, and the rename is sent again. The second send is refused because the name has already changed. The gateway is right that this send did nothing. The first one did the work. So after an earlier send went unanswered, a refusal is reported as `unknown`.

## Model coverage

Direct model: one call of each kind (`read`, `safe`, `remembered`, `once`), at most two sends, one connection at a time that can drop, come back to the same or another gateway, or close for good. The gateway can finish a send after its connection is gone. Cancelling and running out of time can come at any moment after sending.

The finite model checks safety only. It leaves out backoff timing, message size, unreadable answers and other calls on the same connection. It assumes that the gateway keeps the promise behind `remembered`, also after a restart, and that the same person is signed in when the gateway is the same. A `safe` call can be done twice; that both end the same is the contract's promise and is not checked here. In particular, a late first send can still land after a different, newer change.

Negative controls are in `scripts/state-docs/probes/client-call.mjs`.
