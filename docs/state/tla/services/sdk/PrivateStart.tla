---- MODULE PrivateStart ----
\* One local start of an agent that runs in a private home of its own
\* (ProcessScope::spawn_with_private_directory*). The home is made first, the
\* vendor then finishes the command in it (VendorWire::finish_command), and
\* only a finished command is spawned. Kiro, handed the person's login folder,
\* links it into the home while finishing; a link that cannot be made refuses
\* the start with a named cause instead of starting Kiro signed out.
EXTENDS Naturals

\* Switches for the negative controls; both TRUE in the authored model.
RefuseOnLinkFailure == TRUE
KeepHomeOnRefusal == TRUE

VARIABLES phase, handed, linked, cause, process, home, owner
vars == <<phase, handed, linked, cause, process, home, owner>>

Phases == {"none", "building", "finished", "refused", "running", "failed"}
Causes == {"none", "login_folder", "spawn"}
Owners == {"none", "start", "recovery", "process"}

TypeOK ==
  /\ phase \in Phases
  /\ handed \in BOOLEAN
  /\ linked \in BOOLEAN
  /\ cause \in Causes
  /\ process \in BOOLEAN
  /\ home \in {"absent", "made"}
  /\ owner \in Owners

\* Whether a login folder is handed is fixed by the binding before the start.
Init ==
  /\ phase = "none"
  /\ handed \in BOOLEAN
  /\ linked = FALSE
  /\ cause = "none"
  /\ process = FALSE
  /\ home = "absent"
  /\ owner = "none"

MakeHome ==
  /\ phase = "none"
  /\ phase' = "building"
  /\ home' = "made"
  /\ owner' = "start"
  /\ UNCHANGED <<handed, linked, cause, process>>

\* finish_command with no folder to link: the command is finished.
FinishPlain ==
  /\ phase = "building"
  /\ ~handed
  /\ phase' = "finished"
  /\ UNCHANGED <<handed, linked, cause, process, home, owner>>

Link ==
  /\ phase = "building"
  /\ handed
  /\ phase' = "finished"
  /\ linked' = TRUE
  /\ UNCHANGED <<handed, cause, process, home, owner>>

\* The link cannot be made: the build answers a typed refusal, nothing is
\* spawned, and the home goes to the failure's recovery to be released.
LinkFails ==
  /\ phase = "building"
  /\ handed
  /\ IF RefuseOnLinkFailure
       THEN /\ phase' = "refused"
            /\ cause' = "login_folder"
            /\ owner' = IF KeepHomeOnRefusal THEN "recovery" ELSE "none"
       ELSE /\ phase' = "finished"
            /\ UNCHANGED <<cause, owner>>
  /\ UNCHANGED <<handed, linked, process, home>>

Spawn ==
  /\ phase = "finished"
  /\ phase' = "running"
  /\ process' = TRUE
  /\ owner' = "process"
  /\ UNCHANGED <<handed, linked, cause, home>>

SpawnFails ==
  /\ phase = "finished"
  /\ phase' = "failed"
  /\ cause' = "spawn"
  /\ owner' = "recovery"
  /\ UNCHANGED <<handed, linked, process, home>>

Next == MakeHome \/ FinishPlain \/ Link \/ LinkFails \/ Spawn \/ SpawnFails

Spec == Init /\ [][Next]_vars

\* KIROSI-003: a Kiro handed a login folder runs only with it linked.
RunsOnlyLinked == process => (~handed \/ linked)

\* KIROSI-003: a refused start says why and started nothing.
RefusalNamesCause == phase = "refused" => (cause = "login_folder" /\ ~process)

\* A start that failed, by refusal or at the spawn, runs no process.
FailedStartsNothing == cause # "none" => ~process

\* The private home always has an owner that will release it.
HomeAlwaysOwned == home = "made" => owner # "none"
====
