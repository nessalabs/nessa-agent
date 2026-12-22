---- MODULE AccountKeyTakeover ----
\* Whom a person's devices follow when the account key is replaced. A thief
\* with a stolen device holds the account secret, so a new version signed with
\* the old key can be the thief's. Only the person has the recovery code. A
\* version can carry a second signature made with the code of the version it
\* follows, and then it is followed without asking. Otherwise the device keeps
\* what it has and asks the person, who may be wrong.
\* The service may show any version somebody made. Friends read an account key
\* by the same rule as the person's own devices.
EXTENDS Naturals, Sequences

CONSTANT MaxVersion

NeedTheCode == TRUE
CheckEveryStep == TRUE
KeepTheLastApproved == TRUE
KeepTheSecretWhenLeftOut == TRUE
WalkByFollows == TRUE
TakeOnlyAnApprovedCode == TRUE
GoOnOnlyFromAKnownOne == TRUE

Devices == {"laptop", "desktop"}

VARIABLES
  versions,  \* who made each version, which one it follows, whether that
             \* one's code signed it, and which devices it is locked for
  newest,    \* the version each device goes by
  safe,      \* the last version each device reached by the code alone
  secret,    \* the device still holds the secret of its last approved version
  code,      \* whose recovery code each vault takes for the person's
  yes,       \* the person said yes to a thief's version on this device
  left,      \* the person let this device go, by the code or by saying yes
  hasCode    \* whether the person still has the code
vars == <<versions, newest, safe, secret, code, yes, left, hasCode>>

Made == 1..Len(versions)
Whose(v) == versions[v].by

TypeOK ==
  /\ Len(versions) \in 1..MaxVersion
  /\ \A v \in Made:
       /\ versions[v].by \in {"person", "thief"}
       /\ versions[v].follows \in 0..(v - 1)
       /\ versions[v].approved \in BOOLEAN
       /\ versions[v].locks \subseteq Devices
  /\ newest \in [Devices -> Made]
  /\ safe \in [Devices -> Made]
  /\ {secret[d] : d \in Devices} \cup {yes[d] : d \in Devices}
       \cup {left[d] : d \in Devices} \cup {hasCode} \subseteq BOOLEAN
  /\ code \in [Devices -> {"person", "thief"}]

Init ==
  /\ versions = <<[by |-> "person", follows |-> 0, approved |-> TRUE, locks |-> Devices]>>
  /\ newest = [d \in Devices |-> 1]
  /\ safe = [d \in Devices |-> 1]
  /\ secret = [d \in Devices |-> TRUE]
  /\ code = [d \in Devices |-> "person"]
  /\ yes = [d \in Devices |-> FALSE]
  /\ left = [d \in Devices |-> FALSE]
  /\ hasCode \in BOOLEAN

\* The versions reached by going from one to the one it follows.
RECURSIVE Line(_)
Line(v) == IF v = 0 THEN {} ELSE {v} \cup Line(versions[v].follows)

\* Whose signatures a device takes: those of the version it goes by, and of
\* the ones before it.
Counts(d) == IF WalkByFollows THEN Line(newest[d]) ELSE 1..newest[d]

\* Every version after `from`, up to v, was signed with the code.
Approved(from, v) ==
  /\ from \in Line(v)
  /\ \A step \in Line(v): step > from =>
       \/ versions[step].approved
       \/ ~NeedTheCode
       \/ ~CheckEveryStep /\ step # v

Append1(v) == versions' = Append(versions, v)

\* The thief holds the first secret and those of their own versions, and knows
\* the codes of their own versions.
ThiefReplaces(before, locks) ==
  /\ Len(versions) < MaxVersion
  /\ before = 1 \/ Whose(before) = "thief"
  /\ Append1([by |-> "thief", follows |-> before,
              approved |-> Whose(before) = "thief", locks |-> locks])
  /\ UNCHANGED <<newest, safe, secret, code, yes, left, hasCode>>

Goes(d, v, byTheCode) ==
  /\ newest' = [newest EXCEPT ![d] = v]
  /\ safe' = [safe EXCEPT ![d] =
       IF (byTheCode /\ safe[d] \in Line(v) /\ Approved(safe[d], v)) \/ ~KeepTheLastApproved
       THEN v ELSE @]

\* On a device that goes by the newest version, with the code or without it.
PersonReplaces(d, withCode, locks) ==
  /\ Len(versions) < MaxVersion
  /\ secret[d]
  /\ ~left[d]
  /\ d \in locks
  /\ newest[d] = Len(versions)
  /\ Whose(newest[d]) = "person"
  /\ withCode => hasCode
  /\ Append1([by |-> "person", follows |-> newest[d], approved |-> withCode, locks |-> locks])
  /\ newest' = [newest EXCEPT ![d] = Len(versions) + 1]
  /\ safe' = [safe EXCEPT ![d] = IF withCode /\ safe[d] = newest[d] THEN Len(versions) + 1 ELSE @]
  /\ UNCHANGED <<secret, code, yes, left, hasCode>>

