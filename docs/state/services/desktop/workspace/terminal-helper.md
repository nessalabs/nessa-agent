---
id: desktop-terminal-helper
title: Supervised terminal helper
kind: statechart
status: proposed
sourceRevision: "16cfe8adf6340de45296132fd43dd6abd8fd438a"
summary: One kept helper owns the PTY pump and the Ghostty model. A server restart adopts that process instead of ending its shells.
parent: desktop-workspace
sources:
  - docs/adr/done/1671-supervised-terminal-helper.md
  - docs/design/terminals.md
  - design/features/gateway/terminal-helper-life.md
  - crates/nessa-gateway-desk/src/terminal/supervise/lifecycle.rs
  - crates/nessa-gateway-desk/src/terminal/supervise/watch.rs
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
    Ready --> Detached: Server leaves
    Detached --> Starting: Next server connects to the same process
    Starting --> Ready: Replay clears and bind inventory
    Ready --> Crashed: Process abort or the process is gone
    Detached --> Crashed: Process abort while the server is away
    Starting --> Crashed: Process exits before ready, can't start or never gets ready
    Ready --> Crashed: Silent for thirty seconds, so the server ends it
    Crashed --> Restarting: Server is up and views are told
    Restarting --> Starting: New process, empty inventory
```

While the helper is ready or detached, a session moves from absent to starting to running, and from running to ended when the program exits or a caught panic finishes that session only. Leave and adopt do not change the session. On accept the helper sends `Ready`, then outstanding program clears, then a snapshot of each session's life, program status, current size, and current title, and only then later events. The gateway owns the saved command. A later save report waits in memory behind a clear until the gateway acknowledges that clear. This replay depends on the kept helper surviving until reconciliation. The server registers those rows before it treats the helper as ready. A session that does not fit in one frame is omitted on that snapshot and is not treated as absent. An acknowledged close releases the helper’s pump record. The PTY runtime owns cancellation and reaping after the pump hands it the session. A forget of a saved command, and a settings change, are gateway commits and do not ask the helper. A reported command while resume is off is not stored. Blocking helper calls run off the terminal lane. The gateway commits a saved-title change before asking the helper to apply it. An unsaved title follows the helper acknowledgement. A close during another thread's open waits until that open commits. A view or a cached size changes only after that frame is queued. A described session's program status is copied even when it is empty, the output destination exists before an attach can be taken, and a redraw request is kept until the helper can receive it. A pump whose thread has ended is absent from the next inventory, and a program that exited while its pump still serves the screen stays in it. A desktop runtime signs and validates the executables it staged, and the helper is on that list only when it was copied, without Node's entitlements. An outstanding clear survives pump removal and is replayed on the next connection, including when its session has no inventory row. A completed snapshot is registered once, by the inventory hook, before ready; the call that was waiting does not register that snapshot again, and a pump that ends in between stays off the list. A closing pump remains on the helper inventory until the pump ends. Its close acknowledgement goes to the socket that requested it. A forget of a saved command is the gateway file commit. The acknowledgement names that request. The record exists before the session thread can report an exit. A resize the pump takes is the size that snapshot carries. A crash while the server is connected ends a starting or running session and tells its view. A crash while the server is away ends the shell with Guardian and leaves no row. The next helper does not wait for that sweep and does not adopt the shell.

## A helper that hangs, can't start, or is being stopped

The gateway asks a connected helper every five seconds whether it still answers, and replaces one that says nothing for thirty seconds. Anything it sends counts as an answer, and time the gateway was asleep does not count. The gateway links only to the helper that Shepherd chose, so an older one that is being ended never gets its rows. A helper that can't start is tried again after a growing wait, with each reason in the log. Stopping is final: once the gateway stops its terminals, no step starts or connects a helper again. The rules and their tests are in [the feature file](../../../../../design/features/gateway/terminal-helper-life.md).

## Model coverage

One helper and one session. The model allows Guardian to still own a shell after the helper has died, including while the next helper starts. It checks that the Ghostty model exists only while that helper process does, that a detached helper still has the same shell and the same model, that leave and adopt do not clear a session the server has seen running, that an owed shell is not the next session's shell, and that a view of a session ended while the server was up has been told before the replacement helper is ready. It checks that a server that left holds no open link to the helper, even when a launch it did not see finishes after it left, since the helper serves one connection and the next server adopts only a helper whose last link is closed. A crash on a connected server leaves an ended row, and the next helper's `Ready` does not remove it. The steward is the only thread that opens links, so it closes whatever link is left when it ends. A frame read from a link the gateway has already replaced is dropped, so a check that drops the socket waits for the replay on the new link, not for the old link's answer. It also checks that adoption reconciles a pending clear, that a replay remains safe after a lost acknowledgement, and that a later save waits for the matching acknowledgement. It checks that a program forget removes only the saves before it: a save accepted once that forget's clear was acknowledged stays until the program forgets again, including when a clear from a link the gateway already replaced arrives late (`AckedSaveStays`, issue 1808).

Not modelled: how silence is measured (the model has its outcome, `Crash` on a connected server) and the waits between failed starts, more than one session, the 16 ms and 48 KiB frame budgets, Cedar, the size owner, socket framing, a second server that finds the kept name busy, and OSC 7577 skipping an id the inventory already has. Safety only. No progress claim. The native disconnect regression in `crates/nessa-gateway-desk/tests/terminal_helper.rs` exercises a signed OSC clear through the PTY, adoption of the same shell, and a cold start without that helper.

## Regression evidence

On `207e0587290a8f4d3ca2fd6a12ed8f5209fcb1d3`, the native disconnect regression
adopted the running shell and relaunched one cleared command on a cold restart.
With clear replay, the same regression adopts that shell, commits one
program-attributed forget, and launches zero saved commands after the old helper
stops. It runs as a non-root user so the real shell receives an OSC 7577 token.
The helper unit regression also covers a clear queued on a failing link,
same-link retry on a later save, stale and duplicate acknowledgements, and a
clear whose pump has ended. The gateway regression uses the file store to
withhold the acknowledgement and fence restoration when writing the audit
fails. Replay after repair commits the forget once.
`a_save_after_an_acknowledged_program_forget_stays` acknowledges a clear,
accepts a later save, and shows that the same clear from the replaced link
leaves that save while a newer clear on the current link removes it. With the
gateway's current-link check removed, the save is deleted and the test fails.
The current-link check runs when a clear is applied, so a clear held during a
restore is checked again when it runs:
`a_clear_held_during_restore_is_dropped_once_its_link_is_replaced` failed
before that and passes now.
