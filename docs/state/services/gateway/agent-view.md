---
id: gateway-agent-view
title: Show a view in the chat and take a press on it
kind: statechart
status: implemented
parent: gateway
summary: An agent shows a small view in the chat and may change or end it. A
  press names the version of the view that was on the screen. The gateway takes
  one press per version and owes the agent one turn for it, also across a
  restart. A press on an older version changes nothing.
sources:
  - docs/state/tla/services/gateway/AgentView.tla
  - design/features/agents/chat-views.md
  - crates/nessa-agent-domain/src/agent_execution/sessions/value_objects/agent_view.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/views.rs
  - crates/nessa-conversation/src/application/service/sending/views.rs
  - crates/nessa-session-view/src/agent_view.rs
  - crates/nessa-agent-tools/src/view_tool.rs
  - src/conversation/ui/agent-view.tsx
diagramLinks: {}
model:
  spec: tla/services/gateway/AgentView.tla
  config: tla/services/gateway/AgentView.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-31T10:26:35.834Z
  config: tla/services/gateway/AgentView.cfg
  modelDigest: b5a25d705a5d91257609ba45be08630c173d817d51b77d80d95f380657236b72
  states: 1176
  held:
    - TypeOK
    - OnlyWhatWasOnScreen
    - OnePressPerRevision
    - TurnOnlyForAcceptedPress
    - AnsweredNamesItsLiveTurn
    - NothingRunsInADeletedChat
    - OneAnswerPerPress
    - EndedStaysEnded
    - SentStaysClosed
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
    Answered --> Sent: the turn of a press that sent the text ends / next version
    Sent --> Sent: another press / refused, nothing sent
    Sent --> Open: agent changes it / next version
    Sent --> Ended: agent ends it, or the chat is deleted
    Open --> Ended: agent ends it, or the chat is deleted
    Answered --> Ended: agent ends it, or the chat is deleted
    Ended --> [*]
```

## Who owns what

- **The view, its version and whether it was answered**: the session journal.
- **The order of messages and turns**: the chat's queue. A press always waits
  its turn there and never interrupts the running one.
- **Who may show, change or press**: Cedar. Pressing is sending a message, so
  the existing decision on who may send covers it.
- **What is on the screen**: the window. It is only a copy, so the press
  carries the version that the person saw.

## Events

| Event | From | Checked | Outcome |
| --- | --- | --- | --- |
| Press | a person's window | Cedar, that the chat exists, that the view is open, and its version | The press and the turn it owes are saved in one write. The same request asked again gets the same answer |
| Press on another version, or on an answered or ended view | a person's window | the same | Refused as changed. Nothing is saved for the agent |
| Change or end | the agent's tool | the view's version | A new version. An answered view opens again |
| Turn ends | the chat's queue | that this turn's press is the one the view waits for | The view opens again under a new version. When that press sent the card's text, the card stays closed until the agent changes it, so nobody sends the text twice. The end of an older press changes nothing |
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
| `SentStaysClosed` | A card whose text went out opens again only when the agent changes it. |
| `OwedTurnCanStart` | While the gateway runs, nothing stands between an accepted press and its turn. |
| `AnsweredCanOpenAgain` | While the gateway runs, an answered view always has a way to stop waiting. |
| `EveryPressIsAnswered` | A press gets an answer once the gateway runs. |
| `AcceptedPressIsNeverLost` | An accepted press reaches the queue, also after a restart. |
| `AnsweredNeverSticks` | An answered view opens again, stays sent or ends. |

## In the code

The journal keeps the view's last body, its revision and whether it ended
(`SessionChange::View`). A press is the message it sends, saved as that
message's `press`, so the press and the turn it owes are one record. Nothing
stores whether a view was answered: `view_standings` reads it from the turns.
The version is written `revision.opening`. The agent's changes move the first
number, and each press that has run its course moves the second. The window sees a sent
card as answered: `sent_by` reads from the last press and the card's own button
whether its text went out. A message card that was cancelled keeps that press once
its agent ends it, so it still says that nothing was sent. How that text stands before then is
[a chart of its own](card-text.md).

The model has one view, two presses on any version so far, one of which sends, one change by the agent, and any
number of gateway restarts. It leaves out who may press, what the view shows,
and how a page the agent wrote is kept apart from the app. Those are checked by
their own rules. The negative controls are in
[agent-view.mjs](../../../../scripts/state-docs/probes/agent-view.mjs).
