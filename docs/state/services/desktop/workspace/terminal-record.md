---
id: desktop-terminal-record
title: Terminal record lane
kind: statechart
status: proposed
sourceRevision: "7afc814086a5458f337ef029ce851e155a328603"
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

One lane thread owns a terminal's lifecycle. The helper reader forwards every raw frame, in arrival order, and does not look a destination up. The enqueue caps output bytes for one session and never drops a lifecycle frame. Each frame keeps the link epoch it arrived on. The gateway store is the only saved-command store. Every change to a terminal's live title, saved file, or pending intent goes through `terminal::record::step`, and `TerminalHub::apply_record` is the only writer. A close or saved-title rename commits its intent before the helper is asked to act. The caller keeps the terminal gate while waiting off the lane and releases the resume lock while the helper runs. The lane applies the helper's acknowledgement with the current record under the resume lock. If the first save arrives during a rename, the acknowledgement commits the accepted title and an audit with the original caller. If the file was removed during the wait, the acknowledgement can update the live title without recreating the saved record. If the acknowledgement cannot persist the title and audit, the caller gets a storage error. Adoption or a later inventory can reconcile the helper to the retained title. A reconciliation reply clears a title intent only when the current file still calls for the confirmed title. The file store records an undo journal before changing saved files or appending audit evidence. After a failed append or interrupted gateway process, it restores the prior file contents and audit length before making the store available.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Applying: next input
    Applying --> Idle: commit succeeded, or the commit failed and the record is unchanged
```

An exit noted while inventory is the current input stays queued. The lane binds the row, then the exit marks it ended. A close writes that person's intent before the shell is killed. The audit at completion uses that initiator. An unknown outcome leaves the intent, and a later exit frame or an exited inventory row reads that intent inside `step` instead of substituting the helper. A rename while that close is unresolved is refused by `step`, and the close intent stays. An unsaved title is shown only after the helper accepts it, or when a running inventory reports a different title and no title intent is open. A refusal leaves the old title and a retry asks again. A resume clear, explicit forget, or retention disable can drop the saved command while the close stays pending. A running inventory retries that close. The gateway waits for a description when the inventory omits the session or binding fails. An acknowledgement for the retry or a complete inventory that confirms the session is gone settles the close. When the command was already removed, the audit records the close with the original initiator. A refused repeat close leaves an earlier unknown close pending. A title retry reads the durable intent again after acquiring the terminal gate. When an observed natural end fails to commit its audit, the gateway records pending cleanup if settings storage remains available. A write of a saved record reads the file inside that same step and does not put a record back after resume is off or the file is gone. Output past the session cap is dropped, and every view that lost output is marked for a redraw. Output saturation is a separate path and does not call `step`.

## Model coverage

One terminal. The model is the same table as `terminal::record::step`: open, adopt, inventory, rename and its acknowledgement, close and its acknowledgement, exit, thread end, resume clear, save, resume off and on, reconnect, restore failure, forget, and reconcile. It checks that an exit is not applied before the row is bound, that a person's close is audited as that person because the intent wrote the initiator before completion, that an exit does not replace that audit, that a title the helper still owes was audited as that person when the intent was written, that a close intent is not replaced by a title, that a close is discharged only by termination, that an unsaved title is shown only after the helper accepts it, that an accepted title is kept in a file created during its request, and that resume off leaves no file for a later save to recreate.

The model excludes file I/O, transport acknowledgements, more than one terminal, the helper process itself ([supervised terminal helper](terminal-helper.md)), and frame budgets. The helper tracks unacknowledged program clears in memory. On reconnect the gateway applies them before binding inventory rows. It acknowledges a clear only when the saved file is absent, leaving existing close intent and attribution intact. Safety only. No progress claim. The gateway tests of the lane are the execution evidence; this model is not.
