---
id: gateway-agent-accounts
title: "Keep several accounts for an agent"
kind: statechart
status: proposed
parent: gateway
summary: "The gateway's account registry is the one owner of an agent's
  accounts. It makes an account's folder before the row commits, renames only at
  the revision the person saw, and removes an account only after no launch holds
  it. A launch takes its lease in the same step that checks the account is
  active. The default account always exists."
sources:
  - docs/design/agent-accounts.md
  - crates/nessa-gateway/src/agents/application/ports.rs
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
      label: "launch [active] / take lease (one step)"
    section: A launch takes a lease
  - diagram: 0
    edge:
      from: Active
      to: Active
      label: "rename [revision matches, label free]"
    section: Renaming at the revision the person saw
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
  - id: launch-lease
    title: A launch checks the account is active and takes its lease in one step
    anchor:
      {
        diagram: 0,
        edge: { from: Active, to: Active, label: "launch [active] / take lease (one step)" }
      }
    dependsOn: [ registry-store ]
  - id: removal-wait
    title: Remove marks the account removing and waits for its leases
    anchor: { diagram: 0, node: Waiting }
    dependsOn: [ launch-lease, default-account ]
  - id: removal-cleanup
    title: After the last lease, run the agent's logout, then delete folder and row
    anchor:
      {
        diagram: 0,
        edge:
          {
            from: Waiting,
            to: LoggedOut,
            label: "no lease left / agent logout (best effort)"
          }
      }
    dependsOn: [ removal-wait ]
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
    Launch: "A launch finds the account active and starts."
    Grant: "A launch that found the account active earlier now takes its lease."
    End: "The launched agent exits and its lease drops."
    RenameRead: "The person reads the account and its revision."
    Rename: "The rename commits the new label and moves the revision."
    RefuseRename: "The revision moved or the label is taken, so the rename is refused."
    MarkRemoving: "A remove marks the account removing and moves its revision, so no
      new launch can take it."
    Logout: "No lease is left, so the registry runs the agent's own logout with the
      account's environment."
    DeleteFolder: "The registry deletes the account's folder."
    DeleteRow: "The registry deletes the account's row."
    Crash: "The gateway dies; its launches end, an add in flight leaves its folder,
      and a logout in flight must run again."
    Sweep: "The next start deletes every account folder that has no row, before it
      serves."
modelCheck:
  sourceRevision: "cf177f7e809decf513ef09754bfcb1931671c3d2"
  checker: tlc-1.7.4
  date: 2026-12-07T00:26:12.021Z
  config: tla/services/gateway/AgentAccounts.cfg
  modelDigest: 0cc8a44ae0c8725720a3eb70f76095620136d50172675b3e3290e28743adc860
  states: 1700
  held:
    - TypeOK
    - LeaseOnlyFromActive
    - FolderGoneOnlyWithoutLeases
    - RunningLaunchHasFolder
    - ActiveRowHasFolder
    - DefaultNeverRemoved
    - LabelsUnique
    - OrphanNeverReferenced
    - RenameSawCurrent
    - Witness
  broke: []
  unchecked: []
---
# Keep several accounts for an agent

A person can keep more than one account for an agent, such as a personal and
a work sign-in for the same coding agent. The gateway's account registry is the
one owner of these accounts. It decides which accounts exist, makes and
deletes each account's folder, and is the only place a launch gets an
account from. This page covers adding, renaming and removing an account, the
`default` account, and the lease a launch holds on its account. Sign-in state
and a chat's choice of account have their own pages.

## Who owns what

| Fact | Owner | Others |
| --- | --- | --- |
| Which accounts exist, their labels and revisions | The account registry's rows in the gateway store | Read through `agentAccount.list` |
| An account's folder on disk | The account registry (made on add, deleted on remove or by the start sweep) | The agent writes its own login inside it |
| The login inside a folder | The agent's own login and logout | Nessa never reads or copies it |
| Whether a launch may use an account | The registry, in the one step that grants the lease | A launch never keeps its own copy of the answer |
| How long a removal waits | The leases of running launches | The removal only waits; it never ends a launch |

The plan these rules come from is [Several accounts per agent](../../../design/agent-accounts.md).
The lease follows the shape of the existing launch lease in
[`ports.rs`](../../../../crates/nessa-gateway/src/agents/application/ports.rs):
a value the launcher holds while the process runs, dropped when it ends.

## The account lifecycle

```mermaid card=lifecycle title="One agent account"
stateDiagram-v2
    [*] --> DefaultAccount: always exists
    DefaultAccount --> DefaultAccount: rename or launch (never removed)
    [*] --> FolderMade: add [label free] / make folder (0700)
    FolderMade --> Active: commit row (revision 1)
    FolderMade --> Refused: label taken / delete folder
    FolderMade --> Orphaned: crash before the row commits
    Orphaned --> Swept: next start sweeps folders with no row
    Active --> Active: rename [revision matches, label free]
    Active --> Active: launch [active] / take lease (one step)
    Active --> Waiting: remove [not default] / mark removing
    Waiting --> LoggedOut: no lease left / agent logout (best effort)
    LoggedOut --> Waiting: crash (logout runs again)
    LoggedOut --> FolderDeleted: delete folder
    FolderDeleted --> Removed: delete row
    Refused --> [*]
    Swept --> [*]
    Removed --> [*]
    Waiting: Removing, waiting for leases
    class DefaultAccount working
    class FolderMade working
    class Active working
    class Waiting waiting
    class LoggedOut working
    class FolderDeleted working
    class Refused refused
    class Orphaned uncertain
    class Swept ended
    class Removed ended
```

