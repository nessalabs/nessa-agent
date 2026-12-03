---------------- MODULE TerminalHelper ----------------
\* One gateway's terminal helper and one session. Safety only.
\* An owed shell belongs to Guardian after the helper process is gone.
\* The gateway does not signal it, and the next helper does not adopt it.
EXTENDS Naturals
VARIABLES helper, session, shell, owed, viewTold, model, reply, epoch
vars == <<helper, session, shell, owed, viewTold, model, reply, epoch>>

Init ==
  /\ helper = "down"
  /\ session = "absent"
  /\ shell = "none"
  /\ owed = FALSE
  /\ viewTold = TRUE
  /\ model = 0
  /\ reply = "none"
  /\ epoch = 0

Start ==
  /\ helper \in {"down", "restarting"}
  /\ session \notin {"starting", "running"}
  /\ epoch < 2
  /\ helper' = "starting"
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply>>

Ready ==
  /\ helper = "starting"
  /\ helper' = "ready"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch>>

Open ==
  /\ helper = "ready"
  /\ session \in {"absent", "ended"}
  /\ shell = "none"
  /\ session' = "starting"
  /\ shell' = "live"
  /\ viewTold' = FALSE
  /\ model' = 1
  /\ reply' = "helper"
  /\ UNCHANGED <<helper, owed, epoch>>

Opened ==
  /\ helper = "ready"
  /\ session = "starting"
  /\ shell = "live"
  /\ model = 1
  /\ session' = "running"
  /\ UNCHANGED <<helper, shell, owed, viewTold, model, reply, epoch>>

Finish ==
  /\ helper = "ready"
  /\ session \in {"starting", "running"}
  /\ session' = "ended"
  /\ shell' = "none"
  /\ viewTold' = TRUE
  /\ model' = 0
  /\ reply' = "none"
  /\ UNCHANGED <<helper, owed, epoch>>

\* The process is gone. A live shell becomes owed to Guardian. The model is gone.
Crash ==
  /\ helper \in {"starting", "ready"}
  /\ helper' = "crashed"
  /\ owed' = (owed \/ shell = "live")
  /\ shell' = "none"
  /\ model' = 0
  /\ reply' = "none"
  /\ session' = IF session \in {"starting", "running"} THEN "ended" ELSE session
  /\ viewTold' = IF session \in {"starting", "running"} THEN TRUE ELSE viewTold
  /\ UNCHANGED epoch

Sweep ==
  /\ owed = TRUE
  /\ owed' = FALSE
  /\ UNCHANGED <<helper, session, shell, viewTold, model, reply, epoch>>

Restart ==
  /\ helper = "crashed"
  /\ session \notin {"starting", "running"}
  /\ helper' = "restarting"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch>>

Stop ==
  /\ helper \in {"starting", "ready", "restarting", "crashed"}
  /\ helper' = "stopping"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch>>

Stopped ==
  /\ helper = "stopping"
  /\ helper' = "stopped"
  /\ owed' = (owed \/ shell = "live")
  /\ shell' = "none"
  /\ model' = 0
  /\ reply' = "none"
  /\ session' = IF session \in {"starting", "running"} THEN "ended" ELSE session
  /\ viewTold' = IF session \in {"starting", "running"} THEN TRUE ELSE viewTold
  /\ UNCHANGED epoch

Next == Start \/ Ready \/ Open \/ Opened \/ Finish \/ Crash \/ Sweep \/ Restart \/ Stop \/ Stopped
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ helper \in {"down", "starting", "ready", "crashed", "restarting", "stopping", "stopped"}
  /\ session \in {"absent", "starting", "running", "ended"}
  /\ shell \in {"none", "live"}
  /\ owed \in BOOLEAN
  /\ viewTold \in BOOLEAN
  /\ model \in {0, 1}
  /\ reply \in {"none", "helper"}
  /\ epoch \in 0..2

\* The model that writes query replies exists only while its helper process does.
ModelInHelper == model = 1 => helper \in {"ready", "stopping"} /\ reply = "helper" /\ session \in {"starting", "running"} /\ shell = "live"

\* A live session shell is that helper's. Stopping has not exited yet, so the shell is still its.
ShellOwned == shell = "live" => helper \in {"ready", "stopping"} /\ session \in {"starting", "running"} /\ model = 1
\* The next open does not clear an owed shell. Sweep is the only action that does.
OwedIsNotAdopted == owed => shell = "none" \/ helper \in {"ready", "stopping"}

\* A replacement helper is not started over an open session.
SettledBeforeRestart == helper \in {"restarting", "starting"} => session \notin {"starting", "running"}

\* Ending a session tells the view before a new helper is ready to serve.
ViewToldBeforeReady == helper = "ready" /\ session = "ended" => viewTold

\* A dead or stopped gateway has no model. Stopping may still have one until the process is gone.
CrashClearsModel == helper \in {"crashed", "stopped", "down", "restarting"} => model = 0 /\ reply = "none"
StoppedIsQuiet == helper = "stopped" => shell = "none" /\ session \notin {"starting", "running"} /\ model = 0
=============================================================================
