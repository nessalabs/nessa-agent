---------------------------- MODULE TerminalRecord ----------------------------
\* One record, one intent. Safety only. Each action is one event of
\* `terminal::record::step`. The lane actions around inventory stay, because
\* an exit noted while inventory is current is applied only after the row
\* is bound.
\* The intent, including the initiator, is written before the helper effect.
\* Completion does not change that initiator.
\* A title intent is the committed title, audited as the person, before the helper.
\* An unsaved title is shown only after the helper accepts it.
\* A resume clear drops the saved command and does not discharge a close.
\* Resume off leaves no file. A later report does not put one back.
\* The negative controls drop the exit, audit a close as the helper, owe a
\* title without that person's audit, let an exit replace the person's audit,
\* replace a close intent with a title, show an unsaved title before the
\* helper accepts it, or let a resume clear discharge a close.
EXTENDS Naturals

VARIABLES step, bound, life, pending, audit, noted, title, person, file, stop, shown, asked, accepted, resume, savedTitle
vars == <<step, bound, life, pending, audit, noted, title, person, file, stop, shown, asked, accepted, resume, savedTitle>>

Init ==
  /\ step = 0
  /\ bound = FALSE
  /\ life = "absent"
  /\ pending = "none"
  /\ audit = "none"
  /\ noted = "none"
  /\ title = "same"
  /\ person = FALSE
  /\ file = "kept"
  /\ stop = "none"
  /\ shown = "old"
  /\ asked = FALSE
  /\ accepted = FALSE
  /\ resume = "on"
  /\ savedTitle = "old"

\* Open. A row appears. It does not create a file.
Open ==
  /\ step = 2
  /\ life = "absent"
  /\ ~person
  /\ life' = "running"
  /\ bound' = TRUE
  /\ title' = "same"
  /\ resume' = resume
  /\ UNCHANGED <<step, pending, audit, noted, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

BeginInventory ==
  /\ step = 0
  /\ step' = 1
  /\ resume' = resume
  /\ UNCHANGED <<bound, life, pending, audit, noted, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* Queued, not applied. The row is not bound yet.
NoteExit ==
  /\ step = 1
  /\ noted = "none"
  /\ noted' = "queued"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, pending, audit, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

FinishInventory ==
  /\ step = 1
  /\ step' = 2
  /\ bound' = TRUE
  /\ life' = "running"
  /\ resume' = resume
  /\ UNCHANGED <<pending, audit, noted, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* Exited, or an exited inventory row. Termination.
ApplyExit ==
  /\ (~person \/ pending = "person")
  /\ step = 2
  /\ noted = "queued"
  /\ bound
  /\ noted' = "applied"
  /\ life' = "ended"
  /\ audit' = IF title = "owed" THEN audit ELSE IF pending = "person" THEN "person" ELSE "helper"
  /\ pending' = "none"
  /\ stop' = "exit"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, title, person, shown, asked, accepted>>

\* The close already removed the record. The later exit is consumed and
\* does not rewrite the audit that close wrote.
ApplySettledExit ==
  /\ step = 2
  /\ noted = "queued"
  /\ bound
  /\ life = "absent"
  /\ pending = "none"
  /\ noted' = "applied"
  /\ life' = "ended"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, pending, audit, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* ThreadEnded, or a running row the inventory dropped. Termination.
\* A queued exit belongs to ApplyExit, so this does not rewrite that audit.
EndMissing ==
  /\ step = 2
  /\ life = "running"
  /\ bound
  /\ noted # "queued"
  /\ stop = "none"
  /\ (pending = "person" \/ file = "kept")
  /\ life' = "ended"
  /\ pending' = "none"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ stop' = "exit"
  /\ title' = "same"
  /\ audit' = IF pending = "person" THEN "person" ELSE IF person THEN audit ELSE "helper"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, noted, person, shown, asked, accepted>>

\* CloseRequest. The intent and the audit are the same write, before the shell is killed.
WriteIntent ==
  /\ step = 2
  /\ life = "running"
  /\ pending \in {"none", "title"}
  /\ pending' = "person"
  /\ audit' = "person"
  /\ person' = TRUE
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, noted, title, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* CloseAck Ok. Termination. The initiator already on the audit is not rewritten.
SettleClose ==
  /\ pending = "person"
  /\ life' = "absent"
  /\ pending' = "none"
  /\ stop' = "close"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, noted, audit, title, person, shown, asked, accepted>>

\* CloseAck Refused. The file stays, the intent is cleared, and
\* a later title is no longer blocked by that close.
RefuseClose ==
  /\ pending = "person"
  /\ pending' = "none"
  /\ stop' = "refused"
  /\ person' = FALSE
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, title, file, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* CloseAck Unknown. The intent stays.
CloseUnknown ==
  /\ pending = "person"
  /\ UNCHANGED vars

