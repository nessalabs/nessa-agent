---- MODULE OfOneRestart -------------------------------------------------------
\* Enterprise layer, E3 (ENT-3a): the enterprise of one a gateway embeds,
\* across gateway restarts. Once a person's principal is their enterprise
\* person id, the enterprise of one must keep who it bound to whom, and the
\* key its views are signed with; the organization must keep the key and
\* the enterprise it pinned and the last view it applied. These live in
\* three of the leader's stores: the enterprise of one's own SQL store (its
\* record), the deployment secrets (the signing keyring) and the link store
\* (the pinned key and enterprise and the last view). Any one can be lost,
\* and the record can be restored from an older copy; a start that finds
\* them out of step refuses and says how to recover, rather than minting
\* new people, following an enterprise the organization never pinned,
\* going back to an older revision, or signing with a key nobody pinned.
\* The deployment's sign-in settings may change between two runs, and the
\* enterprise of one's sign-in source follows.
\*
\* One sign-in pair k under issuer i1 or i2; the gateway runs, stops and
\* starts again; settings may switch issuer, a copy of the record may be
\* taken at any time, and while the gateway is stopped the record may be
\* restored from that copy and the keyring or the link store may be lost.
EXTENDS Integers, TLC

Issuers == {"i1", "i2"}
Ids == {"n1", "n2", "n3"}
Ents == {"e1", "e2", "e3"}
Keys == {"q1", "q2"}
None == "none"
MaxStarts == 3
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/of-one-restart.mjs).
DurableStore == TRUE    \* FALSE: the enterprise of one lives in memory and is founded again at each start
CheckMembers == TRUE    \* FALSE: a start opens a record that lacks people the registry holds
CheckEnterprise == TRUE \* FALSE: a start opens a record of another enterprise than the one the organization pinned
CheckRevision == TRUE   \* FALSE: a start opens a record older than the view the organization applied
RefuseNewKey == TRUE    \* FALSE: a start makes a new signing key while the organization pins the lost one
FollowSettings == TRUE  \* FALSE: a stored enterprise of one keeps the sign-in source it was founded with

NoRecord == [eid |-> None, rev |-> 0, source |-> None, binds |-> [i \in Issuers |-> None]]

VARIABLES
  settings, \* the deployment's issuer                           owner: the deployment
  up,       \* the gateway is running                             owner: the process
  rec,      \* [eid, rev, source, binds] or NoRecord              owner: the enterprise store
  copy,     \* an older copy of the record                        owner: the operator's backup
  key,      \* the signer's current key, or None                  owner: the deployment secrets
  rotated,  \* the keyring holds the rotation from q1 to q2       owner: the deployment secrets
  pinned,   \* the key the organization pinned, or None           owner: the link store
  pinEnt,   \* the enterprise the organization pinned, or None    owner: the link store
  vrev,     \* the revision of the last view the org applied      owner: the link store
  members,  \* principals the registry holds for k                owner: the org registry
  lost,     \* which stores were lost or restored since the last start that ran
  ever,     \* ghost: every store lost or restored so far
  losses,   \* how many losses or restores so far
  starts,   \* how many starts so far
  seen,     \* ghost: [Issuers -> id or None]: the first id k was given under each issuer
  back,     \* ghost: the org applied a view older than one it held
  refused   \* ghost: a start refused

vars == <<settings, up, rec, copy, key, rotated, pinned, pinEnt, vrev, members, lost,
          ever, losses, starts, seen, back, refused>>

Init ==
  /\ settings = "i1" /\ up = FALSE
  /\ rec = NoRecord /\ copy = NoRecord
  /\ key = None /\ rotated = FALSE
  /\ pinned = None /\ pinEnt = None /\ vrev = 0 /\ members = {}
  /\ lost = {} /\ ever = {} /\ losses = 0 /\ starts = 0 /\ seen = [i \in Issuers |-> None] /\ back = FALSE /\ refused = FALSE

Persons(r) == {r.binds[i] : i \in Issuers} \ {None}
Used == Persons(rec) \cup Persons(copy) \cup {seen[i] : i \in Issuers}
Fresh == CHOOSE x \in Ids : x \notin Used
UsedEnts == {rec.eid, copy.eid, pinEnt}
FreshEnt == CHOOSE e \in Ents : e \notin UsedEnts

