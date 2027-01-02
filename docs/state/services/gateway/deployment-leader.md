---
id: gateway-deployment-leader
title: "One leader per org deployment, fenced at every store"
kind: statechart
status: proposed
parent: gateway
summary: "One gateway process per org deployment holds the lease at epoch E. On
  acquire it raises every store's own fence, then replays, rolls torn decisions
  forward and adopts the sandbox; a paused leader's late writes, commands and
  outputs are dropped by epoch, and a restarted replica leads again only at a
  new epoch."
sources:
  - docs/state/tla/services/gateway/DeploymentLeader.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-deployment/src/domain/epoch.rs
  - crates/nessa-postgres/src/fence.rs
  - crates/nessa-data/src/sql/sqlite.rs
  - crates/nessa-data/src/sql/postgres.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/DeploymentLeader.tla
  config: tla/services/gateway/DeploymentLeader.cfg
  steps:
    Expire: "The lease store's deadline passes; the holder is not told."
    Acquire: "A process takes the free lease at the next epoch."
    Raise: "The new leader raises one store's own fence to its epoch, or is refused."
    Replay: "The new leader reads one store once every fence is raised."
    Repair: "The new leader copies a decision found in the records into a store that
      lacks it."
    Adopt: "The new leader tells the sandbox runner its epoch."
    Decide: "A ready leader decides one write set over all stores."
    Write: "The leader applies the next store of its write set, which answers
      Applied, Stale or Deposed."
    EffCheck: "The leader re-checks with the lease store before an external effect."
    EffSend: "The external effect reaches the outside, keyed by its intent."
    SendCmd: "A ready leader sends the sandbox a command stamped with its epoch."
    AcceptOut: "The leader commits a sandbox output to the record store."
    SbAdopt: "The runner adopts a newer controller epoch."
    SbAct: "The runner acts on one command."
    SbEmit: "The runner's work finishes with an output stamped by its command's epoch."
    DropWake: "A wake to the follower is lost."
    OnWake: "The follower wakes and re-reads the registry store."
    Poll: "The follower polls the registry store."
    OnDataWake: "The follower applies a change carried in a wake (a control only)."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T17:07:05.757Z
  config: tla/services/gateway/DeploymentLeader.cfg
  modelDigest: ffd096c1ecb44ffc1295a42e00270e322ad7d3a56da1d82ecbc6ddfbb43aef77
  states: 1826
  held:
    - EpochMonotonePerStore
    - OneWriterPerEpoch
    - NoCommitAfterReplay
    - NoTornDecision
    - WholeWritesReplayed
    - FollowerShowsCommitted
    - SandboxOneController
    - OutputFromOwnEpoch
    - Witness
  broke: []
  unchecked: []
---
# One leader per org deployment

Plan rev 2, "What changed" 1 and 5, contracts 1-5 and 8, and the lead's
round-2 decisions: **one fence per store per org**, checked inside that
store's apply transaction; **external effects are at-least-once with an
idempotency key**, the epoch re-checked against the lease store just before
each effect.

## Who owns what

| Fact | Owner | Others |
|---|---|---|
| Holder and epoch, deadline | lease store (`DeploymentLease`); the deadline is store-side | a process only *believes* it holds (`mine`) |
| Fence of store s | store s itself, one per org | never "check another table" |
| What store s committed (`log[s]`) | store s; append only | leaders keep `expected_revision` read in replay |
| A decision's write set | the leader that decided it; its **intent goes to the record store first** | other stores receive copies keyed by decision id |
| Controller epoch of the sandbox | the runner inside the sandbox (`sbEpoch`); only rises | leaders send `Adopt(E)` |
| Epoch stamped on an output | the runner, **from the command that produced it** | leader compares with its own epoch |
| Follower's view | the follower; it reads the store | a wake only says "scope changed since R" |
| Whether an effect reached the outside | nobody inside Nessa; the receiver dedups by key | |

