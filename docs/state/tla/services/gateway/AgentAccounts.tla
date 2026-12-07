---------------------------- MODULE AgentAccounts ----------------------------
EXTENDS Naturals

CONSTANTS Default, Acct1, Acct2, Harness, Eraser, None

AtomicLease == TRUE     \* FALSE: a launch checks the account is active, then takes its lease in a later step
OneAdmission == TRUE    \* FALSE: the eraser opens the account's folder without the admission a turn goes through
WaitLeases == TRUE      \* FALSE: a removal logs out and deletes the folder without waiting for leases
UseEvidence == TRUE     \* FALSE: after a restart a removal carries on without waiting for harnesses from before it
SuspendIdle == TRUE     \* FALSE: a removal waits for idle harnesses to end by themselves instead of suspending them
PerAccount == TRUE      \* FALSE: a removal suspends every idle harness of the agent, not only those on its account
FolderFirst == TRUE     \* FALSE: an add commits the row before it makes the folder
CheckRevision == TRUE   \* FALSE: a rename commits without comparing the revision it read
ProtectDefault == TRUE  \* FALSE: the default account can be removed like any other
LabelCheck == TRUE      \* FALSE: an add or a rename does not check the label is free
SweepAtStart == TRUE    \* FALSE: the gateway serves before the start sweep, and the sweep may run later

Accts == {Acct1, Acct2}
Ids == {Default} \cup Accts
Labels == {"p", "w", "x"}
AddLabel(a) == IF a = Acct1 THEN "w" ELSE "x"
NewLabel == "x"
Opens == {Harness, Eraser}
Target(l) == IF l = Harness THEN Acct2 ELSE Acct1
Kind(l) == IF l = Eraser THEN "erase" ELSE "turn"

RowStates == {"None", "Active", "Removing"}
AddStates == {"Idle", "FolderMade", "RowOnly", "Committed", "Refused", "Orphaned", "Swept"}
RemoveStates == {"Idle", "Waiting", "LoggedOut", "Removed"}
OpenStates == {"Idle", "Checked", "Busy", "Warm", "Stray", "Lost", "Suspended", "Ended"}

VARIABLES row, folder, label, rev, add, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting

vars == <<row, folder, label, rev, add, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

ControlScope == crashes <= 1

TypeOK ==
  /\ row \in [Ids -> RowStates]
  /\ folder \in [Ids -> BOOLEAN]
  /\ label \in [Ids -> Labels \cup {None}]
  /\ rev \in [Ids -> Nat]
  /\ add \in [Accts -> AddStates]
  /\ rm \in [Ids -> RemoveStates]
  /\ lpc \in [Opens -> OpenStates]
  /\ granted \in [Opens -> RowStates \cup {None}]
  /\ used \in [Opens -> BOOLEAN]
  /\ rpc \in {"Idle", "Read", "Done"}
  /\ rexp \in Nat
  /\ rseen \in RowStates \X (Labels \cup {None})
  /\ rreplaced \in RowStates \X (Labels \cup {None})
  /\ ranswer \in {"none", "applied", "refused"}
  /\ crashes \in Nat
  /\ starting \in BOOLEAN

Init ==
  /\ row = [a \in Ids |-> IF a = Default THEN "Active" ELSE "None"]
  /\ folder = [a \in Ids |-> a = Default]
  /\ label = [a \in Ids |-> IF a = Default THEN "p" ELSE None]
  /\ rev = [a \in Ids |-> 0]
  /\ add = [a \in Accts |-> "Idle"]
  /\ rm = [a \in Ids |-> "Idle"]
  /\ lpc = [l \in Opens |-> "Idle"]
  /\ granted = [l \in Opens |-> None]
  /\ used = [l \in Opens |-> FALSE]
  /\ rpc = "Idle"
  /\ rexp = 0
  /\ rseen = <<"None", None>>
  /\ rreplaced = <<"None", None>>
  /\ ranswer = "none"
  /\ crashes = 0
  /\ starting = FALSE

Serving == ~SweepAtStart \/ ~starting
Held(l) == lpc[l] \in {"Busy", "Warm"}
Alive(l) == lpc[l] \in {"Busy", "Warm", "Stray", "Lost"}
Leased(a) == \E l \in Opens : Target(l) = a /\ Held(l)
Running(a) == \E l \in Opens : Target(l) = a /\ Alive(l)
OldUse(a) == \E l \in Opens : Target(l) = a /\ used[l] /\ ~Held(l)
Admitted(l) == row[Target(l)] = "Active"
LabelFree(a, x) == ~LabelCheck \/ \A b \in Ids \ {a} : row[b] = "None" \/ label[b] # x

MakeFolder(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "Idle" ELSE "RowOnly"
  /\ FolderFirst => LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = TRUE]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "FolderMade" ELSE "Committed"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

