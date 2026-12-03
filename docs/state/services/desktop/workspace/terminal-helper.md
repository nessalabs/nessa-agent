---
id: desktop-terminal-helper
title: Supervised terminal helper
kind: statechart
status: proposed
sourceRevision: "1af04843dd212154d1cb7a3418bab35eb80772a8"
summary: One helper process owns the PTY pump and the Ghostty model. The gateway restarts that process without dying with it.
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

A terminal's shell and its Ghostty model run in one child of the gateway, not in `nessa-server`. The gateway still decides who may open a terminal, keeps the list, and decides which view owns the size. The child is the only place a Ghostty model is built, and the only place query replies are written back into the PTY.

The ordering table is [ADR 1671](../../../../adr/done/1671-supervised-terminal-helper.md#states). This page is the helper and one session. Frame cadence, Cedar, and which view owns the size stay in their own owners.

```mermaid
stateDiagram-v2
    [*] --> Down
    Down --> Starting: Gateway spawns the helper
    Starting --> Ready: Helper accepts the generation
    Ready --> Crashed: Process abort or lost socket
    Starting --> Crashed: Process exits before ready
    Crashed --> Restarting: Views told
    Restarting --> Starting: Unlink, then spawn the next generation
    Starting --> Stopping: Gateway shutdown
    Ready --> Stopping: Gateway shutdown
    Crashed --> Stopping: Gateway shutdown
    Restarting --> Stopping: Gateway shutdown
    Stopping --> Stopped: Helper process has exited
```

While the helper is ready, a session moves from absent to starting to running, and from running to ended when the program exits or a caught panic finishes that session only. A crash ends a starting or running session and tells its view. The shell stays with Guardian until Guardian sweeps it. The next helper does not wait for that sweep and does not adopt the shell.

## Model coverage

One helper and one session. The model allows Guardian to still own a shell after the helper has died, including while the next helper starts. It checks that the Ghostty model exists only while that helper process does, that a stopped gateway has no session shell and no model, that an owed shell is not the next session's shell, and that a view of an ended session has been told before the replacement helper is ready.

Not modelled: more than one session, the 16 ms and 48 KiB frame budgets, Cedar, the size owner, socket framing, and keeping the helper alive across a gateway restart. That survival is a later change. Safety only. No progress claim. The Linux tests of the helper are the execution evidence; this model is not.
