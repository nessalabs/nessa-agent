---------------- MODULE TerminalHelper ----------------
\* One gateway's terminal helper and one session. Safety only.
\* The helper is a kept process. The server can leave and the next server
\* can adopt it. An owed shell belongs to Guardian after the helper process
\* is gone. The next helper does not adopt that shell.
EXTENDS Naturals
VARIABLES gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept, resume, link
vars == <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept, resume, link>>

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
  /\ link = "none"
  /\ resume = [current |-> 0, pending |-> 0, committed |-> 0,
                 disk |-> FALSE, staged |-> FALSE, released |-> FALSE, inspected |-> 0, fenced |-> FALSE,
                 afterAck |-> FALSE]

\* The server process comes up when no helper is waiting to be adopted.
Boot ==
  /\ gateway = "down"
  /\ helper \in {"down", "crashed"}
  /\ gateway' = "up"
  /\ UNCHANGED <<helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED resume
  /\ UNCHANGED link

\* This server spawns a helper. A detached helper is adopted, not spawned.
Start ==
  /\ gateway = "up"
  /\ helper \in {"down", "restarting"}
  /\ session \notin {"starting", "running"}
  /\ epoch < 2
  /\ helper' = "starting"
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, kept>>
  /\ UNCHANGED resume
  /\ link = "none"
  /\ link' = "opening"

Ready ==
  /\ gateway = "up"
  /\ helper = "starting"
  /\ helper' = "ready"
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED resume
  /\ link = "opening"
  /\ link' = "open"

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
  /\ UNCHANGED resume
  /\ UNCHANGED link

Opened ==
  /\ helper = "ready"
  /\ session = "starting"
  /\ shell = "live"
  /\ model = 1
  /\ session' = "running"
  /\ kept' = TRUE
  /\ UNCHANGED <<gateway, helper, shell, owed, viewTold, model, reply, epoch>>
  /\ UNCHANGED resume
  /\ UNCHANGED link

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
  /\ resume' = [resume EXCEPT !.staged = FALSE, !.released = FALSE]
  /\ UNCHANGED link

\* The server exits. The helper and a running session stay.
Leave ==
  /\ gateway = "up"
  /\ helper \in {"starting", "ready"}
  /\ gateway' = "down"
  /\ helper' = "detached"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ resume' = [resume EXCEPT !.inspected = 0, !.fenced = FALSE]
  /\ link' = IF link = "open" THEN "none" ELSE link

\* The next server takes the same process back. It does not spawn.
Adopt ==
  /\ gateway = "down"
  /\ helper = "detached"
  /\ gateway' = "up"
  /\ helper' = "ready"
  /\ UNCHANGED <<session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ resume' = [resume EXCEPT !.inspected = resume.pending,
                             !.fenced = (resume.pending > resume.committed)]
  /\ link = "none"
  /\ link' = "open"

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
  /\ resume' = [resume EXCEPT !.current = 0, !.pending = 0, !.committed = 0,
                             !.staged = FALSE, !.released = FALSE, !.inspected = 0]
  /\ link' = "none"

Sweep ==
  /\ owed = TRUE
  /\ owed' = FALSE
  /\ UNCHANGED <<gateway, helper, session, shell, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED resume
  /\ UNCHANGED link

Restart ==
  /\ gateway = "up"
  /\ helper = "crashed"
  /\ session \notin {"starting", "running"}
  /\ helper' = "restarting"
  /\ UNCHANGED <<gateway, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED resume
  /\ UNCHANGED link

\* Keep the latest clear even when the detached pump disappears.
ClearReport ==
  /\ session = "running"
  /\ helper \in {"ready", "detached"}
  /\ resume.current < 2
  /\ resume' = [resume EXCEPT !.current = @ + 1, !.pending = resume.current + 1,
                             !.staged = FALSE, !.released = FALSE, !.afterAck = FALSE]
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

SaveReport ==
  /\ session = "running"
  /\ IF resume.pending # 0
        THEN resume' = [resume EXCEPT !.staged = TRUE]
        ELSE /\ helper = "ready"
             /\ resume' = [resume EXCEPT !.disk = TRUE, !.afterAck = TRUE]
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

\* Can repeat after delivery or acknowledgement is lost, before adoption.
CommitClear ==
  /\ helper \in {"ready", "detached"}
  /\ resume.pending # 0
  /\ resume' = [resume EXCEPT !.disk = FALSE, !.committed = resume.pending, !.fenced = FALSE]
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

\* Older and duplicate acknowledgements stutter. A released save may be lost.
AckClear ==
  /\ resume.pending # 0
  /\ resume.pending = resume.committed
  /\ resume' = [resume EXCEPT !.pending = 0, !.released = resume.staged, !.staged = FALSE]
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

DeliverSave ==
  /\ session = "running"
  /\ helper = "ready"
  /\ resume.released
  /\ resume' = [resume EXCEPT !.released = FALSE, !.disk = TRUE, !.afterAck = TRUE]
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

\* A clear from a link the gateway already replaced arrives after the clear
\* on the current link was acknowledged. The gateway drops a frame that is
\* not from the current link, so nothing changes.
StaleClear ==
  /\ resume.pending = 0
  /\ resume.committed # 0
  /\ UNCHANGED resume
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED link

\* A launch that shutdown did not see finishes after the server left. The
\* steward closes that link when it ends: the helper serves one connection,
\* and the next server adopts only a helper whose last link is closed.
StewardEnds ==
  /\ gateway = "down"
  /\ link = "opening"
  /\ link' = "none"
  /\ UNCHANGED <<gateway, helper, session, shell, owed, viewTold, model, reply, epoch, kept>>
  /\ UNCHANGED resume

Next ==
  \/ Boot \/ Start \/ Ready \/ Open \/ Opened \/ Finish
  \/ Leave \/ StewardEnds \/ Adopt \/ Crash \/ Sweep \/ Restart
  \/ ClearReport \/ SaveReport \/ CommitClear \/ AckClear \/ DeliverSave
  \/ StaleClear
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
  /\ link \in {"none", "opening", "open"}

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
CommittedClearHasNoFile ==
  resume.pending # 0 /\ resume.pending = resume.committed => ~resume.disk

LaterSaveWaitsForAck ==
  /\ resume.staged => resume.pending # 0
  /\ resume.released => resume.pending = 0
\* A program forget removes only the saves before it. A save accepted once
\* that forget's clear was acknowledged stays until the program forgets again.
AckedSaveStays == resume.afterAck => resume.disk

\* A server that left holds no open link to the helper.
LeftLinkClosed == gateway = "down" => link # "open"

AdoptionFencesFailedClear ==
  resume.inspected > resume.committed => resume.fenced
=============================================================================
