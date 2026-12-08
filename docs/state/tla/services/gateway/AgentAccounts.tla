---------------------------- MODULE AgentAccounts ----------------------------
EXTENDS Naturals

CONSTANTS Default, Acct1, Acct2, Harness, Eraser, Status, None

AtomicLease == TRUE       \* FALSE: a launch checks the account is active, then takes its lease in a later step
OneAdmission == TRUE      \* FALSE: the eraser opens the account's folder without the admission a turn goes through
StatusAdmission == TRUE   \* FALSE: a status check opens the folder of any account id it was given, without the admission
SubmissionLock == TRUE    \* FALSE: a next turn checks the account, then goes busy in a later step
WaitLeases == TRUE        \* FALSE: a removal logs out and deletes the folder without waiting for leases
ReapOld == TRUE           \* FALSE: the start leaves old harnesses to exit by themselves and a removal waits for their records
HoldUnconfirmed == TRUE   \* FALSE: an older run's group the start could not confirm ended is forgotten, and its account admits openings again
KeepOnStop == TRUE        \* FALSE: a stop that drops a running process's lease deletes its record, so the next start does not know the process
SuspendIdle == TRUE       \* FALSE: a removal waits for idle harnesses to end by themselves instead of suspending them
PerAccount == TRUE        \* FALSE: a removal suspends every idle harness of the agent, not only those on its account
FolderFirst == TRUE       \* FALSE: an add commits the row before it makes the folder
CheckRevision == TRUE     \* FALSE: a rename commits without comparing the revision it read
ProtectDefault == TRUE    \* FALSE: the default account can be removed like any other
LabelCheck == TRUE        \* FALSE: an add or a rename does not check the label is free
SweepAtStart == TRUE      \* FALSE: the gateway serves before the start sweep, and the sweep may run later
SweepAfterRemoval == TRUE \* FALSE: a removal finishes without sweeping its account's folder path again
SweepOwnPath == TRUE      \* FALSE: the sweep after a removal deletes every account folder that has no row

\* BEGIN account view (agent-accounts.md, "One account view, one admission rule").
\* The same lines are in AgentAccounts, ConversationAccount and
\* AgentAccountSignIn; scripts/state-docs/account-view.test.mjs checks they agree.
Presences == {"active", "removing", "gone"}
SignInPurposes == {"turn", "resume", "read", "delivery", "app", "warmup"}
Purposes == SignInPurposes \cup {"erase", "status", "logout"}
Admissible(presence, signedIn, purpose) ==
  \/ presence = "active" /\ purpose # "logout" /\ (purpose \in SignInPurposes => signedIn)
  \/ presence = "removing" /\ purpose = "logout"
\* END account view

Accts == {Acct1, Acct2}
Ids == {Default} \cup Accts
Labels == {"p", "w", "x"}
AddLabel(a) == IF a = Acct1 THEN "w" ELSE "x"
NewLabel == "x"
Opens == {Harness, Eraser, Status}
Target(l) == IF l = Eraser THEN Acct1 ELSE Acct2
Kind(l) == CASE l = Eraser -> "erase" [] l = Status -> "status" [] OTHER -> "turn"

RowStates == {"None", "Active", "Removing"}
AddStates == {"Idle", "FolderMade", "RowOnly", "Committed", "Refused", "Orphaned", "Swept"}
RemoveStates == {"Idle", "Waiting", "LoggedOut", "Deleted", "Removed"}
OpenStates == {"Idle", "Checked", "Busy", "Warm", "Stray", "Lost", "Suspended", "Ended"}

VARIABLES row, folder, label, rev, add, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting

vars == <<row, folder, label, rev, add, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