## Leader states (one process, one epoch)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Acquiring: Acquire (epoch := E+1)
    state Acquiring {
        [*] --> Raising
        Raising --> Raising: Raise(s), one store at a time
        Raising --> Replaying: every fence at E
        Replaying --> Replaying: Replay(s) reads log[s]
    }
    Acquiring --> Repairing: all replayed
    Repairing --> Repairing: copy a torn decision (from records) at E
    Repairing --> Adopting: nothing torn
    Adopting --> Ready: send Adopt(E) to the sandbox
    state Ready {
        [*] --> Serving
        Serving --> Writing: Decide (write set, records first)
        Writing --> Serving: last store Applied
        Serving --> Effect: EffCheck (lease store: still yours at E?)
        Effect --> Serving: EffSend (key = intent id)
    }
    Acquiring --> Idle: Raise refused (fence above E)
    Ready --> Idle: any apply returns Deposed, or EffCheck says no
```

The lease store's deadline passes on its own (`Expire`). The holder is not
told, which is exactly how a paused leader becomes a zombie: its next steps
use epoch E while the lease is at E+1.

## Events and transitions

| Event | From | Effect |
|---|---|---|
| `Acquire(p)` | Idle, lease free | epoch +1; a restarted incarnation also bumps (contract 1) |
| `Raise(p, s)` | Raising | store s sets its fence to E, or refuses (fence > E) and p drops |
| `Replay(p, s)` | Replaying (all fences raised) | p reads `log[s]`; that revision is its `expected_revision` |
| `Repair(p)` | Repairing | a decision found in records but missing in store s is written to s at E with the same id |
| `Adopt(p)` | Adopting | `Adopt(E)` sent; delivery may be late, repeated, reordered |
| `Write(p)` | Writing | `apply(s, expected_revision, {x})` → Applied / Stale (re-read, retry) / Deposed (drop); one store commits one decision's write in one transaction (`OneCommitPerWrite`) |
| `SendCmd`, `SbAct` | Ready / runner | runner acts on a command only if its epoch = `sbEpoch` |
| `SbAdopt` | runner | `sbEpoch := E` only if E > `sbEpoch` |
| `SbEmit`, `AcceptOut` | runner / Ready | output stamped with its command's epoch; leader commits it to records only if stamp = E, through a fenced apply |
| `Notify`, `OnWake`, `Poll` | follower | wake may be lost or repeated; follower re-reads the store; polling recovers a lost wake |
| `EffCheck`, `EffSend` | Ready | check lease, then send with key = intent id |

## How stale async results are dropped by epoch

- **Store writes.** Each store checks the writer's epoch against its own
  fence inside the apply transaction, before the revision check. A zombie's
  write to a store the new leader has already raised returns `Deposed`.
  Stores not yet raised may still accept it, which is why the new leader
  replays only after *every* fence is raised, and then repairs torn
  decisions.
- **Revision CAS is not a fence.** A zombie whose `expected_revision` still
  matches (the new leader has not written yet) passes a CAS-only store.
- **Sandbox commands.** The runner acts only on commands stamped with its
  adopted epoch, and only raises that epoch.
- **Sandbox outputs.** The runner stamps an output with the epoch of the
  command that produced it, not the epoch it has adopted since. The leader
  accepts only its own epoch, and commits through a fenced apply.
- **Follower wakes.** A wake carries no data, so a wake that is late, lost,
  repeated or sent for a write that was then refused cannot put a wrong
  revision on screen.
- **External effects.** Nothing downstream holds a fence. The leader
  re-checks the lease just before sending. That narrows the window but
  closes it only if a pause between check and send is shorter than the lease
  remaining. What makes a duplicate safe is the idempotency key = intent id.

## Bounded rule model

The spec follows one org deployment with processes `a1` and `b1`, epoch 1 already established by `a1` and epoch 2 the acquire under test, three stores (registry, records, audit), one decision per leader over all three, one sandbox and one follower. Every invariant reads an effect log (what each store committed, what each leader replayed, what the sandbox did, what reached the outside), never a guard of the action it checks. A `scenario` chosen at Init turns the sandbox, follower, restarted replica or effects on, so each page stays under 2,000 states.

A `scenario` variable is chosen at Init and never changes, so one page checks several scopes side by side. This page's scenarios:

- `follower`: Processes `a1` and `b1`, decisions and a follower that reads the registry store by wake and poll.
- `retake`: Processes `a1`, `a2` (slot a restarted) and `b1`, decisions only. The control lets `a2` take slot a's lease without a new epoch.
- `sandbox`: Processes `a1` and `b1`, the sandbox only: adopt messages that may be late, repeated or reordered, commands and outputs.

The model's pages:

- [One leader per org deployment, fenced at every store](deployment-leader.md) checks scenarios `follower`, `retake`, `sandbox` and holds `EpochMonotonePerStore`, `OneWriterPerEpoch`, `NoCommitAfterReplay`, `NoTornDecision`, `WholeWritesReplayed`, `FollowerShowsCommitted`, `SandboxOneController`, `OutputFromOwnEpoch`.
- [External effects are at least once, keyed by intent](deployment-leader-effects.md) checks scenarios `effects` and holds `EpochMonotonePerStore`, `OneWriterPerEpoch`, `NoCommitAfterReplay`, `NoTornDecision`, `WholeWritesReplayed`, `EffectDuplicatesShareKey`, `NoEffectAfterSuccessor`.

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/deployment-leader.mjs` edits the spec in memory: it turns one
defence definition off, or puts a claim the model must be able to break into
the `Witness` slot (a witness shows a hard interleaving is reached, so the
invariants are not vacuous). Every probe narrows `ControlScope` to its
scenario; one whose counterexample needs only part of that scenario narrows it
further, so the rules it does not break are still checked under the 2,000-state
cap. The narrowing is named in the probe.

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `follower` | Read a store before every fence is raised (the new leader decides nothing, follower idle) | `NoCommitAfterReplay` |
| `follower` | Let the audit store check the record store's fence in a separate step | `NoCommitAfterReplay` |
| `follower` | Check only expected_revision, with no fence (follower idle) | `NoCommitAfterReplay`, `NoTornDecision`, `EpochMonotonePerStore` |
| `follower` | Serve after replay without rolling torn decisions forward | `NoTornDecision` |
| `follower` | Commit a records write in two transactions (part, then the rest) | `WholeWritesReplayed` |
| `follower` | Write the intent to the registry first, roll forward from the records | `NoTornDecision` |
| `follower` | Send the change in the wake and apply it | `FollowerShowsCommitted` |
| `follower` | Witness: a zombie's decision is rolled forward by the next leader | `Witness` |
| `follower` | Witness: the epoch-1 leader decides and is then refused | `Witness` |
| `retake` | Let a restarted incarnation retake its slot's lease without a new epoch (one retake, b1 idle) | `OneWriterPerEpoch`, `NoTornDecision` |
| `sandbox` | Let the runner act on any command | `SandboxOneController` |
| `sandbox` | Let a late Adopt lower the runner's epoch | `SandboxOneController` |
| `sandbox` | Stamp an output with the runner's epoch, not its command's | `OutputFromOwnEpoch` |
| `sandbox` | Accept an output without an epoch check | `OutputFromOwnEpoch` |
| `sandbox` | Witness: an epoch-1 output is pending after the runner adopted epoch 2 | `Witness` |

