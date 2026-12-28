---
id: gateway-hosted-restore
title: "Restore one org deployment to a point in time, in place"
kind: statechart
status: proposed
parent: gateway
summary: "One deployment's schemas d_<D> and r_<D> are restored to a point T in
  place, inside the shared cell database. adopt-restore takes the live lease,
  destroys the deployment's sandboxes, and in one transaction copies the
  schemas, writes a new store incarnation and an epoch above every live epoch,
  and raises every copied fence to it, so no zombie passes a fence. u_<D> is not
  copied; its revocation and refusal rows are keyed by the incarnation, so a row
  from before the restore never refuses a turn the restore issues again.
  Sessions are revoked and sign-in waits for the directory feed."
sources:
  - docs/state/tla/services/gateway/HostedRestore.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-postgres/src/lease.rs
  - crates/nessa-server/src/composition/deployment_command.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/HostedRestore.tla
  config: tla/services/gateway/HostedRestore.cfg
  steps:
    OldAcquire: "A leader change on the live deployment after T; the fence rises with it."
    OldAct: "A pre-restore leader, live or a paused zombie after the freeze,
      commands the sandbox it knows."
    OldWrite: "A zombie writes a d_<D> store; the store fence compares epochs only."
    Forward: "The egress proxy forwards a model request whose token matches its
      cached term, and an old request needs the old sandbox to exist."
    EgressRefresh: "The egress proxy reads D's lease row into its cache (a
      ChangeNotify wake on the lease scope, or the TTL), at any time."
    Freeze: "The operator stops the deployment's replicas and its egress work."
    Destroy: "adopt-restore lists D's instances and destroys each until its state is
      Gone, before the copy."
    RestoreEpoch: "adopt-restore: take the live lease, then copy d_<D>/r_<D>, write
      a new incarnation and the restored epoch, and raise every copied fence, in
      one transaction."
    NewAcquire: "The first replica after the restore takes the lease."
    NewAct: "The restored leader commands a sandbox it created."
    NewWrite: "The restored leader writes a d_<D> store."
    WriteRow: "A turn_revocations or budget_refusals row is written in u_<D> for the
      successor turn, before or after the restore."
    AdmitSuccessor: "The restored leader admits the successor turn it issues again,
      reading both tables under its own term."
    Spend: "A provider charges a request; its usage may arrive after the cutover."
    SignOut: "A person signs a browser out after T."
    Remove: "The provider removes a person after T; the live leader applied it."
    Unref: "The last reference to a blob is removed after T."
    CloseWindow: "T leaves the restore window."
    Gc: "The attachments collector deletes an unreferenced blob."
    RestoreData: "The copied schemas hold what they held at T; adopt-restore revokes
      every browser session."
    CatchUp: "The restored leader reads the directory feed from T's cursor."
    AdmitSession: "A browser cookie is admitted after the restore."
    AdmitMember: "A person signs in after the restore."
    ReadBlob: "A client reads a blob the restored rows reference."
    Wake: "The leader wakes a sandbox: the next generation from the record in d_<D>,
      and the provider key that names it."
    RestoreKeys: "adopt-restore destroys every sandbox of the deployment (retiring
      its key), the record's generation counter is back at T and the incarnation
      is new."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T13:34:34.764Z
  config: tla/services/gateway/HostedRestore.cfg
  modelDigest: 1ca564b1dbb0756884d98d148de5fc373bc918568001b3b349f65d7945dcb0fc
  states: 1059
  held:
    - TypeOK
    - OneControllerPerEpoch
    - NoZombieAfterCutover
    - NoZombieEgress
    - RestoredLeaderServed
    - LedgerKeepsSpend
    - NoRevokedSession
    - NoRemovedMember
    - BlobsResolve
    - NoRetiredKeyAsked
    - NoStaleRowApplies
    - Witness
  broke: []
  unchecked: []
---
# Restore one org deployment to a point in time, in place

A cell's Postgres holds many deployments. Deployment D keeps its lease row and
every store fence in schema `d_<D>`, its registry in `r_<D>`, and model usage,
turn revocations and budget refusals in `u_<D>`. The provider can restore only
a whole database, so a restore of D is: PITR the cell database to T into a
scratch database, then copy `d_<D>` and `r_<D>` back over the live rows. A
cell of one runs the same path with one deployment.

