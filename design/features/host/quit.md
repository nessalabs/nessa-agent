# Quitting Nessa

## User intent

Issue 3523, finding 30 of the thread audit: quitting could take about 12 seconds
when a remote computer did not answer, because three waits ran one after another.

## Requirements

- **HOSTQUIT-001**: When Nessa quits, ending the SSH connections, taking the review notices back and stopping the agents (when the person asked for that) happen side by side and share one limit of six seconds. A step that is not done by then, or that breaks, is named in the log and does not hold the quit. SSH processes that do not end when asked are ended by force inside the same limit.
  Check: `cargo test -p nessa-app hostquit_001`, with processes that ignore the ask.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| How long quitting may take, and what it waits for | `QUIT_WITHIN` and `last_steps` in `src-tauri/src/lib.rs` | each step is given the moment it has to be done |
| Running the steps side by side | `src-tauri/src/leaving.rs` | a restart that does not go through macOS uses it for the notices first |
