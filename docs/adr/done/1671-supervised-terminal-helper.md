# 1671. The terminal engine runs in one supervised helper

## Purpose

A native abort inside Ghostty currently kills `nessa-server`, and with it every
chat, agent, and the vault. The PTY pump and the one Ghostty model per session
move into a child process the gateway supervises, so that abort restarts only
the terminals. The gateway keeps admission, the list, who owns the size, and
the row frames clients already paint. [#1417](../todo/1417-gateways-everywhere.md) can
later keep that child across a server restart. This record does not do that.

- **Date:** 2026-12-03
- **Status:** accepted
- **Issue:** https://github.com/nessalabs/nessa-agent/issues/1671

## Context

The engine in `crates/nessa-gateway/src/terminal/` runs one `terminal-{id}`
thread per session inside the server. Each thread owns a pty-runtime session
and one Ghostty model. Floods and a Rust panic stay on that thread.
`libghostty-vt` is linked into the server, and an abort in the model takes the
process with it. Dropping a pty-runtime `Session` does not kill its child
([#1670](https://github.com/nessalabs/nessa-agent/issues/1670)); `finish()`
does, and a panic that skips `finish()` leaves the shell running.

pty-runtime already forks two Guardian processes per session. They supervise
the shell's process group. They do not host the Ghostty model. The model the
gateway builds with `GhosttyTerminalFactory` is the one that answers DSR and
the other queries by writing back into the PTY. A second model that also wrote
those replies would corrupt the program.

The server is one per machine. This change is a crash boundary, not a way to
run more terminals.

## Decision

One helper process per gateway. The serving process never constructs a
pty-runtime `Runtime` and never builds a Ghostty terminal. The helper does
both, on its main thread, before it starts an async runtime. The helper is a
separate binary, `nessa-terminal-helper`, and it is the only binary that
links `libghostty-vt`. The server build does not. Packaging builds that binary
in its own cargo invocation and places it beside `nessa`. One cargo command
that builds both unifies features and would link the archive into `nessa`.
The server build fails if the rustc link line for `nessa` mentions
`libghostty-vt`. That check is on the link line, before `[profile.release]`
strips names. A missing helper is `terminal_unavailable`, the same answer as
a build without terminals.

The gateway speaks to the helper over one Unix stream socket at
`<namespace>/terminals/helper.sock`, mode 0600. The path has to fit in
`sockaddr_un` (100 bytes, under both the Linux and macOS limits). A longer
path does not start the helper. Frames are a 4-byte big-endian length and a
JSON body, at most 64 KiB. Each body carries the helper generation. The
gateway drops a body from any other generation.

The helper is tied to the server process, and the tie is armed before the
helper checks its parent, on the main thread, before any session exists.
Linux blocks `SIGTERM` in every thread, calls `PR_SET_PDEATHSIG` from the
main thread, then checks `getppid` against the pid the gateway passed. The
main thread `sigwait`s for `SIGTERM` and is the thread that stays alive for
the life of the helper. macOS registers `kqueue` `NOTE_EXIT` on that parent
and then exits immediately if the parent is already gone. `NOTE_EXIT` is a
kevent, not a signal. Either wait shuts the runtime down from that thread.
`Runtime::shutdown` is not called from an async-signal handler. A later
change can omit the tie and connect again to the same socket. This record
always sets the tie, and the helper accepts one connection. The next helper
unlinks the socket path immediately before `bind`. A failed bind is a crash,
not a second listener.

Cedar, the list, and the size owner stay in the hub. The hub sends `Resize`
when the size owner's fit is applied, including a later change of that same
owner's box. The helper applies `Resize` and does not decide who owns the
size. Clients still receive `terminal.output` row frames. Raw PTY bytes do
not cross the gateway.

The OSC 7501 scanner and the one Ghostty model sit on the same helper
session thread, which is where they sit today. The scanner alone writes the
7501 probe reply, and only that Ghostty model writes DSR and the other
terminal replies, both into the PTY before anything else is written. The
gateway receives program-status and resume events. It does not write PTY
bytes.

The drive loop keeps its 16 ms cadence and its 48 KiB frame split. One
writer thread owns the socket and never writes a second length prefix until
the current body is fully written. Each view has at most one unsent batch.
A newer tick leaves that batch in place and sends a full frame on the next
turn; it does not block the pump. Each piece is its own IPC body, and the
piece is embedded as raw JSON, so a 48 KiB frame is not escaped a second
time and stays under the 64 KiB body. The gateway reads without waiting on
a view queue and `try_send`s as it does today. A failed `try_send` of a live
frame sends `saturated` for that view. The pump does not wait for it. When
the helper dies, the hub list is the ended state: that watch is delivered
ahead of the frame queue, and the `Error` and `Exit` frames are `try_send`s
that do not stall the steward. A command write that does not finish in 2
seconds marks the helper dead and the steward kills it. `Open`, `Close`,
and `Shutdown` are not dropped when the live-command queue is full. An open
that gets no answer is closed. The helper reads commands in order, so that
close is applied after the spawn it belongs to. A spawn the helper refused
is not closed, and does not suppress a later open of the same id.

A panic in one session's drive is caught. The catch tells the hub the
session ended and sends `Error` and `Exit`, then `finish()` cancels that
shell ([#1670](https://github.com/nessalabs/nessa-agent/issues/1670)). A drop
guard runs `finish()` if the notify itself unwinds. The helper stays up.
`panic = abort`, or a native abort, skips both and kills the helper. That is
the crash path below, not the guard.

Guardian is the only killer of a shell. The gateway does not record a
process id in order to signal it, and it does not `waitpid` a shell. A
reported id can be reused as soon as Guardian reaps it, so a later
`SIGKILL` from the gateway would hit a different process. `spawn` returns
only after Guardian is linked, including when the open message has not
reached the gateway yet. The gateway marks the session ended and pushes
`Error` and `Exit`. The new helper does not adopt the old shell. A shell
Guardian has not finished sweeping is still Guardian's.

The first crash restarts immediately. A helper that dies again before it is
ready backs off, and opens fail `Unavailable` until one is ready. Shutdown
sends `Shutdown`, waits the existing 5 s close grace, then signals the
helper process only. It does not signal shells. The follow-up that keeps
terminals across a server restart omits this tie and this kill, and rebuilds
the hub's list from the helper. It does not have a pid list to delete.

## States

The helper and a session move on their own. A shell the helper has lost is
Guardian's until Guardian sweeps it. The next helper does not adopt it.

| Helper | Meaning | Leaves when |
| --- | --- | --- |
| Starting | Process spawned, socket not ready | `Ready`, or the process exits (Crashed) |
| Ready | Serving this generation | Process exit or a broken socket (Crashed), or gateway `Shutdown` (Stopping) |
| Crashed | Process is gone. Its sessions are ended. A shell Guardian has not swept is still owed to that Guardian | Views are told (Restarting). The owed shell does not block the next helper |
| Restarting | Backoff, then one new process. The socket path is unlinked before `bind` | The new process is Starting. The previous generation's messages are ignored. A failed bind is Crashed |
| Stopping | `Shutdown` sent. The helper process may still be alive | The helper has exited (Stopped), or the 5 s grace fired and the helper process was signalled |
| Stopped | Gateway shutdown. No restart | The helper process is gone. An unswept shell is still Guardian's, not the gateway's |

| Session | Meaning | Leaves when |
| --- | --- | --- |
| Starting | Open sent. The shell may already exist. Guardian is already linked | `Opened` (Running), start failure (ended), or helper death (ended) |
| Running | One Ghostty model and the 7501 scanner, both in the helper | The program exits, the person closes it, a caught panic finishes it, or the helper dies |
| Ended | Row shows an end. Views were sent `Error` and `Exit` | The person opens a new terminal, which is a new session. The old shell is not adopted |

| Row | State | Event | Next | What is true after |
| --- | --- | --- | --- | --- |
| H1 | Starting | `Ready` | Ready | Opens are admitted to this generation |
| H2 | Ready | Open | Session Starting | The model and the 7501 scanner are created only in the helper |
| H3 | Session Starting | `Opened` | Running | The gateway does not keep the process id to signal it. Only this thread writes query replies |
| H4 | Running | Input, resize, history, a second view | Running | `Resize` is sent for the size owner's fit, including a later box change. Frames stay row frames, 16 ms / 48 KiB |
| H5 | Running | View queue cannot take the batch, or the socket would block | Running | That view's unsent batch is replaced by a full redraw. `saturated` is sent only when `try_send` fails. The pump does not block. Other views still move |
| H6 | Running | Program exits | Ended | Views get `Exit`. Guardian reaps the shell. Resume record dropped unless the gateway is freezing |
| H7 | Running | Caught panic in `drive` | Ended | Hub is told, views get `Error` and `Exit`, then `finish()` runs. Helper stays Ready |
| H8 | Ready, session Running | Helper `SIGKILL` or abort | Crashed, session Ended | Views get `Error` and `Exit`. Gateway process stays up. Guardian sweeps. The gateway signals no shell |
| H9 | Crashed, views told | Restart | Restarting, then Starting | Unlink, then bind. New generation. Old frames ignored. Old shells are not adopted |
| H10 | Ready | Helper dies again before `Ready` | Crashed, backoff | Opens are `Unavailable` until a later `Ready` |
| H11 | Starting, open message in flight | Helper dies | Ended | Guardian was linked before `spawn` returned. The gateway has no id, and it does not need one |
| H12 | Any live helper | Gateway shutdown | Stopping, then Stopped | `Shutdown`, then the 5 s grace, then the helper process only is signalled |
| H13 | Stopped, or a new server process | Connect to a leftover socket | Refused by this record | The tie has killed the helper. Surviving a server restart is not implemented |
| H14 | Running | One encoded frame exceeds 64 KiB | Ended | That session fails with the screen-failure path. The writer is not wedged |

## Invariants

| Guarantee | Enforcer |
| --- | --- |
| The serving process does not construct a runtime or a Ghostty terminal. | `Runtime::new` and `GhosttyTerminalFactory` exist only in the helper crate. The server link line must not mention `libghostty-vt`. |
| One helper process per gateway, one generation accepted. | The supervisor kills the previous helper before it spawns the next. Bodies with another generation are dropped. The socket is unlinked only after that exit, immediately before `bind`. |
| The 7501 scanner and one Ghostty model per session are the only PTY writers of query replies, and both are in the helper. | They share the session thread. The gateway's socket writes are input, resize, and close. |
| A full view or a full socket does not stall the pump or another view. | One writer thread. One unsent batch per view, replaced by a full redraw. `saturated` does not block the pump. |
| Helper death ends its sessions and tells views. Shells stay Guardian's. | Supervisor calls the hub's ended path and pushes `Error` and `Exit`. It has no shell pid to signal. |
| A caught panic finishes that session in the hub and cancels its shell. An abort is the crash row, not the guard. | Catch notifies, then `finish()`. The drop guard covers an unwind of the notify. `panic = abort` kills the helper. [#1670](https://github.com/nessalabs/nessa-agent/issues/1670). |
| Gateway shutdown does not leave the helper running, and does not signal shells. | Parent-death tie armed before the parent check, plus `Shutdown`, the grace, and a signal to the helper process only. |

The state model is
[the terminal helper](../../state/services/desktop/workspace/terminal-helper.md).
It checks one helper and one session. It does not check the frame budget,
Cedar, or the size owner; those stay where they are and already have their
own checks.

## Alternatives considered

- **Keep the in-process threads.** A Rust panic is already confined to one
  session. A Ghostty abort is not. The threads stay the right shape for a
  panic and the wrong shape for a native abort, which is the failure this
  issue exists for.
- **One helper per session.** A native abort would then take one terminal
  instead of all of them. It costs a process, a runtime, and a Ghostty link
  per terminal, on top of the two Guardian processes pty-runtime already
  starts for that session. The server is one per machine, and the goal is to
  keep the server up, not to keep the other terminals up through a library
  abort. One shared helper is the smaller machine.
- **One shared helper.** This is the decision. The cost is that one native
  abort ends every terminal on that gateway together. They come back only as
  new sessions, on the replacement helper.
- **Reuse pty-runtime's Guardian helpers as the crash boundary.** Guardian
  supervises the shell's process group. It does not load Ghostty. The model
  would still run in `nessa-server`, and an abort there would still kill the
  server. Guardian stays the shell's supervisor inside the helper.

## Consequences

A Ghostty abort drops every terminal on that gateway at once. The server
stays up, and a new terminal can be opened once the replacement helper is
ready. Keystrokes cross a socket; the 16 ms frame cadence still dominates
output. The hop is measured against an in-process channel in the helper's
tests.

The socket path, the generation, and the fact that the helper already owns
the runtime are what a follow-up needs in order to keep terminals across a
server restart. The gateway keeps no shell pid to signal, so that follow-up
deletes the parent-death tie and the shutdown kill of the helper, and
rebuilds the list from the helper. It does not have to move the PTY again.

macOS has no `PR_SET_PDEATHSIG`. The parent watch is `kqueue`, and it is not
executed by the Linux tests. The socket path limit is the same shape on both.
pty-runtime still has no qualified macOS x86_64 or Linux arm64 run of its own.

Builds that enable terminals must produce `nessa-terminal-helper` in a
separate cargo invocation. One invocation that builds the server and the
helper together unifies features and links Ghostty into `nessa`. The link
line of `nessa` is what refuses that, not a symbol table read after strip.

## Review brief

Review the decision, the state table, and
`docs/state/tla/services/desktop/workspace/TerminalHelper.tla` against
`origin/main`. No engine code has moved. Intended behavior is the table
above. Scope is this boundary only: do not review the existing size-owner
rules except where a helper message would create a second owner. Try to
falsify one helper, one model, no unowned shell, views told on helper death,
and a gateway that does not die with the helper.
