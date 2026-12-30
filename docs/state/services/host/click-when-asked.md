---
id: host-click-when-asked
title: Click once, when it is right
kind: statechart
status: implemented
summary: One ask gets at most one click. A plain one is made at once, an unsure
  one after a countdown the person can stop, and one that changes something only
  after their yes. The thing is read again right before it is clicked.
parent: host
sources:
  - docs/state/tla/services/host/ClickWhenAsked.tla
  - design/features/desktop/on-screen.md
  - src-tauri/src/clicking/application.rs
  - src-tauri/src/clicking/domain.rs
  - src-tauri/src/clicking/infrastructure/mod.rs
  - src-tauri/src/clicking/infrastructure/macos.rs
  - src-tauri/src/clicking/infrastructure/commands.rs
  - src-tauri/src/typing/application.rs
  - src/panel/adapters/asked-place.ts
  - src/panel/model/card.ts
  - crates/nessa-conversation/src/application/service/tools/screen_use.rs
sourceRevision: "33fd1eb7f8c67a830df2d4deb3cba35807887006"
diagramLinks: {}
model:
  spec: tla/services/host/ClickWhenAsked.tla
  config: tla/services/host/ClickWhenAsked.cfg
modelCheck:
  sourceRevision: "73f04895dc9aea401461fe44d7486af910f1851a"
  checker: tlc-1.7.4
  date: 2026-12-30T21:41:28.006Z
  config: tla/services/host/ClickWhenAsked.cfg
  modelDigest: 78c0d0f16e77097ebbac47de24a9ad36fee3262f4b7179a2f8c9cdcbdc35ae4e
  states: 1616
  held:
    - TypeOK
    - OneClickAnAsk
    - ChangesNeedAYes
    - UnsureIsSeenFirst
    - NeverLooserThanBefore
    - NothingAfterAStop
    - OnlyWhatWasShown
    - NotWhileThePersonIsBusy
    - NotOnceItIsOver
    - KeysGoBack
    - EscapeWorksUntilTheClick
    - AnswerIsTrue
    - EveryClickEnds
  broke: []
  unchecked: []
---
# Click once, when it is right

One chart follows one click that the agent asks for, during the turn that answers
one ask.

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent names a spot, the words on it, a reason and a kind
    Asked --> Refused: nothing there, another name, a risky name too long for the card, another app, a click was made or stopped before, or one is waiting
    Asked --> Agreed: it is what was asked and changes nothing
    Asked --> Shown: it is unsure or changes something / the card asks
    Shown --> Armed: the card has shown for one quiet second / take Tab and Escape
    Armed --> Agreed: Tab, or Click on the card
    Armed --> Agreed: six seconds passed, and it is only unsure
    Shown --> Stopped: Don't, or the card goes
    Armed --> Stopped: Escape, Don't, another key or click, or the card goes / give the keys back
    Shown --> Refused: the card doesn't show in five seconds, or 45 seconds passed
    Armed --> Refused: another app, the turn is over, or 45 seconds passed / give the keys back
    Agreed --> Stopped: a No came, the card went, or something else was pressed, before the click was made / give the keys back
    Agreed --> Refused: it moved, changed or went, a password is being typed, another app, held keys, a press since a plain click was asked for, the turn is over, or 50 seconds passed since the agent asked / give the keys back
    Agreed --> Clicked: all is as it was shown / click once, give the keys back
    Agreed --> Unsure: the app didn't say whether it took the click / give the keys back
    Refused --> [*]
    Stopped --> [*]
    Clicked --> [*]
    Unsure --> [*]
