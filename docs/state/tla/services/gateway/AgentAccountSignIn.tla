---- MODULE AgentAccountSignIn ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxTurns, MaxSettles, MaxVersion

Accounts == {"personal", "work"}
Removable == {"work"}
Expiring == {"personal"}

KeyByAccount == TRUE
VersionByAccount == TRUE
ProbeByAccount == TRUE
DropOnRemove == TRUE
IgnoreRemoved == TRUE

None == [at |-> 0, kind |-> "none", ver |-> 0, runVer |-> 0]

VARIABLES login, version, present, clock, settled, pending, evidence, newestAt, newestWorked, crossed

vars == <<login, version, present, clock, settled, pending, evidence, newestAt, newestWorked, crossed>>

Logins == {"none", "good", "expired"}
Kinds == {"refused", "worked"}
Observation == [acct : Accounts, at : 1..MaxTurns, kind : Kinds, runVer : 0..MaxVersion]
Evidence == [at : 0..MaxTurns, kind : Kinds \cup {"none"}, ver : 0..MaxVersion, runVer : 0..MaxVersion]

TypeOK ==
    /\ login \in [Accounts -> Logins]
    /\ version \in [Accounts -> 0..MaxVersion]
    /\ present \in [Accounts -> BOOLEAN]
    /\ clock \in 0..MaxTurns
    /\ settled \in 0..MaxSettles
    /\ pending \subseteq Observation
    /\ evidence \in [Accounts -> Evidence]
    /\ newestAt \in [Accounts -> 0..MaxTurns]
    /\ newestWorked \in [Accounts -> BOOLEAN]
    /\ crossed \in BOOLEAN

Init ==
    /\ login = [personal |-> "good", work |-> "none"]
    /\ version = [a \in Accounts |-> 0]
    /\ present = [a \in Accounts |-> TRUE]
    /\ clock = 0
    /\ settled = 0
    /\ pending = {}
    /\ evidence = [a \in Accounts |-> None]
    /\ newestAt = [a \in Accounts |-> 0]
    /\ newestWorked = [a \in Accounts |-> FALSE]
    /\ crossed = FALSE

ProbeHome(a) == IF ProbeByAccount THEN a ELSE "personal"

ProbeSaysSignedIn(a) == login[ProbeHome(a)] # "none"

StillRefused(a) == evidence[a].kind = "refused" /\ evidence[a].ver = version[a]

Readiness(a) ==
    IF ~present[a] THEN "gone"
    ELSE IF ~ProbeSaysSignedIn(a) THEN "needs"
    ELSE IF StillRefused(a) THEN "needs"
    ELSE "ready"

Mark(a) ==
    crossed' = (crossed \/ \E b \in Accounts \ {a} : Readiness(b)' # Readiness(b))

Result(a, t) == [acct |-> a, at |-> t,
                 kind |-> IF login[a] = "good" THEN "worked" ELSE "refused",
                 runVer |-> version[a]]

Settle(a) ==
    /\ present[a]
    /\ login[a] # "none"
    /\ clock < MaxTurns
    /\ settled < MaxSettles
    /\ clock' = clock + 1
    /\ settled' = settled + 1
    /\ pending' = pending \cup {Result(a, clock + 1)}
    /\ UNCHANGED <<login, version, present, evidence, newestAt, newestWorked>>
    /\ Mark(a)

SettleSameMoment(a) ==
    /\ present[a]
    /\ login[a] # "none"
    /\ clock > 0
    /\ settled < MaxSettles
    /\ settled' = settled + 1
    /\ pending' = pending \cup {Result(a, clock)}
    /\ UNCHANGED <<login, version, present, clock, evidence, newestAt, newestWorked>>
    /\ Mark(a)

Outranks(o, e) ==
    \/ o.at > e.at
    \/ o.at = e.at /\ o.kind = "worked" /\ e.kind = "refused"

Slot(a) == IF KeyByAccount THEN {a} ELSE Accounts

