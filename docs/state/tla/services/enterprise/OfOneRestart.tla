---- MODULE OfOneRestart -------------------------------------------------------
\* Enterprise layer, E3 (ENT-3a): the enterprise of one a gateway embeds,
\* across gateway restarts. Once a person's principal is their enterprise
\* person id, the enterprise of one must keep who it bound to whom, and the
\* key its views are signed with; the organization must keep the key it
\* pinned. These live in three of the leader's stores: the enterprise of
\* one's own SQL store (its record), the deployment secrets (the signing
\* keyring) and the link store (the pinned keys and the last view). Any one
\* can be lost, say by a partial restore; a start that finds them out of
\* step refuses and says how to recover, rather than minting new people or
\* a key nobody pinned. The deployment's sign-in settings may change
\* between two runs, and the enterprise of one's sign-in source follows.
\*
\* One sign-in pair k under issuer i1 or i2; the gateway runs, stops and
\* starts again; settings may switch issuer and any store may be lost while
\* it is stopped.
EXTENDS Integers, TLC

Issuers == {"i1", "i2"}
Ids == {"n1", "n2", "n3"}
Keys == {"q1", "q2"}
None == "none"
MaxStarts == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/of-one-restart.mjs).
DurableStore == TRUE    \* FALSE: the enterprise of one lives in memory and is founded again at each start
RefuseRemint == TRUE    \* FALSE: a start founds a new enterprise of one over a lost store while the registry holds its people
RefuseNewKey == TRUE    \* FALSE: a start makes a new signing key while the organization pins the lost one
FollowSettings == TRUE  \* FALSE: a stored enterprise of one keeps the sign-in source it was founded with

VARIABLES
  settings, \* the deployment's issuer                           owner: the deployment
  up,       \* the gateway is running                             owner: the process
  founded,  \* the store holds the enterprise of one              owner: the enterprise store
  source,   \* the record's sign-in issuer                        owner: the enterprise store
  binds,    \* [Issuers -> id or None]: who k is under each issuer   owner: the enterprise store
  key,      \* the signer's current key, or None                  owner: the deployment secrets
  pinned,   \* the key the organization pinned, or None           owner: the link store
  members,  \* principals the registry holds for k                owner: the org registry
  lost,     \* which stores were lost so far (each at most once)
  starts,   \* how many starts so far
  seen,     \* ghost: [Issuers -> id or None]: the first id k was given under each issuer
  refused   \* ghost: a start refused

vars == <<settings, up, founded, source, binds, key, pinned, members, lost, starts,
          seen, refused>>

Init ==
  /\ settings \in Issuers /\ up = FALSE
  /\ founded = FALSE /\ source = None
  /\ binds = [i \in Issuers |-> None]
  /\ key = None /\ pinned = None /\ members = {}
  /\ lost = {} /\ starts = 0 /\ seen = [i \in Issuers |-> None] /\ refused = FALSE

Used == {binds[i] : i \in Issuers} \cup {seen[i] : i \in Issuers}
Fresh == CHOOSE x \in Ids : x \notin Used

\* The gateway starts. It refuses when the enterprise store is empty but the
\* registry holds people it bound, or when the keyring is gone but a key is
\* pinned. Otherwise it opens or founds the enterprise of one, sets its
\* sign-in source from the settings, opens or makes the key, and pins it if
\* nothing is pinned.
Start ==
  /\ ~up /\ starts < MaxStarts
  /\ starts' = starts + 1
  /\ LET fnd == DurableStore /\ founded
         remint == ~fnd /\ members # {}
         rekey == key = None /\ pinned # None
     IN
     IF (RefuseRemint /\ remint) \/ (RefuseNewKey /\ rekey) THEN
       /\ refused' = TRUE
       /\ UNCHANGED <<up, founded, source, binds, key, pinned>>
     ELSE
       /\ up' = TRUE /\ founded' = TRUE /\ UNCHANGED refused
       /\ source' = IF ~fnd \/ FollowSettings THEN settings ELSE source
       /\ binds' = IF fnd THEN binds ELSE [i \in Issuers |-> None]
       /\ LET k2 == IF key # None THEN key ELSE CHOOSE q \in Keys : q # pinned
          IN /\ key' = k2
             /\ pinned' = IF pinned = None THEN k2 ELSE pinned
  /\ UNCHANGED <<settings, members, lost, seen>>

Stop ==
  /\ up /\ up' = FALSE
  /\ UNCHANGED <<settings, founded, source, binds, key, pinned, members, lost, starts,
                 seen, refused>>

\* The deployment's issuer changes while the gateway is stopped.
Configure ==
  /\ ~up /\ \E i \in Issuers \ {settings} : settings' = i
  /\ UNCHANGED <<up, founded, source, binds, key, pinned, members, lost, starts,
                 seen, refused>>

\* One store is lost while the gateway is stopped.
Lose ==
  /\ ~up
  /\ \/ "store" \notin lost /\ founded /\ lost' = lost \cup {"store"}
        /\ founded' = FALSE /\ binds' = [i \in Issuers |-> None] /\ source' = None
        /\ UNCHANGED <<key, pinned>>
     \/ "key" \notin lost /\ key # None /\ lost' = lost \cup {"key"}
        /\ key' = None /\ UNCHANGED <<founded, binds, source, pinned>>
     \/ "pins" \notin lost /\ pinned # None /\ lost' = lost \cup {"pins"}
        /\ pinned' = None /\ UNCHANGED <<founded, binds, source, key>>
  /\ UNCHANGED <<settings, up, members, starts, seen, refused>>

\* k signs in under the record's sign-in source and gets the person bound
\* to it there, or a new one; the registry holds that principal.
SignIn ==
  /\ up /\ source \in Issuers
  /\ IF binds[source] = None THEN
       LET n == Fresh IN
       /\ binds' = [binds EXCEPT ![source] = n]
       /\ seen' = IF seen[source] = None THEN [seen EXCEPT ![source] = n] ELSE seen
       /\ members' = members \cup {n}
     ELSE UNCHANGED <<binds, seen, members>>
  /\ UNCHANGED <<settings, up, founded, source, key, pinned, lost, starts, refused>>

\* ---- rules ----

\* Under one issuer, k is always the same person.
PersonStable == \A i \in Issuers : binds[i] # None => binds[i] = seen[i]

\* A running gateway can apply the views its enterprise of one signs.
ViewsApply == up => pinned = key

\* A running enterprise of one signs in people under the deployment's issuer.
SourceFollowsSettings == up => source = settings

\* A start refuses only after one of the stores was lost.
RefusesOnlyOnLoss == refused => lost # {}

TypeOK ==
  /\ settings \in Issuers /\ up \in BOOLEAN /\ founded \in BOOLEAN
  /\ source \in Issuers \cup {None}
  /\ \A i \in Issuers : binds[i] \in Ids \cup {None} /\ seen[i] \in Ids \cup {None}
  /\ key \in Keys \cup {None} /\ pinned \in Keys \cup {None}
  /\ members \subseteq Ids

Healthy == PersonStable /\ ViewsApply /\ SourceFollowsSettings /\ RefusesOnlyOnLoss

Next == Healthy /\ (Start \/ Stop \/ Configure \/ Lose \/ SignIn)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoRestart == starts < 2
NoSecondIssuer == ~(binds["i1"] # None /\ binds["i2"] # None)
NoRefusal == ~refused
NoRepinAfterLostPins == ~(up /\ "pins" \in lost /\ pinned # None)

Witness == TRUE
=============================================================================
