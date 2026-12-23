---
id: "client-call"
title: "One call across a lost connection"
kind: "statechart"
status: "implemented"
summary: "A call tells its caller one thing, repeats only when the contract
  allows, and says whether the work may have been done."
parent: "client"
sources:
  - "packages/nessa-client/src/domain/model/call.ts"
  - "packages/nessa-client/src/domain/model/call.test.ts"
  - "packages/nessa-client/src/application/calls.ts"
  - "packages/nessa-client/src/application/calls.test.ts"
  - "packages/nessa-client/src/application/calls-connection.test.ts"
  - "packages/nessa-client/src/application/managed-session.ts"
  - "packages/nessa-client/src/application/page-session.ts"
  - "packages/nessa-client/src/transport/wire-session.ts"
diagramLinks: {}
model:
  spec: tla/services/client/Call.tla
  config: tla/services/client/Call.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T08:50:55.500Z
  config: tla/services/client/Call.cfg
  modelDigest: 385dac80ff46901c75eef5e5b3efcb021533d72af61de39313ab03b54a55c514
  states: 1394
  held:
    - TypeOK
    - ToldOnce
    - RepeatsAreBounded
    - OnceIsSentOnce
    - DoneOnce
    - NoMeansNotDone
    - AnsweredMeansDone
    - RepeatsStayOnOneGateway
    - EndedByTheNewestSend
    - UnknownNeedsASend
    - RefusedOnlySendSaysNo
  broke: []
  unchecked: []
---
# One call across a lost connection

A caller asks for one thing and is told one thing: an answer, a refusal, or that the call failed. When the connection drops after the request was sent, nobody on this side knows whether the gateway did the work. The contract says what may happen next. A method marked `safe` or `remembered` is sent again on the next connection, with the same request ID. A method marked `once` is not.

Each failure says whether the work may have been done. `no` is a promise about this call: none of its sends did anything, and none still will. If the caller already used the same request ID in an earlier call, it says nothing about that one. `unknown` means it may have been.

This chart follows one call. [Managed connection](connection.md) owns reconnecting, and is the only thing that opens a connection. [Wire requests and command uncertainty](commands.md) covers the older calls that a caller retries by hand.

```mermaid
stateDiagram-v2
    [*] --> Sent: Call [connected]
    [*] --> Ended: Call [not connected] / failed, no
    Sent --> Ended: Answer for the newest send
    Sent --> Ended: Refusal / keeps no only on the first send
    Sent --> Ended: First send never left / failed, no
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

## Who does what

`domain/model/call.ts` decides, and `application/calls.ts` carries it out: it sends, listens, keeps the time limit and gives everything back when the call ends. It is the only file that sends a request again. It looks at the managed connection through the `Connection` port, and a wire session does the sending and matches answers to sends.

A plugin's page has the same calls over its own `Connection`, `application/page-session.ts`, which hands each send to the window. It is connected until it closes for good, so a page never waits. When the plugin's session with the gateway closed, the window answers `app_session_closed`, and `application/page-link.ts` tells the call that its connection was lost, or that nothing was sent if the window says so. A repeat goes out at once, and the window opens the next session for it. While the window itself reconnects it answers `unavailable`, which is a refusal and says whether the call may have been done.

Around the model:

- A method the contract has no entry for counts as `once` and as changing something. The entries are in the generated `product-method-rules.ts`.
- A method whose request may be sent again keeps a copy of its parameters from the start, so a caller who changes them later doesn't change the repeat.
- A request that can't be written as JSON, or a time limit that isn't more than zero, is a mistake in the caller's code. The caller gets that error itself when the request is written, and nothing is sent.
- Some methods have a field called `requestId` that names an earlier request to look up. Those keep it as a field. Only where the contract says the ID is the call's own does it move to the options, where the client makes one if the caller gives none.
- A call that ended may still get its answer. The wire session drops it, and keeps the run ID of the newest 256 forgotten large reads, so their late answers don't count as oversized and close the connection.

## Events and order

| Event | Not started | Sent | Waiting for a connection | Ended |
| --- | --- | --- | --- | --- |
| Look: connected, same gateway and person | send it | nothing | send again | nothing |
| Look: connected, another gateway or person | send it | nothing | fail | nothing |
| Look: no connection now | fail, `no` | nothing | nothing | nothing |
| Look: closed for good | fail, `no` | nothing | fail | nothing |
| News of an earlier send | | nothing | nothing | nothing |
| Newest send: answered | | answered | nothing | nothing |
| Newest send: refused | | refused: what the gateway said, but `unknown` once there was an earlier send | nothing | nothing |
| Newest send: its connection was lost | | wait if it may repeat, otherwise fail | nothing | nothing |
| Newest send: no connection took it | | first send: fail, `no`. A repeat: as lost | nothing | nothing |
| Newest send: too large to leave | | fail | nothing | nothing |
| Newest send: the answer can't be read | | fail | nothing | nothing |
| Cancelled, or out of time | fail, `no` | fail | fail | nothing |

A failure says `unknown` once a request that changes something was handed to a connection, and `no` before that. A method that changes nothing always says `no`. The time limit covers the whole call, waits and repeats included.

A waiting call looks at the connection as it is. It doesn't wait for the moment of reconnecting, because the new connection can be up before the call has heard that the old one was lost. All news carries the number of the send it is about, so a late or repeated signal from an old connection does nothing.

## Why a refusal can still be unknown

Say a rename is sent, the connection drops, and the rename is sent again. The second send is refused because the name has already changed. The gateway is right that this send did nothing. The first one did the work. So after an earlier send went unanswered, a refusal is reported as `unknown`.

## What `safe` has to mean

A first send can still finish on the gateway after its repeat was answered. If somebody made a newer change in between, a plain setter would undo it. So `safe` covers only reads, changes guarded by `ifRevision`, and ending one thing whose ID is never used again. A plain setter is `once`. One negative control marks it `safe` and the model catches it.

## Model coverage

Direct model: one call of each kind (`read`, `safe`, `remembered`, `once`), at most two sends, and one connection at a time that can drop, come back to the same or another gateway, or close for good. A connection can be lost, and another one be up, before the call hears of it. The gateway can finish a send after its connection is gone. The caller can stop the call at any moment. Cancelling and running out of time are one step in the model.

The finite model checks safety only. That a time limit ends the call from every state, that a waiting call ends when the connection closes for good, and that a repeat can be answered are checked by exploring the TypeScript step with three sends. One test per cell of the table above pins what the caller is told, also when old news comes again. The model leaves out backoff timing, a request that is too large, unreadable answers and other calls on the same connection. It counts work as done in one step, so two sends of one `remembered` request running side by side on the gateway are the gateway's to keep apart. It assumes that the gateway keeps what it remembers, also after a restart, and that a new connection to the same gateway signs in the same person or is treated as another one.

Negative controls are in `scripts/state-docs/probes/client-call.mjs`. An independent reviewer read the first version against the client on 2026-12-23. That version lost calls to late signals from an old connection, had no event for a request that never left, and its rules also held for a client that never repeats. This one fixes all three. A second reviewer found no wrong behaviour, but rows that no test reached. Every row now has one, and the replay fails if it never reaches a repeat. A third found that the replay seldom reached another gateway and never a call that ends before it is sent. It now has to reach both.
