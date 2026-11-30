---- MODULE ChangeVersions ----
\* The desktop's changes store for one conversation: the listing it shows
\* and one file's sides. The gateway answers from the disk as it is when it
\* serves, and answers travel in any order or never arrive. One changed file
\* stands for all of them, so a version is that file's contents, and an edit
\* can put back contents seen before. One changes.read here stands for all
\* the pages of one read. The guide is in ChangeGuideView.tla, reviewed marks
\* in ChangeReviewMarks.tla.
EXTENDS Naturals

CONSTANTS MaxEdits, MaxReads
None == 99
NoFile == [st |-> "none", ver |-> None, content |-> None]
NoRetry == [seq |-> 0, ver |-> None]

VARIABLES disk, edits, issued, lists, shown, listErr, file, fileAns,
          retry, wasted, before
vars == <<disk, edits, issued, lists, shown, listErr, file, fileAns,
          retry, wasted, before>>

Init ==
  /\ disk = 0 /\ edits = 0 /\ issued = 0 /\ lists = {}
  /\ shown = [seq |-> 0, ver |-> None] /\ listErr = FALSE
  /\ file = NoFile /\ fileAns = {}
  /\ retry = NoRetry /\ wasted = 0 /\ before = 0

\* Someone edits the file, perhaps back to what it was.
Edit ==
  /\ edits < MaxEdits /\ edits' = edits + 1 /\ disk' = 1 - disk
  /\ UNCHANGED <<issued, lists, shown, listErr, file, fileAns, retry, wasted, before>>

Issue == /\ issued < MaxReads /\ issued' = issued + 1
         /\ lists' = lists \cup {[seq |-> issued + 1, ver |-> disk]}
         /\ listErr' = FALSE

\* changes.read, on open, on a settled turn or on Refresh: each call takes
\* the next sequence number.
ReadList ==
  /\ Issue
  /\ UNCHANGED <<disk, edits, shown, file, fileAns, retry, wasted, before>>

\* An answer lands. Only the answer to the latest call issued is applied.
\* A new version drops the file's sides. A file left stale by a changed
\* answer, or in error, is asked again even when the version came back the
\* same. A missing side stays until the version changes.
ListArrives ==
  \E a \in lists:
    /\ lists' = lists \ {a}
    /\ IF a.seq = issued
       THEN /\ before' = shown.seq
            /\ shown' = a
            /\ listErr' = FALSE
            /\ file' = IF a.ver = shown.ver /\ file.st \notin {"stale", "error"}
                       THEN file ELSE NoFile
            /\ wasted' = IF a.seq = retry.seq /\ a.ver = retry.ver
                         THEN wasted + 1 ELSE wasted
       ELSE UNCHANGED <<shown, listErr, file, wasted, before>>
    /\ UNCHANGED <<disk, edits, issued, fileAns, retry>>

\* A read is refused, or its answer is lost (the socket closed, the gateway
\* restarted, or a later page said the listing it came from was replaced).
\* If it was the latest call, the listing shows an error with Retry and a
\* stale file shows an error: nothing is on its way for either.
ReadFails ==
  \E a \in lists:
    /\ lists' = lists \ {a}
    /\ IF a.seq = issued
       THEN /\ listErr' = TRUE
            /\ file' = IF file.st = "stale" THEN [file EXCEPT !.st = "error"] ELSE file
       ELSE UNCHANGED <<listErr, file>>
    /\ UNCHANGED <<disk, edits, issued, shown, fileAns, retry, wasted, before>>

\* changes.file for a file of the shown listing not asked for yet. The
\* gateway reads the disk once and hashes what it read: if that is not the
\* listing's blob, the answer is changed. If the disk still matches but the
\* old side's blob is not in the repository, the answer is missing.
ReadFile ==
  /\ shown.seq > 0 /\ fileAns = {} /\ file.st = "none"
  /\ file' = [st |-> "loading", ver |-> shown.ver, content |-> None]
  /\ \E blobThere \in BOOLEAN:
       fileAns' = {IF disk # shown.ver
                   THEN [kind |-> "changed", ver |-> shown.ver, content |-> None]
                   ELSE IF blobThere
                   THEN [kind |-> "ready", ver |-> shown.ver, content |-> disk]
                   ELSE [kind |-> "missing", ver |-> shown.ver, content |-> None]}
  /\ UNCHANGED <<disk, edits, issued, lists, shown, listErr, retry, wasted, before>>

\* A file answer lands. One for another version is dropped. changed shows
\* the file as loading (stale) and reads the listing again; missing shows
\* that the base side is not there, and asks nothing.
FileArrives ==
  \E a \in fileAns:
    /\ fileAns' = {}
    /\ IF a.ver # shown.ver
       THEN UNCHANGED <<file, issued, lists, listErr, retry>>
       ELSE IF a.kind = "ready"
            THEN /\ file' = [st |-> "ready", ver |-> a.ver, content |-> a.content]
                 /\ UNCHANGED <<issued, lists, listErr, retry>>
       ELSE IF a.kind = "missing"
            THEN /\ file' = [st |-> "missing", ver |-> a.ver, content |-> None]
                 /\ UNCHANGED <<issued, lists, listErr, retry>>
            ELSE IF issued < MaxReads
                 THEN /\ file' = [file EXCEPT !.st = "stale"]
                      /\ Issue
                      /\ retry' = [seq |-> issued + 1, ver |-> shown.ver]
                 ELSE /\ file' = [file EXCEPT !.st = "error"]
                      /\ UNCHANGED <<issued, lists, listErr, retry>>
    /\ UNCHANGED <<disk, edits, shown, wasted, before>>

\* A file answer is lost or refused: the file shows an error with Retry.
FileFails ==
  /\ fileAns # {} /\ fileAns' = {}
  /\ file' = IF file.st = "loading" THEN [file EXCEPT !.st = "error"] ELSE file
  /\ UNCHANGED <<disk, edits, issued, lists, shown, listErr, retry, wasted, before>>

Next ==
  \/ Edit \/ ReadList \/ ListArrives \/ ReadFails \/ ReadFile \/ FileArrives
  \/ FileFails

\* An answer to an older request never replaces a newer one.
\* before is the sequence number shown just before the last listing applied.
NeverOlder == shown.seq >= before
\* A diff shown is the shown listing's version, with that version's text.
DiffIsShownVersion ==
  file.st = "ready" => file.ver = shown.ver /\ file.content = shown.ver
\* Nothing shows loading unless an answer is on its way.
NoStuckLoading ==
  /\ file.st = "loading" => fileAns # {}
  /\ file.st = "stale" => \E a \in lists : a.seq = issued
  /\ (issued > shown.seq /\ ~listErr) => \E a \in lists : a.seq = issued
\* A changed answer that sends the store back to the listing only comes from
\* a real edit: reads that come back with the same version are no more than
\* the edits made, so changed can never loop.
NoRetryLoop == wasted <= edits

Spec == Init /\ [][Next]_vars
====