CommitRow(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "FolderMade" ELSE "Idle"
  /\ LabelFree(a, AddLabel(a))
  /\ row' = [row EXCEPT ![a] = "Active"]
  /\ label' = [label EXCEPT ![a] = AddLabel(a)]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "Committed" ELSE "RowOnly"]
  /\ UNCHANGED <<folder, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

RefuseAdd(a) ==
  /\ Serving
  /\ add[a] \in {"Idle", "FolderMade"}
  /\ ~LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ add' = [add EXCEPT ![a] = "Refused"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A turn's opening. The admission checks the account is active, takes the
\* lease and records the process use durably before the harness starts.
Launch(l) ==
  /\ Serving
  /\ Kind(l) = "turn"
  /\ lpc[l] = "Idle"
  /\ Admitted(l)
  /\ lpc' = [lpc EXCEPT ![l] = IF AtomicLease THEN "Busy" ELSE "Checked"]
  /\ granted' = [granted EXCEPT ![l] = IF AtomicLease THEN row[Target(l)] ELSE None]
  /\ used' = [used EXCEPT ![l] = AtomicLease]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

Grant(l) ==
  /\ lpc[l] = "Checked"
  /\ lpc' = [lpc EXCEPT ![l] = "Busy"]
  /\ granted' = [granted EXCEPT ![l] = row[Target(l)]]
  /\ used' = [used EXCEPT ![l] = TRUE]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The eraser deletes a chat's native session, which lives in the account's
\* folder. It is an opening like a turn and goes through the same admission.
Erase(l) ==
  /\ Serving
  /\ Kind(l) = "erase"
  /\ lpc[l] = "Idle"
  /\ IF OneAdmission THEN Admitted(l) ELSE row[Target(l)] # "None"
  /\ lpc' = [lpc EXCEPT ![l] = IF OneAdmission THEN "Busy" ELSE "Stray"]
  /\ granted' = [granted EXCEPT ![l] = IF OneAdmission THEN row[Target(l)] ELSE None]
  /\ used' = [used EXCEPT ![l] = OneAdmission]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A turn ends and its harness stays alive, idle, holding the lease. An
\* eraser's process ends with its work.
End(l) ==
  /\ lpc[l] \in {"Busy", "Stray"}
  /\ lpc' = [lpc EXCEPT ![l] = IF lpc[l] = "Busy" /\ Kind(l) = "turn" THEN "Warm" ELSE "Ended"]
  /\ used' = [used EXCEPT ![l] = lpc[l] = "Busy" /\ Kind(l) = "turn"]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

NextTurn(l) ==
  /\ Serving
  /\ lpc[l] = "Warm"
  /\ Admitted(l)
  /\ lpc' = [lpc EXCEPT ![l] = "Busy"]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A removal ends the idle harnesses on its account: their process ends,
\* the lease drops and the use record is released.
Suspend(l) ==
  /\ Serving
  /\ SuspendIdle
  /\ lpc[l] = "Warm"
  /\ IF PerAccount THEN row[Target(l)] = "Removing" ELSE \E a \in Accts : row[a] = "Removing"
  /\ lpc' = [lpc EXCEPT ![l] = "Suspended"]
  /\ used' = [used EXCEPT ![l] = FALSE]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A harness from before a restart exits, and the start sees its use
\* record's process gone and releases it.
Exit(l) ==
  /\ lpc[l] = "Lost"
  /\ lpc' = [lpc EXCEPT ![l] = "Ended"]
  /\ used' = [used EXCEPT ![l] = FALSE]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

RenameRead ==
  /\ Serving
  /\ rpc = "Idle"
  /\ row[Acct1] = "Active"
  /\ rpc' = "Read"
  /\ rexp' = rev[Acct1]
  /\ rseen' = <<row[Acct1], label[Acct1]>>
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, used, rreplaced, ranswer, crashes, starting>>

RenameOk == (~CheckRevision \/ rev[Acct1] = rexp) /\ row[Acct1] # "None" /\ LabelFree(Acct1, NewLabel)

Rename ==
  /\ rpc = "Read"
  /\ RenameOk
  /\ rreplaced' = <<row[Acct1], label[Acct1]>>
  /\ label' = [label EXCEPT ![Acct1] = NewLabel]
  /\ rev' = [rev EXCEPT ![Acct1] = rev[Acct1] + 1]
  /\ rpc' = "Done"
  /\ ranswer' = "applied"
  /\ UNCHANGED <<row, folder, add, rm, lpc, granted, used, rexp, rseen, crashes, starting>>

RefuseRename ==
  /\ rpc = "Read"
  /\ ~RenameOk
  /\ rpc' = "Done"
  /\ ranswer' = "refused"
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, used, rexp, rseen, rreplaced, crashes, starting>>

MarkRemoving(a) ==
  /\ Serving
  /\ a # Default \/ ~ProtectDefault
  /\ row[a] = "Active"
  /\ rm[a] = "Idle"
  /\ row' = [row EXCEPT ![a] = "Removing"]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Waiting"]
  /\ UNCHANGED <<folder, label, add, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

Logout(a) ==
  /\ Serving
  /\ rm[a] = "Waiting"
  /\ WaitLeases => ~Leased(a)
  /\ UseEvidence => ~OldUse(a)
  /\ rm' = [rm EXCEPT ![a] = "LoggedOut"]
  /\ UNCHANGED <<row, folder, label, rev, add, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The folder is deleted, then the row. A crash between the two leaves a
\* removing row with no folder, which nothing can open and the next start
\* finishes, so the model takes both in one step.
Delete(a) ==
  /\ Serving
  /\ rm[a] = "LoggedOut"
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ row' = [row EXCEPT ![a] = "None"]
  /\ label' = [label EXCEPT ![a] = None]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Removed"]
  /\ UNCHANGED <<add, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The gateway is killed. Leases live in memory and are gone. A harness is
\* its own process group, so its process can outlive the gateway; its use
\* record stays in the store.
Crash ==
  /\ crashes = 0
  /\ lpc' = [l \in Opens |->
       CASE lpc[l] \in {"Busy", "Warm", "Stray"} -> "Lost"
         [] lpc[l] = "Checked" -> "Ended"
         [] OTHER -> lpc[l]]
  /\ add' = [a \in Accts |-> IF add[a] = "FolderMade" THEN "Orphaned" ELSE add[a]]
  /\ rm' = [a \in Ids |-> IF rm[a] = "LoggedOut" THEN "Waiting" ELSE rm[a]]
  /\ rpc' = IF rpc = "Read" THEN "Done" ELSE rpc
  /\ crashes' = crashes + 1
  /\ starting' = TRUE
  /\ UNCHANGED <<row, folder, label, rev, granted, used, rexp, rseen, rreplaced, ranswer>>

