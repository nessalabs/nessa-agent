---
id: gateway-swarm-access
title: Thread tools across a swarm
kind: statechart
status: implemented
sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
summary: "Across many threads, only a turn its owner started uses the thread
  tools, except that a project's lead also messages its project's chats, a child
  never gets more access than its parent, the thread limit holds, reviews and
  stops reach the turn they name, and access stays what the owner committed."
parent: gateway
sources:
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation/src/application/service/ending/parent_stop.rs
  - crates/nessa-conversation/src/application/service/reviewing/raised_access.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SwarmAccess.tla
  config: tla/services/gateway/SwarmAccess.cfg
modelCheck:
  sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
  checker: tlc-1.7.4
  date: 2026-12-26T22:14:34.070Z
  config: tla/services/gateway/SwarmAccess.cfg
  modelDigest: 61def62e2c90a8669632f5a217ce94d969ca77d1cbe3c81ca74a408b31604354
  states: 1669
  held:
    - TypeOK
    - AccessIsWhatItsOwnerCommitted
    - ParentStopReachesBusyChildren
    - StaysWithItsOwner
    - RefusedOnlyAtTheLimit
    - ReviewedCallsMatchTheirReview
    - NoCallOnAStoppedTurn
    - SpawnNeverRaises
    - SpawnNeedsAnOwnerTurnBelowTheLimit
    - SendNeedsAnOwnerTurnOrTheLead
    - CloseOnlyWhatItCreated
  broke: []
  unchecked: []
---
# Thread tools across a swarm

A swarm is a coordinator thread that starts helper threads, messages them and
closes them. [Delegate to another agent thread](agent-thread-tools.md) checks
one call's admission and [Stop captured parent and descendant turns](parent-stop.md)
checks one stop. This page takes both as given and checks what must hold when
many threads, reviews, mode changes, stops and a gateway restart interleave.

Only a turn its owner started can use `create_thread`, `send_message`,
`close_thread` and `request_access`. A turn started by an agent's message, or
woken by a report, cannot, so a working swarm is a coordinator loop inside one
person-started turn. One exception: the chat that leads a project can also
`send_message` to that project's other chats in a turn another chat's message
started ([project messages](../../../../design/features/agents/project-messages.md)).

## One thread's turn

```mermaid
stateDiagram-v2
    [*] --> Idle: created by its owner, or by an owner-started turn of its parent
    Idle --> Running: owner sends / may use the thread tools
    Idle --> Running: an agent's message or a report / may not use the thread tools, but a lead may message its project
    Running --> Waiting: a call asks for review
    Waiting --> Running: the owner allows or denies this review
    Running --> Idle: turn ends
    Running --> Idle: owner stops it or its parent / busy children stop too
    Waiting --> Idle: owner stops it or its parent
    Running --> Idle: gateway restart / the turn ends or continues later
    Idle --> Closed: closed by the thread that created it
```

## Rules the model checks

