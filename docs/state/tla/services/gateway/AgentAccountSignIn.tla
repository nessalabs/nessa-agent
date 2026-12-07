---- MODULE AgentAccountSignIn ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxTurns, MaxSettles, MaxVersion

Accounts == {"personal", "work"}
Kind == [personal |-> "default", work |-> "folder"]
NessaItem == TRUE
Removable == {"work"}
Expiring == {"personal"}

KeyByAccount == TRUE
VersionByAccount == TRUE
VersionFromStamp == TRUE
ProbeByAccount == TRUE
StoredByAccount == TRUE
WorkedWinsTie == TRUE
NewerOnly == TRUE
DropOnRemove == TRUE
IgnoreRemoved == TRUE

None == [at |-> 0, kind |-> "none", ver |-> 0, seen |-> 0, runStamp |-> 0]

VARIABLES login, stamp, statusMark, present, clock, settled, pending, evidence, newestAt, newestWorked, crossed

vars == <<login, stamp, statusMark, present, clock, settled, pending, evidence, newestAt, newestWorked, crossed>>

ControlScope == TRUE

Logins == {"none", "good", "revoked"}
Kinds == {"refused", "worked"}
Credentials == {"none", "nessa", "ownKey"}
Observation == [acct : Accounts, at : 1..MaxTurns, kind : Kinds, via : {"own", "stored"},
                runStamp : 0..MaxVersion]
Evidence == [at : 0..MaxTurns, kind : Kinds \cup {"none"}, ver : 0..(2 * MaxVersion),
             seen : 0..MaxVersion, runStamp : 0..MaxVersion]

TypeOK ==
    /\ login \in [Accounts -> Logins]
    /\ stamp \in [Accounts -> 0..MaxVersion]
    /\ statusMark \in [Accounts -> 0..MaxVersion]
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
    /\ stamp = [a \in Accounts |-> 0]
    /\ statusMark = [a \in Accounts |-> 0]
    /\ present = [a \in Accounts |-> TRUE]
    /\ clock = 0
    /\ settled = 0
    /\ pending = {}
    /\ evidence = [a \in Accounts |-> None]
    /\ newestAt = [a \in Accounts |-> 0]
    /\ newestWorked = [a \in Accounts |-> FALSE]
    /\ crossed = FALSE

CredentialWith(a, s) ==
    IF ~StoredByAccount THEN (IF s THEN "nessa" ELSE "none")
    ELSE CASE Kind[a] = "default" -> (IF s THEN "nessa" ELSE "none")
           [] Kind[a] = "apiKey" -> "ownKey"
           [] OTHER -> "none"

Credential(a) == CredentialWith(a, NessaItem)

Borrowed(a) == Kind[a] # "default" /\ Credential(a) # "none"

ProbeHome(a) == IF ProbeByAccount THEN a ELSE "personal"

ProbeWith(a, s) ==
    \/ Kind[a] # "default" /\ CredentialWith(a, s) # "none"
    \/ login[ProbeHome(a)] # "none"

ProbeSaysSignedIn(a) == ProbeWith(a, NessaItem)

OwnVersion(a) == IF VersionFromStamp THEN stamp[a] ELSE statusMark[a]

Version(a) ==
    IF VersionByAccount THEN OwnVersion(a)
    ELSE OwnVersion("personal") + OwnVersion("work")

StillRefused(a) == evidence[a].kind = "refused" /\ evidence[a].ver = Version(a)

Readiness(a) ==
    IF ~present[a] THEN "gone"
    ELSE IF ~ProbeSaysSignedIn(a) THEN "needs"
    ELSE IF StillRefused(a) THEN "needs"
    ELSE "ready"

Mark(a) ==
    crossed' = (crossed \/ \E b \in Accounts \ {a} : Readiness(b)' # Readiness(b))

CanRun(a) == login[a] # "none" \/ Borrowed(a)

Result(a, t) ==
    [acct |-> a, at |-> t,
     kind |-> IF Borrowed(a) \/ login[a] = "good" THEN "worked" ELSE "refused",
     via |-> IF Borrowed(a) THEN "stored" ELSE "own",
     runStamp |-> stamp[a]]

Settle(a) ==
    /\ present[a]
    /\ CanRun(a)
    /\ clock < MaxTurns
    /\ settled < MaxSettles
    /\ clock' = clock + 1
    /\ settled' = settled + 1
    /\ pending' = pending \cup {Result(a, clock + 1)}
    /\ UNCHANGED <<login, stamp, statusMark, present, evidence, newestAt, newestWorked>>
    /\ Mark(a)

SettleSameMoment(a) ==
    /\ a \in Expiring
    /\ present[a]
    /\ CanRun(a)
    /\ clock > 0
    /\ settled < MaxSettles
    /\ settled' = settled + 1
    /\ pending' = pending \cup {Result(a, clock)}
    /\ UNCHANGED <<login, stamp, statusMark, present, clock, evidence, newestAt, newestWorked>>
    /\ Mark(a)

