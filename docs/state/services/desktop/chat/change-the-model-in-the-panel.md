---
id: desktop-chat-change-the-model-in-the-panel
title: Change the model in the panel
kind: statechart
status: implemented
summary: A model picked in the panel is for the chat it is picked in. The next
  message makes the change, and waits in the chat while the agent works.
parent: desktop-chat
sources:
  - src/chat-core/model/model-change.ts
  - src/chat-core/application/make-model-change.ts
  - src/conversation/model/model-pick.ts
  - src/conversation/application/queries/model-pick.ts
  - src/conversation/application/usecases/pick-model.ts
  - src/conversation/adapters/store/slice.ts
  - src/conversation/ui/use-conversation.ts
diagramLinks: {}
sourceRevision: "981ca788683022b965271939015380638a534872"
---
# Change the model in the panel

Picking a model in a chat that has started only marks it. The next message carries
the pick: the gateway is asked for the change, the chat is read again, and then the
message goes, for that model only. While the agent works the message waits in the
chat. The window does the same on the same core ([chat core](../../../../../design/features/agents/chat-core.md)).

## Who owns what

| Fact | Owner | How others learn it |
| --- | --- | --- |
| The model a chat runs on | the gateway | `agent` and `model` in the view the panel follows |
| The pick that waits | `stagedModel` on the chat in the panel's store | `shownModel` says what the picker shows |
| What a message needs before it goes | `planModelChange` in the core | `sendWaiting` asks it |
| Whether a waiting message may go | `waitingMessageDue` in `queries/model-pick.ts` | the panel sends the first one when it says so |
| A change on its way, or one whose answer was lost | `modelAsked` on the chat | the bubble says "Switching model"; the next send asks again |

```mermaid
stateDiagram-v2
    [*] --> Settled
    Settled --> Picked: pick another model
    Picked --> Settled: pick the model it runs on
    Picked --> Waiting: send
    Waiting --> Picked: take the message back
    Waiting --> Asking: chat at rest and read
    Asking --> Waiting: a turn runs after all
    Asking --> Settled: confirmed and read again / message goes
    Asking --> Settled: refused / pick dropped, words given back
    Asking --> Unknown: answer lost / words given back
    Unknown --> Asking: send again, same request
```

| While this is out | What can change | What happens |
| --- | --- | --- |
| A waiting message | another message is written | it waits behind, for the same model or for a newer pick |
| A waiting message | the connection is lost | it waits until the chat has been read again |
| A waiting message | an access change was kept for the chat at rest | the access goes first |
| A waiting message | the panel starts again | the message and its pick are kept |
| The gateway's answer | another message is written, or another model picked | it waits behind; a newer pick is not cleared by the answer |
| The gateway's answer | the chat closes | the answer is dropped and nothing is sent |
| The gateway's answer | the panel starts again | the change is unknown; the same message asks with the same request |
| The reading after the change | it fails | nothing is sent, and the words are given back |
| The message itself | the model is changed elsewhere | the gateway refuses it, since it names its model |

## Rules

CHATCORE-004 to 006, tested on the real store in
`src/conversation/adapters/store/pick-model.test.ts`, and in the running panel by
`panel-picks-a-model`.
