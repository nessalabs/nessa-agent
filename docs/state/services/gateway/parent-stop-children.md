---
id: gateway-parent-stop-children
title: Reach a parent's owned threads when stopping it
kind: statechart
status: implemented
parent: gateway
sourceRevision: "8f800a27308bd67e64ca47201e1c6bcee64edcf5"
summary: Stop reaches the owned threads that have history, and leaves out a
  lifetime whose conversation was never made or has no history yet instead of
  refusing.
sources:
  - crates/nessa-conversation/src/application/service/ending/parent_stop.rs
  - crates/nessa-conversation/tests/conversation/parent_stop.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ParentStopChildren.tla
  config: tla/services/gateway/ParentStopChildren.cfg
modelCheck:
  sourceRevision: "8f800a27308bd67e64ca47201e1c6bcee64edcf5"
  checker: tlc-1.7.4
  date: 2026-12-04T03:14:14.434Z
  config: tla/services/gateway/ParentStopChildren.cfg
  modelDigest: b0b8eb66f8524f34e62cfa7ca8911a3ffcc3a0a080344e9116c3ec4245158231
  states: 13
  held:
    - TypeOK
    - StopIsAnswered
    - StoppedEndsTheFamily
  broke: []
  unchecked: []
---
# Reach a parent's owned threads when stopping it

An agent's `create_thread` has three owners in a row. The ownership graph
reserves the thread's lifetime, the conversation store saves its record, and
its agent opens and writes the first history record. A gateway killed part
way leaves the lifetime open with no conversation, or with a conversation
that has no history yet. Recovery cannot tell whether a creation it has no
command for was ever started, so it leaves the lifetime as it is and invents
neither fact.

Stop walks the parent's open lifetimes to find the turns its children are
running. Turns are the history's fact, not the graph's: a lifetime with no
conversation or no history has no turn to stop. Stop leaves it out the way
it leaves out an erased one. It used to require both, and refused the whole
Stop `session_not_found`, so the parent's turn kept running and every
later Stop was refused the same way.

Leaving it out loses nothing. Stop selects under its family's
[thread admission lock](../../../design/agent-thread-tools.md#service-admission-order),
which creation in that family holds too, so in a running gateway it never meets a creation
half done. A thread left by a restart has no turn, and its first message
comes from the parent's turn, which the captured Stop refuses.

```mermaid
stateDiagram-v2
    [*] --> Reserved: create_thread reserves the lifetime
    Reserved --> Made: the record is saved
    Made --> Written: its agent writes the first history record
    Reserved --> LeftBehind: the gateway is killed
    Made --> LeftBehind: the gateway is killed
    Written --> Working: the parent's turn sends it work
    Working --> Written: its turn ends
    LeftBehind --> LeftBehind: Stop leaves it out
    Working --> Written: Stop ends its turn
```

## Bounded rule model

One parent turn, one owned thread and one restart at any point of the
creation. The model holds that a Stop of a running parent turn is never
refused for a thread it owns (`StopIsAnswered`) and that a Stop that answered
left neither the parent's turn nor its thread's running
(`StoppedEndsTheFamily`). Three negative controls break them: refusing a
lifetime with no conversation, refusing a conversation with no history yet,
and dropping the cascade's stop of a running child turn. Graph paging,
report withdrawal, authorization and the durable root digest are owned by
[the parent Stop model](parent-stop.md).
