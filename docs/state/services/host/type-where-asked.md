---
id: host-type-where-asked
title: Type into the field an ask was made from
kind: statechart
status: implemented
summary: Nessa types only into the field that had the keyboard when the ask
  began, only while it knows of no end to that turn, and only from the latest
  reading the agent was given. What the person had on the clipboard comes back.
parent: host
sources:
  - docs/state/tla/services/host/TypeWhereAsked.tla
  - design/features/desktop/on-screen.md
  - src-tauri/src/ask/application/mod.rs
  - src-tauri/src/typing/application.rs
  - src-tauri/src/typing/domain.rs
  - src-tauri/src/typing/infrastructure/element.rs
  - src-tauri/src/typing/infrastructure/macos.rs
  - src/panel/adapters/asked-place.ts
  - crates/nessa-conversation/src/application/screen_asks.rs
  - crates/nessa-conversation/src/application/service/tools/screen_use.rs
sourceRevision: "4a11c2f85896fc34dafca47800879f66641f3789"
diagramLinks: {}
model:
  spec: tla/services/host/TypeWhereAsked.tla
  config: tla/services/host/TypeWhereAsked.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T10:27:32.842Z
  config: tla/services/host/TypeWhereAsked.cfg
  modelDigest: aa7583d3109be97e981a2098926cf5cb5a607817cbc66f165edfe185c1e610e6
  states: 854
  held:
    - TypeOK
    - OnlyTheAskedField
    - NotOverWhatThePersonWrote
    - NotWhileKeysAreHeld
    - NotOnceTheTurnIsKnownOver
    - OnlyFromWhatTheAgentSaw
    - NothingBehindAStuckPaste
    - OnlyNessasWords
    - OnlyOverTheWantedText
    - TypedOnce
    - RefusedTypedNothing
    - TypedIsTrue
    - ClipboardComesBack
    - WhatWasCopiedIsKept
    - TypingCanFinish
    - EveryCommandIsAnswered
  broke: []
  unchecked: []
---
# Type into the field an ask was made from

One chart follows one request to type. The agent makes it during the turn that
answers one ask. The field is the one that had the keyboard when the two keys
were held.

A turn that ended with a question hands its field to the turn that the answer
starts, when the answer was picked on the
[card](card-on-the-screen.md). Only the turn's name changes, so everything below
holds for that turn too.

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent asks to type, naming the reading it saw
    Asked --> Refused: another reading, another field, changed text or selection, held keys, or the turn is over
    Asked --> Refused: the app sits on an earlier paste
    Asked --> Selected: all is as in that reading / keep the clipboard, put the words on it, select the text to replace
    Selected --> Refused: the app selected something else, or another field, held keys, or the turn is over / put the selection and the clipboard back
    Selected --> Unsure: the person wrote in the field / put the clipboard back
    Selected --> Pressed: exactly the wanted text is selected / press paste once
    Pressed --> Typed: the field shows the words / put the clipboard back
    Pressed --> Unsure: the field shows the words and something else / put the clipboard back
    Pressed --> Unsure: the words don't show in ten seconds / put the clipboard back, remember the app as stuck
    Asked --> Unsure: no answer reached the gateway in time
    Refused --> [*]
    Typed --> [*]
    Unsure --> [*]
