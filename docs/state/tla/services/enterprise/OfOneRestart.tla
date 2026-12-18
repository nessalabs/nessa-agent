---- MODULE OfOneRestart -------------------------------------------------------
\* Enterprise layer, E3 (ENT-3a): the enterprise of one a gateway embeds,
\* across gateway restarts. Once a person's principal is their enterprise
\* person id, the enterprise of one must keep who it bound to whom, and the
\* key its views are signed with, across a restart; the organization must
\* keep the key it pinned. The deployment's sign-in settings may change
\* between two runs, and the enterprise of one's sign-in source follows them.
\*
\* One sign-in pair k under issuer i1 or i2. The gateway runs, stops and
\* starts again; settings may switch issuer while it is stopped.
EXTENDS Integers, TLC

Issuers == {"i1", "i2"}
Ids == {"n1", "n2", "n3"}
Keys == {"q1", "q2"}
None == "none"
MaxStarts == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/of-one-restart.mjs).
DurableStore == TRUE    \* FALSE: the enterprise of one lives in memory and is founded again at each start
EnsureSigner == TRUE    \* FALSE: each start makes a new signing key
FollowSettings == TRUE  \* FALSE: a stored enterprise of one keeps the sign-in source it was founded with
FoundOnlyEmpty == TRUE  \* FALSE: each start founds again over the stored enterprise of one

VARIABLES
  settings, \* the deployment's issuer                          owner: the deployment
  up,       \* the gateway is running                            owner: the process
  founded,  \* the store holds the enterprise of one             owner: the enterprise store
  source,   \* the record's sign-in issuer                       owner: the enterprise store
  binds,    \* [Issuers -> id or None]: who k is under each issuer  owner: the enterprise store
  key,      \* the signer's current key, or None                 owner: the deployment secret
  pinned,   \* the key the organization pinned, or None          owner: the org registry
  starts,   \* how many starts so far
  seen,     \* ghost: [Issuers -> id or None]: the first id k was ever given under each issuer
  stuck     \* ghost: a start failed

vars == <<settings, up, founded, source, binds, key, pinned, starts, seen, stuck>>

Init ==
  /\ settings \in Issuers /\ up = FALSE
  /\ founded = FALSE /\ source = None
  /\ binds = [i \in Issuers |-> None]
  /\ key = None /\ pinned = None
  /\ starts = 0 /\ seen = [i \in Issuers |-> None] /\ stuck = FALSE

Fresh(used) == CHOOSE x \in Ids : x \notin used
Used == {binds[i] : i \in Issuers} \cup {seen[i] : i \in Issuers}

\* The gateway starts: it opens or founds the enterprise of one, brings its
\* sign-in source in line with the settings, opens or makes the signing key,
\* and pins it unless it already holds a pinned key.
Start ==
  /\ ~up /\ starts < MaxStarts
  /\ starts' = starts + 1
  /\ LET wiped == ~DurableStore
         fnd == IF wiped THEN FALSE ELSE founded
     IN
     IF fnd /\ ~FoundOnlyEmpty THEN
       \* founding over a stored enterprise is refused as a taken id
       /\ stuck' = TRUE /\ up' = FALSE
       /\ UNCHANGED <<founded, source, binds, key, pinned>>
     ELSE
       /\ up' = TRUE /\ founded' = TRUE /\ UNCHANGED stuck
       /\ source' = IF ~fnd \/ FollowSettings THEN settings ELSE source
       /\ binds' = IF wiped THEN [i \in Issuers |-> None] ELSE binds
       /\ LET k2 == IF EnsureSigner /\ key # None THEN key
                    ELSE CHOOSE q \in Keys : q # key
          IN /\ key' = k2
             /\ pinned' = IF pinned = None THEN k2 ELSE pinned
  /\ UNCHANGED <<settings, seen>>

Stop ==
  /\ up /\ up' = FALSE
  /\ UNCHANGED <<settings, founded, source, binds, key, pinned, starts, seen, stuck>>

\* The deployment's issuer changes while the gateway is stopped.
Configure ==
  /\ ~up /\ \E i \in Issuers \ {settings} : settings' = i
  /\ UNCHANGED <<up, founded, source, binds, key, pinned, starts, seen, stuck>>

\* k signs in under the record's sign-in source. The enterprise returns the
\* person bound to k under it, or mints one.
SignIn ==
  /\ up /\ source \in Issuers
  /\ IF binds[source] = None THEN
       LET n == Fresh(Used) IN
       /\ binds' = [binds EXCEPT ![source] = n]
       /\ seen' = IF seen[source] = None THEN [seen EXCEPT ![source] = n] ELSE seen
     ELSE UNCHANGED <<binds, seen>>
  /\ UNCHANGED <<settings, up, founded, source, key, pinned, starts, stuck>>

\* ---- rules ----

\* Under one issuer, k is always the same person.
PersonStable == \A i \in Issuers : binds[i] # None => binds[i] = seen[i]

\* A running gateway can apply the views its enterprise of one signs.
ViewsApply == up => pinned = key

\* A running enterprise of one signs in people under the deployment's issuer.
SourceFollowsSettings == up => source = settings

\* A start never fails for want of a fresh enterprise.
StartsAgain == ~stuck

TypeOK ==
  /\ settings \in Issuers /\ up \in BOOLEAN /\ founded \in BOOLEAN
  /\ source \in Issuers \cup {None}
  /\ \A i \in Issuers : binds[i] \in Ids \cup {None} /\ seen[i] \in Ids \cup {None}
  /\ key \in Keys \cup {None} /\ pinned \in Keys \cup {None}

Healthy == PersonStable /\ ViewsApply /\ SourceFollowsSettings /\ StartsAgain

Next == Healthy /\ (Start \/ Stop \/ Configure \/ SignIn)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoRestart == starts < 2
NoSecondIssuer == ~(binds["i1"] # None /\ binds["i2"] # None)
NoReturnToIssuer == ~(starts = 3 /\ up /\ binds[settings] # None /\ binds[settings] = seen[settings])

Witness == TRUE
=============================================================================
