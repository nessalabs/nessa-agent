---
id: gateway-place-by-itself
title: Where a chat works when nobody says
kind: statechart
status: implemented
parent: gateway
summary: The gateway gives a new chat its own worktree when the project folder
  has nothing uncommitted. Otherwise the chat works in the folder.
sources:
  - crates/nessa-away/src/application/own_copies/by_itself.rs
  - crates/nessa-away/src/application/own_copies.rs
  - crates/nessa-conversation/src/application/service/creating/create.rs
  - design/features/gateway/chat-base.md
sourceRevision: "4ecca38d0616e345e141da90e4903681950cef2b"
diagramLinks: {}
model:
  spec: tla/services/gateway/PlaceByItself.tla
  config: tla/services/gateway/PlaceByItself.cfg
modelCheck:
  sourceRevision: "4ecca38d0616e345e141da90e4903681950cef2b"
  checker: tlc-1.7.4
  date: 2026-12-30T16:49:30.861Z
  config: tla/services/gateway/PlaceByItself.cfg
  modelDigest: b021e4b41fdffa446076c89ee15c38ab79f9bd5cf7944c69673ea54ddec36d11
  states: 96
  held:
    - TypeOK
    - NothingLeftOut
    - WorksInItsOnlyPlace
    - StaysWhereItStarted
    - RefusedOnlyForWhatIsLeft
    - AlwaysGoesOn
  broke: []
  unchecked: []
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
    Makes --> Refused: what was half made can not be cleared
    Looks --> Refused: what an earlier try left can not be cleared
    Refused --> Looks: the next try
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

Not being able to look, or to make the worktree, doesn't refuse the message, and neither
does taking more than 30 seconds for either. Only a worktree that a try left behind and
that can't be cleared, or a record of one that can't be read, does: the chat could
otherwise open beside a worktree that is half gone.

A project's Coordinator isn't asked about. It lives as long as the project, so it works in
the project's folder. A thread it starts can get a worktree
([thread places](thread-places.md)).

## Rules

| Rule | Meaning |
| --- | --- |
| `NothingLeftOut` | A chat gets a worktree only when the folder had nothing uncommitted as the gateway looked. An edit saved after that isn't in it. |
| `WorksInItsOnlyPlace` | A chat in the folder has no worktree, and one that has a worktree works there. |
| `StaysWhereItStarted` | A chat that is there never changes its place. |
| `RefusedOnlyForWhatIsLeft` | The message is refused only while a half made worktree is there. |
| `AlwaysGoesOn` | Every other answer leads to a chat that opens. |

## Scenario

One chat and up to three tries. A person edits the folder or commits at any time, a try
can fail at any step or leave a half made worktree, and the gateway can stop. The keeper removes an unused worktree
between two tries. The model doesn't hold what counts as uncommitted: the tests with real
Git do.

## Negative controls

| Control | Breaks |
| --- | --- |
| Give it a worktree although something is not committed | `NothingLeftOut` |
| Decide again for a chat that is there | `StaysWhereItStarted` or `WorksInItsOnlyPlace` |
| Forget the worktree an earlier try made | `WorksInItsOnlyPlace` |
| Refuse the message when the worktree could not be made | `RefusedOnlyForWhatIsLeft` |
| Open the chat although a half made worktree is left | `WorksInItsOnlyPlace` |
| Refuse the message when something is not committed | `AlwaysGoesOn` |

Every rule is broken by its control.
