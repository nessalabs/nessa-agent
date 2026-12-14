---
id: desktop-workspace-artifact-thread-working
title: Show the agent working on a thread
kind: statechart
status: proposed
parent: desktop-workspace
summary: A comment thread shows the agent working while any ask naming it that
  the desktop knows of has not ended; the desktop works this out from the asks
  and turn ends it has heard of, so late, repeated or lost events leave it
  behind but never wrong, and reading the chat again catches it up.
sources:
  - design/features/desktop/chat-artifacts.md
  - src/desktop/workspace/ui/artifacts/artifact-comments.tsx
  - src/desktop/workspace/model/transcript.ts
sourceRevision: "ce0191f05a9b113cf540fb12854dbcbca670ad6e"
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

Status: proposed, models only. No code yet.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `KnowsOnlyTruth` | The desktop knows of no ask the chat lacks, and of no ask as ended that has not. It may be behind, never ahead. |
| `CaughtUpShowsTruth` | Sanity check: knowing every ask and every end, it shows working exactly when an ask is unfinished. |

The negative controls are in
[artifact-thread-working.mjs](../../../../../scripts/state-docs/probes/artifact-thread-working.mjs).
