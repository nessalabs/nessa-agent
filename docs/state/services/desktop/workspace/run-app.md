---
id: desktop-workspace-run-app
title: Run a chat's app from its work
kind: statechart
status: implemented
parent: desktop-workspace
summary: One press on the card with a chat's work opens the chat's app, starts it,
  or asks the chat's agent to.
sources:
  - src/desktop/services/model/run-app.ts
  - src/desktop/workspace/ui/transcript/run-app.tsx
  - design/features/desktop/run-app.md
sourceRevision: "fb3e6d17da1455bbe594f3642ad03169116ce5cf"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/RunApp.tla
  config: tla/services/desktop/workspace/RunApp.cfg
---
# Run a chat's app from its work

The card with a chat's work has one button for the chat's app. The
[services](../../gateway/project-services.md) own what runs. The window keeps only what
this press waits for.

```mermaid
stateDiagram-v2
    [*] --> Open: something of the chat answers
    [*] --> Run: nothing answers
    Open --> [*]: pressed, its page opens beside the chat
    Run --> Waits: pressed, and an app of the chat is starting, or can be started
    Run --> Asks: pressed, and there is none, or it didn't start the last time
    Waits --> [*]: it answers, and its page opens
    Waits --> Open: it answers, and another page was opened meanwhile
    Waits --> Asks: its port is taken
    Waits --> Run: it ended, was refused, or didn't answer in a minute
    Waits --> [*]: the card goes, and nothing opens
    Asks --> [*]: the chat's agent works on it
    Asks --> Run: it doesn't in a minute
```

`Waits` counts the run that was starting, or else only a run newer than the one that was
there. An older answer of the services can't open or fail it. While it waits or asks, a
press does nothing.

What went wrong is shown until a press, until something answers, or until the app is started
again by anyone.

## Rules

| Rule | Meaning |
| --- | --- |
| `OnePressOneThing` | A press opens one page or sends one message, never both. |
| `AsksOnce` | The agent never has two messages about it before it worked on the first. |
| `WaitsForItsPress` | It waits only after a press, and only while its card is there. |
| `KeepsOtherPages` | The app doesn't replace a page the person opened since the press. |
| `AlwaysAWayOn` | Whatever became of the app, the button can be pressed again, or its wait can end. |

## Scenario

One service of one chat, started at most once more and by anyone, and two presses. The
window reads the services at any time, so it can be behind. The person can open another
page, leave and come back at any time.

## Negative controls

| Control | Breaks |
| --- | --- |
| Go on waiting after the page was opened | `OnePressOneThing` or `WaitsForItsPress` |
| Let the button be pressed again while the agent is asked | `AsksOnce` |
| Go on waiting after the card went | `WaitsForItsPress` |
| Open the app over a page opened meanwhile | `KeepsOtherPages` |
| Offer nothing when there is no service | `AlwaysAWayOn` |
| Offer nothing while the app starts | `AlwaysAWayOn` |

Every rule is broken by its control.
