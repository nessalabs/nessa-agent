---
id: host-remote-host-install
title: Install a version on the host
kind: statechart
status: implemented
summary: nessa service on a remote Linux host stages a version, copies the data
  cold, swaps the current symlink and restarts the gateway under one flock, and
  rolls code and data back by renames. Every step that touches the data
  directory holds the namespace flock. status only reads; repair recognizes
  every point a crash can leave and converges. One writer per namespace.
parent: host-remote
sourceRevision: "ab964204686557dd3df41676e1fe45e08c6927dd"
sources:
  - crates/nessa-gateway-host/src/host_install/application/service.rs
  - crates/nessa-host-core/src/install/plan.rs
  - crates/nessa-gateway-host/src/host_install/infrastructure/files.rs
  - crates/nessa-gateway-host/src/host_install/infrastructure/systemd.rs
  - crates/nessa-gateway-host/src/env/namespace_lock.rs
  - crates/nessa-gateway-endpoint/src/infrastructure/listen_record.rs
  - crates/nessa-gateway-host/tests/host_install/service.rs
  - verification/eval/desktop/stories/host-service.ts
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Refused
    section: Who may change the install
  - diagram: 0
    node: Staging
    section: Staging and the pending fence
  - diagram: 0
    node: Checking
    section: Staging and the pending fence
  - diagram: 0
    node: Copying
    section: A cold copy before the new version starts
  - diagram: 0
    node: Swapping
    section: The namespace flock
  - diagram: 0
    node: HealthWait
    section: Health names the gateway
  - diagram: 0
    node: Aside
    section: Rolling back by renames
  - diagram: 0
    node: CopyIn
    section: Rolling back by renames
  - diagram: 0
    node: Repairing
    section: status reads, repair converges
  - diagram: 0
    node: Pruning
    section: What prune keeps
model:
  spec: tla/services/host/remote/HostInstall.tla
  config: tla/services/host/remote/HostInstall.cfg
  steps:
    Init: v1 runs on its own data, and an earlier run has staged and reserved v2,
      which never passes health; v3 does.
    Start: A call checks its machine and the desktop unit, takes the flock and
      begins its subcommand.
    StageUnpack: stage unpacks the bundle into a temp directory, or finds it already staged.
    StageRename: stage renames the unpacked directory into versions/.
    StageReserve: stage writes the version into pending and answers.
    ActCheck: activate checks its version is the one reserved and the link and data
      are at current, then drains the gateway, or answers busy.
    ActCopy: activate checks free space (else reopens and answers
      insufficient_space), stops the service, takes the namespace flock (else
      namespace_in_use) and copies the data cold.
    ActSwap: activate renames the current symlink to the target and releases the
      namespace flock, or the swap fails and the old version starts again.
    ActStart: activate starts the target, which migrates the data.
    ActHealth: activate waits for health from its own gateway at the target and
      commits, or goes to roll back.
    ActAside: activate stops the service, takes the namespace flock (else
      namespace_in_use) and renames the live data aside.
    ActRelink: activate points current back.
    ActCopyIn: activate renames the copy in as the live data and releases the
      namespace flock.
    ActBack: activate starts the old version and answers health_failed_rolled_back,
      or namespace_in_use when the desktop gateway got the namespace first.
    RepairAside: repair points current back; when the data needs work it first stops
      the service, takes the namespace flock (else namespace_in_use) and renames
      aside live data not at current's schema.
    RepairCopyIn: repair renames the copy in when there is no live data, and
      releases the namespace flock.
    RepairFix: repair starts or reopens the service.
    PruneDelete: prune removes every version it does not keep.
    Status: status reads and answers.
    DeskInstall: The Linux desktop app is installed on the same namespace, even
      while a call runs.
    DeskStart: The desktop gateway, or a hand-run nessa server, starts when it gets
      the namespace flock.
    Crash: A call is killed, or the machine reboots and one gateway gets the
      namespace.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T22:52:09.845Z
  config: tla/services/host/remote/HostInstall.cfg
  modelDigest: addc07abbefdd5c262635f406e7231d36a816861a833fad23c980dd2a98d3bc3
  states: 1589
  held:
    - TypeOK
    - CurrentStaged
    - PreviousKept
    - PendingKept
    - StagingKept
    - OneCall
    - OneWriter
    - DesktopManagedUntouched
    - DataStepsExclusive
    - SchemaMatches
    - DataKept
    - DrainOwned
    - RepairSettles
    - StatusReadOnly
    - ActivatedRuns
    - RollbackExact
  broke: []
  unchecked: []
