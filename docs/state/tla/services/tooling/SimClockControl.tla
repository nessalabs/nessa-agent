---- MODULE SimClockControl ----
EXTENDS Integers, FiniteSets
CONSTANTS Ackers, Others, MaxWarp, MaxReal, MaxRestarts

Procs == Ackers \cup Others

VARIABLES real, mono, wall, lastKind, seen, seenWall, pend, acked, up, restarts, waiting, slipped

vars == <<real, mono, wall, lastKind, seen, seenWall, pend, acked, up, restarts, waiting>>

Line(m, w) == [mono |-> m, wall |-> w]
Lines == {Line(m, w) : m \in 0..MaxWarp, w \in 0..MaxWarp}

TypeOK ==
  /\ real \in 0..MaxReal
  /\ mono \in 0..MaxWarp
  /\ wall \in 0..MaxWarp
  /\ lastKind \in {"none", "monotonic", "wall"}
  /\ seen \in [Procs -> 0..MaxWarp]
  /\ seenWall \in [Procs -> 0..MaxWarp]
  /\ pend \in [Procs -> SUBSET Lines]
  /\ acked \in [Procs -> -1..MaxWarp]
  /\ up \in [Procs -> BOOLEAN]
  /\ restarts \in 0..MaxRestarts
  /\ waiting \subseteq 1..MaxWarp

Init ==
  /\ real = 0 /\ mono = 0 /\ wall = 0
  /\ lastKind = "none"
  /\ seen = [p \in Procs |-> 0]
  /\ seenWall = [p \in Procs |-> 0]
  /\ pend = [p \in Procs |-> {}]
  /\ acked = [p \in Procs |-> 0]
  /\ up = [p \in Procs |-> TRUE]
  /\ restarts = 0
  /\ waiting = {}
  /\ slipped = {}

Max(a, b) == IF a > b THEN a ELSE b

MonoView(p) == real + seen[p]
WallView(p) == real + seenWall[p]

Tick ==
  /\ real < MaxReal
  /\ real' = real + 1
  /\ lastKind' = "none"
  /\ UNCHANGED <<mono, wall, seen, seenWall, pend, acked, up, restarts, waiting>>

Warp(k, kind) ==
  /\ mono + k <= MaxWarp
  /\ mono' = mono + k
  /\ wall' = IF kind = "wall" THEN wall + k ELSE wall
  /\ lastKind' = kind
  /\ pend' = [p \in Procs |-> pend[p] \cup {Line(mono', wall')}]
  /\ waiting' = waiting \cup {mono'}
  /\ UNCHANGED <<real, seen, seenWall, acked, up, restarts>>

Apply(p, v) ==
  /\ v \in pend[p]
  /\ pend' = [pend EXCEPT ![p] = pend[p] \ {v}]
  /\ lastKind' = "none"
  /\ seen' = [seen EXCEPT ![p] = Max(seen[p], v.mono)]
  /\ seenWall' = [seenWall EXCEPT ![p] = Max(seenWall[p], v.wall)]
  /\ UNCHANGED <<real, mono, wall, acked, up, restarts, waiting>>

Ack(p) ==
  /\ p \in Ackers
  /\ acked[p] # seen[p]
  /\ acked' = [acked EXCEPT ![p] = seen[p]]
  /\ lastKind' = "none"
  /\ UNCHANGED <<real, mono, wall, seen, seenWall, pend, up, restarts, waiting>>

Restart(p) ==
  /\ restarts < MaxRestarts
  /\ up[p]
  /\ restarts' = restarts + 1
  /\ lastKind' = "none"
  /\ up' = [up EXCEPT ![p] = FALSE]
  /\ seen' = [seen EXCEPT ![p] = 0]
  /\ seenWall' = [seenWall EXCEPT ![p] = 0]
  /\ acked' = [acked EXCEPT ![p] = -1]
  /\ pend' = [pend EXCEPT ![p] = IF mono = 0 THEN {} ELSE {Line(mono, wall)}]
  /\ UNCHANGED <<real, mono, wall, waiting>>

Ready(p) ==
  /\ ~up[p]
  /\ p \in Ackers => acked[p] >= mono
  /\ up' = [up EXCEPT ![p] = TRUE]
  /\ lastKind' = "none"
  /\ UNCHANGED <<real, mono, wall, seen, seenWall, pend, acked, restarts, waiting>>

Return(t) ==
  /\ t \in waiting
  /\ \A p \in Ackers : up[p] /\ acked[p] >= t
  /\ waiting' = waiting \ {t}
  /\ lastKind' = "none"
  /\ UNCHANGED <<real, mono, wall, seen, seenWall, pend, acked, up, restarts>>

Step ==
  \/ Tick
  \/ \E k \in 1..MaxWarp, kind \in {"monotonic", "wall"} : Warp(k, kind)
  \/ \E p \in Procs : (\E v \in pend[p] : Apply(p, v)) \/ Ack(p) \/ Restart(p) \/ Ready(p)
  \/ \E t \in waiting : Return(t)

MonoNeverBackStep == \A p \in Procs : (up[p] /\ up'[p]) => MonoView(p)' >= MonoView(p)
WallNeverBackStep == \A p \in Procs : (up[p] /\ up'[p]) => WallView(p)' >= WallView(p)
WarpReturnsAfterAppliedStep == \A t \in waiting \ waiting' : \A p \in Ackers : seen[p] >= t
MonotonicLeavesWallStep == lastKind' = "monotonic" => wall' = wall
WallWarpMovesBothStep == lastKind' = "wall" => wall' - wall = mono' - mono
ReadyHasAppliedStep == \A p \in Ackers : (~up[p] /\ up'[p]) => seen[p] >= mono

Slips ==
  (IF MonoNeverBackStep THEN {} ELSE {"MonoNeverBack"})
  \cup (IF WallNeverBackStep THEN {} ELSE {"WallNeverBack"})
  \cup (IF WarpReturnsAfterAppliedStep THEN {} ELSE {"WarpReturnsAfterApplied"})
  \cup (IF ReadyHasAppliedStep THEN {} ELSE {"ReadyHasApplied"})
  \cup (IF MonotonicLeavesWallStep THEN {} ELSE {"MonotonicLeavesWall"})
  \cup (IF WallWarpMovesBothStep THEN {} ELSE {"WallWarpMovesBoth"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ \A p \in Procs : WF_vars(\E v \in pend[p] : Apply(p, v)) /\ WF_vars(Ack(p)) /\ WF_vars(Ready(p))
  /\ WF_vars(\E t \in waiting : Return(t))

MonoNeverBack == "MonoNeverBack" \notin slipped
WallNeverBack == "WallNeverBack" \notin slipped
WarpReturnsAfterApplied == "WarpReturnsAfterApplied" \notin slipped
ReadyHasApplied == "ReadyHasApplied" \notin slipped
NoViewAhead == \A p \in Procs : seen[p] <= mono /\ seenWall[p] <= wall
MonotonicLeavesWall == "MonotonicLeavesWall" \notin slipped
WallWarpMovesBoth == "WallWarpMovesBoth" \notin slipped
WallNeverAheadOfMono == \A p \in Procs : seenWall[p] <= seen[p]
WaitingCanReturn == \A t \in waiting : (\A p \in Ackers : up[p] /\ pend[p] = {} /\ acked[p] = seen[p]) => \A p \in Ackers : seen[p] >= t
WarpEventuallyReturns == \A t \in 1..MaxWarp : [](t \in waiting => <>(t \notin waiting))

ControlScope == slipped = {}
====