ControlScope ==
  /\ crashes <= 1
  /\ (crashes = 0 \/ rpc = "Idle")
  /\ (crashes = 0 \/ lpc[Status] = "Idle")
  /\ (rpc = "Idle" \/ lpc[Status] = "Idle")
  /\ (starting \/ lpc[Harness] # "Lost")
  /\ (starting \/ lpc[Eraser] # "Lost" \/ (lpc[Harness] \in {"Idle", "Ended"} /\ add[Acct2] \in {"Idle", "Committed"} /\ rm[Acct2] = "Idle"))

TypeOK ==
  /\ row \in [Ids -> RowStates]
  /\ folder \in [Ids -> BOOLEAN]
  /\ label \in [Ids -> Labels \cup {None}]
  /\ rev \in [Ids -> Nat]
  /\ add \in [Accts -> AddStates]
  /\ rm \in [Ids -> RemoveStates]
  /\ lpc \in [Opens -> OpenStates]
  /\ granted \in [Opens -> RowStates \cup {None}]
  /\ taking \in [Opens -> BOOLEAN]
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
  /\ taking = [l \in Opens |-> FALSE]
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
OldRunning(a) == \E l \in Opens : Target(l) = a /\ lpc[l] = "Lost"
Presence(a) == CASE row[a] = "Active" -> "active" [] row[a] = "Removing" -> "removing" [] OTHER -> "gone"
\* The registry model keeps no sign-in state; the sign-in model owns it.
\* An older run's group the start could not confirm ended keeps its record,
\* and its account admits nothing until that group is gone.
Clear(a) == HoldUnconfirmed => ~OldRunning(a)
Admitted(l) == Admissible(Presence(Target(l)), TRUE, Kind(l)) /\ Clear(Target(l))
LabelFree(a, x) == ~LabelCheck \/ \A b \in Ids \ {a} : row[b] = "None" \/ label[b] # x
Gone(a) == rm[a] \in {"Deleted", "Removed"}
LateLogin(a) == a = Acct1 /\ crashes = 1

MakeFolder(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "Idle" ELSE "RowOnly"
  /\ FolderFirst => LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = TRUE]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "FolderMade" ELSE "Committed"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

CommitRow(a) ==
  /\ Serving
  /\ add[a] = IF FolderFirst THEN "FolderMade" ELSE "Idle"
  /\ LabelFree(a, AddLabel(a))
  /\ row' = [row EXCEPT ![a] = "Active"]
  /\ label' = [label EXCEPT ![a] = AddLabel(a)]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ add' = [add EXCEPT ![a] = IF FolderFirst THEN "Committed" ELSE "RowOnly"]
  /\ UNCHANGED <<folder, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

RefuseAdd(a) ==
  /\ Serving
  /\ add[a] \in {"Idle", "FolderMade"}
  /\ ~LabelFree(a, AddLabel(a))
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ add' = [add EXCEPT ![a] = "Refused"]
  /\ UNCHANGED <<row, label, rev, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A turn's opening. The admission checks the account is active, takes the
\* lease and writes the durable process record before the harness starts.
Launch(l) ==
  /\ Serving
  /\ Kind(l) = "turn"
  /\ lpc[l] = "Idle"
  /\ Admitted(l)
  /\ lpc' = [lpc EXCEPT ![l] = IF AtomicLease THEN "Busy" ELSE "Checked"]
  /\ granted' = [granted EXCEPT ![l] = IF AtomicLease THEN row[Target(l)] ELSE None]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

Grant(l) ==
  /\ lpc[l] = "Checked"
  /\ lpc' = [lpc EXCEPT ![l] = "Busy"]
  /\ granted' = [granted EXCEPT ![l] = row[Target(l)]]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The eraser deletes a chat's native session, which lives in the account's
\* folder. It is an opening like a turn and goes through the same admission.
Erase(l) ==
  /\ Serving
  /\ Kind(l) = "erase"
  /\ lpc[l] = "Idle"
  /\ IF OneAdmission THEN Admitted(l) ELSE row[Target(l)] # "None"
  /\ lpc' = [lpc EXCEPT ![l] = IF OneAdmission THEN "Busy" ELSE "Stray"]
  /\ granted' = [granted EXCEPT ![l] = IF OneAdmission THEN row[Target(l)] ELSE None]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A status check runs the agent's own status command with the account's
\* environment. It is an opening too and takes the same admission.
Check(l) ==
  /\ Serving
  /\ Kind(l) = "status"
  /\ lpc[l] = "Idle"
  /\ IF StatusAdmission THEN Admitted(l) ELSE folder[Target(l)] /\ add[Target(l)] = "Committed"
  /\ lpc' = [lpc EXCEPT ![l] = IF StatusAdmission THEN "Busy" ELSE "Stray"]
  /\ granted' = [granted EXCEPT ![l] = IF StatusAdmission THEN row[Target(l)] ELSE None]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A turn ends and its harness stays alive, idle, holding the lease. An
\* eraser's or a status check's process ends with its work, and its lease
\* and record go.
End(l) ==
  /\ lpc[l] \in {"Busy", "Stray"}
  /\ lpc' = [lpc EXCEPT ![l] = IF lpc[l] = "Busy" /\ Kind(l) = "turn" THEN "Warm" ELSE "Ended"]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The next turn takes the idle harness under the conversation service's
\* submission lock, the same lock a suspension takes.
NextTurn(l) ==
  /\ Serving
  /\ SubmissionLock
  /\ lpc[l] = "Warm"
  /\ Admitted(l)
  /\ lpc' = [lpc EXCEPT ![l] = "Busy"]
  /\ granted' = [granted EXCEPT ![l] = row[Target(l)]]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

NextCheck(l) ==
  /\ Serving
  /\ ~SubmissionLock
  /\ lpc[l] = "Warm"
  /\ ~taking[l]
  /\ Admitted(l)
  /\ taking' = [taking EXCEPT ![l] = TRUE]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

GoBusy(l) ==
  /\ taking[l]
  /\ lpc' = [lpc EXCEPT ![l] = "Busy"]
  /\ granted' = [granted EXCEPT ![l] = row[Target(l)]]
  /\ taking' = [taking EXCEPT ![l] = FALSE]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A removal asks the conversation service to suspend the idle harnesses on
\* its account: their process ends, and the lease and record go.
Suspend(l) ==
  /\ Serving
  /\ SuspendIdle
  /\ lpc[l] = "Warm"
  /\ IF PerAccount THEN row[Target(l)] = "Removing" ELSE \E a \in Accts : row[a] = "Removing"
  /\ lpc' = [lpc EXCEPT ![l] = "Suspended"]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* At start the registry reads the process records of older gateway runs,
\* ends each group that still runs, and deletes the record once the group is
\* confirmed gone. A group it cannot confirm gone keeps its record, and the
\* next admission on its account or the next start looks again: while
\* serving, the model lets the end be seen by the admission a removal's
\* logout asks for, the only opening its scope tries on such an account. It
\* is the only way a process from before the restart ends in this model.
EndOld(l) ==
  /\ ReapOld
  /\ starting \/ rm[Target(l)] = "Waiting"
  /\ lpc[l] = "Lost"
  /\ lpc' = [lpc EXCEPT ![l] = "Ended"]
  /\ UNCHANGED <<row, folder, label, rev, add, rm, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

RenameRead ==
  /\ Serving
  /\ rpc = "Idle"
  /\ row[Acct1] = "Active"
  /\ rpc' = "Read"
  /\ rexp' = rev[Acct1]
  /\ rseen' = <<row[Acct1], label[Acct1]>>
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, taking, rreplaced, ranswer, crashes, starting>>

RenameOk == (~CheckRevision \/ rev[Acct1] = rexp) /\ row[Acct1] # "None" /\ LabelFree(Acct1, NewLabel)

Rename ==
  /\ rpc = "Read"
  /\ RenameOk
  /\ rreplaced' = <<row[Acct1], label[Acct1]>>
  /\ label' = [label EXCEPT ![Acct1] = NewLabel]
  /\ rev' = [rev EXCEPT ![Acct1] = rev[Acct1] + 1]
  /\ rpc' = "Done"
  /\ ranswer' = "applied"
  /\ UNCHANGED <<row, folder, add, rm, lpc, granted, taking, rexp, rseen, crashes, starting>>

RefuseRename ==
  /\ rpc = "Read"
  /\ ~RenameOk
  /\ rpc' = "Done"
  /\ ranswer' = "refused"
  /\ UNCHANGED <<row, folder, label, rev, add, rm, lpc, granted, taking, rexp, rseen, rreplaced, crashes, starting>>

MarkRemoving(a) ==
  /\ Serving
  /\ a # Default \/ ~ProtectDefault
  /\ row[a] = "Active"
  /\ rm[a] = "Idle"
  /\ row' = [row EXCEPT ![a] = "Removing"]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Waiting"]
  /\ UNCHANGED <<folder, label, add, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The removal's own logout. It is the one opening admitted on a removing
\* row, and it runs only when no other lease is left on the account.
Logout(a) ==
  /\ Serving
  /\ rm[a] = "Waiting"
  /\ Admissible(Presence(a), TRUE, "logout")
  /\ WaitLeases => ~Leased(a)
  /\ ~ReapOld => ~OldRunning(a)
  /\ Clear(a)
  /\ rm' = [rm EXCEPT ![a] = "LoggedOut"]
  /\ UNCHANGED <<row, folder, label, rev, add, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The folder is deleted, then the row. A crash between the two leaves a
\* removing row with no folder, which nothing can open and the next start
\* finishes, so the model takes both in one step. It waits, as the logout
\* did, until nothing holds the account: a sign-out whose process group may
\* outlive it keeps its record, and the folder stays until that group is gone.
Delete(a) ==
  /\ Serving
  /\ rm[a] = "LoggedOut"
  /\ WaitLeases => ~Leased(a)
  /\ ~ReapOld => ~OldRunning(a)
  /\ folder' = [folder EXCEPT ![a] = FALSE]
  /\ row' = [row EXCEPT ![a] = "None"]
  /\ label' = [label EXCEPT ![a] = None]
  /\ rev' = [rev EXCEPT ![a] = rev[a] + 1]
  /\ rm' = [rm EXCEPT ![a] = "Deleted"]
  /\ UNCHANGED <<add, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* A sign-in the person ran in a terminal for this account is still open and
\* writes its login, which makes the deleted folder path again, during the
\* removal or after it. The late write is taken for one account after the
\* model's one crash, to keep the state space in bounds; the start sweep that
\* would delete it is the same step that deletes a crashed add's folder.
Recreate(a) ==
  /\ a \in Accts
  /\ rm[a] = "Deleted" \/ (rm[a] = "Removed" /\ LateLogin(a))
  /\ ~folder[a]
  /\ folder' = [folder EXCEPT ![a] = TRUE]
  /\ UNCHANGED <<row, label, rev, add, rm, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* After a removal the registry sweeps the removed account's folder path,
\* which now has no row.
SweepAfter(a) ==
  /\ Serving
  /\ rm[a] = "Deleted"
  /\ folder' = [b \in Ids |->
       IF ~SweepAfterRemoval THEN folder[b]
       ELSE IF b = a \/ (~SweepOwnPath /\ b \in Accts /\ row[b] = "None") THEN FALSE
       ELSE folder[b]]
  /\ rm' = [rm EXCEPT ![a] = "Removed"]
  /\ UNCHANGED <<row, label, rev, add, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes, starting>>

\* The gateway is killed or stops. Leases live in memory and are gone. A
\* harness is its own process group, so its process can outlive the gateway;
\* its process record stays in the store. A stop drops each lease, and a
\* dropped lease deletes its record only once its group is confirmed gone,
\* so a stop leaves the same records a kill does.
Crash ==
  /\ crashes = 0
  /\ lpc' = [l \in Opens |->
       CASE lpc[l] \in {"Busy", "Warm"} -> IF KeepOnStop THEN "Lost" ELSE "Stray"
         [] lpc[l] = "Checked" -> "Ended"
         [] OTHER -> lpc[l]]
  /\ taking' = [l \in Opens |-> FALSE]
  /\ add' = [a \in Accts |-> IF add[a] = "FolderMade" THEN "Orphaned" ELSE add[a]]
  /\ rm' = [a \in Ids |-> IF rm[a] = "LoggedOut" THEN "Waiting" ELSE rm[a]]
  /\ rpc' = IF rpc = "Read" THEN "Done" ELSE rpc
  /\ crashes' = crashes + 1
  /\ starting' = TRUE
  /\ UNCHANGED <<row, folder, label, rev, granted, rexp, rseen, rreplaced, ranswer>>