Sweep ==
  /\ starting
  /\ folder' = [a \in Ids |-> IF a \in Accts /\ row[a] = "None" THEN FALSE ELSE folder[a]]
  /\ add' = [a \in Accts |-> IF add[a] = "Orphaned" THEN "Swept" ELSE add[a]]
  /\ starting' = FALSE
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, used, rpc, rexp, rseen, rreplaced, ranswer, crashes>>

Next ==
  \/ Crash \/ Sweep \/ RenameRead \/ Rename \/ RefuseRename
  \/ \E a \in Accts : MakeFolder(a) \/ CommitRow(a) \/ RefuseAdd(a)
  \/ \E a \in Ids : MarkRemoving(a) \/ Logout(a) \/ Delete(a)
  \/ \E l \in Opens : Launch(l) \/ Grant(l) \/ Erase(l) \/ End(l) \/ NextTurn(l) \/ Suspend(l) \/ Exit(l)

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ \A l \in Opens : WF_vars(End(l)) /\ WF_vars(Suspend(l)) /\ WF_vars(Exit(l))
  /\ \A a \in Ids : WF_vars(Logout(a)) /\ WF_vars(Delete(a))
  /\ WF_vars(Sweep)

LeaseOnlyFromActive ==
  \A l \in Opens : lpc[l] = "Busy" => granted[l] = "Active"

FolderGoneOnlyWithoutLeases ==
  \A a \in Ids : rm[a] \in {"LoggedOut", "Removed"} => ~Leased(a)

CleanupOnlyWithoutProcesses ==
  \A a \in Ids : rm[a] \in {"LoggedOut", "Removed"} => ~Running(a)

ProcessHasFolder ==
  \A l \in Opens : Alive(l) => folder[Target(l)]

OtherAccountUntouched ==
  \A l \in Opens : lpc[l] = "Suspended" => row[Target(l)] \in {"Removing", "None"}

ActiveRowHasFolder ==
  \A a \in Ids : row[a] = "Active" => folder[a]

DefaultNeverRemoved ==
  row[Default] = "Active" /\ rm[Default] = "Idle"

LabelsUnique ==
  \A a, b \in Ids : (a # b /\ row[a] # "None" /\ row[b] # "None") => label[a] # label[b]

OrphanNeverReferenced ==
  \A a \in Accts : add[a] \in {"Orphaned", "Swept"} => (row[a] = "None" /\ ~Running(a))

RenameSawCurrent ==
  ranswer = "applied" => rreplaced = rseen

\* A safety stand-in for RemovalCompletes: a waiting removal always has a
\* step that fairness makes happen, a running opening that ends, an idle
\* harness to suspend, an old harness that exits, the start sweep, or its
\* own logout.
RemovalNeverStuck ==
  \A a \in Accts : rm[a] = "Waiting" =>
    \/ starting
    \/ ENABLED Logout(a)
    \/ \E l \in Opens : Target(l) = a /\ (lpc[l] \in {"Busy", "Stray", "Lost"} \/ ENABLED Suspend(l))

RemovalCompletes ==
  \A a \in Accts : rm[a] = "Waiting" ~> rm[a] = "Removed"

Witness == TRUE
=============================================================================
