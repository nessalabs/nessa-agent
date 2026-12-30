---
id: host-type-where-asked
title: Type into the field an ask was made from
kind: statechart
status: proposed
summary: Nessa types only into the field that had the keyboard when the ask
  began, only while that turn runs, and only over text it has read. Everything
  the person had on the clipboard comes back.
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
  date: 2026-12-30T10:09:24.784Z
  config: tla/services/host/TypeWhereAsked.cfg
  modelDigest: b7fb994fba873dd7a796192fc20c78c233e580e386ab5dccc6af25162ca371ff
  states: 896
  held:
    - TypeOK
    - OnlyTheAskedField
    - NotOverWhatThePersonWrote
    - NotWhileKeysAreHeld
    - NotAfterTheTurn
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

One chart follows one request to type. It is made by the agent during the turn
that answers one ask. The field is the one that had the keyboard when the two
keys were held.

```mermaid
stateDiagram-v2
    [*] --> Asked: the agent asks to type
    Asked --> Refused: the turn is over, another field has the keyboard, the text changed, or the keys are held
    Asked --> Ready: all is as it was read / keep the clipboard, put the words on it
    Ready --> Refused: something changed / put the clipboard back
    Ready --> Pasted: still as it was read / paste once
    Pasted --> Typed: the field shows the words / put the clipboard back
    Pasted --> Unsure: the field can't be read, or shows something else / put the clipboard back
    Refused --> [*]
    Typed --> [*]
    Unsure --> [*]
```

## Who owns what

- **Which field an ask is about**: Nessa Panel's host, with the ask.
- **Which turn may use it**: the gateway, for as long as that turn runs.
- **What is in the field**: the other app. Nessa reads it again just before it
  types and keeps no copy that it trusts.
- **Whether the agent may type**: Cedar.
- **Whether Nessa Panel may type at all**: macOS, by its Accessibility
  permission.
- **The clipboard**: the person. Nessa borrows it for one paste at a time.

## Events

| Event | While | Then |
| --- | --- | --- |
| The agent asks to type | the field is as it was last read | The clipboard is kept, the words go on it, and they are pasted once |
| The agent asks to type | the person wrote in the field since it was read | Refused. The answer holds the text as it is now |
| The agent asks to type | another field or app has the keyboard | Refused |
| The agent asks to type | another request is still typing | It waits for that one |
| The person writes or moves away | before the paste | Refused, nothing is typed |
| The person writes | after the paste | The words stay, and the agent hears that Nessa isn't sure |
| The person copies something | before or after the paste | What they copied stays on the clipboard |
| The person holds the keys | before the paste | Refused, since held keys would change the shortcut |
| The turn ends or is stopped | before the paste | Refused |

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `OnlyTheAskedField` | Words never land in another field. |
| `NotOverWhatThePersonWrote` | Nothing is typed into text that changed since the agent read it. |
| `NotWhileKeysAreHeld` | Nothing is typed while the person holds the ask keys. |
| `NotAfterTheTurn` | Nothing is typed once the turn is over. |
| `OnlyNessasWords` | What is pasted is what the agent wrote, never what the person copied. |
| `TypedOnce` | One request types at most once. |
| `RefusedTypedNothing` | A refused request typed nothing. |
| `TypedIsTrue` | A request answered as typed, or as unsure, did paste. |
| `ClipboardComesBack` | Nessa's words never stay on the clipboard. |
| `WhatWasCopiedIsKept` | Something the person copied meanwhile is never replaced by the older clipboard. |
| `TypingCanFinish` | A request that has begun can always end. |
| `EveryCommandIsAnswered` | Every request gets an answer. |

## What the model assumes

- Looking at the field and pressing paste are one step. In the app they are two
  calls right after each other on one thread. A click the person makes after the
  paste waits behind it in the same app's queue.
- The app takes the words when it is told to paste. The host puts the clipboard
  back only once the words were asked for, or after two seconds.
- An app can put its own text in the field. That counts as the person writing.
- One field, two requests in a row, and one copy by the person while Nessa
  types. What the words are and how
  the field is found are checked by tests and by hand on a Mac.

The negative controls are in
[type-where-asked.mjs](../../../../scripts/state-docs/probes/type-where-asked.mjs).
