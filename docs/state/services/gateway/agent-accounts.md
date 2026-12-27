---
id: gateway-agent-accounts
title: "Keep several accounts for an agent"
kind: statechart
status: proposed
parent: gateway
summary: "The gateway's account registry is the one owner of every process that
  touches an account folder. It makes an account's folder before the row
  commits, renames only at the revision the person saw, and lets every opening
  (a turn, the eraser, a status check, the removal's logout) through one
  admission that takes a lease and writes a durable process record. At start it
  ends the process groups older runs left behind before it serves. A removal
  suspends the account's idle harnesses through the chat's submission lock,
  waits for running openings, and sweeps its folder path again after deleting
  it. The default account always exists."
sources:
  - docs/design/agent-accounts.md
  - crates/nessa-gateway-machines/src/agents/application/ports.rs
  - crates/nessa-conversation/src/application/service/ending/parking.rs
  - crates/nessa-acp/src/process.rs
  - crates/nessa-processes/src/groups.rs
  - crates/nessa-processes/src/hold.rs
  - crates/nessa-processes/src/jobs.rs
  - crates/nessa-agent-ports/src/agent_execution/providers/executable_use.rs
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
    node: Deleted
    section: A sign-in left open during a removal
  - diagram: 0
    edge:
      from: Active
      to: Active
      label: "opening [active] / lease and process record (one admission)"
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
    section: The next turn and a suspension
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
  - id: rename-revision
    title: Rename commits only at the expected revision and with a free label
    anchor:
      {
        diagram: 0,
        edge: { from: Active, to: Active, label: "rename [revision matches, label free]" }
      }
    dependsOn: [ registry-store ]
  - id: opening-admission
    title: One admission for every opening (turn, resume, read, delivery, app,
      eraser, status, logout) checks the account, takes its lease and writes the
      process record in one step
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Active,
            to: Active,
            label: "opening [active] / lease and process record (one admission)"
          }
      }
    dependsOn: [ registry-store ]
  - id: start-process-sweep
    title: At start, before serving, end every still-running process group an older
      gateway run recorded, then delete its record
    anchor:
      {
        diagram: 1,
        edge:
          {
            from: Lost,
            to: Ended,
            label: "start ends the old process group / deletes its record"
          }
      }
    dependsOn: [ opening-admission ]
  - id: start-sweep
    title: After the process sweep, the start deletes folders that have no row,
      before it serves
    anchor:
      {
        diagram: 0,
        edge: { from: Orphaned, to: Swept, label: "next start sweeps folders with no row" }
      }
    dependsOn: [ add-folder-first, start-process-sweep ]
  - id: removal-suspend
    title: Remove marks the account removing and asks the conversation service to
      suspend its idle harnesses through the submission lock
    anchor:
      {
        diagram: 1,
        edge:
          {
            from: Warm,
            to: Suspended,
            label: "removal suspends the idle harness (submission lock)"
          }
      }
    dependsOn: [ opening-admission, default-account ]
  - id: removal-cleanup
    title: With no lease left, run the admitted logout, then delete folder and row
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Waiting,
            to: LoggedOut,
            label: "no lease left / admitted logout (best effort)"
          }
      }
    dependsOn: [ removal-suspend, start-process-sweep ]
  - id: removal-sweep
    title: After deleting the row, sweep the removed account's own folder path again
    anchor:
      {
        diagram: 0,
        edge: { from: Deleted, to: Removed, label: "sweep the account's folder path" }
      }
    dependsOn: [ removal-cleanup ]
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
      taken and the process record is written, and the harness starts."
    Grant: "A turn that found the account active earlier now takes its lease."
    Erase: "The eraser opens the account's folder to delete a chat's native session."
    Check: "A status check runs the agent's own status command with the account's
      environment."
    End: "A turn ends and its harness stays alive, idle, holding the lease; or the
      eraser or the status check finishes and its process ends."
    NextTurn: "Under the chat's submission lock, the idle harness takes the next
      turn while the account is still active."
    NextCheck: "The next turn finds the account active, but does not go busy yet."
    GoBusy: "The next turn goes busy on the harness it checked earlier."
    Suspend: "The conversation service suspends an idle harness on the removed
      account; its process ends and its lease and record go."
    EndOld: "The gateway ends a process group an older gateway run recorded and
      deletes its record once the group is confirmed gone: while starting, or
      later when a removal's logout asks to open the account."
    RenameRead: "The person reads the account and its revision."
    Rename: "The rename commits the new label and moves the revision."
    RefuseRename: "The revision moved or the label is taken, so the rename is refused."
    MarkRemoving: "A remove marks the account removing and moves its revision, so no
      new opening can take it."
    Logout: "No lease is left, so the registry runs the removal's own admitted
      logout with the account's environment."
    Delete: "The registry deletes the account's folder, then its row."
    Recreate: "A sign-in the person left open in a terminal writes its login and
      makes the deleted folder path again."
    SweepAfter: "The registry sweeps the removed account's folder path again."
    Crash: "The gateway is killed; its leases are gone, but its process groups may
      keep running, an add in flight leaves its folder, and a logout in flight
      must run again."
    Sweep: "The start deletes every account folder that has no row, then serves."
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-08T01:33:21.627Z
  config: tla/services/gateway/AgentAccounts.cfg
  modelDigest: 6f819667f664b1ab53df93d14dbaa20734ae85b0ad2a16e1e84fb379914f0f29
  states: 1976
  held:
    - TypeOK
    - LeaseOnlyFromActive
    - FolderGoneOnlyWithoutLeases
    - CleanupOnlyWithoutProcesses
    - ProcessHasFolder
    - NoProcessOnGoneFolder
    - OtherAccountUntouched
    - ActiveRowHasFolder
    - DefaultNeverRemoved
    - LabelsUnique
    - OrphanNeverReferenced
    - GoneFolderSwept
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
one owner of these accounts and of every process that touches an account's
folder. It decides which accounts exist, makes and deletes each account's
folder, and is the only place an opening gets an account from. This page
covers adding, renaming and removing an account, the `default` account, and
the lease and process record every opening holds on its account. Sign-in
state and a chat's choice of account have their own pages.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| Which accounts exist, their labels and revisions | The account registry's rows in the gateway store | Read through `agentAccounts.list` |
| An account's folder on disk | The account registry (made on add, deleted on remove, by the sweep after a removal, or by the start sweep) | The agent writes its own login inside it; a sign-in the person runs in a terminal may write there too |
| The login inside a folder | The agent's own login and logout | Nessa never reads or copies it |
| Whether an opening may use an account | The one admission, in the step that grants the lease | No opening keeps its own copy of the answer, and none goes around the admission: not a turn, the eraser, a status check or a logout |
| Which openings hold an account now | The leases, in the gateway's memory | Gone when the gateway dies |
| Which processes may still run on a folder | The durable process record (account, purpose, gateway run, process group), written at admission before the process starts and deleted when it ends | Outlives a gateway crash; a lease does not |
| Ending a process an older gateway run left running | The registry's start-up step, before it serves | Nothing waits for such a process to exit by itself |
| Whether a chat's next turn or a suspension takes an idle harness | The conversation service's submission lock | The registry never ends a busy harness; it asks the conversation service to suspend |
| How long a removal waits | Running openings that hold a lease | The removal never ends a running turn |

