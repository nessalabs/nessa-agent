# Notes on the desktop host modules

What the opening comments of these modules explained and no other page did. Each
section was moved here when the comments left the source (#1518); the code and its
tests are what holds.

## `src-tauri/src/agent_credentials/mod.rs`

Saving credentials that Nessa supplies to explicitly supported local agents.

```text
trusted host command ──▶ application::save_api_key
                              │
         CredentialSaveTargets canonical destination
                    ║ full-target match
         AgentCredentialStore claimed destination
                              │
                 correlation allocated
                              │
                  intent audit acknowledged
                              │
                              ▼
                  AgentCredentialStore effect
                              │
                              ▼
                     correlated outcome audit
```
Arrows show the effect order owned by the application use case. The
independently injected `CredentialSaveTargets` authority derives the exact
canonical destination from the durable namespace. The application compares
every target field with the credential effect adapter's claim before it
allocates a correlation, records an intent, or touches the keychain. The
target authority, store, correlation source, and audit sink are
application-owned ports supplied by infrastructure at composition. The
outcome keeps confirmed, refused, and uncertain store effects distinct from
whether its audit delivery succeeded.

## `src-tauri/src/attachments/content_type/linux.rs`

Linux: the shared-mime-info answer, through `xdg-mime`.

`xdg-mime query filetype` is the desktop's own answer for a path. It reads
the file's contents as well as its name — shared-mime-info is a database of
magic numbers, not a table of extensions — so a PNG named `.txt` is still a
PNG, and a format packaged after this build shipped is still known as soon
as the person's distribution updates its database.

A subprocess rather than a library binding because a binding is not what is
already in the tree: `xdg-utils` is on every desktop that can put a file
picker on screen, the host already reaches for `xdg-open` the same way (see
`platform/linux`), and the alternative is a new C dependency for one string.
It is a process spawn, so it is slow in the way a process is slow — which is
why it happens inside the host's deadline along with the `stat`, and why the
adapter answers with the empty string rather than an error when the command
is missing, refuses, or is not on this machine's `PATH` at all.

Untested, and it cannot usefully be otherwise: the answer is whatever
shared-mime-info this machine has installed, so a test could only assert
this machine's configuration back at itself.

## `src-tauri/src/attachments/content_type/macos.rs`

macOS: the path's Uniform Type Identifier, as its preferred MIME type.

`NSURLContentTypeKey` is the filesystem's own answer for a path — Launch
Services consults the file, its extension, and anything the volume records
about it, which is more than an extension and is current in a way a table
compiled into Nessa can never be. It answers with a `UTType`, and a
`UTType`'s `preferredMIMEType` is the same string a browser would have put
in `File.type` for the same file. That is the whole point: a file dropped
into the panel and the same file picked through the host now arrive with the
same type, so they take the same route.

A type macOS knows and has no MIME name for — a private UTI, a bundle —
answers `nil`, and this reports that as the empty string. So does a path
that is not text, a URL the framework would not describe, and a value that
is not a `UTType` after all. Never a guess: see the module header above.

Untested, and it cannot usefully be otherwise. The answer is whatever Launch
Services has been told about this particular machine's installed
applications, so a test could only assert this machine's configuration back
at itself.

## `src-tauri/src/attachments/mod.rs`

Choosing files to attach, by the path the operating system knows them by —
and reading one of them back when the panel needs what is inside it.

The webview cannot see the filesystem, and a file it reads through a browser
file input arrives as bytes with a name and nothing else — no path, so
nothing an agent running on this machine could open for itself. This is the
other way round: the host puts the operating system's own picker on screen
and hands the page back the absolute path of everything the person chose.

```text
  composition ──file_picker──────▶ FilePicker ──────┐
              ──chosen_files──────▶ ChosenFiles ────┤
              ──content_types─────▶ ContentTypes ───┤
              ──attachment_tickets▶ AttachmentTickets
              ──readiness─────────▶ Readiness ──────┤
              ──drag_board────────▶ DragBoard ──────┤
                                                    │
  panel ──choose_attachment_files──▶ chosen_attachments ──┐
  OS   ──drag/drop events──────────▶ dropped_on_panel ────┤
                                                    │     └▶ describe_each
  panel ──read_attachment_bytes────▶ redeemed_bytes ──▶ attachment_bytes
                                                    │            │
                                       ChosenFile ◀──┴──▶ Vec<u8>│
                                                    │            │
                                           FileNotAttached ◀─────┘
```
An arrow means "constructs" or "hands to". The ports are the only things
here that touch the world: everything the page is told is decided by
`choosing::attachment` and `reading::attachment_bytes`, which take a
path and what the outside said about it as parameters and reach for nothing.

**Two ways in, one description**

A file chosen with `+` and a file dropped on the panel are the same thing by
the time the page sees it: both are a `ChosenFile` with a path, a type and a
ticket, and both are produced by `choosing::describe_each` — one loop
asking the same outside things in the same order. Two loops would be two
chances to disagree about what an image is, and that disagreement is the
defect this feature has already had once.

The drop half exists in this crate rather than in the page because
`dragDropEnabled` is on, which is the only way a dropped file's path can be
known and which costs the webview *every* HTML5 drag event rather than only
the ones carrying files. So the host also reads the drag pasteboard for a
drag of text or of a web-page image (`dragged`), walks a dropped folder
under bounds, and tells the panel when a drag is overhead so the drop target
can still be drawn. `dropping` carries the vendored lines that settle it.

**Both gestures name themselves**

An attach can finish three quarters of a minute after the gesture that
started it, and by then the open tab is no evidence of which draft it
belongs to. So each gesture is named — `batch::Batch::next` mints it and
`readiness::Announce::began` says it, a drop when it lands and a `+`
selection the moment the picker's answer comes back — and everything
afterwards carries that name: each waiting file's identity, and the
`Dropped` the panel is finally handed.

The name is a type with a private field, minted in one place, so no answer
can be built without one. See `batch` for what that does and does not
guarantee.

Both, and they are worth saying together, because for a while only the drop
said it. A `+` selection of two placeholders describes them one after
another, so the second could be announced long after somebody had moved on,
and its tile landed on a draft the file was never going to join and blocked
*that* draft's send. It was the same defect the drop had already been fixed
for, living on the other gesture.

Two of a drop's three answers land on a draft — the files and the refusal —
and both are routed by the name, which travels back on the `Dropped`. The
third is dragged text, which goes to the focused composer and names no
draft; that is why a drag carrying no paths is never announced at all, and
why the name it is nonetheless given is never looked up. See
`dropping::attach_begun_by`.

A `+` differs in what needs the name: the page captures the draft at the
press and passes a request ID with the picker command, then uses that
captured destination for the files. The host carries the same ID into its
batch and readiness events, so overlapping picks do not need invocation or
delivery order to agree. Drops still receive host-minted batch names.

**Ports, and why each is its own**

`FilePicker` is a window the person interacts with: it takes as long as
they take, and its answer is a choice. `ChosenFiles` is the filesystem
being asked about a path that has *already* been chosen, and it fails for
its own reasons — a file deleted, unmounted or made unreadable between the
click and the read. Folding those together would mean a substitute could
only pair a choice with a working filesystem, and the case worth testing
most — a path the picker returned and the filesystem then refused — could
not be written at all.

Asking for a chosen file's kind and length and asking for its contents are
not two kinds of outside thing, though, so they are two questions on one
port rather than a port each. They are the same filesystem, asked about the
same path, at the same moment, failing in the same ways. It also keeps the
substitute honest: a file whose length and contents *disagree* is one double
answering two questions, and cannot be written at all if two doubles are
free to be inconsistent by construction.

`ContentTypes` is the platform's type database rather than the filesystem
— a framework call on macOS, a subprocess on Linux, nothing at all
elsewhere. It does not fail; it shrugs, answering with the empty string. See
`content_type` for the full argument and for which platforms have a real
implementation.

`AttachmentTickets` is the host's own memory of what a person chose, and
the reason the panel can no longer name a path to read. See `tickets`.

`Readiness` is not one outside thing but a choice between several. A file
a cloud service is keeping answers a `stat` with a real name, type and
length and has nothing behind it, and who can do something about that
depends on which service is keeping it. It is a list of handlers, each
claiming the files it knows how to fetch, and it dispatches on the *state*
the file is in rather than on its type — the type decides the route and
must go on deciding only that. See `readiness`.

`DragBoard` is the drag pasteboard, which is a different outside thing
from the filesystem and has to be read at a different moment: when the drag
*enters*, because the session's payload is gone by the time Tauri's drop
event reaches a handler. See `dragged`.

**The rules the whole thing rests on**

**A file Nessa cannot carry faithfully is refused here, with a reason,
rather than sent hopefully.** A path that is not valid UTF-8 is a real case
on macOS and Linux, where a path is bytes; it is never lossily converted and
passed off as a path, and it is never quietly dropped from the answer
either. One unusable file refuses the whole selection, because a person who
chose five files and silently got four has been told nothing about the
fifth.

**What becomes of an attached file is decided by its type, never by the
gesture that attached it.** The host reports the platform's own content type
for every path it hands over, so a file picked here and the same file
dropped on the panel are the same call with the same answer. The panel's
extension table stays where it belongs: as the fallback for a platform with
no answer, not as a second source of truth.

**A path is not a capability.** `read_attachment_bytes` takes a one-shot
ticket, never a path, and the host resolves it. `ChosenFile.path` is still
in the answer — the panel sends it to the gateway, which is the whole
feature — but it has stopped being what authorises a read.

**The host never waits on the filesystem forever, and never waits on the
runtime's account.** Every `stat`, type lookup and read happens on a thread
of its own, under a deadline, because a named pipe never answers an `open`
and a stalled mount never answers a `stat`. This is the correction of a
claim an earlier version of this header made: the stalled-mount case was
handled only for a `stat` that *returned an error*. A `stat` that hangs was
not handled at all, and the whole panel hung with it — `+` disabled, every
send and drop refused, across every conversation, for as long as the file
took, which in one measurement was three minutes and forty-nine seconds.
Three things fix it, and all three are needed: the kind check refuses a pipe
before it is opened, the thread keeps the wait off the async runtime, and
the deadline covers the `stat` that hangs before any kind is known. See
`files`.

**What is not verified here, stated plainly**

Every adapter in this module is untested, and each for its own reason.

- The picker needs a window server and somebody to click it, so the plugin's
  callback, the cancellation it reports as `None`, and the `FilePath`
  conversion are exercised only by running the app.
- The filesystem adapter's `std::fs::metadata`, its `File::open` and its
  bounded `read_to_end` have no test of their own, so nothing here proves
  that a real `stat` and a real read of the same real path agree, or that
  the bound holds against a real file on a real disk.
- **The per-platform content-type adapters have no test and cannot usefully
  have one.** The macOS answer comes from Launch Services and the Linux
  answer from whatever shared-mime-info is installed, so a test could only
  assert the machine it runs on back at itself. Every other platform,
  Windows included, answers with the empty string by construction. What is
  tested is the normalising every answer passes through, and every way the
  panel reads the result.
- The ticket desk's adapter reads the clock and asks the operating system
  for randomness; nothing here tests that `getrandom` is random or that
  `Instant::now` advances.
- The drag pasteboard adapter reads AppKit and needs a drag in progress to
  read anything, so nothing here proves that what macOS puts on
  `NSPasteboardNameDrag` is what a browser would have put on a
  `DataTransfer`. What is tested is the remembering, the lifecycle that
  decides which drag a payload belongs to, and every way the panel turns a
  payload into an attachment or a paste.
- The iCloud adapter asks `NSFileManager` to start a download and polls a
  resource key; a test could only assert this machine's own iCloud account
  back at itself. What is tested is the loop around it — every outcome, the
  deadline, and what the panel is told at each end of the wait — against a
  substitute that answers the same three states.

What *is* tested is every way those answers are read, every refusal the
panel can be given, and the deadline itself — with an ask that never returns,
which is the same shape as the pipe that caused the bug. Behind a trait is
not tested.

The page never talks to the dialog plugin. It calls
`choose_attachment_files` and `read_attachment_bytes`, which are Nessa's
own commands, and the host calls the plugin — so `src-tauri/capabilities/`
grants the webview nothing new, exactly as it grants it nothing for
`install_update`.

## `src-tauri/src/attachments/refusal.rs`

Why nothing was attached, said once so every path says it the same way.

A variant rather than a sentence, for the same reason as
`crate::host::NotOpened`: the panel decides what to say and this decides
what happened, so rewording the screen cannot break a test and confusing two
refusals cannot pass one.

The reasons divide into three families, and the division is the point.
*The path* — a path that is not text, or names no file. *The file* — a
`stat` that failed, a thing that is not an ordinary file, a read that
failed, bytes past what the panel will hold, a filesystem that never
answered at all. *The ticket* — the one-shot token the picker minted was
never minted, has been spent, or has run out of time. A panel that cannot
tell "your file moved" from "you already read that" puts the wrong sentence
on screen and offers the wrong way out.

One rule binds the ticket family: a ticket refusal names no file. The whole
reason tickets exist is that a path is not something the webview may hand
back, so a refusal that answered "the ticket for /Users/dev/.ssh/id_ed25519
is unknown" would hand out by accident exactly what it was built to withhold.
`FileNotAttached::ticket_unknown` and its two siblings leave `shown` empty,
and the tests below hold them to it.

## `src-tauri/src/gateway/infrastructure/mod.rs`

`host_ownership` supplies the private service-label file lease for the macOS
application owner; its Unix lock/process tests also run on Linux. The lease
is distinct from the transaction reconciliation lock and is not unlinked.
Native background service adapters. The desktop composition root selects launchd
on macOS and the account's systemd user manager on Linux. macOS reconciliation
holds a service-label lock through retirement, replacement, and matching process
readiness. Failed installation preserves the desired registration for forward
recovery; it never rolls back or stops an unretired replacement. Its `control`
module owns private retirement exchange files, bounded health parsing, and
launchctl effects. Its `generation`
module reuses the published generation only for an equal unfenced definition;
changed or retired definitions receive a fresh random installation identity.
`staging` verifies and publishes private immutable runtime versions. A
generation that is already published is verified again before the service
changes. One that is not does not gate launchd: this registration prepares
the data directory and runs the bundled tree by absolute path. The copy
starts on a thread that keeps the service-label lock only after the attempt
has accepted the empty-cleanup `stage-runtime` plan. Surface readiness
returns at that Ready publish, before the copy. The staging thread then
holds the lock until `stage_runtime` returns. The attempt journals the
plan after its other effects and the copy's real result before its outcome,
and a later registration keeps the bundle path while the service answers as
this fingerprint and its definition names the bundle. A matched gateway is
reported ready before old versions are removed. A
failure after the early ready publish carries a strictly newer startup
revision. The copy clones the source tree with one `clonefile`, checks that
clone against the survey, then one thread seals each directory and each
file. A directory is set to `0700` and its extended attributes are removed
with the same normalization a file gets, before `sync_all`. A substituted
symlink refuses the attempt before that seal. A
filesystem that cannot clone copies one file at a time on that same single
thread. Progress counts a
file only after that sync returns, and the zero report is sent once the
file count is known, before `clonefile`. The host retains the latest
report and answers it to a bundled window that subscribes afterwards. The
report is a separate host event, not gateway startup. The digest runs
after each file has been sealed and synced; both finish before the
exclusive rename. Existing versions remain available across app
replacement.
Its `pruning` module then collects, under the same lock and only once a
gateway is up, the versions neither the new service, the loaded service, nor
an outstanding retirement can still need; it never fails registration.

```text
bundled windows -> commands authorization -> Gateway startup / endpoint / credential access
desktop window  -> commands authorization -> endpoint / credential access, once ready
Gateway -> native manager -> published runtime -> control -> launchd
                   -> unpublished runtime -> launchd on the bundle, staging after the accepted plan
                   -> systemd -> typed D-Bus jobs / pidfds
                   -> pruning -> superseded runtime versions
        -> reconciliation audit -> private atomic intent/outcome records
```
Arrows mean calls; commands translate the application-owned startup contract
and verify the caller's window for native gateway access: the bundled
surfaces may bring the gateway up, the desktop window only reads it once it
is ready (`GatewayReader`). Each native
manager adapter owns its background process lifetime.

## `src-tauri/src/platform/macos/desktop_viewport.rs`

Keeps the desktop window's `WKWebView` synced with its content view bounds
across resize, maximize, and full-screen transitions on macOS.

`WKWebView` renders out of process and anchors its last committed frame to
the view's top-left corner, clipped to the current bounds. During rapid
resizes, maximize/restore animations, or startup while the WebContent
process is still busy, AppKit and `WKWebView` can drift or miss the final
layout commit, leaving the native window background visible along the right
and bottom edges (when growing) or leaving centered content stuck at the
previous viewport's center (when shrinking).

Observing AppKit's window resize and transition notifications lets the host
reconcile `webview.frame()` against `contentView.bounds()` immediately and,
once a live resize or transition settles, kick WebKit's layout and dispatch
a DOM `resize` event on the next turn of the main queue.

## `src-tauri/src/platform/macos/live_resize.rs`

Forwards AppKit's live-resize notifications to the page.

The panel's border glow has to stay lit for the length of a resize drag,
and the page cannot work out for itself when one is running: on a
borderless resizable window macOS claims the frame before the webview sees
it, so no `pointerdown` ever arrives, and the page is handed no pointer
events at all until the gesture is over. What does arrive is a stream of
size events — but only while the size is actually changing, which a
west-only drag stops doing the moment the pointer moves vertically, and a
paused drag stops doing altogether. Every signal derivable in the page is
therefore a guess at something AppKit knows exactly.

So it is asked. `NSWindow` posts a notification either side of a live
resize, and those are forwarded verbatim. They also distinguish a drag from
a programmatic resize — the tray re-fitting the panel as it is summoned —
which no amount of counting size events reliably does.

## `src-tauri/src/platform/macos/traffic_lights.rs`

The desktop window's traffic lights, centred on the titlebar row.

The page draws its titlebar controls (the sidebar toggle, Back, Forward)
on a row whose centre is `ROW_CENTRE` below the window's top
(`--desktop-titlebar-height` in `src/desktop/styles.css`, halved). The
native buttons have to sit on that same line. The page's zoom scales its
row and not the native buttons, so the line is `row_centre`: the row's
centre at the zoom the host last applied (`set_zoom`).

Tauri's `trafficLightPosition` cannot hold them there. It grows the
titlebar container by a fixed offset and leaves each button where AppKit
put it inside, so where the buttons land depends on AppKit's own titlebar
layout: an offset tuned on one macOS release puts them on another line
after an update redraws the buttons.

So this module is the one owner of their placement, and it places them by
their centre, measured from the buttons themselves: whatever size and
offset a release gives them, their middle is put on the row's. AppKit
moves them back to its own spot whenever it lays the titlebar out, and
sometimes says nothing (a title change moves them with no layout and no
frame-change notice). So rather than wait to be told, it checks them each
time the main run loop is about to sleep, after AppKit's work for that turn
and before the screen is drawn, and moves only a button that is off the
row. The titlebar's frame changes and the window events relayout follows
place them at once too.
`tauri.conf.json` names no `trafficLightPosition`, so nothing else moves
them.

Nothing here knows about Tauri, so `tests/traffic_lights.rs` drives it on a
plain `NSWindow` (`window_controls.rs` is the Tauri side).

## `src-tauri/src/saving/mod.rs`

Saving a file the page hands over: the host's save dialog, and the host's
own write, one bounded part at a time.

The page holds a file's verified bytes — one an agent published into a
conversation — and the person asks to keep it. A webview cannot do that
itself here: WKWebView cancels a download nobody handles and WebKitGTK has
no handler either, and the link policy refuses the `blob:` URL a download
would follow (`crate::links`), which is also why the page carries no
`<a download>` at all. So the page asks the host to save, suggesting a
name; the host asks the person where, in the operating system's own
dialog; and the page sends the bytes in parts the host writes there.

```text
page ──save_file_begin{name}──▶ suggested_name ─▶ save dialog
     ◀── {state: cancelled} | {state: open, token} ─┘   (temporary file created beside the choice)
page ──save_file_part(≤ 1 MiB, x-nessa-save-token)──▶ appended, whole ≤ 64 MiB
page ──save_file_finish{token}──▶ synced, renamed over the chosen path
page ──save_file_abort{token}───▶ temporary file removed
         idle > LONGEST_IDLE ───▶ temporary file removed, token gone
```

Parts, rather than one body, because a call is bounded only if what it
carries is: under the webview's `postMessage` fallback a raw body travels
as a JSON array of one number per byte, which the IPC layer has already
parsed before any check here runs. A part of `LARGEST_PART_BYTES` keeps
that array, and the copy each call makes, bounded; the whole is held to
`LARGEST_SAVED_BYTES` as it grows (`sessions`).

The page names no path, and learns none: the dialog's answer stays in the
host, and the page holds only a token. The name is the agent's, so it is
cleaned before the dialog suggests it (`rule::suggested_name`), and the
person has the last word on it. The webview is granted nothing new by
this: the commands are Nessa's own, and the host calls the dialog plugin.

## `src-tauri/src/test_executable.rs`

Putting a script a test is about to run on disk, without `ETXTBSY`.

Linux refuses to `execve` a file that any process has open for writing:
`ETXTBSY`, "Text file busy". Writing a script with `fs::write` and then
running it looks safe, because the write's descriptor is closed before the
call returns. But a test binary runs many tests on many threads. While one
thread holds that descriptor, another thread's `Command::spawn` forks; the
child gets a copy of the whole descriptor table, and the copy stays open
until that child reaches its own `execve`, where close-on-exec drops it. For
that window the script is open for writing in a process nobody was thinking
about, and any test that runs its own script then fails to start it. Which
test fails depends on which forks happen to overlap, so a different one
fails on each run. It is the shape Go carries `ForkLock` for.

Retrying the exec would make that rarer. `install` makes it unreachable:
the text is written to a sibling file that is never run, and `cp` puts the
runnable copy in place. Only `cp` ever opens that copy for writing, in its
own process, and its exit is waited for, so no fork of the test binary can
hold a writer on it, and nothing writes it again afterwards. The same window
over the text file means nothing, because the text file is never run.
