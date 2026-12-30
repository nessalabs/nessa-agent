---
id: gateway-place-by-itself
title: Where a chat works when nobody says
kind: statechart
status: implemented
parent: gateway
summary: The gateway gives a new chat its own worktree when the project folder has
  nothing uncommitted. Otherwise the chat works in the folder.
sources:
  - crates/nessa-away/src/application/own_copies/by_itself.rs
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-conversation/src/application/service/creating/create.rs
  - design/features/gateway/chat-base.md
sourceRevision: "0000000000000000000000000000000000000000"
diagramLinks: {}
model:
  spec: tla/services/gateway/PlaceByItself.tla
  config: tla/services/gateway/PlaceByItself.cfg
---
# Where a chat works when nobody says

In Simple mode the window doesn't ask where a new chat works, and leaves it to the
gateway. The gateway looks at the project's folder when the first message comes.
[The copy's own page](own-copies.md) says what becomes of the worktree afterwards.

```mermaid
stateDiagram-v2
    [*] --> Looks: the first message
    Looks --> Opens: an earlier try made its worktree
    Looks --> Opens: something is not committed, or it can't tell
    Looks --> Makes: nothing would be left out
    Makes --> Opens: it is there, or it could not be made
    Opens --> InItsWorktree: the chat has one
    Opens --> InTheFolder: the chat has none
    Opens --> [*]: the chat was not made, and the next try looks again
    InItsWorktree --> [*]
    InTheFolder --> [*]
```

One try at a time decides for a chat, because the chats' service holds the chat's id
until the chat is made. A chat that is there is never looked at again, so it stays where
it started.

A worktree of an earlier try is used as it is, also when the folder has open edits by
then. It was made while nothing would have been left out.

Not being able to look, or to make the worktree, never refuses the message. Only an
earlier worktree that can't be cleared, or a record of one that can't be read, does:
the chat could otherwise open in a place that is half gone.

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLeftOut` | A chat gets a worktree only when the folder had nothing uncommitted. |
| `WorksInItsOnlyPlace` | A chat in the folder has no worktree, and one that has a worktree works there. |
| `StaysWhereItStarted` | A chat that is there never changes its place. |
| `AlwaysGoesOn` | Every answer leads to a chat that opens. None of them stops the message. |

## Scenario

One chat and up to three tries. A person edits the folder or commits at any time, a try
can fail at any step, and the gateway can stop. The keeper removes an unused worktree
between two tries. The model doesn't hold what counts as uncommitted: the tests with real
Git do.

## Negative controls

| Control | Breaks |
| --- | --- |
| Give it a worktree although something is not committed | `NothingLeftOut` |
| Decide again for a chat that is there | `StaysWhereItStarted` or `WorksInItsOnlyPlace` |
| Forget the worktree an earlier try made | `WorksInItsOnlyPlace` |
| Refuse the message when something is not committed | `AlwaysGoesOn` |

Every rule is broken by its control.
