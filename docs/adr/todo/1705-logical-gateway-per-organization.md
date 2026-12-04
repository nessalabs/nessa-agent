# 1705. One logical gateway per organization: one leader at a time, every store fenced, agents in team sandboxes

## Purpose

Let an organization's gateway run as more than one process, on any provider,
without two processes ever deciding for the same organization at once. One
process leads at a time under an epoch, every store refuses a write from an
older epoch, and agents run in a team chat's own sandbox with model calls
going through a proxy that holds the keys. This record is the contract for
enterprise piece 2 (issue
[#1705](https://github.com/nessalabs/nessa-agent/issues/1705)). It keeps
[252](252-runtime-roles-and-execution-leases.md)'s execution lease, changes
what [0009](0009-reusable-event-stream-crate.md) means by "one runtime may own
the store", and replaces [1417](1417-gateways-everywhere.md)'s "every gateway
owns only local execution" for team chats.

- **Date:** 2026-12-03
- **Status:** proposed

## Context

Today one `nessa-server` process holds an organization's records in local
SQLite, runs its agents on the same machine, and is the only thing that may
write. That is right for a laptop or a person's Cloud Box. It is wrong for a
team: the process is a single point of failure, a restart loses the team's
work in flight, and a teammate's turn runs on whichever machine the chat
happens to live on, with that machine's keys.

Saurav decided on 2026-12-03 that team (org- or group-owned) chats run their
agents in the team's cloud, never on a person's box; each team chat gets its
own sandbox that sleeps when idle; the same ACP agents run there on API keys;
every team chat is paid by the owning team (its own key, or the org key when
it sets none), with the initiator recorded for attribution only; team chats
reach only team- or org-owned connectors; and the core stays provider
neutral, with every outside service behind an application-owned port so the
cheapest provider can be chosen per adapter.

What binds is correctness under failover. A paused leader can wake up after
a successor took over and still hold open connections to every store. Many
writes are not per conversation (command streams, audits, outboxes,
connector refreshes, attachment holds), so a per-conversation lease does not
fence them. And effects that leave the cell (a webhook, a GitHub edit, a
model call) cannot be fenced by any store at all.

## Decision

**One active leader per organization deployment.** A `DeploymentLease`
(acquire, keep alive, release) hands out an `Epoch`; the lease store, not a
wall clock in the core, answers "still yours at epoch N". Replicas are named
`ReplicaId { slot, incarnation }`; a restarted process is a new incarnation
and leads again only through an acquire that raises the epoch. Standby
replicas relay each socket to the leader over a `LeaderRoute` port, so no
client ever needs a leader hint; `4010 temporary_unavailable` with
`retryAfterMs` is sent only when a replica drains. Runtime facts are keyed
by `CellId` and organization facts by `DeploymentId`, which survives a move
between cells.

**Every store keeps its own fence, one per store per organization.** On
acquire the leader raises every store's fence to its epoch before it reads
any store (raise, then replay). Each store checks the fence inside its own
apply transaction, never by reading another store's table. Writes are one
call with no transaction handle:
`apply(scope, expected_revision, write_set) -> Applied | Stale | Deposed`.
A decision that touches more than one store carries a decision id: its
intent reaches the record store first, the other stores' copies are
idempotent on that id, and a new leader rolls every recorded intent forward
after replay. The one store without a leader fence is the model-usage
ledger (below).

**Changes are announced as wake-then-read.** `ChangeNotify` says "scope X
changed since revision R" and carries no data; a wake may be lost or
repeated, and readers recover by polling the store.

**External effects are at least once with an idempotency key** derived from
the committed intent. The sender re-checks its epoch with the lease store
just before the effect; that check is best effort (it holds only while the
pause between check and send is shorter than the lease left), so the key is
the real defence. Where a target has no idempotency key, the effect carries
the decision id and the sender reads before it writes.

**Agents run in the team chat's sandbox.** `SandboxProvider` does lifecycle
only (create, start, stop, snapshot, restore, destroy) and takes credential
references and egress rules, never key values. Our runner inside the sandbox
dials the leader for the ACP stream (as paired environments did over lease
frames, retired by ADR 1417; nothing in a Cloud Box dials the gateway), on
the public origin's `/v1/sandbox-runner` route, relayed by a standby when it
lands on one; it adopts only higher epochs, and only for the store
incarnation it booted with, and stamps
each output with the epoch of the command that produced it; the leader
refuses an output from another epoch. Each turn runs as a fresh Unix user
with its own HOME; the runner owns each agent's native state; workspace git
hooks are off; the MCP grant names (conversation, turn, epoch) and travels
only on the ACP channel; connector tokens stay on the leader, which makes
connector calls itself; turn and task users reach only the model forwarder
and the runner's egress proxy, which opens only the hosts the leader derives
(a fixed default list of public package registries plus the host of each
GitHub App connector bound to the chat's profile), and the git credential
comes from the leader per request; every process of the turn's user is
killed at turn end. Host
powers a personal gateway offers (terminals, PTYs, workspace windows,
change listings) are disabled on a hosted gateway; the outcome table lists
each.

**Model calls go through a cell's egress proxy.** It is its own cell
component, holds the API keys, and accepts a per-turn token bound to
(conversation, turn, epoch, initiator, payer, sandbox workload identity).
The payer is fixed in the turn record at turn start and never re-read on
adoption. The proxy is the only writer of ledger rows, one row per upstream
request keyed by its own request id, idempotent, and it keeps usage that
arrives late because that spend happened. Budgets take a permit per request.

**The lease term is (store incarnation, epoch).** Every restore of a
deployment, local or hosted, mints a new store incarnation and writes an
epoch above every epoch the deployment reached, with every fence raised to
it; turn tokens, runner adoption, sandbox instance names and the egress
store's refusal and revocation keys carry the incarnation.

**Ports, all owned by the application layer:** `DeploymentLease`,
`LeaderRoute`, `EventStore` (with fence and change feed), `RegistryStore`,
`ConversationStore`, `IssueStore`, `OutboxStore`, `AuditSink`, `BlobStore`,
`SecretStore` with `KeyWrap` and `DeploymentSigner`, `WorkloadIdentity`,
`IdentityVerifier` with `DirectoryFeed`, `SandboxProvider`, `ModelGateway`,
`Scheduler`, and later `PlacementFeed`. Each port is stated by the guarantee
it gives and has one contract suite that every adapter runs. Vendor crates
appear only in adapter crates, `adapters/` or `infrastructure/` modules and
the server's composition wiring; `scripts/architecture/vendor-placement.mjs`
enforces it.

The types of contract 1 (`CellId`, `DeploymentId`, `ReplicaId`, `Epoch`)
live in `crates/nessa-deployment`. Every other type lands in its first
consumer's phase. The phase table, with one owner for each file, is
`docs/design/logical-gateway/phases.json`, checked by
`scripts/architecture/phase-table.mjs`; every store and background loop the
storage survey found has an outcome in a per-phase file under
`docs/design/logical-gateway/outcomes/`, rendered as
[storage-outcomes.md](../../design/logical-gateway/storage-outcomes.md).

### Verified models

Each model is checked by the state checker under 2,000 states with every
negative control failing as expected:

- [One leader per org deployment, fenced at every store](../../state/services/gateway/deployment-leader.md)
  and [external effects keyed by intent](../../state/services/gateway/deployment-leader-effects.md).
- [Teammates' turns in one team chat's sandbox, reaching only team-owned connectors](../../state/services/gateway/sandbox-turn.md)
  and [each per-turn sandbox defence is needed](../../state/services/gateway/sandbox-turn-defences.md).
- [Model requests through the cell's egress proxy](../../state/services/gateway/model-egress.md)
  and [one ledger row per request, spend within a stated bound](../../state/services/gateway/model-egress-budget.md).
- [A team connector's token refreshed once, consent bound to its attempt](../../state/services/gateway/connector-refresh.md).
- [A team's agent profile edited while its chats run](../../state/services/gateway/team-profile.md).
- [A team chat's sandbox woken, slept and adopted](../../state/services/gateway/sandbox-lifecycle.md)
  and [a lost wake](../../state/services/gateway/sandbox-lost-wake.md).
- [One org deployment restored to a point in time, in place](../../state/services/gateway/hosted-restore.md).
- [Every org, team and person cost limit held at the egress proxy](../../state/services/gateway/cost-limits.md).
- [An org's sockets routed to its cell, and a replica drained](../../state/services/cells/cell-routing.md).

The sandbox model names one accepted violation: a deposed leader's connector
call that it checked before the leader change can still leave after the
change (`CallerTurnLiveSameEpoch`). It is an external effect under the rule
above, always with the team profile's credential and only for a turn of that
chat.

## Alternatives considered

- **A lease per conversation.** It was the first plan. It fences only what is
  per conversation; command streams, audits, outboxes, connector refreshes
  and attachment holds are not, and it needs per-conversation forwarding
  between replicas, a live-fact relay and a registry watch across replicas.
  One leader per organization removes all of those. Per-conversation
  authority returns in piece 3 only when an organization is measured to
  outgrow one process, behind the same ports.
- **One fence checked in another store's transaction** ("check the lease
  table inside my write"). It holds only when every store lives in one
  database, which the provider-neutral ports do not promise. The model shows
  a zombie's write landing when the audit store checks the record store's
  fence in a separate step.
- **Let the provider's single-writer object stand in for the epoch** (for
  example a Durable Object). It ties the core to one provider and says
  nothing about the other stores. Such objects may implement
  `DeploymentLease` or `LeaderRoute` as adapters; the explicit epoch stays.
- **Send changes in the wake.** A lost or reordered wake then leaves a
  reader on stale data; the model shows a follower showing a write that was
  never committed. Wakes carry no data.
- **Mount keys in the sandbox, or inject them per sandbox at its egress.**
  A process that outlives its turn, or another person's process in the same
  sandbox, then spends with the wrong payer. A per-turn token at a proxy
  that sees every request is the only shape that also gives a per-request
  ledger; an adapter that only injects a key is not a `ModelGateway`.
- **Each person pays for the turns they start.** Rejected by Saurav on
  2026-12-03: the owning team pays, and the initiator is attribution only.
- **Keep every gateway local-only (1417 decision 3) and replicate nothing.**
  Right for personal gateways, which keep it. A team cannot depend on one
  person's machine being awake, and a restart must not lose the team's work.
- **Two processes write one store and resolve conflicts by revision only.**
  `expected_revision` alone lets a zombie's write land on the revision it
  read; the model breaks `NoCommitAfterReplay` without the fence.

## Piece 3: cells, router, cost control

A cell runs N deployment runtimes in one process, isolated by a schema and a
database role per deployment (`TenancyStore`). Placement is an epoch per
deployment held by the control plane; the router keeps only the newer
epoch, and a cell answers 421 for a deployment it does not serve. Restore
and move are per deployment: each copies only that deployment's schemas,
mints a new store incarnation and writes an epoch above every epoch it
reached, so no pre-restore leader passes a fence. Cost limits live in the
egress store, are read inside the admission lock, and count every
applicable account's spend whether or not it has a limit; the organization
limit counts all of the organization's spend. Per-conversation authority,
org moves between cells, a relay fleet, SCIM and company billing each wait
for a stated trigger
([enterprise-contracts.md](../../design/logical-gateway/enterprise-contracts.md)).

## Consequences

Easier: replicas are cheap (they decide and commit; agents run elsewhere),
so failover is a lease TTL, not a rebuild; every adapter is replaceable
behind one contract suite, so the first hosted cell can mix Postgres, an S3
bucket and a sandbox provider chosen on price; the egress proxy sees every
model request, which makes per-request ledgers, team budgets and later
Nessa-paid calls possible.

Harder: failover pauses the whole organization for one lease TTL; one
organization is capped at one leading process; every writing port takes an
epoch and every store keeps a fence; external effects need idempotency keys
and the targets that have none need a read-before-write marker; the proxy
lets a dead token through for at most one epoch-cache TTL; budgets hold
only within a stated bound when a request can cost more than its
reservation, so the reservation must include provider server-tool fees; and
code a teammate leaves in the shared workspace can run in another
teammate's turn, which is why team chats offer only team-owned connectors
and every workspace change is attributed per turn.

Signs this has stopped being right: two processes accepted as leader at one
epoch; a store write accepted below its fence; a wake that carries data; a
key value in a sandbox; a ledger row keyed by anything but the proxy's
request id; a vendor crate outside an adapter; or an organization measured
to need more than one leading process (then piece 3's per-conversation
authority starts).
