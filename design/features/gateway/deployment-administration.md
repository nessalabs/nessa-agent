# Deployment administration: check, recreate and restore one shared deployment

## User intent

The operator of a hosted team gateway can ask whether the deployment's database
fits the build they are about to run, can wipe a deployment and start it again
empty, and can put a deployment back to an earlier point in time without a
process from before the restore ever writing to it again. This is P2-H thread
H-B. This file covers the port (`DeploymentAdministration`), its memory and
Postgres adapters, and the commands `nessa deployment check`,
`nessa deployment recreate` and `nessa deployment adopt-restore`.

The restore order is the HostedRestore model
(`docs/state/services/gateway/hosted-restore.md`). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.8 and §13.1.

## Requirements

- **DADM-001** [model]: `adopt_restore` runs only for the grant that is the live lease, and refuses a scratch copy whose versions, tables or columns differ from the cell's. In one transaction it replaces the rows of every schema of the deployment with the scratch copy's, keeps the lease at the grant's epoch with a fresh store incarnation, raises every copied fence to that epoch, moves the lease deadline one ttl ahead and empties the leader route. It refuses a source that is the cell itself or that holds a fence above the grant's epoch. A writer at any lower epoch is then refused by every store, the grant still holds until it is released, a second call with the same grant changes nothing and answers the same term, the next leader takes the next epoch on the new incarnation, and another deployment in the same database is untouched.
  Model rules: gateway-hosted-restore#NoZombieAfterCutover, gateway-hosted-restore#OneControllerPerEpoch
  Required scenarios: memory-contract, postgres-contract, a-source-that-is-the-cell-or-another-line-is-refused, the-grant-outlives-a-copy-longer-than-its-ttl, a-real-sql-store-is-restored-and-refuses-the-older-epoch
- **DADM-002**: `schema_report` names every registered part of the deployment's database with the version found and the version this build needs, and writes nothing, not even for a deployment that never started. A part from another version is reported as a conflict, fails `nessa deployment check`, and refuses a restore as `Mismatch`. The commands need only `NESSA_DEPLOYMENT_DATABASE_URL` and `NESSA_DEPLOYMENT_ID`, never a replica's slot or identity.
  Required scenarios: a-new-deployment-reports-nothing-and-creates-nothing, another-version-is-reported-and-refuses-a-restore, check-lists-every-part-and-writes-nothing, administration-needs-only-the-database-and-the-deployment-id, schema-refusal-check-and-recreate
- **DADM-003**: `recreate` is refused unless it is confirmed with this deployment's id and no replica holds the lease. It then drops every schema of the deployment and makes the registered parts again in one transaction, on a new store incarnation. The epoch never goes back: the new lease starts above the old lease epoch and every fence, and the new fences start there too, so a process of the old deployment is refused by the new stores. When the deployment has its own database role, every call acts as that role and a recreate leaves every schema and table owned by it.
  Required scenarios: recreate-needs-this-deployments-id-and-a-free-lease, the-old-epoch-cannot-open-or-write-any-store-before-the-new-leader-does, a-recreate-waits-for-a-write-in-flight-instead-of-deadlocking, a-deployment-under-its-own-role-is-reported-recreated-reopened-and-restored

- **DADM-004**: A restore ends every browser session of the deployment in one journal record with the reason `Restored`. Replay refuses a `Restored` record that leaves any session standing, and `remove_all` takes no other reason.
  Required scenarios: a-restore-ends-every-session-in-one-journal-record, a-restored-record-that-keeps-a-session-is-refused-on-replay
- **DADM-005**: `deployment.recreated` and `deployment.restored` go to `AuditSink`, whose hosted rows live in `a_<D>`. No restore copies that schema and no recreate drops it. Every event names its initiator: an `AuditEvent` cannot be made without one, and the hosted row also stores the database user and client address the database itself saw. `nessa deployment recreate` reads the operator's login before it changes anything and refuses when there is none. It writes its event only after the recreate happened, with the cause and the term before and after; a refused recreate writes none. The write gets 30 seconds. If the audit store refuses or does not answer, the recreate still stands, the command fails, says that the deployment was recreated and that its audit record was not written, and reports no success.
  Required scenarios: audit-records-outlive-a-recreate-and-a-restore, recreate-needs-this-deployments-id-and-a-free-lease, an-audit-that-fails-or-stalls-fails-the-command-and-says-the-recreate-happened
