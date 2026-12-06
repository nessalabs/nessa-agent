---
id: desktop-terminal-record
title: Terminal record lane
kind: statechart
status: proposed
sourceRevision: "174c492a189b11827e56588143aa97ccca0d0bff"
summary: One lane applies every terminal input in order. The gateway store is the only saved-command store. An intent records the initiator before any helper effect.
parent: desktop-workspace
sources:
  - docs/adr/done/1671-supervised-terminal-helper.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TerminalRecord.tla
  config: tla/services/desktop/workspace/TerminalRecord.cfg
---

# Terminal record lane

One lane thread owns a terminal's lifecycle. The helper reader forwards every raw frame, in arrival order, and does not look a destination up. The gateway store is the only saved-command store. A person action commits an intent, including the initiator, before the helper is asked to kill a shell. Completion does not change that initiator. Waiting for the helper to answer is not an input. A failed commit leaves the store unchanged.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Applying: next input
    Applying --> Idle: commit succeeded, or the commit failed and the record is unchanged
```

An exit noted while inventory is the current input stays queued. The lane binds the row, then the exit marks it ended. A close writes that person's intent before the shell is killed. The audit at completion uses that initiator. An unknown outcome leaves the intent, and the later end does not substitute another initiator.

## Model coverage

One terminal. The model checks that an exit is not applied before the row is bound, and that a person's close is audited as that person because the intent wrote the initiator before completion.

Not modelled: more than one terminal, the helper process itself ([supervised terminal helper](terminal-helper.md)), or frame budgets. The helper keeps no saved-command revision, so the explicit-forget revision gap does not remain. Safety only. No progress claim. The gateway tests of the lane are the execution evidence; this model is not.