---
# Install a version on the host

`nessa service` runs on the remote host, inside the installed runtime. The
laptop calls it over ssh; people use `nessa host ...` instead. It owns what the
install keeps under `~/.nessa/host/`:

- `versions/<version>-<digest8>/`, each an unpacked runtime;
- the `current` symlink, swapped with `rename(2)`;
- `state.json`, holding `{machine, current, previous, pending}`, also written
  by rename;
- `host.lock`, a `flock` every mutating subcommand takes first.

The gateway's data directory is `~/.nessa/host/data`, set by the unit as
`NESSA_DATA_DIR`, so the namespace is exactly the directory the install copies
and renames. It cannot be `~/.nessa` itself, which holds the install. A desktop
gateway on the same machine uses its own namespace; its unit file still makes
every change refuse `desktop_managed`. Beside the data directory the install
keeps `data.before`, the one cold copy taken before each update (a new update replaces it),
`data.failed-<version>`, live data a rollback set aside, and
`data/host-version`, the version that data was last made live for. A copy that is
renamed back first loses its store incarnation, so the next start names it anew: the
version that failed may have given out places and tokens for changes the copy doesn't
hold. Removing the file needs no room, so a full disk doesn't stop a rollback.

The gateway is a `systemd --user` unit (linger is required) whose
`ExecStart` runs `current/nessa server`. It runs whatever `current` named when
it last started, and starts again at boot. A version migrates the data to its
own schema when it starts; an older version cannot run on a newer schema. A
gateway refuses to start with no data directory, and every gateway takes an
exclusive flock on its namespace at startup, refusing `namespace_in_use`. The
drain lives in the gateway's memory, so any restart admits work again.

The unit sets `NESSA_SOCKET_DIR=%t/nessa` and `NESSA_PORT=0` (the desktop
Linux unit sets its socket directory under its own data root, because it
writes literal paths): the gateway's
unix socket sits in a 0700 directory, and its loopback TCP port is whatever
the kernel gives, since forwards target the socket and a fixed port on a
shared host can be taken by another user. The gateway writes the socket path
and port it actually bound to `<namespace>/run/listen.json` (R42), and
`nessa service status` reports them; no other process recomputes them. The
same record names the executable the gateway runs from: the gateway reads
its own path at start, because it makes itself non-dumpable, which hides
`/proc/<pid>/exe` from every other process of its user. A version counts as
serving only when `/health` answers with the record's process id and that
executable sits inside the version's directory. A
stale socket left by a dead gateway is unlinked only while holding the
namespace flock (R45), so a live gateway's socket is never removed.

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Idle
    Idle --> Refused: another machine, desktop-managed, or the flock is held
    Refused --> Idle
    Idle --> Staging: stage
    Staging --> Idle: renamed into versions and reserved in pending
    Idle --> Checking: activate
    Checking --> Idle: not the reserved version, or link or data not at current / refuse
    Checking --> Idle: work running / busy
    Checking --> Copying: drained
    Copying --> Idle: no room / reopened, insufficient_space
    Copying --> Idle: stopped, desktop gateway got the namespace / namespace_in_use
    Copying --> Swapping: stopped, namespace flock taken, data copied
    Swapping --> Idle: swap failed / flock released, old version started
    Swapping --> Starting: link names the target, flock released
    Starting --> HealthWait: target started and migrated, or refused namespace_in_use
    HealthWait --> Idle: own gateway at the target answers / commit, answer activated
    HealthWait --> Aside: no answer, or another gateway answered
    Aside --> Idle: stopped, desktop gateway got the namespace / namespace_in_use
    Aside --> Relinking: stopped, namespace flock taken, live data renamed aside
    Relinking --> CopyIn: current points back
    CopyIn --> StartingOld: copy renamed in, flock released
    StartingOld --> Idle: old version started / answer health_failed_rolled_back, or namespace_in_use
    Idle --> Repairing: repair
    Repairing --> Idle: committed current runs, open, on its own data / ok, or a typed failure
    Idle --> Pruning: prune
    Pruning --> Idle: kept current, previous, pending and the link
