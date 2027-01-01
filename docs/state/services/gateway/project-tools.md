---
id: gateway-project-tools
title: Choosing and suggesting the tools of a project
kind: statechart
status: implemented
parent: gateway
summary: A person chooses how each tool beside a chat shows. An agent can
  suggest tools once for a project, and the person answers in one step.
sources:
  - crates/nessa-conversation/src/application/service/creating/tools.rs
  - crates/nessa-conversation/src/domain/value_objects/tool_ways.rs
  - crates/nessa-gateway-project-tools/src/handlers.rs
  - design/features/gateway/project-tools.md
sourceRevision: "9b478c3f49767963cb38c1a3f8ab4e06327cedf9"
diagramLinks: {}
model:
  spec: tla/services/gateway/ProjectTools.tla
  config: tla/services/gateway/ProjectTools.cfg
modelCheck:
  sourceRevision: "9b478c3f49767963cb38c1a3f8ab4e06327cedf9"
  checker: tlc-1.7.4
  date: 2027-01-01T10:01:21.389Z
  config: tla/services/gateway/ProjectTools.cfg
  modelDigest: 701f53f9274a68a398cdc723da7dced6ba3609d17f2e9206950a33fa5497d014
  states: 924
  held:
    - TypeOK
    - AskedOnce
    - OneCardToAnswer
    - NeverNamesWhatIsOff
    - NotWhenTurnedOff
    - AnswerIsWhole
    - OnlyThePersonChooses
    - CanStillAsk
  broke: []
  unchecked: []
---
# Choosing and suggesting the tools of a project

Services, Keys, Database and API can stand beside a chat. For each, the person chooses When it
helps, Always or Off, for all their projects or for one. An agent can suggest tools for a
project, once.

```mermaid
stateDiagram-v2
    [*] --> NotAsked
    NotAsked --> Showing: an agent suggests tools that are When it helps
    Showing --> NotAsked: the card could not be shown
    Showing --> Open: the card is in the chat
    Showing --> Showing: the gateway stopped here, and an agent suggests again
    Showing --> Added: the person adds some, after the gateway stopped here
    Showing --> NotNow: the person says not now, after the gateway stopped here
    Open --> Added: the person adds some
    Open --> NotNow: the person says not now
    Added --> [*]
    NotNow --> [*]
```

- `Showing`: the card is claimed for this project, and may be in the chat already.
- `Open`: the card is in the chat. No other can be shown for this project.
- `Added`: the picked tools became Always here, in the same step.

A suggestion, a choice and an answer each wait for the one before. So `Showing` is seen from
outside only when a gateway stopped there. The card then may or may not be in the chat. It can
be answered when it is, and a new suggestion may take its place. A card that is in the chat but
couldn't be saved yet stays `Showing` too: the next save carries it, or a stop loses it. The card that was replaced can't
be answered any more.

The person can change a tool's way at any time, also of a tool that an open card names. What
they did last counts.

Which tools an agent is told about is read when its chat opens, and again at each call.

## Rules

| Rule | Meaning |
| --- | --- |
| `AskedOnce` | A project has at most one card that was open or answered. |
| `OneCardToAnswer` | Never more than one card can be answered. |
| `NeverNamesWhatIsOff` | A card names no tool that was off when it was made. |
| `NotWhenTurnedOff` | No card is made while the person has suggestions off. |
| `AnswerIsWhole` | Adding makes every picked tool Always, in the step that answers the card. |
| `OnlyThePersonChooses` | A tool is Always in a project only because the person chose or added it. |
| `CanStillAsk` | While no card was shown, the project can be asked. |

## Scenario

Two tools and two cards. The person changes the way of a tool and the switch for suggestions at
any time, and answers any card that can be answered. The gateway can fail to show a card, or
stop before or after it is shown. A stop can lose a card that
wasn't saved yet. The model leaves out which way goes before the other, teams,
chats in no project, and the record of who changed what. Those have tests.

## Negative controls

| Control | Breaks |
| --- | --- |
| Suggest again after an answer | `AskedOnce` |
| Let every card that was shown be answered | `OneCardToAnswer` |
| Suggest a tool whatever its way is | `NeverNamesWhatIsOff` |
| Suggest while suggestions are off | `NotWhenTurnedOff` |
| Answer the card and add only one tool | `AnswerIsWhole` |
| Make the suggested tools Always when the card opens | `OnlyThePersonChooses` |
| Call a card open that isn't saved yet | `CanStillAsk` |
| Keep the claim when the gateway stopped before the card | `CanStillAsk` |

Every rule is broken by its control.
