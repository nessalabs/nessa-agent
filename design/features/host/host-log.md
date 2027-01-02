# The host's log

## User intent

Issue 3523. When something in Nessa or Nessa Panel stops working, the log has to
say why. The audit of Nessa's threads found that a panic in either app, dozens of
warnings and every error of the panel's page reached nobody, and that lines could
be lost when the two apps shared one file.

## Requirements

- **HOSTLOG-001**: A panic in Nessa or Nessa Panel is one `nessa.crash` line in `host.log` that names the app, the thread and the place in the code. The panic's words are kept only when they are written in the program, because words put together while running can hold what the person was working on.
  Every other line names the app that wrote it too, because both write one file.
  Check: `cargo test -p nessa-app hostlog_001`.
- **HOSTLOG-002**: Every window Nessa or Nessa Panel opens writes the errors its page did not handle to `host.log`, under its own name and without their words (DEVRUN-009). No page may draw itself another way.
  Check: `cargo test -p nessa-app hostlog_002`; ESLint refuses `react-dom/client` in a window's `main.tsx`.
- **HOSTLOG-003**: `host.log` loses no line because another app or a second launch rolls it over. A writer follows the file by its name, so a line never lands in a file that was moved away or deleted, and apps that start at once take turns, so a full log is rolled once. The log before the last one is still dropped at each roll.
  Check: `cargo test -p nessa-app hostlog_003`.
- **HOSTLOG-004**: The host writes its warnings to the log and never to an output nobody reads.
  Check: `cargo clippy -p nessa-app` denies `print_stderr` and `print_stdout` outside tests.

## Who owns what

| Fact                                       | Owner                                                                          | Others                                                  |
| ------------------------------------------ | ------------------------------------------------------------------------------ | ------------------------------------------------------- |
| Where a line goes, and when the file rolls | `src-tauri/src/host_log.rs`, one roll at a time by the lock on `host.log.lock` | both apps install it; nobody else opens the file        |
| Which windows may report                   | `name_of` in `src-tauri/src/diagnostics.rs`                                    | the test reads the windows from the Tauri configuration |
| What of an error may be told               | `src/diagnostics/window-failures.ts`                                           | every window's `main.tsx`                               |

## When something fails

| While                                          | What happens                                |
| ---------------------------------------------- | ------------------------------------------- |
| The log was moved or deleted between two lines | The next line opens the name again          |
| The name cannot be opened                      | The line goes to the file already open      |
| A panic happens before the log is open         | The line waits with the other startup lines |
| The process is killed or crashes outside Rust  | No line of its own. macOS keeps its report  |

## Left out

`nessa-app-host`, the process of an installed app, still writes to its own
stderr, which Nessa does not read.
