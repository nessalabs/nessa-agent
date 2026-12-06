# Cell host

## User intent

A hosted cell runs many organizations' deployments in one process. When the
control plane suspends, retires or moves an organization, the cell must stop
serving it, and when it resumes the organization, the cell must serve it
again without two copies of its runtime writing to its stores. A request for
an organization the cell does not serve must be told so, with the placement
epoch a router needs to look the organization up again.

This feature is the host that holds one runtime per deployment (P3-1a): the
slot state machine and the async host around it, on the tenancy store. The
runtime itself (the hosted composition of one deployment), the admin API
server and the loop that calls `observe` come with `composition/cell.rs`,
after the hosted gateway. The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §1.7 and §2.9; the
state page is `docs/state/services/cells/deployment-host.md`.

## Requirements

- **CELLHOST-001**: A request is handed a deployment's runtime only on a tenancy row read as Serving; requests during a start share that start; a row that left Serving closes the runtime; a resumed deployment starts its next runtime only after the last one stopped; a failed start refuses its waiters and the next request tries again.
  Required scenarios: many-requests-share-one-start, a-row-that-is-not-serving-is-refused-with-its-epoch, a-suspended-deployment-is-closed-and-resumes-after-it-stopped, admit-itself-closes-a-runtime-whose-row-left-serving, a-start-that-is-no-longer-wanted-is-closed-when-it-comes-back, a-failed-start-refuses-its-waiters-and-the-next-request-tries-again, a-start-that-panics-counts-as-failed
- **CELLHOST-002** [model]: A deployment has at most one start in flight or runtime holding its stores; no runtime is open once the host has read a row that is not Serving; no request works on a runtime that was told to stop; a result for another generation changes no slot.
  Model rules: cells-deployment-host#OneRuntime, cells-deployment-host#HandedOnlyWhenServing, cells-deployment-host#ClosedOnceKnown, cells-deployment-host#NoWorkOnClosing, cells-deployment-host#SlotMatches
- **CELLHOST-003**: A read older than the last one applied to a slot, and a read that failed, change nothing.
  Required scenarios: an-older-read-is-not-fresh, an-older-read-and-a-failed-read-change-nothing

## Plan

- [x] `model` DeploymentHost model, page and negative controls.
- [x] `slot` `step`, with a walk of every reachable slot against the model's rules.
- [x] `host` `DeploymentHost` on `TenancyStore` and `RuntimeFactory`, with a fake factory.
- [ ] `cell` `composition/cell.rs`: the factory over the hosted composition, the `observe` loop, the admin API server, stress steps `orgRetire` and `twoOrg*` (after the hosted gateway).

## Adversarial review

Pending.

## Verification

- `spec_cellhost_002_*` in `crates/nessa-gateway/src/cell/slot.rs`: every event from every reachable slot, with the model's rules checked on each.
- `spec_cellhost_001_*` and `spec_cellhost_003_*` in `crates/nessa-gateway/src/cell/host.rs` and `slot.rs`.
- The conversation stress suite does not reach this code yet: no running gateway builds a cell until `composition/cell.rs` exists. Its steps (`orgRetire`, `twoOrgIsolation`, `twoOrgAgents`, `twoOrgTelemetry`) stay placeholders until then.
