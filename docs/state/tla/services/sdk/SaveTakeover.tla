---------------- MODULE SaveTakeover ----------------
EXTENDS Integers, Sequences
\* One conversation's record stream and two writers of it. The older writer
\* (term 1) saves Units units; it may complete a prefix and extend it in the
\* same generation, and it can die at any step or be cut inside a unit, which
\* leaves a partial fact. The newer writer (term 2) raises the store fence,
\* replays the stream and takes over an open save it finds by completing its
\* sealed units, then saves on its own from the position of the last
\* completion. The older writer keeps trying while it lives; the fence
\* refuses it. After a takeover the older writer's binding is refused.
\*
\* `Fold` is the one lineage rule (GroupProgress): a unit continues its group
\* at the next ordinal (an open one, or a completed one in the same
\* generation and base), or opens the next generation at the position of the
\* last completion; a completion closes its own open group at its unit count.
\* Partial and aborted physical attempts are not lineage.
CONSTANT Units
VARIABLES log, fence, old, oldSealed, new, view, newSealed
vars == <<log, fence, old, oldSealed, new, view, newSealed>>

Fact(k, g, b, o, e) == [k |-> k, g |-> g, b |-> b, o |-> o, e |-> e]
Start == [ok |-> TRUE, open |-> FALSE, g |-> -1, b |-> 0, n |-> 0, p |-> 0]
StepF(s, f, i) ==
  IF ~s.ok THEN s
  ELSE IF f.k = "unit" THEN
    IF f.g = s.g /\ f.b = s.b /\ f.o = s.n THEN [s EXCEPT !.n = @ + 1, !.open = TRUE]
    ELSE IF ~s.open /\ f.g = s.g + 1 /\ f.b = s.p /\ f.o = 0
      THEN [s EXCEPT !.g = f.g, !.b = f.b, !.n = 1, !.open = TRUE]
    ELSE [s EXCEPT !.ok = FALSE]
  ELSE IF f.k = "complete" THEN
    IF s.open /\ f.g = s.g /\ f.b = s.b /\ f.o = s.n THEN [s EXCEPT !.open = FALSE, !.p = i]
    ELSE [s EXCEPT !.ok = FALSE]
  ELSE s
RECURSIVE FoldFrom(_, _)
FoldFrom(s, i) == IF i > Len(log) THEN s ELSE FoldFrom(StepF(s, log[i], i), i + 1)
Fold == FoldFrom(Start, 1)
OldGen == 1
OldBase == 2
Appends(e) == e >= fence
Completed(g, o) == \E i \in 1..Len(log) : log[i].k = "complete" /\ log[i].g = g /\ log[i].o = o

Init ==
  /\ log = <<Fact("unit", 0, 0, 0, 1), Fact("complete", 0, 0, 1, 1)>>
  /\ fence = 1
  /\ old = "saving"
  /\ oldSealed = 0
  /\ new = "down"
  /\ view = Start
  /\ newSealed = 0

OldSeal ==
  /\ old = "saving" /\ oldSealed < Units
  /\ IF Appends(1)
       THEN /\ log' = Append(log, Fact("unit", OldGen, OldBase, oldSealed, 1))
            /\ oldSealed' = oldSealed + 1
            /\ UNCHANGED old
       ELSE /\ old' = "deposed" /\ UNCHANGED <<log, oldSealed>>
  /\ UNCHANGED <<fence, new, view, newSealed>>
OldCut ==
  /\ old = "saving" /\ oldSealed < Units
  /\ IF Appends(1)
       THEN log' = Append(log, Fact("partial", OldGen, OldBase, oldSealed, 1))
       ELSE UNCHANGED log
  /\ old' = "dead"
  /\ UNCHANGED <<fence, oldSealed, new, view, newSealed>>
OldComplete ==
  /\ old = "saving" /\ oldSealed >= 1 /\ ~Completed(OldGen, oldSealed)
  /\ IF Appends(1)
       THEN /\ log' = Append(log, Fact("complete", OldGen, OldBase, oldSealed, 1))
            /\ old' = IF oldSealed = Units THEN "done" ELSE "saving"
       ELSE /\ old' = "deposed" /\ UNCHANGED log
  /\ UNCHANGED <<fence, oldSealed, new, view, newSealed>>
OldDie ==
  /\ old = "saving"
  /\ old' = "dead"
  /\ UNCHANGED <<log, fence, oldSealed, new, view, newSealed>>

NewLead ==
  /\ new = "down"
  /\ fence' = 2
  /\ new' = "leading"
  /\ UNCHANGED <<log, old, oldSealed, view, newSealed>>
NewReplay ==
  /\ new = "leading"
  /\ view' = Fold
  /\ new' = "replayed"
  /\ UNCHANGED <<log, fence, old, oldSealed, newSealed>>
NewTakeOver ==
  /\ new = "replayed" /\ view.ok
  /\ IF view.open
       THEN /\ log' = Append(log, Fact("complete", view.g, view.b, view.n, 2))
            /\ view' = [view EXCEPT !.open = FALSE, !.p = Len(log) + 1]
       ELSE UNCHANGED <<log, view>>
  /\ new' = "ready"
  /\ UNCHANGED <<fence, old, oldSealed, newSealed>>
NewSeal ==
  /\ new \in {"ready", "saving"} /\ newSealed < 1
  /\ log' = Append(log, Fact("unit", view.g + 1, view.p, newSealed, 2))
  /\ newSealed' = newSealed + 1
  /\ new' = "saving"
  /\ UNCHANGED <<fence, old, oldSealed, view>>
NewFinish ==
  /\ new = "saving" /\ newSealed = 1
  /\ log' = Append(log, Fact("complete", view.g + 1, view.p, 1, 2))
  /\ new' = "done"
  /\ UNCHANGED <<fence, old, oldSealed, view, newSealed>>

Next ==
  \/ OldSeal \/ OldCut \/ OldComplete \/ OldDie
  \/ NewLead \/ NewReplay \/ NewTakeOver \/ NewSeal \/ NewFinish
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ fence \in {1, 2}
  /\ old \in {"saving", "done", "dead", "deposed"}
  /\ oldSealed \in 0..Units
  /\ new \in {"down", "leading", "replayed", "ready", "saving", "done"}
  /\ newSealed \in 0..1
  /\ \A i \in 1..Len(log) : log[i].k \in {"unit", "complete", "partial"} /\ log[i].e \in {1, 2}
\* Every reader of the stream accepts it.
LineageHolds == Fold.ok
\* Once the newer writer has taken over, no save is left open except its own:
\* every chat it serves reads as published.
ReadableAfterTakeover == new \in {"ready", "done"} => ~Fold.open
\* A save's units all come from one writer.
OneWriterPerSave ==
  \A i, j \in 1..Len(log) :
    (log[i].k = "unit" /\ log[j].k = "unit" /\ log[i].g = log[j].g) => log[i].e = log[j].e
\* Nothing the older writer writes lands after the newer writer's first write.
OldFencedOut ==
  \A i, j \in 1..Len(log) : (i < j /\ log[i].e = 2) => log[j].e = 2
=============================================================================
