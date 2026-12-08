---- MODULE SimClock ----
EXTENDS Integers, FiniteSets
CONSTANTS Procs, Sleepers, Periodic, MaxReal, MaxWarp, MaxDur, Jitter, Period, Rounds

OwnerDef == [s \in Sleepers |-> IF s = "s1" \/ "agent" \notin Procs THEN "gateway" ELSE "agent"]
OwnerOf == OwnerDef

VARIABLES real, offset, seen, pend, st, sub, stale, req, dl, used, rounds, slipped

vars == <<real, offset, seen, pend, st, sub, stale, req, dl, used, rounds>>

View(p) == real + seen[p]

TypeOK ==
  /\ real \in 0..MaxReal
  /\ offset \in 0..MaxWarp
  /\ seen \in [Procs -> 0..MaxWarp]
  /\ st \in [Sleepers -> {"idle", "reading", "armed", "woken"}]
  /\ sub \in [Sleepers -> BOOLEAN]
  /\ stale \in [Sleepers -> BOOLEAN]
  /\ rounds \in [Sleepers -> 0..Rounds]

Init ==
  /\ real = 0 /\ offset = 0
  /\ seen = [p \in Procs |-> 0]
  /\ pend = [p \in Procs |-> {}]
  /\ st = [s \in Sleepers |-> "idle"]
  /\ sub = [s \in Sleepers |-> FALSE]
  /\ stale = [s \in Sleepers |-> FALSE]
  /\ req = [s \in Sleepers |-> 0]
  /\ dl = [s \in Sleepers |-> 0]
  /\ used = [s \in Sleepers |-> 0]
  /\ rounds = [s \in Sleepers |-> 0]
  /\ slipped = {}

Begin(s, d, j) ==
  LET p == OwnerOf[s] IN
  /\ st[s] = "idle"
  /\ rounds[s] < Rounds
  /\ (s \in Periodic) => (d = Period /\ j = 0)
  /\ st' = [st EXCEPT ![s] = "reading"]
  /\ sub' = [sub EXCEPT ![s] = TRUE]
  /\ used' = [used EXCEPT ![s] = seen[p]]
  /\ stale' = [stale EXCEPT ![s] = FALSE]
  /\ req' = [req EXCEPT ![s] = View(p) + d]
  /\ dl' = [dl EXCEPT ![s] = View(p) + d + j]
  /\ UNCHANGED <<real, offset, seen, pend, rounds>>

Arm(s) ==
  /\ st[s] = "reading"
  /\ st' = [st EXCEPT ![s] = "armed"]
  /\ UNCHANGED <<real, offset, seen, pend, sub, stale, req, dl, used, rounds>>

Tick ==
  /\ real < MaxReal
  /\ real' = real + 1
  /\ UNCHANGED <<offset, seen, pend, st, sub, stale, req, dl, used, rounds>>

Warp(k) ==
  /\ offset + k <= MaxWarp
  /\ offset' = offset + k
  /\ pend' = [p \in Procs |-> pend[p] \cup {offset + k}]
  /\ UNCHANGED <<real, seen, st, sub, stale, req, dl, used, rounds>>

Max(a, b) == IF a > b THEN a ELSE b

Apply(p, v) ==
  /\ v \in pend[p]
  /\ pend' = [pend EXCEPT ![p] = pend[p] \ {v}]
  /\ seen' = [seen EXCEPT ![p] = Max(seen[p], v)]
  /\ stale' = [s \in Sleepers |-> IF OwnerOf[s] = p /\ sub[s] /\ st[s] \in {"reading", "armed"} THEN TRUE ELSE stale[s]]
  /\ UNCHANGED <<real, offset, st, sub, req, dl, used, rounds>>

Rearm(s) ==
  /\ stale[s]
  /\ st[s] = "armed"
  /\ used' = [used EXCEPT ![s] = seen[OwnerOf[s]]]
  /\ stale' = [stale EXCEPT ![s] = FALSE]
  /\ UNCHANGED <<real, offset, seen, pend, st, sub, req, dl, rounds>>

NextTick(s) == View(OwnerOf[s]) - ((View(OwnerOf[s]) - req[s]) % Period) + Period

Wake(s) ==
  LET p == OwnerOf[s] IN
  /\ st[s] = "armed"
  /\ real >= dl[s] - used[s]
  /\ rounds' = [rounds EXCEPT ![s] = rounds[s] + 1]
  /\ IF s \in Periodic /\ rounds[s] + 1 < Rounds
       THEN /\ st' = [st EXCEPT ![s] = "reading"]
            /\ used' = [used EXCEPT ![s] = seen[p]]
            /\ stale' = [stale EXCEPT ![s] = FALSE]
            /\ req' = [req EXCEPT ![s] = NextTick(s)]
            /\ dl' = [dl EXCEPT ![s] = NextTick(s)]
       ELSE /\ st' = [st EXCEPT ![s] = IF s \in Periodic THEN "woken" ELSE "idle"]
            /\ UNCHANGED <<used, stale, req, dl>>
  /\ UNCHANGED <<real, offset, seen, pend, sub>>

Step ==
  \/ \E s \in Sleepers, d \in 1..MaxDur, j \in 0..Jitter : Begin(s, d, j)
  \/ \E s \in Sleepers : Arm(s) \/ Rearm(s) \/ Wake(s)
  \/ Tick
  \/ \E k \in 1..MaxWarp : Warp(k)
  \/ \E p \in Procs, v \in 1..MaxWarp : Apply(p, v)

Settle ==
  \/ \E s \in Sleepers : Arm(s) \/ Rearm(s) \/ Wake(s)
  \/ \E p \in Procs, v \in 1..MaxWarp : Apply(p, v)

WakeNeverEarlyStep == \A s \in Sleepers : (st[s] = "armed" /\ rounds'[s] > rounds[s]) => View(OwnerOf[s]) >= req[s]
ViewNeverBackStep == \A p \in Procs : View(p)' >= View(p)
NoBurstStep == \A s \in Periodic : (rounds'[s] > rounds[s] /\ st'[s] = "reading") => req'[s] > View(OwnerOf[s])

Slips ==
  (IF WakeNeverEarlyStep THEN {} ELSE {"WakeNeverEarly"})
  \cup (IF ViewNeverBackStep THEN {} ELSE {"ViewNeverBack"})
  \cup (IF NoBurstStep THEN {} ELSE {"NoBurst"})

Next == Step /\ slipped' = slipped \cup Slips

Spec == Init /\ [][Next]_<<vars, slipped>>
  /\ \A s \in Sleepers : WF_vars(Arm(s)) /\ WF_vars(Rearm(s)) /\ WF_vars(Wake(s))
  /\ \A p \in Procs : WF_vars(\E v \in 1..MaxWarp : Apply(p, v))

WakeNeverEarly == "WakeNeverEarly" \notin slipped
ViewNeverBack == "ViewNeverBack" \notin slipped
NoBurst == "NoBurst" \notin slipped
DueSleeperNeverStuck == \A s \in Sleepers : (st[s] = "armed" /\ real + offset >= dl[s]) => ENABLED Settle
DueSleeperWakesWithoutRealTime == \A s \in Sleepers : [](st[s] = "armed" /\ real + offset >= dl[s] => <>(st[s] # "armed" \/ real + offset < dl[s]))

ControlScope == slipped = {} /\ Cardinality({s \in Sleepers : st[s] \in {"reading", "armed"}}) <= 1
====
