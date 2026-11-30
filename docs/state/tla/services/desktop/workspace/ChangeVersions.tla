---- MODULE ChangeVersions ----
\* The desktop's changes store for one conversation: the listing it shows
\* and one file's two sides. The gateway answers from the disk as it is when
\* it serves, and answers travel in any order. One changed file stands for
\* all of them, so a version is that file's contents, and an edit can put
\* back contents seen before. The guide is in ChangeGuideView.tla, reviewed
\* marks in ChangeReviewMarks.tla.
EXTENDS Naturals

CONSTANTS MaxEdits, MaxReads
None == 99
NoFile == [st |-> "none", ver |-> None, content |-> None]

VARIABLES disk, edits, issued, lists, shown, high, file, fileAns
vars == <<disk, edits, issued, lists, shown, high, file, fileAns>>

Init ==
  /\ disk = 0 /\ edits = 0 /\ issued = 0 /\ lists = {}
  /\ shown = [seq |-> 0, ver |-> None] /\ high = 0
  /\ file = NoFile /\ fileAns = {}

\* Someone edits the file, perhaps back to what it was.
Edit ==
  /\ edits < MaxEdits /\ edits' = edits + 1 /\ disk' = 1 - disk
  /\ UNCHANGED <<issued, lists, shown, high, file, fileAns>>

Issue == /\ issued < MaxReads /\ issued' = issued + 1
         /\ lists' = lists \cup {[seq |-> issued + 1, ver |-> disk]}

\* changes.read: each call takes the next sequence number.
ReadList ==
  /\ Issue
  /\ UNCHANGED <<disk, edits, shown, high, file, fileAns>>

\* An answer lands. Only the answer to the latest call issued is applied.
\* A new version drops the file's sides, and a file left stale by a changed
\* answer is asked again even when the version came back the same.
ListArrives ==
  \E a \in lists:
    /\ lists' = lists \ {a}
    /\ IF a.seq = issued
       THEN /\ shown' = a
            /\ high' = IF a.seq > high THEN a.seq ELSE high
            /\ file' = IF a.ver = shown.ver /\ file.st # "stale" THEN file ELSE NoFile
       ELSE UNCHANGED <<shown, high, file>>
    /\ UNCHANGED <<disk, edits, issued, fileAns>>

\* changes.file for a file of the shown listing not asked for yet. The
\* gateway reads the disk once and hashes what it read: if that is not the
\* listing's blob, the answer is changed.
ReadFile ==
  /\ shown.seq > 0 /\ fileAns = {} /\ file.st = "none"
  /\ file' = [st |-> "loading", ver |-> shown.ver, content |-> None]
  /\ fileAns' = {IF disk = shown.ver
                 THEN [kind |-> "ready", ver |-> shown.ver, content |-> disk]
                 ELSE [kind |-> "changed", ver |-> shown.ver, content |-> None]}
  /\ UNCHANGED <<disk, edits, issued, lists, shown, high>>

\* A file answer lands. One for another version is dropped. changed shows
\* the file as loading (stale) and reads the listing again.
FileArrives ==
  \E a \in fileAns:
    /\ fileAns' = {}
    /\ IF a.ver # shown.ver
       THEN UNCHANGED <<file, issued, lists>>
       ELSE IF a.kind = "ready"
            THEN /\ file' = [st |-> "ready", ver |-> a.ver, content |-> a.content]
                 /\ UNCHANGED <<issued, lists>>
            ELSE /\ file' = [file EXCEPT !.st = "stale"]
                 /\ IF issued < MaxReads THEN Issue ELSE UNCHANGED <<issued, lists>>
    /\ UNCHANGED <<disk, edits, shown, high>>

Next == Edit \/ ReadList \/ ListArrives \/ ReadFile \/ FileArrives

\* An answer to an older request never replaces a newer one.
NeverOlder == shown.seq = high
\* A diff shown is the shown listing's version, with that version's text.
DiffIsShownVersion ==
  file.st = "ready" => file.ver = shown.ver /\ file.content = shown.ver
\* A file shown loading always has an answer or a listing on its way (the
\* bound on reads aside).
NoStuckLoading ==
  /\ file.st = "loading" => fileAns # {}
  /\ file.st = "stale" => (\E a \in lists : a.seq = issued) \/ issued = MaxReads

Spec == Init /\ [][Next]_vars
====
