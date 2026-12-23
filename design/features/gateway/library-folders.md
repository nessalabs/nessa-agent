# Folders and new artifacts

## User intent

Saurav asked for folders in the Library, right-click for "New artifact" and "New
folder", and artifacts that live long after the chat that made them. The brief
for this part: making an artifact or folder from the Library or a project,
renaming, moving, deleting. "Moving a folder into itself is refused; two windows
moving one item end the same."

The window's side is [library actions](../desktop/library-actions.md). Artifacts
and their store are [artifacts in a store of their own](artifact-store.md).

## Observations and assumptions

- The Library belongs to a person, and to the teams they are in. Two windows, the
  command line and an agent can change it at once.
- An answer can be lost, and the request is then sent again.
- A project is a channel. A chat is in one channel for its whole life.
- The number of a person's artifacts is bounded only by their bytes, so nothing
  about folders may read all of them.

## Decisions

- **An artifact is in one place.** It is in a folder, or at the top of a project,
  or at the top of the Library. The store keeps the place with the artifact and
  is its only owner. An artifact made in a chat starts at the top of the chat's
  project. Until now its project was read from its chat each time, so it left
  the project when the chat was deleted.
- **A folder is in one place too,** and can be in another folder. What is in a
  folder is in the folder's project. The project is kept with each folder, so a
  row's project is one read and not a walk; moving a folder writes it for what
  is inside, in the same transaction.
- **A folder and what it holds have one owner,** a person or a team. Otherwise a
  team's artifact could sit in a folder the team can't see. When an artifact gets
  another owner with its chat, it leaves its folder for the top of the project.
- **The store decides, in one transaction.** It locks an owner's folders, reads
  the way up from the new place, and asks the core. What a window thought was
  possible does not count.
- **Later stands.** Moves are ordered by the store. A move is not refused because
  someone else moved the item first. A new name is, because the person was
  looking at another name when they typed it. So a new name is sent with the one
  it replaces, and not with the item's change number, which every comment raises.
- **Deleting a folder deletes nothing in it.** What it held goes to where the
  folder was.
- **A new name keeps the kind.** The type of an artifact follows its extension,
  and its versions were stored under that type, so `plan.md` can become
  `trip.md` and not `trip.html`.
- **An artifact's name and a chat's name for it are two things.** Renaming in the
  Library does not change the name an agent finds it by in a chat.

## Who owns what

| Fact | Owner |
|---|---|
| Which folders there are, their names and places | `nessa-artifacts` |
| Where an artifact is, and its name | `nessa-artifacts` |
| Whether a move, a name or a new folder is allowed | `nessa-artifacts-core` |
| Who may read or change them | Cedar, in `nessa-conversation`'s access policy |
| Which projects there are and who may use them | the channels of `nessa-conversation` |
| What the window shows until it reads again | the window's `MovedRows` |

## Rules

- **FOLDER-001** [property]: No folder is ever inside itself, directly or through others, whatever two windows ask at once.
  Required scenarios: into-itself, into-what-it-holds, two-moves-that-close-a-loop
- **FOLDER-002** [property]: Everything is in a place that is there. Deleting a folder puts what it held where the folder was, and deletes no artifact. A move or a new item into a folder deleted meanwhile is refused.
  Required scenarios: delete-keeps-what-it-held, move-into-a-deleted-folder, made-in-a-deleted-folder
- **FOLDER-003** [property]: Two moves of one item are carried out one after the other and the later one stands. A window applies a placement only when its change number is higher than the one it shows, so two windows end the same.
  Required scenarios: two-windows-end-the-same, an-older-answer-is-ignored
- **FOLDER-004**: A request is carried out once. Sent again, it gets its first answer, also after later changes; the same id for something else is refused, be it a folder or an artifact. Asking again for an artifact made before answers it as it is now, and only to someone who may still change it.
  Required scenarios: sent-again-after-a-later-move, same-id-for-another-ask, folder-made-once, artifact-made-once, made-and-then-left-the-team, asked-again-while-it-is-made
