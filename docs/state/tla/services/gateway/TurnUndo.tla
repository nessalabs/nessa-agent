------------------------------ MODULE TurnUndo ------------------------------
EXTENDS Naturals, Sequences

Lines == {"a", "b"}
Person == 9
Files == [Lines -> {0, 1, 2, Person}]
Idle == [is |-> "idle"]
Nothing == [is |-> "nothing", edits |-> 0]

VARIABLES files, turns, running, op, last, aside, edits, lost, other, half, whole
vars == <<files, turns, running, op, last, aside, edits, lost, other, half, whole>>

Init ==
  /\ files = [l \in Lines |-> 0]
  /\ turns = <<>> /\ running = FALSE
  /\ op = Idle /\ last = Nothing /\ aside = Nothing
  /\ edits = 0
  /\ lost = FALSE /\ other = FALSE /\ half = FALSE /\ whole = TRUE

Fits(from, now, to) ==
  \A l \in Lines : now[l] = from[l] \/ from[l] = to[l] \/ now[l] = to[l]
Merge(from, now, to) ==
  [l \in Lines |-> IF now[l] = from[l] THEN to[l] ELSE now[l]]

Changes == <<{"a"}, {"a", "b"}>>
TurnRuns ==
  /\ op = Idle /\ ~running
  /\ Len(turns) < 2 \/ aside # Nothing
  /\ running' = TRUE
  /\ last' = Nothing /\ aside' = Nothing
  /\ UNCHANGED <<files, turns, op, edits, lost, other, half, whole>>
TurnEnds ==
  /\ running /\ Len(turns) < 2
  /\ LET n == Len(turns) + 1
         after == [l \in Lines |-> IF l \in Changes[n] THEN n ELSE files[l]]
     IN /\ files' = after
        /\ turns' = Append(turns, [from |-> files, to |-> after, stands |-> after])
  /\ running' = FALSE
  /\ UNCHANGED <<op, last, aside, edits, lost, other, half, whole>>
PersonEdits(line) ==
  /\ edits < 1 /\ Len(turns) = 2 /\ ~running
  /\ op.is = "writing" => (op.done = {} \/ op.stopped) /\ line \notin op.done
  /\ files' = [files EXCEPT ![line] = Person] /\ edits' = edits + 1
  /\ UNCHANGED <<turns, running, op, last, aside, lost, other, half, whole>>

Latest == turns[Len(turns)]
CanAct == op = Idle /\ ~running /\ Len(turns) > 0 /\ ~half
Plan(kind, from, to) ==
  op' = [is |-> "planned", kind |-> kind, from |-> from, to |-> to,
         saw |-> files, makes |-> Merge(from, files, to), edits |-> edits]

Undo(lines) ==
  /\ CanAct /\ aside = Nothing /\ lines # {}
  /\ \A l \in lines : Latest.stands[l] # Latest.from[l]
  /\ LET to == [l \in Lines |-> IF l \in lines THEN Latest.from[l] ELSE Latest.stands[l]]
     IN Fits(Latest.stands, files, to) /\ Plan("undo", Latest.stands, to)
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>
Redo ==
  /\ CanAct /\ last.is = "undone" /\ aside = Nothing
  /\ Fits(last.to, files, last.from) /\ Plan("redo", last.to, last.from)
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>

BackTo == Merge(turns[2].stands, files, turns[2].from)
GoBack ==
  /\ CanAct /\ aside = Nothing /\ Len(turns) = 2
  /\ Fits(turns[2].stands, files, turns[2].from)
  /\ Plan("back", files, BackTo)
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>
BringBack ==
  /\ CanAct /\ aside.is = "aside"
  /\ Fits(aside.to, files, aside.from) /\ Plan("bring", aside.to, aside.from)
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>

Touched == {l \in Lines : op.saw[l] # op.makes[l]}
Unmoved == \A l \in Touched : files[l] = op.saw[l]
WriteDown ==
  /\ op.is = "planned"
  /\ op' = [is |-> "writing", kind |-> op.kind, from |-> op.from, to |-> op.to,
            saw |-> op.saw, makes |-> op.makes, edits |-> op.edits, done |-> {}, noted |-> TRUE, stopped |-> FALSE]
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>
Refuse ==
  /\ op.is = "writing" /\ op.done = {} /\ ~Unmoved
  /\ op' = Idle
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>
WriteFile(line) ==
  /\ op.is = "writing" /\ line \in Touched \ op.done
  /\ op.done = {} => Unmoved
  /\ files[line] = op.saw[line]
  /\ files' = [files EXCEPT ![line] = op.makes[line]]
  /\ lost' = (lost \/ (files'[line] # files[line] /\ files[line] = Person /\ op.from[line] # Person))
  /\ other' = (other \/ op.from[line] = op.to[line])
  /\ op' = [op EXCEPT !.done = @ \cup {line}]
  /\ UNCHANGED <<turns, running, last, aside, edits, half, whole>>
LeaveEdited(line) ==
  /\ op.is = "writing" /\ op.stopped /\ op.done # {} /\ line \in Touched \ op.done
  /\ files[line] # op.saw[line]
  /\ op' = [op EXCEPT !.done = @ \cup {line}]
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, half, whole>>
NessaStops ==
  /\ op.is = "writing" /\ ~op.stopped /\ op.done # {}
  /\ op' = IF op.noted THEN [op EXCEPT !.stopped = TRUE] ELSE Idle
  /\ half' = (half \/ (op.done # {} /\ ~op.noted))
  /\ UNCHANGED <<files, turns, running, last, aside, edits, lost, other, whole>>
Note ==
  /\ op.is = "writing" /\ op.done = Touched
  /\ turns' = IF op.kind \in {"undo", "redo"}
                THEN [turns EXCEPT ![Len(turns)].stands = op.to] ELSE turns
  /\ last' = IF op.kind = "undo" THEN [is |-> "undone", from |-> op.from, to |-> op.to]
             ELSE IF op.kind = "redo" THEN Nothing ELSE last
  /\ aside' = IF op.kind = "back" THEN [is |-> "aside", from |-> op.from, to |-> op.to, edits |-> op.edits]
              ELSE IF op.kind = "bring" THEN Nothing ELSE aside
  /\ whole' = (whole /\ ~(op.kind = "bring" /\ aside.edits = edits /\ files # op.to))
  /\ op' = Idle
  /\ UNCHANGED <<files, running, edits, lost, other, half>>

Next ==
  \/ TurnRuns \/ TurnEnds
  \/ \E line \in Lines : PersonEdits(line) \/ WriteFile(line) \/ LeaveEdited(line)
  \/ \E lines \in SUBSET Lines : Undo(lines)
  \/ Redo \/ GoBack \/ BringBack
  \/ WriteDown \/ Refuse \/ Note \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ files \in Files /\ Len(turns) <= 2
  /\ op.is \in {"idle", "planned", "writing"}
EditsStay == ~lost
OnlyWhatWasAsked == ~other
RefusedChangesNothing == op.is = "planned" => \A l \in Lines : files[l] \in {op.saw[l], Person}
NoTurnMeanwhile == op # Idle => ~running
LaterTurnsComeBackWhole == whole
SetAsideEndsWithTheNextMessage == running => aside = Nothing
AnUnfinishedStepIsKnown == ~half
=============================================================================
