---------------- MODULE GuestSession ----------------
\* Finite safety abstraction of a teammate reaching a chat on someone's own
\* gateway P through a share, with nothing about the teammate stored on P.
\* Each product session a guest key opens on P carries a statement the org's
\* gateway O signed: who holds the key, that they are still in the org, and
\* their teams. Kai holds key gK. Eve holds gE; nothing on P names Eve and
\* she is in no team P shares with, but she may present any statement she
\* can get: Kai's (stolen), one signed by another org's key, or her own.
\*
\* Authorities, each read where it is used and never copied:
\* - O's registry: whether Kai is in the org (`kaiActive`) and in team T
\*   (`kaiInT`), read only when O signs;
\* - P's registry: whether P is linked to O's org (`linked`, fixed here;
\*   GuestSettle.tla follows unlinking);
\* - P's grant store: the share naming Kai (`shareK`) and the one naming T
\*   (`shareT`), both org-qualified, so unlinking removes them;
\* - the statement each session holds (`sess`), the newest P verified,
\*   dropped at its expiry with the session.
\* Time moves in ticks; a statement lives `Life` ticks from its signing.

EXTENDS Naturals

Life == 2
Keys == {"gK", "gE"}
Roles == {"none", "read", "drive"}
Holder(g) == IF g = "gK" THEN "kai" ELSE "eve"

VARIABLES linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo,
          sigK, sess, reachBad

vars == <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo,
          sigK, sess, reachBad>>

Covers(role, want) == CASE want = "read" -> role \in {"read", "drive"}
                        [] want = "drive" -> role = "drive"

None == [has |-> FALSE, signer |-> "X", key |-> "gK", person |-> "kai",
         inT |-> FALSE, active |-> FALSE, age |-> 0]

Stmt == [has: BOOLEAN, signer: {"X", "Y"}, key: Keys, person: {"kai", "eve"},
         inT: BOOLEAN, active: BOOLEAN, age: 0..Life]

\* The rule, as O and the owner mean it, allowing a lag of one statement's
\* life after Kai leaves the org or the team.
Truth(g, want) ==
  /\ Holder(g) = "kai" /\ linked
  /\ (kaiActive \/ actAgo < Life)
  /\ (Covers(shareK, want) \/ (Covers(shareT, want) /\ (kaiInT \/ teamAgo < Life)))

Live(g) == sess[g].has /\ sess[g].age < Life /\ sess[g].active

\* What P asks Cedar for a session: the statement's person and teams are
\* its parents while it is live.
DecideWith(sk, st, g, want) ==
  /\ linked /\ Live(g)
  /\ ( (sess[g].person = "kai" /\ Covers(sk, want))
       \/ (Covers(st, want) /\ sess[g].inT) )

Decide(g, want) == DecideWith(shareK, shareT, g, want)

\* What P checks before a session holds a statement: O's key signed it,
\* it names the key this session's handshake proved, it has not expired,
\* and it is newer than the one held.
Accepts(g, s) ==
  /\ s.signer = "X"
  /\ s.key = g
  /\ s.age < Life
  /\ (~sess[g].has \/ s.age <= sess[g].age)

TypeOK ==
  /\ linked \in BOOLEAN /\ shareK \in Roles /\ shareT \in Roles
  /\ kaiActive \in BOOLEAN /\ kaiInT \in BOOLEAN
  /\ actAgo \in 0..Life /\ teamAgo \in 0..Life
  /\ sigK \in Stmt /\ sess \in [Keys -> Stmt]
  /\ reachBad \in BOOLEAN

Init ==
  /\ linked = TRUE /\ shareK = "none" /\ shareT = "none"
  /\ kaiActive = TRUE /\ kaiInT = TRUE /\ actAgo = Life /\ teamAgo = Life
  /\ sigK = None /\ sess = [g \in Keys |-> None]
  /\ reachBad = FALSE

Flag(g, want) ==
  /\ reachBad' = (reachBad \/ ~Truth(g, want))

SetShareK(r) ==
  /\ shareK # r /\ shareK' = r
  /\ UNCHANGED <<linked, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess, reachBad>>

SetShareT(r) ==
  /\ shareT # r /\ shareT' = r
  /\ UNCHANGED <<linked, shareK, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess, reachBad>>

\* An org admin removes Kai from the org or T, or adds Kai back. Nothing
\* reaches P.
SetKaiActive(b) ==
  /\ kaiActive # b /\ kaiActive' = b
  /\ actAgo' = (IF b THEN Life ELSE 0)
  /\ UNCHANGED <<linked, shareK, shareT, kaiInT, teamAgo, sigK, sess, reachBad>>

SetKaiInT(b) ==
  /\ kaiInT # b /\ kaiInT' = b
  /\ teamAgo' = (IF b THEN Life ELSE 0)
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, actAgo, sigK, sess, reachBad>>

\* O signs a session statement for Kai's key, from its registry now. It
\* signs only for an active member.
SignKai ==
  /\ kaiActive
  /\ sigK' = [has |-> TRUE, signer |-> "X", key |-> "gK", person |-> "kai",
              inT |-> kaiInT, active |-> TRUE, age |-> 0]
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sess, reachBad>>

\* A session hands P a statement; P keeps it only if it accepts it. Kai's
\* session presents Kai's latest, perhaps late. Eve's presents Kai's
\* (stolen), one another org's key signed claiming she is Kai in T, or her
\* own, which O signs for her as she is.
Offered(g) ==
  IF g = "gK" THEN {sigK}
  ELSE {sigK,
        [has |-> TRUE, signer |-> "Y", key |-> "gE", person |-> "kai",
         inT |-> TRUE, active |-> TRUE, age |-> 0],
        [has |-> TRUE, signer |-> "X", key |-> "gE", person |-> "eve",
         inT |-> FALSE, active |-> TRUE, age |-> 0]}

Present(g) ==
  /\ \E s \in Offered(g) :
       /\ s.has /\ Accepts(g, s)
       /\ sess' = [sess EXCEPT ![g] = s]
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, reachBad>>

Older(s) == IF s.has /\ s.age + 1 < Life THEN [s EXCEPT !.age = @ + 1] ELSE None

\* A signed statement stays in its holder's hands after it expires; only P
\* refuses it then.
Kept(s) == IF s.has /\ s.age < Life THEN [s EXCEPT !.age = @ + 1] ELSE s

\* Time passes. Statements age from their signing; a session whose
\* statement expires closes.
Tick ==
  /\ sigK' = Kept(sigK)
  /\ sess' = [g \in Keys |-> Older(sess[g])]
  /\ actAgo' = (IF kaiActive \/ actAgo = Life THEN actAgo ELSE actAgo + 1)
  /\ teamAgo' = (IF kaiInT \/ teamAgo = Life THEN teamAgo ELSE teamAgo + 1)
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, reachBad>>

\* A guest reads. P asks Cedar first.
Read(g) ==
  /\ Decide(g, "read") /\ Flag(g, "read")
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess>>

ReachBounded == ~reachBad
EveReachesNothing == ~Decide("gE", "read")
NoSessionPastExpiry == \A g \in Keys : sess[g].has => sess[g].age < Life

Healthy == ReachBounded /\ EveReachesNothing /\ NoSessionPastExpiry

Next ==
  /\ Healthy
  /\ \/ SignKai \/ Tick
     \/ \E r \in {"none", "read"} : SetShareK(r) \/ SetShareT(r)
     \/ SetKaiActive(FALSE) \/ SetKaiInT(FALSE)
     \/ \E g \in Keys : Present(g) \/ Read(g)

Spec == Init /\ [][Next]_vars
====
