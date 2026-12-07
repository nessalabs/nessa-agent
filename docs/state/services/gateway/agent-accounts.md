---
id: gateway-agent-accounts
title: "Keep several accounts for an agent"
kind: statechart
status: proposed
parent: gateway
summary: "The gateway's account registry is the one owner of an agent's
  accounts. It makes an account's folder before the row commits, renames only at
  the revision the person saw, and lets every opening of an account, a turn or
  the eraser, through one admission that takes a lease. A removal suspends the
  account's idle harnesses, waits only for running turns, and after a restart
  also waits until no harness from before it still runs on the folder. The
  default account always exists."
sources:
  - docs/design/agent-accounts.md
  - crates/nessa-gateway/src/agents/application/ports.rs
  - crates/nessa-conversation/src/application/service/parking.rs
  - crates/nessa-sdk/src/infrastructure/process.rs
  - crates/nessa-sdk/src/application/agent_execution/providers/executable_use.rs
sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Orphaned
    section: A crash during an add
  - diagram: 0
    node: Waiting
    section: Removing an account
  - diagram: 0
    edge:
      from: Active
      to: Active
      label: "opening [active] / take lease (one admission)"
    section: Every opening goes through one admission
  - diagram: 0
    edge:
      from: Active
      to: Active
      label: "rename [revision matches, label free]"
    section: Renaming at the revision the person saw
  - diagram: 1
    node: Lost
    section: A restart during a removal
  - diagram: 1
    node: Warm
    section: Removing an account
work:
  - id: registry-store
    title: Account registry and its rows in the gateway store
    anchor: { diagram: 0, node: Active }
  - id: default-account
    title: The default account row that always exists and cannot be removed
    anchor: { diagram: 0, node: DefaultAccount }
    dependsOn: [ registry-store ]
  - id: add-folder-first
    title: Add makes the folder (mode 0700) before the row commits
    anchor:
      {
        diagram: 0,
        edge: { from: FolderMade, to: Active, label: "commit row (revision 1)" }
      }
    dependsOn: [ registry-store ]
  - id: start-sweep
    title: The next start sweeps folders that have no row, before it serves
    anchor:
      {
        diagram: 0,
        edge: { from: Orphaned, to: Swept, label: "next start sweeps folders with no row" }
      }
    dependsOn: [ add-folder-first ]
  - id: rename-revision
    title: Rename commits only at the expected revision and with a free label
    anchor:
      {
        diagram: 0,
        edge: { from: Active, to: Active, label: "rename [revision matches, label free]" }
      }
    dependsOn: [ registry-store ]
  - id: opening-admission
    title: One admission for every opening (turn, resume, read, eraser) checks the
      account and takes its lease in one step
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Active,
            to: Active,
            label: "opening [active] / take lease (one admission)"
          }
      }
    dependsOn: [ registry-store ]
  - id: account-process-use
    title: The admission records the harness's process use durably, and the record
      is released only when the process is seen gone
    anchor: { diagram: 1, node: Lost }
    dependsOn: [ opening-admission ]
  - id: removal-suspend
    title: Remove marks the account removing, suspends its idle harnesses and waits
      only for running turns
    anchor: { diagram: 0, node: Waiting }
    dependsOn: [ opening-admission, default-account ]
  - id: removal-restart
    title: After a restart a removing row carries on only once no use record from
      before the restart is left on the account
    anchor:
      {
        diagram: 1,
        edge:
          {
            from: Lost,
            to: Ended,
            label: "old harness exits / start releases its record"
          }
      }
    dependsOn: [ account-process-use, removal-suspend ]
  - id: removal-cleanup
    title: With no lease and no old process left, run the agent's logout, then
      delete folder and row
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Waiting,
            to: LoggedOut,
            label: "no lease, no old process / agent logout (best effort)"
          }
      }
    dependsOn: [ removal-restart ]
