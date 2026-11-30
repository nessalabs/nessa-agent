---- MODULE ChangeReviewMarks ----
\* Reviewed marks on the files of a change. A mark is kept per device under
\* (gateway, root, path, blob); one gateway and one path stand for all here.
\* The shown listing is whatever the latest applied changes.read said
\* (ChangeVersions.tla owns which answer that is). The conversation's folder
\* can move into another repository, whose file can have the same contents.
EXTENDS Naturals

CONSTANTS Roots, First, MaxEdits

VARIABLES disk, edits, root, shown, marks, truth
vars == <<disk, edits, root, shown, marks, truth>>

Key(v) == [root |-> v.root, blob |-> v.blob]
Reviewed == Key(shown) \in marks

Init ==
  /\ disk = [r \in Roots |-> 0] /\ edits = 0 /\ root = First
  /\ shown = [root |-> First, blob |-> 0] /\ marks = {} /\ truth = {}

Edit(r) ==
  /\ edits < MaxEdits
  /\ disk' = [disk EXCEPT ![r] = disk[r] + 1] /\ edits' = edits + 1
  /\ UNCHANGED <<root, shown, marks, truth>>

Move(r) ==
  /\ root = First /\ r # First /\ root' = r
  /\ UNCHANGED <<disk, edits, shown, marks, truth>>

\* A listing is applied: the window shows the folder's repository as it is.
Show ==
  /\ shown' = [root |-> root, blob |-> disk[root]]
  /\ UNCHANGED <<disk, edits, root, marks, truth>>

\* The person ticks Reviewed on the shown file.
Mark ==
  /\ marks' = marks \cup {Key(shown)}
  /\ truth' = truth \cup {[root |-> shown.root, blob |-> shown.blob]}
  /\ UNCHANGED <<disk, edits, root, shown>>

\* The person unticks it.
Unmark ==
  /\ Reviewed
  /\ marks' = marks \ {Key(shown)}
  /\ truth' = truth \ {[root |-> shown.root, blob |-> shown.blob]}
  /\ UNCHANGED <<disk, edits, root, shown>>

Next == \/ \E r \in Roots: Edit(r) \/ Move(r)
        \/ Show \/ Mark \/ Unmark

\* A file counts as reviewed only if that repository's file was marked at
\* the contents shown.
MarkIsForItsBlob ==
  Reviewed => [root |-> shown.root, blob |-> shown.blob] \in truth

Spec == Init /\ [][Next]_vars
====
