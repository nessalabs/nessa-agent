# Deployment administration: check, recreate and restore one shared deployment

## User intent

The operator of a hosted team gateway can ask whether the deployment's database
fits the build they are about to run, can wipe a deployment and start it again
empty, and can put a deployment back to an earlier point in time without a
process from before the restore ever writing to it again. This is P2-H thread
H-B. This file covers the port (`DeploymentAdministration`), its memory and
Postgres adapters, and the commands `nessa deployment check` and
`nessa deployment recreate`. The command `nessa deployment adopt-restore` comes
in a later change, when the sandbox destroy step, `AuditSink` and
`BrowserSessionStore::remove_all` it calls exist.

The restore order is the HostedRestore model
(`docs/state/services/gateway/hosted-restore.md`). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.8 and §13.1.

## Requirements

- **DADM-001** [model]: `adopt_restore` runs only for the grant that is the live lease, and refuses a scratch copy whose versions, tables or columns differ from the cell's. In one transaction it replaces the rows of every schema of the deployment with the scratch copy's, keeps the lease at the grant's epoch with a fresh store incarnation, raises every copied fence to that epoch and empties the leader route. A writer at any lower epoch is then refused by every store, the grant still holds until it is released, a second call with the same grant changes nothing and answers the same term, the next leader takes the next epoch on the new incarnation, and another deployment in the same database is untouched.
  Model rules: gateway-hosted-restore#NoZombieAfterCutover, gateway-hosted-restore#OneControllerPerEpoch
  Required scenarios: memory-contract, postgres-contract
- **DADM-002**: `schema_report` names every registered part of the deployment's database with the version found and the version this build needs, and writes nothing, not even for a deployment that never started. A part from another version is reported as a conflict, fails `nessa deployment check`, and refuses a restore as `Mismatch`.
  Required scenarios: a-new-deployment-reports-nothing-and-creates-nothing, another-version-is-reported-and-refuses-a-restore, check-lists-every-part-and-writes-nothing
- **DADM-003**: `recreate` is refused unless it is confirmed with this deployment's id and no replica holds the lease. It then drops every schema of the deployment and makes the registered parts again in one transaction, so the next leader starts at the first epoch on a new store incarnation.
  Required scenarios: recreate-needs-this-deployments-id-and-a-free-lease

A gateway that finds a part from another version does not start and does not
change the database. The stress step `schemaRefusal` (in `two-replica.mjs`)
holds that end to end with `check` and `recreate`.

## Plan

- [x] `port` `DeploymentAdministration` with `AdminError::NotThisDeployment` added to §2.8.
- [x] `memory` `MemoryDeployment` over `MemoryLease`.
- [x] `contract` `administration_contract`, run by both adapters.
- [x] `postgres` `PostgresAdministration`: the schemas are given as `SchemaLayout`s (never found by a name pattern), rows are copied in foreign-key order, sequences follow, liveness tables are not copied.
- [x] `commands` `nessa deployment check` and `recreate`.
- [x] `stress` `schemaRefusal`.
- [ ] `restore-command` `nessa deployment adopt-restore` (§13.1 order) and the `hostedRestore` step.
- [ ] `notify` the copy's commit wakes the deployment's lease scope, with the hosted egress that listens for it.
- [ ] `audit` `deployment.recreated` and `deployment.restored` in `AuditSink` (P2-3 stage 3).
