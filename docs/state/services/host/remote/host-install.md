---
id: host-remote-host-install
title: Install a version on the host
kind: statechart
status: proposed
summary: nessa service on a remote Linux host stages a version, copies the data
  cold, swaps the current symlink and restarts the gateway under one flock, and
  rolls code and data back by renames. status only reads; repair recognizes
  every point a crash can leave and converges. One gateway writes a namespace.
parent: host-remote
sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
sources:
  - docs/guides/headless-gateway/nessa-gateway-bootstrap
  - docs/guides/headless-gateway/nessa-server.service
  - docs/guides/headless-gateway/README.md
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
    ActCopy: activate stops the service, checks free space and copies the data cold,
      or starts the old version again and answers insufficient_space.
    ActSwap: activate renames the current symlink to the target, or the swap fails
      and the old version starts again.
    ActStart: activate starts the target, which migrates the data.
    ActHealth: activate waits for health from its own gateway at the target and
      commits, or goes to roll back.
    ActAside: activate stops the service and renames the live data aside.
    ActRelink: activate points current back.
    ActCopyIn: activate renames the copy in as the live data.
    ActBack: activate starts the old version and answers health_failed_rolled_back.
    RepairAside: repair stops the service and renames aside live data that is not at
      current's schema.
    RepairRelink: repair points current back at the committed current.
    RepairCopyIn: repair renames the copy in when there is no live data.
    RepairFix: repair starts or reopens the service.
    PruneDelete: prune removes every version it does not keep.
    Status: status reads and answers.
    DeskInstall: The Linux desktop app is installed on the same namespace.
    DeskStart: The desktop gateway starts when it gets the namespace flock.
    Crash: A call is killed, or the machine reboots and one gateway gets the
      namespace.
modelCheck:
  sourceRevision: "f77badd841e430d3c09dbcd446e3c2f23ddbf0c2"
  checker: tlc-1.7.4
  date: 2026-12-02T20:22:19.987Z
  config: tla/services/host/remote/HostInstall.cfg
  modelDigest: cc62cfc7981de6e141b7ee2f9faeda91bfb4f618930e8e518c4526df3065eae7
  states: 1358
  held:
    - TypeOK
    - CurrentStaged
    - PreviousKept
    - PendingKept
    - StagingKept
    - OneCall
    - OneWriter
    - DesktopManagedUntouched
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

Beside the gateway's data directory it keeps `data.before-<version>`, a cold
copy taken before each update, and `data.failed-<version>`, live data a
rollback set aside.

The gateway is a `systemd --user` unit (linger is required) whose
`ExecStart` runs `current/nessa server`. It runs whatever `current` named when
it last started, and starts again at boot. A version migrates the data to its
own schema when it starts; an older version cannot run on a newer schema. A
gateway refuses to start with no data directory, and every gateway takes an
exclusive flock on its namespace at startup, refusing `namespace_in_use`. The
drain lives in the gateway's memory, so any restart admits work again.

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
    Copying --> Idle: no room / old version started, insufficient_space
    Copying --> Swapping: stopped and data copied
    Swapping --> Idle: swap failed / old version started
    Swapping --> Starting: link names the target
    Starting --> HealthWait: target started, data migrated
    HealthWait --> Idle: own gateway at the target answers / commit, answer activated
    HealthWait --> Aside: no answer, or another gateway answered
    Aside --> Relinking: stopped, live data renamed aside
    Relinking --> CopyIn: current points back
    CopyIn --> StartingOld: copy renamed in
    StartingOld --> Idle: old version started / answer health_failed_rolled_back
    Idle --> Repairing: repair
    Repairing --> Idle: committed current runs, open, on its own data / ok, or a typed failure
    Idle --> Pruning: prune
    Pruning --> Idle: kept current, previous, pending and the link
~~~

Every state but Idle and Refused holds the flock. `status` is not drawn: it
takes no flock and changes nothing. A killed call, or a reboot, returns to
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
machine check does. Independently, the gateway's own namespace flock keeps
two gateways from ever writing one store, even when the desktop app is
installed after the host was added.

An ssh drop does not end a call. It ignores SIGHUP and SIGPIPE, finishes its
step under the flock, and writes its receipt under `~/.nessa/host/receipts/`.
A call still dies when it is killed or the machine reboots; the kernel then
drops its flock.

