---- MODULE AgentSignInEvidence ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxTurns, MaxVersion

None == [at |-> 0, kind |-> "none", ver |-> 0, runVer |-> 0]

VARIABLES version, works, clock, pending, evidence, newestAt, newestWorked

vars == <<version, works, clock, pending, evidence, newestAt, newestWorked>>

Kinds == {"refused", "worked"}
Observation == [at : 1..MaxTurns, kind : Kinds, runVer : 0..MaxVersion]
Evidence == [at : 0..MaxTurns, kind : Kinds \cup {"none"}, ver : 0..MaxVersion, runVer : 0..MaxVersion]

TypeOK ==
    /\ version \in 0..MaxVersion
    /\ works \in BOOLEAN
    /\ clock \in 0..MaxTurns
    /\ pending \subseteq Observation
    /\ evidence \in Evidence
    /\ newestAt \in 0..MaxTurns
    /\ newestWorked \in BOOLEAN

Init ==
    /\ version = 0
    /\ works = TRUE
    /\ clock = 0
    /\ pending = {}
    /\ evidence = None
    /\ newestAt = 0
    /\ newestWorked = FALSE

Settle ==
    /\ clock < MaxTurns
    /\ clock' = clock + 1
    /\ pending' = pending \cup {[at |-> clock + 1,
                                 kind |-> IF works THEN "worked" ELSE "refused",
                                 runVer |-> version]}
    /\ UNCHANGED <<version, works, evidence, newestAt, newestWorked>>

SettleSameMoment ==
    /\ clock > 0
    /\ pending' = pending \cup {[at |-> clock,
                                 kind |-> IF works THEN "worked" ELSE "refused",
                                 runVer |-> version]}
    /\ UNCHANGED <<version, works, clock, evidence, newestAt, newestWorked>>

Outranks(o, e) ==
    \/ o.at > e.at
    \/ o.at = e.at /\ o.kind = "worked" /\ e.kind = "refused"

Observe(o) ==
    /\ o \in pending
    /\ pending' = pending \ {o}
    /\ newestAt' = IF o.at > newestAt THEN o.at ELSE newestAt
    /\ newestWorked' = IF o.at > newestAt THEN o.kind = "worked"
                        ELSE IF o.at = newestAt THEN newestWorked \/ o.kind = "worked"
                        ELSE newestWorked
    /\ evidence' = IF Outranks(o, evidence)
                     THEN [at |-> o.at, kind |-> o.kind,
                           ver |-> IF o.kind = "refused" THEN version ELSE 0,
                           runVer |-> o.runVer]
                     ELSE evidence
    /\ UNCHANGED <<version, works, clock>>

Expire ==
    /\ works
    /\ works' = FALSE
    /\ UNCHANGED <<version, clock, pending, evidence, newestAt, newestWorked>>

SignIn ==
    /\ version < MaxVersion
    /\ version' = version + 1
    /\ works' = TRUE
    /\ UNCHANGED <<clock, pending, evidence, newestAt, newestWorked>>

Next ==
    \/ Settle
    \/ SettleSameMoment
    \/ \E o \in pending : Observe(o)
    \/ Expire
    \/ SignIn

Spec == Init /\ [][Next]_vars

Readiness == IF evidence.kind = "refused" /\ evidence.ver = version THEN "needs" ELSE "ready"

KeepsNewest == evidence.at = newestAt

SameMomentWorkedWins == newestWorked => evidence.kind = "worked"

WorkedMeansReady == evidence.kind = "worked" => Readiness = "ready"

RefusedUnchangedMeansNeeds ==
    (evidence.kind = "refused" /\ evidence.runVer = version) => Readiness = "needs"

SignInClears ==
    (evidence.kind = "refused" /\ version > evidence.ver) => Readiness = "ready"

NoEvidenceIsReady == evidence.kind = "none" => Readiness = "ready"
====
