---
id: gateway-chat-move
title: Move one chat to a box and back
kind: statechart
status: implemented
parent: gateway
summary: One saved decision says where a chat runs. A copy of the chat can't run
  until that decision names its place, and an order that arrives late changes
  nothing.
sources:
  - crates/nessa-away-core/src/chat.rs
  - crates/nessa-session-store/src/history_copy.rs
  - crates/nessa-away/src/application/chats/moves.rs
  - crates/nessa-away/src/application/chats/copies.rs
  - crates/nessa-away/src/infrastructure/moved_chats.rs
  - crates/nessa-conversation/src/application/service/moving/leaving.rs
  - crates/nessa-conversation/src/application/service/moving/arriving.rs
  - src/desktop/workspace/model/chat-place.ts
  - src/desktop/workspace/model/chat-rows.ts
  - src/desktop/workspace/adapters/gateway/multi-gateway-source.ts
  - src/desktop/workspace/adapters/gateway/chat-places.ts
  - src/desktop/workspace/adapters/store/chat-move-commands.ts
sourceRevision: "ba89f2e8545e63c701945584709ad44e785ed8df"
diagramLinks: {}
model:
  spec: tla/services/gateway/ChatMove.tla
  config: tla/services/gateway/ChatMove.cfg
modelCheck:
  sourceRevision: "a7c799ee1cef820991453d58d0f6eade8c89b901"
  checker: tlc-1.7.4
  date: 2026-12-26T05:59:51.634Z
  config: tla/services/gateway/ChatMove.cfg
  modelDigest: 59a765431439ca4e5c2244ea3789643420ffabdbbe38e782c2f4136235e68b70
  states: 1444
  held:
    - TypeOK
    - OneChat
    - OpenOnlyWhenSaved
    - HomeIsNewest
    - NeverStuck
  broke: []
  unchecked: []
---
# Move one chat to a box and back

A chat begins on this computer. It can move to a box of the person, go on there
while this computer sleeps, and come back.

This computer keeps one record per moved chat: where it runs, and a number that
goes up with every trip. That record is the decision, and nothing else decides.

The same record can say that the chat is handed off to a person, or came from one.
Such a chat is outside this chart: no step here starts from it, and no order from
another machine changes it. See
[handing a chat to a person and back](../../../../design/features/agents/handover.md).

```mermaid
stateDiagram-v2
    [*] --> Here
    Here --> Going: a person moves it, and no turn runs
    Going --> There: the files and the copy have arrived
    Going --> Here: the person cancels, or the box refuses
    There --> Returning: a person takes it back
    Returning --> There: a turn runs there, or the box refuses
    Returning --> Here: the files and what was said there are home
    Going --> Here: the box is gone
    There --> Here: the box is gone, and the chat says so
    Returning --> Here: the box is gone, and the chat says so
```

Only `Here` takes a message on this computer. In every other state this computer
refuses it and says where the chat is.

The box keeps its own copy as `held` or `open`. A held one takes no message.
It opens only when this computer says so, and this computer says so only after it
saved `There`.

```mermaid
sequenceDiagram
    participant Mac as This computer
    participant Box
    Mac->>Mac: save Going, trip 1
    Mac->>Box: files, then the copy for trip 1
    Box->>Box: keep it, held
    Box-->>Mac: trip 1 is here
    Mac->>Mac: save There
    Mac->>Box: open trip 1
    Note over Box: the chat runs here
    Mac->>Mac: save Returning, trip 2
    Mac->>Box: hold for trip 2
    Box-->>Mac: held, and what was said here
    Mac->>Mac: keep it, save Here
```

## Late answers

Every order carries its trip. The box takes a copy or a hold only for a later trip
than the one it knows, so an old one that comes late can't replace what was said
there since. It opens for the trip it knows or a later one: a return that was
called off has already raised the number, and the box may not have heard of it.
That last case was found by the model.

The record also says whether the box has answered that it runs the chat. Until
then the chat is shown as on its way, and the order to open is sent again, also
after a restart. While it is there, this computer looks now and then whether its
box still exists.

