---
id: gateway-found-servers
title: Servers that something else started
kind: statechart
status: implemented
sourceRevision: "cc229c245a09fab227459ff109beb4d314f82bb8"
summary: Looks at a folder's servers can overlap, and no answer goes back to an
  older one.
parent: gateway
sources:
  - design/features/gateway/found-servers.md
  - crates/nessa-gateway-services/src/found.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/FoundServers.tla
  config: tla/services/gateway/FoundServers.cfg
modelCheck:
  sourceRevision: "cc229c245a09fab227459ff109beb4d314f82bb8"
  checker: tlc-1.7.4
  date: 2027-01-01T09:13:23.475Z
  config: tla/services/gateway/FoundServers.cfg
  modelDigest: 3caaa5a97bacd902e324da9f03d98f49168cb72fc73a0fecbadb5bb8d038401e
  states: 1741
  held:
    - NotOlderThanAsked
    - NeverBack
    - NothingIsKept
  broke: []
  unchecked: []
---
# Servers that something else started

Somebody opens the Services page of a chat, and the gateway looks for servers in the folder the
chat works in. Each look is a program that looks once and ends. Several windows can ask about
one folder at the same time. This page follows the list of one folder.
The rules are in the [plan](../../../../design/features/gateway/found-servers.md).

```mermaid
stateDiagram-v2
    [*] --> NoList
    NoList --> Looking: a look begins, and takes the first number
    Looking --> Looking: another look begins, and takes the next number
    Looking --> Looking: a look ends, newer than the list, and the list is what it saw
    Looking --> Looking: a look ends, older than the list, and the list stays
    Looking --> Looking: a look fails, and the list stays
    Looking --> NoList: the last look that was under way ends or fails
```

## Which answer a look gets

One that ends is answered with the list as it is then: its own, or that of a newer look. So an
answer is never older than its question, and never comes from an earlier look than the
answer before it. One that fails is refused, also when a list is there.

The number is taken when a look begins. Two looks that overlap can read the computer in the
other order, so a server that started in that moment can be missing from the newer one. The
next look shows it.

## When the list goes

It goes when no look is under way. Nothing old can arrive after that, and nothing keeps an old
list that could be taken for a new one. A look that waits for its place has not begun.

`nessa-ports` holds the list and refuses an older number. `found.rs` gives the numbers and
counts the looks under way.

## What the model covers

Three looks at one folder that begin, see, end and fail in any order while the computer changes. It holds
that no answer is older than its question, that none goes back, and that no list outlives its looks. It does not cover how
long a look takes, or what the program sees: the tests of `spec_foundserver_001` to `004` do.
