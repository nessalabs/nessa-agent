---------------------------- MODULE AgentAccounts ----------------------------
EXTENDS Naturals

CONSTANTS Default, Acct1, Acct2, Launches, None

AtomicLease == TRUE     \* FALSE: a launch checks the account is active, then takes its lease in a later step
WaitLeases == TRUE      \* FALSE: a removal logs out and deletes the folder without waiting for leases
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
Target(l) == Acct1
Removable == {Default, Acct1}

RowStates == {"None", "Active", "Removing"}
AddStates == {"Idle", "FolderMade", "RowOnly", "Committed", "Refused", "Orphaned", "Swept"}
RemoveStates == {"Idle", "Waiting", "LoggedOut", "FolderDeleted", "Removed"}
LaunchStates == {"Idle", "Checked", "Running", "Ended"}

VARIABLES row, folder, label, rev, add, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting

vars == <<row, folder, label, rev, add, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

ControlScope == crashes <= 1

TypeOK ==
  /\ row \in [Ids -> RowStates]
  /\ folder \in [Ids -> BOOLEAN]
  /\ label \in [Ids -> Labels \cup {None}]
  /\ rev \in [Ids -> Nat]
  /\ add \in [Accts -> AddStates]
  /\ rm \in [Ids -> RemoveStates]
  /\ lpc \in [Launches -> LaunchStates]
  /\ granted \in [Launches -> RowStates \cup {None}]
  /\ rpc \in {"Idle", "Read", "Done"}
  /\ rexp \in Nat
  /\ rseen \in RowStates \X (Labels \cup {None})
  /\ rreplaced \in RowStates \X (Labels \cup {None})
  /\ ranswer \in {"none", "applied", "refused"}
  /\ waited \in BOOLEAN
  /\ crashes \in Nat
  /\ starting \in BOOLEAN

Init ==
  /\ row = [a \in Ids |-> IF a = Default THEN "Active" ELSE "None"]
  /\ folder = [a \in Ids |-> a = Default]
  /\ label = [a \in Ids |-> IF a = Default THEN "p" ELSE None]
  /\ rev = [a \in Ids |-> 0]
  /\ add = [a \in Accts |-> "Idle"]
  /\ rm = [a \in Ids |-> "Idle"]
  /\ lpc = [l \in Launches |-> "Idle"]
  /\ granted = [l \in Launches |-> None]
  /\ rpc = "Idle"
  /\ rexp = 0
  /\ rseen = <<"None", None>>
  /\ rreplaced = <<"None", None>>
  /\ ranswer = "none"
  /\ waited = FALSE
  /\ crashes = 0
  /\ starting = FALSE

Serving == ~SweepAtStart \/ ~starting
Leased(a) == \E l \in Launches : Target(l) = a /\ lpc[l] = "Running"
LabelFree(a, x) == ~LabelCheck \/ \A b \in Ids \ {a} : row[b] = "None" \/ label[b] # x

MakeFolder(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "Idle" ELSE "RowOnly"
  /\ FolderFirst => LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = TRUE]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "FolderMade" ELSE "Committed"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

