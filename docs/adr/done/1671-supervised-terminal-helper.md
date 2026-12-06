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
the program is running or has exited, the program status, and the current
resume command. A save, a forget, an exit, or a status change writes that
record whether or not a server is connected. The socket is not the log.
Nothing is queued there for a server that has not finished the handshake.

On accept the helper queues `Ready`, then pages of a snapshot of that
record, and only then publishes the outbox. A later event is appended
after those pages, so it cannot arrive before `Ready` or before the
snapshot. The server inserts a missing row, or reconciles a row it already
has, on the reader thread, in the same step as the last page, and before
it tells anyone the helper is ready. `resume_saved` runs only after that.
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

A close is a change to that record. The helper takes the session out of
the record before it reports the close. The server drops its row only
after that report, or when a completed snapshot neither describes the id
nor lists it as omitted. A close that does not change the record leaves
the row, and the call fails. A forget of a program the helper still has
writes `Forgotten` on the record before the server removes the saved
file. If that write does not land, the file stays, so a later snapshot
cannot recreate it. Turning resume off tells the helper to stop accepting
new saves. That tell does not mark the records already kept. The settings
and the file removals commit together, and only then does the server write
`Forgotten` on each removed program. A commit that fails tells the helper
the previous bit. The records stay `Saved` and the files stay, because
they were not forgotten. A `Forgotten` write that does not land after the
commit is retried on the next inventory. A save that commits for that
terminal before the retry drops the retry, so the new command is kept. A saved program
that is no longer a helper session has no record to update. The
settings and the saved files change only after the helper accepts, in
the same commit as the audit row. A refusal or a timeout leaves the
stored settings and the files as they were. If the helper goes away
after the tell was sent, the stored settings stay as they were, the
retention fact is marked dirty, and the next inventory reconciles. The helper records whether retention
is on. Turning resume off writes that, and while it is off a new save
does not become `Saved`. Turning resume on tells the helper before the
settings are stored as on. A tell that does not land leaves the settings
as they were. On the next connection the stored enabled bit is written
on the helper whether that bit is on or off. A save reported while that
bit is off does not become `Saved`, and a record still `Saved` from
before the bit was off is forgotten then. The record is inserted before the session thread can
report, and storing the pump afterwards does not mark the session
running again.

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
| Resume settings and retention | Gateway | `Retain` is sent inside the transaction. Settings, removed save files, and the audit row commit together only after `Retained`. Refusal or timeout rolls the mirror back. The helper going away marks retention dirty and leaves the mirror. |
| Inventory rows | Gateway adoption | One adoption at a time. It does not wait on the helper, so the reader can register rows before ready. A second adoption does not bind an id the first one inserted. |
| Title | Terminal | `Rename` runs inside the transaction. The row and the saved file change only to the title `Renamed` carries. A title the file did not keep is read again inside that transaction before it is written back. |
| Size, attach, detach | Terminal | The view and the cached size change only after the frame is queued. A refused enqueue leaves them. |
| Close, forget | Terminal | The row drops only after the helper drops the session. A pump end during that close drops the row and leaves the file to the person's commit. The file is removed only after the helper records `Forgotten`, and that acknowledgement is the person's transaction: it is not a program report. The file and its audit commit there. A commit that fails leaves the file and writes no audit. A retry names the helper revision of the save it is removing, so a newer save stays even when the signed time matches. A forget acknowledgement that arrives after its caller stopped waiting is not a program report. Refusal, timeout, and an unknown outcome leave both. The next inventory is the reconcile. |

On every completed inventory, reconcile runs from one list of gaps. It sends `Retain` with the stored enabled bit, including when that bit is on, and forgets save files only after the helper accepts off. A gap is the only record that a copy moved and another did not.

### Resume record copies

