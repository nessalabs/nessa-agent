---------------- MODULE TerminalHelper ----------------
\* One gateway's terminal helper and one session. Safety only.
\* The helper is a kept process. The server can leave and the next server
\* can adopt it. An owed shell belongs to Guardian after the helper process
\* is gone. The next helper does not adopt that shell.
EXTENDS Naturals
VARIABLES gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept
vars == <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>

Init ==
  /\ gateway = "down"
  /\ helper = "down"
  /\ session = "absent"
  /\ shell = "none"
  /\ owed = FALSE
  /\ viewTold = TRUE
  /\ model = 0
  /\ reply = "none"
  /\ epoch = 0
  /\ kept = FALSE

\* The server process comes up when no helper is waiting to be adopted.
Boot ==
  /\ gateway = "down"
  /\ helper \in {"down", "crashed"}
  /\ gateway' = "up"
  /\ UNCHANGED <<helper, session, shell, owed, viewTold, model, reply, epoch, kept>>

\* This server spawns a helper. A detached helper is adopted, not spawned.
Start ==
  /\ gateway = "up"
  /\ helper \in {"down", "restarting"}
  /\ session \notin {"starting", "running"}
  /\ epoch < 2
  /\ helper' = "starting"
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, kept>>

Ready ==
  /\ gateway = "up"
  /\ helper = "starting"
  /\ helper' = "ready"
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, epoch, kept>>

Open ==
  /\ gateway = "up"
  /\ helper = "ready"
  /\ session \in {"absent", "ended"}
  /\ shell = "none"
  /\ session' = "starting"
  /\ shell' = "live"
  /\ viewTold' = FALSE
  /\ model' = 1
  /\ reply' = "helper"
  /\ kept' = FALSE
  /\ UNCHANGED <<gateway, helper, owed, epoch>>

Opened ==
  /\ helper = "ready"
  /\ session = "starting"
  /\ shell = "live"
  /\ model = 1
  /\ session' = "running"
  /\ kept' = TRUE
  /\ UNCHANGED <<gateway, helper, shell, owed, viewTold, model, reply, epoch>>

Finish ==
  /\ helper \in {"ready", "detached"}
  /\ session \in {"starting", "running"}
  /\ session' = "ended"
  /\ shell' = "none"
  /\ viewTold' = TRUE
  /\ model' = 0
  /\ reply' = "none"
  /\ kept' = FALSE
  /\ UNCHANGED <<gateway, helper, owed, epoch>>

\* The server exits. The helper and a running session stay.
Leave ==
  /\ gateway = "up"
  /\ helper \in {"starting", "ready"}
  /\ gateway' = "down"
  /\ helper' = "detached"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>

\* The next server takes the same process back. It does not spawn.
Adopt ==
  /\ gateway = "down"
  /\ helper = "detached"
  /\ gateway' = "up"
  /\ helper' = "ready"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>

\* The process is gone. A live shell becomes owed to Guardian. The model is gone.
\* A connected server keeps an ended row. A server that is away does not.
Crash ==
  /\ helper \in {"starting", "ready", "detached"}
  /\ helper' = "crashed"
  /\ owed' = (owed \/ shell = "live")
  /\ shell' = "none"
  /\ model' = 0
  /\ reply' = "none"
  /\ kept' = FALSE
  /\ session' = IF gateway = "up" /\ session \in {"starting", "running"} THEN "ended" ELSE "absent"
  /\ viewTold' = IF gateway = "up" /\ session \in {"starting", "running"} THEN TRUE ELSE viewTold
  /\ UNCHANGED <<gateway, epoch>>

Sweep ==
  /\ owed = TRUE
  /\ owed' = FALSE
  /\ UNCHANGED <<gateway, helper, session, shell, viewTold, model, reply, epoch, kept>>

Restart ==
  /\ gateway = "up"
  /\ helper = "crashed"
  /\ session \notin {"starting", "running"}
  /\ helper' = "restarting"
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, epoch, kept>>

Next ==
  \/ Boot \/ Start \/ Ready \/ Open \/ Opened \/ Finish
  \/ Leave \/ Adopt \/ Crash \/ Sweep \/ Restart
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ gateway \in {"down", "up"}
  /\ helper \in {"down", "starting", "ready", "detached", "crashed", "restarting"}
  /\ session \in {"absent", "starting", "running", "ended"}
  /\ shell \in {"none", "live"}
  /\ owed \in BOOLEAN
  /\ viewTold \in BOOLEAN
  /\ model \in {0, 1}
  /\ reply \in {"none", "helper"}
  /\ epoch \in 0..2
  /\ kept \in BOOLEAN

\* The model that writes query replies exists only in the live helper process.
ModelInHelper ==
  model = 1 => helper \in {"ready", "detached"} /\ reply = "helper"
    /\ session \in {"starting", "running"} /\ shell = "live"

\* A live session shell is that helper's, including while the server is away.
ShellOwned ==
  shell = "live" => helper \in {"ready", "detached"}
    /\ session \in {"starting", "running"} /\ model = 1

\* The next open does not clear an owed shell. Sweep is the only action that does.
OwedIsNotAdopted ==
  owed => shell = "none" \/ helper \in {"ready", "detached"}

\* A replacement helper is not started over an open session.
SettledBeforeRestart ==
  helper \in {"restarting", "starting"} => session \notin {"starting", "running"}

\* Ending a session on a connected server tells the view before a new helper is ready.
ViewToldBeforeReady == helper = "ready" /\ session = "ended" => viewTold

\* A dead helper has no model. A detached helper may still have one.
CrashClearsModel ==
  helper \in {"crashed", "down", "restarting"} => model = 0 /\ reply = "none"

\* A session the server has seen running is still that shell and that model
\* until the program ends or the helper dies. Leave and Adopt do not clear it.
KeptMeansAlive ==
  kept => shell = "live" /\ model = 1 /\ reply = "helper"
    /\ helper \in {"ready", "detached"} /\ session = "running"

\* Adoption is the same process: a detached running session is intact.
DetachedKeepsSession ==
  helper = "detached" /\ session = "running" =>
    shell = "live" /\ model = 1 /\ reply = "helper" /\ gateway = "down" /\ kept
=============================================================================
