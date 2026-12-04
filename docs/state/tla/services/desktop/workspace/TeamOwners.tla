------------------------------ MODULE TeamOwners ------------------------------
\* The desktop's teams wiring: a window reads which owners it may give a
\* project to (owner.choices) and the Teams list (group.list), each at a
\* registry revision, and sends a give (channel.create or owner.transfer) or
\* a team change naming what it read. The gateway alone decides: a give lands
\* only when the person reaches both owners now, a team change only from the
\* revision now, and a team that owns work is never deleted. An answer to an
\* older read is dropped by its sequence number, and a read of what the
\* window looked at before (another team's page) is never shown for what it
\* looks at now.
EXTENDS Naturals
CONSTANT MaxRev, MaxSeq
VARIABLES rev, member, live, owner, asked, reads, shownSeq, shownRev, shownTeam,
          seenRev, given, saved, key, from, shownKey
vars == <<rev, member, live, owner, asked, reads, shownSeq, shownRev, shownTeam,
          seenRev, given, saved, key, from, shownKey>>
window == <<asked, reads, shownSeq, shownRev, shownTeam, seenRev, key, from, shownKey>>
Keys == {"a", "b"}

Owners == {"you", "team"}
Reaches(o) == o = "you" \/ (member /\ live)

Init == rev = 0 /\ member = TRUE /\ live = TRUE /\ owner = "you"
  /\ asked = 0 /\ reads = {} /\ shownSeq = 0 /\ shownRev = 0 /\ shownTeam = TRUE
  /\ seenRev = 0 /\ given = TRUE /\ saved = TRUE
  /\ key = "a" /\ from = 0 /\ shownKey = "a"

\* Another admin takes the person out of the team, or puts them back.
Membership == rev < MaxRev /\ live /\ member' = ~member /\ rev' = rev + 1
  /\ UNCHANGED <<live, owner, given, saved>> /\ UNCHANGED window

\* Deleting the team: refused while it owns work.
Delete == rev < MaxRev /\ live /\ owner # "team" /\ live' = FALSE /\ rev' = rev + 1
  /\ UNCHANGED <<member, owner, given, saved>> /\ UNCHANGED window

\* The window asks; the answer is what the gateway reads now.
Read == asked < MaxSeq /\ asked' = asked + 1
  /\ reads' = reads \cup {[seq |-> asked + 1, rev |-> rev, team |-> member /\ live, key |-> key]}
  /\ UNCHANGED <<rev, member, live, owner, shownSeq, shownRev, shownTeam, seenRev, given, saved,
                 key, from, shownKey>>

\* The window turns to another page (another team's people): nothing read
\* before is shown for it, and only reads asked from now on may be. One turn
\* is enough: a read asked before it is stale whichever page comes next.
Open(k) == key = "a" /\ key' = k /\ from' = asked + 1 /\ shownKey' = "none"
  /\ UNCHANGED <<rev, member, live, owner, asked, reads, shownSeq, shownRev, shownTeam,
                 seenRev, given, saved>>

\* An answer arrives, in any order. Only one newer than the shown one is shown.
Answer == \E a \in reads :
  /\ reads' = reads \ {a}
  /\ (IF a.seq > shownSeq /\ a.seq >= from
       THEN shownSeq' = a.seq /\ shownRev' = a.rev /\ shownTeam' = a.team
            /\ seenRev' = (IF a.rev > seenRev THEN a.rev ELSE seenRev)
            /\ shownKey' = a.key
       ELSE UNCHANGED <<shownSeq, shownRev, shownTeam, seenRev, shownKey>>)
  /\ UNCHANGED <<rev, member, live, owner, asked, given, saved, key, from>>

\* The person picks an owner the window shows; the gateway admits the give
\* only if they reach the owner now and the one they pick.
Give(to) == (to = "you" \/ shownTeam) /\ to # owner
  /\ (IF Reaches(to) /\ Reaches(owner)
       THEN owner' = to /\ given' = (given /\ Reaches(to))
       ELSE UNCHANGED <<owner, given>>)
  /\ UNCHANGED <<rev, member, live, saved>> /\ UNCHANGED window

\* A rename from the Teams page names the revision it read; any other is
\* refused revision_conflict and the page reads again.
Rename == live /\ rev < MaxRev
  /\ (IF shownRev = rev
       THEN rev' = rev + 1 /\ saved' = (saved /\ shownRev = rev)
       ELSE UNCHANGED <<rev, saved>>)
  /\ UNCHANGED <<member, live, owner, given>> /\ UNCHANGED window

Next == Membership \/ Delete \/ Read \/ Answer \/ Rename \/ \E to \in Owners : Give(to)
  \/ Open("b")
Spec == Init /\ [][Next]_vars

TypeOK == rev \in 0..MaxRev /\ member \in BOOLEAN /\ live \in BOOLEAN /\ owner \in Owners
  /\ asked \in 0..MaxSeq /\ shownSeq \in 0..MaxSeq /\ shownRev \in 0..MaxRev
  /\ shownTeam \in BOOLEAN /\ seenRev \in 0..MaxRev /\ given \in BOOLEAN /\ saved \in BOOLEAN
  /\ key \in Keys /\ from \in 0..(MaxSeq + 1) /\ shownKey \in Keys \cup {"none"}

\* Work is never owned by a team that is gone.
OwnedByLive == owner = "team" => live
\* Every give that landed went to an owner the person reached at that moment.
GivenOnlyWhenReached == given
\* A team change is saved only from the revision it was made from.
SavedFromCurrent == saved
\* The window shows the newest answer it has shown, never an older one.
ShownIsNewest == shownRev = seenRev
\* What the window shows was read for what it looks at now, or nothing is.
ShownIsOwnKey == shownKey \in {key, "none"}
\* What the window shows was true at some revision up to now.
ShownNeverAhead == shownRev <= rev
==============================================================================
