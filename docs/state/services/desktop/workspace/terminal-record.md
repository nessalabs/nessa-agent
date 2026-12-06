---
id: desktop-terminal-record
title: Terminal record lane
kind: statechart
status: proposed
sourceRevision: "174c492a189b11827e56588143aa97ccca0d0bff"
summary: One lane applies every terminal input in order. An exit cannot land before the inventory that binds the row, and an unknown close keeps its person.
parent: desktop-workspace
sources:
  - docs/adr/done/1671-supervised-terminal-helper.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TerminalRecord.tla
  config: tla/services/desktop/workspace/TerminalRecord.cfg
---

# Terminal record lane

One lane thread owns a terminal's lifecycle and its resume record. The helper reader only enqueues. Inventory, exit, thread end, resume, close, forget, title, and settings are inputs on that queue. One input finishes, including the helper ask it makes, before the next input starts. A failed commit leaves the record unchanged.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Applying: next input
    Applying --> Idle: commit succeeded, or the commit failed and the record is unchanged
```

An exit noted while inventory is the current input stays queued. The lane binds the row, then the exit marks it ended. An unknown close writes that person's pending intent and leaves the file. A later end removes the file and audits that person.

## Model coverage

One terminal. The model checks that an exit is not applied before the row is bound, and that settling a person's close does not audit it as the helper.

Not modelled: more than one terminal, the helper process itself ([supervised terminal helper](terminal-helper.md)), frame budgets, or the explicit-forget revision gap tracked in issue 1808. Safety only. No progress claim. The gateway tests of the lane are the execution evidence; this model is not.