## What phase P2-2 builds, and where

The first P2-2 pull request builds the lease, the term and the record store's
fence; the registry and audit stores move onto their ports in the next one,
and the follower's relay in the one after.

| Model step | Code | Built |
| --- | --- | --- |
| `Acquire` | `DeploymentLease::acquire` (`crates/nessa-deployment/src/application/lease.rs`); Postgres: one `UPDATE … WHERE deadline < clock_timestamp()` bumping the epoch (`crates/nessa-postgres/src/lease.rs`); one machine: the namespace lock plus a durable epoch counter (`LocalLease`, `crates/nessa-gateway-host/src/env/namespace_lock.rs`) | yes |
| `Expire` | the lease row's deadline, kept by the database's own clock; the core never compares clocks | yes |
| `Raise(records)` | `RecordStorage::fenced(epoch)`: opening the event-stream store raises its fence before any read (`crates/nessa-session-store/src/save_batch.rs`) | yes |
| `Replay(records)` | the record runtime's replay on open, after the raise | yes |
| `Write` → `Deposed` | every event-stream append checks the fence in its own transaction; `Deposed` refuses the write | yes |
| `Write` in one commit (`WholeWritesReplayed`) | a chat save's unit and its completion reach the records store as one `append_batch` (`save_batch.rs`); SQLite and Postgres each commit that batch in one transaction (event-stream `SqliteStore::append_batch`, `PostgresStore::append_batch`). Before this, Postgres committed each event alone, so a leader killed between them left a save only it could finish, and its successor refused that chat (`leaderKill`). A save larger than one batch still spans commits, on either engine; the next writer's replay completes the sealed units of a save left open ([save takeover](../sdk/save-takeover.md)) | P2-3 |
| `Raise`/`Replay` of the registry | `RegistryStore::raise` then `load` (`crates/nessa-deployment/src/application/registry.rs`); Postgres: a fence row raised with `greatest`, and every write checks it and names the document's current revision in one transaction (`crates/nessa-postgres/src/registry.rs`); the credential registry opens on it at the leader's epoch (`LocalCredentialStore::open_shared`) | yes |
| `Raise`/`Replay`/`Write` of the SQL stores | the leader opens every fenced SQL store while it acquires, before the product reads any store (`SQL_STORES` in `crates/nessa-server/src/composition/leader.rs`): `SqlStore` raises the store's fence on open and checks it inside every write's transaction (`crates/nessa-data`; Postgres statements once in `crates/nessa-postgres/src/fence.rs`). Each is one more store `s` of the model, which checks three stand-ins for all of them; the model's rule `mine < fence` is `Epoch::against` (`crates/nessa-deployment/src/domain/epoch.rs`). One machine: the leader reads every local SQL store's fence before it takes the lease, so the local epoch starts above them all. First store: browser sessions | P2-3 |
| `Raise`/`Replay` of audits | `AuditSink` | P2-3 |
| `Repair` | roll-forward of recorded intents | with the first multi-store decision (next P2-2 PR) |
| `OnWake`, `Poll`, `DropWake` | `ChangeNotify` (wake-then-read: the Postgres adapter polls revisions, so a lost wake is recovered by the next poll); the follower's registry view comes with the relay | port yes, follower view in the last P2-2 PR |
| `Adopt`, `SendCmd`, `SbAct`, `SbEmit`, `AcceptOut` | the sandbox runner | P2-6 |
| `EffCheck`, `EffSend` | webhooks, GitHub sync | P2-3, P2-5 |

