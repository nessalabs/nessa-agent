---
id: desktop-workspace-project-place-starts
title: Start drafts and the coordinator chat where the project runs
kind: statechart
status: implemented
parent: desktop-workspace
summary: Nothing a project has not started yet is pinned to a place. A draft is
  kept on the home the window last read and moves when a read shows a new one;
  the project's coordinator chat is one conversation id on every place, shown
  where it began, and until then at the home.
sources:
  - src/desktop/workspace/model/project-join.ts
  - src/desktop/workspace/application/usecases/updates.ts
  - src/desktop/workspace/application/workspace-state.ts
  - src/desktop/workspace/adapters/store/place-commands.ts
  - crates/nessa-conversation/src/application/service/moving/channels.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProjectPlaceStarts.tla
  config: tla/services/desktop/workspace/ProjectPlaceStarts.cfg
  steps:
    Init: The project runs on the Mac. The window has read that, keeps no draft, and
      the coordinator chat has not begun.
    Move: The project's home moves, from any surface.
    Read: The window reads the root and lists the chats. A draft it keeps moves to
      the home the read shows.
    Open: The person opens a new chat in the project, kept on the home the window
      last read.
    Send: The draft's first message starts it where it is kept.
    Coordinate: The person sends to the coordinator chat. It begins where the window
      shows it, unless it began there already.
    CoordinateElsewhere: Another surface begins the coordinator chat at the home,
      once, before the window has read that.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-01T16:52:10.741Z
  config: tla/services/desktop/workspace/ProjectPlaceStarts.cfg
  modelDigest: 89a1f8d12a311d4445615d14ff148cd43b896b3243cc7d2fa651d677a882c906
  states: 288
  held:
    - DraftAtHome
    - StartsAtHome
    - ShownBegun
  broke: []
  unchecked: []
---
# Start drafts and the coordinator chat where the project runs

[Switching where a project runs](project-place.md) moves only where *new*
sessions start. Two things in a project are not sessions yet, and neither is
pinned to a place until its first message:

- **A draft.** A new chat the person opened and has not sent. It is kept on
  the home the window last read. When a read shows the project's home moved,
  every draft in the project moves with it, keeping what was typed in it, its
  model and its access, and the pane it is in. Its id keeps its own part and
  takes the new gateway's, so it is the same draft.
- **The coordinator chat.** A project has one, and it is one conversation id
  on every place: the twin on a box is made with the root's coordinator id.
  The window shows it on the place where it began, the Mac's first; until it
  has begun anywhere, on the home. So a project switched to its box before
  its coordinator chat began starts it on the box, and a coordinator chat that
  began on the Mac stays there, like any session that already exists. The
  twin keeps the id it was made with: when erasing the root's coordinator
  chat gives the root a new one, the twin is still the same twin (it is
  matched by its root alone), and the window shows the twin's own id there.

## One owner for each fact

| Fact | Owner |
| --- | --- |
| Where the project's new chats start | The root's place (`projects.setHome`), as the window last read it |
| Which gateway a draft is kept on | The window's drafts, derived again from that home on every read (`draftsFollowHome`); nothing else picks it |
| The project's coordinator conversation id | The root channel; its twins are made with the same id and never change it |
| Where the coordinator chat began | The gateways' lists of chats: a place lists it once it has begun there |
| Which coordinator chat the window shows | `joinProjects`, from those lists and the home, on every read |

## Issue lead chats stay with their issue

An issue's lead chat starts on the gateway that holds the issue, the root's.
The lead is sent its brief by that gateway, and its issue tools
(`read_issue`, `post_to_issue`, `move_issue`) read and write that gateway's
issue store. A box's gateway holds neither, so a lead started there could not
be briefed or report back. Leads move with the issue only once issue tools
reach across gateways.

## Rules the model checks

| Rule | What it means |
| --- | --- |
| `DraftAtHome` | A draft is kept on the home the window last read. |
| `StartsAtHome` | A chat started from a draft starts on the home the window had read. |
| `ShownBegun` | A window that has read the chats shows a coordinator chat that began. |

The window can still begin the coordinator chat in a second place when
another surface began it where the window has not read yet. Then both exist,
and every surface shows the Mac's, the same one, once it reads.

The negative controls are in `scripts/state-docs/probes/project-place.mjs`.
