---
id: gateway-thread-key
title: The key of a thread's machine
kind: statechart
status: implemented
parent: gateway
summary: A key that the person picked is read when a message starts and lent to
  the thread's own machine, which keeps it in memory only.
sources:
  - design/features/agents/thread-keys.md
  - crates/nessa-gateway-machines/src/away_keys/application.rs
  - crates/nessa-gateway-machines/src/away_keys/infrastructure/cedar/policies.cedar
  - crates/nessa-gateway-machines/src/away_keys/infrastructure/memory.rs
  - crates/nessa-away/src/application/aways.rs
  - crates/nessa-away/src/application/far_turn.rs
sourceRevision: "710371a7caf9ce2a5a44bd9e5db95b524c7414b1"
diagramLinks: {}
model:
  spec: tla/services/gateway/ThreadKey.tla
  config: tla/services/gateway/ThreadKey.cfg
modelCheck:
  sourceRevision: "710371a7caf9ce2a5a44bd9e5db95b524c7414b1"
  checker: tlc-1.7.4
  date: 2026-12-24T06:54:00.169Z
  config: tla/services/gateway/ThreadKey.cfg
  modelDigest: 8e2ae2abb32474c65d7dc9e73756ca1230a5a1bee2037e492bc5930fcc2c59a3
  states: 504
  held:
    - TypeOK
    - NothingWithoutAKey
    - ThePickedKeyRuns
    - OneAtWork
    - GoneWithTheMachine
  broke: []
  unchecked: []
---
# The key of a thread's machine

A machine that Nessa makes for a thread has no sign-in for its agent. This page
follows the key that the person picked in Settings from the vault to that machine
and to its end. The rules are in
[the sign-in of a thread's own machine](../../../../design/features/agents/thread-keys.md).

## The key there

```mermaid
stateDiagram-v2
    [*] --> NotThere: the machine is made or woken
    NotThere --> Lent: a message starts and a key is saved
    Lent --> Lent: the next message lends it again
    Lent --> NotThere: that Nessa stops, the machine rests or is deleted
```

A message without a saved key never gets this far: nothing is made, moved or sent.

The key is lent for each message, also when the machine had it already. So a key
that was changed in between is the one that runs, and nobody has to remember which
machine holds which key. A key that is removed while a message runs stays until
that machine rests.

An agent keeps the key that it was started with. So a session there belongs to one
saved key: the thread's record holds that key's id, and a message with another one
gets a new session, whose agent starts on the key that was just lent. When Nessa here
stopped in the middle of a message, that one can still run there. It is stopped
before the next message is sent, whatever its key, so that two messages are never at
work in one folder.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingWithoutAKey` | No machine is made for a message that has no key, and none is sent when the key was removed on the way. |
| `ThePickedKeyRuns` | A message runs on the key that was read right before it was sent, or fails without one. |
| `OneAtWork` | No message starts while an earlier one still runs there, on any key. |
| `GoneWithTheMachine` | A machine that rests or is gone holds no key, and no agent that has one. |

## Scenario

One thread and two keys. The person can save another key or remove it at any
moment. The machine can stop, rest or be deleted at any moment, and
Nessa here can stop in the middle of a message.

## Negative controls

| Control | Breaks |
| --- | --- |
| Start a message without a key | `NothingWithoutAKey` |
| Send a message whose key was removed after it started | `NothingWithoutAKey` |
| Lend a key only to a machine that has none | `ThePickedKeyRuns` |
| Go on in the same session after the key changed | `ThePickedKeyRuns` |
| Send a message while an earlier one still runs | `OneAtWork` |
| Keep the key on a machine that rests | `GoneWithTheMachine` |