- **DADM-006** [model]: `nessa deployment adopt-restore --source-url URL --confirm D` runs the restore in the model's order. It refuses another deployment's id and an operator with no login before it changes anything, and it is refused while a gateway of the deployment leads. As the leader it first asks `restorable`, the read-only half of `adopt_restore`, and a scratch copy that does not fit stops it with no sandbox destroyed. It then destroys every sandbox of the deployment and goes on only when each is gone; a sandbox that will not go stops it with nothing restored. Before each listing and each destroy it asks the leadership term whether it still leads, and stops at once when it does not, so it never destroys a sandbox of the leader that replaced it. Whenever it asked a sandbox to go it writes `deployment.sandboxes_destroyed` with each sandbox's name, the outcome, the cause and the operator, also when the restore then stops or the copy is refused, and it writes `deployment.restored` only after a copy. It then calls `adopt_restore`, writes `deployment.restored` with the epoch and the store before and after, and ends every browser session with the reason `Restored`. A refused copy ends no session and writes no restored event. A copy whose answer is lost (the store was unavailable) is asked again with the same grant, which answers the term a commit wrote; if the answer stays lost the command says it is not known whether the deployment was restored, never that nothing was. When the audit or the session removal fails after the copy, the command fails, says that the deployment was restored and names every step still owed (both, when both fail), and reports no success.
  Model rules: gateway-hosted-restore#NoRetiredKeyAsked, gateway-hosted-restore#NoZombieEgress, gateway-hosted-restore#NoRevokedSession
  Required scenarios: sandboxes-are-destroyed-before-the-copy-and-sessions-end-after-it, a-sandbox-that-will-not-go-stops-the-restore-before-the-copy, a-source-that-does-not-fit-destroys-no-sandbox, a-wrong-id-or-no-login-changes-nothing, a-refused-copy-ends-no-session-and-records-nothing, losing-the-lease-stops-the-destroying-at-once, a-copy-refused-after-the-destroy-still-records-the-sandboxes, a-copy-whose-answer-is-lost-is-asked-again-and-never-called-not-restored, a-failed-audit-or-session-removal-is-reported-and-never-a-success, hosted-adopt-restore-from-scratch

A gateway that finds a part from another version does not start and does not
change the database. The eval story `verification/eval/enterprise/stories/pair-schema-refusal.ts`
holds that end to end with `check` and `recreate`. The eval story
`verification/eval/enterprise/stories/pair-hosted-restore.ts` runs `adopt-restore` against a real deployment and a scratch
copy made with `pg_dump`: it is refused while a gateway leads and for another
deployment's id, and afterwards the record store holds exactly what the restore
point held, the audit has one `deployment.restored` row with the operator, and
the next leader starts above the restore's epoch. A browser signs in before the restore
point and another after it, and the command must end exactly the one the
restore point held: the session journal is read after the copy and written at
the restore's epoch.

## Adversarial review

Round 1 (authority review and an adversarial reviewer, before the first push)
found that `recreate` started the new deployment at epoch 1. Every fence
compares epochs only, so a process of the old deployment, at a higher epoch,
would have passed the new fences. The structural cause was one rule held in
two places: the lease chose the epoch and each store's fence trusted it, while
`recreate` reset one without the other. The fix makes the epoch monotone over
the deployment id's whole life (DADM-003) and the contract now runs a zombie of
the old deployment against the recreated stores. The same round moved copies of
owner facts (lock key, table names, fence cells) back to their owners, made the
memory adapter's check and write one step under one lock, and added the source
refusals and the deadline extension in DADM-001.

Round 2 found the same defect still open for one store. `recreate` dropped
the record store's schema, and a store that does not exist has no fence: the
first process to open it, at any epoch, set the fence. The contract hid this
because its harness opened the store at the new epoch before the old writer
tried. The cause is that a fence lives inside its store, so "empty" must never
mean "absent". `recreate` now empties a record store of this build's format in
place and seeds its fence, the harness hook is gone, and a test runs the old
epoch first. Round 2 also made the gateway's start and `check` ask one rule
whether a version fits (`SchemaVersion`), made a restore take every fence
table's lock before it truncates (a writer in flight used to deadlock it),
checks the source's fences before copying, and reads the scratch copy with
`search_path = pg_catalog` and no panicking reads.

Codex round 1 found two things. A recreate emptied the record tables before it
took the record store's fence, so a write in flight (fence first, then tables)
could deadlock it. Round 2 had fixed that order for a restore only: the rule
"take every fence before touching a store" lived in one of its two callers. It
is now one step (`gate`) that both a restore and a recreate run first, with a
test that holds a write open across a recreate. The other: the check that the
source is not the cell compared the cluster's system identifier, which a
point-in-time copy of the cluster shares, so the real restore source would have
been refused. The check now asks the source whether it can see a lock the
cell's own transaction holds, which is true only for the same running database.