model:
  spec: tla/services/gateway/AgentAccounts.tla
  config: tla/services/gateway/AgentAccounts.cfg
  steps:
    Init: "Only the default account exists, with its inherited home."
    MakeFolder: "An add makes the account's folder, mode 0700, under the gateway's
      data directory."
    CommitRow: "The add commits the account row at revision 1 with its label."
    RefuseAdd: "The label is already taken, so the add deletes the folder it made
      and is refused."
    Launch: "A chat's turn passes the admission: the account is active, the lease is
      taken and the process use is recorded, and the harness starts."
    Grant: "A turn that found the account active earlier now takes its lease."
    Erase: "The eraser opens the account's folder to delete a chat's native session."
    End: "A turn ends and its harness stays alive, idle, holding the lease; or the
      eraser finishes and its process ends."
    NextTurn: "The idle harness takes the chat's next turn while the account is
      still active."
    Suspend: "The removal suspends an idle harness on the account; its process ends
      and its lease and use record go."
    Exit: "A harness from before the restart exits, and the start releases its use
      record."
    RenameRead: "The person reads the account and its revision."
    Rename: "The rename commits the new label and moves the revision."
    RefuseRename: "The revision moved or the label is taken, so the rename is refused."
    MarkRemoving: "A remove marks the account removing and moves its revision, so no
      new opening can take it."
    Logout: "No lease and no use record from before a restart are left, so the
      registry runs the agent's own logout with the account's environment."
    Delete: "The registry deletes the account's folder, then its row."
    Crash: "The gateway is killed; its leases are gone, but its harnesses may keep
      running, an add in flight leaves its folder, and a logout in flight must
      run again."
    Sweep: "The next start deletes every account folder that has no row, before it
      serves."
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:43:47.320Z
  config: tla/services/gateway/AgentAccounts.cfg
  modelDigest: 57015762a23821aa68f1313fd37d4752a278fb0e1d6b5deadc406fe34f0ba359
  states: 1932
  held:
    - TypeOK
    - LeaseOnlyFromActive
    - FolderGoneOnlyWithoutLeases
    - CleanupOnlyWithoutProcesses
    - ProcessHasFolder
    - OtherAccountUntouched
    - ActiveRowHasFolder
    - DefaultNeverRemoved
    - LabelsUnique
    - OrphanNeverReferenced
    - RenameSawCurrent
    - RemovalNeverStuck
    - Witness
    - RemovalCompletes
  broke: []
  unchecked: []
---
# Keep several accounts for an agent

A person can keep more than one account for an agent, such as a personal and
a work sign-in for the same coding agent. The gateway's account registry is the
one owner of these accounts. It decides which accounts exist, makes and
deletes each account's folder, and is the only place an opening gets an
account from. This page covers adding, renaming and removing an account, the
`default` account, and the lease every opening holds on its account. Sign-in
state and a chat's choice of account have their own pages.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| Which accounts exist, their labels and revisions | The account registry's rows in the gateway store | Read through `agentAccount.list` |
| An account's folder on disk | The account registry (made on add, deleted on remove or by the start sweep) | The agent writes its own login inside it |
| The login inside a folder | The agent's own login and logout | Nessa never reads or copies it |
| Whether an opening may use an account | The one admission, in the step that grants the lease | No opening keeps its own copy of the answer, and none goes around the admission |
| Which openings hold an account now | The leases, in the gateway's memory | Gone when the gateway dies |
| Whether a harness process may still run on a folder | The durable process-use record, written at admission and released only when the process is seen gone | Outlives a gateway crash; a lease does not |
| When an idle harness ends during a removal | The removal, which suspends it | Parking may end it sooner, but a removal never waits on parking |
| How long a removal waits | Running turns, and after a restart the use records left from before it | The removal never ends a running turn |

The plan these rules come from is [Several accounts per agent](../../../design/agent-accounts.md).
The lease follows the shape of the existing launch lease in
[`ports.rs`](../../../../crates/nessa-gateway/src/agents/application/ports.rs):
a value the launcher holds while the process runs, dropped when it ends. A
harness stays alive between turns, and
[parking](../../../../crates/nessa-conversation/src/application/service/parking.rs)
does not stop it while someone follows the chat. A harness runs in its own
process group
([`process.rs`](../../../../crates/nessa-sdk/src/infrastructure/process.rs)), so
a gateway killed outright can leave it running. The durable record of a
process's use is the one
[`executable_use.rs`](../../../../crates/nessa-sdk/src/application/agent_execution/providers/executable_use.rs)
already keeps for each process generation.

## The account lifecycle

