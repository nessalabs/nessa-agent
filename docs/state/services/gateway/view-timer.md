---
id: gateway-view-timer
title: Run a timer shown in the chat
kind: statechart
status: implemented
parent: gateway
summary: The gateway owns a timer shown in the chat. It rings once, never early,
  and also when the gateway was off at its end. Pause, Resume, Cancel and Undo
  name the version of the timer the person saw. Undo works for a short while
  after Cancel.
sources:
  - docs/state/tla/services/gateway/ViewTimer.tla
  - design/features/agents/chat-views.md
  - crates/nessa-view-timers/src/domain/timer.rs
  - crates/nessa-view-timers/src/application/timers.rs
  - crates/nessa-view-timers-store/src/lib.rs
  - crates/nessa-conversation/src/application/service/sending/view_timers.rs
  - crates/nessa-gateway-timers/src/lib.rs
  - src/conversation/ui/timer-card.tsx
diagramLinks: {}
model:
  spec: tla/services/gateway/ViewTimer.tla
  config: tla/services/gateway/ViewTimer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T15:51:17.246Z
  config: tla/services/gateway/ViewTimer.cfg
  modelDigest: 59ae8ee908e88ea52f6407ae7f3672c8e743a79eb118005f4b01df551fe91b5f
  states: 1212
  held:
    - TypeOK
    - NeverRingsEarly
    - RingsAtMostOnce
    - RingsOnlyWhenFinished
    - StoppedTimerKeepsItsTime
    - AlarmIsForTheRunningTimer
    - DeletedChatHasNoTimer
    - AppliedToWhatWasSeen
    - UndoOnlyInItsWindow
    - RunsForItsWholeLength
    - RunningTimerEnds
  broke: []
  unchecked: []
---
# Run a timer shown in the chat

One chart follows one timer. A timer is a gateway record of its own. The card
in the chat names it and keeps no copy of its state, and every window counts
down from the end time the gateway gives.

```mermaid
stateDiagram-v2
    [*] --> Running: agent starts it / save its end, set the alarm
    Running --> Paused: Pause before the end / keep the time left, drop the alarm
    Paused --> Running: Resume / new end, set the alarm
    Running --> Cancelled: Cancel before the end / keep the time left, drop the alarm
    Paused --> Cancelled: Cancel / keep the time left
    Cancelled --> Running: Undo in time / new end, set the alarm
    Running --> Finished: the alarm goes off at or after the end / ring once
    Finished --> Finished: Done, or the next message / take the notice down
    Finished --> Running: 5 more min or Restart / new end, set the alarm
    Running --> Gone: chat deleted / drop the alarm
    Paused --> Gone: chat deleted
    Cancelled --> Gone: chat deleted
    Finished --> Gone: chat deleted
    Gone --> [*]
```

## Who owns what

- **The timer's state, end and time left**: the timer record.
- **The alarm**: the gateway's one alarm owner. It is rebuilt from the records
  when the gateway starts, so it holds no fact of its own.
- **How a timer stands on a turn the chat no longer lists**: the gateway's own
  record. It sends the clocks of the sixteen timers that changed last, apart
  from the cards, and a window gives them to the cards it still shows.
- **Whether the timer has ended**: the gateway. A window that reaches zero
  shows zero and waits to be told.

## Events

| Event | Checked | Outcome |
| --- | --- | --- |
| Pause or Cancel | the version the person saw, and that the end has not come | The time left is kept and the alarm is dropped |
| Pause or Cancel at or after the end | the same | Refused as changed. The timer rings |
| Resume, or Undo in time | the version the person saw | A new end from the time left, and a new alarm |
| A message in the chat | a cancelled timer | Undo closes |
| Done | the version the person saw, while the ring is up | The notice goes and the card turns small |
| 5 more min, while the ring is up, or Restart | the version the person saw | A new run with its own end, alarm and one ring |
| A message in the chat | a finished timer | The notice goes and the card turns small |
| Undo too late | the time since Cancel, and whether a message came since | Refused as changed |
| Done or 5 more min after the ring | the time since the timer was due | Refused as changed. The card offers Restart |
| Alarm | that it was set for this version, and that the end has come | Finished, and one ring that says when it was due |
| Gateway starts | each running timer | Its alarm is set again. One that ended meanwhile rings now, if that was less than an hour ago |
| Chat deleted | | The timer and its alarm go |

A ring starts no agent turn. It is up for an hour at most, counted from when the
timer was due, so a gateway that was off for a day does not tell the person
about a timer they have forgotten. A message puts away only what was cancelled
or had rung when it was sent. A chat the person has archived gives no notice; its
card still says the time is up.

The timer is saved just before its card. If the gateway stops between the two,
the timer is left without a card: it still gives its notice, which goes after an
hour or with the next message.

Undo closes with the next message in the chat or
after ten minutes, whichever comes first.

A message that puts a timer away is a change like any other: the timer gets a new
version, and the record says it was closed, by whom and with which message. A
deleted chat's timers are recorded with the person who deleted it. A press that
was already on its way is refused, and its card takes the new version and can be
pressed again.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `NeverRingsEarly` | A ring comes at the end or later. |
| `RingsAtMostOnce` | A timer rings at most once in each run. |
| `RingsOnlyWhenFinished` | A paused or cancelled timer has not rung. |
| `StoppedTimerKeepsItsTime` | A paused or cancelled timer has time left and no alarm. |
| `AlarmIsForTheRunningTimer` | While the gateway runs, a running timer has the alarm for its own version, and nothing else has one. |
| `DeletedChatHasNoTimer` | A deleted chat leaves no timer and no alarm. |
| `AppliedToWhatWasSeen` | A press is applied only to the version the person saw. |
| `UndoOnlyInItsWindow` | Undo brings a timer back only in time and before the next message in the chat. |
| `RunsForItsWholeLength` | A timer runs for its whole length, not counting the time it was stopped. |
| `RunningTimerEnds` | A running timer does not run for ever. |

The model has one timer, presses one after another, each on the version on screen when it was made, and
any number of gateway restarts. The timer can ring, or a message can put it away, while a press is on its way. It
runs a timer again for its whole length, where 5 more min is a length of its own, and a message puts a
finished timer away just as Done does. It
leaves out how long a ring stays up, a press sent twice ([a view](agent-view.md) covers that), who may press, how the notice reaches the person, and changes to the
computer's own clock. The negative controls are in
[view-timer.mjs](../../../../scripts/state-docs/probes/view-timer.mjs).
