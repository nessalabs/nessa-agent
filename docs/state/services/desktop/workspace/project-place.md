---
id: desktop-workspace-project-place
title: Switch where a project runs without moving running work
kind: statechart
status: implemented
sourceRevision: "e984addd36c4db1605d4971ee848b024a27c72fc"
parent: desktop-workspace
summary: A project's root channel owns where its new sessions start. Picking the
  cloud finds or makes the person's box, makes the project's twin channel on it
  once, copies the project's folder into it, then commits the new home with a
  compare-and-set. Sessions that are working stay on their gateway; answers from
  an older pick change nothing.
sources:
  - src/desktop/workspace/model/project-place.ts
  - src/desktop/workspace/model/project-place.test.ts
  - src/desktop/workspace/adapters/store/place-commands.ts
  - src/desktop/workspace/adapters/store/cloud-steps.ts
  - src/desktop/workspace/adapters/gateway/cloud-places.ts
  - crates/nessa-gateway-machines/src/workspaces/application/workspaces.rs
  - crates/nessa-conversation/src/application/service/moving/channels.rs
  - crates/nessa-conversation/src/application/service/moving/folder_copies.rs
  - crates/nessa-conversation-stores/src/infrastructure/folder_copies.rs
  - crates/nessa-gateway-machines/src/workspaces/application/cloud_boxes/mod.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectPlace.tla
  config: tla/services/desktop/workspace/ProjectPlace.cfg
  steps:
    Init: The project is on the Mac, its root channel at version 0, with no box and
      no twin.
    Pick: The person picks a place. While the surface's commit is out, the pick
      waits for it.
    ServeEnsure: The local gateway answers boxes.ensure with the person's box,
      making it only if there is none.
    ServeTwin: The box answers projects.create under the twin's request id; asked
      again, it is the same channel. The twin step answers only once the
      project's folder has been copied into it.
    ServeCommit: The root's gateway takes projects.setHome only from the version the
      surface read, and only to a twin that exists.
    Answer: An answer reaches the surface. One from an older pick changes nothing,
      except that a commit's answer always ends the commit it waited on.
    Lose: A step fails, or a commit's reply is lost after it landed.
    Read: The surface reads the root channel again and keeps the newer version.
    Start: The person starts a session on the home the surface last read.
    Elsewhere: Another surface switches the project, once.
    DeleteBox: The person deletes the box, and the copy on it with it. The Mac
      gateway refuses while a project's home is on it.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T16:52:12.369Z
  config: tla/services/desktop/workspace/ProjectPlace.cfg
  modelDigest: 79a550b93abe1d39d6cfc0aa3bf8c26eea1c5795bb466f6abd3b13f07155f05e
  states: 1081
  held:
    - OneBox
    - OneTwin
    - HomeExists
    - SessionsInChannels
    - ViewNeverAhead
    - OneCommit
    - SettledShowsHome
    - LastPickWins
    - HomeHasFiles
  broke: []
  unchecked: []
---
# Switch where a project runs without moving running work

A project is made on one gateway: its **root** channel. Where it runs is
which gateway its new sessions start on, its **home**. A project's switch moves no session:
switching the project leaves it on the gateway where it runs. One session is moved
by itself, by [its own move](../../gateway/chat-move.md), which reuses the steps
here up to the box answering.

## One owner for each fact

| Fact | Owner |
| --- | --- |
| Where a project's new sessions start (its home) and its twins | The root's `channel_places` row on the Mac's gateway, changed only by `projects.setHome` |
| Which cloud a switch uses | The Mac gateway's cloud choice (`boxes.getProvider`): the default cloud in Settings, or while nobody chose one there, the only connected cloud, else Boat. A switch reads it once, in its first step, and carries it to its end |
| Which box is the person's, on each cloud | The Mac gateway's Cloud Box store (`boxes.ensure`) |
| That a channel is a twin, and of which root | The twin's own record on the box (`twinOf`) |
| What a new session starts with (agent, model, access) | The root channel; the twin keeps none of its own |
| What every agent in the project is told (its notes) | The root channel, fixed when it is made; the twin is made with the same words, so the copy can never differ |
| Whether the box gateway is reachable | The desktop gateway registry entry |
| The window's connection to the box | The desktop gateway registry: one enrollment per cloud, which every project switching at once waits for |
| Which project a session is listed under | The window's channels: a root's places name its twins (`rootsOf`), and the workspace store files every summary by them, again whenever an index changes them, keeping the summary's revision |
| Whether a twin holds its copy of the project's files | The twin's gateway: a `seeded` mark under its data folder, written once the copy lands |
| The pack being copied | The Mac gateway: one pack per project and owner, replaced by the next |
| A switch in progress | The desktop `project-place` reducer, one per project |

