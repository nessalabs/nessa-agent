---- MODULE ChangeReviewMarks ----
\* Reviewed marks on the files of a change. A mark is kept per device under
\* (gateway, root, path, oldBlob, newBlob); one gateway and one path stand
\* for all here, and a too-large file's size:mtime stands in for its newBlob.
\* The shown listing is whatever the latest applied changes.read said
\* (ChangeVersions.tla owns which answer that is). The base can move (a fetch
\* or a rebase), the folder can move into another repository whose file has
\* the same contents, and an edit can put back contents seen before.
EXTENDS Naturals

CONSTANTS Roots, First, MaxEdits

VARIABLES old, new, edits, root, shown, marks, truth
vars == <<old, new, edits, root, shown, marks, truth>>

Key(v) == [root |-> v.root, old |-> v.old, new |-> v.new]
Reviewed == Key(shown) \in marks
Now(r) == [root |-> r, old |-> old[r], new |-> new[r]]

Init ==
  /\ old = [r \in Roots |-> 0] /\ new = [r \in Roots |-> 0] /\ edits = 0
  /\ root = First /\ shown = Now(First) /\ marks = {} /\ truth = {}

Edit(r) ==
  /\ edits < MaxEdits /\ edits' = edits + 1
  /\ new' = [new EXCEPT ![r] = 1 - new[r]]
  /\ UNCHANGED <<old, root, shown, marks, truth>>

MoveBase(r) ==
  /\ edits < MaxEdits /\ edits' = edits + 1
  /\ old' = [old EXCEPT ![r] = 1 - old[r]]
  /\ UNCHANGED <<new, root, shown, marks, truth>>

Move(r) ==
  /\ root = First /\ r # First /\ root' = r
  /\ UNCHANGED <<old, new, edits, shown, marks, truth>>

\* A listing is applied: the window shows the folder's repository as it is.
Show ==
  /\ shown' = Now(root)
  /\ UNCHANGED <<old, new, edits, root, marks, truth>>

\* The person ticks Reviewed on the shown file.
Mark ==
  /\ marks' = marks \cup {Key(shown)}
  /\ truth' = truth \cup {shown}
  /\ UNCHANGED <<old, new, edits, root, shown>>

\* The person unticks it.
Unmark ==
  /\ Reviewed
  /\ marks' = marks \ {Key(shown)}
  /\ truth' = truth \ {shown}
  /\ UNCHANGED <<old, new, edits, root, shown>>

Next == \/ \E r \in Roots: Edit(r) \/ MoveBase(r) \/ Move(r)
        \/ Show \/ Mark \/ Unmark

\* A file counts as reviewed only if that repository's file was marked with
\* the diff shown: the same base side and the same working-tree side.
MarkIsForItsDiff == Reviewed => shown \in truth

Spec == Init /\ [][Next]_vars
====
