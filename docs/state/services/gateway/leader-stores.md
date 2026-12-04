---
id: gateway-leader-stores
title: "Stores a leader used to lock now keep their own fence"
kind: statechart
status: proposed
parent: gateway
summary: "The browser-session store and the webhook outbox no longer hold a
  process-lifetime file lock. Each is a fenced SQL store (SQLite on one machine,
  Postgres for a shared deployment): a new leader raises its fence before it
  reads, the outbox turns rows left Sending into Unknown only after that, and a
  paused leader's late writes are refused as Deposed."
sources:
  - docs/state/tla/services/gateway/LeaderStores.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-sql/src/lib.rs
  - crates/nessa-webhooks/src/application/outbox.rs
  - crates/nessa-gateway/src/browser_session/adapters/store.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/LeaderStores.tla
  config: tla/services/gateway/LeaderStores.cfg
  steps:
    Expire: "The lease store's deadline passes and the lease is free; the holder is
      not told."
    Acquire: "A waiting replica takes the free lease at the next epoch."
    Raise: "The new leader raises one store's fence to its epoch, or learns a newer
      leader holds it."
    Recover: "The new leader turns every outbox row left Sending into Unknown, then
      serves."
    Ready: "A leader whose recovery ran early serves once every fence is raised (a
      control only)."
    Revoke: "The leader revokes a browser session."
    Renew: "A leader renews the browser session it last read."
    Admit: "The leader commits an outbox row as Sending at its epoch."
    Post: "A leader POSTs the delivery it committed as Sending, keyed by its id."
    Settle: "The leader commits the row's answer."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:29:05.544Z
  config: tla/services/gateway/LeaderStores.cfg
  modelDigest: e357d8c613c3763c0399284e36ccfd5f93e76b1d65faedf963f4ef82d90bc665
  states: 1945
  held:
    - CommitsMonotone
    - NoOrphanSending
    - PostFollowsCommit
    - Witness
  broke: []
  unchecked: []
---
# Stores a leader used to lock now keep their own fence

P2-3, first stage. On one machine a gateway held the browser-session journal,
the webhook outbox and the pairing state with an `flock` for its whole life.
In a shared deployment both replicas see the same files, and a leader that is
paused (not dead) keeps those locks: its successor took the lease and then
exited 22, "browser session journal is unavailable". A file lock cannot say
"you were the writer until epoch E"; a fence can.

So the stores move onto a fenced SQL store (`nessa-sql`): one store
implementation per store, run on SQLite on one machine and on Postgres in a
shared deployment. Each store keeps one fence, checked inside the same
transaction as the write (contract 3), and raised on acquire before anything
is read (contract 2).

## Who owns what

| Fact | Owner | Others |
|---|---|---|
| Holder and epoch | lease store (`DeploymentLease`) | a replica only believes it leads |
| Fence of a store | that store's own `store_fence` row | never another store's table |
| Browser sessions | the session store's rows | the leader keeps a cache it rebuilds on acquire |
| A delivery's state and send epoch | the outbox row | the sender's in-memory attempt is a view |
| Whether a POST reached the receiver | nobody in Nessa; the receiver dedups by the delivery id | |

## Leader states

```mermaid
stateDiagram-v2
    [*] --> Wait
    Wait --> Raising: Acquire (epoch + 1)
    Raising --> Raising: Raise(store)
    Raising --> Wait: Raise refused (fence above mine)
    Raising --> Ready: Recover (outbox Sending -> Unknown), every fence raised
    state Ready {
        [*] --> Serving
        Serving --> Serving: Revoke / Renew (sessions)
        Serving --> Sending: Admit (row Sending at my epoch)
        Sending --> Sending: Post (key = delivery id)
        Sending --> Serving: Settle
    }
    Ready --> Wait: any write answers Deposed
```

## Events and transitions

| Event | From | Effect |
|---|---|---|
| `Acquire(p)` | Wait, lease free | epoch + 1, then raise every fence |
| `Raise(p, s)` | Raising | `fence[s] := mine`, or Wait when the fence is already higher |
| `Recover(p)` | Raising, all fences raised | every Sending row becomes Unknown, never POSTed again automatically |
| `Revoke(p)`, `Renew(p)` | Ready | fenced write to the session store |
| `Admit(p)` | Ready | fenced write: row Sending with `send_epoch = mine` |
| `Post(p)` | Ready, the row Sending at my epoch | POST with the delivery id as idempotency key |
| `Settle(p)` | Ready | fenced write of the observed answer |

## How stale results are dropped

- **Writes.** A store compares the writer's epoch with its fence inside the
  write's own transaction and answers `Deposed` when they differ; the writer
  stops serving. A zombie's renewal of a session its successor revoked is
  refused, so a revoked session stays revoked.
- **Rows left Sending.** Recovery runs after the outbox fence is raised. Before
  that, a zombie could still commit a new Sending row that no sender would
  ever settle or recover.
- **POSTs.** Nothing downstream holds a fence (contract 18). A POST follows
  its committed Sending row and carries the delivery id, so a zombie's late
  POST and its successor's are the same delivery to the receiver.

## Rules checked

| Rule | Meaning |
|---|---|
| `CommitsMonotone` | each store's committed writes never go back in epoch |
| `NoOrphanSending` | a serving leader owns every Sending row |
| `PostFollowsCommit` | every POST follows a committed Sending row of its epoch |

Negative controls (scripts/state-docs/probes/leader-stores.mjs): a store that
does not check its fence, recovery before the outbox fence is raised, and a POST before its row is committed each break a
rule. Witnesses show a zombie's refused write, a zombie's POST landing after
its row was recovered, a recovered Unknown row and a revoke beside a zombie are reachable.