A project can switch only when its root is on the Mac's own gateway, the one
that holds the person's box. A project made on a box stays there.

The root's row holds the home (`here` or a box id), the **twins** it has (a
list of box id and channel id, in box order, one per box, at most 32) and a
version, raised by every accepted `projects.setHome`. Only `projects.setHome` changes it: from the
version the caller read (`revision_moved` otherwise), and to a box only when
this gateway holds that box and it is not deleted (`box_not_found`). The gateway
cannot see the box's channels, so the window commits a twin only after the box
answered with it. A box whose id is some project's home cannot be deleted
(`box_in_use`).

A twin is an ordinary channel on the box, made by `projects.create` with
`twinOf {gateway, channel}` naming its root and the request id
`home-<Mac gateway id>-<root channel id>`, so asking again returns the same
channel. The box itself says it is a twin, so the window hides it even when the
Mac's gateway has not loaded yet, and shows its sessions under the root.
The twin is made with the root's notes, which `projects.list` lists and which
never change once a channel is made, so an agent on the box is told what one
on the Mac is. The root's attached files are paths on the Mac; the box cannot
read them, so the twin has none.

## The project's files

A twin made in a folder of its own starts empty, so the twin step copies the
root's folder into it before it answers. The window carries the copy; neither
gateway talks to the other.

1. The window asks the twin whether it holds its copy (`projects.writeFolderPack`
   with an empty piece). A twin that does is never copied again, so asking a
   second time, as the commit does, packs nothing.
2. The Mac gateway packs the root's folder (`projects.packFolder`): a gzipped
   tar of the files Git would carry, the ones Git ignores that hold a secret
   by their name (`.env`, a key, what is in `.aws`; not on Windows) and the
   `.git` folder in a Git work tree, or every file elsewhere. The SDK names
   those secrets, the same for a copied project as for a thread that works elsewhere. The
   copy's `.git/info/exclude` names each of them, so Git ignores them there too:
   also one that only the Mac's own Git settings ignore, and in a copy without
   history when someone starts one. One that a `.gitignore` in the copy takes
   back in stays: an agent there could commit it. The pack marks its secrets, and the
   twin writes everything else first, then only those that Git ignores in that very
   folder. When a secret
   cannot be read, nothing is packed. Links are left behind, and so is any file
   reached through one: a file is packed only when every folder on its way
   down from the project's folder is a real folder. When the folder is in a
   Git work tree and Git or the SDK cannot list it, nothing is packed, rather than every
   file Git would have ignored. Past 64 MiB it packs again
   without `.git`; still past it, the switch stops at the twin step and says
   the folder is too big.
3. The window reads the pack 32 KiB at a time (`projects.readFolderPack`) and hands
   each piece to the box (`projects.writeFolderPack`). The box takes a piece only
   where its staged bytes end and answers where that is, so a copy cut off
   part way goes on from there.
4. With the last piece, when the staged bytes have the digest the pack named,
   the box unpacks them into the twin's folder, never over a file it holds,
   and marks the copy landed. Only the list of excluded files is added to when
   the twin has one. When that isn't a plain file, nothing lands. Each file is written whole beside its place and
   only then put there, so a copy cut off part way never leaves a half file
   that a later copy would take as the twin's own. Nothing is written
   through a link the twin's folder holds, and a pack that would unpack past
   1 GiB (sixteen times the most a pack takes) writes nothing and is refused
   as too big. Bytes with another digest are let go.

A pack is kept under its own digest and never changes once written, so a
read checks it names the last pack by its name, without reading it all.

The copy is a snapshot of the folder when the switch was made. Files changed
on the Mac afterwards stay on the Mac; sessions on the box work on the box's
copy.

`boxes.ensure` holds one lock per cloud. It resumes the newest box of
that cloud that is still being made or is made; one that was refused or
deleted counts as none. It makes a new one only then. The window calls it only
when its registry has no entry for the person's box, or the entry's
credential was refused: enrolling again replaces the entry's connection, which
would cut the sessions working there.

## A switch, step by step

```mermaid
stateDiagram-v2
    [*] --> Settled
    Settled --> Confirming: pick another place, sessions working
    Settled --> Moving: pick another place, nothing working
    Confirming --> Settled: Cancel
    Confirming --> Moving: Switch
    state Moving {
        [*] --> SignIn: cloud
        [*] --> Commit: the Mac
        SignIn --> Box: default cloud read and connected, at once if it already was
        Box --> Reach: box enrolled
        Reach --> Twin: box gateway connected
        Twin --> Commit: twin made
    }
    Moving --> Settled: commit taken, root read again
    Moving --> Failed: a step failed or was refused
    Failed --> Moving: Try again
    Failed --> Settled: pick the place it is in
```

