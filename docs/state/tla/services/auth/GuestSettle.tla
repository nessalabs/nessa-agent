---------------- MODULE GuestSettle ----------------
\* Finite safety abstraction of a turn a guest session starts on someone's
\* own gateway P, and what stops it. Kai holds guest key gK; O signs session
\* statements for Kai from its registry; P checks them (GuestSession.tla
\* follows those checks against other holders' statements). A turn rests on
\* the statement the session holds: when a newer statement takes a team
\* away, when the statement expires, when a share changes and when the
\* owner unlinks P, the turn stops in that same step.
\*
\* Authorities, each read where it is used and never copied:
\* - O's registry: whether Kai is in the org (`kaiActive`) and in team T
\*   (`kaiInT`), read only when O signs;
\* - P's registry: whether P is linked to O's org (`linked`);
\* - P's grant store: the share naming Kai (`shareK`) and the one naming T
\*   (`shareT`), both org-qualified, so unlinking removes them;
\* - the statement each session holds (`sess`), the newest P verified,
\*   dropped at its expiry with the session.
\* Time moves in ticks; a statement lives `Life` ticks from its signing.

EXTENDS Naturals

Life == 2
Keys == {"gK"}
Roles == {"none", "read", "drive"}
Holder(g) == IF g = "gK" THEN "kai" ELSE "eve"

VARIABLES linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo,
          sigK, sess, turn, reachBad

vars == <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo,
          sigK, sess, turn, reachBad>>

Covers(role, want) == CASE want = "read" -> role \in {"read", "drive"}
                        [] want = "drive" -> role = "drive"

None == [has |-> FALSE, signer |-> "X", key |-> "gK", person |-> "kai",
         inT |-> FALSE, active |-> FALSE, age |-> 0]

Stmt == [has: BOOLEAN, signer: {"X", "Y"}, key: {"gK", "gE"}, person: {"kai", "eve"},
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
  /\ turn \in BOOLEAN /\ reachBad \in BOOLEAN

Init ==
  /\ linked = TRUE /\ shareK = "none" /\ shareT = "none"
  /\ kaiActive = TRUE /\ kaiInT = TRUE /\ actAgo = Life /\ teamAgo = Life
  /\ sigK = None /\ sess = [g \in Keys |-> None]
  /\ turn = FALSE /\ reachBad = FALSE

Flag(g, want) ==
  /\ reachBad' = (reachBad \/ ~Truth(g, want))

\* Someone in the owner shares with Kai or T, or changes or removes it. A
\* write stops a turn it no longer lets drive.
SetShareK(r) ==
  /\ linked /\ shareK # r /\ shareK' = r
  /\ turn' = (turn /\ DecideWith(r, shareT, "gK", "drive"))
  /\ UNCHANGED <<linked, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess, reachBad>>

SetShareT(r) ==
  /\ linked /\ shareT # r /\ shareT' = r
  /\ turn' = (turn /\ DecideWith(shareK, r, "gK", "drive"))
  /\ UNCHANGED <<linked, shareK, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess, reachBad>>

\* The owner unlinks P from the org: shares naming the org's people and
\* teams go, and every guest session closes, in one write.
Unlink ==
  /\ linked /\ linked' = FALSE
  /\ shareK' = "none" /\ shareT' = "none"
  /\ sess' = [g \in Keys |-> None] /\ turn' = FALSE
  /\ UNCHANGED <<kaiActive, kaiInT, actAgo, teamAgo, sigK, reachBad>>

Link ==
  /\ ~linked /\ linked' = TRUE
  /\ UNCHANGED <<shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess, turn, reachBad>>

\* An org admin removes Kai from the org or T, or adds Kai back. Nothing
\* reaches P.
SetKaiActive(b) ==
  /\ kaiActive # b /\ kaiActive' = b
  /\ actAgo' = (IF b THEN Life ELSE 0)
  /\ UNCHANGED <<linked, shareK, shareT, kaiInT, teamAgo, sigK, sess, turn, reachBad>>

SetKaiInT(b) ==
  /\ kaiInT # b /\ kaiInT' = b
  /\ teamAgo' = (IF b THEN Life ELSE 0)
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, actAgo, sigK, sess, turn, reachBad>>

\* O signs a session statement for Kai's key, from its registry now. It
\* signs only for an active member.
SignKai ==
  /\ kaiActive
  /\ sigK' = [has |-> TRUE, signer |-> "X", key |-> "gK", person |-> "kai",
              inT |-> kaiInT, active |-> TRUE, age |-> 0]
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sess, turn, reachBad>>

\* A session hands P a statement; P keeps it only if it accepts it. Kai's
\* session presents Kai's latest, perhaps late. Eve's presents Kai's
\* (stolen), one another org's key signed claiming she is Kai in T, or her
\* own, which O signs for her as she is.
Offered(g) == {sigK}

\* A newer statement can take a team away, so taking one is a settle wake
\* too: a turn it no longer lets drive stops in the same step.
Present(g) ==
  /\ linked
  /\ \E s \in Offered(g) :
       /\ s.has /\ Accepts(g, s)
       /\ sess' = [sess EXCEPT ![g] = s]
       /\ turn' = (turn /\ (g # "gK" \/
                     (s.active /\ ( (s.person = "kai" /\ Covers(shareK, "drive"))
                                    \/ (Covers(shareT, "drive") /\ s.inT) ))))
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, reachBad>>

