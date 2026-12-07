---
id: desktop-terminal-record
title: Terminal record lane
kind: statechart
status: proposed
sourceRevision: "e416a3afd61a85ee463aaaebb94a64ded9271b63"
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

One lane thread owns a terminal's lifecycle. The helper reader forwards every raw frame, in arrival order, and does not look a destination up. The enqueue caps output bytes for one session and never drops a lifecycle frame. Each frame keeps the link epoch it arrived on. The gateway store is the only saved-command store. A person action commits an intent, including the initiator, before the helper is asked to kill a shell or to take a new title. Completion does not change that initiator. An unknown rename leaves the title intent. Waiting for the helper to answer is not an input, and no lock is held across a wait on the lane. A failed commit leaves the store unchanged.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Applying: next input
    Applying --> Idle: commit succeeded, or the commit failed and the record is unchanged
```

An exit noted while inventory is the current input stays queued. The lane binds the row, then the exit marks it ended. A close writes that person's intent before the shell is killed. The audit at completion uses that initiator. An unknown outcome leaves the intent, and a later exit frame or an exited inventory row reads that intent inside the resume lock instead of substituting the helper. A rename while that close is unresolved is refused in the same lock, and the close intent stays. An unsaved title is shown only after the helper accepts it; a refusal leaves the old title and a retry asks again. A resume clear drops the saved command and does not discharge a pending close. The next running inventory retries that close, and a later exit keeps that person. A write of a saved record reads the file inside that same lock and does not put a record back after resume is off or the file is gone. Output past the session cap is dropped, and every view that lost output is marked for a redraw.

## Model coverage

One terminal. The model checks that an exit is not applied before the row is bound, that a person's close is audited as that person because the intent wrote the initiator before completion, that an exit does not replace that audit, that a title the helper still owes was audited as that person when the intent was written, that a close intent is not replaced by a title, that a close is discharged only by termination, and that an unsaved title is shown only after the helper accepts it.

Not modelled: more than one terminal, the helper process itself ([supervised terminal helper](terminal-helper.md)), or frame budgets. The helper keeps no saved-command revision, so the explicit-forget revision gap does not remain. Safety only. No progress claim. The gateway tests of the lane are the execution evidence; this model is not.
