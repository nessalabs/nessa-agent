---
id: tooling-fault-proxy
title: Fault proxy
kind: statechart
status: proposed
sourceRevision: "4783ff697402556f9fcbf47cba33effea987beef"
summary: "The fault proxy sits between clients and the gateway. Stalled, it
  holds every byte; dropped, it closes every connection and refuses new ones;
  healed, it forwards what it held in order. It never loses or repeats a byte on
  an open connection."
parent: tooling
sources:
  - docs/design/eval-suite.md
  - verification/eval/src/fault-proxy.ts
diagramLinks: {}
model:
  spec: tla/services/tooling/FaultProxy.tla
  config: tla/services/tooling/FaultProxy.cfg
modelCheck:
  sourceRevision: "866a68ecf8fb268becb5b2326b7da5e673c69c63"
  checker: tlc-1.7.4
  date: 2026-12-08T05:36:05.549Z
  config: tla/services/tooling/FaultProxy.cfg
  modelDigest: cc5209c82ba05c68681c853091a2128bf52729e0fe5779772aea1c72187c0079
  states: 63
  held:
    - TypeOK
    - NothingWhileStalled
    - NothingAfterDrop
    - InOrderNoLossNoDuplicate
    - DroppedRefusesConnections
    - HealedBytesFlow
  broke: []
  unchecked: []
---
# Fault proxy

A person's client reaches the gateway through the world's fault proxy, so a
check can delay, stall or drop the connection without touching the gateway.
Record readers read the gateway directly: the judge never goes through a
fault. The interface is `world.faults.proxy` in the
[evaluation suite design](../../../design/eval-suite.md#faults-and-canaries).

## Proxy mode

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Open: delay(ms) / each chunk waits ms, in order
    Open --> Stalled: stall() / hold every byte, both ways
    Open --> Dropped: drop() / close every connection
    Stalled --> Dropped: drop() / close every connection, discard what is held
    Stalled --> Open: heal() / forward what is held, in order
    Dropped --> Open: heal() / accept connections again
```

A new connection is accepted while open or stalled, and refused while
dropped. `delay` is a property of the open mode: it keeps order because each
direction forwards its chunks one after another.

## Rules the model checks

[`FaultProxy.tla`](../../tla/services/tooling/FaultProxy.tla) follows one
direction of one connection at a time, with connections that open, close, and
open again. Each byte carries its sequence number, the proxy holds a queue of
them, and the rules compare sequences, so a reorder, a loss and a repeat are
all visible. The other direction is the same machine.

| Rule | Meaning |
|---|---|
| `InOrderNoLossNoDuplicate` | On an open connection, what was delivered followed by what is held is exactly what was sent, in order. |
| `NothingWhileStalled` | No byte is delivered while the proxy is stalled. |
| `NothingAfterDrop` | No byte is delivered on a connection after it was dropped. |
| `DroppedRefusesConnections` | No connection is open while the proxy is dropped. |
| `HealedBytesFlow` | Once healed, a held byte can always be forwarded. |
| `HealDrains` | Once healed, everything held is delivered (deep run only, under the fairness in `Spec`). |

## Two checks

The page's own check uses 2 bytes and 2 connections and finishes at 63
distinct states. The deep run uses 3 of each and holds every rule,
`HealDrains` included, at 153 distinct states with no error. From `docs/state/tla/services/tooling`:

```sh
java -cp tla2tools.jar tlc2.TLC -config FaultProxyDeep.cfg FaultProxy.tla
```

The implementation's transitions are also checked exhaustively in
`verification/eval/src/fault-proxy.test.ts`, which runs every sequence of
actions up to a fixed length against the proxy's pure step function.

## Controls

| Control | Breaks |
|---|---|
| Bytes are forwarded while stalled | `NothingWhileStalled` |
| Drop leaves the connection open | `DroppedRefusesConnections` |
| A connection is accepted while dropped | `DroppedRefusesConnections` |
| Heal throws away what was held | `InOrderNoLossNoDuplicate` |
| Forwarding takes the newest held byte first | `InOrderNoLossNoDuplicate` |
| A dropped connection keeps delivering what it held | `NothingAfterDrop` |
| The last held byte is never forwarded | `HealedBytesFlow` |

The controls are in
[`scripts/state-docs/probes/fault-proxy.mjs`](../../../../scripts/state-docs/probes/fault-proxy.mjs).

## Model coverage

Direct model: the proxy's modes, one direction of one connection at a time,
reconnects, and what is held.

Excluded: the delay's timing (it only stretches when a byte is forwarded, and
order is kept by forwarding one chunk at a time), half-closed connections, and
the gateway behind the proxy.