The plan these rules come from is [Several accounts per agent](../../../design/agent-accounts.md),
rule 1 of its model: the account registry owns every process that touches an
account folder.
The lease follows the shape of the existing launch lease in
[`ports.rs`](../../../../crates/nessa-gateway-machines/src/agents/application/ports.rs):
a value the launcher holds while the process runs, dropped when it ends. A
harness stays alive between turns, and
[parking](../../../../crates/nessa-conversation/src/application/service/ending/parking.rs)
does not stop it while someone follows the chat. A harness runs in its own
process group
([`process.rs`](../../../../crates/nessa-acp/src/process.rs)), so
a gateway killed outright can leave it running. Today
[`executable_use.rs`](../../../../crates/nessa-agent-ports/src/agent_execution/providers/executable_use.rs)
keeps a record per process generation but not per account; the per-account
process record is new work in this plan.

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
    Active --> Active: opening [active] / lease and process record (one admission)
    Active --> Waiting: remove [not default] / mark removing, suspend idle harnesses
    Waiting --> LoggedOut: no lease left / admitted logout (best effort)
    LoggedOut --> Waiting: crash (logout runs again)
    LoggedOut --> Deleted: delete folder, then row
    Deleted --> Deleted: a sign-in left open in a terminal makes the folder again
    Deleted --> Removed: sweep the account's folder path
    Refused --> [*]
    Swept --> [*]
    Removed --> [*]
    Waiting: Removing, waiting for running openings
    Deleted: Row gone, folder path not yet swept
    class DefaultAccount working
    class FolderMade working
    class Active working
    class Waiting waiting
    class LoggedOut working
    class Deleted working
    class Refused refused
    class Orphaned uncertain
    class Swept ended
    class Removed ended
