---
id: gateway-create-thread-access
title: Start a thread at an asked access
kind: operation
status: implemented
sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
parent: gateway
summary: create_thread may ask the thread it makes to start at an access (ask,
  auto or full). The access policy holds that to the access the asking chat runs
  at, read in the call's admission; higher makes nothing. Without one, a thread
  starts as before. A retry of a creation already made, with the same arguments,
  is answered by it; another access or text under that requestId is refused as
  request_conflict.
sources:
  - docs/state/tla/services/gateway/CreateThreadAccess.tla
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation/src/application/service/creating/owned_threads.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/ownership.cedar
model:
  spec: tla/services/gateway/CreateThreadAccess.tla
  config: tla/services/gateway/CreateThreadAccess.cfg
  steps:
    Move: The person changes the asking chat's access.
    Admit: The call's admission asks the policy whether the asked access is within
      the asking chat's access; a retry of a thread already made asks nothing.
    Create: The first creation saves the thread at the chosen access; a retry with
      the same arguments answers it; other arguments are refused as
      request_conflict.
    Crash: The gateway restarts; every call in flight ends.
    Retry: The agent calls again with the same requestId and arguments.
diagramLinks: {}
modelCheck:
  sourceRevision: "5b8b1ce118ef076a841f692d6c6e42ecb167534d"
  checker: tlc-1.7.4
  date: 2026-12-15T02:04:52.940Z
  config: tla/services/gateway/CreateThreadAccess.cfg
  modelDigest: f4f4905e1b0fdfa40e6b229777d92dacbc6af5bcb75a2089cd30f3d12c18804b
  states: 1200
  held:
    - TypeOK
    - NeverAboveTheCaller
    - DefaultAccessUnchanged
    - AskedAccessKept
    - RefusalMeansNoThread
  broke: []
  unchecked: []
---
# Start a thread at an asked access

An agent that hands work to a thread can say how much that thread may do
without asking: `create_thread` takes an optional `access` of `ask`, `auto`
or `full`. The person gave the asking chat its access; a thread it starts
gets that much or less, never more. Cedar decides it (`owner.start_thread`
permits the owner's own turn, `owner.start_thread_above` refuses an access
above the chat's); this page checks that decision across retries and a
person changing the chat's access meanwhile. The ceiling across a whole
swarm is [`SpawnNeverRaises`](swarm-access.md). Sending
the thread its first message is
[Make a thread and send its first message](create-thread-first-message.md).

## The rule

| Asked | Asking chat runs at | Result |
| --- | --- | --- |
| nothing | any | Ask outside a channel; inside one, the asking chat's own access at the moment the thread is made (as before) |
| `ask` | any | starts in Ask |
| `auto` | Auto or Full | starts in Auto |
| `full` | Full | starts in Full |
| higher than the chat | | `access_above_caller`, nothing made |

The access policy decides it (`conversation.start_thread`,
`owner.start_thread` and `owner.start_thread_above` in `ownership.cedar`), in the call's admission, over the
asking chat's access read with the rest of its metadata right before the
policy runs. The decision is in the admission's audit record; a refusal's
reason is `access_above_caller`. For more, the agent asks the person with
`request_access`, whose Approve raises its own chat first.

When the thread is to run on another machine, `thread.start_elsewhere` in the same
decision also refuses `ask`, since nobody can answer a review there, and an installed
app's chat. That refusal's reason is `place_refused`; see
[a thread on another machine](away-thread.md).

A thread made under the request already holds the access its first
admission allowed. A retry finds it through the SDK's record of the spawn,
the owner `close_thread` asks too, and asks the policy nothing, so lowering
the chat between a lost call and its retry never leaves a made thread with
no message. The requested access is part of the creation's digest: a retry
asking another access under the same `requestId` is `request_conflict`.

A thread keeps the access it started at. Lowering the asking chat later
does not lower threads it already started, as with a channel's preset.

## What the model checks

[`CreateThreadAccess.tla`](../../tla/services/gateway/CreateThreadAccess.tla)
has two calls under one `requestId` with the same arguments, a person who
changes the asking chat's access once at any moment, inside or outside a
channel, one restart and one retry. Two levels stand for Ask < Auto < Full.

- `NeverAboveTheCaller`: the thread never starts above the asking chat's
  access as its creating call read it.
- `DefaultAccessUnchanged`: with no access asked, outside a channel, it
  starts in Ask.
- `AskedAccessKept`: an asked access is the one it starts at.
- `RefusalMeansNoThread`: a call refused for access leaves its request
  without a thread.

Not modelled: a lowering that lands between the admission's read and the
creation's save. The creation is then ordered before the lowering, as any
thread started before it is. The negative controls are in
`scripts/state-docs/probes/create-thread.mjs`.