```mermaid card=lifecycle title="One agent account"
stateDiagram-v2
    [*] --> DefaultAccount: always exists
    DefaultAccount --> DefaultAccount: rename or opening (never removed)
    [*] --> FolderMade: add [label free] / make folder (0700)
    FolderMade --> Active: commit row (revision 1)
    FolderMade --> Refused: label taken / delete folder
    FolderMade --> Orphaned: crash before the row commits
    Orphaned --> Swept: next start sweeps folders with no row
    Active --> Active: rename [revision matches, label free]
    Active --> Active: opening [active] / take lease (one admission)
    Active --> Waiting: remove [not default] / mark removing, suspend idle harnesses
    Waiting --> LoggedOut: no lease, no old process / agent logout (best effort)
    LoggedOut --> Waiting: crash (logout runs again)
    LoggedOut --> Removed: delete folder, then row
    Refused --> [*]
    Swept --> [*]
    Removed --> [*]
    Waiting: Removing, waiting for running turns
    class DefaultAccount working
    class FolderMade working
    class Active working
    class Waiting waiting
    class LoggedOut working
    class Refused refused
    class Orphaned uncertain
    class Swept ended
    class Removed ended
```

```mermaid card=lifecycle title="One opening on an account"
stateDiagram-v2
    [*] --> Busy: admission [account active] / lease, use record, start
    Busy --> Warm: turn ends (harness stays alive)
    Busy --> Ended: eraser finishes
    Warm --> Busy: next turn [account active]
    Warm --> Suspended: removal suspends the idle harness
    Busy --> Lost: gateway killed (lease gone, process may run on)
    Warm --> Lost: gateway killed (lease gone, process may run on)
    Lost --> Ended: old harness exits / start releases its record
    Suspended --> [*]
    Ended --> [*]
    Busy: Running a turn or the eraser
    Warm: Idle harness holding its lease
    Lost: Running with no lease
    class Busy working
    class Warm waiting
    class Lost uncertain
    class Suspended ended
    class Ended ended
```

Follow one account from start to end. The person adds "Work" for an agent. The
registry checks the label is free, makes `accounts/<agent>/<id>/` with mode
0700, then commits the row at revision 1. The account is active. A chat on it
opens the agent with its home variable set to that folder. The opening holds a
lease, and the store holds a record that its process may be running. The turn
ends and the harness stays alive, idle, still holding the lease. Later the
person removes "Work". The registry marks it removing, so no new opening can
take it, and suspends the idle harness, which ends its process and drops its
lease and record. If a turn was running, the removal waits for that turn to
end and then suspends the harness too. With no lease left, the registry runs
the agent's own logout with the account's environment, deletes the folder,
and deletes the row. Meanwhile a chat on "Personal" keeps running: a removal
touches only the harnesses on its own account.

## The default account

`default` is the gateway's inherited home and login, the way every chat runs
today. It always exists. It can be renamed but never removed: a remove of
`default` is refused before anything is marked. Its home is not Nessa's to
delete, so no step on this page touches it.

## Adding an account

An add makes the folder first and commits the row second. So a committed
active row always has its folder, and an opening that finds an active row
finds a folder to point the agent at. The label is checked when the add starts
and again in the commit, because another add or a rename may take it in
between. A refused add deletes the folder it made.

### A crash during an add

If the gateway dies after the folder is made and before the row commits, the
folder is left with no row. Nothing refers to it: account ids are fresh, so
no later add or opening can name it. The next start deletes every account
folder that has no row before it serves any request. The sweep must run
before serving. A sweep that runs while adds are in flight would delete the
folder of an add that is about to commit, and that account would then be
active with no folder.

## Renaming at the revision the person saw

A rename carries the revision the person read. The registry commits it only
if the account's revision is still that one and the new label is free among
the agent's existing rows, then moves the revision. Every committed change
moves the revision, including marking an account removing. So a rename that
the person started before a removal or another rename is refused, rather
than overwriting a change the person never saw.

## Every opening goes through one admission

A turn is not the only thing that runs the agent on an account. A resume
after a restart, a read, a scheduled delivery, an app call, and the eraser
that deletes a chat's native session (which lives in the account's folder)
all start a process that reads the folder. Each of them goes through the same
admission. The admission checks the account is active, grants the lease, and
records the process use, in one step under the same lock that marks an
account removing. If the check and the grant were two steps, a removal could
mark the account between them, and the opening would then hold a lease on an
account that is already being removed. If an opening went around the
admission, as an eraser might if it were treated as cleanup and not as an
opening, the removal would not see it and could delete the folder under it.