```

```mermaid card=lifecycle title="One opening on an account"
stateDiagram-v2
    [*] --> Busy: admission [account active] / lease, process record, start
    Busy --> Warm: turn ends (harness stays alive)
    Busy --> Ended: eraser or status check finishes
    Warm --> Busy: next turn [account active] (submission lock)
    Warm --> Suspended: removal suspends the idle harness (submission lock)
    Busy --> Lost: gateway killed (lease gone, process may run on)
    Warm --> Lost: gateway killed (lease gone, process may run on)
    Lost --> Ended: start ends the old process group / deletes its record
    Suspended --> [*]
    Ended --> [*]
    Busy: Running a turn, the eraser or a status check
    Warm: Idle harness holding its lease
    Lost: Running with no lease, recorded by an older run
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
lease, and the store holds a process record for it. A status check on "Work"
does the same and ends. The turn ends and the harness stays alive, idle, still
holding the lease. Later the person removes "Work". The registry marks it
removing, so no new opening can take it, and asks the conversation service to
suspend the idle harness, which ends its process and drops its lease and
record. If a turn was running, the removal waits for that turn to end and then
the harness is suspended too. With no lease left, the registry runs the
agent's own logout as the one opening it admits on a removing row, deletes the
folder, deletes the row, and sweeps the folder path again. Meanwhile a chat on
"Personal" keeps running: a removal touches only the harnesses on its own
account.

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
after a restart, a read, a scheduled delivery, an app call, the eraser that
deletes a chat's native session (which lives in the account's folder), a
status check, and the removal's logout all start a process that reads the
folder. Each of them goes through the same admission. The admission checks the
account, grants the lease, and writes the durable process record, in one step
under the same lock that marks an account removing. The record is written
before the process starts, and gains the process group once it is spawned.

