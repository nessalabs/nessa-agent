---
id: gateway-parent-stop-children
title: Reach a parent's owned threads when stopping it
kind: statechart
status: implemented
parent: gateway
summary: Stop reaches the owned threads whose conversations exist, and leaves
  out a lifetime whose conversation was never made instead of refusing.
sources:
  - crates/nessa-conversation/src/application/service/parent_stop.rs
  - crates/nessa-conversation/tests/conversation/parent_stop.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ParentStopChildren.tla
  config: tla/services/gateway/ParentStopChildren.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T01:18:55.779Z
  config: tla/services/gateway/ParentStopChildren.cfg
  modelDigest: a62659d51393cb417f7bbebf63e69fa8bc35c1f6b88a666f8a97482d5a6654c6
  states: 10
  held:
    - TypeOK
    - StopIsAnswered
    - StoppedEndsTheFamily
  broke: []
  unchecked: []
---
# Reach a parent's owned threads when stopping it

An agent's `create_thread` has two owners. The ownership graph reserves the
thread's lifetime first, then the conversation store makes its conversation.
A gateway killed between the two leaves the lifetime reserved and open with
no conversation. Recovery cannot tell whether a creation it has no command
for was ever started, so it leaves the lifetime as it is and does not invent
a conversation.

Stop walks the parent's open lifetimes to find the turns its children are
running. Turns are the conversation's fact, not the graph's: a lifetime
whose conversation was never made has no turn to stop. Stop leaves it out
the way it leaves out an erased one. It used to require every lifetime to
have a conversation and refused the whole Stop `conversation_not_found`,
so the parent's turn kept running and every later Stop was refused the same
way.

Leaving it out loses nothing. Stop selects under the thread admission lock,
which creation holds too, so in a running gateway it never meets a creation
half done. A creation retried after a restart gives the thread no turn, and
its first message comes from the parent's turn, which the captured Stop
refuses.

```mermaid
stateDiagram-v2
    [*] --> Reserved: create_thread reserves the lifetime
    Reserved --> Made: the conversation is made
    Reserved --> Orphaned: the gateway is killed first
    Made --> Working: the parent's turn sends it work
    Working --> Made: its turn ends
    Orphaned --> Orphaned: Stop leaves it out
    Made --> Made: Stop finds no turn
    Working --> Made: Stop ends its turn
```

## Bounded rule model

One parent turn, one owned thread and one restart. The model holds that a
Stop of a running parent turn is never refused for a thread it owns
(`StopIsAnswered`) and that a Stop that answered left neither the parent's
turn nor its thread's running (`StoppedEndsTheFamily`). Negative controls
restore the old refusal of a lifetime with no conversation, and drop the
cascade's stop of a running child turn; each breaks its rule. Graph
traversal paging, report withdrawal, authorization and the durable root
digest are owned by [the parent Stop model](parent-stop.md).
