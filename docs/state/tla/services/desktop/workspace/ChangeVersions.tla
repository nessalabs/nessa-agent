---- MODULE ChangeVersions ----
\* The desktop's changes store for one conversation: the listing it shows,
\* one file's two sides, and whether the guide is current. The gateway
\* answers from the disk as it is when it serves, and answers travel in any
\* order. One changed file stands for all of them, so a version is that
\* file's contents. Reviewed marks are in ChangeReviewMarks.tla.
EXTENDS Naturals

CONSTANTS MaxEdits, MaxReads
None == 99
NoFile == [st |-> "none", ver |-> None, content |-> None]

VARIABLES disk, issued, lists, shown, high, file, fileAns, stored, guideVer, current
vars == <<disk, issued, lists, shown, high, file, fileAns, stored, guideVer, current>>

Init ==
  /\ disk = 0 /\ issued = 0 /\ lists = {}
  /\ shown = [seq |-> 0, ver |-> None] /\ high = 0
  /\ file = NoFile /\ fileAns = {}
  /\ stored = None /\ guideVer = None /\ current = FALSE

\* Someone edits the file.
Edit ==
  /\ disk < MaxEdits /\ disk' = disk + 1
  /\ UNCHANGED <<issued, lists, shown, high, file, fileAns, stored, guideVer, current>>

Issue == /\ issued < MaxReads /\ issued' = issued + 1
         /\ lists' = lists \cup {[seq |-> issued + 1, ver |-> disk]}

\* changes.read: each call takes the next sequence number.
ReadList ==
  /\ Issue
  /\ UNCHANGED <<disk, shown, high, file, fileAns, stored, guideVer, current>>

\* An answer lands. Only the answer to the latest call issued is applied. A
\* new version drops the file's sides and decides again whether the guide is
\* current.
ListArrives ==
  \E a \in lists:
    /\ lists' = lists \ {a}
    /\ IF a.seq = issued
       THEN /\ shown' = a
            /\ high' = IF a.seq > high THEN a.seq ELSE high
            /\ file' = IF a.ver = shown.ver THEN file ELSE NoFile
            /\ current' = (guideVer = a.ver)
       ELSE UNCHANGED <<shown, high, file, current>>
    /\ UNCHANGED <<disk, issued, fileAns, stored, guideVer>>

\* changes.file for the shown listing's file. The gateway reads the disk
\* once and hashes what it read: if that is not the listing's blob, the
\* answer is changed.
ReadFile ==
  /\ shown.seq > 0 /\ fileAns = {} /\ file.st # "ready"
  /\ file' = [file EXCEPT !.st = "loading"]
  /\ fileAns' = {IF disk = shown.ver
                 THEN [kind |-> "ready", ver |-> shown.ver, content |-> disk]
                 ELSE [kind |-> "changed", ver |-> shown.ver, content |-> None]}
  /\ UNCHANGED <<disk, issued, lists, shown, high, stored, guideVer, current>>

\* A file answer lands. One for another version is dropped. changed shows
\* the file loading and reads the listing again.
FileArrives ==
  \E a \in fileAns:
    /\ fileAns' = {}
    /\ IF a.ver # shown.ver
       THEN UNCHANGED <<file, issued, lists>>
       ELSE IF a.kind = "ready"
            THEN /\ file' = [st |-> "ready", ver |-> a.ver, content |-> a.content]
                 /\ UNCHANGED <<issued, lists>>
            ELSE /\ file' = [file EXCEPT !.st = "loading"]
                 /\ Issue
    /\ UNCHANGED <<disk, shown, high, stored, guideVer, current>>

\* The agent stores a guide for the version it checked against a fresh
\* listing (the gateway's check is ChangeGuideCheck.tla).
WriteGuide ==
  /\ stored # disk /\ stored' = disk
  /\ UNCHANGED <<disk, issued, lists, shown, high, file, fileAns, guideVer, current>>

\* changes.guide.read answers what is stored; the window decides whether it
\* is current against the listing it shows.
GuideArrives ==
  /\ guideVer' = stored
  /\ current' = (shown.seq > 0 /\ stored = shown.ver)
  /\ UNCHANGED <<disk, issued, lists, shown, high, file, fileAns, stored>>

Next ==
  \/ Edit \/ ReadList \/ ListArrives \/ ReadFile \/ FileArrives
  \/ WriteGuide \/ GuideArrives

\* An answer to an older request never replaces a newer one.
NeverOlder == shown.seq = high
\* A diff shown is the shown listing's version, with that version's text.
DiffIsShownVersion ==
  file.st = "ready" => file.ver = shown.ver /\ file.content = shown.ver
\* The guide is called current only when it was written for the shown listing.
GuideCurrentIsReal == current => guideVer = shown.ver /\ guideVer # None

Spec == Init /\ [][Next]_vars
====
