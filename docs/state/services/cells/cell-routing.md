---
id: cells-cell-routing
title: "Route an org's sockets to its cell, and drain a replica"
kind: statechart
status: proposed
parent: cells
summary: "A stateless router picks a weighted replica by hostname or native key
  from a placement cache that may be stale; the cell admits only for a
  deployment its own store serves and only a credential for that deployment; a
  draining replica relays but never takes leadership."
sources:
  - docs/state/tla/services/cells/CellRouting.tla
  - docs/state/tla/services/gateway/LeaderRelay.tla
  - crates/nessa-deployment/src/application/route.rs
diagramLinks: {}
model:
  spec: tla/services/cells/CellRouting.tla
  config: tla/services/cells/CellRouting.cfg
  steps:
    CreateD2: "The cell admin API commits a new org deployment's tenancy row (Serving)."
    PlaceD2: "The control plane publishes placement with the new org."
    UnplaceD2: "The control plane publishes placement without the org."
    RetireD2: "The cell retires the org's tenancy row; its runtime closes its sockets."
    Weight0: "The control plane publishes the draining replica's weight as 0."
    Drain: "The replica stops taking leadership, releases its leases, 4010 on its
      sockets."
    Stop: "The drain window ends; the process stops."
    Deliver: "The router is delivered a placement message, possibly old or repeated."
    Route: "A client connects; the router picks a weighted replica; the cell admits,
      refuses 421 (router re-reads placement) or 4001."
    Serve: "A request is answered by the deployment's leader, taking a free lease if
      the replica may lead."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T11:59:58.778Z
  config: tla/services/cells/CellRouting.cfg
  modelDigest: 8cdbfdd241387533640d556ab006ec4bbb2faa4ea128fa511e6f38504c6d89f6
  states: 1138
  held:
    - TypeOK
    - NoCrossTenantServe
    - NoServeForRetiredDeployment
    - NoLeaseHeldByStopped
    - RouterConverges
    - Witness
  broke: []
  unchecked: []
---
# Route an org's sockets to its cell, and drain a replica

The router holds nothing it decides with. It maps `Host:
<deployment>.<cell-domain>` (or native key K, via `deployment_keys`) to a
deployment and its cell, picks a replica by weight, and forwards. The cell
decides: its own `org_tenancy` row must say Serving, and the credential's
audience must be the host's deployment. Leadership is per deployment
(`DeploymentLease`), taken lazily by whichever replica first needs it; a
non-leader relays to the leader (LeaderRelay).

```mermaid
sequenceDiagram
    participant C as Client
    participant R as Router (cache)
    participant X as Replica (weighted)
    participant L as Deployment leader
    C->>R: WebSocket Host d.cells.example
    R->>X: forward (weight > 0 in cached placement)
    alt tenancy(d) not Serving in X's store
        X-->>R: 421 + placement epoch
        R->>R: re-read placement (newer epoch only), retry once
    else Serving
        X->>X: verify credential, audience == d (else 4001)
        X->>L: relay if X does not lead d (LeaderRelay)
    end
```

## What the model shows

- **The cell must check its own tenancy row**, at admission and on every
  request: a router acting on a stale cache sends sockets for an org the
  cell retired.
- **The audience check is the tenant boundary.** Without it, a host's
  deployment answers a credential of another deployment in the same cell.
- **A draining replica must never take leadership.** A stale router still
  sends it sockets after it released its leases; if it may lead, it takes a
  free lease and then stops holding it, and the org is down for a TTL.
- **The router applies only newer epochs**, or after every message has been
  delivered it can still route by an old placement.

## Bounded rule model

Two replicas (one drainable), two deployments (one placed and retired during
the behaviour), two sockets, a feed that redelivers in any order. Scenario
`tenancy`: placement and retirement with cross-tenant credentials;
scenario `drain`: one replica drained and stopped.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Route`: a client presents a credential for another deployment on a host | `CheckAudience` | The host's deployment serves any verified credential (no audience check) | `NoCrossTenantServe` |
| `Route`: a router with a stale placement sends a socket for a retired deployment | `CellChecksTenancy` | The cell admits and serves on the router's word (no tenancy row check) | `NoServeForRetiredDeployment` |
| `Route`: a stale router sends a socket to a draining replica, which then takes a free lease | `DrainingNeverLeads` | A draining replica takes a free lease for a socket a stale router sent it | `NoLeaseHeldByStopped` |
| `Deliver`: the feed delivers placement messages late and out of order | `NewerOnly` | The router applies any feed message, not only a newer epoch | `RouterConverges` |

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| The cell admits and serves on the router's word (no tenancy row check) | `NoServeForRetiredDeployment` |
| The host's deployment serves any verified credential (no audience check) | `NoCrossTenantServe` |
| A draining replica takes a free lease for a socket a stale router sent it | `NoLeaseHeldByStopped` |
| The router applies any feed message, not only a newer epoch | `RouterConverges` |
| Witness: a stale router sends a socket to a draining replica, which relays it | `Witness` |
| Witness: a newly placed org is served | `Witness` |
| Witness: the router's cache lags placement | `Witness` |