Older(s) == IF s.has /\ s.age + 1 < Life THEN [s EXCEPT !.age = @ + 1] ELSE None

\* Time passes. Statements age from their signing; a session whose
\* statement expires closes, and the settle task wakes at that expiry and
\* stops a turn nothing still lets drive.
Tick ==
  /\ sigK' = Older(sigK)
  /\ sess' = [g \in Keys |-> Older(sess[g])]
  /\ actAgo' = (IF kaiActive \/ actAgo = Life THEN actAgo ELSE actAgo + 1)
  /\ teamAgo' = (IF kaiInT \/ teamAgo = Life THEN teamAgo ELSE teamAgo + 1)
  /\ turn' = (turn /\ linked /\ sess'["gK"].has /\ sess'["gK"].active
              /\ ( (sess'["gK"].person = "kai" /\ Covers(shareK, "drive"))
                   \/ (Covers(shareT, "drive") /\ sess'["gK"].inT) ))
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, reachBad>>

StartTurn ==
  /\ ~turn /\ Decide("gK", "drive")
  /\ turn' = TRUE /\ Flag("gK", "drive")
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess>>

Check ==
  /\ turn
  /\ IF Decide("gK", "drive")
     THEN Flag("gK", "drive") /\ turn' = TRUE
     ELSE turn' = FALSE /\ UNCHANGED reachBad
  /\ UNCHANGED <<linked, shareK, shareT, kaiActive, kaiInT, actAgo, teamAgo, sigK, sess>>

ReachBounded == ~reachBad
NoSessionPastExpiry == \A g \in Keys : sess[g].has => sess[g].age < Life
TurnRestsOnLiveReach == turn => Decide("gK", "drive")
OrgSharesGoneWhenUnlinked == ~linked => (shareK = "none" /\ shareT = "none" /\ ~turn)

Healthy == ReachBounded /\ NoSessionPastExpiry
           /\ TurnRestsOnLiveReach /\ OrgSharesGoneWhenUnlinked

Next ==
  /\ Healthy
  /\ \/ Unlink \/ SignKai \/ Tick \/ StartTurn \/ Check
     \/ \E r \in {"none", "drive"} : SetShareK(r)
     \/ \E r \in Roles : SetShareT(r)
     \/ \E b \in BOOLEAN : SetKaiActive(b) \/ SetKaiInT(b)
     \/ Present("gK")

Spec == Init /\ [][Next]_vars
====
