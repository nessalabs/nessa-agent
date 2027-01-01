---
id: "client-connection"
title: "Managed connection"
kind: "statechart"
status: "implemented"
summary: "The client opens a connection, checks that the gateway speaks the
  expected protocol, and authenticates before it becomes connected."
parent: "client"
sourceRevision: "c08c74a98a73efbb6bdd11a33c8d32750a180b72"
sources:
  - "packages/nessa-client/src/application/managed-session.ts"
  - "packages/nessa-client/src/application/product-connect-flow.ts"
  - "packages/nessa-client/src/application/connect-retry.ts"
  - "packages/nessa-client/src/domain/model/silence.ts"
  - "packages/nessa-client/src/transport/silence-watch.ts"
  - "crates/nessa-sync-client/src/product/silence.rs"
  - "crates/nessa-sync-client/tests/product/heartbeat.rs"
  - "crates/nessa-sync-client/tests/product/worker.rs"
  - "crates/nessa-sync-client/src/product/worker.rs"
  - "crates/nessa-sync-client/src/product/worker/direct.rs"
  - "crates/nessa-sync-client/src/product/ports.rs"
  - "crates/nessa-sync-client/src/product/session.rs"
  - "crates/nessa-sync-client/src/protected.rs"
  - "crates/nessa-sync-client/src/protected/deadline_stream.rs"
  - "crates/nessa-sync-client/src/read_only_sync/infrastructure/gateway/session.rs"
  - "crates/nessa-server/tests/composition/read_only_online/relay_reading/product/recovery.rs"
  - "packages/nessa-client/src/application/managed-session.test.ts"
  - "packages/nessa-client/src/entrances/connect-retry.test.ts"
  - "packages/nessa-client/src/entrances/load-product-shapes.ts"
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

The client opens a connection, checks that the gateway speaks the expected protocol, and authenticates before it becomes connected. Before it opens, it also loads the descriptions of what the gateway answers and the rules an answer is held to, which are not part of the first load of a window. An attempt that cannot load them within ten seconds fails and is tried again like any other. A lost connection starts a limited retry process. Closing the client ends that process.

An old or already-closed connection cannot replace a working one. Reconnecting restores future subscriptions, but it does not recover every missed event. It sends nothing again by itself either. [One call](call.md) decides that for the typed requests, and looks at this connection to do so. Work already accepted by the gateway may continue while the client is disconnected.

```mermaid
stateDiagram-v2
    [*] --> Connected: Adopt authenticated live transport
    Connected --> Reconnecting: Retryable close [reconnect enabled]
    Connected --> Reconnecting: Gateway silent and does not answer when asked
    Connected --> Connected: Network changes and the gateway answers
    Connected --> Connected: Paired phone keeps remote route after failed direct check
    Connected --> Reconnecting: Paired phone verifies direct TLS while idle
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
using five-second steps by default. Any message is a sign of life.

| What happens | What the client does |
| --- | --- |
| Nothing has arrived for four steps, about 20 seconds | It asks `connection.get`. Any answer will do, also a refusal |
| Nothing has arrived for three more steps, 10 to 15 seconds | It ends the connection as `transport_interrupted`. Reconnecting takes over, and a call that waited is lost as in any other closed connection |
| A timer fires late, because the computer slept or the window is in the background | It counts as one step, however long it took. The gateway still has ten seconds with the client awake |
| Much was sent and not yet answered | One step more for each 40,000 bytes on their way, which is an upload at 8 kB a second |

A paired phone using direct with a configured fallback uses 200 ms steps.
After three quiet steps it asks `connection.get` and waits five more steps
for an answer. Each 1,600 outstanding bytes buys another step. A delayed
tick still counts once. A wait for data ends no later than its step, so a coarse
system timer, as on Windows, doesn't stretch each step. New plaintext in a partial frame shows progress.
Polling the same stalled fragment does not reset the timer. A call timeout
ends only that call.

The phone ignores the initial network path sample and repeated samples.
A changed path prompts an early question without extending an outstanding
question's deadline. An answer keeps the connection open.

## When the phone returns to the local network

If a paired phone reached the gateway over a relay or tunnel and knows its direct
address, the native worker checks that address after five seconds. Subsequent
checks wait 10, 20, 40 and then 60 seconds. A network change invalidates
any check already in progress and brings the next one forward.
Each check has 500 ms to connect
and verify the pinned TLS key. A failed or stale check leaves the remote route
in use. The worker can use a successful check until its original deadline.
If the session remains busy past that deadline, it checks again after five seconds.

The worker can close for a return to direct only between frames, with no queued
or outstanding requests and no events waiting for collection. It closes admission
under the same lock used to accept requests. The app sees a retryable
`transport_interrupted` and opens a fresh session with direct preferred. The
[local harness](../../../design/auth/tunnel.md#recovering-a-live-connection)
checks the route that actually carries the next reads.

## Further reading

[Source](../../../../packages/nessa-client/src/application/managed-session.ts) · [Related source](../../../../packages/nessa-client/src/application/product-connect-flow.ts) · [Related tests](../../../../packages/nessa-client/src/application/managed-session.test.ts)

## Model coverage

Direct model: Two retry attempts, replacement termination before adoption, explicit close race and terminal no-resurrection. A gateway that vanishes or answers within one step, and one late step for each question.

The finite model checks safety only. Backoff timing, handshakes, registered subscription generations, retry error classification and browser transport effects; no RPC replay or missed-event recovery modeled. Terminal states may stutter; no eventual completion or implementation proof is claimed.

The source review covers managed retry, silence and the native worker’s
return to direct. The model treats route changes as retryable closes. It does
not model route selection, the short direct heartbeat, the probe or mobile scheduling.

[Following](../gateway/follow.md) and [event registration generations](event-registration.md) are separate modeled owners. Reconnecting does not infer that a previously delivered event was consumed.
