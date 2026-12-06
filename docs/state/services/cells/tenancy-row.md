---
id: cells-tenancy-row
title: "Say which deployments a cell serves"
kind: statechart
status: proposed
parent: cells
summary: "One row per deployment says whether the cell serves it. A put commits
  only against the revision its writer read, never lowers the placement epoch,
  never changes the organization and never leaves Gone."
sources:
  - docs/state/tla/services/cells/TenancyRow.tla
  - crates/nessa-deployment/src/application/tenancy.rs
  - crates/nessa-postgres/src/tenancy.rs
  - docs/design/logical-gateway/enterprise-contracts.md
  - design/features/gateway/cell-tenancy.md
diagramLinks: {}
model:
  spec: tla/services/cells/TenancyRow.tla
  config: tla/services/cells/TenancyRow.cfg
  steps:
    Read: "A control-plane writer reads the row and keeps its revision."
    Put: "The writer puts a next row with the revision it read; the store commits it
      or refuses with conflict, terminal, stale, organization or range."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T08:20:45.569Z
  config: tla/services/cells/TenancyRow.cfg
  modelDigest: c3ff649610c107bb817ecdd478c93658f9dcb7ac586c495e00e91119b4ffe432
  states: 1076
  held:
    - TypeOK
    - NoLostUpdate
    - EpochNeverLowered
    - GoneIsTerminal
    - OneOrganization
    - Witness
  broke: []
  unchecked: []
---
# Say which deployments a cell serves

A cell keeps one `org_tenancy` row per deployment. The row is the only thing
that says the cell serves that deployment now; a router's placement is a
cache. Only `TenancyStore::put` writes the row, and the control plane reaches
it through the cell admin API (`tenancy.put`).

```mermaid
stateDiagram-v2
 [*] --> Serving: put, no row yet
 [*] --> Suspended: put, no row yet
 [*] --> Gone: put, no row yet
 Serving --> Suspended: put
 Suspended --> Serving: put
 Serving --> Gone: put
 Suspended --> Gone: put
 Gone --> [*]
```

Every put names the revision its writer read (`None` for no row). The store
decides in one transaction, in this order:

1. The revision is not the stored one: `Conflict`. The writer reads again.
2. The stored row is Gone: refused `Terminal`. A deployment that comes back is
   a new `DeploymentId`.
3. The next row's placement epoch is lower than the stored one: refused
   `StaleEpoch`. An older control plane, a retried request or a restored
   backup cannot undo a newer decision.
4. The next row names another organization: refused `Organization`.
5. A counter would pass the wire's largest value (2^53 - 1): refused `Range`.
6. Otherwise the row is committed with the next revision.

The rule is one pure function, `decide`, in
`nessa-deployment::application::tenancy`. Every adapter (memory, SQLite,
Postgres) calls it inside the transaction that holds the row, so no adapter
has its own copy of the rule.

The first row may be Gone. The control plane uses that to leave a tombstone
for a deployment it retired before the cell ever stored it, so a late create
is refused.

## What the model shows

- **The revision check is what stops a lost update.** Two control-plane
  writers that both read revision 1 cannot both commit.
- **The epoch check is separate from the revision check.** A stale control
  plane can read the current revision and still carry an old placement
  epoch; only the epoch rule refuses it.
- **Gone has to be checked by the store, not by callers.** A writer that reads
  a Gone row and puts Serving with the right revision is otherwise committed.

## Bounded rule model

Two writers with placement epochs 1 and 2, three states, two organizations,
at most three committed revisions. Reads and puts interleave in any order.
The counter range is outside the model; `decide`'s own tests cover it.
The model checks the decision rule and its order. It does not model how the
runtime reacts to a row leaving Serving (`DeploymentHost`, modelled in
[the cell host](deployment-host.md)), store failures, or the Postgres role and
quota that keep one deployment's connections apart from another's.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

The model's `Put` is one step, so it shows the rule, not an adapter. The code
is checked in three ways. `prop_tenancy_002` walks every put from every
reachable row over this domain on `decide` itself. The contract suite and a
seeded replay check that each adapter (memory, SQLite, Postgres) answers as
`decide` does. A race test on Postgres and on SQLite checks that the decision
happens while the row is held: of several puts against one revision, exactly
one commits. The plan and its rules are in
`design/features/gateway/cell-tenancy.md`.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| A put replaces a row its writer never read (no revision check) | `NoLostUpdate` |
| An older control plane overwrites a newer row (epoch may go down) | `EpochNeverLowered` |
| A retired deployment is put back in service (Gone is not terminal) | `GoneIsTerminal` |
| A deployment's row is handed to another organization | `OneOrganization` |
| Witness: a deployment is retired | `Witness` |
| Witness: a suspended deployment serves again | `Witness` |
| Witness: a put is refused as a conflict | `Witness` |
| Witness: a put is refused for a stale placement epoch | `Witness` |
| Witness: a put on a Gone row is refused | `Witness` |
| Witness: a put for another organization is refused | `Witness` |