~~~

Every state but Idle and Refused holds `host.lock`; Swapping and Relinking
also hold the namespace flock, entered when the data is copied or renamed
aside and left once the copy is in. `status` is not drawn: it takes no flock
and changes nothing. A killed call, or a reboot, returns to
Idle with the host as the last durable step left it.

## Who may change the install

Each mutating subcommand (stage, activate, repair, prune, and the Cloud Box
drain and reopen) first checks three things, and refuses before changing
anything:

- `/etc/machine-id` against the machine `state.json` records. A home
  directory shared by two machines (NFS) is `shared_home`, because their
  flocks do not see each other.
- A desktop-managed gateway on the same namespace, found by its unit file
  (not only a running process). That is `desktop_managed`: the desktop app
  updates itself, so `nessa host update` and `remove --uninstall` refuse.
- The `flock` on `host.lock`, non-blocking: `locked` at once.

On one machine the flock alone keeps calls apart; across machines only the
machine check does. The desktop app may still be installed in the middle of a
call; the call finishes, and the namespace flock below keeps the two apart.

An ssh drop does not end a call. It ignores SIGHUP and SIGPIPE, finishes its
step under the flock, and writes its receipt under `~/.nessa/host/receipts/`.
A call still dies when it is killed or the machine reboots; the kernel then
drops its flock.

## Receipts record the transition

Every call that can change the host keeps one receipt, `<nonce>.json`, written
in two steps while it holds `host.lock`:

1. Before its first change: the operation, its arguments, who ran it (user,
   uid, and the ssh client address when there is one), and the host before
   (state, link, live data, copy, staged versions).
2. Before it releases the lock: the outcome (or refusal) and the host after.

A call refused before it gets the lock (`locked`, `shared_home`,
`desktop_managed`) still keeps a receipt naming what was asked. A receipt
never holds a secret: the minted credential and the login code are left out,
and a mint lists the credential ids it revoked. When the first write fails the
call changes nothing and answers `receipt_not_kept`; when the second fails the
change stands and the call answers `receipt_not_kept` too, so a receipt is never
missing in silence. The first write only creates: a nonce that already names
a receipt (a retry after a lost answer, or a second call racing the first) is
refused with `receipt_not_kept` and the receipt it names stays as it was. After a crash, the intent alone says which call was cut
short and what the host looked like before it. The model leaves receipts out
(they record the steps, they are not one of them); the service tests check
each part above, a crash at every step included.

## Saved before it is published

A rename makes a tree visible, not saved: a staged version or the cold copy
written by an unpacker or `cp` may still sit in the page cache when its rename
lands, and a reboot can leave the name with torn contents. So every tree is
flushed (each file and directory, children first) before its rename publishes
it, and the parent directory is flushed after. Removals flush their parent
too. The model holds this as `loose`: a tree renamed in before it was flushed,
which a reboot turns back into a partial version or a torn copy.

`nessa host add` also refuses `forwarding_disabled` (a real test forward to
a unix socket fails, which includes `AllowStreamLocalForwarding no`) and `linger_disabled` (with the `sudo loginctl enable-linger $USER`
command) before it changes anything; the model leaves them out because they
happen before the first `nessa service` call.

## Staging and the pending fence

stage unpacks into a private temp directory, renames it into `versions/`, and
only then writes the version into `pending`. A version named in `pending` is
always complete. Staging a version already in `versions/` only reserves it
again.