The copies in this section are what the separate flags kept. The contract that replaces them is [One resume phase](#one-resume-phase).

One terminal's resume record has three copies. The helper holds the revision (`resume_revision`), which advances when it accepts a save. The file holds that same number as `generation`; a file from before generations reads as `0`. The gateway mirror holds the row, the settings, and the gap list. A transaction is one function per operation. It asks the helper, then commits the file and the audit together. A failed commit leaves the copies at the pre-transaction state, or records one gap for that generation. Reconcile applies a gap only while the generation still wins: a forget applies when `file.generation <= gap`, and a save retry applies when `file.generation < gap`. A newer save clears an older forget gap. A person forget, a close, and a resume the rules reject name the file's own generation when the helper has not reported a later revision, so a replacement session at revision 0 still removes that file. A program report stays conditional on the revision it names. A restore writes the file at the new helper's starting revision, and a program clear at that revision removes it. It does not clear a title the helper has not taken back: that gap moves to the generation the save wrote, and reconcile still writes the file title to the helper. Turning retention off forgets a live save and a save gap that never reached a file, including a terminal the cached inventory does not list, and clears those gaps. Turning retention on clears the startup suppression a gateway that began with resume off still carries, including when that enable runs before the first inventory reconcile, so a program save after the commit is kept. A person action that writes an audit keeps that person's initiator. An explicit forget tells the helper the revision it read and deletes the file only when no newer revision was noted after that acknowledgement. A close whose outcome is unknown keeps that person's initiator until the session ends or inventory drops the row, and that later delete is the person's audit. A deferred restore re-reads each file under the writing lock and writes only a record that is still stored and still allowed. That admission holds the terminal transaction and the retention lock from the re-read through the launch, so a forget or a settings change waits and cannot commit in between.

| Operation | Fault | Helper | File | Mirror | Audit |
| --- | --- | --- | --- | --- | --- |
| Save | Commits | Revision N. A title the helper has not taken back stays on the helper until reconcile writes the file title | Generation N, the new record, at the file's title | Row shows the command. A Title gap moves to N instead of clearing | `Saved`, Helper, `program` |
| Save | Retention is off, so the helper does not keep it | Unset | Unchanged | Unchanged | None |
| Save | The report never arrives | Unchanged | Unchanged | Unchanged | None |
| Save | Store commit fails | Revision N | Previous generation | Row shows N, Save gap at N | None until reconcile writes `Saved`, Helper, `program` |
| Save | Socket drops before the report | Unchanged. A frame from the old socket epoch is ignored | Unchanged | Unchanged | None |
| Forget, person | Commits | `Forgotten` for the revision the call acknowledged. A later save stays on the helper | Gone when the file is still that revision or older. A replacement helper at revision 0 still removes the older file. A save noted after the acknowledgement stays | Saved command cleared only when the file goes | `Forget`, Person, `org:principal`, only when the file goes |
| Forget, person | Helper refuses | Unchanged | Unchanged | Unchanged | None. The call fails |
| Forget, person | Helper times out or the outcome is unknown | Unchanged. The call fails and records no gap, because the helper may still hold the save | Unchanged | Unchanged | None |
| Forget, person | Store commit fails after the helper accepted | `Forgotten` for that revision | Stays. Forget gap at that generation, cause Person, that initiator | Saved command stays until the file commit | None until reconcile. Reconcile deletes the file with that same audit when the generation still applies |
| Forget, person | Socket drops before the acknowledgement | Same as unknown | Unchanged | Unchanged | None |
| Forget, program report | Commits | `Forgotten` | Gone, when the file generation is that revision or older | Saved command cleared | `Forget`, Helper, `program` |
| Forget, program report | A replacement helper clears the restored program at its starting revision | `Forgotten` at that starting revision | Gone. The restore wrote the file at the new helper's starting revision, so this clear matches it. A later save from this helper has a greater generation, and a clear of an older revision leaves that file | Saved command cleared | `Forget`, Helper, `program` |
| Forget, program report | The report is a late acknowledgement of a forget the caller already stopped waiting for | Unchanged by that frame | Unchanged by that frame | The waiter is already gone | None. It is not a program report |
| Forget, program report | Store commit fails | `Forgotten` | Stays. Forget gap at the noted revision, cause Helper, `program` | Saved command cleared in the row | None until reconcile |
| Forget, program report | The file generation is newer than the gap | The helper keeps the newer save when the forget names the old revision | Stays | Stays | None. The old gap is dropped |
| Forget, program report | Socket drops before the report | Unchanged | Unchanged | Unchanged | None |
| Close, person | Commits | Session gone | Gone. A replacement helper at revision 0 still removes the file; the forget names the file's generation | Row gone | `Forget`, Person, `org:principal`. One audit |
| Close, person | The pump ends the row while the close is in progress | Session gone | The person's commit removes it | Row already gone. The pump does not write a second forget | `Forget`, Person, `org:principal` |
| Close, person | Helper refuses | Session stays | Stays | Row stays | None |
| Close, person | Helper times out or the outcome is unknown | Unknown. The person's attribution stays until the session ends or inventory drops the row | Stays until that end, then the person's forget removes it | Row stays until that end | None until that end writes `Forget`, Person, that initiator |
| Close, person | Store commit fails | Session already gone | Stays. Forget gap, cause Person, that initiator | Row already gone | None until reconcile writes the person's audit |
| Close, person | Socket drops before the acknowledgement | Same as unknown. The person's attribution stays until the session ends or inventory drops the row | Stays until that end, then the person's forget removes it | Row stays until that end | None until that end writes `Forget`, Person, that initiator |
| Retention off | Commits | Retention off, then each save `Forgotten`, including a live save and a Save gap the cached inventory does not list | Settings off, save files gone | Settings off. Those rows lose their saved command, and their gaps are cleared | `Settings`, Person, the initiator, then one `Forget` per removed file: that terminal, saved → gone, the same person, in the same commit. A save that never reached a file has no file row |
| Retention off | Helper refuses | Retention unchanged | Settings and files unchanged | Settings unchanged | None |
| Retention off | Helper times out | The acknowledgement did not arrive. That is unknown, not a refusal. Retention may already be off. Retention is marked dirty, so the next inventory or a later tell of the same bit reconciles it | Settings and files unchanged | Settings unchanged | None |
| Retention off | Store commit fails | Told the new bit. The previous bit is sent back; if that fails, retention stays dirty | Settings and files unchanged | Settings unchanged | None |
| Retention off | Socket drops | The tell is unknown. Retention stays dirty when the outcome is unknown | Unchanged | Unchanged | None |
| Retention on | Commits | Retention on | Settings on. Files stay | Settings on | `Settings`, Person, the initiator |
| Retention on | The gateway started with resume off, and this enable runs before the first inventory reconcile | Retention on | A program save after the commit is kept. Startup suppression clears in that same commit | Settings on. Saves are no longer dropped | `Settings`, Person, the initiator |
| Retention on | Helper refuses | Unchanged | Unchanged | Unchanged | None |
| Retention on | Helper times out | Dirty when the outcome is unknown | Unchanged | Unchanged | None |
| Retention on | Store commit fails | Previous bit restored, or retention dirty | Unchanged | Unchanged | None |
| Retention on | Socket drops | Unknown. Dirty when the outcome is unknown | Unchanged | Unchanged | None |
| Title | Commits | The acknowledged title | That title, same generation | Row title | `Title`, Person, `org:principal` |
| Title | Helper refuses | Previous title | Previous title | Previous title | None |
| Title | Helper times out | Unknown | Previous title | Previous title | None |
| Title | Store commit fails and the helper takes the previous title back | Previous title | Previous title | Previous title | None |
| Title | Store commit fails and the undo also fails | The new title until reconcile writes the file title. A later save does not drop this | Previous title. A later save moves the Title gap to the generation it wrote | Previous title | None until reconcile. Reconcile reads the file inside the terminal transaction and writes that title while the file generation is still the gap's generation |
| Title | Socket drops before `Renamed` | Unknown | Previous title | Previous title | None |
| Attach | Any of these faults | Resume copies unchanged | Unchanged | The view is registered only after the frame is queued | None for the resume record |
| Detach | Any of these faults | Resume copies unchanged | Unchanged | The view is removed only after the frame is queued | None for the resume record |
| Deferred restore | A person forgets the record, or turns retention off, after the ids are listed and before the restore commits | Unchanged by the restore | Stays gone. The restore re-reads under the writing lock and does not write the listed snapshot | Stays as the forget or the disable left it. The command is not opened | The person's `Forget` or `Settings` row. No resumed `Saved` row |
| Deferred restore | A person forgets the record, or turns retention off, after the restore has re-read the file and before the command is launched | Unchanged until the admission releases its locks. The person's call waits on the terminal transaction or the retention lock | The marked file stays until that call runs. The waiting forget or disable then removes it | The command is opened by the admission that held the locks. The waiting call then clears the saved command | The admission's resumed `Saved` row, then the person's `Forget` or `Settings` row |
| Reconnect inventory | The snapshot commits | The helper's revision is noted | A save in the snapshot is written at that generation. A forget in the snapshot removes the file only when the generation still applies | Rows follow the snapshot. Gaps retry from the one list | The audit of the gap that lands, with the cause and initiator stored on that gap |
| Reconnect inventory | Store commit of a retried gap fails | Unchanged by the retry | The gap stays | The gap stays | None |
| Reconnect inventory | The previous socket's reader or writer reports failure after the new socket is up | The new socket stays up. The old epoch cannot mark it dead or deliver a frame | Unchanged by the old epoch | Unchanged by the old epoch | None from the old epoch |

### One writer

The table above is the behavior separate flags produced. Replacing the flags with one phase under one lock ordered settings, forget, and restore with each other. It left the other owners in place. The hub row, the close-claim map, the resume file, the helper reader, and a task spawned to adopt an inventory could each move a terminal without seeing the others. Each review finding was two of those owners disagreeing. A close's person was lost when a later end ran as the gateway. A disable forgot the file's generation and left the helper's newer save. An exit was applied before the inventory that binds the row.

One lane thread is the only writer. It reads one input from one queue, finishes that input, and only then reads the next. The helper reader only enqueues. A helper ask from the lane waits on a reply the reader can still deliver, because the reader is not blocked on the lane. An input that arrives during that wait stays on the queue until the current input returns. There is no close-claim map, and adoption is not a spawned task.

The record for one terminal is the hub row's lifecycle, one pending intent, the persisted revision, and the helper revision. The pending intent is `Save`, `Forget` with a cause and an initiator, or `Title`, at a generation, or none. An unknown close's intent is `Forget` with that person, and it stays until a later input settles it. The persisted revision is the generation on the committed file. The helper revision is the revision on the last `Resume` or inventory input this lane committed for that terminal. A failed commit writes neither the file nor the audit, and the record stays as it was. The next inventory input carries the helper's revision again.

The phase (`Off`, `Starting`, `Reconciling`, `On`) is the settings record. The same lane writes it, in the same commit as the settings file and the audit. `enabled` flips only in the commit that leaves for `On` or `Off`.

| Input | What the lane does |
| --- | --- |
| Inventory | Bind every row, ask retention, commit the phase, apply each row's resume, then publish ready. An exit queued during the ask is the next input, so the row is already bound. |
| Exited | If the row is bound, mark it ended and commit the forget. The pending person is the initiator when the intent is that close. A row that is not bound is left alone. |
| ThreadEnded | Drop the row. The commit that removes the file uses the pending person when the intent is that close. |
| Resume | Commit a save only when the phase is `On` and this generation still applies. A forget at the committed generation removes the file. A failed commit writes nothing. |
| Ack or timeout of the ask inside the current input | Finish that input. Unknown keeps the pending intent and its initiator. A refused close clears that intent and leaves the file. |
| Person close | Ask the helper. Confirmed: remove the row and the file, audit `Forget` with that person. Unknown: write that person's `Forget` intent, leave the file, no audit yet. Refused: clear that intent, leave the file. |
| Person forget | Ask the helper about the persisted generation, then one commit removes that file with that person. A save queued during the ask is the next input and is committed after that forget. |
| Person title | Ask the helper, then commit the title. A snapshot queued behind that rename does not roll the committed title back. |
| Settings | Enter `Reconciling` in one commit, with `enabled` unchanged. Ask the helper. Accept toward on: `enabled` and `On` together. Accept toward off: clear the helper record with no generation check, remove the files, and commit `Off`. Unknown: stay `Reconciling`. |

A save reported during a retention tell is the next input. It is not stored while the phase is still `Reconciling`. It is stored once that tell has committed `On`, before any later input. Open is an input on the same queue. A close from the open's own start runs as part of that input. A close from another thread waits until the open input returns.

#### Why the lock and the maps lose

The lock orders two callers that both take it. It does not order a reader that applies an exit on its own stack, a spawn that adopts after that exit, or a map that remembers a close beside the pending intent. Another flag for each finding keeps those owners. The next finding is the next pair that disagrees.

| Alternative | Why it loses |
| --- | --- |
| Keep the lock and patch each finding | The owners stay. The next pair disagrees. |
| Two locks, one for settings and one for rows | Two owners. An exit can take the row lock while adoption takes the settings lock. The order is still not one queue. |
| Make the reader the writer and block it on each helper ask | The reader is who delivers the ack. Blocking it deadlocks the ask. |
| Spawn adoption so the reader can deliver the ack | The spawn is a second writer. An exit the reader applies before the spawn runs never sees the row. |

The lane is the smallest form with one queue. The reader stays the process that reads the socket. It does not decide.

### One resume phase

The phase and the one pending entry are the record's fields, written only by the lane, and only in the commit that writes the file and the audit. Nothing else stores them.

The phase is a field on the settings file. `enabled` flips only in the commit that leaves for `On` or `Off`. A reader of the switch sees the last accepted bit.

| Phase | Meaning | A program save |
| --- | --- | --- |
| `Off` | Resume is off. The helper has accepted retention off, or the file was loaded that way and reconcile has committed. | Not stored |
| `Starting` | This process has loaded the file and has not committed the first reconcile. | Not stored |
| `Reconciling` toward `On` or `Off` | A retention tell is owed. `enabled` is still the last accepted bit. The initiator of the tell is on this phase. | Not stored |
| `On` | Resume is on. The helper has accepted retention on. | Stored at the generation this commit writes |

One pending entry per terminal, or none. It is `Save` at a generation, `Forget` at a generation with a cause and an initiator, or `Title` at a generation. A commit writes that entry, or clears it, with the file and the audit. A failed commit writes none of them. The helper is asked again on the next transition. There is no gap list and no revision map beside the generation on the committed file.

The lock is held from the read of the phase through the helper ask and the commit. Startup reconcile, a settings change, a forget, a close, and a deferred restore are transitions on this phase. A second transition waits. The gateway stopping is not a fifth phase. It is set under the same lock, and a transition that has not entered yet does not forget a record because the process is exiting.

| From | Event | Commit | To |
| --- | --- | --- | --- |
| `Starting` | First inventory, and the loaded bit is off | Helper accepts retention off. Files and pending entries go. Audit `Settings` | `Off` |
| `Starting` | First inventory, and the loaded bit is on | Helper accepts retention on. Audit `Settings` | `On` |
| `Starting` or `Off` | Person turns resume on | Enter `Reconciling` toward `On` (settings file and audit, `enabled` unchanged). Helper accepts. Then `enabled` and phase become `On` in the second commit | `On` |
| `On` | Person turns resume off | Enter `Reconciling` toward `Off`. Helper accepts retention off. The helper record is cleared with no generation check. A live save the helper did not mark `Forgotten` becomes that terminal's `Forget` pending. Files, other pending entries, `enabled`, and the phase become `Off` in that same commit, with one `Forget` audit per removed file | `Off` |
| `Reconciling` | Helper refuses | Phase returns to the phase the tell left. `enabled` unchanged. No file change | Previous `On` or `Off` |
| `Reconciling` | Helper times out, or the socket drops | No further commit. The phase stays `Reconciling`. The next inventory or the next settings change retries the tell | `Reconciling` |
| `On` | Program save, commit succeeds | File at that generation, audit `Saved`. A `Forget` pending for an older generation is cleared in this commit. A `Title` pending is rewritten at this generation in this commit | `On` |
| `On` | Program save, commit fails | No commit. Phase, file, and pending stay. The next inventory commits the save | `On` |
| `On` | Program forget at the committed generation | File removed, audit `Forget`, pending cleared | `On` |
| `On` | Program forget naming an older generation than the committed file | No commit. The file stays | `On` |
| `On` | Deferred restore of one saved command | Re-read under the lock, through the launch and that session's first attach. File generation becomes the new helper's starting revision. Audit `Saved` | `On` |
| `On` | Close outcome unknown | That person's `Forget` pending is written. The file stays. No audit yet | `On` |
| `On` | That terminal ends, or inventory drops it, and the pending entry is that person's close | File removed, audit `Forget` with that person, pending cleared, in that commit | `On` |
| `On` | Close refused | That pending entry is cleared. The file stays. No audit | `On` |
| Any | Person forget, close, title, or settings is queued behind the current input | It runs after that input commits. It does not commit between a re-read and a launch | The later input |

A later attach of a view stays the terminal transaction it is now. It does not hold this lock while the data queue waits. An inventory that finds the phase already `On` or `Off` does not apply the `Starting` rows. A save notification dropped because the phase was not yet `On` stays on the helper record, and the next inventory commits it.

#### Invariants

| Invariant | What it rules out |
| --- | --- |
| A program save is stored only when the committed phase is `On`. Turning resume on writes `On` in the commit that follows the helper's accept. There is no second suppression flag. | A gateway that started with resume off drops every later save when an enable runs before the first inventory reconcile. A save reported while resume is off is stored anyway. |
| `enabled`, the phase, the files, and the audit row change in one commit. A failed commit leaves all of them. A tell whose outcome is unknown leaves the phase `Reconciling` and does not set a dirty bit beside it. | A settings commit fails and the files are already gone. A timeout sets a dirty bit the next reconcile misses. Two settings updates read the bit before either commits. |
| One pending entry per terminal. A save or a title is written only in a commit that writes that file. An unknown close writes that person's `Forget` pending and leaves the file. A refusal clears it. The commit that removes the file writes the audit with that person and clears the pending. A save at a newer generation clears an older program `Forget` and rewrites a `Title` pending, in that commit. It does not clear the person's close. A forget applies only when the committed generation is that generation or older. | A newer save is removed by an older pending forget. A title the helper has not taken back is dropped by the next save. A disable misses a save that never reached a file, because that save is still the one pending entry. A later end of an unknown close is audited as the gateway. |
| The generation a forget compares is the generation on the committed file. A restore commit sets that generation to the new helper's starting revision before the command is launched. | A program clear on a replacement helper leaves the file, because the file still carries the previous helper's generation and the new helper starts at revision 0. |
| Inventory, exit, thread end, resume, close, forget, title, settings, and deferred restore are inputs on the one queue. The reader only enqueues. Restore runs as one input through the launch. | A forget or a disable commits after a restore has re-read the file and before the command is launched. An exit is applied before the inventory that binds the row. A settings change runs while another settings change has not committed. |
| The restart path does not depend on a second lock or a side flag. The helper keeps the shells, the next server reattaches, and the save of a restored command and its first attach are the restore transition above. | A frame from the previous socket, or a second adoption, is not this phase. Those stay as they are. |

#### What stays on this pull request, and what waits

This pull request keeps the restart path on top of this phase: the helper keeps the shells, the next server reattaches, and a save and the first attach of a restored command are one transition. Audit rows stay on every commit this phase makes.

An unknown close keeps that person as the terminal's one `Forget` pending. A later end or inventory drop removes the file and writes the audit with that person, in the same commit that clears the pending. A confirmed refusal clears the pending and leaves the file.

One behavior waits for a follow-up pull request. It is not another flag.

- An explicit forget deletes only the revision the helper acknowledged. A save the helper accepted after that acknowledgement stays, even when this lane was inside the forget input and the helper's own revision moved during the ask.

Until [#1808](https://github.com/nessalabs/nessa-agent/issues/1808), a forget commit removes the generation it read when that input started. That gap is accepted here so this pull request does not keep patching it. #1808 is that follow-up.

#### Review of this plan

Brief: treat the lane, the one record, and the one queue as the only writers of a terminal's lifecycle and resume. Try to find an ordering of inventory, exit, close, enable, disable, save, forget, title, and an unknown helper outcome where two owners still disagree, or where a failed commit changes the record. [#1808](https://github.com/nessalabs/nessa-agent/issues/1808) is in scope only as the gap below, not as work this pull request still has to patch.

What the plan does not survive unless it is written this way:

- An input that arrives during a helper ask runs before that ask commits. The queue holds it. Running it on the reader's stack, or on a spawned task, is the old bug.
- The reader applies an exit, a thread end, or a resume itself. It only enqueues. Ready is published by the lane when the inventory input finishes, not by the reader when the hook returns.
- A failed commit updates the in-memory record anyway. The record changes only after the commit returns.
- An unknown close clears the pending intent before a later end or inventory drop. The intent stays, and that later input is the one that writes the person's audit.
- A snapshot queued behind a rename rolls the committed title back. The file title and the row title stay together.
- One pending entry cannot record a failed save and a title correction as two debts. A failed commit records neither.
- An explicit forget still removes the generation it read. A save the helper accepted that this lane never committed stays in [#1808](https://github.com/nessalabs/nessa-agent/issues/1808). A save this lane did queue during the ask is the next input, after the forget.
- Gateway stopping stays out of the phase. It does not become `Off` and does not delete files.

The plan stands with those called out. It does not stand if inventory is still a spawned task, if the close-claim map still decides an end, or if enable writes `enabled` without writing `On` in that same commit.

The record is a session the pump can still serve. When the pump thread
leaves `drive`, the record is removed before `ThreadEnded` is sent, and
it is removed even when that send has no reader. The next inventory does
not describe the id, so adopt does not bind it again. A program exit is
not that. `drive` records the exit and keeps looping, and the pump still
serves the retained screen, so the record stays and the next inventory
still describes it.

The server applies one completed snapshot once. The reader enqueues that
snapshot and keeps reading. The lane binds those rows, asks retention,
and publishes ready before it reads the next input, so a later exit is
handled after the row exists. The call that was waiting for ready does not
read that snapshot again. `wait_ready` is the answer that call needs
before `resume_saved`. A pump that ends in the gap is already off the
list; reading the cache would `bind` the id a second time, and the row
would count as open with no pump behind it. The cache stays for a
later snapshot. `ThreadEnded` drops the id from it before the hub drops
the row, so a later adoption cannot `bind` a pump that has ended.
`bind` does not register an id a completed inventory no longer
contains. A later snapshot is a new hook call, and it reconciles. An
engine that never calls the hook is applied by that waiting call, once.

A resume notification is the record's transition, not a second log.
For each session, the order of resume notifications on the outgoing
control queue, including the resume state inside a snapshot, is the
order of resume transitions on the helper record. The records lock is
held from the change through the enqueue of the notification that
matches it. A later forget cannot be queued, and a snapshot cannot be
taken, until that enqueue has happened. The same hold covers an exit,
a program status, and a pump thread ending. The lock is not held across
a socket write. Enqueueing on the outbox is not a socket write. The
records lock is taken before the link-slot lock, including when a
snapshot is published.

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
| H20 | Detached | Save, forget, status, or exit | Detached | The helper record changes. Nothing is queued on a socket that has no reader |
| H21 | Detached | Next server accepts | Starting | `Ready`, then snapshot pages, then the outbox. A later event follows the snapshot |
| H22 | Starting, last inventory page | Rows registered | Ready | A described id is a row before the next frame is read. An omitted id is held and is not started. `resume_saved` has not run yet |
| H23 | Ready, socket dropped, same server | Inventory complete | Ready | Views this server still has are attached again. A row that already existed is reconciled from the snapshot before ready is signaled, including a program status the record cleared. A started row the snapshot neither describes nor omits is gone. The replacement socket has its own epoch. A failure or a frame from the socket that dropped does not mark the replacement dead and is not accepted |
| H24 | Ready, or the socket is being replaced | Person closes a session | Row stays, or the row is gone | The row is gone only after the helper record no longer has the session. A close the record did not take fails and leaves the row |
| H25 | Ready, program has a saved command | Person forgets it | File stays, or the file is gone | The file is removed only after the helper record says `Forgotten`, in the person's transaction. That acknowledgement is not a program report. A failed file commit leaves the file and writes no audit. A forget the record did not take leaves the file |
| H26 | Session starting | The program exits before the pump is stored | Exited on the record | The snapshot says exited. Storing the pump does not put `Running` back |
| H27 | Running | The size owner's fit changes | Running | The helper writes `spec.size` and resizes the PTY in that step. A fit the pump cannot take leaves the recorded size. The next snapshot carries the recorded size |
| H28 | Running, or the session is still on the record | The person renames it | The title is the new one, or it is unchanged | The helper writes `identity.title` before the server changes the row or the saved file. A rename the record did not take leaves both. The next snapshot carries the title the record holds |
| H29 | Ready, saved commands, some sessions still on the helper | Resume is turned off | The settings are off and the files are gone, or both are unchanged | The helper accepts `Retain(false)` before the settings, the files, and the audit row commit. A refusal or a timeout leaves the settings on and the files in place. The helper going away does the same and marks retention dirty |
| H30 | Running | The person pastes | Running, and the paste was queued, or the call failed | Every frame is queued in order. A paste that fits in the data queue is queued entirely or not at all. A full queue waits for room, bounded by the same open wait, except on a current-thread runtime worker, which rejects instead of waiting. A wait that ends without room fails the call. A closed writer fails the call |
| H31 | Ready, the stored enabled bit may not match the helper | A program saves, or the socket returns | The helper's retention matches the stored bit | While the helper has recorded that retention is off, a save does not become `Saved`. Settings change only after the helper accepts the new bit. On the next connection that stored bit is written whether it is on or off. An off write forgets a save recorded before it |
| H32 | Running, the data queue is full | Attach, detach, resize, or history | The frame is queued, or the call fails | The output destination is registered before `Attach` can be taken, and removed if the frame is not queued. The hub's view and the cached size change only after the call succeeds. A full queue waits for room, bounded by the same open wait, except on a current-thread runtime worker, which rejects. The wait does not hold the supervisor lock. A rejected resize leaves the cached size, so the same fit is sent again. The frame stays behind input already queued |
| H33 | Running, the view cannot take a frame | The data queue is also full | The helper is asked to redraw | The redraw request is sent on the control queue. A full data queue does not drop it. If the writer is gone, the request stays until a writer can take it |
| H34 | Running | The pump thread leaves `drive` | The record is gone | The next inventory does not describe the id, including when `ThreadEnded` cannot be delivered. Adopt does not bind that id again. A close had already removed the record |
| H35 | Running | The program exits and the pump keeps serving the screen | Exited on the record | The next inventory describes the exit. The pump is still there. Resume does not start that program again |
| H36 | Desktop runtime prepare | Terminals are enabled, or they are not | The staged executable list is what signing and validation see | The helper is on that list only when it was copied. It is signed without Node's JIT entitlements. A prepare that did not copy it does not sign or validate it |
| H37 | Running, a save is on the record and its notification is not yet queued | Forget, or retention is turned off | Forgotten. The queued notifications follow the record | The save is queued before the records lock is released, so the forget cannot be queued ahead of it. The next inventory says Forgotten. A `Saved` notification is not delivered after that forget |
| H38 | Starting, the hook has registered the snapshot, and the call waiting for ready has not continued | The pump thread ends | The row stays gone | `ThreadEnded` drops the cached id and the hub row before that call continues. The call does not adopt the snapshot again, so `bind` does not register the id. The row is not open. The next inventory does not describe it. An engine that never called the hook is adopted by that call, once |
| H39 | Running, or starting, a close, a forget, a rename, or an open is in a transaction | The helper accepts, refuses, times out, or goes away | The mirror matches the accept, or it is unchanged | One transaction per terminal, including the open that reserves and starts it. Another thread's close waits until that open commits. The helper is asked inside the transaction, so commit order is the order the helper sees. The acknowledgement names that waiter. The title and the saved file change only to the accepted title, and a file commit that fails is not success: the helper is asked for the previous title. A snapshot does not write the size or the title while the transaction holds the terminal |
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
| A fact the helper has recorded is in the snapshot or in a frame after `Ready`, and the row exists before that frame is read. | The record change and its notification are enqueued before the records lock is released. The outbox is published only after `Ready` and the snapshot are queued, and that publish holds the records lock until those pages are queued. The reader registers rows before it signals ready and before it reads the next frame. A resume command the helper was not told about does not clear one the server kept. A recorded forget does. |
| Resume notifications for a session follow that session's record, including the resume state in a snapshot. | The records lock is held from the resume change through the enqueue of the matching notification. A snapshot takes the records lock before the link-slot lock and enqueues its pages before releasing the records lock. The link slot is never taken before the records lock. The records lock is not held across a socket write. |
| A close or a forget the helper record did not take is not success. | The server drops a row only after the record drops the session, or when the snapshot no longer has that id. The server removes a saved file for a live session only after the record says `Forgotten`, including when resume is turned off for every retained session. A saved program that is not a helper session has no record to update. The record exists before the session thread can report, and a later pump store does not mark it running. |
| A paste is delivered in order or it is not success. | Input frames are queued together when they fit in the data queue. A later frame is not queued after an earlier one was dropped. The call fails when the writer is closed or the frames were not queued. A multi-thread runtime waits off the worker, bounded by the open wait. A current-thread runtime worker rejects instead of waiting. |
| A save while retention is off does not come back. | The helper stores whether retention is on. While it is off, a save does not become `Saved`, and turning it off forgets the `Saved` records it already has. The server commits settings only after the helper accepts the bit. A refusal leaves the stored bit. On the next connection the stored bit is written whether it is on or off. |
| A described session's program status is the helper record's, including when it is empty. | Reconciling a running row copies `program_status` whether or not it is present. An empty value clears the status the hub was showing. |
| A data-queue frame the caller treats as done is queued, or the call fails. | Attach, detach, resize, history, and input wait for a slot on the data queue, bounded by the open wait, off a multi-thread worker. A current-thread worker rejects instead of waiting. The output destination is registered before `Attach` can be taken by the writer, and removed if the frame is not queued. The hub's view and the cached size change only after the call succeeds. A rejected resize leaves the cached size, so the same fit is sent again. Those frames stay behind input already queued. The supervisor lock is not held while waiting for room. |
| A redraw request is kept until the helper can receive it. | When a view cannot take a frame, `Saturated` is sent on the control queue. A full data queue does not drop it. If the writer is gone, the request stays on the session until a writer can take it. |
| The snapshot's size and title are the ones the helper last recorded. | `Resize` writes `spec.size` when the pump takes it. `Rename` writes `identity.title` before `Renamed`. Inventory copies `spec`. A new row and a row reconciled from the snapshot take that size and that title. |
| One transaction per fact, and the helper sees the commit order. | Gateway transactions cover settings, retention, and adoption. Terminal transactions cover open, title, size, attach, close, and forget. The helper is asked before the transaction commits, and the next transaction on that scope waits. The mirror and the saved files change only on accept, together with the audit row. Refusal, timeout, and a failed audit roll back or leave one gap. A close is not success while the saved file remains. The helper going away leaves the mirror and marks retention dirty. A title the file did not keep is written back on the next inventory, inside the terminal transaction, and only when that saved generation is still the one to restore. |
| A newer save is not removed by an older forget, and a failed commit does not leave the copies diverged without a gap. | The file stores the helper revision it was written for. A forget applies only when the file generation is that revision or older. A save whose commit fails records a Save gap and reconcile writes it while the file is still behind. Forget, title, and save gaps are one list. The audit of a person's close or forget names that person. An unknown close keeps that initiator until the session ends or the next inventory drops the row. An explicit forget deletes only the revision the helper acknowledged. |
| A rename the helper record did not take is not success. | The terminal transaction changes the row and the saved file only after `Renamed`, and only to the title that acknowledgement carries. A second rename does not enter the helper until the first commits. A close and a forget are the same scope. A request that times out leaves the mirror. An engine with no helper record reports success, as a close with no record does. |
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
- **Treat a missing saved file as a forget.** A save the helper recorded
  while the server was away has no file yet. The next snapshot would
  delete that command. `Forgotten` is the forget. An absent file is not.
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
- **A helper revision.** The revision comes back after the server has
  already chosen what to send from a stale read, and the mirror can
  commit the loser. It is a second order beside the order the
  transaction already imposed by not starting the next send until the
  first one finished. Reconnect still needs the stored desire, which a
  revision on one rename does not remember.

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

Review this decision, the state table, and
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
close or a forget that succeeds while the helper record still has the
old life or the old resume command, a started row the snapshot no longer
has, and an exit that lands before the pump is stored and is then
published as running. Also try to falsify a resize the pump applied
while the next snapshot still carries the size from open, a rename the
row shows while the next snapshot still carries the title from open, and
a terminals image whose final stage has `nessa` and not the helper beside
it. Also try to falsify resume turned off and then on, whose next
snapshot recreates a file the record was asked to forget, and a paste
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
inventory. Also try to falsify a save whose notification is queued
after the forget that passed that save on the record, including when
retention turning off forgets every saved session, and a snapshot whose
resume state is older than a notification already queued. Also try to
falsify a pump that ends after the inventory hook has registered its
row and before the call waiting for ready continues, so that call
adopts the cached snapshot and the row comes back with no pump. The
state model does not check that second adopt. Also try to falsify two
renames of one terminal whose helper calls overlap, or whose later
title loses to the earlier call, or a snapshot that writes the title
or the size while that terminal's transaction is in progress. Also try
to falsify two settings updates whose stored bit does not match the
helper, a refused or timed-out tell that still changes the stored
settings or the files, an audit write that fails and still leaves the
new settings, and a reconnect that skips `Retain` because the stored
bit is on while the helper has retention off. A read of helper-facing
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