\* The start sweep deletes every account folder that has no row, after the
\* start has tried to end the older runs' process groups and before the
\* gateway serves. A group it could not confirm gone may still run.
Sweep ==
  /\ starting
  /\ folder' = [a \in Ids |-> IF a \in Accts /\ row[a] = "None" THEN FALSE ELSE folder[a]]
  /\ add' = [a \in Accts |-> IF add[a] = "Orphaned" THEN "Swept" ELSE add[a]]
  /\ rm' = [a \in Ids |-> IF rm[a] = "Deleted" THEN "Removed" ELSE rm[a]]
  /\ starting' = FALSE
  /\ UNCHANGED <<row, label, rev, lpc, granted, taking, rpc, rexp, rseen, rreplaced, ranswer, crashes>>

Next ==
  \/ Crash \/ Sweep \/ RenameRead \/ Rename \/ RefuseRename
  \/ \E a \in Accts : MakeFolder(a) \/ CommitRow(a) \/ RefuseAdd(a) \/ Recreate(a)
  \/ \E a \in Ids : MarkRemoving(a) \/ Logout(a) \/ Delete(a) \/ SweepAfter(a)
  \/ \E l \in Opens :
       \/ Launch(l) \/ Grant(l) \/ Erase(l) \/ Check(l) \/ End(l)
       \/ NextTurn(l) \/ NextCheck(l) \/ GoBusy(l) \/ Suspend(l) \/ EndOld(l)

