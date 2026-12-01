---
id: desktop-workspace-project-place
title: Switch where a project runs without moving running work
kind: statechart
status: implemented
parent: desktop-workspace
summary: A project's root channel owns where its new sessions start. Picking
  the cloud finds or makes the person's box, makes the project's twin channel
  on it once, then commits the new home with a compare-and-set. Sessions that
  are working stay on their gateway; answers from an older pick change nothing.
sources:
  - src/desktop/workspace/model/project-place.ts
  - src/desktop/workspace/model/project-place.test.ts
  - src/desktop/workspace/adapters/store/place-commands.ts
  - crates/nessa-conversation/src/application/service/channels.rs
  - crates/nessa-conversation/src/workspaces/application/cloud_boxes.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectPlace.tla
  config: tla/services/desktop/workspace/ProjectPlace.cfg
  steps:
    Init: The project is on the Mac, its root channel at version 0, with no box
      and no twin.
    Pick: The person picks a place. While the surface's commit is out, the pick
      waits for it.
    ServeEnsure: The local gateway answers cloud.boxes.ensure with the person's box,
      making it only if there is none.
    ServeTwin: The box answers channel.create under the twin's request id; asked
      again, it is the same channel.
    ServeCommit: The root's gateway takes channel.setHome only from the version the
      surface read, and only to a twin that exists.
    Answer: An answer reaches the surface. One from an older pick changes nothing,
      except that a commit's answer always ends the commit it waited on.
    Lose: A step fails, or a commit's reply is lost after it landed.
    Read: The surface reads the root channel again and keeps the newer version.
    Start: The person starts a session on the home the surface last read.
    Elsewhere: Another surface switches the project, once.
    DeleteBox: The person deletes the box. The Mac gateway refuses while a
      project's home is on it.
---
# Switch where a project runs without moving running work

A project is made on one gateway: its **root** channel. Where it runs is
which gateway its new sessions start on, its **home**. A session never moves:
it stays on the gateway it started on until it ends. Moving a session to
another place is not built yet.

## One owner for each fact

| Fact | Owner |
| --- | --- |
| Where a project's new sessions start (its home) and its twins | The root's `channel_places` row on the Mac's gateway, changed only by `channel.setHome` |
| Which box is the person's | The Mac gateway's Cloud Box store (`cloud.boxes.ensure`) |
| That a channel is a twin, and of which root | The twin's own record on the box (`twinOf`) |
| What a new session starts with (agent, model, access) | The root channel; the twin keeps none of its own |
| What every agent in the project is told (its notes) | The root channel, fixed when it is made; the twin is made with the same words, so the copy can never differ |
| Whether the box gateway is reachable | The desktop gateway registry entry |
| The window's connection to the box | The desktop gateway registry: one enrollment per cloud, which every project switching at once waits for |
| Which project a session is listed under | The window's channels: a root's places name its twins (`rootsOf`), and the workspace store files every summary by them, again whenever an index changes them, keeping the summary's revision |
| A switch in progress | The desktop `project-place` reducer, one per project |

A project can switch only when its root is on the Mac's own gateway, the one
that holds the person's box. A project made on a box stays there.

The root's row holds the home (`here` or a box id), the **twins** it has (a
list of box id and channel id, in box order, one per box, at most 32) and a
version, raised by every accepted `channel.setHome`. It exists for the default channel too,
which is never stored as a channel. Only `channel.setHome` changes it: from the
version the caller read (`place_changed` otherwise), and to a box only when
this gateway holds that box and it is not deleted (`box_not_found`). The gateway
cannot see the box's channels, so the window commits a twin only after the box
answered with it. A box whose id is some project's home cannot be deleted
(`cloud_box_in_use`).

A twin is an ordinary channel on the box, made by `channel.create` with
`twinOf {gateway, channel}` naming its root and the request id
`home-<Mac gateway id>-<root channel id>`, so asking again returns the same
channel. The box itself says it is a twin, so the window hides it even when the
Mac's gateway has not loaded yet, and shows its sessions under the root.
The twin is made with the root's notes, which `channel.list` lists and which
never change once a channel is made, so an agent on the box is told what one
on the Mac is. The root's attached files are paths on the Mac; the box cannot
read them, so the twin has none.

`cloud.boxes.ensure` holds one lock per cloud. It resumes the newest box of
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
        SignIn --> Box: signed in, at once if it already was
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
  recorded before anything is asked, even whether Boat is signed in: that
  question is the first step, so its answer carries a version too. A pick made while
  the steps before the commit are out simply starts over; those steps only
  find or make the same box and twin, so nothing is undone.
- **One commit out per surface.** A pick made while a commit is out waits for
  its answer and then starts. Two commits from one surface could otherwise
  land in either order. That holds for a pick of the place the window still
  reads as the home too: the commit out can change the home, so the pick is
  kept and compared with the home the answer leaves. That home is known only
  from the gateway's own yes; after a refusal or a lost reply it is unknown, and
  the kept pick starts, since a switch to the home changes nothing. Only the reducer decides
  what a pick means; the command hands it the home it read.
- **The gateway decides.** A commit from an old read is refused
  (`place_changed`), and the surface reads the root again. A commit whose reply
  was lost is a failure to the surface; if it landed, the next read shows it.
  A switch settles only when the gateway said yes and the window's own read
  shows the new home: the tick and the routing of new sessions both read that
  one copy (`placeOf` is `homeGateway`), so a yes the window has not read yet
  is a failure with Try again, never a tick that new sessions disagree with.
- **Working sessions are counted, never moved.** Before the switch, sessions
  of the project that are working somewhere other than the picked place are
  counted by where they run, and the dialog says they stay there. Nothing is
  sent to them.

## Where new sessions start

A new session in a project starts in the home channel (the root itself, or
its twin), with the root's agent, model and access. Where it starts is decided
when its draft is opened: a draft is minted on the home's gateway and keeps
that place, so one opened before a switch still starts where it was opened,
like any other session that already exists. If the box is asleep it is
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
    W->>M: cloud.boxes.ensure boat
    M-->>W: the box and its enrollment
    W->>B: channel.create home-ch_1 (twin)
    B-->>W: ch_9
    W->>M: channel.setHome ch_1 from version 3 to box ch_9
    M-->>W: version 4, home box
    P->>W: New session in the project
    W->>B: conversation start in ch_9
```

## Rules the model checks

| Rule | What it means |
| --- | --- |
| `OneBox` | However often a pick asks, the person has one box. |
| `OneTwin` | A project has at most one twin on a box. |
| `HomeExists` | The home is always a channel that exists. |
| `SessionsInChannels` | A session only starts in a channel that exists. |
| `ViewNeverAhead` | A surface never shows a version the gateway has not reached. |
| `LastPickWins` | With nothing else switching it, the last pick that settled is the home. |
| `OneCommit` | A surface has at most one commit out. |
| `SettledShowsHome` | A settled surface that has read the latest root shows the real home. |

With two places, an older pick's answer can only be for the same place as a
newer one, so the model cannot show harm from taking it. The code still drops
it by version, which the property test checks.

The negative controls are in `scripts/state-docs/probes/project-place.mjs`.
