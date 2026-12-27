# Cell host

## User intent

A hosted cell runs many organizations' deployments, each in a runtime the cell holds (since 2026-12-06 a gateway process per organization, see [cell of gateway processes](cell-process.md)). When the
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
  Required scenarios: many-requests-share-one-start, a-row-that-is-not-serving-is-refused-with-its-epoch, a-suspended-deployment-is-closed-and-resumes-after-it-stopped, admit-itself-closes-a-runtime-whose-row-left-serving, a-start-that-is-no-longer-wanted-is-closed-when-it-comes-back, a-failed-start-refuses-its-waiters-and-the-next-request-tries-again, a-waiter-learns-its-own-start-failed-after-a-later-start-failed, a-waiter-learns-its-start-failed-after-the-row-left-and-came-back, in-every-order-a-request-whose-start-failed-starts-nothing-more, a-start-that-panics-counts-as-failed, a-runtime-that-panics-on-close-does-not-keep-others-open, a-runtime-that-panics-while-stopping-frees-its-slot, a-request-caught-by-shutdown-does-not-hold-the-host
- **CELLHOST-002** [model]: A deployment has at most one start in flight or runtime holding its stores; no runtime is open once the host has read a row that is not Serving; no request works on a runtime that was told to stop; a result for another generation changes no slot.
  Model rules: cells-deployment-host#OneRuntime, cells-deployment-host#HandedOnlyWhenServing, cells-deployment-host#ClosedOnceKnown, cells-deployment-host#NoWorkOnClosing, cells-deployment-host#SlotMatches
- **CELLHOST-003**: A read older than the last one applied to a slot, and a read that failed, change nothing.
  Required scenarios: an-older-read-is-not-fresh, an-older-read-and-a-failed-read-change-nothing

- **CELLHOST-004**: The host itself watches every runtime it keeps, from the moment it keeps it, for `stopped`; nobody outside tells it. A runtime that ended by itself is treated as told to stop, and the next request on a Serving row starts another. A request that joined the start of a runtime that ended before the request was handed it is refused `Unavailable` and starts nothing more. An end of a runtime the slot no longer holds changes nothing.
  Required scenarios: a-lost-runtime-is-waited-for-and-the-next-request-starts-another, a-runtime-that-ended-before-it-was-kept-is-replaced
- **CELLHOST-005**: A draining host closes every runtime, refuses every request `Unavailable`, starts nothing, and is done when every slot is Idle.
  Required scenarios: a-draining-host-closes-every-runtime-and-starts-no-other

## Plan

- [x] `model` DeploymentHost model, page and negative controls.
- [x] `slot` `step`, with a walk of every reachable slot against the model's rules.
- [x] `host` `DeploymentHost` on `TenancyStore` and `RuntimeFactory`, with a fake factory.
- [x] `cell` The runtime is a gateway process per organization: [cell of gateway processes](cell-process.md).

## Adversarial review

Round 1, one independent local review with an authority review first: no
second owner, no blocker, two bugs with one cause. The host started tasks
while it held its lock, and only the start task had a guard for a task that
ends early. A request caught by process shutdown then dropped its start
under the lock and waited on itself, and a runtime that panicked while
stopping left its slot Closing for good. The host now decides under the lock
and acts after releasing it, and the stop task has the same guard as the
start task. Two rules of `step` that only the host tests would have caught,
as a hang, now have direct checks.

Round 2, Codex on the pull request: one finding. A waiter asked the slot
whether its start failed, and the slot kept only the last failed generation,
so a waiter that woke after a later start had also failed saw no failure of
its own and started a third. The cause is a result that belongs to one start
being kept on the deployment, where the next start overwrites it. The
result now belongs to the start: each start has its own outcome, its waiters
hold it, and the slot keeps nothing about a start that ended.

Round 3, Codex: one finding, the same cause from the other side. The
outcome was marked failed only when the slot answered a failed start with
its own effect, and a slot that is Closing answers it with nothing, so a
waiter whose start became unwanted, was wanted again and then failed
started another. Whether a start failed is the start's own fact, not the
slot's answer to it: the outcome is now marked from the start's result
alone, before the slot is asked.

Round 4, Codex: a third finding of the same kind (a request woken by the
row leaving dropped its start's outcome, read the row again, and started
another after the first failed). Three rounds on one rule, so the patching
stopped. What produced them: the rule was about a request, and the host
kept what it needed per wait, checked at one moment after one wake, so each
ordering that put the failure outside that moment was a new bug. The
request now owns the outcome of the start it joined for its whole life, and
the one check is where the host is about to start, join or wait, under the
lock that marks outcomes. The rule is stated per request: a request whose
start failed never starts or waits for another. A test walks every ordering
of the request's steps, the row leaving and returning, the host observing,
and a start failing or succeeding, to ten steps, with the store yielding
inside each read; run against the two previous heads it fails.

Round 5, Codex: a runtime whose `close` panics unwound the loop that closes
every deployment an observation found, so the others were never told to
close and their slots stayed Closing. Local round 1 had the same cause for
`start` and `stopped`: code the host does not own ended early. The host
makes three calls into a runtime or its factory, and each now runs behind
its own guard: `start` and `stopped` in tasks with a drop guard, `close`
caught where it is called, after the guard that frees the slot exists. A
runtime whose `close` panicked is still waited for, so its deployment gets
no second runtime until it stopped.

## Verification

- `spec_cellhost_002_*` in `crates/nessa-gateway-host/src/cell/slot.rs`: every event from every reachable slot, with the model's rules checked on each, and each slot's answer to a read and to a result.
- `spec_cellhost_001_*` and `spec_cellhost_003_*` in `crates/nessa-gateway-host/src/cell/host.rs` and `slot.rs`.
- The conversation stress suite does not reach this code yet: no running gateway builds a cell until `composition/cell.rs` exists. Its steps (`orgRetire`, `twoOrgIsolation`, `twoOrgAgents`, `twoOrgTelemetry`) stay placeholders until then.
