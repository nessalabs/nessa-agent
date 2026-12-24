# Terminals

A terminal is a chat you type commands into. It sits in the channel's session
list like any conversation, opens in the same panes, splits and tabs, and runs
a real shell on the machine the channel works on. Tracked in
[#1398](https://github.com/nessalabs/nessa-agent/issues/1398).

What the person sees:

- **⌘J** (and **New terminal** in the "+" menu) starts a terminal in the
  channel that is open, in that channel's folder and place.
- The pane is one real terminal: a full grid with scrollback. Keys go straight
  to the program, so vim, htop and a REPL work as they do in any terminal.
  There are no command blocks.
- The pane header is the same slim titlebar a chat has: a terminal icon, the
  title (the running command, or the shell's name), and the split, details,
  more and close icons. No path or place in the header or the session row.
- The **details** icon beside split opens a popover with the listening ports
  (each with Open), where it runs, its folder, its shell and when it started.
  A listening port lights a dot on the icon. Ports come from `nessa-ports`
  (Codex's work); the popover only shows what it reports.
- Plain ⌘C copies the selection and plays a short shimmer over the copied
  rows, with a "Copied" tag. Reduced motion shows a still highlight instead.

## Run blocks

A fenced block in an agent reply whose language is `bash`, `sh`, `shell`,
`zsh` or `console` gets a **Run** button beside Copy.

- **Run** starts a terminal session in the working folder of the
  conversation's agent, on the machine that agent runs on, and types the block
  into it. The output shows inline under the block. The block header shows a
  terminal icon (open it as a full terminal) and, while it runs, a stop icon
  (sends Control-C).
- The session is a real interactive PTY. It keeps running when the reply
  scrolls away; opening it with the terminal icon shows the same session in a
  pane, where the person can type into it.
- When it ends, the header shows the exit status and duration and offers
  **Run again**, which starts a new session.
- The output box keeps its running height until the pointer leaves the block,
  then stops at the last printed row. The stop icon sits before the terminal
  icon, so the terminal icon keeps its place when stop goes. A block's own
  buttons therefore stay under the pointer as its run ends. Another block's
  buttons can still move when this one's box shrinks.
- A `console` block runs only the lines that start with `$ `, without the
  prompt; other lines are output from the agent's example and are not run.

Only the person's click runs a block. Agents never press Run, never start a
terminal, and never read one. An agent sees terminal output only when the
person pastes it into the chat.

## Where it runs

A terminal has one place for its whole life, fixed when it starts:

| Started by | Machine | Folder |
| --- | --- | --- |
| ⌘J or "+" in a channel | the gateway's machine | the channel's folder on that machine ([channels](channels.md#where-an-agent-works)) |
| Run in a conversation | the gateway's machine | that agent's working folder |
| Run again | same as the block's first run | same |

A request never names a folder or a host. `terminals.open` names a
`projectId` (⌘J) or a `sessionId` plus the block's message and index
(Run), and the gateway resolves the place exactly as it does for an agent in
that channel or conversation. The shell is the account's login shell on that
machine, started as a login shell, with `TERM=xterm-256color`.

## Backend

[pty-runtime](https://github.com/nessalabs/pty-runtime) owns the PTY and the
terminal model on the machine that runs the shell. Sessions are started in
**projected** mode: pty-runtime feeds the program's output through Ghostty's
terminal model and sends laid-out rows ([program resume]: https://www.superlogical.com/rex/docs/build/program-resume
[client/PROTOCOL.md]: `ready`,
`frame` with `seq`, cursor and styled rows, `styles`, `modes`, `history`,
`exit`). The desktop and the phone paint those rows. Neither runs a terminal
emulator of its own, so both always show the same screen.

```mermaid
sequenceDiagram
    participant Pane as Desktop pane
    participant Gateway as Gateway (terminal_methods in nessa-gateway-desk)
    participant Cedar
    participant Helper as nessa-terminal-helper
    Pane->>Gateway: terminals.open {requestId, projectId | sessionId+command, cols, rows}
    Gateway->>Cedar: terminal.use
    Gateway->>Helper: open
    Helper->>Helper: spawn the shell and the one Ghostty model
    Gateway-->>Pane: {terminal} (and terminals.listChanged to every follower)
    Pane->>Gateway: terminals.attach {terminalId, viewId, cols, rows}
    Helper-->>Gateway: row frames
    Gateway-->>Pane: terminals.outputAdded: checkpoint frame (seq n), then live frames
    Pane->>Gateway: terminals.write {terminalId, bytes (base64, 32 KiB pieces)}
    Gateway->>Helper: input
    Helper-->>Gateway: frame (seq n+1)
    Gateway-->>Pane: frame (seq n+1)
    Pane->>Gateway: terminals.focus {terminalId, viewId, cols, rows}
    Gateway->>Helper: resize (only if this view owns the size and the fit differs)
```

- Every gateway (`nessa-server`, whether on this Mac, a remote Linux box, or a
  persistent Cloud VM) supervises one `nessa-terminal-helper` for its own
  machine. Shepherd keeps that process, so a restart or an upgrade of the
  server adopts it and the shells keep running
  (`docs/adr/done/1671-supervised-terminal-helper.md`). The helper builds
  pty-runtime on its main thread before it accepts a connection, and it is the
  only process that links libghostty-vt. Remote machines run their own
  `nessa-server` instead of tunneling PTYs over SSH or polling workspace-sdk
  (`docs/adr/todo/1417-gateways-everywhere.md`).
- The Ghostty model is built by `scripts/terminal/ghostty.sh`, which clones
  pty-runtime at the rev the gateway pins, builds the pinned libghostty-vt
  and prints `export PTY_RUNTIME_GHOSTTY_SOURCE=…`. The helper is a separate
  cargo invocation (`-p nessa-terminal-helper --features engine`) from the
  gateway (`--features nessa-server/terminals`). CI's eval jobs, desktop
  releases (`.github/workflows/release.yml`), and desktop runtime assembly
  (`scripts/desktop/prepare-runtime.mjs`) require `PTY_RUNTIME_GHOSTTY_SOURCE`
  on macOS and Linux, build and bundle `nessa-terminal-helper`, and record it
  in `manifest.json` (`scripts/desktop/runtime-layout.mjs`). Local dev starts
  (`just start` and `pnpm server:run`, via `scripts/dev-server.mjs`) detect
  the prepared Ghostty library automatically, build the helper and enable
  `nessa-server/terminals`, and print how to run `scripts/terminal/ghostty.sh`
  when Ghostty is not yet prepared. When a gateway starts without terminals
  enabled or without its helper, it logs the typed reason as
  a warning at startup and answers `unavailable`.
  `ghostty.sh --pin` prints only that rev. CI keys its `.vendor/pty-runtime`
  cache on it, because the build depends on the rev alone: a key that also
  hashed the gateway's Cargo.toml was thrown away by unrelated dependency
  edits, and every miss fetched Ghostty's Zig dependencies from their hosts
  again (a codeberg outage then failed the build).

Scrolling back asks the helper for that view's history rows. Selection
copies text from those rows, so a copy is exactly what is on screen.

## Several views of one terminal

One session can be drawn in several places at once: a pane, another pane split
beside it, the inline output under its Run block, and later the phone. The
program sees one terminal with one size, so:

- **One size owners.** The view the person last focused or typed into sets the
  size. If its fit differs from the terminal's size, the gateway resizes the
  terminal to that fit. Every other view scales the grid to its own box and
  never resizes. When the owner closes, the size is kept until another view
  takes focus, opens, or has its box change: an unowned terminal is taken by
  the next of those, so a pane laid out again (a new view for the same
  terminal) sizes it without a click. A view whose box holds the keyboard
  reports its fit as focus.
- **The cursor is the server's.** Cursor, colours and grid come from the
  frames. A view paints frames in `seq` order and drops any frame older than
  the one it shows. A view that opens gets a checkpoint of the current screen,
  then live frames.
- **Scroll is per view.** Scrolling back is a history read for that view only.
  Another view's typing, scrolling or resizing never moves it. A view at the
  bottom follows new output; a scrolled view stays where it is.

| State | Event | Next state | Effect |
| --- | --- | --- | --- |
| Unowned | View opens | Owned by it | checkpoint, then live frames to it; resize to its fit if different |
| Unowned | View focused, or its box changes | Owned by it | resize to its fit if different |
| Owned by A | B focused or typed into | Owned by B | resize to B's fit if different; all views rescale |
| Owned by A | A's box changes | Owned by A | resize to A's new fit |
| Owned by A | B's box changes | Owned by A | B rescales only |
| Owned by A | Output | Owned by A | one frame to every open view |
| Owned by A | B opens | Owned by A | checkpoint, then live frames to B |
| Owned by A | A closes | Unowned | size kept |
| any | Scroll in a view | same | history read for that view |
| any | Program exits | Exited | `exit` to every view; input refused |

The state page with the TLA+ model is
[Share a terminal between views](../state/services/desktop/workspace/share-a-terminal-between-views.md).

## As built (T1 to T5)

- Methods: `terminals.open`, `list`, `rename`, `attach`, `focus`, `fit`, `detach`,
  `input`, `history`, `close`; events `terminals.outputAdded` (`{terminalId,
  viewId, message}`, one pty-runtime protocol message as JSON) and
  `terminals.listChanged` (the whole list on each change). The gateway forgets a
  connection's views and its listing when the connection goes; the window
  lists and attaches every view again on the next one
  (`adapters/gateway/terminal-gateway.ts`).
- Each gateway runs terminals locally in `pty-runtime` for channels and
  conversations placed on its own machine (`Here`); non-local places are
  refused with `unavailable` because remote machines run their
  own `nessa-server` (ADR 1417).
- A Run starts `$SHELL -l -i -c <command>` in the conversation's folder. The
  block finds its runs again by their open request id (`run <message> <part>
  <fence> #<attempt>`, `model/run-block.ts`); more than 8 KiB is refused
  before it is sent.
- The pane kind on the wire is `"terminal"` with no id: an agent reading the
  window sees that a pane shows a terminal, never which one or what it holds.
- The live list is rebuilt from the helper when the server adopts it. A
  server restart does not end those shells and does not start their commands
  again. A program kept by OSC 7577 (below) is a command the helper starts
  again only after that session has actually ended.
- Audit is what `nessa_gateway_desk` logs (open, exit, close, refusals);
  input and output are never logged.

## Session lifecycle

| State | Means | Leaves by |
| --- | --- | --- |
| Starting | spawn requested | first frame (Running) or spawn error (Failed) |
| Running | shell alive, views may attach | program exits (Exited), person closes or stops it (Closing) |
| Closing | hang-up sent | process gone (Exited), or killed after 5 s |
| Exited | exit status kept for the row and the Run block | person removes the row |
| Failed | spawn refused (folder gone, shell failed to start) | Run again or ⌘J starts a new one |

Closing a pane does not end the session; it only detaches that view, like
closing a chat pane. The session row's close action, the stop icon, or the
shell exiting ends it. A server restart leaves the helper running. The next
server takes the same sessions back. The helper's death ends them.

## When the engine thread ends

The `terminal-{id}` thread is the only owner of that session's child.
Dropping a pty-runtime session does not kill the child, and `forget` refuses
a session that has not finished, so the thread's end has to kill and reap the
child and only then forget it. The child is cancelled before any wait on
the resume record, so a slow save cannot leave the shell running after the
row is gone. That finish runs from a drop guard on the thread, not from a
call after `drive` returns. [#1670](https://github.com/nessalabs/nessa-agent/issues/1670).

Invariants:

- Every exit of that thread finishes the session: a child that is still
  running is killed and reaped, and the runtime then forgets it. If the child
  has not finished after the 5 s wait, forget refuses and that is logged.
  Nothing retries, and the row is already gone.
- If the hub still lists the session, it drops the row. A program that exits
  on its own does not end the thread: the row stays, marked exited, until the
  person closes it.
- A panic tells each attached view the session ended (`exit`, no status)
  before the row goes, unless that view's queue is full. A full queue is not
  waited on. The pane already says the terminal was closed once the list
  loses it, and that is the guarantee.
- While the hub is frozen (the gateway is stopping), a thread ending does not
  forget a resume record. The person closing still does.

| Thread exit | Child | Runtime session | Hub row | Attached views |
| --- | --- | --- | --- | --- |
| Person closes | killed, then reaped | forgotten | already dropped | unchanged |
| Drive fails | killed, then reaped | forgotten | dropped | `error`, already sent |
| Drive panics | killed, then reaped | forgotten | dropped | `exit` with no status |
| Program exits | already reaped | kept until the thread ends | stays, marked exited | `exit` with the status |

`catch_unwind` around `drive` covers only a panic, and only if the cleanup
after it still runs. The drop guard runs for a panic and for every return,
which is the whole of the thread ending. Leaving a panicked session listed,
the way a program that exits stays listed, would show a row whose engine is
already gone.

## Programs that come back (OSC 7577)

A program in a terminal can ask to be started again after Nessa restarts, by
the [program resume] protocol (OSC 7577, revision 0.5). It is off until the
person turns it on in Settings › Terminal › Resume, and then only programs a
rule allows come back.

The gateway owns the saved command and its audit. The kept helper retries a
program's clear on gateway reconnect until the gateway confirms the saved file
is gone. Reconciliation runs before adoption reads the saved command. If the
program reports a new save while the clear is outstanding, the helper holds
that report in memory, retries the clear, and forwards the save after the
matching acknowledgement.

- **Token.** While resume is on, each new terminal's shell gets
  `OSC7577_TOKEN` (64 hex, one per terminal). Only that first process gets it;
  a report is signed `sha256(body ":" token)`. Root never gets one.
- **Report.** The VT scanner that reads OSC 7501 hands each `7577` body to a
  `ResumeTracker`. A report is used only when its mac, time (±60 s, newer per
  pid) and fields check out, and its pid is the same account's and descends
  from the terminal's shell. A descendant's report is ignored while an
  ancestor's record is alive. A bad report forgets the terminal's record.
- **Kept.** The gateway writes the accepted record to
  `<namespace>/terminals/saved/<id>.json` (0600) with the terminal's place and
  size. The owner exiting forgets it after a 2 s grace; closing the terminal
  forgets it; the gateway shutting down freezes the hub first so dying
  terminals keep theirs. Settings shows the newest 64 kept programs in
  chronological order and tells the person when older programs are hidden.
- **Rules.** `<namespace>/terminals/settings.json` holds `{enabled, rules}`.
  A rule names a program (`*`, a file name, or an absolute path), optionally a
  folder prefix and arguments the command must hold, and Allow or Never.
  A program comes back only when an Allow rule matches and no Never rule does.
- **Start.** At the next start the gateway reopens each allowed terminal with
  its id and title, through the person's login shell:
  `$SHELL -l -i -c '… /usr/bin/env -- "$@"; exec "$shell" -l'`, so the program
  runs after the startup files, each argument stays one argument, and the
  shell is there when it ends. A record is marked resumed before the start,
  so a program that fails is not started again unless it reports again. Only
  sh-family shells are used (fish is a follow-up).

```mermaid
sequenceDiagram
  participant P as Program
  participant E as Terminal engine
  participant H as TerminalHub
  participant S as Resume store
  P->>E: OSC 7577 report (signed with OSC7577_TOKEN)
  E->>E: ResumeTracker checks mac, time, pid
  E->>H: ResumeChange::Saved
  H->>S: write saved/<id>.json
  Note over H: gateway stops: freeze(), records kept
  H->>S: next start: read settings + saved
  H->>H: rules allow? mark resumed
  H->>E: reopen same id, $SHELL -c program
```

## Policy and audit

- `terminals.open` is a Cedar action on the channel (⌘J) or the conversation
  (Run): only a person principal who may use that channel or conversation can
  open one. Agent principals are refused, so no agent tool can start a
  terminal.
- An installed plugin the person allowed is let in on that person's terminals, never
  another's: Cedar `app_call.right` admits each method, and `app.terminal_*` where a
  new one opens. It reads through `terminals.getText`, which takes a view that never
  owns the size, asks for history and answers the lines as text
  ([plugin rights](../../design/features/gateway/plugin-rights.md), APPRIGHT-017).
- `terminals.write`, `terminals.focus`, `terminal.subscribe` and
  `terminals.close` are admitted only for the principal that opened the
  terminal (or the owner), and the first and last also for that person's plugins.
- Every open, close and exit is audited under `terminals/` with the place,
  folder, who started it and, for Run, the conversation and block. Input bytes
  and output are never written to the audit log or to conversation history.

## Slices

| Slice | What lands |
| --- | --- |
| T0 | Build pty-runtime's projected mode in CI and the host builds; fallback raw mode plus xterm.js |
| T1 | Gateway `terminals.*` methods for this Mac, Cedar action, audit, frame subscription |
| T2 | nessa_ui Terminal primitive that paints frames, selection and the copy shimmer |
| T3 | Desktop terminal pane kind, session rows, ⌘J, details popover; stress step `terminal` |
| T4 | Run blocks with inline output, terminal and stop icons; stress step `run` |
| T5 | ~~Cloud VMs and SSH hosts through workspace-sdk `Terminals`~~ (retired in #1421 / ADR 1417; remote hosts run their own `nessa-server`) |

[program resume]: https://www.superlogical.com/rex/docs/build/program-resume
[client/PROTOCOL.md]: https://github.com/nessalabs/pty-runtime/blob/main/client/PROTOCOL.md