The admission's answer is `Admissible(presence, signedIn, purpose)`, written
once in an "account view" block that this model,
[a chat's account](conversation-account.md) and
[an account's sign-in](agent-account-sign-in.md) share word for word
(`scripts/state-docs/account-view.test.mjs` fails if they drift). It answers
yes while the account is active, with one exception: the removal's own logout,
the one purpose admitted on a removing row. A turn, resume, read, delivery,
app call or warm-up also needs the account signed in; the eraser and a status
check do not. This model keeps no sign-in state and passes "signed in" as
true; the sign-in page owns that part.

If the check and the grant were two steps, a removal could mark the account
between them, and the opening would then hold a lease on an account that is
already being removed. If an opening went around the admission, as an eraser
or a status check might if it were treated as housekeeping and not as an
opening, the removal would not see it. A status check that only looks for the
account's folder would open the folder of an account being removed, or a
folder a terminal sign-in made again after the account was deleted.

## Removing an account

Removing marks the row removing and moves its revision. From then on no new
opening can take the account. The registry then asks the conversation service
to suspend every idle harness on that account: its process ends, and its lease
and record go. It does not touch harnesses on any other account. It then
waits only for running openings, such as a turn, the eraser or a status check,
to end. A harness that is idle and followed would otherwise hold its lease
forever, so waiting for it to end by itself could keep the removal waiting for
good. Once no lease is left, the registry runs the agent's own logout with the
account's environment (best effort, so the system keychain entry for that
folder goes too), deletes the folder, deletes the row, and sweeps the folder
path again. Chats that still name the account refuse their next opening with
`account_unavailable`; that is owned by the chat's account page, not here.

### The next turn and a suspension

The registry never ends a busy harness. A suspension goes through the
conversation service's submission lock, the same lock a send takes. Under
that lock a next turn checks the account is active and goes busy in one step,
and a suspension takes the harness only while it is idle. So the two cannot
both win: either the turn went busy first and the removal waits for it, or
the harness was suspended and the turn finds the account removing and is
refused. If the next turn checked first and went busy in a later step, the
removal could mark the account and suspend the harness in between, and the
turn would then run on an account being removed.

### A restart during a removal

A lease lives in the gateway's memory, so a killed gateway loses every lease.
Its processes need not die with it: each runs in its own process group, and
the kill-on-drop of a child does not run when the gateway is killed outright.
So after a restart, "no lease" does not mean "no process". At start, before it
serves anything, the registry reads the process records left by older gateway
runs. For each group that still runs with the recorded start time, it ends
that group, then deletes the record. Only then does it sweep folders and
serve. A row left removing by the restart carries on after that, and a logout
that may not have finished runs again; a logout is safe to repeat.

"No process from before the restart" is something the start does, not
something a removal waits for. A harness from before the restart is not
expected to exit by itself, and the model gives it no way to: the start's
step is the only way it ends. If the start served first, a removal could run
its logout and delete the folder while an old harness still reads it. If the
start trusted old harnesses to exit and a removal waited for their records, a
followed chat's old harness could keep the removal waiting for good.

### Process groups on Windows

Windows has no process groups that outlive their leader, so every agent process
and every sign-out runs in a job object of its own
(`nessa_processes::jobs`; `nessa_processes::groups` asks and ends on every
system). Everything the process starts stays in
the job, and a job can be counted and ended as a whole, also when the process
itself has gone.

| Step | macOS and Linux | Windows |
|---|---|---|
| Held until the record names it | forked, waits on a pipe before it runs its program | started suspended, put in its job, then let run |
| Does it still run? | the leader, or a member started after it | the job counts at least one process |
| End it | a kill signal to the group | the job is terminated |
| The gateway is killed | the group keeps running; the next start ends it | Windows ends the job with the gateway that held it |

So on Windows the next start finds nothing to end and only deletes the records.
Killed while a new process is still outside its job, the gateway leaves that
process suspended: it has run nothing and never will. A program an agent put in
the background on purpose is ended too, also one that would have left its group
on macOS or Linux.

### A sign-in left open during a removal

The person signs an account in by running the agent's own login in a terminal.
That process is the person's own, not one the registry started, and takes no
lease. If it is still open while the account is removed, it can write its
login after the folder was deleted and so make the folder path again. So after
deleting the row the registry sweeps the removed account's own folder path
once more. The account id is never reused, so no row adopts that folder and no
opening can name it. The sweep after a removal deletes only that path. A sweep
of every folder with no row, the way the start sweep works, would also delete
the folder of an add that is in flight and about to commit, and that account
would then be active with no folder. The start sweep is safe only because it
runs before serving, when no add is in flight.

## Rules

- `LeaseOnlyFromActive`: every running opening, a next turn included, was
  admitted while its account was active.
- `FolderGoneOnlyWithoutLeases`: the logout and the folder delete of a
  removal happen only when the account has no live lease.
- `CleanupOnlyWithoutProcesses`: the logout and the folder delete of a
  removal happen only when no process, from before a restart or after it,
  runs on the account.
- `ProcessHasFolder`: the folder of every running process exists.
- `NoProcessOnGoneFolder`: no process runs on the folder of an account that
  has no row.
- `OtherAccountUntouched`: a removal suspends only harnesses on its own
  account; a harness on another account keeps running.
- `ActiveRowHasFolder`: an active account row always has its folder.
- `DefaultNeverRemoved`: the default account is always active and never
  marked removing.
- `LabelsUnique`: no two existing rows of one agent share a label.
- `OrphanNeverReferenced`: a folder left by a crashed add, or made again on
  the path of a removed account, never gets a row or a process.
- `GoneFolderSwept`: the step that finishes a removal leaves its account's
  folder path gone, even if a terminal sign-in made it again during the
  removal. A terminal sign-in still open after that can make the path again;
  that folder has no row, so `OrphanNeverReferenced` keeps it from any
  process, and the next start sweep deletes it.
- `RenameSawCurrent`: an applied rename replaced exactly the account state
  the person read.
- `RemovalNeverStuck`: a waiting removal always has a next step that will
  happen: a running opening that ends, a next turn that goes busy, an idle
  harness to suspend, an old process group the start ends, the start sweep,
  or its own logout. It is the safety stand-in for the rule below.
- `RemovalCompletes` (liveness): a removal that started always ends with the
  account removed and its folder path swept. It assumes turns end, a
  removal's suspends and steps run once they can, and the start's steps run.
  It does not assume that any process from before a restart exits by itself.

## Scenario

One agent with the `default` account and two more accounts. Both are added,
opened and removable. The first is added as "w", renamed once to "x", and
opened by the eraser. The second is added as "x", so its add and the rename
compete for one label. A chat's harness opens it for turns and stays alive
between them, and a status check opens it once. At most one crash. Each
opening runs once, and the harness takes any number of turns. A remove is
modelled as reading the revision and marking in one step; its own expected
revision check is not modelled separately. The removal's logout is one step:
its own admission on the removing row, the process and its end. The folder
delete and the row delete are one step: a crash between them leaves a
removing row with no folder, which nothing can open and the next start
finishes. A terminal sign-in can make the folder of a removed account again
between the row delete and the sweep after it.

To stay inside the checker's bound, `ControlScope` keeps three parts apart:
a rename is not explored together with a crash, and the status check is not
explored together with a crash or with a rename. A crash with an opening
that ends on its own is still explored through the eraser, and a status
check during a removal and after a row delete is explored without a crash.
After a crash, only the eraser's group is explored staying alive past the
start (with the harness idle or ended and the other account left alone
meanwhile); the harness's group is always ended at start. These are bounds
on the search, not claims about the product.

`CHECK_DEADLOCK` is off because every run ends: once all openings and
removals are done nothing is left to do, and that is the intended end, not a
stuck state. `RemovalCompletes` is checked as a temporal property, with weak
fairness on `End`, `GoBusy`, `Suspend`, `EndOld`, `Logout`, `Delete`,
`SweepAfter` and `Sweep`. There is no fair step by which an old process exits
on its own. The crash bound is a state constraint, which the checker warns
can hide some liveness failures; it is the same bound the safety rules use.
The project checker confirms a temporal property that holds, but when one
breaks the checker's report does not name it, so it cannot be a control's
expected rule. `RemovalNeverStuck` is the safety stand-in a control can
break, and the two controls that target it turn `RemovalCompletes` into a
plain safety rule so their runs end with a named result.

## What the model assumes

- The process record is written at admission, before the process starts, and
  deleted when the process ends. "Starts" means runs its own program: the
  code forks the child and holds it on a pipe until the record names its
  group, and a child whose gateway died while it was held exits unrun. A record whose process is already gone when
  the start reads it is simply deleted. A process from before a restart that
  exits by itself only shortens the start's work, so the model leaves that
  step out.
- The start can tell a record from an older gateway run from its own, by the
  run id in the record, and can tell a still-running group from a reused
  process id, by the recorded start time.
- A group "still runs" when it was recorded in this boot and its leader is
  there with the recorded start time, or its leader has exited and a member
  that started at or after the leader remains. Once a group has emptied, its
  id can be handed out again; a new group of that id whose leader exited and
  whose members started later would be taken for the old one. Within one
  boot that needs the id to wrap around while the gateway is down, which the
  model treats as not happening.
- Ending a process group ends every process in it, but the start cannot
  always confirm it in time (a process can sit in uninterruptible I/O). A
  group not confirmed gone keeps its record, its account admits nothing
  (not even a removal's logout) until a later look finds it gone, and the
  gateway still serves every other account. A harness that started its own
  separate group is not covered; the plan's harnesses do not.
- A terminal sign-in makes the folder again only between the row delete and
  the sweep after the removal, and, after the sweep, only for one account
  after the model's one crash (to keep the state space in bounds). One still open after that sweep would leave a
  folder with no row until the next start sweep; nothing opens it, because
  the account id is never reused. The person is told to sign out in that
  agent if they had a sign-in open.
- A row that is removing counts for label uniqueness until it is deleted.
- An add, rename or default chosen commits together with its change record
  in one store transaction, so the model treats each as one step: no state
  has the change without its record, or the record without the change.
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
| `Check`: a status check opens the folder of an account being removed | `StatusAdmission` | Let a status check open the folder of any account id it was given | `NoProcessOnGoneFolder` |
| `GoBusy`: a removal marks the account and suspends the harness between a next turn's check and going busy | `SubmissionLock` | Check the account for the next turn, then go busy in a later step | `LeaseOnlyFromActive` |
| `Logout`: the removal runs while a chat still runs on the account | `WaitLeases` | Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| `Crash`: the gateway is killed and its harness keeps running with no lease, and the start cannot confirm its group ended | `HoldUnconfirmed` | Forget an older run's group the start could not confirm ended | `CleanupOnlyWithoutProcesses` |
| `Crash`: the gateway stops, the task owning a running harness is cancelled and drops its lease | `KeepOnStop` | Delete the record of a process whose lease a stop dropped while it ran | `CleanupOnlyWithoutProcesses` |
| `Crash`: a harness from before the restart never exits by itself | `ReapOld` | Trust that harnesses from before a restart exit by themselves | `RemovalNeverStuck` |
| `End`: a turn ends and a followed chat keeps its harness alive, idle, holding the lease | `SuspendIdle` | Wait for idle harnesses to end by themselves instead of suspending them | `RemovalNeverStuck` |
| `Suspend`: a removal reaches for a harness on another account | `PerAccount` | Suspend every idle harness of the agent, not only those on the removed account | `OtherAccountUntouched` |
| `CommitRow`: the row commits before its folder exists | `FolderFirst` | Commit the row before making the folder | `ActiveRowHasFolder` |
| `MarkRemoving`: a remove names the default account | `ProtectDefault` | Remove the default account like any other | `DefaultNeverRemoved` |
| `Rename`: a removal commits after the person read the account | `CheckRevision` | Rename without comparing the revision it read | `RenameSawCurrent` |
| `Rename`: another add took the label first | `LabelCheck` | Add or rename without checking the label is free | `LabelsUnique` |
| `Sweep`: the start sweep runs while an add is in flight | `SweepAtStart` | Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |
| `Recreate`: a terminal sign-in makes the folder of a removed account again | `SweepAfterRemoval` | Finish a removal without sweeping its folder path again | `GoneFolderSwept` |
| `SweepAfter`: the sweep after a removal runs while another add is in flight | `SweepOwnPath` | Sweep every account folder that has no row after a removal | `ActiveRowHasFolder` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-accounts.mjs` edits the spec
in memory. A weakened model reaches many more states, so each control narrows
`ControlScope` to the part its defence guards: most to no crash and no status
check, some also to no rename, and the restart controls to one crash with no
rename and no status check. The status control keeps the status check and
drops the crash and the rename. Each narrowed scope still holds the window
its control attacks. Many controls also break `ProcessHasFolder`,
`NoProcessOnGoneFolder`, `CleanupOnlyWithoutProcesses` or
`OrphanNeverReferenced`, which follow from the rule they target.

| Probe | Expected to break |
| --- | --- |
| Check the account is active, then take the lease in a later step | `LeaseOnlyFromActive` |
| Open the eraser without the admission a turn goes through | `CleanupOnlyWithoutProcesses` |
| Let a status check open the folder of any account id it was given | `NoProcessOnGoneFolder` |
| Check the account for the next turn, then go busy in a later step | `LeaseOnlyFromActive` |
| Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| Forget an older run's group the start could not confirm ended | `CleanupOnlyWithoutProcesses` |
| Delete the record of a process whose lease a stop dropped while it ran | `CleanupOnlyWithoutProcesses` |
| Trust that harnesses from before a restart exit by themselves | `RemovalNeverStuck` |
| Wait for idle harnesses to end by themselves instead of suspending them | `RemovalNeverStuck` |
| Suspend every idle harness of the agent, not only those on the removed account | `OtherAccountUntouched` |
| Commit the row before making the folder | `ActiveRowHasFolder` |
| Remove the default account like any other | `DefaultNeverRemoved` |
| Rename without comparing the revision it read | `RenameSawCurrent` |
| Add or rename without checking the label is free | `LabelsUnique` |
| Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |
| Finish a removal without sweeping its folder path again | `GoneFolderSwept` |
| Sweep every account folder that has no row after a removal | `ActiveRowHasFolder` |
| Witness: a removal suspends the idle harness on its account, then completes | `Witness` |
| Witness: one account is removed while a harness on the other runs | `Witness` |
| Witness: a removal waits for the eraser's lease | `Witness` |
| Witness: a removal waits for a status check's lease | `Witness` |
| Witness: the gateway serves while a group from before the restart is not yet confirmed gone | `Witness` |
| Witness: the start ends a harness from before the restart, then a removal completes | `Witness` |
| Witness: a terminal sign-in makes the folder of a removed account again | `Witness` |
| Witness: a crash leaves an orphan folder, the start sweeps it, and another account is added | `Witness` |
| Witness: a rename is applied and the eraser runs on the renamed account | `Witness` |

The counterexamples show the windows each control attacks. Forgetting an
unconfirmed group: the eraser is running, the gateway is killed, the start
cannot confirm its group ended and serves, a remove marks the account, and
the logout runs while the old eraser still reads the folder. Trusting old harnesses: the same restart, then the
removal waits on an old process that nothing will end. The next-turn control:
the turn checks the account, a remove marks it, and the turn goes busy on a
removing account. The status control: a remove marks the account and logs
out, a status check opens the folder, and the row and folder are deleted
under it. The
sweep that deletes every folder with no row: one account's removal sweeps
while another account's add has made its folder, and that add then commits
with no folder. `OrphanNeverReferenced` has no control of its own. It holds
because account ids are never reused.
