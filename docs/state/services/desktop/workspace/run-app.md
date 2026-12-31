---
id: desktop-workspace-run-app
title: Run a chat's app from its work
kind: statechart
status: implemented
parent: desktop-workspace
summary: One press on the card with a chat's work opens the chat's app, starts
  it, or asks the chat's agent to.
sources:
  - src/desktop/services/model/run-app.ts
  - src/desktop/services/application/service-lists.ts
  - src/desktop/workspace/ui/transcript/run-app.tsx
  - design/features/desktop/run-app.md
sourceRevision: "2c9f342a318e0824514a095808dcc79a28afa323"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/RunApp.tla
  config: tla/services/desktop/workspace/RunApp.cfg
modelCheck:
  sourceRevision: "2c9f342a318e0824514a095808dcc79a28afa323"
  checker: tlc-1.7.4
  date: 2026-12-31T08:18:46.535Z
  config: tla/services/desktop/workspace/RunApp.cfg
  modelDigest: 7a264d48c95700a62cdfb0b0b5e948dfe935c64c26d0efbe96f2abf0250ae283
  states: 1252
  held:
    - TypeOK
    - OnePressOneThing
    - AsksOnce
    - NothingStartsMeanwhile
    - WaitsForItsPress
    - KeepsOtherPages
    - AlwaysAWayOn
  broke: []
  unchecked: []
---
# Run a chat's app from its work

The card with a chat's work has one button for the chat's app. The
[services](../../gateway/project-services.md) own what runs, and the messages on their way
to the chat own what was asked. The window keeps only what this press waits for.

```mermaid
stateDiagram-v2
    [*] --> Open: something of the chat answers
    [*] --> Run: nothing answers
    Open --> [*]: pressed, its page opens beside the chat
    Run --> Waits: pressed, and an app of the chat is starting, or can be started
    Run --> Asks: pressed, and there is none, it didn't start the last time, or it didn't stop
    Waits --> [*]: it answers, and its page opens
    Waits --> Open: it answers, and another page is open by then
    Waits --> Asks: its port is taken
    Waits --> Run: it ended, was refused, or didn't answer in a minute
    Waits --> [*]: the card goes, and nothing opens
    Asks --> [*]: the message reaches the chat, and its agent works
    Asks --> Run: the message was refused, which the chat shows
```

`Waits` counts the run that was starting, or else only a run newer than the one that was
there. An older answer of the services can't open or fail it. While it waits or asks, a
press does nothing, so nothing is started while the agent is asked to repair it. The same
holds while the app is started or stopped from the list of services, which reads and acts
through the same list as this button. Only this button is held: the person can still start
the app from the list while the agent is asked. `Asks` holds for every card of the chat,
also one that was closed and opened again, because it is read from the chat's messages.

What went wrong is shown until a press, until something answers, or until the app is started
again by anyone. A refused start is shown only while the app is as it was then.

After an app that ended or didn't answer, the button says "Fix app", because the press asks
the agent.

In a browser, a page opens only for a press. After a wait the button says "Open app".

## Rules

| Rule | Meaning |
| --- | --- |
| `OnePressOneThing` | A press opens one page or sends one message, never both. |
| `AsksOnce` | No second message is sent while one is on its way. |
| `NothingStartsMeanwhile` | A press starts nothing while a message is on its way, and does nothing while the list acts on the app. |
| `WaitsForItsPress` | It waits only after a press, and only while its card is there. |
| `KeepsOtherPages` | The app doesn't replace a page the person opened since the press. |
| `AlwaysAWayOn` | Whatever became of the app, the button can be pressed, or it waits for something that ends. |

## Scenario

One service of one chat, started at most once more and by anyone, and two presses. The
window reads the services at any time, so it can be behind. The person can open and close
another page, leave and come back at any time. A message on its way arrives or is refused.
One whose answer was lost counts as on its way until the person sends it again or drops it.
One that arrives puts the agent to work, and the card goes while it works.

## Negative controls

| Control | Breaks |
| --- | --- |
| Open the page again and again | `OnePressOneThing` |
| Ask again while a message is on its way | `AsksOnce` |
| Start an app while a message is on its way | `NothingStartsMeanwhile` |
| Press while the list acts on the app | `NothingStartsMeanwhile` |
| Go on waiting after the card went | `WaitsForItsPress` |
| Open the app over a page opened meanwhile | `KeepsOtherPages` |
| Offer nothing when there is no service | `AlwaysAWayOn` |
| Offer nothing for an app that didn't stop | `AlwaysAWayOn` |
| Offer nothing while the app starts | `AlwaysAWayOn` |

Every rule is broken by its control.
