# Cell tenancy rows and deployment roles

## User intent

A hosted cell runs many organizations' deployments in one process and one
database. The control plane tells the cell which deployments it serves, and
can suspend or retire one. An older control plane, a retried request or a
restored backup must not undo a newer decision, and one organization's stores
must not reach another's tables through a mistake in our own code.

This feature is the stores under that (P3-1a): the tenancy row and its one
rule, the Postgres role and connection quota of each deployment, and the
shape of the cell admin wire. The cell host that reads the row on every
request, and the admin API server, come with the next slice of P3-1. The
contract is `docs/design/logical-gateway/enterprise-contracts.md` §1.7 and
§2.9; the state page is `docs/state/services/cells/tenancy-row.md`.

## Requirements

- **TENANCY-001** [model]: A put commits only against the revision its writer read; the placement epoch never goes down; a Gone row never changes; a deployment's row never moves to another organization.
  Model rules: cells-tenancy-row#NoLostUpdate, cells-tenancy-row#EpochNeverLowered, cells-tenancy-row#GoneIsTerminal, cells-tenancy-row#OneOrganization
- **TENANCY-002** [property]: `decide` answers by the stated order (conflict, terminal, stale epoch, organization, range, committed) from every reachable row and for every put over a small domain of states, epochs, organizations and revisions.
- **TENANCY-003**: Every adapter of `TenancyStore` (memory, SQLite, Postgres) answers as `decide` does, reads on one handle what another put, lists every row in deployment order, and commits exactly one of several puts racing on one revision.
  Required scenarios: contract-memory, replay-memory, contract-sqlite, replay-sqlite, racing-puts-sqlite, contract-postgres, replay-postgres, racing-puts-postgres
- **TENANCY-004**: A deployment's Postgres role reaches only schemas named for that deployment, which the cell's login role creates for it; a connection is handed out only under the role its pool names; a role that can do more than a deployment role may is refused; a deployment at its connection quota waits without holding others back.
  Required scenarios: own-schemas-only, role-not-set-not-handed-out, role-with-more-rights-refused, quota-waits

## Plan

- [x] `model` TenancyRow model, page and negative controls.
- [x] `rule` `decide`, the port and the memory adapter.
- [x] `adapters` SQLite and Postgres adapters on the contract suite.
- [x] `roles` Deployment roles, the role set at checkout, the quota.
- [x] `wire` `protocol/cell/v1.json`, checked against the Rust texts.
- [ ] `host` `DeploymentHost`, the admin API server and the stores wired through the role pool (next slice, after the hosted gateway).

## Adversarial review

Round 1, two independent local reviews, no blocker. Most findings had one
cause: the deployment role was given `CREATE` on the database and trusted to
use only its own schema names. The cell's login role is now the only creator
of schemas, creates only names that belong to the deployment, and checks the
owner; `ensure` checks the role it finds. The smaller findings were bounds and
texts with more than one owner: the counter range, the stored-row decoder and
the wire's refusal texts now each have one, in the port.

Round 2, one independent local review, no blocker. `ensure` tried to show a
role it found was harmless by listing bad properties, and the list had a
scoping bug and could never be complete. It now refuses any role it cannot
show a cell made (a mark set when the role is created), and still checks the
attributes of a marked one. A quota is now kept alive by checked-out
connections too, and a store name may no longer end in `h`, which made one
schema name readable as two deployments'.

Round 3, the last, no blocker. One predicate looked only at a direct grant to
the login role; it now asks Postgres whether the login role has the
deployment role's rights by any path. Two contract sentences were narrowed to
what the code holds.

## Verification

- `prop_tenancy_002` in `crates/nessa-deployment/src/application/tenancy.rs`.
- `spec_tenancy_003_*` in `crates/nessa-deployment/src/infrastructure/memory_tenancy.rs`, `crates/nessa-sql/tests/tenancy.rs` and `crates/nessa-postgres/tests/tenancy.rs`.
- `spec_tenancy_004_*` in `crates/nessa-postgres/tests/tenancy.rs`. The Postgres tests need `NESSA_POSTGRES_URL`; the `store-contract` workflow sets it.
- `crates/nessa-deployment/tests/cell_protocol.rs` for the wire.
- Stress step `tenancyRace` (`verification/desktop/scripts/stress-steps/tenancyRace.mjs`, run by `two-replica.mjs` in the `store-contract` workflow, three rounds): four writer processes race seeded puts on one deployment's row in a real Postgres while one of them is killed; the step checks from what they printed that each revision was committed once, on the revision before it, that the epoch never fell, the organization never moved and nothing followed Gone, and that the row left is the last commit. Then two deployments write through their role pools at once and every reach into the other's schema is denied. The rule it judges by has its own negative controls in `verification/desktop/scripts/lib/tenancy-race.test.mjs`. The steps that go through a running cell (`orgRetire`, `twoOrg*`) come with the cell host slice.
