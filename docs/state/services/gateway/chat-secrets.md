---
id: gateway-chat-secrets
title: Give a chat the key its agent asks for
kind: statechart
status: implemented
sourceRevision: "c3cafb80e65ea6aa21a3f60eb9fc8d5fce0d0357"
summary: An agent asks for a key with a view. A window keeps the key first and
  answers the view after, so the agent hears of it only once it can use it.
parent: gateway
sources:
  - docs/state/tla/services/gateway/ChatSecrets.tla
  - design/features/gateway/chat-secrets.md
  - crates/nessa-gateway-machines/src/named_secrets/application.rs
  - crates/nessa-gateway-machines/src/named_secrets/domain.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatSecrets.tla
  config: tla/services/gateway/ChatSecrets.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T13:37:08.784Z
  config: tla/services/gateway/ChatSecrets.cfg
  modelDigest: 71e42a810ea6d82b738d0f00a495e593bbbfa0f598aedb7c52f9beb5f50f8cee
  states: 1508
  held:
    - ToldOnlyAfterKept
    - AnsweredOnce
    - AskCanBeAnswered
    - GivingEnds
  broke: []
  unchecked: []
---
# Give a chat the key its agent asks for

Two owners stand side by side: the chat's journal has the view, and the named keys have
the key and the chats it was given to. A window joins them in one order, keep and then
answer. The rules are in the [plan](../../../../design/features/gateway/chat-secrets.md).

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent asks
    Asked --> Keeping: a key is pasted, or the saved one is given
    Asked --> Answering: this chat has it already
    Asked --> Declining: Not now
    Keeping --> Asked: refused, its answer was lost, or the window closed
    Keeping --> Answering: kept and given
    Answering --> Settled: the view took the answer
    Declining --> Settled: the view took the answer
    Answering --> Asked: the agent had asked for something else
    Declining --> Asked: the agent had asked for something else
    Settled --> Asked: the agent asks again
```

An agent can end the view in any of these. Then nothing more is taken.

## What can happen meanwhile

Another window gives the same key or another one, the window closes, the key is taken back,
and a gateway that restarts forgets a key it held for a day. None of them waits for the
others. The view's version decides which answer counts, and the ring decides which key is
kept.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `ToldOnlyAfterKept` | A window says that a key is ready only after it was told that it is kept for this chat, or saw that the chat has it. |
| `AnsweredOnce` | The agent gets at most one answer for each time it asked. So what was answered asks again only when the agent does. |
| `AskCanBeAnswered` | While something is asked, every window has a way to answer it. |
| `GivingEnds` | Giving a key and "Not now" are never stuck: each can go through or be refused. |

The model has one key, two windows with the same key or different ones, one of which may
say "Not now", and an agent that asks a second time once. Giving the saved key is the case
where a window holds the same one. The turn that an answer starts is on the page of
[views](agent-view.md), and whether a command gets a key is
[named secrets](../../../../design/features/gateway/named-secrets.md). The negative
controls are in [chat-secrets.mjs](../../../../scripts/state-docs/probes/chat-secrets.mjs).