One rule the model leaves out because it only shortens a zombie's life: the
leader also stops on its own. A keep-alive answered "yours" for a request sent
at `t` proves the store's deadline is at least `t + ttl`, so the leader trusts
its term until `t + ttl − ttl/5` and ends it (`LeadershipEnd::Expired`) if no
newer answer came by then. Trust moves by the send time of the newest answer,
never its arrival, so a late answer to an older request cannot stretch it
(`Belief` in `crates/nessa-deployment/src/application/leadership.rs`, with an
exhaustive test over every arrival order). When the term ends the process
stops its jobs and exits with status 75; the fences, not this rule, are what
keep a paused leader's writes out.
A term this process drops itself, because it is shutting down for another
reason, ends as `LeadershipEnd::Released`: nobody deposed it, so the watcher
leaves the process's own exit status alone instead of reporting status 75.

### The lease port's rules

`DeploymentLease` (`crates/nessa-deployment/src/application/lease.rs`) is the
lease one process holds to lead a deployment. The store keeps the holder, the
epoch and a deadline it measures itself; the core never compares clock
readings with the store, it asks and the store answers "still yours at epoch
N" or not. How the deadline is kept (a row update, a held session, a lock) is
the adapter's business. Every adapter keeps these rules, checked by
`lease_contract` in the crate's `contract-tests` feature:

- `join` hands out the slot's next incarnation, so two starts of one slot
  never share one.
- Each epoch is granted to one replica only, and epochs only go up.
- `acquire` succeeds only when no deadline is running, and bumps the epoch, so
  a restarted replica leads only at a new epoch. A grant promises the term for
  at least `ttl` from the moment the request was sent.
- `keep_alive` and `release` act only for the grant's own epoch and replica.
  `Held::Expired` (the deadline passed with the same holder, carrying how late
  the renewal was) and `Held::Lost` (superseded by another holder, or released)
  are both final for that grant; an unreachable store is an error, an unknown
  answer, not a loss. Releasing a grant no longer held does nothing.