The copy rolls back the lease row and every fence to T. That is the whole
problem: a leader that ran after T, now a paused zombie, holds an epoch above
the copied fences and would pass them. And `u_<D>` is not copied, so its rows
outlive the restore while the ids they are keyed by (a successor turn's id is
derived from its predecessor) are issued again.

As built, the fenced SQL stores each have a schema of their own
(`s<store>_<D>`), and the copy takes them with `d_<D>` and `r_<D>`. The copy
leaves the three liveness tables of `d_<D>` alone (the lease row, the replica
incarnations and the leader route): they hold nothing from T. So the lease row
is never rolled back at all. It keeps the admin replica's live epoch and gets a
fresh store incarnation, which is the model's `lease' = [inc, epoch]` step.

## Who owns what

| Fact | Owner | Others |
|---|---|---|
| The term a leader holds: (store incarnation, epoch) | the lease row in `d_<D>` | runners, the egress proxy, every fence |
| The store incarnation | the lease row (locally the file `deployment.incarnation`). Three writers: schema creation (the first incarnation; locally `LocalLease` when the file is absent), `nessa deployment recreate` with it (at an epoch above the old lease epoch and every fence, so the epoch never goes back), and a restore: `adopt_restore` for a hosted one, a local `BackupRestore`, in its accept step and again before it puts the first database in place, so a second restore of one copy also makes one. A host update that is rolled back counts as a restore: `nessa host` removes the copy's name before it renames it back, and the next start makes one | tokens, sandboxes, `u_<D>` keys and the places a client follows from carry it, never choose it |
| The restored epoch | `adopt_restore`: the epoch of the grant it took on the live lease row | every copied fence is raised to it in the copy transaction |
| Which sandboxes exist | the `SandboxProvider`, listed by the deployment label | the leader's sandbox records |
| Model usage, revocations, refusals | `u_<D>`, never copied by a restore; revocation and refusal keys carry the store incarnation | budgets, admin views, the leader's admission read |
| Blob bytes | the blob store; deleted only by the attachments collector, never inside the restore window | restored references |
| Browser sessions | `BrowserSessionStore` in `d_<D>` | cookies |
| Membership | the identity provider; the registry copy follows the directory feed | sign-in admission |
| The restore window | the AWS stack (the database's backup retention, `deploy/aws/cdk/lib/data.ts`); `NESSA_RESTORE_WINDOW_HOURS` will carry it to the gateway once the collector reads it | the provider's PITR retention, the blob collector's grace |

## Steps

```mermaid
sequenceDiagram
    participant Op as operator
    participant AR as adopt_restore
    participant L as d_<D> lease row (live)
    participant SP as SandboxProvider
    participant SC as scratch database (T)
    participant Z as zombie leader (epoch e <= live)
    participant N as first replica after restore
    participant E as egress proxy
    Op->>Op: stop D's replicas and D's egress work (a paused process may survive)
    Op->>SC: provider PITR of the cell database to T
    AR->>L: acquire as slot "restore": grant.epoch = live + 1, fences raised
    AR->>SP: list_deployment(D), then destroy each instance until its state is Gone
    AR->>L: one transaction: copy d_<D>, r_<D> from SC; lease = (new incarnation, grant.epoch); every copied fence = grant.epoch; revoke browser sessions
    AR->>L: release; record the restore in AuditSink
    L-->>E: ChangeNotify on the lease scope
    E->>L: read D's term (new incarnation); drop the cached one
    Z->>L: write with epoch e
    L-->>Z: refused (e < grant.epoch)
    N->>L: acquire: epoch grant.epoch + 1
    N->>N: admit nobody until the directory feed caught up from T's cursor
