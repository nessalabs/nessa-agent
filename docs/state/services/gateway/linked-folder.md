---
id: gateway-linked-folder
title: Use a folder on this computer from a chat on a box
kind: statechart
status: implemented
parent: gateway
summary: A chat on a box leaves what it wants from a folder on this computer.
  This computer fetches it, decides, does it once and answers.
sources:
  - crates/nessa-away/src/application/folders/calls.rs
  - crates/nessa-away/src/application/folders/runs.rs
  - crates/nessa-away/src/presentation/folder_calls.rs
  - crates/nessa-conversation/src/application/linked_folders.rs
  - crates/nessa-conversation/src/application/service/tools/linked_folders.rs
  - crates/nessa-gateway-people/src/folders/links.rs
sourceRevision: "98246295081c2cef7a090a6443018dfa96d52c10"
diagramLinks: {}
model:
  spec: tla/services/gateway/LinkedFolder.tla
  config: tla/services/gateway/LinkedFolder.cfg
modelCheck:
  sourceRevision: "880c5d9aad817a61a4d17a32fbb7a6b2a953b7e7"
  checker: tlc-1.7.4
  date: 2026-12-26T18:37:26.070Z
  config: tla/services/gateway/LinkedFolder.cfg
  modelDigest: 3b8b69003fc2b454e25a834c739f8fe67cdcb61521cb39fc98d1341aedd15f89
  states: 63
  held:
    - TypeOK
    - OnlyWhileLinked
    - NotedFirst
    - AtMostOnce
    - SaysWhatHappened
    - AlwaysEnds
  broke: []
  unchecked: []
---
# Use a folder on this computer from a chat on a box

A chat that [moved to a box](chat-move.md) can use a folder on the computer it came
from, once the person linked that folder to the chat's project. The files are read
and changed where they are.

The box can't call this computer. It holds what its chats want in memory, and this
computer fetches it with a call that waits up to 25 seconds. A box with more than 500
of its chats is asked in parts that share those 25 seconds, and it rests only once no
part is at work.

```mermaid
stateDiagram-v2
    [*] --> Waits: the agent wants something
    Waits --> Taken: this computer fetches it, once
    Waits --> Unreached: nobody came for a minute
    Taken --> Done: allowed, done and answered
    Taken --> Refused: not linked, or taken back
    Taken --> Unknown: this computer didn't name it for a minute
```

`Unreached` and `Refused` mean that nothing was done. `Unknown` means that it may
have been, and the agent is told to read again.

```mermaid
sequenceDiagram
    participant Agent
    participant Dev as Nessa on the box
    participant Mac as Nessa on this computer
    Agent->>Dev: change a file in ~/notes
    Mac->>Dev: folderCalls.take, still working on none
    Dev-->>Mac: the change, for this chat
    Mac->>Mac: which project, is the folder linked, Cedar, note it
    Mac->>Mac: change the file
    Mac->>Dev: folderCalls.answer
    Dev-->>Agent: done
```

This computer names the calls it still works on each time it asks, so a long one,
such as a question to the person, isn't given up. An answer that doesn't arrive is
sent again. A second answer finds nobody waiting and changes nothing.

The box says which of the named calls no chat waits for any more. This computer then
takes a question of such a call back. A file it already reads or changes is finished,
so an agent stopped during a change hears that it may have been made. When the answer
had already come, the agent gets that answer.

A file is changed in place and through one handle: this computer reads it, compares it
with what the agent read, and writes. A save in between is found and kept. Another
program that writes in the same instant as Nessa isn't held off.

## The person's yes

The first use of a folder is refused, and the agent is told to ask. The question
waits on this computer for ten minutes and is shown with the chat's place
(`sessionPlaces.list`). Yes links the folder to the project, for each of its chats.
It links only the folder that was shown: when its path leads elsewhere by then, nothing is
linked and the question stays. One answer is carried out at a time, and the question
doesn't run out meanwhile. The box learns nothing
about a path that can't be linked. Each try is noted, and so is how each question
ended: `FolderAsks` says which end it was, and the note repeats that. The person's yes or
no is one note. When a yes also answers a second chat that waits for that folder, there
is no note for the second.
Nothing on the box can say yes: `folderAsks.answer` is a call to this computer by
the person who may change the project's settings, and not by a paired device.

An open window reads the places every 5 seconds while a chat is on a box. While one
asks, the window lists that chat under "Needs you" and shows the question in the chat
and in Agents. That status lies over the chat's own (`askedStatus`), which comes back
when the question ends.

## When this computer asks

It asks a box only while that box runs, holds a chat of this computer, and either a
window looked at the chats' places in the last 90 seconds or a chat there was at
work when it asked last. Otherwise the box would never sleep. A box whose Nessa
doesn't know the call is left alone for ten minutes. Any other refusal is asked again
soon. It carries out at most 64 requests of one box at a time. With that many in hand
it takes no more, and still names them to the box every 10 seconds.

A question ends when its turn is stopped, or its chat comes home or is deleted.

## Who owns what

| Fact | Owner |
| --- | --- |
| Which folders a project may use | [folder access](directory-grants.md), with one subject for each project and folder |
| Whether one use is allowed | Cedar, asked by folder access, on this computer |
| The note of each use | folder access's own journal, with the chat, the box and the person who moved it |
| Which chats a box may ask for | the chats' records on this computer: only those that are on that box |
| What waits on the box | `FolderCalls` there, in memory |
| Which question waits for the person | the conversation service on this computer, in memory |

## Rules

| Rule | Meaning |
| --- | --- |
| `OnlyWhileLinked` | Nothing is done in a folder that isn't linked at that moment. |
| `NotedFirst` | It is noted before it is done. A refusal is noted as well. |
| `AtMostOnce` | One request is done once at most. |
| `SaysWhatHappened` | An agent that hears "done" had it done, and one that hears "refused" or "can't be reached" didn't. |
| `AlwaysEnds` | A request that waits can always end. |

## Scenario

One write by a chat on a box, while the person links the folder and takes it back up
to three times. The handover or the answer can be lost, and this computer can restart
at any moment.

## Negative controls

| Control | Breaks |
| --- | --- |
| Do it without looking at the link | `OnlyWhileLinked` |
| Take the link back between the decision and the use | `OnlyWhileLinked` |
| Do it before it is noted | `NotedFirst` |
| Hand a request over again when nothing is heard | `AtMostOnce` |
| Say that nothing was done when the answer is late | `SaysWhatHappened` |

## Left out of the model

Time: each wait is a step that can happen at any moment. Two requests at once: they
share the link and maybe a file, and folder access makes one change at a time, which
its own tests hold. What a path is, which folder access checks for every use.