`recreate` now makes the record store again through event-stream's own
`PostgresStore::recreate_in` (event-stream#12), in the same transaction and at
the new fence, whatever was there before, so no record store is ever absent
after a recreate.

Codex round 2 found that the audit row for a recreate did not say who ran it.
The cause was the port: an event could be built with no initiator. `AuditEvent`
now takes an `Initiator` to exist at all, so a later event cannot repeat this.
The command has no signed-in principal (it holds only the database's
credentials), so the initiator is the operator's login on the machine that ran
it, and the row also keeps what the database saw: its user and client address.

Codex round 3 asked for a test of the audit store failing. Rounds 2 and 3 were
both one rule of CODING_STANDARDS "Audit evidence is part of the behavior" met
one line at a time, so the recreate's audit was checked against the whole
section instead: identity and the term before and after (`Recreated`), cause,
initiator, a bounded delivery attempt, a failing and a stalled sink that fail
the command without undoing or hiding the recreate, and no success line without
its audit record. Durability: the row is committed by Postgres in `a_<D>`. The
gap that remains: the row is written after the recreate commits, so a command
killed between the two leaves a recreated deployment with no row. The new
store incarnation on the lease row still shows that it happened.

Codex round 4 found that the commands loaded a replica's whole settings, so a
machine with only the database address and the deployment id, which is what
the guide promises, was refused for a missing replica slot. Rounds 2 to 4 share
a cause: the command was checked through its port with stand-ins, and the
stress step ran it with a replica's environment and identity, so nothing ran
it the way an operator does. Two changes close that. `DeploymentDatabase` is
the one statement of what administration needs, and the replica's settings are
built from the same parse. The `pair-schema-refusal.ts` story now runs every
`nessa deployment` command with only those two settings and `PATH` in its
environment.

Codex round 6 came after main gained a database role per deployment
(`nd_<D>`): the cell's login may switch to that role but has no rights on the
deployment's tables as itself, and may not hand the role a schema it did not
create for it. Administration ran as the login, so every call was refused, and
a recreate would have left schemas the deployment could not reopen. The
ownership of a deployment's database parts is one more fact with one
authority: `owner` asks whether the deployment's role exists and, if so, the
whole transaction acts as it. `make_schema` is the only place a schema is made:
the login creates it for the role, then the role makes the tables. The record
store keeps its schema and drops only its tables (event-stream), so its owner
never changes. The test runs under a real login that is not a superuser.
The next round found the scratch side of a restore still read as the login:
it is a copy of the same cell, so it has the same role, and it now enters
through the same `owner` call. Every transaction that reads or writes a
deployment's tables starts there, and the test restores from a scratch
database owned by the role.

The review before the first push of the restore command found that a scratch
copy was first looked at inside `adopt_restore`, after every sandbox was
destroyed, so a mistyped address cost a healthy deployment its sandboxes. The
cause was a check that existed only inside the write. `restorable` is now the
same code path as `adopt_restore` without the write (`with_source`), so the
command asks before it destroys and the copy asks again in its own
transaction. The same review found a failed session removal hid a failed audit
write; the command now reports both.

Codex round 1 on the restore command found two more of the same kind: a copy
whose commit answer is lost was reported as "nothing was restored", and
sandboxes destroyed before a stop left no audit record. Both came from one
shape: the command had two outcomes (done or refused) and one audit event
(success). It now has three outcomes for the copy (restored, refused, not
known), each step that destroys writes its own evidence when it happens, and
one list (`owed`) carries every record that could not be written into whatever
the command says at the end.

Codex round 2: the destroy loop ran on the grant it was handed and never asked
whether the lease was still held, so after an expiry it could have destroyed
the next leader's sandboxes. The term's `Standing` is the authority for "do I
still lead"; the loop now asks it before every provider call. A call already
in flight when the lease ends cannot be recalled, since a provider has no
fence.

Known limits, recorded in the tracking issue: a store absent from both sides of
a restore has no fence until its first open; a scratch copy that stalls holds the cell's locks until
the operator stops the command; `recreate` reads the old lease
through this build's columns, so a lease table whose columns changed must be
dropped by hand; `recreate` does not destroy sandbox machines. The list of
chats is still a file in each replica's data folder (P2-3 stage 4 moves it to
the shared database), so a gateway that restarts on the same disk after a
restore still lists a chat made after the restore point, with its records
gone. Until then a restore must start its replicas on an empty data folder.

## Plan

- [x] `port` `DeploymentAdministration` with `AdminError::NotThisDeployment` added to §2.8.
- [x] `memory` `MemoryDeployment` over `MemoryLease`.
- [x] `contract` `administration_contract`, run by both adapters.
- [x] `postgres` `PostgresAdministration`: the schemas are given as `SchemaLayout`s (never found by a name pattern), rows are copied in foreign-key order, sequences follow, liveness tables are not copied.
- [x] `commands` `nessa deployment check` and `recreate`.
- [x] `eval` `verification/eval/enterprise/stories/pair-schema-refusal.ts`.
- [x] `restore-command` `nessa deployment adopt-restore` (§13.1 order) and `verification/eval/enterprise/stories/pair-hosted-restore.ts`.
- [ ] `notify` the copy's commit wakes the deployment's lease scope, with the hosted egress that listens for it.
- [x] `audit` `AuditSink` with memory and Postgres adapters; `recreate` writes `deployment.recreated`. The restore command writes `deployment.restored`.
- [x] `sessions` `PersistentSessions::remove_all(RemovalReason::Restored)`.