- **Every pick has a version.** Each answer carries the version of the pick
  that sent it, and one from an older pick changes nothing. A pick is
  recorded before anything is asked, even which cloud is the default: that
  question is the first step, so its answer carries a version too, and no
  sign-in is opened for a pick that is no longer the newest. A pick made while
  the steps before the commit are out simply starts over; those steps only
  find or make the same box and twin, so nothing is undone.
- **One cloud per switch.** The first step answers with the default cloud, and
  the reducer hands that cloud to every step after it. A default changed on
  the way counts for the next switch. Boat connects through its sign-in in the
  browser; a cloud connected with a key, such as Agent37, has none: if its
  connection is gone by then, the switch stops and says to connect it. A project that already has a twin on
  another cloud's box gets a second twin on this one; the first stays.
- **One commit out per surface.** A pick made while a commit is out waits for
  its answer and then starts. Two commits from one surface could otherwise
  land in either order. That holds for a pick of the place the window still
  reads as the home too: the commit out can change the home, so the pick is
  kept and compared with the home the answer leaves. That home is known only
  from the gateway's own yes; after a refusal or a lost reply it is unknown, and
  the kept pick starts, since a switch to the home changes nothing. Only the reducer decides
  what a pick means; the command hands it the home it read.
- **The gateway decides.** A commit from an old read is refused
  (`revision_moved`), and the surface reads the root again. A commit whose reply
  was lost is a failure to the surface; if it landed, the next read shows it.
  A switch settles only when the gateway said yes and the window's own read
  shows the new home: the tick and the routing of new sessions both read that
  one copy (`placeOf` is `homeGateway`), so a yes the window has not read yet
  is a failure with Try again, never a tick that new sessions disagree with.
- **Working sessions are counted, never moved.** Before the switch, sessions
  of the project that are working on the other side, the Mac or a cloud box, are
  counted by where they run, and the dialog says they stay there. A session on
  another cloud's box is on the picked side, so it is not counted; it stays too. Nothing is
  sent to them.

## Where new sessions start

A new session in a project starts in the home channel (the root itself, or
its twin), with the root's agent, model and access. A draft that has not been
sent yet follows the home: one opened before a switch starts where the project
runs when it is sent (see
[Start new chats where the project runs](project-place-starts.md)). If the box is asleep it is
woken first; if it cannot be reached the send fails with one line and never
falls back to the Mac. A session that already exists is reached by its own
id, on its own gateway, as before.

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Window
    participant M as Mac gateway
    participant B as Box gateway
    P->>W: Where it runs: Cloud box
    W-->>P: 2 sessions are working on This Mac and will stay there
    P->>W: Switch
    W->>M: boxes.getProvider
    M-->>W: boat, the default cloud
    W->>M: boxes.ensure boat
    M-->>W: the box and its enrollment
    W->>B: projects.create home-ch_1 (twin)
    B-->>W: ch_9
    W->>M: projects.packFolder ch_1
    M-->>W: size and digest
    loop each 32 KiB piece
        W->>M: projects.readFolderPack
        W->>B: projects.writeFolderPack ch_9
    end
    B-->>W: seeded
    W->>M: projects.setHome ch_1 from version 3 to box ch_9
    M-->>W: version 4, home box
    P->>W: New session in the project
    W->>B: conversation start in ch_9
```

## Rules the model checks

| Rule | What it means |
| --- | --- |
| `OneBox` | However often a pick asks, the person has one box on the switch's cloud. |
| `OneTwin` | A project has at most one twin on a box. |
| `HomeExists` | The home is always a channel that exists. |
| `HomeHasFiles` | A project's home on a box always holds its copy of the files. |
| `SessionsInChannels` | A session only starts in a channel that exists. |
| `ViewNeverAhead` | A surface never shows a version the gateway has not reached. |
| `LastPickWins` | With nothing else switching it, the last pick that settled is the home. |
| `OneCommit` | A surface has at most one commit out. |
| `SettledShowsHome` | A settled surface that has read the latest root shows the real home. |

With two places, an older pick's answer can only be for the same place as a
newer one, so the model cannot show harm from taking it. The code still drops
it by version, which the property test checks.

The model has one cloud. That a switch keeps to the cloud its first step
answered with is checked in the reducer's random-order test instead.

The negative controls are in `scripts/state-docs/probes/project-place.mjs`.