`nessa host add` also refuses `forwarding_disabled` (a real test forward
fails) and `linger_disabled` (with the `sudo loginctl enable-linger $USER`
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

With the gateway drained, activate stops the service, checks free space
(`insufficient_space`, after which the old version starts again), and copies
the data directory with `cp -a --reflink=auto` into a temp name renamed to
`data.before-<version>`. Then it swaps `current` and starts the target, which
migrates the live data. The copy stays until the next successful update.

## Health names the gateway

activate waits for `/health` on this install's own endpoint. The answer names
the gateway's identity; another gateway on the machine can answer when this
one does not, and only this install's gateway, at the target version, commits.
The commit writes `current` as the target, `previous` as the version that was
current, and clears `pending`.

## Rolling back by renames

When health does not answer, activate rolls back one rename at a time, each
of which a crash can stop after:

1. stop the service and rename the live data aside to `data.failed-<version>`;
2. point `current` back;
3. rename the copy in as the live data;
4. start the old version, and answer `health_failed_rolled_back`.

With no live data nothing can start, so a reboot during steps 1 to 3 starts
nothing. The order of 2 and 3 matters: renaming the copy in while `current`
still names the target lets a reboot start the target on the old data,
migrate it, and lose the only copy. Writes the new version took before its
health failed stay in the aside directory. `state.json` was never changed, so
the host is exactly as before.

## status reads, repair converges

`status` reads `state.json`, the link, the data directories, the service and
the newest receipt, and answers. It takes no flock and changes nothing.

`repair` takes the flock and converges from any point a rollback, an update or
a reboot can leave, in the rollback's order. Live data not at the committed
current's schema (an uncommitted version started, perhaps by systemd after a
reboot) is stopped and renamed aside. `current` is pointed back. Missing live
data, with the copy present, gets the copy renamed in. Then the service
starts, or is reopened when drained. It answers ok only when `/health`
answers, otherwise a typed failure. After an ok, the committed current runs,
open, healthy and on its own data: the old version or the new one, never
neither.

## What prune keeps

prune keeps `current`, `previous`, `pending` and whatever the link names, and
removes every other version and temp directory. Holding the flock, it knows no
stage is live.

## Failures and what follows

| Failure | Host left as | What follows |
| --- | --- | --- |
| Another machine shares the home | unchanged | `shared_home` |
| Desktop app manages the namespace | unchanged | `desktop_managed` |
| Another call holds the flock | unchanged | `locked`; the caller waits or retries |
| ssh drops during a call | the call finishes and writes its receipt | the client runs again |
| Work running at the drain | unchanged, open | `busy` |
| No room for the copy | old version started again | `insufficient_space` |
| Swap fails | old version started again | typed failure |
| New version unhealthy, or another gateway answers | live data aside, copy in, old version started | `health_failed_rolled_back` |
| Killed or rebooted mid-update or mid-rollback | any point above | `repair` |
| A second gateway on the namespace | it refuses to start | `namespace_in_use` |
| Stale activate | unchanged | refused |

## What the model checks

[HostInstall.tla](../../../tla/services/host/remote/HostInstall.tla) starts
with v1 running and v2 reserved by an earlier run; v2 never answers health and
v3 does. Calls may stage v3 and activate v2 or v3, three calls in all, with
one crash anywhere: killed, or rebooted with either gateway getting the
namespace. A second machine shares the home, and the desktop app may be
installed between calls.

| Rule | What it means |
| --- | --- |
| `CurrentStaged` | The symlink and `state.json` current always name a fully staged version. |
| `PreviousKept`, `PendingKept`, `StagingKept` | prune never deletes previous, the reserved version, or one being renamed into place. |
| `OneCall` | One call past its flock at a time, across machines too. |
| `OneWriter` | Never two gateways running on one namespace. |
| `DesktopManagedUntouched` | Once the desktop app manages the namespace, no call changes it. |
| `SchemaMatches` | The running version always matches the live data's schema. |
| `DataKept` | The committed current's data is always live or in the copy, never replaced by a new store. |
| `DrainOwned` | A gateway is drained only while its activate holds the flock, or after it died and until repair. |
| `RepairSettles` | After repair answers ok, the committed current runs, open, healthy, on its own data, linked. |
| `StatusReadOnly` | status changes nothing. |
| `ActivatedRuns` | When activate answers activated, the target is current, linked, running, open, healthy and on its data. |
| `RollbackExact` | A rollback leaves current, previous, the link, the running version and the data as before. |

Fourteen negative controls each remove one guard and break their rule: no
machine check, an update on a desktop-managed namespace, a desktop gateway
started without the namespace flock, `insufficient_space` that leaves the
gateway drained, a prune that keeps only current, a commit on any health
answer, no pending fence, an activate over half-rolled-back data, renaming the
copy in before pointing current back, a repair that ignores the aside
directory and provisions a new store, a repair that trusts the symlink, a
repair that leaves the drain, a status that reopens, and a pending written
before the rename. Three are bounded to fit the checker's 2,000-state limit:
the other machine joins only as a prune while an activate waits for health,
the desktop-managed control lets only an activate through while the desktop
gateway runs, and the reopening status acts only while an update holds its
drain.

The model makes no progress claim; timing is left to tests. It assumes the
kernel releases a flock when its holder dies, that `rename(2)` is atomic, and
that the cold copy appears atomically (copied under a temp name, then
renamed). Fresh install is the same path with nothing to drain or copy, and is
not modeled separately.
