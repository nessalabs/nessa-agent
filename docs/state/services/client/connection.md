---
id: "client-connection"
title: "Managed connection"
kind: "statechart"
status: "implemented"
summary: "The client opens a connection, checks that the gateway speaks the
  expected protocol, and authenticates before it becomes connected."
parent: "client"
sources:
  - "packages/nessa-client/src/application/managed-session.ts"
  - "packages/nessa-client/src/application/product-connect-flow.ts"
  - "packages/nessa-client/src/application/connect-retry.ts"
  - "packages/nessa-client/src/domain/model/silence.ts"
  - "packages/nessa-client/src/transport/silence-watch.ts"
  - "crates/nessa-client-core/src/product/silence.rs"
  - "crates/nessa-client-core/src/product/worker.rs"
  - "packages/nessa-client/src/application/managed-session.test.ts"
  - "packages/nessa-client/src/entrances/connect-retry.test.ts"
diagramLinks: {}
model:
  spec: tla/services/client/Connection.tla
  config: tla/services/client/Connection.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-25T00:29:57.658Z
  config: tla/services/client/Connection.cfg
  modelDigest: 2342a697da745a0435462da2c86d1b9aa0f1fc5747d101c74fa91b2f5249949c
  states: 369
  held:
    - TypeOK
    - NoResurrection
    - NoDeadAdoption
    - BoundedAttempts
    - AnsweringGatewayIsKept
    - SilenceEndsTheConnection
  broke: []
  unchecked: []
---
# Managed connection

The client opens a connection, checks that the gateway speaks the expected protocol, and authenticates before it becomes connected. A lost connection starts a limited retry process. Closing the client ends that process.

An old or already-closed connection cannot replace a working one. Reconnecting restores future subscriptions, but it does not recover every missed event. It sends nothing again by itself either. [One call](call.md) decides that for the typed requests, and looks at this connection to do so. Work already accepted by the gateway may continue while the client is disconnected.

```mermaid
stateDiagram-v2
    [*] --> Connected: Adopt authenticated live transport
    Connected --> Reconnecting: Retryable close [reconnect enabled]
    Connected --> Reconnecting: Gateway silent and does not answer when asked
    Connected --> Closed: Explicit close or nonretryable termination
    Reconnecting --> Reconnecting: Attempt fails retryably [budget remains]
    Reconnecting --> Connected: Replacement adopted [no existing termination]
    Reconnecting --> Closed: Exhausted attempts, nonretryable error or explicit close
    note right of Reconnecting
        Requests fail immediately as session unavailable.
        This owner sends no request again.
        A closed replacement spends the same attempt budget.
        Restored subscriptions are those still registered
        (client README registration table).
    end note
```

## Is the gateway still there

A computer that sleeps or loses its network says no goodbye, and the operating
system can keep a dead socket for a long time. So the client watches for silence,
in steps of five seconds. Any message is a sign of life.

| What happens | What the client does |
| --- | --- |
| Nothing has arrived for four steps, about 20 seconds | It asks `connection.get`. Any answer will do, also a refusal |
| Nothing has arrived for three more steps, 10 to 15 seconds | It ends the connection as `transport_interrupted`. Reconnecting takes over, and a call that waited is lost as in any other closed connection |
| A timer fires late, because the computer slept or the window is in the background | It counts as one step, however long it took. The gateway still has ten seconds with the client awake |
| Much was sent and not yet answered | One step more for each 40,000 bytes on their way, which is an upload at 8 kB a second |

The time limit of a call is another matter: it ends that call and says nothing
about the connection. The desktop client and the phone's client (`nessa-client-core`)
follow the same steps, each in one pure function. The phone also takes part of a
message as a sign of life. A message that stops halfway has its own limit there.

## Further reading

[Source](../../../../packages/nessa-client/src/application/managed-session.ts) · [Related source](../../../../packages/nessa-client/src/application/product-connect-flow.ts) · [Related tests](../../../../packages/nessa-client/src/application/managed-session.test.ts)

## Model coverage

Direct model: Two retry attempts, replacement termination before adoption, explicit close race and terminal no-resurrection. A gateway that vanishes or answers within one step, and one late step for each question.

The finite model checks safety only. Backoff timing, handshakes, registered subscription generations, retry error classification and browser transport effects; no RPC replay or missed-event recovery modeled. Terminal states may stutter; no eventual completion or implementation proof is claimed.

This is a scoped source review at `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. It adds the stated abstraction and does not refresh all earlier narrative claims. Existing page checkpoints are retained where present; reading regression sources is not a test run.

[Following](../gateway/follow.md) and [event registration generations](event-registration.md) are separate modeled owners. Reconnecting does not infer that a previously delivered event was consumed.