## Removing an account

Removing marks the row removing and moves its revision. From then on no new
opening can take the account, and an idle harness cannot take another turn on
it. The removal suspends every idle harness on that account: its process
ends, and its lease and use record go. It does not touch harnesses on any
other account. It then waits only for running turns and other running
openings, such as the eraser, to end. A harness that is idle and followed
would otherwise hold its lease forever, so waiting for it to end by itself
could keep the removal waiting for good. Once no lease is left, the registry
runs the agent's own logout with the account's environment (best effort, so
the system keychain entry for that folder goes too), deletes the folder, and
deletes the row. Chats that still name the account refuse their next turn
with `account_unavailable`; that is owned by the chat's account page, not
here.

### A restart during a removal

A lease lives in the gateway's memory, so a killed gateway loses every lease.
Its harness processes need not die with it: each runs in its own process
group, and the kill-on-drop of a child does not run when the gateway is
killed outright. So after a restart, "no lease" no longer means "no process".
The row is still removing in the store, and the next start carries the
removal on only once no use record from before the restart is left on the
account. A record is released when the start sees its process gone. A logout
that may not have finished runs again; a logout is safe to repeat.

## Rules

- `LeaseOnlyFromActive`: every running opening's lease was granted while its
  account was active.
- `FolderGoneOnlyWithoutLeases`: the logout and the folder delete of a
  removal happen only when the account has no live lease.
- `CleanupOnlyWithoutProcesses`: the logout and the folder delete of a
  removal happen only when no process, from before a restart or after it,
  runs on the account.
- `ProcessHasFolder`: the folder of every running process exists.
- `OtherAccountUntouched`: a removal suspends only harnesses on its own
  account; a harness on another account keeps running.
- `ActiveRowHasFolder`: an active account row always has its folder.
- `DefaultNeverRemoved`: the default account is always active and never
  marked removing.
- `LabelsUnique`: no two existing rows of one agent share a label.
- `OrphanNeverReferenced`: a folder left by a crashed add never gets a row or
  a process.
- `RenameSawCurrent`: an applied rename replaced exactly the account state
  the person read.
- `RemovalNeverStuck`: a waiting removal always has a next step that will
  happen: a running opening that ends, an idle harness to suspend, an old
  harness that exits, the start sweep, or its own logout. It is the safety
  stand-in for the rule below.
- `RemovalCompletes` (liveness): a removal that started always ends with the
  account removed. It assumes turns end, a removal's suspends and steps run
  once they can, the start sweep runs, and a harness from before a restart
  exits.

## Scenario

One agent with the `default` account and two more accounts. Both are added,
opened and removable. The first is added as "w", renamed once to "x", and
opened by the eraser. The second is added as "x", so its add and the rename
compete for one label, and a chat's harness opens it for turns and stays
alive between them. At most one crash. Each opening runs once, and the
harness takes any number of turns. A remove is modelled as reading the
revision and marking in one step; its own expected revision check is not
modelled separately. The folder delete and the row delete are one step: a
crash between them leaves a removing row with no folder, which nothing can
open and the next start finishes.

`CHECK_DEADLOCK` is off because every run ends: once all openings and
removals are done nothing is left to do, and that is the intended end, not a
stuck state. `RemovalCompletes` is checked as a temporal property, with weak
fairness on `End`, `Suspend`, `Exit`, `Logout`, `Delete` and `Sweep`. The
crash bound is a state constraint, which the checker warns can hide some
liveness failures; it is the same bound the safety rules use. The project
checker confirms a temporal property that holds, but when one breaks the
checker's report does not name it, so it cannot be a control's expected rule.
`RemovalNeverStuck` is the safety stand-in a control can break, and that
control turns `RemovalCompletes` into a plain safety rule so its run ends
with a named result. Run directly in the checker, the same weakened model
also breaks `RemovalCompletes`: the removal of the second account stutters
for good with its harness idle.

## What the model assumes

- A harness from before a restart eventually exits. Its input closes when the
  gateway dies, and an agent harness ends when its input closes. If one did
  not, the removal would wait for it, safely but for good, and
  `RemovalCompletes` would not hold; the start would then have to end the old
  process group by its recorded id.