[`SwarmAccess.tla`](../../tla/services/gateway/SwarmAccess.tla) has a root
thread the person owns, children it may create, and a thread owned by someone
else. Any call, review, mode change, stop or restart can happen at any time.
One child may be made with an asked access (`create_thread`'s `access`),
which reaches every rule and keeps the model under the checker's state cap.

| Rule | Meaning |
|---|---|
| `SpawnNeverRaises` | A new child's access is at most its parent's; with no access asked, Ask outside a channel. |
| `SpawnNeedsAnOwnerTurnBelowTheLimit` | A child is made only by an owner-started turn, while fewer children than the limit are at work. |
| `RefusedOnlyAtTheLimit` | `create_thread` is refused only when the limit is reached. |
| `SendNeedsAnOwnerTurnOrTheLead` | An agent's message starts a turn only from a running turn, to a thread of the same owner: an owner-started one, or one of the chat that leads the project both are in. |
| `CloseOnlyWhatItCreated` | `close_thread` closes only a thread the caller created, from an owner-started turn. |
| `ReviewedCallsMatchTheirReview` | A call that waited for review runs only on the answer to that review. |
| `NoCallOnAStoppedTurn` | No call runs on a turn after it was stopped. |
| `ParentStopReachesBusyChildren` | A child busy when its parent was stopped is busy only in a later turn. |
| `AccessIsWhatItsOwnerCommitted` | A thread's access is always the mode its owner committed, also after a restart. |
| `StaysWithItsOwner` | A child has its parent's owner. |

The rules about one step are kept as names in `slipped` when a step breaks
them, so the checker reports them as invariants with a path. `slipped` stays
empty in every correct behavior, so it adds no states.

## Three checks

The page's own check runs through the state-docs checker, which stops at 2,000
distinct states and 20 seconds. It uses two children, a limit of one, two
turns per thread, and `ControlScope` follows every behavior for five steps
from an empty swarm (and stops one at its first broken step rule).
[`SwarmAccess.cfg`](../../tla/services/gateway/SwarmAccess.cfg) finishes at
1,567 distinct states. Five steps are enough for every control below to break
its rule; longer interleavings are the deep run's.

The deep run is exhaustive with one child, a limit of one and two turns per
thread, and no `ControlScope`. It holds every rule at 16,232,455 distinct
states, depth 25, with no error, in 20 minutes 41 seconds on two workers
(TLC 1.7.4). From `docs/state/tla/services/gateway`:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers 2 -config SwarmAccessDeep.cfg SwarmAccess.tla
```

These numbers are from before the lead could message its project's chats. That
step comes later than five steps, so the page's own check does not reach it.
[`SwarmAccessLead.cfg`](../../tla/services/gateway/SwarmAccessLead.cfg) does: it
is the deep run with one access mode instead of three, exhaustive at 209,751
distinct states, depth 19, in under a minute, with every rule held. Without the
`Leads` guard in `LeadSend` it breaks `SendNeedsAnOwnerTurnOrTheLead`.

## Controls

Each control weakens one guard in the model. All eleven break the rule named
under the page's own bounded check.

| Control | Breaks |
|---|---|
| A child outside a channel copies its parent's access | `SpawnNeverRaises` |
| A child takes an asked access above its parent's | `SpawnNeverRaises` |
| A turn an agent started uses the thread tools | `SpawnNeedsAnOwnerTurnBelowTheLimit`, `SendNeedsAnOwnerTurnOrTheLead` |
| `create_thread` ignores the thread limit | `SpawnNeedsAnOwnerTurnBelowTheLimit` |
| `create_thread` is refused below the limit | `RefusedOnlyAtTheLimit` |
| An allow is taken for a review other than the open one | `ReviewedCallsMatchTheirReview` |
| Stop leaves the turn running | `NoCallOnAStoppedTurn` |
| Parent stop stops only the parent | `ParentStopReachesBusyChildren` |
| `request_access` raises the chat itself | `AccessIsWhatItsOwnerCommitted` |
| Restart applies a mode change but forgets who committed it | `AccessIsWhatItsOwnerCommitted` |
| An agent messages another person's thread | `SendNeedsAnOwnerTurnOrTheLead` |
| `close_thread` closes a thread the caller did not make | `CloseOnlyWhatItCreated` |

The controls are in
[`scripts/state-docs/probes/swarm-access.mjs`](../../../../scripts/state-docs/probes/swarm-access.mjs).

## Model coverage

Direct model: the initiator rule, spawn access, the thread limit, the owner
boundary, review identity, stop reaching children, a mode change caught by a
restart, and a restart that continues some turns and ends others.

Excluded: one call's admission (the
[agent thread tools](agent-thread-tools.md) model), remembered permission
rules, several reviews open at once in one turn, shares beyond the owner
boundary, an agent's `stop_thread`, and the [stop capture](parent-stop.md)
itself.