`pending` fences activate. An activate names the version it wants and goes on
only when that exact version-digest is in `pending`, staged, and both the
symlink and the live data are at the committed `current`. A newer stage
replaces `pending`, and a commit clears it, so an activate left from an earlier
run is refused. Data not at `current` means a rollback stopped halfway; copying
it would replace the only good copy, so activate asks for `repair` first.

### Example

Run A staged v2, then lost its connection before it could activate. Run B
stages v3 and activates it, and v3 migrates the data. A's activate for v2 now
arrives: `pending` no longer names v2, so it is refused. Without the fence, v2
would start on v3's data.

## A cold copy before the new version starts

With the gateway drained, activate checks free space (without room it
reopens the gateway and answers `insufficient_space`), stops the service,
takes the namespace flock, and copies the data directory with
`cp -a --reflink=auto` into a temp name renamed to `data.before`, replacing the copy from the update before.
Then it swaps `current`, releases the flock and starts the target, which
migrates the live data. The copy stays until the next successful update.

## The namespace flock

One flock per namespace decides who may write the data directory (R18, R31).
It is the gateway's own flock: every gateway takes it at startup, the
laptop's and the desktop app's as well as this one, and refuses
`namespace_in_use` without it (R39: built in phase B, owned by
`env/paths.rs`). A running gateway holds it, and so does a `nessa service` call for every step
that copies or renames there: the cold copy, the rename aside, the copy-in.
The desktop gateway, or a `nessa server` someone runs by hand, may try to
start at any moment, and is refused `namespace_in_use` while anything holds
it.

A call cannot take the flock while its own gateway runs, so it stops the
gateway first, then takes it. In that moment the desktop gateway can win; the
call then answers `namespace_in_use` and leaves its own gateway stopped. The
same is true when the call releases the flock to start a gateway: the desktop
gateway can win, and the start is refused.

### Example

The person installs the Linux desktop app while `nessa host update` runs on
the box. activate drains and stops the gateway, and in that moment the desktop
gateway starts. activate cannot take the flock, so it copies nothing and
answers `namespace_in_use`; the desktop gateway keeps running on the data,
which nothing renamed under it. Without the flock, the copy would be taken
while the desktop gateway writes, and a later rollback would rename that torn
copy in.

## Health names the gateway

activate waits for `/health` on this install's own endpoint. The answer names
the gateway's identity; another gateway on the machine can answer when this
one does not, and only this install's gateway, at the target version, commits.
The commit writes `current` as the target, `previous` as the version that was
current, and clears `pending`.

## Rolling back by renames

When health does not answer, activate rolls back one rename at a time, each
of which a crash can stop after:

1. stop the service, take the namespace flock, and rename the live data aside
   to `data.failed-<version>`;
2. point `current` back;
3. remove the copy's store incarnation, rename the copy in as the live data, and
   release the flock;
4. start the old version, and answer `health_failed_rolled_back`.

If the desktop gateway gets the namespace at step 1, the call answers
`namespace_in_use` and renames nothing; at step 4, the old version is refused
and the call answers `namespace_in_use`, with the data already restored.

With no live data nothing can start, so a reboot during steps 1 to 3 starts
nothing. The order of 2 and 3 matters: renaming the copy in while `current`
still names the target lets a reboot start the target on the old data,
migrate it, and lose the only copy. Writes the new version took before its
health failed stay in the aside directory. `state.json` was never changed, so
the host is as before, except that its stores get a new incarnation at the next
start.

## status reads, repair converges

`status` reads `state.json`, the link, the data directories, the service,
the bound socket and port from `run/listen.json`, and the newest receipt, and
answers. It takes no flock and changes nothing. It also says whether another
call holds `host.lock` (`locked`), read from `/proc/locks` rather than by
trying the flock, so a client can wait for that call instead of colliding
with it.

`revoke --credential browser-<id>` revokes one browser credential a login code
issued, under the flock, and answers whether the code was ever claimed. The
gateway's `credentials.revoke` first withdraws any waiting code the caller
minted for that credential, after a claim already under way has issued it, so
a code nobody claimed can no longer be claimed and a browser that signed in is
signed out. `nessa host open` calls it when it closes.

