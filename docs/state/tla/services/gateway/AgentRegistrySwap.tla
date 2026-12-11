-------------------------- MODULE AgentRegistrySwap --------------------------
(* Registry snapshots on one gateway and one conversation bound to an agent.  *)
(* Both agents are standard-acp catalog agents: listed only while present in  *)
(* the snapshot and enabled on this host for their current launch digest      *)
(* (ver). Every swap (add, retire, digest change, enablement) is one publish  *)
(* under the catalog write guard. A harness open and a turn's start take a   *)
(* synchronous catalog read guard, check the registry, then try the turn's    *)
(* AccountGate lease without waiting, then spawn or start; the guard is       *)
(* dropped as soon as that returns and is never kept by the running process.  *)
(* A harness keeps the launch (hv) it was opened for: it is offered only     *)
(* while that launch is the one enabled now. Every publish marks the live     *)
(* conversations for a sweep, which ends an idle harness whose launch is not  *)
(* offered, so the next message opens on the launch enabled then.            *)
EXTENDS Naturals

CONSTANTS A, B, NoAgent

OpenChecksRegistry == TRUE  \* FALSE: a harness opens without asking the current snapshot
AdmitChecksRegistry == TRUE \* FALSE: a turn is admitted on a warm harness without asking the current snapshot
GuardedStart == TRUE        \* FALSE: the registry check is made without the read guard, so a swap can come between it and the start
DropGuardAfterSpawn == TRUE \* FALSE: the catalog read guard is kept for the life of the spawned process
HoldDriver == TRUE          \* FALSE: a running turn reads its agent's descriptor from the snapshot on each step
DigestGatesListing == TRUE  \* FALSE: an agent stays listed after a digest change because it was enabled once
SweepEndsStale == TRUE      \* FALSE: the sweep after a publish leaves an idle harness whose launch is no longer offered

Agents == {A, B}
MaxRev == 4
MaxVer == 2

VARIABLES present, ver, enabled, rev, st, ag, hv, tv, openUnlisted, newOnRetired, driftTurn, guard, dirty, busy

vars == <<present, ver, enabled, rev, st, ag, hv, tv, openUnlisted, newOnRetired, driftTurn, guard, dirty, busy>>

States == {"None", "Closed", "Opening", "Idle", "Admitted", "Running"}

Truly(x) == present[x] /\ enabled[x] = ver[x]
Listed(x) == present[x] /\ (IF DigestGatesListing THEN enabled[x] = ver[x] ELSE enabled[x] # 0)
Offered(x, v) == Listed(x) /\ (DigestGatesListing => v = ver[x])

TypeOK ==
  /\ present \in [Agents -> BOOLEAN]
  /\ ver \in [Agents -> 1..MaxVer]
  /\ enabled \in [Agents -> 0..MaxVer]
  /\ rev \in 0..MaxRev
  /\ st \in States
  /\ ag \in Agents \cup {NoAgent}
  /\ hv \in 0..MaxVer
  /\ tv \in 0..MaxVer
  /\ openUnlisted \in BOOLEAN
  /\ newOnRetired \in BOOLEAN
  /\ driftTurn \in BOOLEAN
  /\ guard \in BOOLEAN
  /\ dirty \in BOOLEAN
  /\ busy \in BOOLEAN

Init ==
  /\ present = [x \in Agents |-> x = A]
  /\ ver = [x \in Agents |-> 1]
  /\ enabled = [x \in Agents |-> IF x = A THEN 1 ELSE 0]
  /\ rev = 0
  /\ st = "None"
  /\ ag = NoAgent
  /\ hv = 0
  /\ tv = 0
  /\ openUnlisted = FALSE
  /\ newOnRetired = FALSE
  /\ driftTurn = FALSE
  /\ guard = FALSE
  /\ dirty = FALSE
  /\ busy = FALSE

Swapped(x) ==
  /\ ~guard
  /\ rev < MaxRev /\ rev' = rev + 1
  /\ dirty' = TRUE
  /\ UNCHANGED <<busy, st, ag, hv, openUnlisted, newOnRetired, guard>>
  /\ IF ~HoldDriver /\ st = "Running" /\ ag = x
       THEN /\ tv' = ver'[x]
            /\ driftTurn' = (driftTurn \/ ver'[x] # hv \/ ~present'[x])
       ELSE UNCHANGED <<tv, driftTurn>>

AddAgent(x) ==
  /\ ~present[x]
  /\ present' = [present EXCEPT ![x] = TRUE]
  /\ UNCHANGED <<ver, enabled>>
  /\ Swapped(x)

Retire(x) ==
  /\ present[x]
  /\ present' = [present EXCEPT ![x] = FALSE]
  /\ UNCHANGED <<ver, enabled>>
  /\ Swapped(x)

ChangeDigest(x) ==
  /\ present[x] /\ ver[x] < MaxVer
  /\ ver' = [ver EXCEPT ![x] = @ + 1]
  /\ UNCHANGED <<present, enabled>>
  /\ Swapped(x)

Enable(x) ==
  /\ present[x] /\ enabled[x] # ver[x]
  /\ enabled' = [enabled EXCEPT ![x] = ver[x]]
  /\ UNCHANGED <<present, ver>>
  /\ Swapped(x)

Create(x) ==
  /\ st = "None" /\ Listed(x)
  /\ st' = "Closed" /\ ag' = x
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, hv, tv, openUnlisted, newOnRetired, driftTurn, guard>>

Open ==
  /\ st = "Closed"
  /\ OpenChecksRegistry => Listed(ag)
  /\ st' = "Opening" /\ guard' = TRUE /\ hv' = ver[ag]
  /\ openUnlisted' = (openUnlisted \/ ~Truly(ag))
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, tv, newOnRetired, driftTurn>>

Spawned ==
  /\ st = "Opening"
  /\ st' = "Idle" /\ guard' = ~DropGuardAfterSpawn
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, hv, tv, openUnlisted, newOnRetired, driftTurn>>

Sweep ==
  /\ dirty
  /\ IF st = "Idle" /\ ~Offered(ag, hv)
       THEN IF busy
              THEN UNCHANGED <<dirty, busy, st, hv, guard>>
              ELSE IF SweepEndsStale
                     THEN st' = "Closed" /\ hv' = 0 /\ guard' = FALSE /\ dirty' = FALSE
                     ELSE dirty' = FALSE /\ UNCHANGED <<st, hv, guard>>
       ELSE dirty' = FALSE /\ UNCHANGED <<st, hv, guard>>
  /\ UNCHANGED <<busy, present, ver, enabled, rev, ag, tv, openUnlisted, newOnRetired, driftTurn>>

Close ==
  /\ st = "Idle" /\ ~busy
  /\ st' = "Closed" /\ hv' = 0 /\ guard' = FALSE
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, tv, openUnlisted, newOnRetired, driftTurn>>

LeaseBusy ==
  /\ st = "Opening"
  /\ st' = "Closed" /\ hv' = 0 /\ guard' = FALSE
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, tv, openUnlisted, newOnRetired, driftTurn>>

Admit ==
  /\ st = "Idle"
  /\ IF AdmitChecksRegistry /\ ~Offered(ag, hv)
       THEN UNCHANGED <<st, guard>>
       ELSE /\ st' = "Admitted" /\ guard' = GuardedStart
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, hv, tv, openUnlisted, newOnRetired, driftTurn>>

Start ==
  /\ st = "Admitted"
  /\ st' = "Running" /\ tv' = hv /\ guard' = FALSE
  /\ newOnRetired' = (newOnRetired \/ ~Truly(ag) \/ hv # ver[ag])
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, hv, openUnlisted, driftTurn>>

StartLeaseBusy ==
  /\ st = "Admitted"
  /\ st' = "Idle" /\ guard' = FALSE
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, ag, hv, tv, openUnlisted, newOnRetired, driftTurn>>

Finish ==
  /\ st = "Running"
  /\ st' = "Idle" /\ tv' = 0 /\ dirty' = TRUE
  /\ UNCHANGED <<busy, present, ver, enabled, rev, ag, hv, guard, openUnlisted, newOnRetired, driftTurn>>

BeginBusy ==
  /\ st = "Idle" /\ ~busy
  /\ busy' = TRUE
  /\ UNCHANGED <<dirty, busy, present, ver, enabled, rev, st, ag, hv, tv, openUnlisted, newOnRetired, driftTurn, guard>>

EndBusy ==
  /\ busy
  /\ busy' = FALSE /\ dirty' = TRUE
  /\ UNCHANGED <<present, ver, enabled, rev, st, ag, hv, tv, openUnlisted, newOnRetired, driftTurn, guard>>

Next ==
  \/ \E x \in Agents : AddAgent(x) \/ Retire(x) \/ ChangeDigest(x) \/ Enable(x) \/ Create(x)
  \/ Open \/ Spawned \/ LeaseBusy \/ Close \/ Sweep \/ BeginBusy \/ EndBusy \/ Admit \/ Start \/ StartLeaseBusy \/ Finish

Spec == Init /\ [][Next]_vars

NoOpenForUnlisted == ~openUnlisted
RetiredGetsNothingNew == ~newOnRetired
LiveTurnKeepsItsDriver == st = "Running" => (tv = hv /\ ~driftTurn)
GuardOnlyAroundSpawn == guard => st \in {"Opening", "Admitted"}
SweptHarnessIsOffered == (~dirty /\ st = "Idle") => Offered(ag, hv)
=============================================================================
