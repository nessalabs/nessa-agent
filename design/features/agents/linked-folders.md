# A chat in the cloud works in folders on the person's computer

## User intent

Saurav, 2026-12-25: "even if it's working in cloud, it should be able to access our
local folders if it wants", "we should ask for permissions", and "once I allow, it
should be allowed for that project and showed up in project as like resources. It
can show up as linked folder". Files are read and changed in place.

Issue: [#2939](https://github.com/nessalabs/nessa-agent/issues/2939).

## The pieces

| Piece | What it does alone |
|---|---|
| A linked folder | A folder on this computer that a project's chats may use from elsewhere. The person allows it once |
| Folder access | Decides and records every list, read and write, and does it from a held handle. The one that [a paired person's folder](../../../docs/state/services/gateway/directory-grants.md) has |
| A request box | Where a chat on another gateway leaves what it wants from this computer, and finds the answer |
| Where a chat runs | [A chat that moved](chat-move.md) keeps its record here, which names its project and its box |

The other gateway decides nothing. It hands the request over, and this computer
decides, does it and answers. This computer asks for requests, since a computer at
home can't be called from outside.

## Requirements

- **FOLDERLINK-001** [model]: Nothing in a folder is listed, read or written for a chat elsewhere before the person linked that folder to the chat's project, nor after they took the link back.
- **FOLDERLINK-002** [model]: A request is carried out at most once, also when the two computers lose each other. A lost answer is sent again, and nothing is done again. When the request itself was lost on its way, the agent hears that it may or may not have happened.
- **FOLDERLINK-003**: Every request is Cedar's decision, made on the computer that has the folder, and recorded before it is carried out. A refusal, a question, the person's no, and a question that ends without an answer are recorded too. The record names the chat, the project, the box and the path.
- **FOLDERLINK-004**: A path outside every linked folder of the project is refused, and the agent is told to ask. It asks for a folder and says why. The person sees the folder, the reason, and that every chat of this project may then use it, in the chat. Yes links the folder that was shown, and nothing when its path leads elsewhere by then. No, or no answer in ten minutes, refuses it, and the agent is told which. A question doesn't run out while its answer is carried out. A chat waits on one such question at a time.
- **FOLDERLINK-005**: A path never leaves the linked folder, through `..`, a link, or a folder swapped while it is used.
- **FOLDERLINK-006**: A write replaces only what the agent has read. Of two changes at once to one file, one is made. When the file changed since, it is refused and the agent reads it again. A file that is new is made only where there is none.
- **FOLDERLINK-007**: When this computer is off or can't be reached, the agent hears so within a minute, or within two when the request was already fetched, and goes on with its turn.
- **FOLDERLINK-008**: Project settings lists the linked folders, and links and unlinks one. Unlinking holds from the next request on.
- **FOLDERLINK-009**: Only the project's owner links a folder. An agent, an installed app and a paired device can't.
- **FOLDERLINK-010**: A chat that isn't on a box works in folders as before and never asks here.
- **FOLDERLINK-011**: A chat in the cloud asks for a folder, the person allows it, the agent changes a file there, a second chat of the project uses it without asking, and after unlinking it can't.
- **FOLDERLINK-012**: In the window, a chat that waits for a folder is under "Needs you" and shows the question. The person allows it there, and takes the folder back in the project's settings.

## Who owns what

| Fact | Owner |
|---|---|
| Which folders a project may use from elsewhere | the folder access store, a subject per project and folder |
| Whether one request is allowed | Cedar, asked by folder access |
| What was asked, answered and carried out | the folder access journal |
| Requests on their way | the box's memory. One that is lost with a restart ends as "can't be reached" |
| Which project and box a chat belongs to | the chat's record on this computer |

## Plan

- [x] `model` One request, the link and the ways they can miss each other as states, checked with controls.
- [x] `access` Folder access takes a project as a subject, and Cedar a write in a linked folder.
- [x] `tool` The agent's tool `linked_folder`, with the actions ask, list, read, write and edit.
- [x] `carry` `folderCalls.*` between the two gateways: the box holds what its chats want, this computer fetches it, does it and answers.
- [x] `calls` `linkedFolders.*` for a person, and the open question in `sessionPlaces.list`.
- [x] `window` The question in the chat, and Linked folders in project settings.
- [x] `story` The evaluation story of FOLDERLINK-011 with two gateways.

A request is O(1) in what is linked elsewhere and O(n) in the folders of its project.

## Left out

- Chats in no project, since a folder is linked to a project. The agent is told so.
- Fetching requests while no Nessa window is open. The computer asks a box only while a window looked at it in the last 90 seconds or a chat there was at work when it last asked, so a box that rests can sleep. A turn begun from a phone while no window is open hears that the computer can't be reached.
- Running commands in a linked folder. They run on the box, in the chat's own copy.
- Files that aren't text, and files over 1 MB.
- Threads on other machines, which bring their files home after every turn.

## A run on a real cloud

`node verification/eval/desktop/real-cloud-chat.ts --spend-money` moves one chat to one
new Boat machine and back, uses a folder of this computer there, and deletes the
machine. It costs money and is Saurav's decision. The same script with `--pretend`
rehearses it for free. The agent there is a scripted one, so no key is needed:
`real-cloud-chat-bundle.ts` packs it into the build the machine gets. The run needs that
build's `test-boxes.json` in `NESSA_TEST_BOXES` and the `boat` command signed in.

It passed on 2026-12-26 from a Mac, with a build of `520d56af`. A real agent on a real
machine is still untried.
