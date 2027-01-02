---
id: gateway-background-tasks
title: Background tasks
kind: statechart
status: implemented
summary: A local or cloud command can outlive its calling agent turn and resume that
  conversation with its outcome.
parent: gateway
sourceRevision: "b957e8bdf5225ce6aabe3e6c7bf2228022851603"
sources:
  - crates/nessa-conversation/src/application/service/sending/background_tasks.rs
  - crates/nessa-conversation/src/domain/background_task/lifecycle.rs
  - crates/nessa-conversation-stores/src/infrastructure/background_tasks/mod.rs
  - crates/nessa-conversation-stores/src/infrastructure/background_tasks/runner.rs
  - crates/nessa-server/src/composition/background_tools.rs
  - crates/nessa-server/tests/background_run_binary.rs
  - crates/nessa-conversation/tests/conversation/background_tasks.rs
  - src/desktop/workspace/adapters/gateway/gateway-steps.ts
  - src/desktop/workspace/model/transcript.ts
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Running
    section: Running beyond an agent turn
  - diagram: 0
    node: Interrupted
    section: An interrupted gateway
  - diagram: 1
    node: Waiting
    section: Returning the result to the model
model:
  spec: tla/services/gateway/BackgroundTask.tla
  config: tla/services/gateway/BackgroundTask.cfg
modelCheck:
  sourceRevision: "138755acfbc78c58c00fa6feaeefe38d170d5f85"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:13.009Z
  config: tla/services/gateway/BackgroundTask.cfg
  modelDigest: bf7f3451b8fba8f0fdf472d62eb7abb4369849262b2b900ce8b459c882219238
  states: 40
  held:
    - OutcomeBeforeDelivery
    - InterruptedIsUncertain
    - BoundedRevision
  broke: []
  unchecked: []
---
# Background tasks

An agent can start a shell command in its local workspace and continue without waiting for it.