- The durable use record of an opening is written at admission, before the
  process starts, and released only once its process is seen gone. A record
  whose process is gone but not yet released only delays a removal.
- The start can tell a use record from before the restart from one written
  since, for example by the gateway run that wrote it. The model reads "from
  before" as a record no live lease holds.
- A row that is removing counts for label uniqueness until it is deleted.
- An `apiKey` account's empty folder follows the same lifecycle as a
  `folder` account. The plan names that folder but not who deletes it.
- A failed logout can leave a system keychain entry for a folder that no longer
  exists. Account ids are never reused, so no later account reads it, but
  nothing removes it either.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Grant`: a removal marks the account between a turn's check and its lease | `AtomicLease` | Check the account is active, then take the lease in a later step | `LeaseOnlyFromActive` |
| `Erase`: the eraser opens the folder of an account being removed | `OneAdmission` | Open the eraser without the admission a turn goes through | `CleanupOnlyWithoutProcesses` |
| `Logout`: the removal runs while a chat still runs on the account | `WaitLeases` | Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| `Crash`: the gateway is killed and its harness keeps running with no lease | `UseEvidence` | Carry on a removal after a restart without waiting for harnesses from before it | `CleanupOnlyWithoutProcesses` |
| `End`: a turn ends and a followed chat keeps its harness alive, idle, holding the lease | `SuspendIdle` | Wait for idle harnesses to end by themselves instead of suspending them | `RemovalNeverStuck` |
| `Suspend`: a removal reaches for a harness on another account | `PerAccount` | Suspend every idle harness of the agent, not only those on the removed account | `OtherAccountUntouched` |
| `CommitRow`: the row commits before its folder exists | `FolderFirst` | Commit the row before making the folder | `ActiveRowHasFolder` |
| `MarkRemoving`: a remove names the default account | `ProtectDefault` | Remove the default account like any other | `DefaultNeverRemoved` |
| `Rename`: a removal commits after the person read the account | `CheckRevision` | Rename without comparing the revision it read | `RenameSawCurrent` |
| `Rename`: another add took the label first | `LabelCheck` | Add or rename without checking the label is free | `LabelsUnique` |
| `Sweep`: the start sweep runs while an add is in flight | `SweepAtStart` | Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-accounts.mjs` edits the spec
in memory. A weakened model reaches many more states, so most controls narrow
`ControlScope` to no crash, and the two restart controls to no rename, so the
whole run stays under the checker's state limit. Each narrowed scope still
holds the window its control attacks. Some controls also break
`ProcessHasFolder` or `CleanupOnlyWithoutProcesses`, which follow from the
rule they target.

| Probe | Expected to break |
| --- | --- |
| Check the account is active, then take the lease in a later step | `LeaseOnlyFromActive` |
| Open the eraser without the admission a turn goes through | `CleanupOnlyWithoutProcesses` |
| Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| Carry on a removal after a restart without waiting for harnesses from before it | `CleanupOnlyWithoutProcesses` |
| Wait for idle harnesses to end by themselves instead of suspending them | `RemovalNeverStuck` |
| Suspend every idle harness of the agent, not only those on the removed account | `OtherAccountUntouched` |
| Commit the row before making the folder | `ActiveRowHasFolder` |
| Remove the default account like any other | `DefaultNeverRemoved` |
| Rename without comparing the revision it read | `RenameSawCurrent` |
| Add or rename without checking the label is free | `LabelsUnique` |
| Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |
| Witness: a removal suspends the idle harness on its account, then completes | `Witness` |
| Witness: one account is removed while a harness on the other runs | `Witness` |
| Witness: a removal waits for the eraser's lease | `Witness` |
| Witness: after a restart a removal waits for a harness from before it, with no lease left | `Witness` |
| Witness: a crash leaves an orphan folder, the start sweeps it, and another account is added | `Witness` |
| Witness: a rename is applied and the eraser runs on the renamed account | `Witness` |

The restart control's counterexample is the case a lease alone misses: a
harness is running, the gateway is killed, the start sweeps, a remove marks
the account, and the logout runs while the old harness still reads the
folder. `ProcessHasFolder` and `OrphanNeverReferenced` have no control of
their own. The first follows from the lease, admission and use-record rules,
and the controls above reach a process with no folder only after a closer
rule breaks. The second holds because account ids are never reused.
