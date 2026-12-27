---
id: "gateway-record-reads"
title: "Bounded physical history reads"
kind: "operation"
status: "mixed"
summary: "An authorized reader can page through saved conversation records
  without starting an agent."
sourceRevision: "85277a20a24ca5a0bb1bf8dcdb59593de3ec8577"
parent: "gateway"
sources:
  - "crates/nessa-gateway/src/product/socket.rs"
  - "crates/nessa-gateway/src/product/socket/passive_reads.rs"
  - "crates/nessa-gateway/src/product/socket/writer.rs"
  - "crates/nessa-gateway/src/product/record_read/dispatch.rs"
  - "crates/nessa-conversation/src/application/record_read/read.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/record_read/operation.rs"
  - "crates/nessa-conversation/src/application/record_read/principal.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/record_read/source.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/record_scope.rs"
  - "crates/nessa-server/src/core/read_workers/workers.rs"
  - "crates/nessa-webhook-delivery/src/webhooks/application/admission.rs"
  - "crates/nessa-webhook-delivery/src/webhooks/application/source.rs"
  - "crates/nessa-webhook-delivery/tests/webhooks/infrastructure/source.rs"
  - "crates/nessa-client-core/tests/protected/deadline_stream.rs"
diagramLinks: {}
model:
  spec: tla/services/gateway/RecordReadOwnership.tla
  config: tla/services/gateway/RecordReadOwnership.cfg
modelCheck:
  sourceRevision: "85277a20a24ca5a0bb1bf8dcdb59593de3ec8577"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:23.301Z
  config: tla/services/gateway/RecordReadOwnership.cfg
  modelDigest: f55de688f55c858e0f52a8c5fc42da3ecdbc9f5cecbe2240b0837d9c8b93f065
  states: 8
  held:
    - RetainedUntilJoin
    - ReleaseBeforeSend
  broke: []
  unchecked: []
---
# Bounded physical history reads

An authorized reader can page through saved conversation records without starting an agent. Nessa limits both the number of records and the bytes in each response.

The read holds its source and capacity until completion, timeout and cleanup have settled. Closing the socket does not instantly make unfinished read resources available. After the source joins, response ownership remains while queued and is released after encoding and size checks, before any physical send. A stalled send does not keep that read lease. Downloading records and applying them to a receiver's local history are separate steps.

The chart follows the mounted receiver route. The principal entry below is an
inner use case and is not mounted as a product command or background reader.

```mermaid
stateDiagram-v2
    [*] --> Reserved: Obtain socket and global capacity
    Reserved --> Admitted: Fresh access, receiver and conversation checks
    Reserved --> Refused: Admission rejected
    Admitted --> Reading: Hand capacity lease to tracked source thread
    Reading --> Encoding: Source joined / return result and lease
    Reading --> TimedOutRetained: Caller deadline / source still owns capacity
    TimedOutRetained --> ReleasedAfterTimeout: Source exits and joins / discard old result
    ReleasedAfterTimeout --> [*]: Source capacity released
    Encoding --> Queued: Exact scope and bounded JSON verified
    Encoding --> Released: Invalid or oversized result
    Queued --> Released: Writer selects valid bounded frame / release slots and read lease before send
    Queued --> Released: Deadline or socket teardown
    Released --> Sending: Encoded response still valid / begin physical send
    Sending --> Finished: Send succeeds, fails or socket is torn down
    note right of TimedOutRetained
        Returning a timeout does not release the source permit.
        The tracked source owns it until joined.
    end note
```

## Principal source reads

A registered webhook principal can be checked for one conversation without a
receiver binding or product session. The inner use case first reserves the
composition-owned global read slot without waiting. It then holds the current
credential, holds that principal's exact grant revision and asks the existing
webhook Cedar policy against the actual conversation metadata. Another chat,
organization, owner or credential, a stopped lifetime, or a stale epoch refuses
before physical source I/O. Capacity refusal starts no authority wait.

Principal and receiver selectors remain different types and entrypoints. The
principal selector uses the existing registration UUID as its opaque replication
consumer ID, matching the durable outbox. It does not construct a receiver or
use paired-reader authority. Both entries use the existing tracked SDK worker,
physical identity checks, discovery limits and source join. The receiver entry
continues through its original opened-source validator.