## A step that can't be noted

A step is saved together with the note about it. The note then goes to the audit
file, and leaves the record only once it is there. When the file can't be written,
the step still counts and its note waits in the record, with the time when it
happened. The next step, a repeated order and the look at moved chats each try
again, oldest first. A stop between writing the note and saving that it was written
writes it twice, with the same time. The last note, that the chat or its copy is
deleted, waits the same way, and the record goes once it is written.

## Carrying what was said

The history travels as the units that were saved, in order, and the other gateway
saves each as if an agent there had saved it. So nothing is kept that a history
could not hold. Each side has a mark: how many units it has, and a digest over all
of them. The next piece names the mark that it follows. A repeated piece, or one
from a history that went another way, is refused.

The side that reads holds the chat's writer lease, so an agent that still works is
in the way, not overtaken. Taking the lease also ends a save that a crash cut off
just before its last record. Without that, the copy would miss it and the two
histories would part.

## Who owns what

| Fact | Owner |
| --- | --- |
| Where the chat runs, and the number of its last trip | the chat's record on this computer |
| Whether the copy there may run | that copy's record on the box, changed only by an order from here |
| What was said | the conversation's history in the place that runs it |
| Which of the two folders may be worked in | the folder move's own ledger, as for [a thread on another machine](away-thread.md) |
| Whether the box exists | `CloudBoxes` |
| Who owns the chat on the box | the box's desktop surface, which a window signs in to the box as. This computer makes its calls for a chat as that surface (`call-as-window`), so whoever opens the box can open the chat. Those for a thread's turns stay the gateway's own. A box whose helper is too old for such a call is given this build's helper first |
| Who may touch a copy that is still on its way | Cedar's `conversation.move`, asked about the person who sent it |
| A step that is saved and not noted yet | the chat's record, in `untold` |
| Which boxes may hold a copy | the chat's record on this computer |
| What the window shows as the chat's place | the chat's record, read through `sessionPlaces.list`; the window decides nothing about it |
| Which gateway runs a chat, for every call the window makes | `runsOn` in the window's `chat-place.ts`, from that place and the box's gateway. The chat keeps the id it began with |
| The chat's one row and conversation, and their numbers | `chat-rows.ts` in the window, from what this computer and the box say. The store only takes the newest |
| The chat's name, pin and project | the conversation on this computer |
| That a project on a box was made for one chat | that project's own `twinOf`, which names the chat |
| The steps before the order to move: sign in, find the box, reach it | the window's switch, the same one as [a project's](../desktop/workspace/project-place.md) |
| Whether the chat was deleted | the conversation's own record |

## Rules

| Rule | Meaning |
| --- | --- |
| `OneChat` | An agent never works on the chat in both places, and never without the last thing that was said. |
| `OpenOnlyWhenSaved` | The copy on the box runs only when this computer's record says that the chat is there. |
| `HomeIsNewest` | A chat that is back has everything that was said, or has said that something was lost with its box. |
| `NeverStuck` | From every state, the next order is one that the box would take, or the chat can come home without it. |

## Scenario

One chat, one box, up to three trips and two messages. Orders arrive late, twice
or never. The person can turn back at any moment and can delete the box at any
moment. A restart is every place between two steps, since each step reads only what
is saved.

## Negative controls

| Control | Breaks |
| --- | --- |
| Let the chat run there as soon as its copy arrives | `OpenOnlyWhenSaved` |
| Take the copy of a trip a second time | `OneChat` |
| Hold the chat there while its agent works | `OneChat` |
| Open only the trip that the box knows | `NeverStuck` |
| Take the chat back without saying what was lost | `HomeIsNewest` |

## Left out of the model

How the files travel, which the folder move's own model checks. That a box answers
in the end: one that sleeps is waited for. A chat that is deleted: the
conversation's own record says so, and this computer's look at moved chats then asks
every box that the chat was on to delete its copy. The record of the move names those
boxes and goes when all have answered or are gone.
A copy of this computer's data that is put back from a backup and has an older
number.