Outranks(o, e) ==
    \/ o.at > e.at
    \/ WorkedWinsTie /\ o.at = e.at /\ o.kind = "worked" /\ e.kind = "refused"

Slot(a) == IF KeyByAccount THEN {a} ELSE Accounts

Entry(o) ==
    [at |-> o.at, kind |-> o.kind,
     ver |-> IF o.kind = "refused" THEN Version(o.acct) ELSE 0,
     seen |-> IF o.kind = "refused" THEN stamp[o.acct] ELSE 0,
     runStamp |-> o.runStamp]

Take(o) ==
    /\ Outranks(o, evidence[o.acct]) \/ ~NewerOnly
    /\ present[o.acct] \/ ~IgnoreRemoved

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
    /\ UNCHANGED <<login, stamp, statusMark, present, clock, settled>>
    /\ Mark(o.acct)

ObserveOne ==
    \E o \in pending : Observe(o)

Revoke(a) ==
    /\ a \in Expiring
    /\ present[a]
    /\ login[a] = "good"
    /\ login' = [login EXCEPT ![a] = "revoked"]
    /\ UNCHANGED <<stamp, statusMark, present, clock, settled, pending, evidence, newestAt, newestWorked>>
    /\ Mark(a)

Refresh(a) ==
    /\ a \in Expiring
    /\ present[a]
    /\ login[a] = "revoked"
    /\ statusMark[a] < MaxVersion
    /\ statusMark' = [statusMark EXCEPT ![a] = @ + 1]
    /\ UNCHANGED <<login, stamp, present, clock, settled, pending, evidence, newestAt, newestWorked>>
    /\ Mark(a)

SignIn(a) ==
    /\ present[a]
    /\ login[a] # "good"
    /\ stamp[a] < MaxVersion
    /\ login' = [login EXCEPT ![a] = "good"]
    /\ stamp' = [stamp EXCEPT ![a] = @ + 1]
    /\ statusMark' = [statusMark EXCEPT ![a] = IF login[a] = "none" THEN @ + 1 ELSE @]
    /\ UNCHANGED <<present, clock, settled, pending, evidence, newestAt, newestWorked>>
    /\ Mark(a)

Remove(a) ==
    /\ a \in Removable
    /\ present[a]
    /\ present' = [present EXCEPT ![a] = FALSE]
    /\ evidence' = IF DropOnRemove THEN [evidence EXCEPT ![a] = None] ELSE evidence
    /\ UNCHANGED <<login, stamp, statusMark, clock, settled, pending, newestAt, newestWorked>>
    /\ Mark(a)

Next ==
    \/ \E a \in Accounts :
          \/ Settle(a)
          \/ SettleSameMoment(a)
          \/ Revoke(a)
          \/ Refresh(a)
          \/ SignIn(a)
          \/ Remove(a)
    \/ ObserveOne

Spec == Init /\ [][Next]_vars

OwnProbe(a) == IF CanRun(a) THEN "ready" ELSE "needs"

KeepsNewest == \A a \in Accounts : present[a] => evidence[a].at = newestAt[a]

SameMomentWorkedWins ==
    \A a \in Accounts : (present[a] /\ newestWorked[a]) => evidence[a].kind = "worked"

WorkedMeansReady ==
    \A a \in Accounts : (present[a] /\ evidence[a].kind = "worked") => Readiness(a) = "ready"

RefusedUnchangedMeansNeeds ==
    \A a \in Accounts :
        (present[a] /\ evidence[a].kind = "refused" /\ evidence[a].runStamp = stamp[a])
            => Readiness(a) = "needs"

SignInClears ==
    \A a \in Accounts :
        (present[a] /\ evidence[a].kind = "refused" /\ stamp[a] > evidence[a].seen)
            => Readiness(a) = OwnProbe(a)

NoEvidenceIsProbe ==
    \A a \in Accounts : (present[a] /\ evidence[a].kind = "none") => Readiness(a) = OwnProbe(a)

OwnKey(a) == Kind[a] = "apiKey"

ProbeReadsOwnAccount ==
    \A a \in Accounts :
        (present[a] /\ login[a] = "none" /\ ~OwnKey(a)) => Readiness(a) = "needs"

FolderUsesOwnLogin ==
    \A a \in Accounts :
        (present[a] /\ Kind[a] = "folder")
            => /\ ProbeWith(a, TRUE) = ProbeWith(a, FALSE)
               /\ \A o \in pending : o.acct = a => o.via = "own"

RemovedAccountIgnored ==
    \A a \in Accounts : ~present[a] => evidence[a] = None

OtherAccountUnaffected == ~crossed

Witness == TRUE
====