\* A resume clear drops the saved command. It does not discharge a close.
ClearResume ==
  /\ step = 2
  /\ file = "kept"
  /\ pending \in {"none", "person"}
  /\ resume = "on"
  /\ resume' = resume
  /\ file' = "absent"
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, stop, shown, asked, accepted>>
  /\ savedTitle' = "absent"

\* ResumeClear while a title is open. The file drops and that title intent
\* clears. A person's close is not this action.
ClearResumeTitle ==
  /\ step = 2
  /\ file = "kept"
  /\ pending = "title"
  /\ ~person
  /\ resume = "on"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ pending' = "none"
  /\ title' = "same"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, person, stop, shown, asked, accepted>>

\* RenameRequest of a saved title. The committed title and the person's
\* audit, before the helper is told.
WriteTitle ==
  /\ step = 2
  /\ life = "running"
  /\ resume = "on"
  /\ file = "kept"
  /\ resume' = resume
  /\ pending = "none"
  /\ title = "same"
  /\ title' = "owed"
  /\ audit' = "person"
  /\ savedTitle' = "new"
  /\ pending' = "title"
  /\ UNCHANGED <<step, bound, life, noted, person, file, stop, shown, asked, accepted>>

\* RenameAck Ok, stored. The helper now holds the committed title.
\* The audit is not rewritten.
SettleTitle ==
  /\ title = "owed"
  /\ pending = "title"
  /\ title' = "same"
  /\ pending' = "none"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* RenameRequest with no saved file. The live title stays.
AskLive ==
  /\ step = 2
  /\ life = "running"
  /\ file = "absent"
  /\ pending = "none"
  /\ ~asked
  /\ resume' = resume
  /\ asked' = TRUE
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, shown, accepted>>
  /\ UNCHANGED savedTitle

\* RenameAck Ok. A save during the ask gets the accepted title and its audit.
AcceptLive ==
  /\ asked
  /\ life \in {"running", "ended"}
  /\ pending = "none"
  /\ shown' = "new"
  /\ savedTitle' = IF file = "kept" THEN "new" ELSE "absent"
  /\ audit' = IF file = "kept" /\ savedTitle # "new" THEN "person" ELSE audit
  /\ accepted' = TRUE
  /\ asked' = FALSE
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, pending, noted, title, person, file, stop>>

\* RenameAck Refused for an unsaved title. The title stays, so the same
\* title can be asked again.
RefuseLive ==
  /\ asked
  /\ asked' = FALSE
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, shown, accepted>>
  /\ UNCHANGED savedTitle

\* RenameAck Unknown, or a stored refusal. The title intent stays.
RenameUnknown ==
  /\ pending = "title"
  /\ UNCHANGED vars

\* InventoryRunning of an unsaved row. The helper's report is the title,
\* so showing it is the acceptance.
InventoryTitle ==
  /\ step = 2
  /\ life = "running"
  /\ pending # "title"
  /\ file = "absent"
  /\ shown' = "new"
  /\ accepted' = TRUE
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, asked>>
  /\ UNCHANGED savedTitle

\* Adopt. The file title is not the helper's title, and nothing is pending.
\* That debt is not the person's rename, so the title value is not "owed".
Adopt ==
  /\ step = 2
  /\ life = "running"
  /\ file = "kept"
  /\ pending = "none"
  /\ resume = "on"
  /\ title' = "adopted"
  /\ pending' = "title"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* RenameAck Ok for an adopted debt.
SettleAdopted ==
  /\ title = "adopted"
  /\ pending = "title"
  /\ title' = "same"
  /\ pending' = "none"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* SaveReport. Only while resume is on. A person's close stays.
SaveReport ==
  /\ step = 2
  /\ resume = "on"
  /\ life = "running"
  /\ file' = "kept"
  /\ savedTitle' = IF title = "owed" \/ savedTitle = "new" THEN "new" ELSE shown
  /\ pending' = IF pending = "person" THEN "person" ELSE IF pending = "title" THEN "title" ELSE "none"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, audit, noted, title, person, stop, shown, asked, accepted>>

\* ResumeOff. One commit. The file is gone and a pending close remains.
\* A later save does not put the file back until resume is on again.
ResumeOff ==
  /\ resume = "on"
  /\ resume' = "off"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ pending' = IF pending = "person" THEN "person" ELSE "none"
  /\ title' = "same"
  /\ UNCHANGED <<step, bound, life, audit, noted, person, stop, shown, asked, accepted>>