> Since ADR 1417 (#1421) every task runs on this gateway's own machine. What
> this page says about a thread's cloud VM, SSH hosts and paired machines
> describes the retired remote path and no longer runs.
The existing tool waterfall keeps that call running until the command settles.
Completion supplies the actual outcome to the same conversation as internal model
input. The agent's reply is visible; the internal input creates no user bubble.

Normal shell calls remain available. Local background commands run on the
gateway. Cloud commands run in the thread's existing VM. SSH-host and paired
computer conversations are refused before any background command starts.
A [machine made for a thread](away-thread.md) doesn't offer them, since nobody goes
on with a session there after its turn.

```mermaid
stateDiagram-v2
    [*] --> Admitting
    Admitting --> Refused: authority, identity, capacity or storage refuses
    Admitting --> Running: original call binding saved
    Running --> Stopping: explicit cancel, deletion or shutdown
    Running --> Settled: process exit and scope cleanup observed
    Stopping --> Settled: scope cleanup observed
    Running --> Interrupted: gateway restart or VM connection lost without outcome
    Stopping --> Interrupted: gateway restarted without a saved outcome
    Settled --> [*]
    Interrupted --> [*]
    Refused --> [*]
```

## What the last run left

At start the gateway reads which tasks the last run left, once. From then on agents can start new
ones. Each leftover is then settled as interrupted and its result sent, one by one. One that fails
or crashes stays on that list and is tried again, each time a little later, and the others don't
wait for it. The list is never read a second time, so a task started since is never taken for a
leftover.

## Running beyond an agent turn

The gateway binds the task to the calling conversation, execution and native tool
call before handing execution to Shepherd. A retry with the same task identity
and command returns the original record. It cannot move the task to a later tool
row. Concurrent native calls that cannot be distinguished are refused before
execution. The representation adapter accepts Claude's direct argument object
and Codex's MCP envelope. An envelope must name the same server and tool, and
both forms pass the same command and identity validation before comparison.

Shepherd owns the command scope independently of the provider. Ending the turn
does not cancel the task. A running task keeps a cloud conversation from idle
parking. In the VM, a separate SSH session runs the gateway's verified installed
`background-run` helper; its stream retains the workspace's `InUse` token, so a
direct rest also leaves the VM running. The gateway opens only the existing VM,
with provisioning disabled. The workspace reported by its lease and the
conversation's immutable placement identify where the saved task ran.

Cancellation is checked after opening the workspace and again after helper
installation, before launching the command. Preparation keeps its existing
allocation/install owner until it answers. After preparation succeeds, a stop
received during it settles cancelled without starting a command. A preparation
error retains the interrupted outcome and unconfirmed cleanup. The command timeout measures
execution in Shepherd, while the gateway transport deadline begins after
preparation. It does not bound workspace preparation.

The helper uses the same bounded Shepherd runner as local execution. Its cleared
account environment contains no forwarded agent logins. A stop byte or stdin EOF
cancels the scope, and the helper waits for cleanup before sending its terminal
record. Its stdin descriptor is nonblocking and supports a pipe or socket, so
an unfinished input read does not hold runtime shutdown open after command exit.
Output uses the same readiness adapter, so shared stdin/stdout socket flags and
a full send buffer do not discard part of the terminal record.
The helper also drains its supervisor before leaving. The gateway validates that record and bounds the bytes read. A lost SSH
stream without a valid record settles interrupted with cleanup unconfirmed.
Terminal output travels with the final record; live output updates are not
published by this background-task API. Explicit cancellation, gateway
shutdown and conversation deletion stop the owned scope. Cancellation intent,
physical exit and verified cleanup remain separate evidence. A stop answers for
what it stops: an owner it joins whose cleanup is uncertain, or a record still
unsettled, refuses the shutdown or deletion. The service retains such a failed
owner for joining, so it can keep a cloud thread from idle rest. A record that
settled with unconfirmed cleanup before the stop (interrupted by a restart, or a
VM stream lost earlier) is different: no stop can confirm it, so it still
refuses deleting its conversation and keeps its capacity, but it does not
refuse gateway shutdown or retirement, which would otherwise keep an older
gateway in place of every update. It stays saved and the stop logs it. An owner
that only delivers a recovered outcome ran nothing and claims no cleanup.
Automatic reconciliation of that uncertainty remains outside this change, as it
is for local tasks.

Each result retains a bounded output tail. The continuation can contain less than
the retained result when the conversation's input limit is smaller; it says when
that happened and the status tool exposes the retained result. Completed records
remain until their conversation is deleted; transition audit survives that deletion, including the original command, workspace,
calling execution and initiator. If a stop audit fails, cleanup still reaches all
live owners and the supervisor, while the operation reports the audit failure.
The first stop intent remains with its owner for persistence retry.

## Returning the result to the model

```mermaid
stateDiagram-v2
    [*] --> Waiting: outcome saved
    Waiting --> Waiting: storage or submission unavailable
    Waiting --> Delivered: stable internal execution accepted or already saved
    Waiting --> Discarded: conversation missing or deleted
    Delivered --> [*]
    Discarded --> [*]
```

The saved outcome precedes the internal continuation. Its stable execution ID
lets delivery recover a lost acknowledgement without running the command or
submitting the result again. A busy conversation queues the continuation; an idle
parked conversation reopens its provider session. Current access is checked using
the original caller. Internal input does not consume held user notes or app context.

Once deletion has saved its tombstone, it withdraws pending continuation delivery
before joining task cleanup. This lets cleanup finish even when an export is
waiting for exclusive service admission. Withdrawal is separate from the first
process-stop cause. Discarded means delivery will not be retried; it does not
claim a concurrent submission was never accepted. Gateway retirement leaves
undelivered outcomes waiting for recovery.

The original waterfall row reads the persisted task outcome. Native MCP completion
only means the start request returned; it does not settle the background command.
The client keeps this row running independently of the calling turn's end.

## An interrupted gateway

A nonterminal record found at startup becomes interrupted with unknown cleanup.
Its command is not rerun, and no exit status or process cleanup is invented.
Before indexed recovery, the store streams all current records and checks that
their task, conversation, native call, revision and capacity facts agree with the
indexed row and original admission audit. A record that contradicts them or can't be
read is left as it is stored, counted in the log, and not resumed; the store opens
with the others. Reading or changing that task is refused, its tool row says so, and
it keeps the capacity its index says it holds
([STOREREC-001](../../../../design/features/gateway/store-recovery.md)).
The task's identity, command and originating conversation remain available, but
this implementation cannot adopt a surviving process after host loss.

Running work, undelivered outcomes and unknown cleanup consume admission capacity:
32 tasks globally and four per conversation. Unknown cleanup also blocks deletion
from claiming that all resources were released. Automatic reconciliation of that
uncertainty is outside this implementation; it requires operator investigation.

## Verification scope

The new orchestration tests cover original-call binding, retries, busy and parked
providers, ambiguous admission, cancellation before admission, deletion, orderly
shutdown, deletion with queued export, and interrupted restart. The conversation stress step uses a real
Shepherd command with a scripted harness through the production MCP relay and
checks the existing waterfall and internal continuation in Chromium and WebKit.
The fake VM stress regression exercises repeated idle sweeps while a command
runs, rest after completion, transport interruption settlement, and restart
without replay. Stream tests run real local Shepherd processes to check EOF
cleanup, cancellation ordering, timeout, output bounds, and rejected records.
The workspace regression checks that a background stream retains `InUse` after
its runtime is dropped. A real CLI pipe test checks the helper and cleared secret
environment. No paid VM is provisioned by these checks. Real Boat connectivity,
provider-owned shells outside this API, live output publication, and process
adoption after a gateway crash are excluded.

A disposable Linux loopback OpenSSH check runs the actual helper through exit,
timeout, explicit stop and stdin EOF. EOF returns a cancelled outcome with cleanup
confirmed. Killing the SSH client removes the observed command, child and
grandchild; a raw-shell control survives the same connection loss. This is
component evidence for that process tree, not a separate VM or arbitrary
unobserved scope members. Gateway interruption settlement and restart are tested
separately. The [CI follow-up receipts](../../../../verification/conversation/evidence/1218-vm-background/ci-followup/README.md)
retain these limits and the browser regression controls.

## Bounded rule model

Owns one admitted task's first stop, immutable terminal outcome, interrupted cleanup uncertainty and one-way continuation disposition. Process execution, capacity admission, persistence CAS and delivery deduplication remain separate unmodeled boundaries. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `crates/nessa-conversation/src/domain/background_task/lifecycle.rs`.

## Source review checkpoint

Reviewed source `b957e8bdf5225ce6aabe3e6c7bf2228022851603` against checkpoint
`8fb90870e6cb63fe7a6f5ad982301fd46883b1bc`, including current main `8fc0370`.
The listed owners are unchanged except for the transcript's optional `retried`
flag, which does not change background tool-row identity. The review traced
admission, target binding, preparation cancellation, workspace holds, bounded
outcomes, EOF cleanup and interruption/restart ownership. The fixture corrections
retain the real settings store and install the CLI; browser checks now await
the initial account read and the expected list preview. Current-main component
and browser receipts are recorded separately from platform and Boat coverage.
The existing
bounded-rule model and its historical `modelCheck` receipt were not refreshed
or rerun; VM transport and physical cleanup remain outside its stated scope.
The Markdown references and diagram-detail targets were checked; chart rendering
was not inspected in a Nessa Docs renderer.

On 2 January 2027 only "An interrupted gateway" was checked again, against
`8897a6e59973daee3bdbe13b1c325e6ee00e886b`, for entries that can't be read. The
rest of the page was not, so its checkpoint stays where it was.

On 2 January 2027 "What the last run left" was added and checked against
`990ab4bd1c8e317b70abe996bcc53d147361908a`. The rest of the page was not checked then.