`Scheduler` runs the leader's boot sweeps and loops (retries, scheduled
messages, parking, auto picks). Only a leader schedules, and every job ends
with its term, so no loop outlives the epoch it decided under; a job handed in
after the term ended never runs. A job is one of two kinds: `spawn` runs it once,
and `keep` starts it again when it crashes, a little later each time
([kept jobs](../../../../design/features/gateway/kept-jobs.md)). In a process the
adapter is a set of tasks (`TermTasks`); a serverless adapter would use alarms.

### The Postgres adapter

`crates/nessa-postgres` holds the Postgres adapters of one organization's
deployment. The core never sees a Postgres type: composition builds the
adapters and hands the core the ports.

- **Schemas.** Each deployment keeps its tables in two schemas,
  `deployment` for Nessa's own tables and `records` for the shared record
  store, where event-stream keeps its own tables and versions.
  `DeploymentSchemas::for_deployment` names them `d_`/`r_` plus the id, with
  `-` written as `_`, when that fits a Postgres name. A longer id gets
  `dh_`/`rh_` plus 128 bits of the id's digest and as much of the id as fits.
  A literal name's second character is `_` and a shortened name's is `h`.
  Deployment ids have no `_` of their own, so no short id can name a long id's
  schema.
- **Versions.** `ensure` makes a schema component present at its version.
  In an empty schema it creates the component and records the version in one
  transaction, under an advisory lock, so two replicas starting together
  create it once. A schema made by any other version is refused: hosted
  stores never migrate or recreate on their own (contract 9). Recreating one
  is an explicit operator step.
- **Lease.** The lease row's deadline is measured by the database's own
  clock (`clock_timestamp()`), so replicas never compare clocks.