\* ResumeOn. It does not create a file.
ResumeOn ==
  /\ resume = "off"
  /\ resume' = "on"
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* Reconnect. A person's close is not launched again.
Reconnect ==
  /\ step = 2
  /\ life \in {"absent", "ended"}
  /\ file = "kept"
  /\ pending # "person"
  /\ resume = "on"
  /\ life' = "running"
  /\ bound' = TRUE
  /\ resume' = resume
  /\ UNCHANGED <<step, pending, audit, noted, title, person, file, stop, shown, asked, accepted>>
  /\ UNCHANGED savedTitle

\* Reconcile while the row is running and a close is open. The close stays.
RetryClose ==
  /\ step = 2
  /\ life = "running"
  /\ pending = "person"
  /\ UNCHANGED vars

\* Reconcile once the row has ended. Termination, with that person.
ReconcileEnded ==
  /\ step = 2
  /\ life \in {"ended", "absent"}
  /\ pending = "person"
  /\ pending' = "none"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ stop' = "exit"
  /\ audit' = "person"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, noted, title, person, shown, asked, accepted>>

\* ForgetSaved removes the file and preserves a pending close.
ForgetSaved ==
  /\ step = 2
  /\ file = "kept"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ pending' = IF pending = "person" THEN "person" ELSE "none"
  /\ title' = "same"
  /\ UNCHANGED <<step, bound, life, noted, person, audit, stop, resume, shown, asked, accepted>>

\* RestoreFailed while a person's close is open. The file drops.
\* The close stays.
RestoreFailed ==
  /\ pending = "person"
  /\ file = "kept"
  /\ file' = "absent"
  /\ savedTitle' = "absent"
  /\ resume' = resume
  /\ UNCHANGED <<step, bound, life, pending, audit, noted, title, person, stop, shown, asked, accepted>>

Next ==
  \/ Open
  \/ BeginInventory
  \/ NoteExit
  \/ FinishInventory
  \/ ApplyExit
  \/ ApplySettledExit
  \/ EndMissing
  \/ WriteIntent
  \/ SettleClose
  \/ RefuseClose
  \/ CloseUnknown
  \/ ClearResume
  \/ ClearResumeTitle
  \/ WriteTitle
  \/ SettleTitle
  \/ AskLive
  \/ AcceptLive
  \/ RefuseLive
  \/ RenameUnknown
  \/ InventoryTitle
  \/ Adopt
  \/ SettleAdopted
  \/ SaveReport
  \/ ResumeOff
  \/ ResumeOn
  \/ Reconnect
  \/ RetryClose
  \/ ReconcileEnded
  \/ ForgetSaved
  \/ RestoreFailed

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ step \in 0..2
  /\ bound \in BOOLEAN
  /\ life \in {"absent", "running", "ended"}
  /\ pending \in {"none", "person", "title"}
  /\ audit \in {"none", "person", "helper"}
  /\ noted \in {"none", "queued", "applied"}
  /\ title \in {"same", "owed", "adopted"}
  /\ person \in BOOLEAN
  /\ file \in {"kept", "absent"}
  /\ stop \in {"none", "exit", "close", "refused"}
  /\ shown \in {"old", "new"}
  /\ asked \in BOOLEAN
  /\ accepted \in BOOLEAN
  /\ resume \in {"on", "off"}
  /\ savedTitle \in {"old", "new", "absent"}

\* An applied exit has a bound row that is ended. Dropping the exit first
\* leaves `noted = "applied"` while the row is still absent or running.
NoDroppedExit ==
  noted = "applied" => bound /\ life = "ended"

\* A close that removed the row was audited as that person, and the audit
\* was written with the intent rather than substituted at completion.
PersonSettled ==
  (life = "absent" /\ audit /= "none") => audit = "person"

\* A title the helper still owes was audited as the person in the commit
\* that recorded it. An unknown helper answer does not clear that.
\* An adopted debt is the file's title, not that person's rename.
TitleIntent ==
  title = "owed" => audit = "person"

\* An exit, a close completion, or any later step keeps the person's audit
\* written with the close intent. It is not replaced by the helper.
PersonAuditHeld ==
  person => audit = "person"

\* A close is not replaced by a title. Once written, the open intent is
\* that close until the close completes.
CloseDominates ==
  person => pending \in {"person", "none"}

\* A pending close becomes none only after termination evidence: an exit,
\* a close success, or an explicit refusal. Retention changes preserve it.
CloseDischargedOnlyByTermination ==
  person => pending = "person" \/ stop /= "none"

\* An unsaved title is on the row only after the helper accepted it.
LiveTitleAfterAccept ==
  shown = "new" => accepted

\* Resume off stores no file. A save or a rename does not put one back.
NoSaveWhileOff ==
  resume = "off" => file = "absent"

AcceptedTitleIsSaved ==
  (shown = "new" /\ file = "kept") => savedTitle = "new"

=============================================================================
