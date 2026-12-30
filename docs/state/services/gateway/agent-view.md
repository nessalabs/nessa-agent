---
id: gateway-agent-view
title: Show a view in the chat and take a press on it
kind: statechart
status: proposed
parent: gateway
summary: An agent shows a small view in the chat and may change or end it. A
  press names the version of the view that was on the screen. The gateway takes
  one press per version and owes the agent one turn for it, also across a
  restart. A press on an older version changes nothing.
sources:
  - docs/state/tla/services/gateway/AgentView.tla
  - design/features/agents/chat-views.md
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentView.tla
  config: tla/services/gateway/AgentView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-30T02:47:35.647Z
  config: tla/services/gateway/AgentView.cfg
  modelDigest: 7f1d386fe5d5154b49bb9f8b4151af69122a2b619577daba802dcb69af3a0c10
  states: 1026
  held:
    - TypeOK
    - OnlyWhatWasOnScreen
    - OnePressPerRevision
    - TurnOnlyForAcceptedPress
    - AnsweredNamesItsLiveTurn
    - NothingRunsInADeletedChat
    - OneAnswerPerPress
    - EndedStaysEnded
    - OwedTurnCanStart
    - AnsweredCanOpenAgain
    - EveryPressIsAnswered
    - AcceptedPressIsNeverLost
    - AnsweredNeverSticks
  broke: []
  unchecked: []
---
# Show a view in the chat and take a press on it

One chart follows one view in one chat. The view is a record in the session
journal. Its number (`revision`) goes up each time the agent changes or ends
it, and each time it opens again after a press.

```mermaid
stateDiagram-v2
    [*] --> Open: agent shows the view / version 1
    Open --> Open: agent changes it / next version
    Open --> Answered: press on this version / save the press and the turn it owes
    Open --> Open: press on an older version / refused, nothing sent
    Answered --> Answered: another press / refused, nothing sent
    Answered --> Open: agent changes it / next version
    Answered --> Open: the press's turn ends without a change / next version
    Open --> Ended: agent ends it, or the chat is deleted
    Answered --> Ended: agent ends it, or the chat is deleted
    Ended --> [*]
```

## Who owns what

- **The view, its version and whether it was answered**: the session journal.
- **The order of messages and turns**: the chat's queue. A press always waits
  its turn there and never interrupts the running one.
- **Who may show, change or press**: Cedar.
- **What is on the screen**: the window. It is only a copy, so the press
  carries the version that the person saw.

## Events

| Event | From | Checked | Outcome |
| --- | --- | --- | --- |
| Press | a person's window | Cedar, that the chat exists, that the view is open, and its version | The press and the turn it owes are saved in one write. The same request asked again gets the same answer |
| Press on another version, or on an answered or ended view | a person's window | the same | Refused as changed. Nothing is saved for the agent |
| Change or end | the agent's tool | the view's version | A new version. An answered view opens again |
| Turn ends | the chat's queue | that this turn's press is the one the view waits for | The view opens again under a new version. The end of an older press changes nothing |
| Gateway starts | the gateway | presses whose turn was not queued | The owed turn is queued, once, under the press's own ID |
| Chat deleted | a person | | The view ends and no owed turn runs |

Opening again needs a new version. Without one, a second click held up by a
slow connection would arrive after the view opened and count as a new answer.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `OnlyWhatWasOnScreen` | An accepted press was made on the version it is counted for, while that version was open. |
| `OnePressPerRevision` | Two presses are never accepted for one version. |
| `TurnOnlyForAcceptedPress` | A turn exists for a press exactly when that press was accepted. |
| `AnsweredNamesItsLiveTurn` | An answered view always has a turn that is owed or not over. |
| `NothingRunsInADeletedChat` | A deleted chat has no open view and no turn from a press. |
| `OneAnswerPerPress` | A press is decided once, however often it is sent. |
| `EndedStaysEnded` | An ended view never opens again. |
| `OwedTurnCanStart` | While the gateway runs, nothing stands between an accepted press and its turn. |
| `AnsweredCanOpenAgain` | While the gateway runs, an answered view always has a way to open again. |
| `EveryPressIsAnswered` | A press gets an answer once the gateway runs. |
| `AcceptedPressIsNeverLost` | An accepted press reaches the queue, also after a restart. |
| `AnsweredNeverSticks` | An answered view opens again or ends. |

The model has one view, two presses on any version so far, one change by the agent, and any
number of gateway restarts. It leaves out who may press, what the view shows,
and how a page the agent wrote is kept apart from the app. Those are checked by
their own rules. The negative controls are in
[agent-view.mjs](../../../../scripts/state-docs/probes/agent-view.mjs).