```

## The host decides the kind

The agent says how sure it is, but a page can talk an agent into something. So the
host reads the thing at the spot itself: its whole name, also when only part of it fits on the card, whether it is a button, a link or a
tab, and whether it is in a dialog. It can only make the kind stricter. What the
agent said before in the same ask counts too, also for a click that was refused, so asking again under a milder kind
changes nothing.

## The keys

Tab and Escape belong to the app the person is in. The host takes both or neither,
and only after the card has shown for a second in which nothing was pressed or
held. The second begins when the card shows, not when the click is asked for. It keeps them until the click is made or called off, so Escape works to the last moment, and gives them back then. If it can't have
them, the card names no keys and nothing counts down.

macOS counts presses without saying which. The host sees the count go up, and if it
was not Tab or Escape within 120 milliseconds, the person is doing something else, and the
click is stopped. A press on the card itself doesn't count.

A yes, or the end of the countdown, doesn't end this. The host looks at the thing once
more, and only then asks everything again: whether the person said no, closed the card,
pressed something or holds a key, whether a password is being typed, whether their app and the turn are still there, and
whether it is still in time. What the person did wins over what changed in the app.

## One answer

The agent's call stays open until the click is decided. The host stops waiting after
45 seconds and the gateway after 55, so the gateway's answer is the host's. An app
can be slow to say what is at the spot, so the host looks at the clock once more after
its last look and clicks nothing later than 50 seconds after the agent asked. If the
panel's page goes, the gateway answers that it isn't sure, and the host drops the
click, since its card is gone.

A click, a stop and an unsure answer use up the ask. Any other refusal does not, so an
agent that named the wrong thing may look again. When the agent asks the person a
question in between, the answer's turn keeps all of this.

## Who owns what

- **What is at the spot**: the other app.
- **The kind of the click, whether it was decided, by whom, and the countdown**: Nessa
  Panel's host, in one place for the whole Mac.
- **Whether the card shows, and whether the mouse is on it**: the host's card.
- **What the card says**: the panel's page. The name on it comes from the host.
- **Whether the turn runs**: the gateway.
- **Whether the agent may use the screen**: Cedar.
- **The record of the click, with its reason**: the gateway.

## Events

| Event | While | Then |
| --- | --- | --- |
| The agent asks for a click | another waits | Refused as busy |
| The agent asks for a click | this ask has had its click, or was stopped | Refused |
| The person presses Click on the card | the card has shown for less than a quiet second | Nothing yet, since the card may have come up under the mouse |
| The person presses Don't | a click waits | Stopped |
| The mouse is on the card, or keys are held | it counts down | The countdown stands still |
| The person presses another key, or clicks elsewhere | Tab and Escape are taken | Stopped |
| Another card, a new ask, or the page's reload takes the card away | a click waits | Stopped |
| The person goes to another app | a click waits | Refused |
| The turn ends | a click waits | Refused |
| The thing has moved more than 8 points, or has another name, kind or window | right before the click | Refused |

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `OneClickAnAsk` | One ask leads to at most one click. |
| `ChangesNeedAYes` | What the agent or the host calls a change is clicked only after the person's yes. |
| `UnsureIsSeenFirst` | An unsure one is clicked only after the countdown or a yes. |
| `NeverLooserThanBefore` | A later click of the ask needs at least what an earlier one needed. |
| `NothingAfterAStop` | Nothing is clicked after the person said no. |
| `OnlyWhatWasShown` | Nothing is clicked that moved or changed since. |
| `NotWhileThePersonIsBusy` | Nothing is clicked while they hold keys or are in another app. |
| `NotOnceItIsOver` | Nothing is clicked once the host heard that the turn is over. |
| `KeysGoBack` | Tab and Escape are taken only from when the card waits for them until the click is made or called off. |
| `EscapeWorksUntilTheClick` | After a yes or the countdown, Escape is still Nessa's until the click is made. |
| `AnswerIsTrue` | Clicked means it was, refused and stopped mean it was not. |
| `EveryClickEnds` | Every request gets an answer. |

## What the model assumes

- Reading the thing again and clicking it are one step. In the app they are two calls
  right after each other.
- An app says truly what its things are called. One that lies can have a button that
  says Next and buys something. The agent's own judgment and the picture are what is
  left then.
- The words that mean a change are English. In another language the host only knows
  the dialogs, and the rest is what the agent says.
- Two clicks in one ask, one after the other. Finding the thing is checked by hand on a
  Mac.

The negative controls are in
[click-when-asked.mjs](../../../../scripts/state-docs/probes/click-when-asked.mjs).
