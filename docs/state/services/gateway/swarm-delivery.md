---
id: gateway-swarm-delivery
title: Messages and reports across a swarm
kind: statechart
status: implemented
sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
summary: "Messages between threads are delivered in order or cancelled, never
  lost; each finished piece of work is reported once; passive notes never start
  a turn; and a swarm settles after stops and a gateway restart."
parent: gateway
sources:
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation/src/application/service/sending/thread_reports.rs
  - crates/nessa-conversation/src/application/service/sending/thread_report_admission.rs
  - crates/nessa-conversation/src/application/service/sending/notes.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SwarmDelivery.tla
  config: tla/services/gateway/SwarmDelivery.cfg
modelCheck:
  sourceRevision: "ea562d80913bc3d4981702410a51a1bb339ea1e9"
  checker: tlc-1.7.4
  date: 2026-12-08T00:08:07.875Z
  config: tla/services/gateway/SwarmDelivery.cfg
  modelDigest: 95a0bd6aa3df36db8c55e2f30271125ae308184929e2846aedfd3013250fd84b
  states: 815
  held:
    - TypeOK
    - NoLostMessage
    - NoLostReport
    - AtMostOneLiveDelivery
    - FifoPerPair
    - PassiveNeverStartsATurn
    - OnlyOwnerTurnsSend
    - ClaimedOnlyByAWaitingCall
    - NoDeadEnd
  broke: []
  unchecked: []
---
# Messages and reports across a swarm

A coordinator thread sends work to helper threads and waits for their reports.
A message is queued, steering or passive. Queued and steering messages wait in
the target's queue and start its next turn; a passive note is only recorded.
When the work ends, the report outbox writes one report: straight to a
`subscribe` call that is still waiting for it, or into the sender's queue. A
person can stop a turn, which puts a report that was being delivered back in
the queue and holds it until the person types. A gateway restart ends or
continues each running turn.

## One message

```mermaid
stateDiagram-v2
    [*] --> Queued: queued or steering send from an owner-started turn
    [*] --> Noted: passive send
    Queued --> Delivered: the target is idle / oldest first, starts a turn
    Queued --> Cancelled: withdrawn, or the target is closed
    Delivered --> Owed: the turn ends, is stopped, or is lost in a restart
    Cancelled --> Owed
    Owed --> Claimed: a waiting subscribe call takes the report
    Owed --> ReportQueued: otherwise / into the sender's queue
    ReportQueued --> Reported: the sender is idle and no stop holds it
    Noted --> [*]
    Claimed --> [*]
    Reported --> [*]
```

## Rules the model checks

[`SwarmDelivery.tla`](../../tla/services/gateway/SwarmDelivery.tla) has one
coordinator and helpers. Sends, cancels, closes, one person stop, timeouts of
a waiting call and one restart can happen at any time.

| Rule | Meaning |
|---|---|
| `NoLostMessage` | A message is queued exactly when it sits in its target's queue. |
| `NoLostReport` | A report is queued exactly when it sits in its sender's queue. |
| `AtMostOneLiveDelivery` | A report is delivered at most once at a time. |
| `FifoPerPair` | A thread takes the oldest waiting message from the same sender first. |
| `PassiveNeverStartsATurn` | A passive note never starts a turn. |
| `OnlyOwnerTurnsSend` | Only an owner-started turn sends. |
| `ClaimedOnlyByAWaitingCall` | A report is claimed only by a `subscribe` call still waiting in an owner-started running turn. |
| `NoDeadEnd` | Until the swarm is quiet, some step that must happen is possible. |
| `EveryQueuedMessageSettles`, `EveryWorkIsReported`, `SwarmQuiesces` | Every queued message is delivered or cancelled, every piece of work is reported, and the swarm goes quiet (deep run only, under the fairness in `Spec`). |

`ClaimedOnlyByAWaitingCall` is a rule about one step; the model keeps its name
in `slipped` when a step breaks it, so the checker reports it as an invariant
with a path. `NoDeadEnd` is the part of the three liveness rules that a bounded
check can see: a swarm stuck before it is quiet would stay there forever.

## Two checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states and 20 seconds. It uses one helper and two messages.
`ControlScope` explores every behavior with one message, and with two only
when both are plain queued messages with no cancel, stop, restart or wait on
the second; it leaves out steering sends (they move exactly like queued ones),
keeps each queue within two items, follows a behavior for at most twelve
steps, and stops one at its first broken rule.
[`SwarmDelivery.cfg`](../../tla/services/gateway/SwarmDelivery.cfg) finishes
at 815 distinct states.

The deep runs have no `ControlScope` and also check the three liveness rules.
Both found no error (TLC 1.7.4, two workers). From
`docs/state/tla/services/gateway`:

| Run | Constants | Distinct states | Depth | Time |
|---|---|---|---|---|
| Wide | two helpers, two messages | 480,668 | 20 | 1 minute 54 seconds |
| Long | one helper, three messages | 2,801,628 | 26 | 20 minutes 58 seconds |

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config SwarmDeliveryWide.cfg SwarmDelivery.tla
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config SwarmDeliveryLong.cfg SwarmDelivery.tla
```

## Controls

Each control weakens one guard in the model. All eight break the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| A thread takes its newest message first | `FifoPerPair` |
| A passive note is queued like a message | `PassiveNeverStartsATurn` |
| A restart drops queued messages | `NoLostMessage` |
| The report outbox writes a report twice | `AtMostOneLiveDelivery` |
| An idle thread is not woken after a restart | `NoDeadEnd` |
| A turn an agent started sends | `OnlyOwnerTurnsSend` |
| A subscribe call keeps its claim after its turn ends | `ClaimedOnlyByAWaitingCall` |
| Stop drops the report delivery it cancelled | `NoLostReport` |

The controls are in
[`scripts/state-docs/probes/swarm-delivery.mjs`](../../../../scripts/state-docs/probes/swarm-delivery.mjs).
In the deep run of the swarm plan, "An idle thread is not woken after a
restart" broke the liveness rules, and "Stop drops the report delivery it
cancelled" broke `NoLostReport` and `EveryWorkIsReported`.

## Model coverage

Direct model: queued, steering and passive sends, `subscribe` claims that last
only while a call waits, report outbox retries, redelivery after a stop held
until the person types, cancel on withdraw and on close, and a restart that
ends or continues each turn.

Excluded: who may send at all (the [swarm access](swarm-access.md) model), the
report retry backoff's timing, and what a turn does with a message.