KeyReachable ==
  key # None /\ (key = pinned \/ (rotated /\ pinned = "q1" /\ key = "q2"))

\* The gateway starts. It refuses when the record lacks a person the
\* registry holds, belongs to another enterprise than the pinned one, is
\* older than the last view applied, or when the keyring is missing or
\* restored to a key not pinned or reachable by rotation. Otherwise it
\* opens or founds the enterprise of one, sets its sign-in source from
\* the settings, opens or makes the key, pins key and enterprise if
\* nothing is pinned, and applies the current view.
Start ==
  /\ ~up /\ starts < MaxStarts
  /\ starts' = starts + 1
  /\ LET r0 == IF DurableStore THEN rec ELSE NoRecord
         r1 == IF r0.eid # None THEN r0
               ELSE [eid |-> FreshEnt, rev |-> 0, source |-> settings,
                     binds |-> [i \in Issuers |-> None]]
         r2 == IF FollowSettings /\ r1.source # settings
               THEN [r1 EXCEPT !.source = settings, !.rev = r1.rev + 1] ELSE r1
         bad == \/ CheckMembers /\ ~(members \subseteq Persons(r0))
                \/ CheckEnterprise /\ pinEnt # None /\ pinEnt # r0.eid
                \/ CheckRevision /\ r0.eid # None /\ vrev > r0.rev
                \/ RefuseNewKey /\ pinned # None /\ ~KeyReachable
     IN
     IF bad \/ r2.rev > MaxRev THEN
       /\ refused' = bad
       /\ UNCHANGED <<up, rec, key, pinned, pinEnt, vrev, back, lost>>
     ELSE
       /\ up' = TRUE /\ rec' = r2 /\ lost' = {} /\ refused' = FALSE
       /\ LET k2 == IF key # None THEN key ELSE CHOOSE q \in Keys : q # pinned
          IN /\ key' = k2
             /\ pinned' = IF pinned = None \/ KeyReachable THEN k2 ELSE pinned
       /\ pinEnt' = IF pinEnt = None THEN r2.eid ELSE pinEnt
       /\ vrev' = r2.rev /\ back' = (back \/ r2.rev < vrev)
  /\ UNCHANGED <<settings, copy, rotated, members, ever, losses, seen>>

Stop ==
  /\ up /\ up' = FALSE
  /\ UNCHANGED <<settings, rec, copy, key, rotated, pinned, pinEnt, vrev, members, lost,
                 ever, losses, starts, seen, back, refused>>

\* The enterprise of one rotates its view key from q1 to q2 while running,
\* and the organization follows the rotation to pin q2.
Rotate ==
  /\ starts = 2 /\ up /\ settings = "i1" /\ key = "q1" /\ ~rotated /\ copy # NoRecord /\ losses = 0 /\ rec.rev = 1
  /\ key' = "q2" /\ rotated' = TRUE /\ pinned' = "q2"
  /\ UNCHANGED <<settings, up, rec, copy, pinEnt, vrev, members, lost, ever, losses,
                 starts, seen, back, refused>>

\* The deployment's issuer changes while the gateway is stopped.
Configure ==
  /\ ~up /\ losses = 0 /\ \E i \in Issuers \ {settings} : settings' = i
  /\ UNCHANGED <<up, rec, copy, key, rotated, pinned, pinEnt, vrev, members, lost, ever,
                 losses, starts, seen, back, refused>>

\* The operator copies the record and keyring, once, while the gateway is stopped.
Backup ==
  /\ ~up /\ copy = NoRecord /\ rec # NoRecord /\ "store" \notin lost
  /\ copy' = rec
  /\ UNCHANGED <<settings, up, rec, key, rotated, pinned, pinEnt, vrev, members, lost, ever, losses,
                 starts, seen, back, refused>>