Spec ==
  /\ Init
  /\ [][Next]_vars
  /\ \A l \in Opens : WF_vars(End(l)) /\ WF_vars(Suspend(l)) /\ WF_vars(EndOld(l)) /\ WF_vars(GoBusy(l))
  /\ \A a \in Ids : WF_vars(Logout(a)) /\ WF_vars(Delete(a)) /\ WF_vars(SweepAfter(a))
  /\ WF_vars(Sweep)

LeaseOnlyFromActive ==
  \A l \in Opens : lpc[l] = "Busy" => granted[l] = "Active"

FolderGoneOnlyWithoutLeases ==
  \A a \in Ids : rm[a] \in {"LoggedOut", "Deleted", "Removed"} => ~Leased(a)

CleanupOnlyWithoutProcesses ==
  \A a \in Ids : rm[a] \in {"LoggedOut", "Deleted", "Removed"} => ~Running(a)

ProcessHasFolder ==
  \A l \in Opens : Alive(l) => folder[Target(l)]

NoProcessOnGoneFolder ==
  \A l \in Opens : Alive(l) => row[Target(l)] # "None"

OtherAccountUntouched ==
  \A l \in Opens : lpc[l] = "Suspended" => row[Target(l)] \in {"Removing", "None"}

ActiveRowHasFolder ==
  \A a \in Ids : row[a] = "Active" => folder[a]

