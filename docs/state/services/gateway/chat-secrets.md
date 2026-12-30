---
id: gateway-chat-secrets
title: Give a chat the key its agent asks for
kind: statechart
status: implemented
sourceRevision: "eb2ac80f082b5298acdb7f9828776ace5bac9e59"
summary: An agent asks for a key with a view. A window keeps the key first and
  answers the view after, so the agent hears of it only once it can use it.
parent: gateway
sources:
  - docs/state/tla/services/gateway/ChatSecrets.tla
  - design/features/gateway/chat-secrets.md
  - crates/nessa-gateway-machines/src/named_secrets/application.rs
  - crates/nessa-gateway-machines/src/named_secrets/domain.rs
  - src/desktop/secrets/application/give-key.ts
  - src/desktop/secrets/application/key-names.ts
  - src/desktop/secrets/ui/give-key.tsx
  - src/desktop/workspace/ui/transcript/agent-views.tsx
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatSecrets.tla
  config: tla/services/gateway/ChatSecrets.cfg
modelCheck:
  sourceRevision: "c3cafb80e65ea6aa21a3f60eb9fc8d5fce0d0357"
  checker: tlc-1.7.4
  date: 2026-12-30T15:08:04.559Z
  config: tla/services/gateway/ChatSecrets.cfg
  modelDigest: 757492170ac4a9fcaa7647d7a0b699a2e700eb5e18b8b05c366c43bfab484522
  states: 643
  held:
    - ToldOnlyAfterKept
    - AnsweredOnce
    - RefusedIsShownRight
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
    Asked --> Checking: the window thinks this chat has it already
    Checking --> Answering: the gateway says so too
    Checking --> Asked: it is gone, and the window shows that
    Asked --> Declining: Not now
    Keeping --> Asked: refused, its answer was lost, or the window closed
    Keeping --> Answering: kept and given
    Answering --> Settled: the view took the answer
    Declining --> Settled: the view took the answer
    Settled --> [*]
```

An agent can end the view in any of these. Then nothing more is taken. When it asks again,
that is another view, which starts with whatever is kept by then.

## What can happen meanwhile

Another window gives the same key or another one, the window closes, the key is taken back,
and a gateway that restarts forgets a key it held for a day. None of them waits for the
others. The view's version decides which answer counts, and the ring decides which key is
kept.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `ToldOnlyAfterKept` | A window says that a key is ready only after it was told that it is kept for this chat, or the gateway said that the chat has it. |
| `AnsweredOnce` | The agent gets at most one answer for each time it asked. |
| `RefusedIsShownRight` | A window has its own copy of the list, and that can be old. After the gateway refused or denied something, the copy is right, so the person sees what can be done now. |
| `AskCanBeAnswered` | While something is asked, every window has a way to answer it. |
| `GivingEnds` | Giving a key and "Not now" are never stuck: each can go through or be refused. |

The model has one view, one key that may be kept from before, and two windows with the same
key or different ones, whose copies of the list may be old from the start. One of them may
say "Not now". Giving the saved key is the case
where a window holds the same one. The turn that an answer starts is on the page of
[views](agent-view.md), and whether a command gets a key is
[named secrets](../../../../design/features/gateway/named-secrets.md). The negative
controls are in [chat-secrets.mjs](../../../../scripts/state-docs/probes/chat-secrets.mjs).