Follow one account from start to end. The person adds "Work" for an agent. The
registry checks the label is free, makes `accounts/<agent>/<id>/` with mode
0700, then commits the row at revision 1. The account is active. A chat on it
launches the agent with its home variable set to that folder, and the launch
holds a lease. Later the person removes "Work". The registry marks it
removing, so no new launch can take it, and waits. When the chat's agent
exits and its lease drops, the registry runs the agent's own logout with the
account's environment, deletes the folder, and deletes the row.

## The default account

`default` is the gateway's inherited home and login, the way every chat runs
today. It always exists. It can be renamed but never removed: a remove of
`default` is refused before anything is marked. Its home is not Nessa's to
delete, so no step on this page touches it.

## Adding an account

An add makes the folder first and commits the row second. So a committed
active row always has its folder, and a launch that finds an active row finds
a folder to point the agent at. The label is checked when the add starts and
again in the commit, because another add or a rename may take it in between.
A refused add deletes the folder it made.

### A crash during an add

If the gateway dies after the folder is made and before the row commits, the
folder is left with no row. Nothing refers to it: account ids are fresh, so
no later add or launch can name it. The next start deletes every account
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

## A launch takes a lease

A launch asks the registry for its account. The registry checks the account
is active and grants the lease in one step, under the same lock that marks an
account removing. If the check and the grant were two steps, a removal could
mark the account between them, and the launch would then hold a lease on an
account that is already being removed. Its folder could be deleted under it.

## Removing an account

Removing marks the row removing and moves its revision. From then on no new
launch can take the account. The registry waits until every lease on the
account has dropped. Only then does it run the agent's own logout with the
account's environment (best effort, so the system keychain entry for that folder
goes too), delete the folder, and delete the row. Chats that still name the
account refuse their next turn with `account_unavailable`; that is owned by
the chat's account page, not here.

If the gateway dies during a removal, the row is still removing in the store.
The next start carries the removal on. A logout that may not have finished
runs again; a logout is safe to repeat.

## Rules

- `LeaseOnlyFromActive`: every live lease was granted while its account was
  active.
- `FolderGoneOnlyWithoutLeases`: the logout and the folder delete of a
  removal happen only when the account has no live lease.
- `RunningLaunchHasFolder`: a running launch's account folder exists.
- `ActiveRowHasFolder`: an active account row always has its folder.
- `DefaultNeverRemoved`: the default account is always active and never
  marked removing.
- `LabelsUnique`: no two existing rows of one agent share a label.
- `OrphanNeverReferenced`: a folder left by a crashed add never gets a row or
  a lease.
- `RenameSawCurrent`: an applied rename replaced exactly the account state
  the person read.

## Scenario

One agent with the `default` account and two more accounts. The first is
added as "w", renamed once to "x", launched by two launches and can be
removed. The second is added as "x", so its add and the rename compete for
one label. At most one crash. The second account is never launched or
removed, to keep the model under the checker's state limit. A remove is
modelled as reading the revision and marking in one step; its own expected
revision check is not modelled separately.

## What the model assumes

- A gateway crash ends every launch it started. Leases are held in memory,
  so an agent process that outlived the gateway would no longer hold one. The
  plan does not say this yet; the harness must end its agents when the
  gateway dies, or the start must wait for them.
- A row that is removing counts for label uniqueness until it is deleted.
- An `apiKey` account's empty folder follows the same lifecycle as a
  `folder` account. The plan names that folder but not who deletes it.
- A failed logout can leave a system keychain entry for a folder that no longer
  exists. Account ids are never reused, so no later account reads it, but
  nothing removes it either.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Grant`: a removal marks the account between a launch's check and its lease | `AtomicLease` | Check the account is active, then take the lease in a later step | `LeaseOnlyFromActive` |
| `Logout`: the removal runs while a chat still runs on the account | `WaitLeases` | Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| `CommitRow`: the row commits before its folder exists | `FolderFirst` | Commit the row before making the folder | `ActiveRowHasFolder` |
| `MarkRemoving`: a remove names the default account | `ProtectDefault` | Remove the default account like any other | `DefaultNeverRemoved` |
| `Rename`: a removal commits after the person read the account | `CheckRevision` | Rename without comparing the revision it read | `RenameSawCurrent` |
| `Rename`: another add took the label first | `LabelCheck` | Add or rename without checking the label is free | `LabelsUnique` |
| `Sweep`: the start sweep runs while an add is in flight | `SweepAtStart` | Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/agent-accounts.mjs` edits the spec
in memory. A weakened model reaches many more states, so most controls also
narrow `ControlScope` to no crash, or to an untouched second account, so the
whole run stays under the checker's state limit. Each narrowed scope still
holds the window its control attacks. Some controls also break
`RunningLaunchHasFolder`, which only follows from the rule they target.

| Probe | Expected to break |
| --- | --- |
| Check the account is active, then take the lease in a later step | `LeaseOnlyFromActive` |
| Log out and delete the folder without waiting for leases | `FolderGoneOnlyWithoutLeases` |
| Commit the row before making the folder | `ActiveRowHasFolder` |
| Remove the default account like any other | `DefaultNeverRemoved` |
| Rename without comparing the revision it read | `RenameSawCurrent` |
| Add or rename without checking the label is free | `LabelsUnique` |
| Serve before the start sweep, so the sweep may run later | `ActiveRowHasFolder` |
| Witness: a removal waits for a running launch, then completes | `Witness` |
| Witness: a crash leaves an orphan folder, the start sweeps it, and another account is added | `Witness` |
| Witness: a rename is applied and a launch runs on the renamed account | `Witness` |

`RunningLaunchHasFolder` and `OrphanNeverReferenced` have no control of their
own. The first follows from the lease and folder-first rules, and the
controls above reach a running launch with no folder only after a closer
rule breaks. The second holds because account ids are never reused.