CommitRow(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "FolderMade" ELSE "Idle"
  /\ LabelFree(a, AddLabel(a))
  /\ row' = [row EXCEPT ![a] = "Active"]
  /\ label' = [label EXCEPT ![a] = AddLabel(a)]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "Committed" ELSE "RowOnly"]
  /\ UNCHANGED <<folder, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

RefuseAdd(a) ==
  /\ Serving
  /\ add[a] \in {"Idle", "FolderMade"}
  /\ ~LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ add' = [add EXCEPT ![a] = "Refused"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

Launch(l) ==
  /\ Serving
  /\ lpc[l] = "Idle"
  /\ row[Target(l)] = "Active"
  /\ lpc' = [lpc EXCEPT ![l] = IF AtomicLease THEN "Running" ELSE "Checked"]
  /\ granted' = [granted EXCEPT ![l] = IF AtomicLease THEN row[Target(l)] ELSE None]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

Grant(l) ==
  /\ lpc[l] = "Checked"
  /\ lpc' = [lpc EXCEPT ![l] = "Running"]
  /\ granted' = [granted EXCEPT ![l] = row[Target(l)]]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

End(l) ==
  /\ lpc[l] = "Running"
  /\ lpc' = [lpc EXCEPT ![l] = "Ended"]
  /\ waited' = (waited \/ rm[Target(l)] = "Waiting")
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

RenameRead ==
  /\ Serving
  /\ rpc = "Idle"
  /\ row[Acct1] = "Active"
  /\ rpc' = "Read"
  /\ rexp' = rev[Acct1]
  /\ rseen' = <<row[Acct1], label[Acct1]>>
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, rreplaced, ranswer, waited, crashes, starting>>

RenameOk == (~CheckRevision \/ rev[Acct1] = rexp) /\ row[Acct1] # "None" /\ LabelFree(Acct1, NewLabel)

Rename ==
  /\ rpc = "Read"
  /\ RenameOk
  /\ rreplaced' = <<row[Acct1], label[Acct1]>>
  /\ label' = [label EXCEPT ![Acct1] = NewLabel]
  /\ rev' = [rev EXCEPT ![Acct1] = rev[Acct1] + 1]
  /\ rpc' = "Done"
  /\ ranswer' = "applied"
  /\ UNCHANGED <<row, folder, add, rm, lpc, granted, rexp, rseen, waited, crashes, starting>>

RefuseRename ==
  /\ rpc = "Read"
  /\ ~RenameOk
  /\ rpc' = "Done"
  /\ ranswer' = "refused"
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, rexp, rseen, rreplaced, waited, crashes, starting>>

MarkRemoving(a) ==
  /\ Serving
  /\ a # Default \/ ~ProtectDefault
  /\ row[a] = "Active"
  /\ rm[a] = "Idle"
  /\ row' = [row EXCEPT ![a] = "Removing"]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Waiting"]
  /\ UNCHANGED <<folder, label, add, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

Logout(a) ==
  /\ Serving
  /\ rm[a] = "Waiting"
  /\ WaitLeases => ~Leased(a)
  /\ rm' = [rm EXCEPT ![a] = "LoggedOut"]
  /\ UNCHANGED <<row, folder, label, rev, add, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

DeleteFolder(a) ==
  /\ Serving
  /\ rm[a] = "LoggedOut"
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ rm' = [rm EXCEPT ![a] = "FolderDeleted"]
  /\ UNCHANGED <<row, label, rev, add, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

DeleteRow(a) ==
  /\ Serving
  /\ rm[a] = "FolderDeleted"
  /\ row' = [row EXCEPT ![a] = "None"]
  /\ label' = [label EXCEPT ![a] = None]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Removed"]
  /\ UNCHANGED <<folder, add, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes, starting>>

Crash ==
  /\ crashes = 0
  /\ lpc' = [l \in Launches |-> IF lpc[l] \in {"Checked", "Running"} THEN "Ended" ELSE lpc[l]]
  /\ add' = [a \in Accts |-> IF add[a] = "FolderMade" THEN "Orphaned" ELSE add[a]]
  /\ rm' = [a \in Ids |-> IF rm[a] = "LoggedOut" THEN "Waiting" ELSE rm[a]]
  /\ rpc' = IF rpc = "Read" THEN "Done" ELSE rpc
  /\ crashes' = crashes + 1
  /\ starting' = TRUE
  /\ UNCHANGED <<row, folder, label, rev, granted, rexp, rseen, rreplaced, ranswer, waited>>

Sweep ==
  /\ starting
  /\ folder' = [a \in Ids |-> IF a \in Accts /\ row[a] = "None" THEN FALSE ELSE folder[a]]
  /\ add' = [a \in Accts |-> IF add[a] = "Orphaned" THEN "Swept" ELSE add[a]]
  /\ starting' = FALSE
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, waited, crashes>>

Next ==
  \/ Crash \/ Sweep \/ RenameRead \/ Rename \/ RefuseRename
  \/ \E a \in Accts : MakeFolder(a) \/ CommitRow(a) \/ RefuseAdd(a)
  \/ \E a \in Removable : MarkRemoving(a) \/ Logout(a) \/ DeleteFolder(a) \/ DeleteRow(a)
  \/ \E l \in Launches : Launch(l) \/ Grant(l) \/ End(l)

Spec == Init /\ [][Next]_vars

LeaseOnlyFromActive ==
  \A l \in Launches : lpc[l] = "Running" => granted[l] = "Active"

FolderGoneOnlyWithoutLeases ==
  \A a \in Ids : rm[a] \in {"LoggedOut", "FolderDeleted", "Removed"} => ~Leased(a)

RunningLaunchHasFolder ==
  \A l \in Launches : lpc[l] = "Running" => folder[Target(l)]

ActiveRowHasFolder ==
  \A a \in Ids : row[a] = "Active" => folder[a]

DefaultNeverRemoved ==
  row[Default] = "Active" /\ rm[Default] = "Idle"

LabelsUnique ==
  \A a, b \in Ids : (a # b /\ row[a] # "None" /\ row[b] # "None") => label[a] # label[b]

OrphanNeverReferenced ==
  \A a \in Accts : add[a] \in {"Orphaned", "Swept"} => (row[a] = "None" /\ ~Leased(a))

RenameSawCurrent ==
  ranswer = "applied" => rreplaced = rseen

Witness == TRUE
=============================================================================
