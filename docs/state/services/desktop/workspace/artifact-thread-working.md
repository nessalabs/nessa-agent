---
id: desktop-workspace-artifact-thread-working
title: Show the agent working on a thread
kind: statechart
status: implemented
parent: desktop-workspace
summary: A comment thread shows the agent working while any ask naming it that
  the desktop knows of has not ended; the desktop works this out from the asks
  and turn ends it has heard of, so late, repeated or lost events leave it
  behind but never wrong, and reading the chat again catches it up.
sources:
  - design/features/desktop/chat-artifacts.md
  - src/desktop/workspace/ui/artifacts/artifact-comments.tsx
  - src/desktop/workspace/model/transcript.ts
  - src/desktop/workspace/model/artifact-thread-asks.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
sourceRevision: "118cea94cf89f6049d304e03c8d78020468b50ff"
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ArtifactThreadWorking.tla
  config: tla/services/desktop/workspace/ArtifactThreadWorking.cfg
modelCheck:
  sourceRevision: "ce0191f05a9b113cf540fb12854dbcbca670ad6e"
  checker: tlc-1.7.4
  date: 2026-12-14T08:13:57.825Z
  config: tla/services/desktop/workspace/ArtifactThreadWorking.cfg
  modelDigest: 4146a0cae6a75df68c7afdfd62c4dfe66bce08a53f24592ed542a8321ddd5fbb
  states: 1074
  held:
    - KnowsOnlyTruth
    - CaughtUpShowsTruth
  broke: []
  unchecked: []
---
# Show the agent working on a thread

While the agent works on an ask from a comment thread, the thread shows it
working. The gateway owns the asks and their turns
([Ask agent about an artifact](../../gateway/artifact-ask.md));
the desktop only works out what to show.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Working: learns of an ask it has not seen end
    Working --> Working: learns of another ask, or of one ask ending while another is open
    Working --> Idle: knows every ask it has heard of ended
    Idle --> Working: reads the chat again and finds an unfinished ask it missed
    Working --> Idle: reads the chat again and finds every ask ended
    Idle --> Idle: reads the chat again, nothing unfinished
    Working --> Working: reads the chat again, an ask still unfinished
```

- **Worked out, not stored.** The desktop keeps which asks naming the thread
  it has heard of and which of them ended, and shows working while any of
  them has not ended. It keeps no working flag.
- **Events can be late, repeated or lost.** Each event only adds to one of
  the two sets, so a late or repeated one cannot make the desktop believe
  something false. A lost one leaves it behind: an ask it never heard of, or
  an end it never heard of. Reading the chat again sets both from the chat.
- **No reply** is an ask whose turn ended with no reply written for it. The
  desktop reads it from the thread's replies and the turn; that reading is
  its tests, not this model.

Status: implemented. `model/artifact-thread-asks.ts` works it out from the
chat as read: each of the person's messages that names a thread carries its
answering turns and whether they ended (`threadAsk`). One function owns
that mapping, `answeringTurns` in `model/retry.ts`, from the gateway's own
facts: a resent turn's attempts count (`resumedFrom`), a failed turn with a
retry owed has not ended (`retryOwed`), and an ask steered into a running
turn is answered by that turn's chain (`injected`, `steeringTarget`). When
the receiving turn is not listed it says nothing, so the thread shows
neither state rather than a false one. Working shows while any ask
naming the thread runs. "No reply" shows for the newest ended ask with no
agent reply carrying one of its attempts' executions, and only once the
comments read after the latest change answered, so a reply still being read
never shows as none. A message still sending, or held waiting for an agent,
carries no turn yet, so the thread falls behind for it rather than showing
anything false.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `KnowsOnlyTruth` | The desktop knows of no ask the chat lacks, and of no ask as ended that has not. It may be behind, never ahead. |
| `CaughtUpShowsTruth` | Sanity check: knowing every ask and every end, it shows working exactly when an ask is unfinished. |

The negative controls are in
[artifact-thread-working.mjs](../../../../../scripts/state-docs/probes/artifact-thread-working.mjs).