- **The lease has its own connections.** `PostgresLease::open` takes
  `LeaseConnections`, not a pool: a two-connection pool that only
  `LeaseConnections::open(url)` makes, so no other store can share it. Its
  keep-alive must never wait behind the work the lease guards: when it shared
  the record store's pool, a new leader replaying and carrying conversations
  could hold every connection, and its first keep-alive waited past the
  trusted window (1.2 s of the stress TTL's 1.5 s), so the leader stopped a
  second after it won. A busy data pool cannot touch the lease now; the
  Postgres test `a_keep_alive_never_waits_for_a_data_connection` holds every
  data connection and still gets "yours" from three keep-alives.
- **Tests against a real database check order, not speed.** The database
  clock cannot be paused, so a test that needs a keep-alive to land inside a
  short TTL fails whenever the machine stalls. The independence test above
  waits as long as it must and fails only if a keep-alive never comes back;
  the lease contract runs at a 3 s TTL, so a keep-alive every half TTL has
  1.5 s to spare.
- **Pool.** The connection pool is small on purpose: at most `size`
  connections, idle ones reused, closed ones dropped. Connections are
  plaintext for now, so the database must sit on a private network. The
  first hosted deployment (P2-H) adds TLS.
- **Tests.** The tests run against the Postgres that `NESSA_POSTGRES_URL`
  names. Without it they pass without running, so `cargo test` needs no
  database; CI's store-contract job sets it.

### Leader composition

`crates/nessa-server/src/composition/leader.rs` decides who leads and what
the leader holds:

```text
Environment ─┬─ no shared deployment ─> LocalLease (namespace lock, epoch file)
             └─ NESSA_DEPLOYMENT_DATABASE_URL ─> PostgresLease (waits its turn)
                                 │
                    Leadership::lead() ─> Term at epoch E
                                 │
  older store generation started again ─> records fence probed (local only)
  record store opened fenced at E (raise, then replay) ─> product composition
  boot sweeps and loops ─> TermTasks (end with the term)
  term ends (lost or expired) ─> stop every job, exit 75
```

A gateway on one machine leads its namespace for as long as it runs, and
each start is a new epoch. A restored records image keeps the fence of the
epoch it was taken at, so before granting, the local leader raises its epoch
counter above that fence; otherwise the store would refuse to open. The
leader owns the reset of an older conversation-store generation, and runs it
before anything reads or probes a file under the conversations folder,
including that fence probe (`conversation-store-reset.md`). A replica of a
shared deployment waits until the lease is free. A waiting replica asks for
the lease again every share of the lease's time to live.

### The two-replica check

`verification/desktop/scripts/two-replica.mjs` runs two `nessa server`
replicas of one shared deployment with one Postgres between them. Build the
gateway first. `--postgres` defaults to `$NESSA_STRESS_POSTGRES_URL`. It exits
0 when every step held, 1 when a step failed, and 2 when the check could not
run because there was no database or no gateway. It runs the pair steps not
yet moved to the eval suite.

The leader checks that need a second replica moved to the eval suite's
replica pair ([deployment leader rules](../../../../design/features/gateway/deployment-leader.md)):

- LEAD-001 `killed-leader-turn-carried-on`
  (`verification/eval/enterprise/stories/pair-leader-kill.ts`): the leader
  dies in the middle of a turn. The other replica takes over at a higher
  epoch and carries the turn on.
- LEAD-001 `kills-mid-save-leave-every-chat-readable`
  (`pair-leader-kill-mid-save.ts`): the leader dies while six chats save,
  three times in a row. After each takeover the new leader must read every
  chat, and every chat ends completed. A streaming turn is saved in many
  commits (every 100 ms, or at 64 events), so a kill can cut it between them;
  the new leader's replay completes its sealed units
  ([save takeover](../sdk/save-takeover.md)).
- LEAD-002 `paused-leader-late-writes-dropped` (`pair-leader-zombie.ts`): the
  leader is paused (SIGSTOP) in the middle of a turn and woken after it lost
  the lease. Once woken it exits 75, the records are exactly what the new
  leader wrote, and the new leader keeps serving. The story sees the records,
  not the fence refusing the late write itself.

### Record store rules kept outside the code

- **Admission order.** Commands are listed in catalog order, which is the
  order stream lifetimes began. A request's stream lifetime begins only at
  its first save, under the store-wide `admissions` lock, together with that
  save's commit, so catalog order is first-commit order. Opening a stream
  admits nothing. A lifetime left empty by a failed first save began before
  the requests admitted since, so the retry resets it and a fresh lifetime
  begins at the retry. The catalog is read through the store's own interface
  and never through a private table, so the same code runs on SQLite and on
  the shared Postgres store.
- **Fenced writes.** Opening the store at the leader's epoch raises its
  fence before anything is read, and every later write from an older epoch
  is refused. Once a newer leader opens the shared store, nothing this
  process writes is kept, and its lease keeper ends the term.
- **The local epoch counter.** The counter in `deployment.epoch` is the only
  place the local epoch is kept. Each epoch is written durably before it is
  used, so a crash can skip an epoch but never reuse one. `raise_floor` moves
  the counter durably above a store's existing fence before any grant is
  made. `RecordStorage::stored_fence` reads that fence without raising it or
  creating anything, and a missing store counts as fence 0.
  `SqlStore::sqlite_fence` does the same for the local SQL stores. It opens
  them for writing, because a gateway killed part way through a write leaves
  a journal that SQLite undoes on the next open and a read-only open refuses.
  Beside it, `deployment.incarnation` holds the store incarnation of the
  local term: written once when absent and again only by a restore,
  when it is accepted and before it replaces the first database, or by a host
  update that puts its copy back. So a restart keeps it and raises the epoch.
- **Secrets in the configuration.** The shared deployment's URL can carry a
  password, so it is never printed.

### The shared credential registry

In a shared deployment, the credential registry is one document in the
`RegistryStore` under the `credentials` scope. Nothing on disk is locked:
the deployment lease is what lets one process write it, and `root` holds only
the process's private files. Opening the registry as the leader at an epoch
raises the store's fence first, so no older leader can write it after that
read. Every write sends the whole registry and names the revision this
process last read or wrote. Any answer other than a commit means another
writer moved the registry, and since only the leader writes, that writer is a
newer leader. The store is then closed for good, the same as after a failed
durable write. A write that fails without an answer may or may not have
landed, and only a re-read can tell, so that case also ends in a restart.
Offline `auth` commands in a shared deployment lead only for the command
(`lead_now` refuses when a replica already leads) and release the lease
afterwards.
