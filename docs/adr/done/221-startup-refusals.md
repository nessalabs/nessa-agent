# 221. Nessa handles a startup refusal itself, or says so in plain words

## Purpose

Nessa is for people who are not technical. When startup meets something it must
refuse, such as a file others can read or an old gateway that will not step
aside, Nessa either fixes it itself and records what it did, or shows one plain
sentence with **Try again**. It never crashes to enforce a rule and never shows a
spinner for something that has already failed. This record settles the three
decisions [#221](https://github.com/nessalabs/nessa-agent/issues/221) left open:
the one exception to "unsafe files are never repaired", why an old gateway can
refuse to retire, and what the host does about each reason.

- **Date:** 2026-09-26
- **Status:** accepted
- **Issue:** [#221](https://github.com/nessalabs/nessa-agent/issues/221)

## Context

On 2026-09-26 one installed Mac hit three startup failures in a row (#221 has
the full account):

1. `settings.json` was `0644`. `nessa-local-storage` refuses it, `assemble`
   returned the error through Tauri's `setup` hook, Tauri panicked inside
   `applicationDidFinishLaunching`, and the process aborted.
2. The old gateway refused to retire because its conversation directory had
   been moved to the Trash, so it could not record that it stopped its agents.
   `result.json` said why only as a debug string. The host failed startup, and
   the panel, which never reads the startup state, said "Connecting to the
   gateway…" forever.
3. The macOS journal reader refused the records the macOS writer had just
   written (fixed in the first commit of this change).

Each refusal was correct. What was wrong is what happened next. The binding
constraint is that the person cannot be asked to judge Nessa's internals, so
every refusal must end in one of three places: Nessa handles it, Nessa asks
about the person's own work, or Nessa shows a plain failure with a way to try
again.

## Decision

### Startup warm-up verification (#648)

Launch-history evidence and current process liveness answer different questions.
The composition fixture retains each launch record after its process exits.
Its proactive warm-up test requires that history and the existing typed
completion record for the actual configured runtime, after cleanup settles;
conversation tests still require a live launch. History alone cannot establish
successful initialization, session configuration or close.

| Observation or ordering | Verification result |
| --- | --- |
| Startup warm-up launches and closes before the first watcher scan | Recorded observation accepts persistent history; the warm-up's exact runtime completion record and released ownership establish success |
| No launch history, or fewer records than required | Neither Recorded nor Live observation accepts the missing evidence |
| Only an already completed process has history | Recorded observation accepts it; Live observation refuses it |
| Completed and live process histories meet the required count | Live observation selects the live PID, preserving conversation tests' liveness requirement |
| Wrapper writes history then exits before ACP initialization | After cleanup settles, history exists but the typed completion port remains false; the proactive success test must refuse this outcome |

### 1. Setup always opens a window

`HostDependencies::assemble` and the plugin registrations in `setup` return a
typed `StartupRefusal` instead of an error. `setup` then manages
`HostStartup::Refused`, shows the main window, and does nothing else: no
gateway, no tray, no shortcuts. The page asks `host_startup` first and, when
refused, shows the calm startup screen: *"Nessa can't start."*, the
copyable code `STARTUP_HOST`, and Restart and Quit as icon actions. The
technical reason is written to the log. The panel joins the taskbar, since
there is no tray. The commands that
need `HostDependencies` stay registered; the refused page never mounts anything
that calls them, and if one were called it would answer that its state is not
there rather than panic.

### 2. One narrow repair: shared read on a private file

`nessa-local-storage` gains `find_shared_read`. It opens the object without
following a final symlink and checks it with `fstat`; a repairable one comes
back held open, and `SharedReadCandidate::tighten` changes that same descriptor
with `fchmod`, so nothing can be swapped in between the check, the record, and
the change:

| Found | Action |
| --- | --- |
| Already private (`mode & 0o077 == 0`), owned by us | Nothing to repair |
| Owned by us, no group or other **write** bit, others can read or search; a regular file with one link, or a directory | Record intent, `fchmod` to `mode & 0o700`, record outcome |
| Group or other can **write** | Refused: the contents may not be ours |
| Owned by another user, a symlink, a hard-linked file, or another file type | Refused |

Nessa has no OS identity of its own; it runs as the person. "Owned by the
current user and writable only by them" is therefore the strongest fact the OS
can give, and the existing check already trusts that user. The repair closes
confidentiality and never widens who is trusted. A "written by Nessa only" rule
would need a signature or recorded identity that any process running as the
person could forge.

The settings adapter, shared by `settings.json` and `shortcuts.json`, repairs
the config directory before each read when it is shared, and repairs the file
only after its read was refused as unsafe, then reads once more. Reading never
depended on the directory, so a directory that cannot be repaired is left as it
was and the read goes ahead as before. Each repair is written to
`<config root>/local-storage-repairs/` before and after the change: target,
mode before and after, cause `shared_read`, initiator `desktop_host`. If the
intent record cannot be written, nothing is changed and the read stays refused.
If the change is made but its outcome cannot be recorded, the repair is not
confirmed and this read stays refused; the next read finds the file private.
Repairs in one process run one at a time, so two reads never record the same
change. The records go through an audit port, as the credential-save audit's
do, and carry no clock of their own, as that audit's records do not.
Anything else unsafe stays refused, and for the gateway's section of
`settings.json` that means the "can't start" window, because guessing the
port, instance or data root could start a second gateway.

This is the only exception to "existing unsafe files are rejected, never
silently repaired". The crate documentation says so where it states the rule.

### 3. The startup projection names its step

`Starting` carries a step. The adapters report it through
`GatewayReconciliationProgress::step_started`:

| Step | Sentence the panel shows | macOS | Linux | Longest wait inside it |
| --- | --- | --- | --- | --- |
| `preparing` | Getting ready… | lock, status, staging | staging, unit files | 120 s lock; `launchctl` calls bounded |
| `replacing` | Finishing the last update… | retirement, unload | retirement, stop | 75 s acknowledgement, then 40 s for launchd to drop the old service (macOS) |
| `launching` | Starting… | bootstrap, readiness | start, readiness | 75 s, or 40 s to unload a refused bootstrap (macOS), 45 s (Linux) |

The waits are each step's own deadline. A `launchctl` call inside one, such as
a status poll during the retirement wait, can add up to its own bound, so a step
can take a few multiples of 30 s before it fails; it cannot run forever. Every `launchctl` call the registration makes is bounded
(30 s). A `bootstrap` ended at that bound is recorded as indeterminate, not
refused, because launchd may already have accepted it. Copying the
bundled runtime is local file I/O and is the one step without a timer. A step
that runs past its bound ends the attempt, and the attempt's settlement is what
moves the projection to `Failed`. The panel keeps no timers and makes no
guesses.

`Failed` keeps the host's technical message for its log. The panel's
connection notice and onboarding show *"Nessa can't start"* with **Try
again**, and onboarding's failure screen deliberately shows no diagnostic.
The refused-start window of §1 is the calm screen: the same sentence, a
copyable code, and icon actions, with the technical reason only in the log.
No failure reason is inferred from the message's text.

The panel subscribes to the startup projection the way onboarding does, through
one shared monitor, and shows it in the composer's connection notice, in place
of the session's own until startup is ready. A session that gave up while the
gateway was starting is retried once when startup becomes ready. The conversation
list's empty state no longer says "gateway".

### 4. The old gateway says why it will not retire

`result.json` gains `refusal` whenever `retired` is `false`:

| `refusal` | The gateway sets it when | The host does |
| --- | --- | --- |
| `data_missing` | its stops failed, but nothing it started still holds resources — no agent whose release the SDK has not confirmed or whose provider open is still in flight, whoever started it (`may_hold_provider_resources`), no unsettled or holding opening, no deletion whose process is still being stopped (the SDK's `cleanup_outstanding`), no warm-up scheduled, resolving or holding its agent, and admission drained — and its conversation directory no longer exists | Stops the old service itself after the history records `RetirementRefusedDataMissing`, then continues |
| `not_confirmed` | anything else: a stop that did not finish or was not confirmed, an admission that could not drain, or the retirement audit failing | Fails the attempt; **Try again** asks again |
| absent | the gateway predates this field | Same as `not_confirmed` |

`data_missing` is safe to act on because no agent or provider process the
gateway started is still running. The short sign-in probes (a bounded,
read-only `security` or `codex login status` call that exits on its own) are
not counted. That is read from the SDK's own cleanup fact, never from which error a
failed stop returned: an error's variant is a diagnostic, and a provider may call
an unconfirmed cleanup an `AuditFailure` while a released one can still fail. A
missing directory alone is not enough; a stop that did not release its resources
keeps the refusal `not_confirmed` whatever the disk says. Every source of doubt
counts as "may still hold": the SDK arms its cleanup fact only once an open
returns, so its one answer also counts every open still running, including
the ones its scheduler starts to recover on its own, and releases that count
only after arming what the open kept; the startup warm-ups, which own agents outside any
conversation, answer for themselves. A deletion is counted from before it is launched until whichever
cleanup owner holds what it launched confirms release, and every eraser must
answer `cleanup_outstanding` itself: the method has no default, so a binding
cannot claim "nothing outstanding" by omission. The rule leans one way on purpose: a wrong `not_confirmed` leaves
the person with **Try again**; a wrong `data_missing` could stop a process that
is still running. A managed runtime whose executable-use release fails keeps its
agent unconfirmed, so a gateway whose whole data root is gone may still answer
`not_confirmed`; that is the safe side, and a case to watch. The host syncs the result
before acting on it, as it does before acting on a success, and its own journal
records the stop: the failed retirement step, whose text names the refusal, the
plan `unload-unretirable-service`, its completion and observation, and the
outcome. A retired result carries no `refusal` key at all, so it is exactly what
earlier gateways and hosts wrote and read.

The history's fact order gains one path. When a managed gateway was running,
the first fact is either `RetirementAcknowledged` or
`RetirementRefusedDataMissing`, and `OldServiceUnloaded` follows either one.

Both adapters ask the same shared rule what an answer allows
(`gateway::infrastructure::retirement::stop_allowed_after`), so launchd and
systemd cannot disagree about it. They read a refusal's name through one rule
too (`refusal_read`): it counts only on a failed retirement the gateway admitted,
with a stop or audit failure and the gateway's own upgrade attribution, because
that is the only result the gateway writes a name on. Any other result that did
not retire is `not_confirmed` whatever it names. On macOS the stop is the unload plan
`unload-unretirable-service`; on Linux it is the ordinary `stop-systemd-unit`
step, and the failed `request-systemd-retirement` step's text names the refusal.
On both, a refusal is a durable answer rather than an unreadable result, so a
host attempt interrupted after one is closed by restart recovery instead of
being left unresolved.

The gateway that refused on 2026-09-26 predates `refusal`, so a host with this
change still reads it as `not_confirmed`. The names clear the refusal for every
gateway built from this change onward.

A gateway whose data is missing at retirement reports it. Nothing else changes
about a running gateway: it does not stop itself or report itself unhealthy,
because the retirement request is the only moment the host acts on the answer.

Retirement never refuses because a task is running. It stops running agents,
as it did before this change. Asking before an update interrupts someone's work
is a separate decision, not taken here.

## Alternatives considered

- **Keep crashing on a refused setup, but log better.** A person never sees the
  log. Rejected.
- **Show the file path and a `chmod` command.** It is correct, and useless to
  the people Nessa is for. Rejected.
- **Repair any unsafe file owned by the user.** A group- or world-writable file
  may hold someone else's contents. Rejected; only shared *read* is repaired.
- **Let the panel time out on its own.** A second owner of "how long is too
  long" (gate 13), and it cannot tell a slow step from a stuck one. Rejected.
- **Parse the old `cleanupError` string.** Gate 1. It also fails for every
  gateway that words its errors differently. Rejected; old gateways get
  `not_confirmed`.
- **Ask the person whether to stop an unretirable gateway.** They cannot judge
  it, and for `data_missing` there is nothing to protect. Rejected.
- **Decide `data_missing` from the stop's error variant** (`AuditFailure` alone
  meaning "cleanup done, only the record failed"). Tried first; review found
  both directions wrong — a provider can report unconfirmed cleanup as
  `AuditFailure`, and a released cleanup can come back as a combined failure.
  Rejected for the SDK's typed fact.
- **Have a gateway with missing data stop itself.** It would also stop a gateway
  whose data was restored a moment later, with nobody asking. Rejected.

## Consequences

- A refused setup is a window, not a crash report, and it carries the reason for
  whoever helps the person.
- The panel says what startup is doing and when it has failed.
- One old-gateway failure, the one that happened, clears itself. Every other
  refusal is still a plain failure with **Try again**. If people get stuck on
  `not_confirmed`, that is the signal to split it further.
- A downgraded host paired with a newer gateway that *refused* cannot parse
  `refusal` and waits out its 75 s timeout; a downgraded gateway reading such a
  stored result refuses it as evidence. Retired results are unchanged, so an
  ordinary upgrade or downgrade is unaffected. This is accepted: host and
  gateway ship together, and only a downgrade after a refusal pairs them this
  way.
- A new `refusal` value, or a new repair condition, needs its row here first.