- **FOLDER-005**: A new name is refused when the item got another name since the person began to type, whatever was read in between, and for an artifact when it would change its type. A move, a version or a comment meanwhile refuses nothing. Its id, versions, comments, links and the names chats know it by stay.
  Required scenarios: stale-name, name-keeps-the-type, chats-keep-their-name
- **FOLDER-006**: A folder holds only what its own owner has. An artifact that gets another owner leaves its folder. Only a person who may change a folder or artifact moves, renames or deletes it, and one they may not reach is answered as not there. A paired device or a guest reaches none of it. The access policy is asked about the owner of the place wherever something is made or moved to, the top of a person's own Library included, and nothing is made while it can't answer.
  Required scenarios: another-owners-folder, leaves-its-folder-with-a-new-owner, a-strangers-folder-is-not-there, asked-wherever-something-is-made
- **FOLDER-007**: What is in a folder is in the folder's project, however deep, also after the folder moved. The Library lists by project and by folder from the place alone, and an artifact made in a chat stays in the chat's project after the chat is deleted.
  Required scenarios: project-follows-the-folder, listed-by-folder, stays-in-the-project-without-its-chat
- **FOLDER-008**: An owner has at most 1,024 folders, at most 16 inside each other. A folder and what it holds moves only where all of it fits.
  Required scenarios: too-many-folders, too-deep, a-tall-folder-into-a-deep-one
- **FOLDER-009**: A new artifact needs no chat. It is a Markdown document with one empty line, or a copy of a page ([PAGEBUILD-012](page-builders.md)). It belongs to the owner of the folder or project it is made in, and to the person elsewhere.
  Required scenarios: made-empty, made-in-a-teams-project, a-file-made-outside-a-chat-follows-the-same-rules
- **FOLDER-010**: Every change keeps who made it, when, and the place or name before and after, in the transaction that makes it.
  Required scenarios: each-change-is-kept

```mermaid
stateDiagram-v2
    [*] --> Top: made
    Top --> InFolder: moved into a folder of the same owner
    InFolder --> InFolder: moved into another, or its folder was deleted inside another
    InFolder --> Top: moved out, its folder was deleted, or it got another owner
    Top --> Top: renamed, or moved to another project
    Top --> [*]: deleted
    InFolder --> [*]: deleted
```

## Bounds

With `d` folders inside each other (at most 16), `f` folders of an owner (at most
1,024) and `m` artifacts directly in a folder: a move of an artifact is O(d + log n);
a move of a folder is O(f); a deletion is O(f + m); a page of folders is O(page).
Listing one folder walks the owner's artifacts as the project filter does, up to
the Library's scan budget a page. The kept requests are the newest 4,096 of each
person. The record of changes only grows, a few hundred bytes each.

## Limits

- When a project is removed, its folders and artifacts go to the top of the Library.
- A backup restored for another person gives them every folder in it, also past
  1,024. New ones are refused until there are fewer.
- The window knows a team's folder from a person's own, not one team's from
  another's. A move between two teams' things is refused by the gateway.
- A window learns of another window's change when it reads the Library again: on
  its own changes, every half minute while the Library is open, and when the person
  comes back to the window.
- A new document starts empty. Making one from a file on the computer needs an upload that belongs
  to no chat, and uploads belong to one today.

## Plan

- [x] `model` `LibraryFolders.tla` and `LibraryPlacement.tla` with controls in
  `scripts/state-docs/probes/library-folders.mjs`.
- [x] `core` `crates/nessa-artifacts-core/src/folders.rs` with Kani proofs over
  every forest of four folders.
- [x] `store` The place on artifacts, folders and kept requests in the three
  stores, with one set of tests.
- [x] `gateway` `folder.*`, `artifact.create`, `artifact.rename`, `artifact.move`,
  the place in the Library's rows and asks.
- [x] `window` The folder source on a real gateway, New artifact and Rename
  ([library actions](../desktop/library-actions.md)).
- [x] `follow` `artifact.subscribe`, and renames and moves in `artifact.changed`.
