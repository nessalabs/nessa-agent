---- MODULE AgentSignInEvidence ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxTurns, MaxVersion

None == [at |-> 0, kind |-> "none", ver |-> 0, runVer |-> 0]

VARIABLES version, works, clock, pending, evidence, newestAt

vars == <<version, works, clock, pending, evidence, newestAt>>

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

Init ==
    /\ version = 0
    /\ works = TRUE
    /\ clock = 0
    /\ pending = {}
    /\ evidence = None
    /\ newestAt = 0

Settle ==
    /\ clock < MaxTurns
    /\ clock' = clock + 1
    /\ pending' = pending \cup {[at |-> clock + 1,
                                 kind |-> IF works THEN "worked" ELSE "refused",
                                 runVer |-> version]}
    /\ UNCHANGED <<version, works, evidence, newestAt>>

Observe(o) ==
    /\ o \in pending
    /\ pending' = pending \ {o}
    /\ newestAt' = IF o.at > newestAt THEN o.at ELSE newestAt
    /\ evidence' = IF o.at > evidence.at
                     THEN [at |-> o.at, kind |-> o.kind,
                           ver |-> IF o.kind = "refused" THEN version ELSE 0,
                           runVer |-> o.runVer]
                     ELSE evidence
    /\ UNCHANGED <<version, works, clock>>

Expire ==
    /\ works
    /\ works' = FALSE
    /\ UNCHANGED <<version, clock, pending, evidence, newestAt>>

SignIn ==
    /\ version < MaxVersion
    /\ version' = version + 1
    /\ works' = TRUE
    /\ UNCHANGED <<clock, pending, evidence, newestAt>>

Next ==
    \/ Settle
    \/ \E o \in pending : Observe(o)
    \/ Expire
    \/ SignIn

Spec == Init /\ [][Next]_vars

Readiness == IF evidence.kind = "refused" /\ evidence.ver = version THEN "needs" ELSE "ready"

KeepsNewest == evidence.at = newestAt

WorkedMeansReady == evidence.kind = "worked" => Readiness = "ready"

RefusedUnchangedMeansNeeds ==
    (evidence.kind = "refused" /\ evidence.runVer = version) => Readiness = "needs"

SignInClears ==
    (evidence.kind = "refused" /\ version > evidence.ver) => Readiness = "ready"

NoEvidenceIsReady == evidence.kind = "none" => Readiness = "ready"
====