```

1. **Freeze.** Stop D's replicas and D's egress work. A paused process may
   survive this (a zombie). It keeps the term it had, and an egress that
   serves D may still hold D's old term in its cache.
2. **Restore to scratch.** The provider restores the cell database to T into
   a scratch database. T must lie inside the restore window.
3. **Adopt.** `nessa deployment adopt-restore --deployment D --from SCRATCH`
   takes D's live lease as replica slot `restore` (an ordinary acquire:
   `grant.epoch` = live epoch + 1, fences raised), destroys every instance the
   `SandboxProvider` lists for D (`list_deployment`, then `destroy` until each
   `state` is Gone; an `Uncertain` answer is retried, never skipped), and only
   then, in one transaction:
   - copies `d_<D>` and `r_<D>` from the scratch database over the live rows;
   - writes the lease row as (a new store incarnation, `grant.epoch`), so the
     restored epoch is strictly above every epoch the live deployment reached;
   - raises every fence in the copied schemas to `grant.epoch`;
   - removes every browser session (reason `restored`).

   It then releases the lease and records the restore in `AuditSink`. Every
   egress that serves D drops its cached term for D on the lease scope's
   `ChangeNotify` and reads it again before it forwards for D.
4. **Start.** Start D's replicas. The first one takes the lease at
   `grant.epoch + 1`. It admits nobody until the directory feed has caught up
   from T's cursor, so a person removed after T is removed again first.

`u_<D>` is not copied. Usage a provider charged after T really happened. Its
`turn_revocations` and `budget_refusals` rows are keyed by
`(store_incarnation, conversation_id, turn_id, …)`, and the leader's
admission read filters on its own incarnation, so a row written before the
restore is ignored after it. A local `BackupRestore` does the same: it mints
a new incarnation, and its lease row comes back at the backup's epoch, so
there the incarnation in the key is the only thing that tells the rows apart.

## What the model shows about the design

- **The restored epoch must be above every live epoch.** Writing "T's epoch
  + 1" lets a zombie that ran after T pass the copied fences and write the
  restored stores (`NoZombieAfterCutover`). Store fences compare epochs only,
  so the incarnation does not help them.
- **The sandboxes must be gone before the copy.** The egress proxy checks a
  token against its cached term, and the cache may still hold the
  pre-restore term after the copy commits. If the destroy came after the
  copy, a process of the old sandbox could send a model request with its
  old token in that gap and be forwarded (`NoZombieEgress`). With the
  destroy first, no process holds a pre-restore token once the copy
  commits, so the cache's lag does not matter. Dropping the cached term on
  the `ChangeNotify` wake only shortens the time the restored leader's own
  requests are refused.
- **With that epoch, an epoch-only check is enough for runners and the egress
  proxy.** Keeping the sandboxes with runners that check only the epoch, or
  tokens without the incarnation through an egress that has read the
  restored lease row, breaks something only when the restored epoch is T's
  + 1 (`OneControllerPerEpoch`, `NoZombieEgress`; the first control keeps
  store writes out of scope so the sandbox path is what breaks). The incarnation stays in the token and the runner
  because the token's incarnation is the key the egress proxy writes `u_<D>`
  rows under, and because a local restore cannot raise the epoch above a
  lease row it has overwritten.
- **Sandboxes are destroyed anyway.** A runner that checks the incarnation
  refuses the restored leader (`RestoredLeaderServed`), and the restored
  sandbox record's generation counter would ask the provider for a key it
  already destroyed unless the key carries the incarnation
  (`NoRetiredKeyAsked`; keys are `{sandbox}-{inc8}-g{gen}`).
- **`u_<D>` keys need the incarnation.** Without it the restored leader's
  successor turn is refused by a row from before the restore: a refusal row
  is keyed by turn only, and a revocation row's run epoch repeats after a
  restore that writes T's epoch + 1 (`NoStaleRowApplies`). A witness shows a
  revocation written after the restore still refusing the successor.

## Model

`HostedRestore.tla`, five scenarios. `epoch`: up to three live terms after
T, zombies that keep commanding the old sandbox and writing stores after the
freeze, the destroy, the restore and the restored leader. `egress`: the same
terms, model requests from the old sandbox and from the restored leader, and
an egress proxy whose cached term refreshes at any time.
`ledger`: revocation and refusal rows for the successor turn before and after
the restore, and its admission. `data`: ledger rows charged before and after
the cutover, a sign-out, a provider removal and a blob unreferenced after T,
and the window closing. `keys`: wakes before and after the restore. 1059
distinct states.

| Rule | Meaning |
|---|---|
| `OneControllerPerEpoch` | no sandbox is commanded, and no store written, by two leaders under one epoch |
| `NoZombieAfterCutover` | after the restore no pre-restore leader writes a store; once the restored leader commanded a sandbox, no pre-restore leader does |
| `NoZombieEgress` | after the restore the egress proxy forwards no request of a pre-restore term |
| `RestoredLeaderServed` | the restored leader is never refused by a sandbox |
| `LedgerKeepsSpend` | every charged request has its ledger row |
| `NoStaleRowApplies` | no `u_<D>` row written before the restore refuses the successor turn after it |
| `NoRevokedSession` | no session signed out before the restore is admitted after it |
| `NoRemovedMember` | no person removed before the restore signs in after it |
| `BlobsResolve` | every blob the restored rows reference is present |
| `NoRetiredKeyAsked` | no wake after the restore asks the provider for a key it destroyed |

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `OldAct`: a paused pre-restore leader commands the old sandbox after the freeze | `DestroyHolders`, `RunnerChecksIncarnation`, `RestoredEpochAboveLive` | Keep the sandboxes, whose runners check only the epoch, and write T's epoch + 1 as the restored epoch (no store writes or model requests in scope) | `OneControllerPerEpoch` |
| `OldWrite`: a paused pre-restore leader writes a d_<D> store after the copy | `RestoredEpochAboveLive` | Write T's epoch + 1 as the restored epoch: a zombie above it passes the copied fences | `NoZombieAfterCutover` |
| `Forward`: a process of the old sandbox sends a model request after the copy, through an egress that still holds the pre-restore term | `DestroyBeforeCopy` | Destroy after the copy, with the egress term cached | `NoZombieEgress` |
| `Forward`: the same request through an egress that has read the restored lease row | `IncarnationInToken`, `RestoredEpochAboveLive`, `DestroyBeforeCopy` | Turn tokens carry the epoch but not the incarnation, the restored epoch is T's + 1, and the destroy follows the copy (the egress reads the live lease row, so only the token check is left) | `NoZombieEgress` |
| `WriteRow`: before the restore a row is written for a successor id the restore issues again | `LedgerKeyHasIncarnation` | Key u_<D> rows by ids the restore issues again, with no incarnation | `NoStaleRowApplies` |
| `Spend`: a provider charges usage that arrives after T | `LedgerOwnScope` | Ledger in the restored database | `LedgerKeepsSpend` |
| `AdmitSession`: a cookie signed out after T is presented after the restore | `RevokeSessionsOnRestore` | Keep browser sessions across the restore | `NoRevokedSession` |
| `AdmitMember`: a person the provider removed after T signs in before the feed catch-up | `AdmitAfterCatchUp` | Admit before the directory feed caught up | `NoRemovedMember` |
| `Gc`: blob GC collects an object the live rows stopped referencing but T still references | `GcGraceCoversWindow` | Collect blobs before the restore window closes | `BlobsResolve` |
| `Wake`: a wake after the restore asks for the key of a generation the restore destroyed | `KeyHasIncarnation` | Name sandbox keys by generation only: the restored record's counter asks for a destroyed key | `NoRetiredKeyAsked` |

## Negative controls and witnesses

`scripts/state-docs/probes/hosted-restore.mjs`:

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `epoch` | Restore without destroying the sandboxes, whose runners check the incarnation | `RestoredLeaderServed` |
| `epoch` | Keep the sandboxes, runners check only the epoch, restored epoch T's + 1 (no store writes or model requests in scope) | `OneControllerPerEpoch` |
| `egress` | Tokens without the incarnation, restored epoch T's + 1, destroy after the copy, the egress reading the live lease row | `NoZombieEgress` |
| `egress` | Destroy after the copy, with the egress term cached | `NoZombieEgress` |
| `egress` | Witness: the egress forwards the restored leader's request after it refreshed its term | `Witness` |
| `data` | Ledger inside the copied schemas | `LedgerKeepsSpend` |
| `data` | Keep browser sessions across the restore | `NoRevokedSession` |
| `data` | Admit before the directory feed caught up | `NoRemovedMember` |
| `data` | Collect blobs before the restore window closes | `BlobsResolve` |
| `epoch` | Finding: a zombie commands the old sandbox, then the restored leader commands the new one | `Witness` |
| `keys` | Name sandbox keys by generation only | `NoRetiredKeyAsked` |
| `keys` | Witness: a sandbox wakes after the restore | `Witness` |
| `epoch` | Write T's epoch + 1 as the restored epoch | `NoZombieAfterCutover` or `OneControllerPerEpoch` |
| `ledger` | Key `u_<D>` rows with no incarnation | `NoStaleRowApplies` |
| `ledger` | Key revocations by (turn, run epoch) only, restored epoch T's + 1 (a local `BackupRestore`) | `NoStaleRowApplies` |
| `ledger` | Witness: a revocation written after the restore refuses the successor | `Witness` |

The model leaves out the provider's PITR mechanics, the copy itself (one
transaction), connector refresh tokens rotated after T (they come back stale
and need a new consent; the runbook says so) and directory-feed retention
(the snapshot resync covers an expired cursor).
