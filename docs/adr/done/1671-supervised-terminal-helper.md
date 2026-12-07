# 1671. The terminal engine runs in one kept helper

## Purpose

A native abort inside Ghostty must not kill `nessa-server`. The PTY pump and
the one Ghostty model per session run in `nessa-terminal-helper`, one process
per gateway. That process is a Shepherd kept process, so it also outlives
`nessa-server`: a restart or an upgrade of the server reconnects to the same
helper, and the shells already running in it keep running. This is the
follow-up named in
[#1417](../todo/1417-gateways-everywhere.md): detach PTY ownership into
Shepherd so terminals survive `nessa-server` restarts and upgrades on any
gateway.

- **Date:** 2026-12-03
- **Status:** accepted
- **Issue:** https://github.com/nessalabs/nessa-agent/issues/1671

## Context

The engine used to run one `terminal-{id}` thread per session inside the
server. `libghostty-vt` was linked into the server, and an abort in the model
took every chat, agent, and the vault with it. Dropping a pty-runtime
`Session` does not kill its child
([#1670](https://github.com/nessalabs/nessa-agent/issues/1670)); `finish()`
does. A panic that skips `finish()` leaves the shell running.

pty-runtime forks two Guardian processes per session. They supervise the
shell's process group. They do not host the Ghostty model. The model the
helper builds is the one that answers DSR and the other queries by writing
back into the PTY. A second model that also wrote those replies would
corrupt the program.

Shepherd (`shepherd::ServiceSupervisor`, kept processes) already keeps a
named program running after the process that started it exits, and the next
process adopts it when the recorded spec still matches. The tunnel runs
`cloudflared` that way. Shepherd is a library in the server process. It is
not a daemon of its own. The thing that survives is the helper.

The server is one per machine. This change is a crash boundary and a
lifetime boundary. It is not a way to run more terminals.

## Decision

One helper process per gateway. The serving process never constructs a
pty-runtime `Runtime` and never builds a Ghostty terminal. The helper does
both, on its main thread, before it starts any session thread. The helper
binary, `nessa-terminal-helper`, is the only image that links
`libghostty-vt`. The server build does not. Packaging builds that binary in
its own cargo invocation and places it beside `nessa`. One cargo command
that builds both unifies features and would link the archive into `nessa`.
The file beside `nessa` is the one the final image runs. A stage that
builds the helper and a later stage that copies only `nessa` leaves the
server looking beside itself and finding nothing, and terminals stay
unavailable. The headless image copies both into `/usr/local/bin`. The
desktop and host runtime assembler copies the helper when that build
enables terminals. The executables that copy actually staged are one
list. Platform signing and the runtime's own validation both use that
list. The helper is on it only when it was copied. It is not signed with
Node's JIT entitlements. A runtime that does not enable terminals does not
install the helper. A missing helper is `terminal_unavailable`.

The server composition starts one Shepherd service named `terminal-helper`,
with `ServiceOptions::kept`, records under `<namespace>/terminals/kept`,
owner label `nessa-gateway`. Shepherd starts it in its own session. The
gateway does not spawn it with `Command`, and it does not record shell pids.
Server shutdown stops supervising with `ServiceStop::Leave`: the record
stays, the helper stays, and its shells stay. A server crash drops the
flock with the process, which also leaves the helper running. The next
server calls `adopt`. The same fingerprint and a live pid take that process
back and do not spawn. A different fingerprint is Shepherd's existing rule:
it ends the recorded process and starts a new one, which ends the
terminals. The launch spec is therefore stable across a restart and an
in-place upgrade:

| Part | Value | Why it does not change |
| --- | --- | --- |
| Program | One path, the same one every start: the helper beside `nessa`, unless `NESSA_TERMINAL_HELPER` is set, in which case that path is the only one | The fingerprint hashes the path string, not the file bytes. Replacing the file at that path keeps the running image. Switching between the sibling path and `NESSA_TERMINAL_HELPER` is a different program |
| Arguments | `--socket` and `<namespace>/terminals/helper.sock` only | No parent pid, no generation, no build id |
| Environment | Cleared | The server's environment is not the spec. A shell is still a login shell and inherits that cleared environment; its profile supplies `PATH`, and `TERM` is set on the command, as it is today |
| Directory | The namespace's terminals directory | Stable for the machine |
| Graceful signal | Shepherd's default, `SIGTERM`. The gateway does not set one | The fingerprint hashes it. Setting one, or changing it, is a different program |
| Revision | None | A build id here would end the terminals on every upgrade |

The helper's stdout and stderr append to `<namespace>/terminals/helper.log`.
The log path is not part of the fingerprint.

While this server holds the kept record, a second server does not start a
second helper. `adopt` waits out a brief hold and then returns busy. The
service treats that as a failed start and retries with its backoff. It does
not spawn. Opens fail `Unavailable` until a start is holding the record.
One name, one process.

The helper listens on `<namespace>/terminals/helper.sock`, mode 0600. The
path has to fit in `sockaddr_un` (100 bytes). A longer path does not start
the helper. The helper binds, and it unlinks that path immediately before
`bind`, only inside the process that is starting fresh. `Service::launch`
does not unlink. The gateway only connects. It does not unlink a socket a
live helper holds. Frames are a 4-byte
big-endian length and a JSON body, at most 64 KiB. The helper chooses one
generation when it starts and sends it in `Ready`. The generation is not in
the launch spec. The gateway accepts that generation for the connection and
drops any other. After the connection drops, the helper accepts one new
connection. A second connection while one is open is closed. The peer uid
has to be the helper's user.

Cedar, the list, and the size owner stay in the hub. Rebuilding the list
from a helper the server just adopted is the server recovering its own
rows. It is not a person opening a terminal, and it does not send `Open`.
A person's open still goes through Cedar. The hub sends `Resize` when the
size owner's fit is applied, including a later change of that same owner's
box. After an adopt, no view is attached, so nobody owns the size until a
view attaches. The helper applies `Resize` and does not decide who owns
the size. Clients still receive `terminal.output` row frames. Raw PTY
bytes do not cross the gateway.

The helper's session record is the log. It holds the start spec, whether
the program is running or has exited and its program status. The helper tracks
unacknowledged program clears independently of these pump records. The gateway
owns the durable resume command and its audit.

On accept the helper queues `Ready`, outstanding clears, then snapshot pages
before publishing the outbox. Later events follow those pages. The gateway
applies replayed clears on the lane even for ids absent from inventory. On the
last page the lane reconciles existing rows and binds missing rows before
signalling readiness. `resume_saved` runs only after that.
It may open only an id the snapshot does not contain. An id the snapshot
lists as exited is not started. An id the helper still has but could not
fit in one frame is listed as omitted on the completing page. That page is
not an empty inventory, the id is not absent, and `resume_saved` does not
start it. `Open` for an id the helper still has is refused: nothing is
spawned, and the existing session is not finished.

Each described row carries the owner (organization and principal), the
list fields the hub shows, the size, the title, life, program status, and
the resume command. The size is the one the pump was last given, and the
title is the one the record holds now. A command the helper has not been
told about is not a forget, so
a server that already kept one leaves it. A forget with no server
connected is its own value and clears that command when the row is
registered. The gateway does not spawn to rebuild that list. A frame that
does not fit the 64 KiB budget ends that session. It does not wedge the
writer and it does not look like a session that was never there. Input the
person pastes is split until each piece fits. Those pieces are one
delivery: every piece is queued in order, or, when the paste fits in the
data queue, none of them is queued and the call fails. A later piece is
not sent after an earlier one was dropped. A full queue waits for room,
bounded by the same open wait, unless that wait would stall a
current-thread runtime worker, in which case the paste is rejected. A
wait that ends without room fails the call. A closed writer is a failure.
Attach, detach, resize, and history are the same delivery: the call
fails unless the frame is queued, and the hub's view and the cached size
change only after that. The output destination is registered before an
`Attach` can be taken by the writer, and it is removed if that frame is
not queued. The supervisor lock is not held while waiting for room. They
stay on the data queue, behind input already queued. A frame the view
cannot take asks the helper to redraw. That request goes on the control
queue, which is not bounded by input. If the writer is gone, the request
stays until a writer can take it. Views belong to the server.
After the inventory is complete the server sends `Attach` again for every
view it still holds. A disconnect drops that view even when the detach
frame cannot be queued, so a replaced socket does not attach a window
that has already gone.

A close writes the person's intent in the gateway store before the helper
is asked to end the shell. The server drops its row when that end is
confirmed, or when a completed snapshot neither describes the id nor
lists it as omitted. A close the helper refuses leaves the row and clears
the intent. An unknown outcome leaves the intent, and the next inventory
retries the kill without writing a different person. A forget, and turning
resume off or on, are commits in the gateway store alone. The helper is
not told, and it keeps no saved command to recreate. A failed commit
leaves the files and the settings as they were. The session record is
inserted before the session thread can report, and storing the pump
afterwards does not mark the session running again.

A resize and a rename are changes to that same record. The helper writes
`spec.size` in the step that gives the pump the new fit, and only when a
pump can take it. A fit the pump cannot take leaves the recorded size.
The helper writes `spec.identity.title` before it reports the rename. The
server changes the row, and the saved resume file, only after that report.
A rename the record did not take leaves both. A close, a forget, and
a rename of one terminal run one after another. The helper is asked
inside that transaction, so the order it sees is the commit order.
The gate for that terminal stays only while a transaction or a waiter
holds it.
The acknowledgement still carries the token taken as the message is
queued, which names that waiter and no other. The row's title changes
to the title that acknowledgement carries, and the saved file changes
in the same commit. A snapshot copies the size and the title only when
that terminal's transaction is not in progress. It also copies program
status. A described session whose status is empty had that status
cleared. Reconciling the row copies the empty value. Nothing is queued
on the socket to replay a resize or a rename the record already holds.

Helper-facing changes are transactions. A transaction reads the current
mirror, decides, asks the helper, and commits the mirror only if the
helper accepts. The next transaction on that scope does not start until
this one commits or rolls back.

| Fact | Scope | Commit |
| --- | --- | --- |
| Resume settings and a saved command | Gateway store | One commit writes the settings, the files, and the audit, with the person on the intent. There is no helper tell. A failed commit writes none of them. |
| Inventory rows | Gateway adoption | One adoption at a time. It does not wait on the helper, so the reader can register rows before ready. A second adoption does not bind an id the first one inserted. |
| Title | Terminal | The caller waits for `Renamed` off the lane. The row and the saved file change only to the title that answer carries. A failed file commit restores the previous title. |
| Size, attach, detach | Terminal | The view and the cached size change only after the frame is queued. A refused enqueue leaves them. |
| Close, forget | Terminal, then the gateway store | The close intent, with that person, is committed before the shell is killed. The file is removed when the shell is gone, with that same person. A refused close clears the intent and leaves the file. An unknown outcome leaves the intent, and the next inventory retries the kill. A forget or a disable is only the gateway commit. |

On every reconnect the lane applies the replayed clears, binds inventory rows, then applies the later live frames. An intent that is still open retries its helper effect from that inventory. There is no second copy to reconcile.

### One store

The gateway store is the only saved-command store, the same place main keeps those files. The helper runs shells and reports facts: inventory, output, title, exit, and the command a shell reported. The helper retains a program clear until the gateway acknowledges durable absence. A later save waits in memory behind the clear and retries its token on the connected link. The matching acknowledgement releases the save.

A save is one commit in the gateway store. The commit writes the record and the audit, or it writes neither. A failed commit leaves no file, and there is nothing on the helper for a later reconnect to recreate. Turning resume off is the same kind of commit: the settings, the removed files, and the person's audit land together. There is no helper tell, so that commit cannot come back unknown.

### Write-ahead intent

Every person or system action commits one intent in that same store transaction, before any helper effect. The intent holds the initiator and the target. When the store change completes in that commit, as a settings change does, the audit is in it too. When the helper effect comes first, as a close does, the audit is written at completion from that same initiator. The helper effect is idempotent. A reconnect retries it from the intent. Completion does not change the initiator.

| Action | What the commit writes | Helper effect, after the commit | How it completes |
| --- | --- | --- | --- |
| Close | The person's intent, done false. The file stays until the shell is gone. | Kill the shell. The caller waits off the lane, because the acknowledgement is itself an input. | The file is removed with that same person. The initiator is not rewritten. |
| Close, outcome unknown | The same intent, still done false. The file stays. The row stays. | The next inventory sends the kill again and does not wait. | The later end removes the file with the person on the intent. |
| Close, refused | The intent is cleared. The file stays. | None. | No audit. |
| Forget, or resume turned off or on | The settings or the file change, the audit, and the intent, done true, with that person. | None. | There is no later writer who could substitute another initiator. |
| Shell reports a command, resume on | The file and the audit, or neither. | None. The helper did not store the command. | A failed commit leaves the row without a saved command. |
| Shell reports a command, resume off | Nothing. | None. | The report is ignored. |
| Rename | The target title, that person's audit, and a title intent. Refused while a close intent is open: that intent stays, and nothing is written. | Tell the helper the committed title. The caller waits off the lane. | The intent is cleared when the helper holds that title. |
| Rename, no saved commit | Nothing. The row keeps the title it has. | Tell the helper the requested title. The caller waits off the lane. | The row shows that title only after the helper accepts it. A refusal leaves the old title, and a retry asks again. |
| Rename, outcome unknown | The same intent. The committed title stays. | None further. | The next inventory tells the helper the committed title. |
| Rename, the commit fails | Nothing. The previous title stays. | None. | No audit, and the helper is not told. |

### A dumb reader

The helper reader forwards every raw frame, untouched and in arrival order, into the enqueue. It does not look a session up, choose a destination, or drop a frame. The enqueue keeps that order. Output for one session is capped; further output is dropped, and each view that lost output is marked for a redraw until those bytes drain. A lifecycle or control frame is never dropped. Each frame carries the link epoch it arrived on, and the lane checks that epoch when it applies the frame. The lane applies inventory, and the bind it defers, before the next frame. An exit that arrived after the inventory therefore sees the row. Waiting for the helper to become ready, or for an open, a close, or a rename to be acknowledged, is not an input. Those waits run on the caller or on the restore thread. No lock is held across a wait on the lane.

### Resume and intent states

| State | Event | Next | What is true after |
| --- | --- | --- | --- |
| Resume on, no file | The shell reports a command and the commit succeeds | File present | The audit names the program. The helper holds no copy. |
| Resume on, no file | That commit fails | No file | The row's saved command is cleared in the same input. Disable cannot discover a copy the helper does not have. |
| Resume off | The shell reports a command | Resume off | The gateway stores nothing. The helper stored nothing. |
| File present | The person closes, and the shell ends | No file, no row | The intent was written with that person before the kill. The audit uses that person. |
| File present | The person closes, and the outcome is unknown | Intent still names that person | The next inventory retries the kill. A reconnect does not relaunch the command and does not write a different initiator. |
| File present | The person closes, and the helper refuses | File present, no intent | No audit. |
| Resume on, files present | The person turns resume off | Settings off, files gone | One commit. The audits name that person. A reconnect has nothing to reconcile with a helper. |
| Inventory arriving, then an exit | The lane | The row is bound, then the exit is applied | The reader did not drop the exit for lack of a row. |
| File present, close intent open | The person renames | Close intent unchanged. The rename is refused | The close is not replaced by a title. Reconnect still retries the kill. A later exit keeps that person. |
| No saved title commit | The person renames, and the helper refuses | The row keeps its title | The helper was asked. A retry of that title asks again. |
| No saved title commit | The person renames, and the helper accepts | The row shows the accepted title | The title changed from that acceptance. |
| File present, close intent open | The shell reports a resume clear | File gone. Close intent unchanged | A resume clear is not termination. The next running inventory retries the kill. A later exit keeps that person. |
| File present | The person renames, and the helper accepts | File holds the new title, no title intent | The intent and the audit were written before the helper was told. |
| File present | The person renames, and the outcome is unknown | File holds the new title, title intent still open | The next inventory tells the helper the committed title. Nothing is renamed back. |
| File present | The person renames, and the commit fails | File holds the previous title | The helper was not told. |
| No row, file present | This server adopts the helper's session | The row's saved record is the file | A later rename writes that file. A title the helper does not hold is an open intent. |
| Resume on, file present, row absent | Restoration opens the program | The open's result is a lane job | The resume lock was not held while the open waited. Callbacks during the open wait until that job. |

One terminal has one intent. A close is terminal.

| From | To | Result |
| --- | --- | --- |
| none | Title | Allowed. The rename commits the title and the title intent. |
| none | Forget | Allowed. The close commits the person's intent before the kill. |
| Title | Forget | Allowed. A close replaces an unresolved title. |
| Forget | any other intent | Refused. The close stays until that close completes or is refused. |

### Recovery ordering

| Evidence | Gateway action |
| --- | --- |
| Resume is disabled or a person forgets the saved command while a close is pending | Remove the saved command and audit its removal. Keep the close and its original initiator. |
| A complete inventory omits the description of a known session, or the gateway cannot bind a listed session | Keep the intent for the next inventory. |
| A complete inventory confirms a pending close has no session, or reports the session exited | Settle the close with its original initiator regardless of the saved-command generation. When the saved command was already absent, audit the close itself. |
| Resume is disabled while the gateway is adopting a helper session | Serialize the saved-command read and live-row publication with the settings commit. |
| An explicit rename waits while a save or inventory lands | The terminal gate covers planning through acknowledgement. The lane applies the acknowledgement to the current file and lifecycle intent under the resume lock. |
| An accepted rename cannot commit its title and audit | Report the storage error. A subsequent inventory that differs from the retained title schedules the same reconciliation as adoption. |
| A title retry acquires the terminal gate after another operation | Read the current intent and file under the resume lock. Send the title only if the record still owes it. |
| A save reports a new command | Build the candidate from the report. Publish the command to the live row after the file and audit commit. |
| Writing or syncing the audit fails | Restore the prior audit length and the replaced files before releasing the store's write lock. Surface rollback errors together with the original error. |
| The gateway stops before the transaction finishes | The file store restores the journal's prior file contents and audit length before serving the reopened store. |
| A second explicit close joins an unresolved close and that attempt is refused | Keep the first attempt's intent. The refusal is evidence about the second attempt. |
| Termination is observed and the audit commit fails | Keep the file and separately record the observed cleanup as a pending forget when the store can still write settings. Recovery retries the original cleanup and keeps its attribution. |
| A program clears resume while the gateway is disconnected, or the clear or its reply is lost | Keep the clear in the helper until the gateway acknowledges the saved file is absent. Replay before the inventory, even when the pump has ended or the row is omitted. The gateway fences unresolved clears from cold restoration. |
| A program saves again after a clear | Hold the latest report in helper memory until the matching clear acknowledgement. A newer clear supersedes the previous clear and drops its queued save. The gateway remains the durable owner. |
| The helper link fails with a retry outstanding | The new link may retry from its own inventory. Replies from the old link cannot settle the new link's retry. |
| A close reaches a helper pump that still owns a session | Keep the record in inventory while the pump applies the close. Acknowledge on the original socket after the pump releases its ownership. |
| The helper acknowledges an inventory-triggered close retry | Match the close token on the current link and settle the terminal through the same lifecycle callback as thread end. |

The store syncs the undo journal before changing the resume files and syncs any audit append before removing the journal. That removal commits the transaction. Rollback can be repeated if it is interrupted. This covers gateway process interruption. The adapter does not sync directory metadata for sudden power loss. If the store cannot roll back at startup, resume storage stays unavailable to that gateway instance. After storage is repaired, restarting the gateway reloads the durable settings and pending intents while the kept helper continues running its shells.

### One record step

The rows above are one function, `terminal::record::step`. It takes the record and one event and returns the next record and the effects. It does no I/O, takes no lock, and reads no clock. The effects are: write the pending intent, delete the saved file, write the saved file, write an audit (fact, cause, initiator), ask the helper to rename or to close, show a title, drop the saved command from the live row, and retry a close. `TerminalHub::apply_record` is the only writer. It takes the resume lock, reads the record, calls `step`, persists the intent, the audit, and the file in one transaction, drops the lock, then shows the title, drops the saved memory, or queues the close retry. A helper ask is returned to the caller and is not run under that lock, and it is not a lane job. No other code assigns the live title, constructs a pending intent, or saves or removes a saved file. `show_title` runs only for a `ShowTitle` effect. A settings commit that changes no file and no intent is the settings write itself.

A close is terminal. Title may become Forget. Forget is not replaced except by termination or a matching refusal. Termination is an exited frame, an exited inventory row, a running row the inventory dropped, the thread ending, or a close success. An unknown close or an unknown rename leaves the intent. A resume clear may drop the file and does not clear a person's close. An unsaved title changes when the helper accepts it, or when a running inventory reports a different title and no title intent is open. A saved title is committed, audited as that person, and shown in the same step that asks the helper.

| Event | When | Next | Effects |
| --- | --- | --- | --- |
| Open | No row | Row titled, running | Show that title |
| Open | A row exists | Unchanged | None |
| Adopt | File retained, its title is not the helper's, nothing pending | Title intent at the file's generation | Write that intent. No audit |
| Adopt | Otherwise | Unchanged | None |
| Inventory, running | No title intent, the helper's title differs, and the file title is not the live title | Live title is the helper's | Show it |
| Inventory, running | The row agrees with the retained file and the helper title differs | Recorded title stays | Use the same title reconciliation as adoption |
| Inventory, running | Otherwise | Unchanged | None |
| Inventory, exited | See termination | Row ended | The termination effects |
| Inventory dropped a running row | See termination | No row | The termination effects |
| Rename | The live title is already that title | Unchanged | None |
| Rename | No row | Unchanged | None |
| Rename | A close is pending | Unchanged. The caller is told the terminal is closing | None |
| Rename | No file, or resume is not retaining | Unchanged title | Ask the helper |
| Rename | The file title is already that title | Live title is the file title | Show it |
| Rename | A saved title is changing | File and live title updated, title intent at the same generation | Save the file, write the intent, audit Title as that person, show the title, ask the helper |
| Rename rejected or unknown | Any | Unchanged | An existing title intent remains available for recovery |
| Person's rename accepted | A close is pending or the row is gone | Unchanged | The lifecycle owns the row |
| Person's rename accepted | A title intent is pending | Clear only a matching current file title and intent | Keep the original audit |
| Person's rename accepted | A retained file appeared while the request waited, and its title differs | The current file and row have the accepted title | Update the file title and audit the change together using the original person's identity |
| Person's rename accepted | No retained file | Live title is the accepted title | Show the title without recreating the file |
| Title reconciliation accepted | The current file title and pending title still match | No title intent | Clear the intent. Keep the original audit |
| Close | A close is already pending | That same close, including its initiator | Ask the helper. Do not rewrite the initiator |
| Close | Otherwise | Forget at the file generation, or 0, as that person | Write the intent, ask the helper. No audit yet |
| Close ack, refused | The pending close is that same person | No intent. The file stays | Clear the intent. No audit |
| Close ack, refused | Otherwise | Unchanged | None |
| Close ack, unknown | Any | Unchanged | None |
| Close ack, ok | See termination | | The termination effects |
| Exited frame | See termination | Row ended | The termination effects |
| Thread ended | See termination | No row | The termination effects |
| Termination | Frozen, and the pending close is not a person's | Unchanged | None |
| Termination | No file and no pending | Unchanged | None |
| Termination | No file, pending is not a person's close | No intent | Clear the intent, drop the saved memory. No audit |
| Termination | No file, pending is a person's close | No intent | Clear the intent, audit Close as that person, drop the saved memory |
| Termination | A file exists | No file, no intent | Remove the file, audit Forget as that person or as the helper, drop the saved memory |
| Resume clear | Frozen | Unchanged | None |
| Resume clear | Pending close is a person's | File gone if it was present. That close stays | Remove the file, audit Forget as the program. Do not clear the intent |
| Resume clear | Any other close is pending | Unchanged | None |
| Resume clear | No file | Unchanged | None |
| Resume clear | Otherwise | No file, no intent | Remove the file, clear the intent, audit Forget as the program, drop the saved memory |
| Save report | Frozen, resume is not storing, or no running row | Unchanged | None |
| Save report | Otherwise | File at the next generation. A close stays, including its generation. A title intent takes the new generation | Save the file, write that intent, audit Saved as the program |
| Resume off | Any record this store or the live rows still name | Not storing, not retaining, no file, any pending close retained | Remove a file that existed and audit Forget as the given cause. Drop saved memory when a row exists. One commit for every such id, with the settings |
| Resume on | Any | Storing and retaining | None from this step. The settings commit does not write a file |
| Reconnect | A person's close is pending | Unchanged | Do not launch |
| Reconnect | Not bringing it back, or not retaining, or no file | No file, no intent | Remove the file, clear the intent, audit Forget as reconnect |
| Reconnect | Otherwise | File at generation 0, resumed | Save the file, keep a close or move a title intent to that generation, audit Saved as resumed, launch |
| Restore failed | A person's close is pending | File gone if it was present. That close stays | Remove the file, audit Forget as reconnect |
| Restore failed | Otherwise | No file, no intent | Remove the file, clear the intent, audit Forget as reconnect |
| Forget saved | The person drops a kept program | No file, any pending close retained | Remove the file at its generation, audit Forget as that person, drop the saved memory |
| Reconcile | Row running, a close is pending | Unchanged | Retry the close. Do not wait |
| Reconcile | A close is pending and complete inventory confirms the row ended or is gone | No file, no intent | Apply the termination effects |
| Reconcile | A title intent matches the file generation | Unchanged | Ask the helper to rename |
| Reconcile | A title intent does not match, or there is no file | No title intent | Clear it |
| Reconcile | A save intent, and the file generation has moved past it | No save intent | Clear it |
| Reconcile | A save intent, retained, and the row remembers the command | File at the owed generation | Save the file |
| Reconcile | Otherwise | Unchanged | None |

### Invariants of this record

| Invariant | What it rules out |
| --- | --- |
| Saved commands and their audit live in the gateway store. The helper retains unacknowledged program clears and holds a later save behind its clear token. | Losing a clear on disconnect, replaying it over a newer save, or recreating a save the gateway rejected. |
| The initiator is on the intent in the commit that records the action, before the helper effect, and completion does not change it. | Reconstructing the person from the phase, from a pending entry written after the outcome, or from a reconnect that substitutes the gateway. |
| The reader forwards every frame in arrival order and does not look a destination up. | An exit dropped because the row was not bound yet. A frame the reader routed or discarded. |
| The lane does not wait for a helper reply, and no lock is held across a wait on the lane. | An open, a close, a rename, or a restoration that holds the lane, or holds the resume lock, while the acknowledgement or the callback that needs that lane sits behind it. |
| A frame is applied on the link it arrived on. | A frame from the socket that dropped, applied because the lane read the replacement's epoch. |
| Output queued for one session is bounded. Lifecycle and control frames are not dropped. | A noisy session growing the lane queue without a bound, or a dropped exit, ready, or close. |
| Adopting a retained session loads its saved record from the gateway store. | A later rename that skips the file and the audit because the row remembered no record. |
| A close intent is terminal. None may become a title or a close, a title may become a close, and a close is not replaced by any other intent. | A rename after an unknown close that stores a title intent, so reconnect stops retrying the kill and the exit is audited as the gateway. |
| A pending close is discharged only by termination: an exit frame, an exited inventory row, a running row the inventory dropped, a thread end, a close success, or an explicit refusal. An unsaved title is shown only after the helper accepts it. | A resume clear that drops the close, so the next inventory does not retry the kill. A refused live rename that leaves the rejected title, so a retry returns before the helper. |
| One commit writes the settings, the files, and the audit, or it writes none of them. | A disable that deleted the files and then lost the person's audit. A failed save that left a discoverable command. |

### Alternatives, and why they lose

| Alternative | Why it loses |
| --- | --- |
| Two stores, one on the helper and one in the gateway | Every save, forget, disable, and reconnect is a two-phase update across a process boundary that can return unknown. That is the revision, forget-ack, pending-forget, and reconcile class of findings. |
| Reconstruct the initiator after the fact | The person is whatever the phase, the pending entry, or the reconnect writes later. That is every attribution finding. |
| A reader that looks a session up and routes before it enqueues | The lane is not the only entry. An exit is dropped before the inventory binds the row. |
| Move the saved-command store onto the helper | The gateway would still need the files, and the process boundary would remain. This pull request does not do that. |
| Cut saved-command retention out of this pull request and leave it as main has it | Main already stores saved commands only in the gateway, in one file commit, with no helper protocol. This pull request keeps that, and adds the intent so a close's person is durable. The helper only forwards the shell's report. |
| One more buffer for each message that arrives before its row | Each buffer remembers one finding. The lane already orders the inventory and the frames that follow it. |

### Findings this design closes

A finding is impossible under the store (A), the intent (B), or the reader (C), or it remains and a named test covers it.

| Comment | Where | Disposition |
| --- | --- | --- |
| 4780143424 | supervise.rs | Covered by `thirty_two_kib_of_input_is_split_into_frames_that_fit`. Input frames stay a transport limit. |
| 4780143429 | helper_run.rs | Covered by `nine_large_sessions_are_paged_and_the_last_page_completes_the_list`. |
| 4780143434 | supervise.rs | Covered by `a_dropped_socket_reattaches_the_open_view`. |
| 4780853901 | hub.rs | Impossible under C. The exit is a later input, after the inventory binds the row. |
| 4780853909 | helper_run.rs | Impossible under A. The helper keeps no saved-command notification to deliver while detached. |
| 4782306236 | supervise.rs | Impossible under B for the person, and the kill is retried from the intent. Covered by `an_unanswered_close_keeps_that_person_and_is_retried`. |
| 4782306247 | hub.rs | Impossible under A. There is no helper copy of an explicit forget to preserve against inventory. |
| 4782306258 | helper_run.rs | Covered by `an_exit_before_the_pump_is_stored_stays_exited`. |
| 4783601917 | Dockerfile | Covered by the image copy of the helper beside the server. The helper is still installed. |
| 4783601930 | helper_run.rs | Covered by `a_rename_writes_the_title_the_next_snapshot_carries` for the title, and the snapshot copies the size the pump recorded. |
| 4783601941 | hub.rs | Covered by the gateway title commit. The helper no longer holds a second title to restore. |
| 4784640675 | supervise.rs | Covered by the input-queue rejection tests. A full data queue still rejects or waits off the lane. |
| 4784640692 | hub.rs | Impossible under A. A bulk forget removes gateway files in one commit. There is no helper record left over. |
| 4785096778 | supervise.rs | Covered by the view-control tests. The destination is registered before attach, and a refused enqueue removes it. |
| 4785096794 | helper_run.rs | Impossible under A. A report while resume is off is ignored by the gateway, and the helper does not store it. |
| 4785918630 | supervise.rs | Covered by the attach tests. The output destination is registered before `Attach`. |
| 4785918643 | supervise.rs | Covered by the redraw tests. A saturated view still asks for a full frame on the control queue. |
| 4785918660 | hub.rs | The inventory fact clears program status. There is no second resume store to reconcile it against. |
| 4786475763 | prepare-runtime.mjs | Covered by the desktop prepare list. The helper is signed only when it was copied. |
| 4786475790 | helper_run.rs | Covered by `a_pump_that_ends_is_absent_from_the_next_inventory`. |
| 4787086523 | helper_run.rs | Impossible under A. There is no helper save to serialize against a record transition. |
| 4787645087 | hub.rs | Covered by the single adoption of a completed inventory. A second pass does not bind an id twice. |
| 4788395971 | supervise.rs | Covered by the close and rename tests. The acknowledgement token matches the waiter. |
| 4789320923 | supervise.rs | Covered by the rename token tests. The token is taken before the frame is pushed. |
| 4809585764 | resume.rs | One settings commit, on the caller, under the resume lock. There is no helper tell to interleave. |
| 4812088776 | resume.rs | Impossible under A. A failed settings commit rolls the gateway store back. There is no helper `Forgotten` to undo. |
| 4812088809 | supervise.rs | Covered by the disconnect tests. A view whose detach cannot be queued is dropped. |
| 4812309001 | resume.rs | Impossible under A. There is no pending forget racing a helper revision. |
| 4812492647 | hub.rs | Impossible under B. The close writes that person before the shell is killed. Covered by `a_close_records_the_person_before_the_shell_is_killed`. |
| 4812575228 | supervise.rs | Impossible under A. There is no forget acknowledgement that could be mistaken for a program report. |
| 4812575232 | hub.rs | Covered by the terminal transaction tests. A second caller waits until the open commits. |
| 4812689681 | supervise.rs | Impossible under C. The reader does not call the hub while it holds the supervisor lock. |
| 4812756026 | hub.rs | Impossible under B. The person's intent is already written when the pump ends. |
| 4812756033 | resume.rs | Impossible under A. A newer save is a new gateway file. There is no pending forget of a helper revision to protect it from. |
| 4812841364 | supervise.rs | Impossible under A. There is no late forget acknowledgement. |
| 4812841368 | helper_run.rs | Impossible under A. The helper does not mint a saved-record identity. |
| 4812841370 | helper_run.rs | Covered by `a_queued_view_does_not_keep_the_outbox`. |
| 4812918903 | resume.rs | The title is the gateway's. There is no helper title to read inside a second transaction. |
| 4812962116 | supervise.rs | Covered by the replacement-socket epoch. A frame from the previous socket is not accepted. |
| 4813084243 | resume.rs | Impossible under A. A failed save leaves no file and nothing on the helper. Covered by `a_failed_save_leaves_no_file_and_nothing_on_the_helper`. |
| 4813084248 | hub.rs | Impossible under A. There is no helper title debt to resolve. |
| 4813166914 | resume.rs | Impossible under B. One commit writes each file's forget audit with that person. Covered by `a_disable_records_the_person_in_the_same_commit_as_the_files`. |
| 4813166918 | supervise.rs | Impossible under A. There is no `Retain` whose timeout could be unknown. |
| 4813214833 | hub.rs | Impossible under A. There is no persisted helper revision to reconcile against a replacement session. |
| 4813258978 | hub.rs | Impossible under B. The unknown close keeps the person on the intent until it completes. |
| 4813258984 | resume.rs | Impossible under A. An explicit forget removes the gateway file. There is no helper revision to acknowledge. Issue 1808 does not remain. |
| 4813321024 | kept_helper.rs | Covered by the helper launch environment. The shell account is still initialized there. |
| 4813321032 | local_auth.rs | The saved records are the gateway store. Restore reads that store. There is no helper copy to revalidate. |
| 4814359630 | resume.rs | Restore holds the terminal gate through the launch, so a forget or a disable waits. The restore commits before it launches. |
| 4814440790 | resume.rs | Impossible under A. A program forget removes the gateway file. There is no replacement-session revision. |
| 4814482427 | resume.rs | Impossible under A. The enabled bit is the commit. There is no startup suppression flag. |
| 4815117505 | resume.rs | Impossible under C. Inventory and the frames after it are one ordered lane. |
| 4815117506 | resume.rs | Impossible under A. Disable removes gateway files. The helper has no current revision to forget. |
| 4815117508 | hub.rs | Impossible under B. An unknown close does not replace the person already on the intent. |
| 4815634447 | resume.rs | Impossible under B. The settings commit records the person. A reconnect does not write a second initiator. |
| 4815634455 | supervise.rs | Impossible under C. The reader does not choose a destination, so an exit is not dropped before bind. Covered by `an_exit_after_inventory_is_applied_in_order`. |
| 4815634457 | resume.rs | Impossible under A. A failed save leaves no file and nothing on the helper, so disable cannot miss a copy. |
| 4816350521 | hub.rs | Impossible under the lane rule and under B. The helper round trip runs on the caller or `terminal-rename`, and an unknown answer leaves the title intent. There is no compensating rename. Covered by `a_lane_job_cannot_wait_for_the_helper` and `an_unknown_rename_keeps_the_title_intent_until_inventory`. |
| 4816350519 | hub.rs | Impossible under B. The title is committed before the helper is told, so a failed commit does not tell the helper and does not rename it back. Covered by `a_rename_whose_file_commit_fails_does_not_touch_the_helper`. |
| 4816336675 | resume.rs | Impossible under the lane rule. The resume lock is dropped before the restoration open, and a callback during that open is applied as a later lane job. Covered by `restoring_does_not_hold_the_resume_lock_across_open`. |
| 4817559438 | supervise.rs | Impossible once a frame carries its arrival epoch. Covered by `a_frame_is_applied_on_the_link_it_arrived_on`. |
| 4817559441 | hub.rs | The enqueue caps output bytes per session and does not drop a lifecycle frame. Covered by `queued_output_is_capped_and_lifecycle_frames_are_kept`. |
| 4816336678 | hub.rs | Impossible under A. Adopting a retained session loads the saved record from the gateway store. Covered by `an_adopted_session_keeps_its_saved_record`. |

The record is a session the pump can still serve. When the pump thread
leaves `drive`, the record is removed before `ThreadEnded` is sent, and
it is removed even when that send has no reader. The next inventory does
not describe the id, so adopt does not bind it again. A program exit is
not that. `drive` records the exit and keeps looping, and the pump still
serves the retained screen, so the record stays and the next inventory
still describes it.

The server applies one completed snapshot once. The reader enqueues that
snapshot and keeps reading. The lane binds those rows and publishes ready
before it reads the next input, so a later exit is handled after the row
exists. The call that was waiting for ready does not
read that snapshot again. `wait_ready` is the answer that call needs
before `resume_saved`. A pump that ends in the gap is already off the
list; reading the cache would `bind` the id a second time, and the row
would count as open with no pump behind it. The cache stays for a
later snapshot. `ThreadEnded` drops the id from it before the hub drops
the row, so a later adoption cannot `bind` a pump that has ended.
`bind` does not register an id a completed inventory no longer
contains. A later snapshot is a new hook call, and it reconciles. An
engine that never calls the hook is applied by that waiting call, once.

The gateway store decides whether a report writes a file. The helper holds
the records lock from a program status, exit, pump end, or resume report through
its enqueue or clear tracking. The helper also holds that lock when publishing a
snapshot and its outstanding clears. A socket write runs outside that lock.

An inventory row whose program has already exited is the program-exit row.
The gateway is not freezing, so it drops that id's OSC 7577 record and does
not start the program. A later helper death then finds nothing to start
again. A running row is skipped by `resume_saved` and is not started beside
the shell the helper still has. An id in neither place is a session that
ended without an inventory exit, and the existing resume rules may start
that program.

Server shutdown still freezes the resume store so a shutdown is not the
person ending a program. It does not end the helper's sessions. The server
closes its socket first. The helper goes back to `accept`. Only then does
the server `Leave` the kept record. A connection the helper refuses because
one is already open is not ready yet: `ready` returns nothing and Shepherd
polls again until `Ready` or the process is gone. It is not a readiness
error, so Shepherd does not terminate the process it just adopted.
`ready_within` stays Shepherd's 30 s default, which covers an old server
that has not closed yet. The poll expiring, or a readiness error, still
ends that process; that is a helper that never accepts, which is the crash
path.

Attaching a view asks the helper for a full frame from the model that has
been feeding that PTY the whole time. That model is the one that was
already running.

The OSC 7501 scanner and the one Ghostty model sit on the same helper
session thread. The scanner alone writes the 7501 probe reply, and only
that Ghostty model writes DSR and the other terminal replies, both into
the PTY before anything else is written. The gateway receives
program-status and resume events. It does not write PTY bytes. Adoption
does not build a second model and does not move the model into the gateway.

The drive loop keeps its 16 ms cadence and its 48 KiB frame split. One
writer thread owns the socket and never writes a second length prefix until
the current body is fully written. Each view has at most one unsent batch.
A newer tick leaves that batch in place and sends a full frame on the next
turn; it does not block the pump. Each piece is its own IPC body, embedded
as JSON, so a 48 KiB frame is not escaped a second time and stays under the
64 KiB body. The gateway reads without waiting on a view queue and
`try_send`s. A failed `try_send` of a live frame sends `saturated` for that
view. The pump does not wait for it. When the socket is gone, the session
thread still reads the PTY and feeds that same model, and it drops the
frame instead of blocking. A program blocked on a full PTY proceeds. The
helper does not spool frames to disk while the gateway is away. A command
write that does not finish in 2 seconds, on a connection the helper is
supposed to be reading, marks the helper dead and the process is signalled.
That is the crash path. `Open`, `Close`, and a shutdown of one session are
not dropped when the live-command queue is full. An open that gets no
answer is closed only while this server stays connected and gives up on
that open. A server exit does not send that close, answered or not. The
shell stays in the helper and is in the next inventory. The helper reads
commands in order, so a close this server did send is applied after the
spawn it belongs to. A spawn the helper refused is not closed, and does
not suppress a later open of the same id. `Open` of an id the helper
already has is refused without finishing that session.

A panic in one session's drive is caught. The catch tells the hub the
session ended and sends `Error` and `Exit`, then `finish()` cancels that
shell ([#1670](https://github.com/nessalabs/nessa-agent/issues/1670)). A
drop guard runs `finish()` if the notify itself unwinds. The helper stays
up. `panic = abort`, or a native abort, skips both and kills the helper.
That is the crash path below.

Guardian is the only killer of a shell. The gateway does not record a
process id in order to signal it, and it does not `waitpid` a shell.
`spawn` returns only after Guardian is linked, including when the open
message has not reached the gateway yet. Helper death marks the session
ended and pushes `Error` and `Exit` when a gateway is connected to see
them. The hub list is that ended state: the list watch is delivered ahead
of the frame queue, and those frames are `try_send`s. Shepherd then starts
a new helper. The new helper's inventory is empty. It does not adopt the
old shell. A shell Guardian has not finished sweeping is still Guardian's.

The first crash while the server is up waits Shepherd's first restart
delay, one second, then starts a new helper. A helper that
dies again before it is ready backs off, and opens fail `Unavailable` until
one is ready. If the helper dies while the server is away, nothing is
supervising until the next server. Guardian still sweeps, because the
helper's death is what releases it. The next server finds no live process,
drops the stale record, and starts a new helper. No view was connected, and
the list starts empty.

Server shutdown does not send a shutdown that exits the helper, and it does
not signal the helper. Under systemd's default `KillMode=control-group`,
restarting the server's unit can still end the helper with the unit, the
same limit the tunnel's kept `cloudflared` has. A server that exits on its
own does not.

## States

The helper, the server process, and a session move on their own. A shell
the helper has lost is Guardian's until Guardian sweeps it. The next helper
does not adopt it. A server exit is not that loss.

| Helper | Meaning | Leaves when |
| --- | --- | --- |
| Starting | This server spawned it, or is waiting for `Ready` on a process it just spawned. Socket not ready | `Ready`, or the process exits (Crashed) |
| Ready | This server is connected to this generation | The server leaves (Detached), or the process exits or the socket breaks because the process is gone (Crashed) |
| Detached | The server is gone. The same process is still reading every PTY into the same model | The next server connects and takes the inventory (Ready), or the process exits (Crashed) |
| Crashed | The process is gone. A connected server has ended its sessions and told their views. A shell Guardian has not swept is still owed to that Guardian | The server is up and the views are told (Restarting). The owed shell does not block the next helper. A server that was away starts a new helper later and shows no row |
| Restarting | This server is in backoff, then one new process. The helper unlinks the socket before `bind` | The new process is Starting. The previous generation's messages are ignored. A failed bind is Crashed |

| Server | Meaning | Leaves when |
| --- | --- | --- |
| Down | Not running. A Detached helper is not its child | Boot, when no helper is alive, or Adopt, when one is |
| Up | Holding the kept record, or starting the service that will | Leave on shutdown, or the process is gone |

| Session | Meaning | Leaves when |
| --- | --- | --- |
| Starting | `Open` sent. The shell may already exist. Guardian is already linked | `Opened` (Running), start failure (ended), or helper death (ended) |
| Running | One Ghostty model and the 7501 scanner, both in the helper. Survives the server leaving | The program exits, the person closes it, a caught panic finishes it, or the helper dies |
| Ended | A connected server showed an end. Views were sent `Error` and `Exit` | The person opens a new terminal, which is a new session. The old shell is not adopted |

| Row | State | Event | Next | What is true after |
| --- | --- | --- | --- | --- |
| H1 | Server up, no live helper | Spawn | Starting | Shepherd's record matches the stable spec. The helper binds the socket |
| H2 | Starting | `Ready` and an empty inventory | Ready | Opens are admitted to this generation |
| H3 | Ready | `Open` | Session Starting | The model and the 7501 scanner are created only in the helper. Cedar already allowed the person |
| H4 | Session Starting | `Opened` | Running | The gateway does not keep the process id. Only this thread writes query replies |
| H5 | Running | Input, resize, history, a second view | Running | `Resize` is sent for the size owner's fit, including a later box change. The helper records that size when the pump takes it. Frames stay row frames, 16 ms / 48 KiB |
| H6 | Running | View queue cannot take the batch, or the socket would block | Running | That view's unsent batch stays. The next tick sends a full frame. The redraw request is sent on the control queue when the view cannot take the batch. If the writer is gone, the request stays until a writer can take it. The pump does not block |
| H7 | Running | Program exits | Ended | Views get `Exit`. Guardian reaps the shell. A resume record is dropped unless the gateway is freezing |
| H8 | Running | Caught panic in `drive` | Ended | Hub is told, views get `Error` and `Exit`, then `finish()` runs. Helper stays Ready |
| H9 | Ready, session Running | Helper `SIGKILL` or abort | Crashed, session Ended | The list watch is the ended state a view is guaranteed. `Error` and `Exit` are `try_send`s and may be dropped. The server stays up. Guardian sweeps. The gateway signals no shell. The next helper's inventory is empty |
| H10 | Crashed, views told, server up | Restart | Restarting, then Starting | One second, then a new generation. Old frames ignored. Old shells are not adopted |
| H11 | Ready | Helper dies again before `Ready` | Crashed, backoff | Opens are `Unavailable` until a later `Ready` |
| H12 | Starting, open in flight | Helper dies | Ended | Guardian was linked before `spawn` returned. The gateway has no shell id |
| H13 | Ready, or Starting with an unanswered `Open` | Server exits or is upgraded | Detached, same session | The socket is closed first. No `Close`, including for an `Open` that has not been answered. The helper accepts again. Then `Leave`. No signal to the helper. The same model keeps reading the PTY. The shell is the same process |
| H14 | Detached, session Running | Next server starts | Ready, same session | `adopt` takes the pid. A refused connection is not ready yet and is polled, not a reason to terminate. `Ready` carries the same generation. The inventory restores the list under the same owner. `resume_saved` runs after that and skips a running id. `Open` of that id is refused and does not finish it. No second shell, no second model. A later attach gets a full frame |
| H15 | Detached | Helper dies | Crashed, no row | Guardian sweeps. The next server starts a new helper. Nothing was connected to paint an ended row |
| H16 | Ready | A second server starts | Ready | The kept name is busy. The second server does not spawn |
| H17 | Running | One encoded frame exceeds 64 KiB | Ended | That session fails. The writer is not wedged and the helper stays up. The miss is not treated as a successful write or as an absent session |
| H18 | Detached or Ready | A program writes more than the PTY buffer while no client is reading | Same state | The helper is still reading, so the write completes |
| H19 | Detached, program then exits | Next server's inventory | Ended, resume record dropped | The row carries the exit. The gateway drops the OSC 7577 record and does not start the program. `resume_saved` does not skip it as if it were still running |
| H20 | Detached | Status or exit | Detached | The helper records the fact. The next inventory carries the current status or exit for a retained pump |
| H21 | Detached | Next server accepts | Starting | `Ready`, then outstanding program clears, then snapshot pages. Later events follow the snapshot |
| H21a | Ready or Detached | Explicit program clear, rejected owner report, or owner disappearance | Clear pending | Keep the token independently of the pump. A pending clear can replay after a lost frame or reply. |
| H21b | A clear is pending | A newer save or clear arrives | Latest report is ordered behind or supersedes the clear | Stage the latest save until the matching reply. A newer clear drops the staged save. An older or repeated reply leaves the current clear alone. |
| H22 | Starting, last inventory page | Rows registered | Ready | A described id is a row before the next frame is read. An omitted id is held and is not started. `resume_saved` has not run yet |
| H23 | Ready, socket dropped, same server | Inventory complete | Ready | Views this server still has are attached again. A row that already existed is reconciled from the snapshot before ready is signaled, including a program status the record cleared. A started row the snapshot neither describes nor omits is gone. The replacement socket has its own epoch. A failure or a frame from the socket that dropped does not mark the replacement dead and is not accepted |
| H24 | Ready, or the socket is being replaced | Person closes a session | Row stays, or the row is gone | The row is gone only after the helper record no longer has the session. A close the record did not take fails and leaves the row |
| H25 | Ready, program has a saved command | Person forgets it | File stays, or the file is gone | The gateway commit removes the file and writes that person's audit, or it writes neither. The helper is not asked |
| H26 | Session starting | The program exits before the pump is stored | Exited on the record | The snapshot says exited. Storing the pump does not put `Running` back |
| H27 | Running | The size owner's fit changes | Running | The helper writes `spec.size` and resizes the PTY in that step. A fit the pump cannot take leaves the recorded size. The next snapshot carries the recorded size |
| H28 | Running, or the session is still on the record | The person renames it | The saved title is the new one, or it is unchanged | A saved title is committed, with that person's audit and a title intent, before the helper is told. An unknown answer leaves the intent, and the next inventory tells the helper the committed title. A commit that fails does not tell the helper. A row with no saved file changes its shown title only after the helper accepts. |
| H29 | Ready, saved commands | Resume is turned off | The settings are off and the files are gone, or both are unchanged | One gateway commit writes the settings, removes the files, and audits that person. A failed commit leaves all of them. The helper is not told |
| H30 | Running | The person pastes | Running, and the paste was queued, or the call failed | Every frame is queued in order. A paste that fits in the data queue is queued entirely or not at all. A full queue waits for room, bounded by the same open wait, except on a current-thread runtime worker, which rejects instead of waiting. A wait that ends without room fails the call. A closed writer fails the call |
| H31 | Ready, resume is off or on in the gateway store | A program reports a command, or the socket returns | The gateway store matches that bit | While resume is off, the report is not stored. The helper stores nothing, so the next connection cannot recreate it. Settings change in the gateway commit, with that person |
| H32 | Running, the data queue is full | Attach, detach, resize, or history | The frame is queued, or the call fails | The output destination is registered before `Attach` can be taken, and removed if the frame is not queued. The hub's view and the cached size change only after the call succeeds. A full queue waits for room, bounded by the same open wait, except on a current-thread runtime worker, which rejects. The wait does not hold the supervisor lock. A rejected resize leaves the cached size, so the same fit is sent again. The frame stays behind input already queued |
| H33 | Running, the view cannot take a frame | The data queue is also full | The helper is asked to redraw | The redraw request is sent on the control queue. A full data queue does not drop it. If the writer is gone, the request stays until a writer can take it |
| H34 | Running | The pump thread leaves `drive` | The record is gone | The next inventory does not describe the id, including when `ThreadEnded` cannot be delivered. Adopt does not bind that id again. A close had already removed the record |
| H35 | Running | The program exits and the pump keeps serving the screen | Exited on the record | The next inventory describes the exit. The pump is still there. Resume does not start that program again |
| H36 | Desktop runtime prepare | Terminals are enabled, or they are not | The staged executable list is what signing and validation see | The helper is on that list only when it was copied. It is signed without Node's JIT entitlements. A prepare that did not copy it does not sign or validate it |
| H37 | Running, the shell reports a command | The gateway stores it, or it does not | The helper forwards the report and does not store it. A failed gateway commit leaves no file |
| H38 | Starting, the hook has registered the snapshot, and the call waiting for ready has not continued | The pump thread ends | The row stays gone | `ThreadEnded` drops the cached id and the hub row before that call continues. The call does not adopt the snapshot again, so `bind` does not register the id. The row is not open. The next inventory does not describe it. An engine that never called the hook is adopted by that call, once |
| H39 | Running, or starting, a close, a forget, a rename, or an open is in a transaction | The helper accepts, refuses, times out, or goes away | The mirror matches the accept, or the intent still names what was committed | One transaction per terminal, including the open that reserves and starts it. Another thread's close waits until that open commits. The helper is asked on the caller, between two lane jobs, so the lane never waits for the acknowledgement. A saved rename commits the title, the audit, and the intent before that ask. A failed commit does not ask. An unknown answer leaves the intent. A snapshot does not write the size or the title while the transaction holds the terminal |
| H40 | Ready | Two settings updates, a refused tell, an unknown tell, or a new inventory | The stored enabled bit matches what the helper was last asked, or the tell is still dirty | The gateway transaction reads the bit, tells the helper, and commits settings, files, and the audit together. A later update does not read until that commit or rollback. Inventory reconcile sends the stored bit even when it is on |

A control request is queued, acknowledged, failed, or timed out.

| State | What happened | Caller | Row |
| --- | --- | --- | --- |
| Queued | The token is taken while the message is pushed. A message pushed later carries a higher token. Its waiter is added. It does not replace the waiter already there | Still waiting | Unchanged |
| Acknowledged | The helper applied that request and echoed its token. A rename echoes the title it wrote. The helper applies one frame at a time, in the order the messages were pushed | That call returns | A rename sets the title from that acknowledgement when no higher token has already been applied. A close drops the row. A forget acknowledgement finishes that waiter and does not report a program forget. The person's transaction removes the file |
| Failed | The helper did not apply it. A rename of a session with no identity sends no `Renamed` | That call times out and drops its waiter | Unchanged by this call |
| Timed out | The caller stopped waiting while the acknowledgement was still out | The call fails. A later acknowledgement with that token finds no waiter | A newer request is not finished by this acknowledgement |

## Invariants

| Guarantee | Enforcer |
| --- | --- |
| The serving process does not construct a runtime or a Ghostty terminal. | `Runtime::new` and `GhosttyTerminalFactory` exist only in the helper binary. The server resolve does not enable pty-runtime's `ghostty` feature. |
| One helper process per gateway, one generation accepted for that process. | One kept name. A second server gets busy and does not spawn. Bodies with another generation are dropped. A new process picks a new generation. Each socket on that process has its own epoch. A failure or a frame from the previous socket does not mark the replacement dead and is not accepted. |
| A server exit does not kill the helper or its shells, and the next server does not start those shells again. | The socket closes before `Leave`, and `Leave` sends no `Close`. The launch spec has no parent pid. A refused connection is not a readiness error. `resume_saved` runs after the rows exist and opens only an id that is absent and not already exited. An omitted id is not absent. `Open` of a live id is refused and does not finish it. |
| A fact the helper has recorded is in the snapshot or in a frame after `Ready`, and session-bound frames follow inventory. | The record change and its notification are enqueued before the records lock is released. The outbox is published only after `Ready`, outstanding program clears, and the snapshot are queued, and that publish holds the records lock until those pages are queued. The reader registers rows before it signals ready and before it reads the next frame. A resume command the helper was not told about does not clear one the server kept. A recorded forget does. |
| Resume notifications for a session follow that session's record, including the resume state in a snapshot. | The records lock is held from the resume change through the enqueue of the matching notification. A snapshot takes the records lock before the link-slot lock and enqueues its pages before releasing the records lock. The link slot is never taken before the records lock. The records lock is not held across a socket write. |
| A close the helper did not take is not success, and a forget is a gateway commit. | The server drops a row only after the helper drops the session, or when the snapshot no longer has that id. The saved file is removed by the gateway commit that names the person on the intent. The gateway holds the durable saved command. The session record exists before the session thread can report, and a later pump store does not mark it running. |
| A paste is delivered in order or it is not success. | Input frames are queued together when they fit in the data queue. A later frame is not queued after an earlier one was dropped. The call fails when the writer is closed or the frames were not queued. A multi-thread runtime waits off the worker, bounded by the open wait. A current-thread runtime worker rejects instead of waiting. |
| A report while resume is off does not come back. | The gateway checks retention when a save arrives. Inventory carries no command. |
| A described session's program status is the helper record's, including when it is empty. | Reconciling a running row copies `program_status` whether or not it is present. An empty value clears the status the hub was showing. |
| A data-queue frame the caller treats as done is queued, or the call fails. | Attach, detach, resize, history, and input wait for a slot on the data queue, bounded by the open wait, off a multi-thread worker. A current-thread worker rejects instead of waiting. The output destination is registered before `Attach` can be taken by the writer, and removed if the frame is not queued. The hub's view and the cached size change only after the call succeeds. A rejected resize leaves the cached size, so the same fit is sent again. Those frames stay behind input already queued. The supervisor lock is not held while waiting for room. |
| A redraw request is kept until the helper can receive it. | When a view cannot take a frame, `Saturated` is sent on the control queue. A full data queue does not drop it. If the writer is gone, the request stays on the session until a writer can take it. |
| The snapshot's size and title are the ones the helper last recorded. | `Resize` writes `spec.size` when the pump takes it. `Rename` writes `identity.title` before `Renamed`. Inventory copies `spec`. A new row and a row reconciled from the snapshot take that size and that title. |
| One commit for a saved command, and the initiator is on that commit. | Settings, files, and the audit are one gateway commit. A close writes the person's intent before the helper is asked to kill the shell, and completion does not change that person. A failed commit writes none of it. There is no helper copy and no gap list. |
| A failed save leaves no file, and a person's close keeps that person. | A failed commit writes neither the file nor the audit, and the helper has no copy. An unknown close keeps that person on the intent until the shell is gone. The audit of that close names that person. An explicit forget removes the gateway file in the person's commit. |
| A saved rename is committed before the helper is told. | The commit writes the target title, that person's audit, and a title intent, or it writes none of them. The helper is told only after that commit, off the lane. An unknown answer leaves the intent, and the next inventory tells the helper the committed title. A row with no saved file changes its shown title only after the helper accepts. A second rename does not enter the helper until the first returns. A close and a forget are the same scope. |
| A terminals build installs the helper beside `nessa`. | The headless image copies both into `/usr/local/bin`. The desktop and host assembler copies the helper when it builds with terminals. The staged executable list is what signing and validation use, and the helper is on that list only when it was copied. The helper is not signed with Node's JIT entitlements. The server resolves the sibling of its own executable unless `NESSA_TERMINAL_HELPER` names the program. |
| A session whose pump can no longer serve it is not in the inventory. | The pump thread removes the record when it leaves `drive`, including when `ThreadEnded` has no reader. A program exit that leaves the pump running stays, and the next inventory describes it. |
| A completed snapshot is adopted once, before the next frame. | The inventory hook registers rows before ready is signaled. The call that was waiting for ready does not read that snapshot again. `wait_ready` is how that call knows the helper answered. A later snapshot is a new hook call. `ThreadEnded` removes the id from the cached snapshot before the hub row is dropped, so a later adoption cannot bind it. `bind` does not register an id a completed inventory no longer contains. An engine that never calls the hook is adopted by the waiting call, once. |
| A session that does not fit in one frame fails that session's inventory in the open. | Its id is on the completing page's omitted list. `done` with an empty page and an empty omitted list is the zero-session inventory only. |
| A frame that cannot be encoded ends that session. | The writer reports the failure for that id and keeps writing other sessions. It does not drop the frame and continue as if the write had landed. |
| While the server is gone, the helper keeps reading every PTY into the same model. | The session thread does not wait on the socket. Frames are dropped. The model is not rebuilt. |
| The 7501 scanner and one Ghostty model per session are the only PTY writers of query replies, and both are in the helper. | They share the session thread. The gateway's socket writes are input, resize, and close. Adopt does not construct a model. |
| A full view or a full socket does not stall the pump or another view. | One writer thread. One unsent batch per view. `saturated` does not block the pump. A missing socket drops the frame. |
| Helper death ends its sessions and tells views that are connected. Shells stay Guardian's. | The hub's ended path and `Error` and `Exit`. No shell pid in the gateway. The replacement inventory is empty. |
| A caught panic finishes that session and cancels its shell. An abort is the crash row. | Catch notifies, then `finish()`. `panic = abort` kills the helper. [#1670](https://github.com/nessalabs/nessa-agent/issues/1670). |
| The launch spec is the same after a restart or an in-place upgrade. | Fingerprint inputs are the one program path, `--socket`, the socket path, a cleared environment, the terminals directory, and the default graceful signal. |

The state model is
[the terminal helper](../../state/services/desktop/workspace/terminal-helper.md).
It checks one helper and one session, including a server that leaves and a
server that adopts. It does not check the frame budget, Cedar, or the size
owner.

## Alternatives considered

- **Keep the in-process threads.** A Rust panic is already confined to one
  session. A Ghostty abort is not, and a server restart takes the PTY with
  the server. The threads stay the wrong shape for both failures.
- **One helper per session, each kept by Shepherd.** A native abort would
  then take one terminal. It costs a process, a runtime, and a Ghostty link
  per terminal, on top of the two Guardian processes pty-runtime already
  starts, plus a kept record each. The server is one per machine. One shared
  helper is the smaller machine. The cost is that one native abort ends
  every terminal on that gateway together.
- **One shared helper, tied to the server with a parent-death signal.** This
  is the crash boundary without the lifetime. A restart or an upgrade kills
  the helper, which is the failure [#1417](../todo/1417-gateways-everywhere.md)
  names. The socket and the generation would let a later change remove the
  tie, but the tie is what makes the shells die, so this record does not set
  it.
- **Reuse pty-runtime's Guardian helpers as the crash boundary.** Guardian
  supervises the shell's process group. It does not load Ghostty, and it is
  not a process Shepherd can adopt as the terminal service. The model would
  still die with the server.
- **A long-lived supervisor daemon that owns the helper.** Shepherd is not a
  daemon. The tunnel already uses the library for this shape. A second
  always-on process would be another thing to install, supervise, and
  upgrade, to get a record and an adopt the library already provides.
- **One shared kept helper.** This is the decision.
- **Keep suppression, a dirty retention bit, a gap list, and a second lock beside the file commit.** Each new ordering of startup, settings, forget, and restore finds a cell where those disagree with the committed file. One phase, one pending entry per terminal, and one lock replace them. The phase changes only in the commit that writes the file and the audit.
- **Another queue for each message that arrives too early.** An exit buffer,
  a resume buffer, and a view buffer each remember one finding and forget
  the next message that has the same shape. The record already has the
  fact. A second queue can drop it again at the next boundary.
- **Raise the 64 KiB frame cap until a large session fits.** The next
  program status or paste is larger than the new cap, and every peer has
  to move together. Splitting input, and failing one session that cannot
  be described, keeps the cap.
- **Accept frames that arrive before `Ready`.** The first `Ready` is what
  pins the generation. Reading earlier frames accepts a generation the
  helper has not named, or delivers a fact the server cannot attribute.
- **Send the snapshot and no later events.** A program that exits after the
  snapshot would stay running on the server until the next reconnect.
- **Hold the helper's record lock until the server has finished restoring.**
  The socket read would stall behind the hub, and an exit on the helper
  could not record itself. The reader registers rows from the page it
  already holds, then reads the next frame.
- **Queue a close or a forget until the next socket and replay it.** That
  is another log beside the record. A close the helper already applied
  would be sent again, and a close it never saw would look like success
  as soon as the server had hidden the row. The snapshot already says
  whether the session and the resume command are still there.
- **Treat a missing saved file as a command the helper should recreate.**
  The helper does not store the command. An absent file is the whole
  truth. A reconnect cannot put the command back.
- **Insert the session record after the thread starts.** The thread can
  exit in that gap, the exit finds no record, and the insert then
  publishes `Running`. The next server adopts a program that has already
  ended.
- **Remember the latest resize and the latest rename on the server and
  send them again after adopt.** That is a second log. A resize the helper
  already applied is sent again, and a rename the helper never recorded
  looks done because the row already shows it. The record is the log, and
  the snapshot carries the value it holds.
- **Queue a resize or a rename on the socket until the next server.** The
  socket has no reader while the server is away. A queue beside the record
  can drop the next change of the same shape. The record holds the current
  size and the current title.
- **Leave the current size and title only on the saved resume file.** A
  live session is restored from the helper record. That file is the
  program to start again after an exit. A shell the helper still has would
  come back under the size and the title from open.
- **Copy only `nessa` into the final image and point
  `NESSA_TERMINAL_HELPER` at a path the image does not contain.** The
  server then reports terminals unavailable. The helper that was built
  for that image is installed beside `nessa`.
- **Delete every saved file when resume is turned off, and trust that
  a later snapshot will not put them back.** While resume stays off, a
  `Saved` report is ignored, so the hole is hidden. Turning resume back
  on and then adopting reapplies the helper's `Saved` record and
  recreates the file. The record is the session that survives, so the
  forget has to be written there first.
- **Remember the bulk forget on the server and replay it after adopt.**
  That is another log beside the record. A forget the helper already
  applied is sent again, and a forget it never recorded looks done
  because the files are already gone.
- **Drop a full input frame and keep sending the rest of the paste.**
  The shell receives a command with a hole, and the client was told the
  paste landed. The pieces are one delivery.
- **Grow the data queue without a bound.** A helper that stops reading
  keeps every paste. The bound stays. A paste waits for room, or fails
  as a whole when it fits in the queue.
- **Block the tokio worker until the data queue drains.** Every other
  request on that worker waits with the paste. A multi-thread runtime
  waits beside the worker. A current-thread runtime rejects the paste
  instead of stalling the worker.
- **Ignore a save on the server while resume is off, and leave the helper
  record as the program reported it.** The server's discard does not
  change the record. Turning resume on and adopting reapplies `Saved`.
- **Remember on the server that a disabled period's saves must be dropped,
  and never tell the helper.** The next server process does not have that
  memory. The record still says `Saved`, and it is what the snapshot
  applies.
- **Put attach and resize on the control queue.** The control queue is not
  bounded by input. A resize or a new view would pass keystrokes already
  queued, so the shell would see them out of order. A view attached while
  the helper is still sending its snapshot is the exception: it is held
  and sent on the control queue once the inventory is complete, because an
  attach sent earlier would arrive before the helper has the session. That
  replay does not write the PTY, so it does not change the order of
  keystrokes. A resize is not held that way. It waits on the data queue.
- **Commit the view and the cached size, then retry a frame the queue
  refused.** The retry can pass input queued after the refusal, and the
  cached size makes the same fit look unchanged, so it is not sent again.
- **Treat an empty program status on a described session as "not
  mentioned."** The inventory field is the helper record. Empty means the
  status was cleared. Leaving the previous Working or Blocked value in
  place shows a program state the record no longer has. A third "unknown"
  state would be a second representation of the same field.
- **Register the output destination only after `Attach` is queued.** A
  rejected queue then cannot leave a destination behind, but the writer
  can take the frame and the helper can send the initial batch before the
  destination exists. That batch is dropped, and the helper does not send
  it again.
- **Hold the supervisor lock while waiting for room in the data queue, so
  the destination and the frame are published together.** The writer takes
  a mailbox item and then locks the supervisor. Waiting for room under
  that lock deadlocks when the queue is full.
- **Send the redraw request with `try_send` on the data queue.** A full
  data queue is the case that drops it. The helper has already advanced
  that view's diff, so later frames are not a full redraw. The control
  queue is not bounded by input, and the request does not write the PTY.
- **Sign every file in the runtime stage.** The agent harness ships a
  binary that is already signed by its publisher. Re-signing it replaces
  a signature that notarization accepts. The staged executable list is
  the runtime's own programs, not every file beside them.
- **Add the helper to the platform executable table unconditionally.** A
  prepare that did not build terminals would then fail validation for a
  file it never copied. The helper belongs on the list only when it was
  staged.
- **Sign the helper with Node's JIT entitlements.** The helper does not
  compile code at runtime. Those entitlements are the exception the
  hardened runtime makes for Node, and giving them to the helper widens
  that exception.
- **Mark a pump that has ended as `Exited` and leave the record.** The
  next inventory describes a session whose pump cannot answer. Adopt
  binds it, and a later attach has nowhere to send. Removing the record
  is what makes the next snapshot omit it, including when `ThreadEnded`
  was not delivered.
- **Remove the record when the program exits.** The pump is still
  serving the retained screen. The next server would treat that screen
  as absent and could start the saved command again.
- **Number each resume notification and drop a stale one on the server.**
  The helper record is the log. A sequence makes the socket message the
  fact the server has to judge, which is the split these races keep
  coming back to. Exit, program status, thread end, and the snapshot
  would each need the same number. Holding the records lock through the
  enqueue makes the queue order the record order, and the server keeps
  applying what arrives.
- **Take the link slot before the records lock on the notify path.**
  Publishing a snapshot already took the slot and then the records lock.
  The notify path would take the records lock and then the slot. Those
  two orders deadlock. One order: the records lock, then the link slot,
  then the outbox. Publishing uses that order too.
- **Hold the records lock across the socket write.** The writer can need
  the records lock to fail a session. Waiting on the socket while holding
  that lock stalls every session behind a slow client. Enqueueing on the
  outbox does not write the socket.
- **Adopt the cached startup snapshot again after ready, and skip ids
  that have already ended.** The cache is a copy of the snapshot, not
  the log. The copy can be taken before `ThreadEnded`, and `bind` then
  runs after the row is gone. A skip list has to win that race for every
  later removal, not only a pump ending. The hook already applied the
  snapshot before the next frame was read. Applying it again is a second
  log.
- **Number the snapshot against later lifecycle messages and drop a
  stale adopt on the server.** The helper record is the log. A sequence
  makes the cached snapshot a fact the server has to judge, which is the
  split these races keep coming back to. The reader already applies the
  snapshot before it reads the next frame. The call that was waiting for
  ready does not need a second copy.
- **Read the cached snapshot after ready only to learn whether the
  helper answered.** That read is the snapshot. `wait_ready` already
  says the helper answered, because the hook runs before ready is
  signaled. `resume_saved` needs that answer, not a second copy of the
  rows.
- **Keep one waiter per session and let the later control replace it.**
  The first acknowledgement then completes the second call, and that
  call writes its own title before the helper has applied it. The
  waiter in the slot is the later one.
- **Serialize close, forget, and rename so only one is in flight, and
  free the slot when the caller times out.** The acknowledgement can
  still be on its way, and it completes the next request. Holding the
  slot until the acknowledgement, with no token, never frees it when
  the helper sends nothing. `record_title` returns false when the
  session has no identity, and that path sends no `Renamed`. The
  server cannot tell that from a slow acknowledgement.
- **Keep a FIFO of waiters and pair acknowledgements in order.** That
  works only when the helper sends exactly one acknowledgement per
  request, in order, and never drops one. A rename of a session with
  no identity sends none. The next request is then paired with the
  wrong acknowledgement, or the queue waits for one that will not
  come. Close and forget have the same shape when the helper does not
  answer.
- **Number every resume notification so the server can drop a stale
  acknowledgement.** The helper record is the log. A sequence makes
  the socket message the fact the server has to judge. The token names
  the request. It does not order record transitions, and it is not a
  reason to discard one.
- **Write the caller's title after its call returns.** Two
  acknowledgements can both be the right request and still land on
  the hub out of order. The earlier caller then replaces the title the
  helper recorded for the later request. The acknowledgement carries
  that recorded title, and an older token does not apply it.
- **Take the token before the lock that pushes the message.** The
  second caller can then push a higher token first. The helper applies
  that title and then the earlier token's title. The hub treats the
  higher token as newer and keeps the title the helper has already
  replaced. The next server adopts the other title.
- **Per-call locks.** A lock taken after the read, or only on the
  branch that changes the bit, still lets another update tell the
  helper and commit the mirror from the value it read. The settings
  bug was that shape: two updates read that resume was on, one turned
  the helper off, and the other stored on. Holding a lock around one
  call does not define the commit, and a second lock around the file
  write is a second writer.
- **Tokens as the order.** A token names one acknowledgement so it
  cannot finish a different waiter. It does not stop a second caller
  from reading, sending, and committing beside the first. A token
  taken before the message is queued also lets the helper apply a
  higher token first, and the server then has to reconstruct an order
  the transaction would have kept. Reconnect has no token to compare
  with the stored settings.
- **A helper revision of the saved command.** The helper would be a
  second store. Every save, forget, and disable would be a two-phase
  update that can return unknown, which is the class of findings this
  record deletes the protocol to remove.

## Consequences

A Ghostty abort drops every terminal on that gateway at once. The server
stays up, and a new terminal can be opened once the replacement helper is
ready. A server restart or an in-place upgrade does not. Keystrokes cross a
socket; the 16 ms frame cadence still dominates output. The hop is measured
against an in-process channel.

An upgrade that changes the helper's path, arguments, environment, or
directory ends the terminals, because Shepherd treats that as a different
program. The spec above is how an ordinary upgrade avoids that. systemd's
`KillMode=control-group` can still end the helper with the unit.

A helper that dies while the server is also down leaves no ended row. The
shells are swept, and the next server starts empty.

macOS is a supported kept-process target in Shepherd, and this environment
does not run it. The socket path limit and the peer-uid check have the same
shape on both. pty-runtime still has no qualified macOS x86_64 or Linux
arm64 run of its own.

Builds that enable terminals must produce `nessa-terminal-helper` in a
separate cargo invocation. One invocation that builds the server and the
helper together unifies features and links Ghostty into `nessa`.

## Review brief

Review this decision against the helper and the gateway terminal code.
`docs/state/tla/services/desktop/workspace/TerminalRecord.tla` is the intent
model: the person is written before the kill, completion does not change that
person, and an exit queued during inventory is applied after the row is bound.
The negative controls drop that exit, or audit the close as the helper. Try to
falsify: a saved command the helper still stores; a revision or a forget
protocol on the helper; an initiator reconstructed after the helper answers; a
reader that drops or routes a frame before the lane; a lane wait for ready, for
open, for close, or for rename. The gateway store is the only saved-command
store.

Review the state table and
`docs/state/tla/services/desktop/workspace/TerminalHelper.tla` against the
helper in the tree. The kept service stops with `ServiceStop::Leave`, so a
server exit does not kill the helper. Try to falsify: one helper, one
model, a server exit that leaves the shells running, an adopt that does not
spawn and does not rebuild the model, a helper that keeps reading the PTY
while the server is gone, no unowned shell after helper death, and a launch
spec that stays the same across a restart. Also try to falsify the
handshake: the snapshot includes life, program status, and the resume
command; no lifecycle message has to arrive before `Ready`; an omitted id
is not an empty inventory and is not started; rows exist before the next
frame is read and before ready is signaled; a frame that does not encode
fails that session and not the helper; views this server still holds are
attached again after the inventory is complete. Also try to falsify a
close that succeeds while the intent names someone else, a forget that
removes a file the gateway commit did not, a started row the snapshot no longer
has, and an exit that lands before the pump is stored and is then
published as running. Also try to falsify a resize the pump applied
while the next snapshot still carries the size from open, a rename the
row shows while the next snapshot still carries the title from open, and
a terminals image whose final stage has `nessa` and not the helper beside
it. Also try to falsify resume turned off and then on, whose next
inventory recreates a file the gateway commit removed, and a paste
the server acknowledged while a middle frame was never queued. Also try
to falsify a save that arrives while resume is off and is restored when
resume is turned on, including when the socket was down for that save,
and an attach or a resize the server committed while the data queue never
took the frame. Also try to falsify a program status the helper cleared
while the socket was down and the next inventory left in place, an initial
frame that arrives after `Attach` is queued and before the caller
continues and does not reach the view, a rejected attach that leaves the
destination registered, and a redraw request lost while the data queue is
full. Also try to falsify a terminals runtime whose signing and validation
omit the helper, or sign it with Node's JIT entitlements, and a prepare
without terminals that signs or validates a helper it did not copy. Also
try to falsify a pump thread that has ended and is still in the next
inventory, including when `ThreadEnded` was not delivered, and a program
exit whose pump still serves the screen and is missing from that
inventory. Also try to falsify a save the gateway commit rejected that a later
disable still finds, including a copy the helper would have kept. Also try to
falsify a pump that ends after the inventory hook has registered its
row and before the call waiting for ready continues, so that call
adopts the cached snapshot and the row comes back with no pump. The
state model does not check that second adopt. Also try to falsify two
renames of one terminal whose helper calls overlap, or whose later
title loses to the earlier call, or a snapshot that writes the title
or the size while that terminal's transaction is in progress. Also try
to falsify two settings updates whose commits overlap, an audit write
that fails and still leaves the new settings, and a reconnect that
replaces the person the settings commit already recorded. A read of helper-facing
state that sends to the helper after the scope lock was released, or
that commits the mirror from that read instead of from the accept, is
the bug. A close and a forget use the same waiter. A rename the helper does not acknowledge, because
the session has no identity, must not finish another request. The
state model does not check that token. `Open` still has one waiter.
A second start of the same id would replace it. The hub does not
issue that second start: a live id is refused, and a retry answers
the reservation already held. A resize has no acknowledgement to
mis-pair. The hub writes the fit after that frame is queued, and the
helper applies the queue in order. Do not review the
size-owner rules except where a reconnect would create a second owner or a
second model. The state model does not yet check the frame budget, and it
does not check the recorded size, the recorded title, a bulk forget,
paste delivery, retention, attach and resize delivery, a cleared program
status, the attach destination, redraw delivery, the staged executable
list, a pump that has ended, the order of a resume notification
against its record, or a startup snapshot adopted a second time. The
helper tests are that evidence.

Also try to falsify the lane rule: a lane job that waits for a helper reply, including a compensating rename or a restoration open; a resume lock held across that wait; a frame applied under the link epoch current at apply time rather than the epoch it arrived on; an unbounded reader-to-lane output queue; and an adopted session whose saved record was not loaded, so a later rename writes no file and no audit. `TerminalRecord.tla` checks the title intent: owing a title means the person's audit was written with it. `PersonAuditHeld` checks that an exit does not replace the audit written with a person's close. `CloseDominates` checks that a close intent is not replaced by a title. `CloseDischargedOnlyByTermination` checks that a resume clear does not discharge a close, and `LiveTitleAfterAccept` checks that an unsaved title is shown only after the helper accepts it. Output past the session cap marks every view that lost bytes, not only the first. `terminal::record::step` is the only decision, and `TerminalHub::apply_record` is the only writer of the title, the saved file, and the pending intent. Termination inside that step removes a pending close on an exit, an inventory exit, a running row the inventory dropped, a thread end, or a close completion, and the audit keeps the cause and initiator that were already on the intent. A resume clear removes the file and leaves a person's close. A saved write, including a rename, is that same step, which reads the current file and writes nothing back when resume is off or the file is already gone. The hook that races a resume disable runs before that read. `TerminalHub::close_in` writes the forget under the resume lock, drops that lock, runs `close_session` off the lane, and removes the row in a lane job. A caller that is already the lane hands that sequence to `terminal-close` and does not wait. `refuse_wait` checks the lane thread in every build: it panics in a debug or test build and returns `Unavailable` in a release build, so the check does not compile out.
