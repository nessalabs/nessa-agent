---
id: enterprise-authority-store-write
title: "Write an enterprise change to the authority's SQL store"
kind: statechart
status: proposed
parent: enterprise
summary: "Each write to the enterprise authority's SQLite or Postgres store
  takes the store's write row, checks the fence, reads what the decision needs
  and writes the record, its version and its audit entries in one transaction,
  so a join never loses a person bound beside it, no change lands without its
  audit, a deposed replica never commits and a retired id never comes back."
sources:
  - docs/state/tla/services/enterprise/AuthorityStoreWrite.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-enterprise/src/infrastructure/sql/mod.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/AuthorityStoreWrite.tla
  config: tla/services/enterprise/AuthorityStoreWrite.cfg
  steps:
    Init: "S and X's enterprise of one O are stored at revision 1 with their
      founding audit entries; the old replica holds the fence."
    Begin: "A writer opens its transaction, takes the write row and reads the fence,
      holding the fence row until it commits; a deposed writer stops here."
    Read: "It reads the records its decision needs, inside the transaction."
    CommitJoin: "J commits S with the people it read in O and retires O."
    CommitBind: "B commits a new person into O."
    CommitFound: "F founds an enterprise under the id O if the store finds the id free."
    Refuse: "A write whose revision moved, whose id is taken or whose fence is gone
      answers Conflict, Refused or Unavailable and commits nothing."
    Drop: "The connection drops before the commit; the transaction rolls back."
    WriteAudit: "Only when the audit is a second write: the entry is written."
    LoseAudit: "Only when the audit is a second write: the entry is lost."
    Depose: "A newer replica raises the fence; the raise waits for every write that
      holds the fence row."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T09:16:43.134Z
  config: tla/services/enterprise/AuthorityStoreWrite.cfg
  modelDigest: 54c3f2118c4ab25350fcaef566c13215b862a91dd067b24ecc80ba0d25615890
  states: 374
  held:
    - TypeOK
    - NoLostPerson
    - AuditComplete
    - DeposedNeverCommits
    - NoIdReuse
    - Witness
  broke: []
  unchecked: []
---
# Write an enterprise change to the authority's SQL store

The enterprise authority keeps its records in one SQL database: SQLite on one
machine, Postgres when replicas share it. Each record holds a whole
enterprise; `decide` turns one change into a commit (the record, an
enterprise it retires, an enterprise of one it creates), and the store must
persist that commit with its audit entries exactly as the in-memory store
does under its lock (see [the enterprise](README.md)).

A decision reads more than the record it addresses. A join reads the
organization's enterprise of one, its people included, and retires it. So
the store has to keep that read true until the commit.

## Who owns what

- **The store** owns every record, every record version, the audit log, the
  write row and the fence. Nothing else writes them.
- **A writer** (one request on one authority replica) owns its transaction
  and the snapshot it read.

## One write

```mermaid
stateDiagram-v2
    [*] --> Begin
    Begin --> Read: write row taken, fence held
    Begin --> Unavailable: fence raised by a newer replica
    Read --> Commit: decide
    Commit --> Committed: record, version, audit, retire, create in one transaction
    Commit --> Refused: decision refused / refusal audited
    Commit --> Conflict: expected revision moved
    Commit --> Unavailable: connection dropped or fence raised / rolled back
```

Every write first updates the one write row, so writes run one at a time on
both SQLite and Postgres, and the reads that follow see every earlier commit.
The fence is read at the start of the same transaction and its row stays
locked until the commit (`FOR SHARE` on Postgres, `BEGIN IMMEDIATE` on
SQLite, both in `nessa-data`), so a newer replica's raise waits for every open
write and a replica that lost the fence cannot start one. The audit entries, the new version and
the retire and create go in the same transaction as the record. The retire
also names the revision the join read and fails if O moved, a second guard
the model leaves out so that the write row's job stays visible. An id that
ever held a record or an entry stays taken.

## Rules

- `NoLostPerson`: when O is retired into S, everyone bound into O is in S.
- `AuditComplete`: every current revision has its audit entry.
- `DeposedNeverCommits`: a replica that lost the fence never commits.
- `NoIdReuse`: a retired id never holds a record again.

## What the model shows

- **The write row is what keeps the join's read true.** Without it, a bind
  into O commits between the join's read of O and its commit, and the join
  retires O without the new person.
- **The audit must be in the transaction.** Written after the commit, the
  entry is lost when the connection drops between the two.
- **The fence row is held to the commit.** Read without that lock, a newer
  replica raises the fence mid-write and the old replica still commits.
- **A retired id stays taken.** Otherwise a later founding reuses it and its
  audit log mixes two enterprises.

## Bounded rule model

Two enterprises (S and O), three writers (a join, a bind and a founding that
picks the id O), one fence raise, and a dropped connection at any step before
a commit. The decision itself is abstract: the rules of `decide` are covered
by the other enterprise models and the domain's property tests. The store's
contract suite runs the same commits against the in-memory, SQLite and
Postgres stores and compares them.

## Negative controls and witnesses

`scripts/state-docs/probes/authority-store-write.mjs` turns off one guard at
a time.

| Probe | Expected to break |
| --- | --- |
| Read without taking the write row | `NoLostPerson` |
| Write the audit entry after the commit | `AuditComplete` |
| Read the fence without holding it to the commit | `DeposedNeverCommits` |
| Count a retired id as free | `NoIdReuse` |
| Witness: a join carries a person bound just before it | `Witness` |
| Witness: a founding under a retired id is refused | `Witness` |