DefaultNeverRemoved ==
  row[Default] = "Active" /\ rm[Default] = "Idle"

LabelsUnique ==
  \A a, b \in Ids : (a # b /\ row[a] # "None" /\ row[b] # "None") => label[a] # label[b]

OrphanNeverReferenced ==
  \A a \in Accts : (add[a] \in {"Orphaned", "Swept"} \/ Gone(a)) => (row[a] = "None" /\ ~Running(a))

GoneFolderSwept ==
  \A a \in Accts : (rm[a] = "Removed" /\ folder[a]) => LateLogin(a)

RenameSawCurrent ==
  ranswer = "applied" => rreplaced = rseen

\* A safety stand-in for RemovalCompletes: a waiting removal always has a
\* step that fairness makes happen: a running opening that ends, a next turn
\* that goes busy, an idle harness to suspend, an old process group the start
\* ends, the start sweep, or its own logout.
RemovalNeverStuck ==
  \A a \in Accts : rm[a] = "Waiting" =>
    \/ starting
    \/ ENABLED Logout(a)
    \/ \E l \in Opens : Target(l) = a /\
         (lpc[l] \in {"Busy", "Stray"} \/ taking[l] \/ ENABLED Suspend(l) \/ ENABLED EndOld(l))

RemovalCompletes ==
  \A a \in Accts : rm[a] = "Waiting" ~> rm[a] = "Removed"

Witness == TRUE
=============================================================================