The actual credential and grant fences and original global permit share one
application/physical owner. A reply that substitutes a different valid lease
cannot replace or release that original ownership.
Cancelling the waiter leaves those fences and capacity with the worker until
physical cleanup completes. A normal bounded result retains the same fences and original global permit;
access checks absolute expiry again. No mutex guard crosses an await, and the
worker does not acquire the result's inspection mutex. The application validates
requested and returned selectors and uses the canonical sync page validator
under composition-selected limits. A retained selector from an earlier grant
epoch cannot be used after unshare and regrant.

SDK frame payloads are binary. Later webhook composition must use the existing
recordsPage encoder and preserve its wire-record JSON, rather than treating a
frame payload as JSON. An isolated compatibility test performs that encoding and
queues both actual synthetic frames through the existing durable outbox while
the result retains its fences. Other source tests assert no physical read or
cursor/delivery change on refusal. No HTTP adapter or recipient is mounted in
these tests. A sender still requires independent current admission before POST.

## Source review checkpoint

Reviewed source `85277a20a24ca5a0bb1bf8dcdb59593de3ec8577` against this page's
prior checkpoint and published cancellation head `d947da064`. The receiver
record-read application/dispatch and client deadline fixture are unchanged;
the shared physical operation now selects the original receiver validator or
the explicit principal validator. The product socket's unrelated Auth-origin
changes retain fresh session/Cedar admission and do not create a webhook session.

Author checks passed205 webhook tests,12 canonical physical-reader tests, the
receiver scope test, seven-package Clippy,108 architecture tests/check, formatting
and diff checks. [Scoped evidence](../../../reviews/evidence/webhook-runtime/principal-source/README.md)
distinguishes ten restored mutation controls before the consumer-ID correction,
the failing/passing real outbox compatibility case, and initial fixture failures.
[Independent round one](../../../reviews/evidence/webhook-runtime/principal-source/review-1.md)
found early capacity release when an adapter replaced its returned lease. The
original global permit now shares the same owner as the fences; its regression
failed before correction and passes afterward. Three affected controls catch
substituted original permits, lost physical ownership and missing expiry checks.
[Fresh round two](../../../reviews/evidence/webhook-runtime/principal-source/review-2.md)
is clean at every priority at candidate35c11449a, with205+12+1 independent tests
passing. It includes the later fixture-only Windows handle repair; native Windows
qualification of that repair remains pending. Runtime mounting, share resolution,
supervised source/sender ownership, recipient E2E and platform/browser qualification
of this source remain open. The existing chart was not visually re-rendered; no
Nessa Docs renderer checkout is available here. Unrelated state pages retain
their previous source revisions.

## Further reading

[Source](../../../../crates/nessa-gateway/src/product/socket.rs) · [Related source](../../../../crates/nessa-gateway/src/product/record_read/dispatch.rs) · [Related tests](../../../../crates/nessa-client-core/tests/protected/deadline_stream.rs)

## Bounded rule model

Owns paired read capacity transfer, timeout retention until physical source join and writer release before network send. Fresh receiver access, exact physical scope, result byte bounds and unmounted principal read use case are excluded from these ownership invariants. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `crates/nessa-conversation/src/application/record_read/read.rs`, `crates/nessa-conversation-stores/src/infrastructure/record_read/operation.rs`, `crates/nessa-gateway/src/product/record_read/dispatch.rs`.

## Busy discovery source correction

The physical read adapter at source `719dfce93892e09dcb95e86a060b6d2f42c8f3cc` distinguishes an occupied discovery checkout from an actual Preparing validation step. Occupied work waits on this stream within the same admitted read without spending a validation step; the 200 ms work clock begins when its worker is ready to discover after stream identity lookup. The source still retains its permit through queueing, the occupied wait and source join. A budget or caller-stop wake lets that wait observe its stopping condition.

The [busy discovery owner](record-read-discovery.md) contains the finite step-accounting, work-start and same-stream availability model. The existing capacity-transfer model remains scoped to source join and writer ownership; it does not acquire those new discovery guarantees by implication. The source delta, operation/source owners, cache wait and their named regressions were inspected. This is a partial update: the broad page checkpoint and historical principal/webhook evidence above remain unchanged. No application suite or platform qualification was run. The shared server Timer now reexports `nessa-timer`; physical record-read work budgeting continues to use its own injected/read-worker stop boundary and runtime wait, rather than asserting a new scheduling lifecycle.