`repair` takes the flock and converges from any point a rollback, an update or
a reboot can leave, in the rollback's order. When the data needs work it
stops the service and takes the namespace flock (or answers
`namespace_in_use`). Live data not at the committed current's schema (an
uncommitted version started, perhaps by systemd after a reboot) is renamed
aside. `current` is pointed back. Missing live data, with the copy present,
gets the copy renamed in, and the namespace flock is released. Then the
service starts, or is reopened when drained. It answers ok only when `/health`
answers, otherwise a typed failure. After an ok, the committed current runs,
open, healthy and on its own data: the old version or the new one, never
neither.

With no committed current (a first install that was cut short), nothing may
run: repair stops the service, renames any live data aside and removes the
link, so the host is empty again and the same activate can run once more.

An activate whose step fails without a crash (a copy that runs out of disk,
an `fsync` that errors) does not leave this to a later call: before it answers
`io_failed` it runs repair under the same `host.lock`, so the committed
version serves again. A failure before the gateway stops only reopens it.
Repair reads `state.json` again rather than trusting what the call read at its
start: a commit whose rename landed before its directory sync failed is
already the committed version, and repair converges to it. The
model needs no new step for this: an ordinary failure ends where a crash at
the same step would, and repair converges from every such point. The service
tests fail each step of an update in turn and check that the host serves.

## Uninstall keeps what the data needs

`uninstall` stops the service and removes its unit. Without `--purge` it keeps
the data, `state.json` (with pending cleared), the vault passphrase and the
current and previous versions, so the host is an installed host whose service
is stopped: `repair` starts current again, and an `activate` updates from it.
`--purge` takes the namespace flock and removes everything.
`--gateway ID` (what `nessa host remove --uninstall` sends for a registered
host) first checks, under the flock, that the gateway this namespace
published is that id, and refuses `wrong_gateway` without changing anything
otherwise, including when it published none.

## What prune keeps

prune keeps `current`, `previous`, `pending` and whatever the link names, and
removes every other version and temp directory. Holding the flock, it knows no
stage is live.

## Failures and what follows

| Failure | Host left as | What follows |
| --- | --- | --- |
| Another machine shares the home | unchanged | `shared_home` |
| Desktop app manages the namespace | unchanged | `desktop_managed` |
| Desktop gateway publishes no socket (`host add`) | unchanged | `desktop_gateway_no_socket` |
| Another call holds the flock | unchanged | `locked`; the caller waits or retries |
| ssh drops during a call | the call finishes and writes its receipt | the client runs again |
| Work running at the drain | unchanged, open | `busy` |
| No room for the copy | gateway reopened | `insufficient_space` |
| Desktop gateway gets the namespace while the call stopped its own | nothing copied or renamed; desktop gateway runs | `namespace_in_use` |
| Swap fails | old version started again | typed failure |
| New version unhealthy, or another gateway answers | live data aside, copy in, old version started | `health_failed_rolled_back` |
| Killed or rebooted mid-update or mid-rollback | any point above | `repair` |
| A second gateway tries to start while the namespace flock is held | it refuses to start | `namespace_in_use` |
| Stale activate | unchanged | refused |

## What the model checks