\* The newest version was not approved, whoever made it. The code goes on from
\* the last approved one,
\* and only for this device: nobody can tell which others the thief holds.
TakesBack(d) ==
  /\ Len(versions) < MaxVersion
  /\ secret[d]
  /\ hasCode
  /\ ~Approved(safe[d], Len(versions))
  /\ Append1([by |-> "person", follows |-> safe[d], approved |-> TRUE, locks |-> {d}])
  /\ newest' = [newest EXCEPT ![d] = Len(versions) + 1]
  /\ safe' = [safe EXCEPT ![d] = Len(versions) + 1]
  /\ code' = [code EXCEPT ![d] = "person"]
  /\ yes' = [yes EXCEPT ![d] = FALSE]
  /\ left' = [left EXCEPT ![d] = FALSE]
  /\ UNCHANGED <<secret, hasCode>>

\* A device that was left out is let in again on one that is in.
LetsIn(d) ==
  /\ left[d]
  /\ Whose(Len(versions)) = "person"
  /\ \E other \in Devices: ~left[other] /\ newest[other] = Len(versions)
  /\ versions' = [versions EXCEPT ![Len(versions)].locks = @ \cup {d}]
  /\ newest' = [newest EXCEPT ![d] = Len(versions)]
  /\ safe' = [safe EXCEPT ![d] = Len(versions)]
  /\ secret' = [secret EXCEPT ![d] = TRUE]
  /\ code' = [code EXCEPT ![d] = "person"]
  /\ yes' = [yes EXCEPT ![d] = FALSE]
  /\ left' = [left EXCEPT ![d] = FALSE]
  /\ UNCHANGED hasCode

\* The device follows without asking, and leaves when it is not named.
Follows(d, v) ==
  /\ v > newest[d]
  /\ ~left[d]
  /\ Approved(newest[d], v) \/ Approved(safe[d], v)
  /\ IF d \in versions[v].locks
     THEN /\ Goes(d, v, TRUE)
          /\ code' = [code EXCEPT ![d] = Whose(v)]
          /\ yes' = [yes EXCEPT ![d] = @ /\ ~Approved(safe[d], v)]
          /\ UNCHANGED <<secret, left>>
     ELSE /\ left' = [left EXCEPT ![d] = TRUE]
          /\ secret' = [secret EXCEPT ![d] = FALSE]
          /\ UNCHANGED <<newest, safe, code, yes>>
  /\ UNCHANGED <<versions, hasCode>>

\* A version the device may not follow by itself. It only asks.
Asks(d, v) ==
  /\ v > newest[d]
  /\ ~left[d]
  /\ ~(Approved(newest[d], v) \/ Approved(safe[d], v))
  /\ secret' = [secret EXCEPT ![d] = @ /\ (KeepTheSecretWhenLeftOut \/ d \in versions[v].locks)]
  /\ code' = [code EXCEPT ![d] = IF TakeOnlyAnApprovedCode THEN @ ELSE Whose(v)]
  /\ UNCHANGED <<versions, newest, safe, yes, left, hasCode>>

\* The person says that they replaced the key, rightly or not. The device keeps
\* the last approved secret, so that the code can still take the key back. When
\* the version leaves it out, or doesn't follow from any version the device
\* knows, a yes means that it leaves and is let in again.
SaysYes(d, v) ==
  /\ v = Len(versions)
  /\ v > newest[d]
  /\ ~left[d]
  /\ ~(Approved(newest[d], v) \/ Approved(safe[d], v))
  /\ IF d \in versions[v].locks /\ (~GoOnOnlyFromAKnownOne \/ {newest[d], safe[d]} \cap Line(v) # {})
     THEN /\ Goes(d, v, FALSE)
          /\ code' = [code EXCEPT ![d] = Whose(v)]
          /\ yes' = [yes EXCEPT ![d] = @ \/ \E one \in Line(v): Whose(one) = "thief"]
          /\ UNCHANGED <<secret, left>>
     ELSE /\ left' = [left EXCEPT ![d] = TRUE]
          /\ secret' = [secret EXCEPT ![d] = FALSE]
          /\ UNCHANGED <<newest, safe, code, yes>>
  /\ UNCHANGED <<versions, hasCode>>

Next ==
  \/ \E before \in Made, locks \in {{}, Devices}: ThiefReplaces(before, locks)
  \/ \E d \in Devices:
       \/ \E withCode \in BOOLEAN, locks \in {{d}, Devices}: PersonReplaces(d, withCode, locks)
       \/ TakesBack(d)
       \/ LetsIn(d)
       \/ \E v \in Made: Follows(d, v) \/ Asks(d, v) \/ SaysYes(d, v)

Spec == Init /\ [][Next]_vars

\* Must be reachable: each is checked by a probe that expects it to break.
NeverTakenBack == ~\E v \in Made: Whose(v) = "person" /\ v > 2 /\ versions[v].follows = 1
                                  /\ newest["laptop"] = v /\ newest["desktop"] = v

\* A device goes by a thief's version only after the person said yes to it.
ThiefIsNeverFollowed == \A d \in Devices: Whose(newest[d]) = "thief" => yes[d]

\* With the code, the person can always go on from a version of their own.
TheCodeCanTakeItBack ==
  \A d \in Devices: Whose(safe[d]) = "person" /\ (left[d] \/ secret[d])

\* Nothing a thief signed counts, unless the person said yes to it.
ThiefSignsNothing == \A d \in Devices: \A v \in Counts(d): Whose(v) = "thief" => yes[d]

\* Every version a device goes by follows from its last approved one.
OneLine == \A d \in Devices: safe[d] \in Line(newest[d])

\* A vault never takes a thief's recovery code for the person's.
VaultKeepsTheirCode == \A d \in Devices: code[d] = "thief" => yes[d]
====
