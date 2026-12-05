---
id: desktop-terminal-helper
title: Supervised terminal helper
kind: statechart
status: proposed
sourceRevision: "8f478483de97fdb180d58569ecc877827d195064"
summary: One kept helper owns the PTY pump and the Ghostty model. A server restart adopts that process instead of ending its shells.
parent: desktop-workspace
sources:
  - docs/adr/done/1671-supervised-terminal-helper.md
  - docs/design/terminals.md
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/TerminalHelper.tla
  config: tla/services/desktop/workspace/TerminalHelper.cfg
---

# Supervised terminal helper

A terminal's shell and its Ghostty model run in one helper process, not in `nessa-server`. Shepherd keeps that process, so a server exit leaves it running and the next server adopts it. The gateway still decides who may open a terminal, keeps the list, and decides which view owns the size. The helper is the only place a Ghostty model is built, and the only place query replies are written back into the PTY.

The ordering table is [ADR 1671](../../../../adr/done/1671-supervised-terminal-helper.md#states). This page is the helper and one session. Frame cadence, Cedar, and which view owns the size stay in their own owners.

```mermaid
stateDiagram-v2
    [*] --> Down
    Down --> Starting: Server is up and no helper is alive
    Starting --> Ready: Helper accepts the generation
    Ready --> Detached: Server leaves
    Detached --> Ready: Next server adopts the same process
    Ready --> Crashed: Process abort or the process is gone
    Detached --> Crashed: Process abort while the server is away
    Starting --> Crashed: Process exits before ready
    Crashed --> Restarting: Server is up and views are told
    Restarting --> Starting: New process, empty inventory
```

While the helper is ready or detached, a session moves from absent to starting to running, and from running to ended when the program exits or a caught panic finishes that session only. Leave and adopt do not change the session. On accept the helper sends `Ready`, then a snapshot of each session's life, program status, resume command, current size, and current title, and only then later events. The server registers those rows before it treats the helper as ready. A session that does not fit in one frame is omitted on that snapshot and is not treated as absent. A close, a forget, or a rename succeeds only after the helper record shows it, including every program forgotten because resume was turned off. A save while retention is off does not become the record a later snapshot restores. Two settings updates share one lock from the read of the enabled bit through the helper tell and the store, including an update that leaves resume on, so Settings cannot stay on after the helper was told to stop. A view or a cached size changes only after that frame is queued. A described session's program status is copied even when it is empty, the output destination exists before an attach can be taken, and a redraw request is kept until the helper can receive it. A pump whose thread has ended is absent from the next inventory, and a program that exited while its pump still serves the screen stays in it. A desktop runtime signs and validates the executables it staged, and the helper is on that list only when it was copied, without Node's entitlements. A resume notification, including the resume state in a snapshot, is queued in the order of the record's transitions, before that records lock is released. A completed snapshot is registered once, by the inventory hook, before ready; the call that was waiting does not register that snapshot again, and a pump that ends in between stays off the list. A rename acknowledgement completes the request it names and carries the title the helper recorded. The token is taken in the same step that queues the request, so a later request has the higher token, and that is the order the helper applies. An older acknowledgement does not replace a newer title. A close and a forget use the same rule. The record exists before the session thread can report an exit. A resize the pump takes is the size that snapshot carries. This sentence records the handshake in ADR 1671. It is not a review of this page against source since `8f478483de97fdb180d58569ecc877827d195064`, so `sourceRevision` stays. A crash while the server is connected ends a starting or running session and tells its view. A crash while the server is away ends the shell with Guardian and leaves no row. The next helper does not wait for that sweep and does not adopt the shell.

## Model coverage

One helper and one session. The model allows Guardian to still own a shell after the helper has died, including while the next helper starts. It checks that the Ghostty model exists only while that helper process does, that a detached helper still has the same shell and the same model, that leave and adopt do not clear a session the server has seen running, that an owed shell is not the next session's shell, and that a view of a session ended while the server was up has been told before the replacement helper is ready.

Not modelled: more than one session, the 16 ms and 48 KiB frame budgets, Cedar, the size owner, socket framing, a second server that finds the kept name busy, and OSC 7577 skipping an id the inventory already has. Safety only. No progress claim. The Linux tests of the helper are the execution evidence; this model is not.
