# Moving one chat to the cloud and back

## User intent

Saurav, 2026-12-25: "just move one of the threads to cloud" while the project works
on this computer, and "our code should be structured in a way that agents are
separate from the workspaces that they work at". The whole chat moves, to the
person's default cloud or any other box they have.

Issue: [#2930](https://github.com/nessalabs/nessa-agent/issues/2930).

## The pieces

| Piece | What it does alone |
|---|---|
| A chat | What was said, and which agent goes on with it |
| A workspace | A folder on a machine. A chat works in one and can change it |
| Where a chat runs | One saved decision on the computer where the chat began |
| A copy of a chat | The same history on another gateway, held until it may run |
| Files that travel | The same trip as for [a thread on another machine](away-threads.md) |

A chat that moved differs from a thread on another machine in who keeps it. That
thread stays here and only its turns run there. This one goes on without this
computer.

## Requirements

- **CHATMOVE-001** [model]: A chat runs in one place at a time, and its agent always has the last thing that was said. The copy on the box runs only after this computer has saved that the chat is there.
  Model rules: gateway-chat-move#OneChat, gateway-chat-move#OpenOnlyWhenSaved
- **CHATMOVE-002** [model]: A chat that comes back has everything that was said and made there. When its box is deleted first, the chat is back as it was when it left, and says that what came after is lost.
  Model rules: gateway-chat-move#HomeIsNewest
  Required scenarios: a-chat-goes-and-comes-back-whole, a-deleted-box-gives-the-chat-back-and-says-so
- **CHATMOVE-003** [model]: A move that was cut off goes on by itself, also after a restart. An order that arrives late or twice changes nothing.
  Model rules: gateway-chat-move#NeverStuck
  Required scenarios: a-restart-at-every-step-carries-on, a-late-order-changes-nothing
- **CHATMOVE-004** [provable]: From every state of a chat's record, the next step is one that the rules above allow, and only a person's move, the box's answer or the box's end changes where the chat runs.
  Proof: `proof_chatmove_004`
- **CHATMOVE-005**: A chat moves only between turns. While one runs or waits, the move is refused and says so. So is the move of its project's coordinator, a side chat, an installed app's chat, a chat with a thread that is still at work, a chat that works on an open task, and a thread that already has a place of its own. Nothing was made then.
  Required scenarios: a-chat-at-work-stays, a-chat-of-the-project-stays, a-chat-that-begins-work-as-it-leaves-stays-as-it-was
- **CHATMOVE-006**: A box is ready before the chat leaves: it exists, it is awake, it runs a Nessa that can take the chat, and it has the chat's agent. Otherwise the chat stays and the refusal says what is missing.
  Required scenarios: an-older-nessa-there-is-named, a-missing-agent-there-is-named
- **CHATMOVE-007**: The files go in a folder of the chat's own, made from the project as it is, as AWAY-009 says. They come back into that folder on its own branch, never into the project's folder, and the chat goes on in it here.
  Required scenarios: the-projects-folder-stays-as-it-is, work-from-there-is-on-the-chats-branch
- **CHATMOVE-008**: The whole history goes, under the same id. The box takes it only when it follows exactly from what it has. The agent there starts a new session and is given the earlier turns, and the chat shows one line where it moved.
  Required scenarios: the-history-there-is-the-history-here, a-history-that-does-not-follow-is-refused, the-agent-there-knows-the-earlier-turns
- **CHATMOVE-009**: The chat keeps its id and its place in its project's list, once, with a sign that it runs in the cloud. Opening it opens the one that runs. What the machine it left still says changes nothing. A message sent during a move waits in the composer.
  Required scenarios: one-row-per-chat, one-id-for-life, a-late-word-from-the-machine-it-left, a-message-waits-for-the-move
- **CHATMOVE-010**: Whether a chat may move is Cedar's decision. The person who owns it may. An agent and an installed app may not.
  Required scenarios: only-the-owner-moves-a-chat
- **CHATMOVE-011**: Every step is recorded with where the chat was, where it is, why, and who began it, also when it fails.
  Required scenarios: each-step-is-recorded, a-failed-step-is-recorded
- **CHATMOVE-012**: Deleting a chat that moved deletes both. It is gone here at once. This computer then asks every box the chat was on to delete its copy, also one that never arrived whole, and tries again until the box answers or is deleted.
  Required scenarios: both-copies-go, every-box-it-was-on-forgets-it, a-delete-ends-a-move-on-its-way
- **CHATMOVE-013**: Environment in Chat details says where the chat runs and moves it. The default cloud comes first. A move shows its step and can be called off until the chat is there. When a move fails and a box may be left, it opens the list where boxes are deleted. When no machine was made, it says so.
  Required scenarios: a-person-moves-a-chat-there-and-back
- **CHATMOVE-014**: A person moves a chat to a box, sends a message there, closes and opens the app, moves it back, and finds the messages and the files.
  Required scenarios: a-chat-there-and-back

## Who owns what

The state page has the table: [move one chat to a box and back](../../../docs/state/services/gateway/chat-move.md).

## Plan

- [x] `model` The chat, its copy and the orders between them as states, checked with controls.
- [x] `core` The next step from every state, in `nessa-away-core`, proven with Kani.
- [x] `history` A storage takes a chat's history from another one, unit by unit.
- [x] `hold` A gateway holds a copy and lets it run only when it is told.
- [x] `move` The steps there and back, with the folder move that exists.
- [x] `calls` `sessionPlaces.list` and `sessionPlaces.move` for a person, and `sessionCopies.*` for the computer the chat began on.
- [x] `window` The row, Environment in Chat details, and the composer during a move.
- [x] `story` The evaluation story with the stand-in cloud, once through the calls and once through the window.

A step for one chat is O(1). Carrying a history reads all of it on both
sides and sends what is new since the last trip. The files are sent the same way.

## In the window

The window reads where chats are from this computer only, and asks often while one
moves. A chat has one id in the window, the one it got when it began, and keeps it
wherever it runs. Its row says which gateway runs it. So a move changes one field of one
row, and the panes, the tabs, the open page and what is typed stay as they are.

```mermaid
flowchart LR
  Home[Row from this computer] --> Rows[One row per chat]
  Box[Row from the box] --> Rows
  Places[Where each chat runs] --> Rows
  Rows --> Store[The window's state]
  Store -->|asks by the chat's id| Route[Which gateway runs it now]
  Places --> Route
  Route --> Home2[This computer]
  Route --> Box2[The box]
```

`model/chat-rows.ts` puts the two rows and the two conversations of a chat into one of
each. It numbers what it gives out, so the newest always wins, also after the chat came
home and its older counts go on. A row or an answer that comes late from the machine
the chat left is let go. `model/chat-place.ts` says where a chat runs, and every call for
a chat asks it, so no other code reads a gateway out of a chat's id. A message waits
while the chat moves, wherever it is written.

The window looks again when the person comes back to it, so a move made in another
window shows at once.

Its name, its pin and its project stay the ones kept here. So naming, pinning,
archiving and deleting always go here, and reading and sending go where it runs.
A file it made stays on the computer it was made on. A pinned file and an open file
remember that computer, so they open from there while the chat is away.

The move uses the same steps as [a project's switch](../desktop/project-place.md),
without the project's copy there. The box makes a project just for this chat. It says
which chat it is for, so the window never shows it as a project.

## What travels

The history goes as one file in a folder of its own, `nessa-chats/<chat>-<trip>` in the
box's home, since one call to a gateway holds 64 KB at most. The chat's agent,
model and permissions go with the call. The title stays with the gateway where the
chat began, so it is named once.

An agent can't open a session that another machine keeps. It starts a new one there
and is given the earlier turns, as when a session was lost.

A chat is shown as on its way until the box has answered that it runs it. When this
computer stops between saving that the chat is there and telling the box, it tells
the box when it is back.

A chat that comes home and can't be taken in, because its history doesn't follow or
its files don't fit, stays on the box and says why. It runs there again, so it is
never left running nowhere.

A move that is called off, or that the box refuses, leaves the files there and opens
the folder here again. Nothing ran there, so nothing has to come back.

## Left out

- Choosing a box other than the default cloud's in the window. The call takes any box.
- Pictures and artifacts of the chat. They stay on the computer where they were made,
  and what was said about them travels.
- Moving a chat that began on a box to a computer that never had its project. That
  computer then becomes the chat's own and makes the folder. It comes next, for
  [chats in the cloud that need a Mac](https://github.com/nessalabs/nessa-agent/issues/2930).
- An agent that asks in the chat for the move. The person's yes would start the same
  move as Chat details does.
- Moving from one box straight to another. The chat comes home in between.
- `/move` in the composer, which has no slash menu yet.
- Moving a chat's threads with it.
- Keeping a voice call going while its chat moves. The call ends, and can be started
  again where the chat runs.
