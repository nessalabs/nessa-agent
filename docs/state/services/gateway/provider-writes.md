---
id: gateway-provider-writes
title: Send a comment or a reaction to a provider
kind: statechart
status: proposed
parent: gateway
summary: A comment is journaled before it is sent, sent once, and a lost reply
  or a restart leaves it "unknown" and never resends it. A reaction is a
  wanted state sent one write at a time per target; after a lost reply or a
  restart the gateway reads the issue again before sending more. Cedar is
  checked at dispatch, and "applied" is only said after the provider answered.
sources:
  - docs/state/tla/services/gateway/ProviderWrites.tla
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderWrites.tla
  config: tla/services/gateway/ProviderWrites.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T06:34:29.589Z
  config: tla/services/gateway/ProviderWrites.cfg
  modelDigest: 0f2dc8da90ede0369fb44fd50ff57bd6487ee099526b5bd4f63091994f6f701b
  states: 582
  held:
    - CommentPostedAtMostOnce
    - AppliedIsTrue
    - DeniedSentNothing
    - OneReactionWriteAtATime
    - KnownIsTrue
  broke: []
  unchecked: []
---
# Send a comment or a reaction to a provider

After the GitHub switch (#2283) the only provider writes are comments and
reactions (Saurav, 2026-12-17). A status, label, title or assignee edit needs a
conditional write that GitHub does not offer, so none is sent.

## A comment

```mermaid
stateDiagram-v2
    [*] --> Intended: receipt journaled
    Intended --> Denied: Cedar refuses at dispatch
    Intended --> Dispatched: Cedar permits, sent once
    Dispatched --> Applied: provider answered
    Dispatched --> Unknown: reply lost or restart
    Applied --> [*]
    Denied --> [*]
    Unknown --> [*]
```

| Fact | Owner |
| --- | --- |
| Whether a comment was sent, and its outcome | the receipt journal, written before dispatch |
| Whether the comment exists upstream | the provider; the next read of the issue shows it |

A person who sees "unknown" can check the issue and send again, which is a new
intent. Nessa never resends a comment by itself.

## A reaction

A reaction is a wanted state, on or off, for one issue or comment. The gateway
keeps the wanted state and what it last knew upstream, and sends one write at
a time per target, only when they differ. A later toggle waits for the write in
flight. A lost reply or a restart makes the upstream state unknown: the
gateway reads the issue again before it sends anything else, so a reply that
never came cannot leave it believing the wrong state.

| Fact | Owner |
| --- | --- |
| The wanted state | the person's last toggle, in the gateway |
| The upstream state | the provider; the gateway's copy is good only until a reply is lost or the provider restarts |

## Model coverage

The [model](../../tla/services/gateway/ProviderWrites.tla) checks that a
comment posts at most once across lost replies and restarts
(`CommentPostedAtMostOnce`), that a denied comment sent nothing, that
"applied" is true upstream, that only one reaction write is in flight per
target, and that whenever the gateway thinks it knows the reaction state and
nothing is in flight, it is right (`KnownIsTrue`).
