---
id: gateway-provider-writes
title: Send a comment to a provider
kind: statechart
status: proposed
parent: gateway
summary: A comment is journaled before it is sent, sent once, and a lost reply
  or a restart leaves it "unknown" and never resends it. Cedar is checked at
  dispatch, and "applied" is only said after the provider answered.
sources:
  - docs/state/tla/services/gateway/ProviderWrites.tla
  - crates/nessa-gateway/src/providers/writes.rs
  - crates/nessa-issues/src/infrastructure/provider_writes.rs
  - crates/nessa-issues/src/application/provider_writes.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderWrites.tla
  config: tla/services/gateway/ProviderWrites.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:28:56.350Z
  config: tla/services/gateway/ProviderWrites.cfg
  modelDigest: 9fe880e1d097085aa61f3dbedae0fb02f903be7ffbabfbb62534f47676b8c43e
  states: 51
  held:
    - CommentPostedAtMostOnce
    - AppliedIsTrue
    - DeniedSentNothing
  broke: []
  unchecked: []
---
# Send a comment to a provider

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

Reactions have their own page: [set a reaction](provider-reactions.md).

## Model coverage

The [model](../../tla/services/gateway/ProviderWrites.tla) checks that a
comment posts at most once across lost replies and restarts
(`CommentPostedAtMostOnce`), that a denied comment sent nothing, and that
"applied" is true upstream.

## As built

`Probe::write` (crates/nessa-gateway/src/providers/writes.rs) opens the
provider, checks that the mirror's link is shared in the named scope, that
the scope opened with the `comment` capability, and that `provider_visible`
answers shareable for the shown version. It then asks the caller's permission
check, journals the receipt in `provider_writes` (state `sent`, or `denied`
with nothing sent), calls `provider_comment` with a fresh intent and settles
the receipt as applied, failed with the provider's code, or unknown. A lost
reply, an `uncertain` answer, a malformed answer, or the exchange timing out
settles unknown. Each receipt carries the gateway process's run id; a receipt
still `sent` under another run reads as unknown and is marked so by the next
write. A body is refused before any call when empty or over 64 KiB of UTF-8.
