---
id: gateway-provider-writes
title: Send a comment or a reaction to a provider
kind: statechart
status: proposed
parent: gateway
summary: A comment is journaled before it is sent, sent once, and a lost reply
  or a restart leaves it "unknown" and never resends it. A reaction is
  repeat-safe, so a timeout or restart sends it again. Cedar is checked at
  dispatch, and "applied" is only said after the provider answered.
sources:
  - docs/state/tla/services/gateway/ProviderWrites.tla
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderWrites.tla
  config: tla/services/gateway/ProviderWrites.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T06:04:55.628Z
  config: tla/services/gateway/ProviderWrites.cfg
  modelDigest: 119219cfba370b802bbc0bd02db8e6051209a033e321dbf3a1cf17a8dd83cd08
  states: 349
  held:
    - CommentPostedAtMostOnce
    - AppliedIsTrue
    - DeniedSentNothing
    - UnknownIsFinal
  broke: []
  unchecked: []
---
# Send a comment or a reaction to a provider

After the GitHub switch (#2283) the only provider writes are comments and
reactions (Saurav, 2026-12-17). A status, label, title or assignee edit needs a
conditional write that GitHub does not offer, so none is sent.

## One write

```mermaid
stateDiagram-v2
    [*] --> Intended: receipt journaled
    Intended --> Denied: Cedar refuses at dispatch
    Intended --> Dispatched: Cedar permits, sent once
    Dispatched --> Applied: provider answered
    Dispatched --> Unknown: comment, reply lost or restart
    Dispatched --> Intended: reaction, reply lost or restart
    Applied --> [*]
    Denied --> [*]
    Unknown --> [*]
```

| Fact | Owner |
| --- | --- |
| Whether an operation was sent, and its outcome | the receipt journal, written before dispatch |
| Whether the comment exists upstream | the provider, asked through `issues_receipt` |

A person who sees "unknown" can check the issue and send again, which is a new
operation. Nessa never resends a comment by itself.

## Model coverage

The [model](../../tla/services/gateway/ProviderWrites.tla) checks that a
comment posts at most once (`CommentPostedAtMostOnce`), that a denied comment
sent nothing, that "applied" is true upstream, and that only a comment can end
unknown.
