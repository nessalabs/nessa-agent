---
id: gateway-cloud-socket
title: One socket to Nessa Cloud
kind: statechart
status: implemented
parent: gateway
summary: A device opens a socket with a signed request. The socket belongs to
  that sign-in, ends with it, and tells its reader once why it closed.
sources:
  - crates/nessa-cloud-client-core/src/heartbeat.rs
  - crates/nessa-cloud-client/src/application/socket.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudSocket.tla
  config: tla/services/gateway/CloudSocket.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:21:43.608Z
  config: tla/services/gateway/CloudSocket.cfg
  modelDigest: ec85f167a56b0694335895fe53b91e33eb8a6f9faa312f499ac0d324ed635f34
  states: 153
  held:
    - TypeOK
    - OnlyForItsSignIn
    - ClosedForGood
    - ArrivedIsTold
    - FewPings
    - NeverStuck
    - NothingStaysOpen
    - SilenceEnds
  broke: []
  unchecked: []
---
# One socket to Nessa Cloud

[Nessa Cloud](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md)
opens a socket for a request that a device signs, like
[any other call](cloud-call.md). This page follows one socket from that request
to the reason it closed.

## The socket

```mermaid
stateDiagram-v2
    [*] --> Opening
    Opening --> Open: the service agrees, and the sign-in still counts
    Opening --> Closed: refused, not reached, or the sign-in ended
    Open --> Open: a message, a ping or its answer
    Open --> Closed: the sign-in ended
    Open --> Closed: the service closed it, with its code
    Open --> Closed: the connection broke
    Open --> Closed: not one byte for 50 seconds after a ping
    Open --> Closed: its owner says goodbye
    Open --> Closed: a message that can't be read
    Closed --> [*]
```

Each open socket has a worker of its own. It listens, sends and pings whether or
not the owner is waiting for something, so an owner that is busy elsewhere keeps
its socket. The owner and the worker pass each other messages in order. One that
`send` took leaves whole, unless the line breaks, the sign-in ends or the owner
drops the socket without closing it first.

A ping can only be answered after everything sent before it has left. So the 50
seconds grow with what is still on its way, by a second for each 32 KB.

The worker keeps up to 256 messages, or 1 MB, that the owner did not take yet.
When no more fit, it stops listening until the owner takes one. Silence then
counts only while a message can't leave.

When sending breaks, the worker reads on for up to 5 seconds, so that the owner
still hears what had arrived and why the service closed. When the owner says
goodbye, the worker sends what it had taken, says it is closing and reads on
until the service has closed too, for up to 5 seconds.

A closed socket stays closed and gives the same reason each time it is asked.
Opening another one is a new signed request, and the owner decides when.

A sign-in that ends in the service closes the socket there. The device hears
only that it was closed. The next request says `sign_in_required`, and that
tells the owner of the sign-in.

## Rules the model checks

Two sign-ins, two messages under way, two pings, a service that ends the
sign-in at any time, and a network that can die without saying so.

| Rule | Meaning |
|---|---|
| `OnlyForItsSignIn` | Nothing is told, sent or opened for a sign-in after it ended, or by another one. |
| `ClosedForGood` | It closes for one reason, and nothing is told after that. |
| `ArrivedIsTold` | A message that had arrived is told before the end. |
| `FewPings` | It asks only so often without an answer. |
| `NeverStuck` | On a dead connection there is always a next step: ping, or give up. |
| `SilenceEnds` | A connection that died without a word is given up on. |
| `NothingStaysOpen` | A closed socket keeps no connection. |

Each control in
[cloud-socket.mjs](../../../../scripts/state-docs/probes/cloud-socket.mjs) takes
one of these away and breaks a rule.

## Left out

- How long it listens before a ping and after one. The proofs in
  `nessa-cloud-client-core` hold for every time.
- An owner that never takes what arrived. The model lets two messages wait. What
  the worker does when no more fit is held by tests.

## Further reading

- [One client for Nessa Cloud](../../../../design/features/gateway/cloud-client.md), CLOUDCALL-009 and its tests
