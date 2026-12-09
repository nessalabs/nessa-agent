---
id: gateway-leader-relay
title: "A replica that does not lead relays its sockets to the leader"
kind: statechart
status: proposed
parent: gateway
summary: "Every replica of a shared deployment listens. One that does not lead
  relays each socket it accepts to the replica named by the lease store's route
  row, and the target answers only while it leads at the epoch the route was
  published at. Clients never need a leader hint; 4010 is sent only on drain."
sources:
  - docs/state/tla/services/gateway/LeaderRelay.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-deployment/src/application/route.rs
  - crates/nessa-gateway/src/leader_relay/infrastructure/standby.rs
  - crates/nessa-gateway/src/leader_relay/infrastructure/endpoint.rs
  - crates/nessa-postgres/src/lease.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LeaderRelay.tla
  config: tla/services/gateway/LeaderRelay.cfg
  steps:
    Expire: "The lease store's deadline passes and the lease is free; the holder is not told."
    Acquire: "A waiting replica takes the free lease at the next epoch."
    Lose: "A leader learns it lost the lease, closes its sockets plainly and waits again."
    Drain: "A leader shutting down releases the lease, sends 4010 on its sockets and waits again."
    Publish: "A leader writes its address and epoch into the route row."
    Connect: "A client with no open socket connects to any replica."
    Relay: "A waiting replica relays a socket to the route's leader, expecting its epoch."
    ServeDirect: "A leader answers a request on a socket it accepted."
    ServeRelayed: "The relay target answers, or refuses because it no longer leads at that epoch."
---
# A replica that does not lead relays its sockets to the leader

Plan rev 4, decision 1, says no client ever needs a leader hint. Every replica
of a shared deployment listens on its own address. The one that leads serves
as before. A replica that waits for the lease does not serve: it relays each
socket it accepts to the leader, which it finds in the lease store's route row
(`LeaderRoute`). Replicas talk to each other over mutual TLS with certificates
from `WorkloadIdentity`, so only a replica of this deployment can open a relay.

```mermaid
sequenceDiagram
  participant C as Client
  participant F as Waiting replica
  participant S as Lease store
  participant L as Leader
  L->>S: publish route (address, epoch 2), lands only for the holder of epoch 2
  C->>F: open socket
  F->>S: read route
  S-->>F: leader L at epoch 2
  F->>L: relay over mutual TLS, expecting epoch 2
  L-->>F: accepted, L leads at epoch 2
  F-->>C: bytes both ways
  Note over L: L loses the lease
  L-->>F: closed plainly
  F-->>C: closed plainly, the client reconnects to F
```

## States

- A replica is `wait` or `lead`, and believes one epoch (`mine`). A replica
  that stops is modelled as waiting again at once, since its slot restarts.
- A socket is `idle`, `open` on the replica that accepted it, or `relayed` to
  a target at an expected epoch. A closed socket is `idle` again: its client
  reconnects to any replica.
- The route row names one replica and the epoch it published at. The lease
  store owns it and lands a publish only for the current holder at the current
  epoch, so the row never moves backwards.

## Rules

| Rule | What it means |
| --- | --- |
| `OnlyLeadersServe` | A waiting replica never answers a request, directly or as a relay target. A deposed leader that has not noticed may answer until it does, and every store's fence refuses its writes ([deployment-leader.md](deployment-leader.md)). |
| `RelayedAtRouteEpoch` | A relayed request is answered only at the epoch its route was published at. A target that moved on refuses, and the client reconnects. |
| `RouteMonotone` | A deposed leader's late publish never replaces its successor's route. |
| `Only4010OnDrain` | 4010 means "this leader is draining". A leader that loses the lease, and a relay whose target went away, close plainly, and the client reconnects to the same address. |

## Code

| Model | Code |
| --- | --- |
| `Publish` and its fence | `LeaderRoute::publish` (`nessa-deployment/src/application/route.rs`). The Postgres adapter lands the route row only in the same statement that finds this replica holding the lease at this epoch before its deadline. The memory adapter checks the same under one lock. Both run `route_contract`. |
| `Relay` | `stand_by` (`nessa-gateway/src/leader_relay/infrastructure/standby.rs`). It accepts on the product port while the replica waits, picks the target with `relay_target`, dials it over mutual TLS with `WorkloadIdentity` credentials, and sends the route's epoch. With no route it waits up to one lease TTL, then closes plainly. |
| `ServeRelayed` | `relay_endpoint` (`endpoint.rs`). It accepts only a peer whose certificate chains to the deployment's roots and names `<deployment>.replicas.nessa.internal`, then decides with `admit(standing.leading_at(), expected)`. A waiting replica's endpoint refuses everything. An admitted socket is served by the leader's own router, so a drain closes it with 4010 like any direct socket. |
| `Lose` | The leader exits 75 when its term ends; every relayed socket then closes plainly. |
| Composition | `nessa-server/src/composition/leader.rs`: a shared replica binds its product port and its relay port before it waits for the lease, and keeps the same product listener once it leads. |

The eval story LEAD-003 `standby-relays-and-drain-says-so` (`verification/eval/enterprise/stories/pair-leader-relay.ts`) runs a turn through the standby, kills the leader (the socket closes without 4010), runs a turn through the restarted replica, then stops the leader with SIGTERM and sees 4010 on the relayed socket.

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/leader-relay.mjs` edits the spec in
memory: it turns one defence off, or puts a claim the model must be able to
break into the `Witness` slot.

| Probe | Expected to break |
| --- | --- |
| The relay target answers without checking that it leads at the expected epoch | `OnlyLeadersServe`, `RelayedAtRouteEpoch` |
| Any replica that believes it leads may publish the route | `RouteMonotone` |
| A replica that loses the lease tells its clients 4010 | `Only4010OnDrain` |
| Witness: a relayed request is answered | `Witness` |
| Witness: a relay target refuses a socket whose route went stale | `Witness` |
| Witness: a leader drains with a socket open | `Witness` |
