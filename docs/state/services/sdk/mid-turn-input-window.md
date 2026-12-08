---
id: sdk-mid-turn-input-window
title: List a message that joined a turn only beside that turn
kind: statechart
status: implemented
parent: sdk
summary: The conversation view lists only its newest turns. A message that
  joined a running turn ends when that turn ends, so the view lists the two
  together or neither, and a reader can always see whether the message ended.
sources:
  - docs/state/tla/services/sdk/MidTurnInputWindow.tla
  - crates/nessa-projection/src/projection.rs
  - scripts/mcp-test-server/evidence.mjs
diagramLinks: {}
model:
  spec: tla/services/sdk/MidTurnInputWindow.tla
  config: tla/services/sdk/MidTurnInputWindow.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-08T01:25:04.557Z
  config: tla/services/sdk/MidTurnInputWindow.cfg
  modelDigest: 92e59f1d31aa499b381203666a65dfcf558b43ca081f647b393058e7b3ad6e99
  states: 433
  held:
    - TypeOK
    - JoinedWithTurn
    - RestReadsEnded
    - RunningListed
  broke: []
  unchecked: []
---
# List a message that joined a turn only beside that turn

The rules for sending into a running turn are on the
[main page](mid-turn-input.md). A message that joins a turn keeps the status
`injected`, names the turn it joined (`steeringTarget`), and ends when that
turn ends (MIDTURN-003). A reader asks whether that turn has ended, which it
can answer only when the view lists that turn.

## Why

The view lists the newest 24 turns, and it also gives turns up to stay within
its size. It used to let go of turns one at a time, oldest first. A turn that
a later message had joined could leave while the message stayed. The message
then read as never ending: the conversation chaos check (seed 2) found
conversations that never came to rest, with joined messages whose turn the view
no longer listed. Restarts made it likely, since each resumed turn takes a row
of its own.

## The rule

When a row leaves the window, every listed row that joined its turn leaves
with it (`leaving_together`), on both paths: the count bound
(`Projection::leave`) and the size bound (`bound_view_within`). The row that
goes is the oldest that may go (`oldest_leaving`): not the running turn,
which a person stops by its id, nor a row that joined it, unless every listed
row is one of those, when the oldest row that joined the running turn goes
alone (`giving_up`), as the model's `FirstJoined` does. When the size bound is
down to one turn and the rows that joined it, those rows go and the turn
stays. Rows that leave from the start of the list are read again as earlier
turns; any other leaves a gap (`truncated`), which no read of earlier turns
fills.

The window is folded from the newest 24 records, and folded again whenever
the committed history changes. A record that joined a turn older than those is
left out after the fold (`strays`): read again as an earlier turn when it
starts the list, else a gap like the turns between a running turn and the
window. A page of earlier turns is read record
by record and keeps every record it covers; it can begin after a turn and
before a message that joined it (MIDTURN-008).

## States and events

```mermaid
stateDiagram-v2
    [*] --> Listed
    Listed --> Listed: a newer turn takes a row / the oldest row not running leaves, with the rows that joined it
    Listed --> Earlier: the turn this message joined leaves the window / the message leaves with it
    Listed --> Earlier: the view is folded again and the turn this message joined was not folded in / the message is left out
    Earlier --> [*]
```

## Bounded rule model

[MidTurnInputWindow.tla](../../tla/services/sdk/MidTurnInputWindow.tla) makes
up to four items in order, each a turn (run at once, or queued while one runs)
or a message steered into the running turn, in a window of three rows. A
running turn settles, the oldest queued turn starts (listed again if it had
left), the size bound gives up the oldest row that may go, and a restart cuts
every turn off and folds the window from the newest items.

- `JoinedWithTurn`: every listed joined row has its turn listed.
- `RestReadsEnded`: once nothing runs or waits, the reader's rule
  (`messageEnded`) finds every listed row ended.
- `RunningListed`: the running turn is always listed.

Probes in `scripts/state-docs/probes/mid-turn-input.mjs` let a row leave
without the rows that joined it, and keep a row whose turn was not folded in:
each breaks `JoinedWithTurn`. A third gives up the running turn, which breaks
`RunningListed`.

Not modelled: the size of each row, the `earlier` and `truncated` flags
(tested in `the_window_leaves_no_gap_and_keeps_what_joined_the_running_turn`),
pages of earlier turns (see
[transcript paging](../desktop/workspace/transcript-paging.md)), and what a
turn's reply holds.