Entry(o) == [at |-> o.at, kind |-> o.kind,
             ver |-> IF o.kind = "refused" THEN version[o.acct] ELSE 0,
             runVer |-> o.runVer]

Take(o) == Outranks(o, evidence[o.acct]) /\ (present[o.acct] \/ ~IgnoreRemoved)

Observe(o) ==
    /\ o \in pending
    /\ pending' = pending \ {o}
    /\ newestAt' = [newestAt EXCEPT ![o.acct] = IF o.at > @ THEN o.at ELSE @]
    /\ newestWorked' = [newestWorked EXCEPT ![o.acct] =
                          IF o.at > newestAt[o.acct] THEN o.kind = "worked"
                          ELSE IF o.at = newestAt[o.acct] THEN @ \/ o.kind = "worked"
                          ELSE @]
    /\ evidence' = [b \in Accounts |->
                      IF Take(o) /\ b \in Slot(o.acct) THEN Entry(o) ELSE evidence[b]]
    /\ UNCHANGED <<login, version, present, clock, settled>>
    /\ Mark(o.acct)

ObserveOne == \E o \in pending : Observe(o)

Expire(a) ==
    /\ a \in Expiring
    /\ present[a]
    /\ login[a] = "good"
    /\ login' = [login EXCEPT ![a] = "expired"]
    /\ UNCHANGED <<version, present, clock, settled, pending, evidence, newestAt, newestWorked>>
    /\ Mark(a)

SignIn(a) ==
    /\ present[a]
    /\ login[a] # "good"
    /\ \A b \in Accounts : (b = a \/ ~VersionByAccount) => version[b] < MaxVersion
    /\ login' = [login EXCEPT ![a] = "good"]
    /\ version' = [b \in Accounts |->
                     IF b = a \/ ~VersionByAccount THEN version[b] + 1 ELSE version[b]]
    /\ UNCHANGED <<present, clock, settled, pending, evidence, newestAt, newestWorked>>
    /\ Mark(a)

Remove(a) ==
    /\ a \in Removable
    /\ present[a]
    /\ present' = [present EXCEPT ![a] = FALSE]
    /\ evidence' = IF DropOnRemove THEN [evidence EXCEPT ![a] = None] ELSE evidence
    /\ UNCHANGED <<login, version, clock, settled, pending, newestAt, newestWorked>>
    /\ Mark(a)

Next ==
    \/ \E a \in Accounts :
          \/ Settle(a)
          \/ SettleSameMoment(a)
          \/ Expire(a)
          \/ SignIn(a)
          \/ Remove(a)
    \/ ObserveOne

Spec == Init /\ [][Next]_vars

OwnProbe(a) == IF login[a] = "none" THEN "needs" ELSE "ready"

KeepsNewest == \A a \in Accounts : present[a] => evidence[a].at = newestAt[a]

SameMomentWorkedWins ==
    \A a \in Accounts : (present[a] /\ newestWorked[a]) => evidence[a].kind = "worked"

WorkedMeansReady ==
    \A a \in Accounts : (present[a] /\ evidence[a].kind = "worked") => Readiness(a) = "ready"

RefusedUnchangedMeansNeeds ==
    \A a \in Accounts :
        (present[a] /\ evidence[a].kind = "refused" /\ evidence[a].runVer = version[a])
            => Readiness(a) = "needs"

SignInClears ==
    \A a \in Accounts :
        (present[a] /\ evidence[a].kind = "refused" /\ version[a] > evidence[a].ver)
            => Readiness(a) = OwnProbe(a)

NoEvidenceIsProbe ==
    \A a \in Accounts : (present[a] /\ evidence[a].kind = "none") => Readiness(a) = OwnProbe(a)

ProbeReadsOwnAccount ==
    \A a \in Accounts : (present[a] /\ login[a] = "none") => Readiness(a) = "needs"

RemovedAccountIgnored ==
    \A a \in Accounts : ~present[a] => evidence[a] = None

OtherAccountUnaffected == ~crossed

Witness == TRUE
====