```

A message written in Nessa's open panel has no field: its turn may look at the
screen and [point at it](card-on-the-screen.md#a-picture-to-point-in), and a
request to read or type in it is refused before it reaches this chart.

## One reading allows one request

Each reading of the field has a number. A request to type names the number it
was made from, and the host accepts only its latest one. Typing makes a new reading, and an answer of typed carries it. So when an answer is lost, the agent has no
number that works and has to read again. It then sees what the lost request
did. This is what stops words from being typed twice, without a message that takes a
request back.

## One paste at a time, for the whole Mac

There is one clipboard, so there is one place to type for all asks and all
fields. It is taken before the clipboard is borrowed and is free again once the
clipboard is back, also when the turn has ended meanwhile.

Only the words themselves end the wait. A field that shows something else may
have taken a letter that the person typed just before, with the paste still
behind it. So Nessa's words stay on the clipboard until the field shows them or
ten seconds have passed.

An app that never showed them may still paste later. The host remembers that
app as stuck and types nothing in it. A new ask doesn't change that. The mark
goes when the app is quit, when the words show up, or when the field shows what
the person typed or clicked after the paste, since that waited behind it. The
host takes that from two signs together: the text is no longer what it was when
the wait ended, and a key or button was pressed since. macOS counts presses for
the whole Mac, so a press in another app while the stuck app shows an older
letter late would free it too soon. That is left open.

Apps reshape what they are given: a link gets a title, a dash becomes a bullet.
The words count as shown when the text before and after the spot is the same
and what is between them matches once spaces, line breaks and marks are left
out. When something else of about that size is there after ten seconds, the
paste did land. The answer is then unsure, and the app is not marked.

## Replacing text

macOS may ask the person before the clipboard is read, which can take seconds.
So the host looks at the field again after that. To replace text it then
selects it, reads the selection back, and
presses paste right after. An app that selects something else gets no paste,
and the selection from before comes back.

## Who owns what

- **Which field an ask is about, and its latest reading**: Nessa Panel's host.
  It counts presses and clicks from the moment the keys are held. If one lands
  before the field is found, the ask has no field.
- **Whether the turn runs**: the gateway. It tells the panel when it ends. The room to
  say so is set aside when the turn starts, and a turn with no room gets no field. A
  request already on its way may still type until the host hears of the end.
- **What is in the field**: the other app.
- **Whether the agent may type**: Cedar.
- **Whether Nessa Panel may type at all**: macOS, by its Accessibility
  permission.
- **The clipboard**: the person. Nessa borrows it for one paste at a time.

## Events

| Event | While | Then |
| --- | --- | --- |
| The agent asks to type | the field is as in the reading it names | Typed once. Only an answer of typed carries the new reading |
| The agent asks to type | the text or the selection changed since, or it names an older reading, or none | Refused |
| The agent asks to type | another field or app has the keyboard, or any modifier key is held | Refused |
| The agent asks to type | another request is still typing | It waits for that one |
| The person writes, selects or moves away | before anything is selected | Refused, nothing is typed |
| The app does not select the text to replace | before the paste is pressed | Refused, the earlier selection comes back |
| The person writes | the text to replace is selected | Unsure, since they may have written over it |
| The person writes | after it is pressed | The host waits for the words, and the answer is unsure |
| The app shows nothing for ten seconds | it was pressed | Unsure, the clipboard goes back, and nothing more is typed in that app while it is marked as stuck |
| The person copies something | while Nessa has the clipboard | What they copied stays |
| The host hears that the turn is over | before the paste is pressed | Refused |
| Somebody other than the owner, or another agent, writes into the turn | any | For the host the turn is over, so its words can't lead to typing |
| The panel's page reloads or loses its connection | a request is on its way | The gateway answers unsure, and the host still puts the clipboard back |
| Nessa Panel is quit | Nessa has the clipboard | It puts the clipboard back first. A crash can't |
| The agent was already told it isn't sure | the request still waits | It is dropped, so that no words appear late |
| macOS would ask before Nessa may read the clipboard | the agent asks to type | The host reads it, so that macOS asks and lists Nessa Panel in its settings. Allowed within four seconds, it goes on. Otherwise refused, with what to allow |
| macOS never lets Nessa read the clipboard, or it can't be kept whole | the agent asks to type | Refused before anything is touched |

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `OnlyTheAskedField` | Paste is never pressed while another field has the keyboard. |
| `NotOverWhatThePersonWrote` | It is never pressed when the text or selection changed since it was read. |
| `NotWhileKeysAreHeld` | It is never pressed while the person holds keys. |
| `NotOnceTheTurnIsKnownOver` | It is never pressed once the host heard that the turn is over. |
| `OnlyFromWhatTheAgentSaw` | It is never pressed for a request made from an older reading. |
| `NothingBehindAStuckPaste` | It is never pressed while an app may still sit on an earlier paste. |
| `OnlyNessasWords` | The app never takes the person's own clipboard. |
| `OnlyOverTheWantedText` | It is never pressed when the app selected something else than the text to replace. |
| `TypedOnce` | One request types at most once. |
| `RefusedTypedNothing` | A refused request typed nothing, and nothing the person had was lost. |
| `TypedIsTrue` | A request answered as typed did type. |
| `ClipboardComesBack` | Nessa's words never stay on the clipboard. |
| `WhatWasCopiedIsKept` | Something the person copied meanwhile is never replaced by the older clipboard. |
| `TypingCanFinish` | A request that has begun can always end. |
| `EveryCommandIsAnswered` | Every request gets an answer. |

## What the model assumes

- Reading the selection back and pressing paste are one step. In the app they
  are two calls right after each other. A letter that the person typed just
  before may still land first, and the model has that. A click that moves the
  keyboard in that same moment is not in it. What the person does in that app afterwards
  waits behind the paste in the same queue.
- The app takes the words before the host stops waiting, which is ten seconds.
  An app that hangs for longer would paste what the person had before, into the
  field they chose. Leaving Nessa's words there instead would lose what they
  copied. A
  clipboard manager reading the words is not taken as the app having them.
- The person copies nothing in another app in the moment between the paste and
  the app taking it.
- Only one thing is off at a time. Each of them is enough to refuse.
- Two requests, one after the other, in one app, with a new ask between them or
  not. Finding the field is checked
  by tests and by hand on a Mac.

The negative controls are in
[type-where-asked.mjs](../../../../scripts/state-docs/probes/type-where-asked.mjs).
