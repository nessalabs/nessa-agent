---
id: host-type-where-asked
title: Type into the field an ask was made from
kind: statechart
status: proposed
summary: Nessa types only into the field that had the keyboard when the ask
  began, only while it knows of no end to that turn, and only from the latest
  reading the agent was given. What the person had on the clipboard comes back.
parent: host
sources:
  - docs/state/tla/services/host/TypeWhereAsked.tla
  - design/features/desktop/on-screen.md
  - src-tauri/src/ask/application/mod.rs
diagramLinks: {}
model:
  spec: tla/services/host/TypeWhereAsked.tla
  config: tla/services/host/TypeWhereAsked.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T10:20:41.954Z
  config: tla/services/host/TypeWhereAsked.cfg
  modelDigest: bd7baedb9c47d9fdd4d70c86be3396f41c7cd1ad1ba7888e17b396e05202eb67
  states: 1484
  held:
    - TypeOK
    - OnlyTheAskedField
    - NotOverWhatThePersonWrote
    - NotWhileKeysAreHeld
    - NotOnceTheTurnIsKnownOver
    - OnlyFromWhatTheAgentSaw
    - NothingBehindAStuckPaste
    - OnlyNessasWords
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

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent asks to type, naming the reading it saw
    Asked --> Refused: another reading, another field, changed text or selection, held keys, or the turn is over
    Asked --> Ready: all is as in that reading / keep the clipboard, put the words on it
    Ready --> Refused: something changed / put the clipboard back
    Ready --> Pressed: nothing changed / press paste once
    Pressed --> Typed: the field shows the words / put the clipboard back
    Pressed --> Unsure: the field shows something else / put the clipboard back
    Pressed --> Unsure: the field shows nothing in ten seconds / put the clipboard back, let the field go
    Asked --> Unsure: no answer reached the gateway in time
    Refused --> [*]
    Typed --> [*]
    Unsure --> [*]
```

## One reading allows one request

Each reading of the field has a number. A request to type names the number it
was made from, and the host accepts only its latest one. Typing makes a new reading, and an answer of typed carries it. So when an answer is lost, the agent has no
number that works and has to read again. It then sees what the lost request
did. This is what stops words from being typed twice, without a message that takes a
request back.

One case is left: an app that still shows its old text because the paste is
stuck in it. After ten seconds the host lets the field go, and types nothing
more in that turn.

## Who owns what

- **Which field an ask is about, and its latest reading**: Nessa Panel's host.
- **Whether the turn runs**: the gateway. It tells the panel when it ends. A
  request already on its way may still type until the host hears that.
- **What is in the field**: the other app.
- **Whether the agent may type**: Cedar.
- **Whether Nessa Panel may type at all**: macOS, by its Accessibility
  permission.
- **The clipboard**: the person. Nessa borrows it for one paste at a time.

## Events

| Event | While | Then |
| --- | --- | --- |
| The agent asks to type | the field is as in the reading it names | Typed once. The answer carries the new reading |
| The agent asks to type | the text or the selection changed since, or it names an older reading, or none | Refused |
| The agent asks to type | another field or app has the keyboard, or any modifier key is held | Refused |
| The agent asks to type | another request is still typing | It waits for that one |
| The person writes, selects or moves away | before the paste is pressed | Refused, nothing is typed |
| The person writes | after it is pressed | The words stay, and the answer is unsure |
| The app shows nothing for ten seconds | it was pressed | Unsure, the clipboard goes back, and the field is let go for this turn |
| The person copies something | while Nessa has the clipboard | What they copied stays |
| The host hears that the turn is over | before the paste is pressed | Refused |
| The panel quits or loses its connection | a request is on its way | The gateway answers unsure |
| macOS would ask before Nessa may read the clipboard, or it can't be kept whole | the agent asks to type | Refused before anything is touched |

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
| `TypedOnce` | One request types at most once. |
| `RefusedTypedNothing` | A refused request typed nothing. |
| `TypedIsTrue` | A request answered as typed did type. |
| `ClipboardComesBack` | Nessa's words never stay on the clipboard. |
| `WhatWasCopiedIsKept` | Something the person copied meanwhile is never replaced by the older clipboard. |
| `TypingCanFinish` | A request that has begun can always end. |
| `EveryCommandIsAnswered` | Every request gets an answer. |

## What the model assumes

- Looking at the field and pressing paste are one step. In the app they are two
  calls right after each other. What the person does in that app afterwards
  waits behind the paste in the same queue.
- The app takes the words before the host stops waiting, which is ten seconds.
  An app that hangs for longer would paste what the person had before. A
  clipboard manager reading the words is not taken as the app having them.
- The person copies nothing in another app in the moment between the paste and
  the app taking it.
- Only one thing is off at a time. Each of them is enough to refuse.
- Two requests, one after the other, in one field. Finding the field is checked
  by tests and by hand on a Mac.

The negative controls are in
[type-where-asked.mjs](../../../../scripts/state-docs/probes/type-where-asked.mjs).