[HostInstall.tla](../../../tla/services/host/remote/HostInstall.tla) starts
with v1 running and v2 reserved by an earlier run; v2 never answers health and
v3 does. Calls may stage v3 and activate v2 or v3, three calls in all, with
one crash anywhere: killed, or rebooted with either gateway getting the
namespace. Two calls run on the owning machine, one of them only ever a
prune (to fit the checker's 2,000-state limit), and a third runs on a second
machine that shares the home. The desktop app may be installed
in the middle of any call except a stage or a prune (which touch neither the
data nor the service; left out to fit the checker's 2,000-state limit), and
its gateway tries to start at every step. The aside directory is not
tracked, since nothing reads it again.

The model starts from an installed host. A first install from an empty host,
and uninstall, are checked by exhaustive crash tests instead
(`crates/nessa-gateway-host/tests/host_install/service.rs`): a crash after every
durable step of a first install, healthy or not, with and without a reboot,
then repair and the same activate again; and uninstall followed by repair or
by an update.

| Rule | What it means |
| --- | --- |
| `CurrentStaged` | The symlink and `state.json` current always name a fully staged version. |
| `PreviousKept`, `PendingKept`, `StagingKept` | prune never deletes previous, the reserved version, or one being renamed into place. |
| `OneCall` | One call past its flock at a time, across machines too. |
| `OneWriter` | Never two gateways running on one namespace. |
| `DesktopManagedUntouched` | Once the desktop unit is there, no new call starts on the namespace. |
| `DataStepsExclusive` | Nothing copies or renames in the data directory while a gateway can write it. |
| `SchemaMatches` | The running version always matches the live data's schema. |
| `DataKept` | The committed current's data is always live or in the copy, never replaced by a new store. |
| `DrainOwned` | A gateway is drained only while its activate holds the flock, or after it died and until repair. |
| `RepairSettles` | After repair answers ok, the committed current runs, open, healthy, on its own data, linked. |
| `StatusReadOnly` | status changes nothing. |
| `ActivatedRuns` | When activate answers activated, the target is current, linked, running, open, healthy and on its data. |
| `RollbackExact` | A rollback that answers rolled back leaves current, previous, the link, the running version and the data as before. |

Several rules hold by construction: a guard on one step makes them true, so
no interleaving is needed to keep them. Each has a control that removes that
guard, which is what shows the rule checks something:

| Rule | Held by | Control |
| --- | --- | --- |
| `StatusReadOnly` | status changes no host variable | a status that reopens the drained gateway |
| `DesktopManagedUntouched` | the desktop-unit check in every call's start | an update let through on a desktop-managed namespace |
| `DataStepsExclusive` | each data step takes the namespace flock, which needs no gateway running | the copy taken without the flock |
| `OneWriter` | the desktop gateway starts only with no gateway running and the flock free | the desktop gateway started while this install's runs |
| `OneCall` | `host.lock` on one machine, the machine check across machines | a second call on the owning machine let in without `host.lock`; another machine on the shared home let in |
| `CurrentStaged` | prune keeps whatever the link names | a prune that forgets the link |
| `StagingKept` | prune and stage share `host.lock` | the same shared-home control (prune runs beside a stage) |

Twenty negative controls each remove one guard and break their rule: no
`host.lock` on the owning machine, no machine check, an update on a desktop-managed namespace, the desktop gateway
started while this install's runs, the copy taken without the namespace
flock, `insufficient_space` that leaves the gateway drained, a prune that
forgets the link, a rollback answered as such when the desktop gateway took
the namespace, a prune that keeps only current, a commit on any health answer,
no pending fence, an activate over half-rolled-back data, renaming the copy in
before pointing current back, a repair that ignores the aside directory and
provisions a new store, a repair that trusts the symlink, a repair that leaves
the drain, a status that reopens, a pending written before the rename, and a staged
version or a cold copy renamed into place before its contents are flushed.
Five are bounded to fit the state limit: the second call on the owning
machine gets past `host.lock` only while an activate waits for health, the
other machine joins only as a prune at that same moment (the harm in both is
a second call beside a live update), the desktop-managed control lets
only an activate through while the desktop gateway runs, and the reopening
status acts only while an update holds its drain, which is the harm: it takes
the drain away, and the unflushed copy is left loose only on the update to v3.

The model makes no progress claim; timing is left to tests. It assumes the
kernel releases a flock when its holder dies, that `rename(2)` is atomic, and
that `fsync` on a file or directory puts it on disk. A tree renamed in before
it was flushed is modeled as `loose` and torn by a reboot. Where a call releases the namespace flock and starts its gateway in
one branch (after a failed swap) the model takes the two as one step; the desktop gateway winning in between ends the same way as
the modeled `namespace_in_use`. repair renames aside and points `current`
back in one step: with no live data, nothing can start in between. Fresh
install is the same path with nothing to drain or copy, and is not modeled
separately.
