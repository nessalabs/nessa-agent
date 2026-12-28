---
id: gateway-external-events
title: External event admission
kind: flow
status: implemented
summary: Signed HTTP events can queue one turn in a configured conversation.
parent: gateway
sourceRevision: "7763614c1998cc428a9b6043cbe1ab10cebe6ec4"
sources:
  - crates/nessa-gateway-cloud/src/external_events/entrypoint/http.rs
  - crates/nessa-gateway-cloud/src/external_events/application/admission.rs
  - crates/nessa-gateway-cloud/src/external_events/domain/value_objects/identity.rs
  - crates/nessa-conversation/src/application/service/sending/mutation.rs
  - crates/nessa-gateway-cloud/tests/external_events/ingress.rs
  - docs/design/external-events.md
diagramLinks:
  Auth: auth
  Commands: client-commands
  SDK: sdk
diagramDetails:
  - diagram: 0
    node: Signed
    section: Proving an event came from its sender
  - diagram: 0
    node: Auth
    section: Current permission for a fixed target
  - diagram: 0
    node: Commands
    section: Acknowledging admission
  - diagram: 1
    node: Interrupted
    section: An interrupted delivery
  - diagram: 1
    node: Dispatched
    section: Execution and cancellation
model:
  spec: tla/services/gateway/ExternalEvent.tla
  config: tla/services/gateway/ExternalEvent.cfg
modelCheck:
  sourceRevision: "7763614c1998cc428a9b6043cbe1ab10cebe6ec4"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:19.161Z
  config: tla/services/gateway/ExternalEvent.cfg
  modelDigest: 05af005c72748b4c44a8ad0c6a003f6dd10b2fe50934b7c5f40767a6e73fe319
  states: 12
  held:
    - OneEventIdentity
    - AckIsDispatch
  broke: []
  unchecked: []
---
# External event admission

A signed HTTP event can queue one turn in an existing conversation. The binding
chooses the conversation and authenticated Nessa identity. Event payloads cannot
choose either. The optional router is a library primitive; the production gateway
does not mount it. GitHub and Linear registration and provider-specific signature
adapters remain future work.

This is a webhook, not a persistent bidirectional WebSocket connection. It is
separate from outbound event delivery in #896 and frontend lifecycle work in #1087.

```mermaid
flowchart LR
    Sender[External sender] --> Signed[Bounded signed HTTP event]
    Signed --> Auth[Current identity and Cedar]
    Auth --> Commands[Durable submit command]
    Commands --> SDK[Queued turn and tool permissions]
```

## Proving an event came from its sender

The HTTP adapter checks a binding-specific HMAC over the exact body and timestamp.
It rejects missing, repeated or invalid signature headers, stale or future proofs,
and invalid JSON. The body has a 16 KiB bound and a five-second read deadline.
Eight owned slots cover body reading and admission until a command result. A task
retains the slot after handoff even when the response future is cancelled. The
listener owns connection and header limits and TLS; this router creates no listener.

The [wire contract and ordering table](../../../design/external-events.md) describe
how to sign an event. These are Nessa headers, not native GitHub or Linear headers.

## Current permission for a fixed target

The binding holds a session created through Nessa Auth. Every event and replay
reads current credential and membership state, then asks the existing Cedar
`sessions.change` action. A revoked binding or missing grant cannot replay an
old success. Conversation ownership, deletion checks and tool permissions retain
their existing owners. The payload is untrusted data in the queued user message.

## Acknowledging admission

Trigger and delivery identities determine stable request and execution identities.
The existing command coordinator saves admission and attempted dispatch before
asking the SDK to enqueue. A settled receipt is durable before HTTP returns 202.
Concurrent deliveries of the same event compete for one durable command lease. An overlap may return 503 and can be retried with the same identity. Changed payloads
under the same identity conflict. This primitive introduces no second durable
queue or background redelivery worker. Each request retains at most three bounded
command records. Distinct event identities still grow the existing record store;
there is no total stream quota or timed receipt pruning in this slice.

```mermaid
stateDiagram-v2
    [*] --> Checking
    Checking --> Refused: Invalid proof or input
    Checking --> Accepted: Current authority allows and save commits
    Accepted --> Attempted: Attempt save commits
    Accepted --> Unconfirmed: Target or storage check fails
    Attempted --> Unconfirmed: Dispatch or terminal acknowledgement fails
    Attempted --> Dispatched: Enqueue and terminal receipt commit
    Attempted --> Interrupted: Retry finds no terminal receipt
    Dispatched --> Dispatched: Same event replay
    Checking --> Unconfirmed: Authority or storage unavailable
```

The chart shows durable Accepted and Attempted stages alongside observed HTTP
outcomes. Unconfirmed and Interrupted are response outcomes, not new persisted
receipt stages. An interrupted receipt remains Attempted in the command store.

## An interrupted delivery

A lost answer can leave the sender unsure whether admission happened. It should
retry the same delivery identity with a fresh signature. If the durable record
shows an attempt without a terminal outcome, the router returns 409 interrupted.
It does not automatically repeat the effect. An operator must inspect the saved
turn before deciding whether a new event is appropriate. A 503 likewise does not
prove the absence of effects. The sender retains failed deliveries.

## Execution and cancellation

202 means dispatched, not completed. The existing conversation view reports the
turn's execution, failure or pending permission. Exact-turn stop cancels through
the existing command API. Replaying the same event after a failed or cancelled
turn returns its original dispatch receipt. An intentional new execution needs a
new event identity. No exactly-once external tool-effect guarantee is made.

## Validation and review scope

The new HTTP tests use a real loopback listener, real Cedar, the SQLite command
store and the SDK runner, with test-only credentials and a deterministic provider.
They exercise invalid proofs, malformed and oversized bodies, duplicate concurrency,
current authority changes, storage failure, execution failure and lost terminal
acknowledgement through restart. Deterministic cancellation of Axum service futures
checks capacity before and after command handoff; this does not simulate a TCP reset.
An admission-task failure returns uncertainty and recovers capacity. The design
table links inherited command recovery
and cancellation behavior. No production provider registration or external workflow
effects are exercised. The 18 feature tests passed on Linux. The affected package test run passed its
other targets but retains one failing, unchanged Codex process-cleanup test;
see [verification evidence](../../../../verification/external-events/README.md).
The full seven-package CI Clippy selection passed with `-D warnings`.
The fixture creates private storage beneath its temporary container, independent
of ambient Unix umask. The old fixture reproduced twelve UnsafeFile failures at
umask 022; the corrected suite passes at 022 and 077 without repairing container
permissions. Hosted canonical Chromium/WebKit, stress 42/42 and chaos 2/2 passed for the earlier
`a1994569…` merge candidate. Its sole Windows failure timed out while a capacity
test also awaited another durable admission during the released-command burst. Capacity recovery now
uses controlled pre-storage failures, and a separate single-command test proves
durable execution and replay after caller loss. No timeout increased or production
owner changed. The corrected Windows test and later head need hosted qualification;
Linux runs are not Windows evidence.
This page reviews the source commit named above. The gateway index change is
navigation only; unrelated state pages were not re-audited.

## Bounded rule model

Owns fixed binding/event request identity, current access check before each submit or replay and dispatch receipt distinct from turn completion. HMAC validation, bounded ingress slots and durable command lease internals are external shared owners. This optional router remains unmounted in production. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `crates/nessa-gateway-cloud/src/external_events/application/admission.rs`.