\* While the gateway is stopped, the record is restored from the copy (an
\* empty copy is a lost store), the keyring is lost or restored from an
\* older backup, or the link store is lost.
Lose ==
  /\ ~up /\ (losses = 0 \/ (losses = 1 /\ lost \in {{"store"}, {"link"}})) /\ losses' = losses + 1
  /\ \/ "store" \notin lost /\ rec # copy /\ lost' = lost \cup {"store"}
        /\ rec' = copy /\ UNCHANGED <<key, rotated, pinned, pinEnt, vrev>>
     \/ lost = {} /\ key # None /\ lost' = lost \cup {"key"}
        /\ \/ key' = None /\ rotated' = FALSE
           \/ rotated /\ key' = "q1" /\ rotated' = FALSE
        /\ UNCHANGED <<rec, pinned, pinEnt, vrev>>
     \/ "link" \notin lost /\ pinned # None /\ lost' = lost \cup {"link"}
        /\ pinned' = None /\ pinEnt' = None /\ vrev' = 0 /\ UNCHANGED <<rec, key, rotated>>
  /\ ever' = ever \cup lost'
  /\ UNCHANGED <<settings, up, copy, members, starts, seen, back, refused>>

\* k signs in under the record's sign-in source and gets the person bound
\* to it there, or a new one as the next revision, which the org applies;
\* the registry holds that principal.
SignIn ==
  /\ up /\ rec.source \in Issuers
  /\ IF rec.binds[rec.source] = None THEN
       LET n == Fresh IN
       /\ rec.rev < MaxRev
       /\ rec' = [rec EXCEPT !.binds[rec.source] = n, !.rev = rec.rev + 1]
       /\ vrev' = rec.rev + 1
       /\ seen' = IF seen[rec.source] = None THEN [seen EXCEPT ![rec.source] = n] ELSE seen
       /\ members' = members \cup {n}
     ELSE UNCHANGED <<rec, vrev, seen, members>>
  /\ UNCHANGED <<settings, up, copy, key, rotated, pinned, pinEnt, lost, ever, losses,
                 starts, back, refused>>

\* ---- rules ----

\* Under one issuer, k is always the same person.
PersonStable == \A i \in Issuers : rec.binds[i] # None => rec.binds[i] = seen[i]

\* A running gateway can apply the views its enterprise of one signs.
ViewsApply == up => pinned = key

\* A running organization follows the enterprise it pinned.
FollowsPinnedEnterprise == up => pinEnt = rec.eid

\* The organization never applies a view older than the last one it holds:
\* a record restored from an older copy does not take it back.
ViewNeverGoesBack == ~back

\* A running enterprise of one signs in people under the deployment's issuer.
SourceFollowsSettings == up => rec.source = settings

\* The last start refused only if a store was lost or restored since the
\* last start that ran: once the stores are back in step, the gateway runs.
RefusesOnlyOnLoss == refused => lost # {}

TypeOK ==
  /\ settings \in Issuers /\ up \in BOOLEAN
  /\ rec.eid \in Ents \cup {None} /\ rec.rev \in 0..MaxRev
  /\ rec.source \in Issuers \cup {None}
  /\ \A i \in Issuers : rec.binds[i] \in Ids \cup {None} /\ seen[i] \in Ids \cup {None}
  /\ key \in Keys \cup {None} /\ rotated \in BOOLEAN
  /\ pinned \in Keys \cup {None}
  /\ pinEnt \in Ents \cup {None} /\ vrev \in 0..MaxRev
  /\ members \subseteq Ids

Healthy ==
  /\ PersonStable /\ ViewsApply /\ FollowsPinnedEnterprise /\ ViewNeverGoesBack
  /\ SourceFollowsSettings /\ RefusesOnlyOnLoss

Next == Healthy /\ (Start \/ Stop \/ Rotate \/ Configure \/ Backup \/ Lose \/ SignIn)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoRestart == starts < 2
NoSecondIssuer == ~(rec.binds["i1"] # None /\ rec.binds["i2"] # None)
NoRefusal == ~refused
NoRepinAfterLostLink == ~(up /\ "link" \in ever /\ pinned # None)
NoRunAfterRestore == ~(up /\ "store" \in ever /\ rec.eid # None)
NoRunAfterTwoLosses == ~(up /\ losses = 2 /\ starts = MaxStarts)

Witness == TRUE
=============================================================================
