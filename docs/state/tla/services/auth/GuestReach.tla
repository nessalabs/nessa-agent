---------------- MODULE GuestReach ----------------
\* Finite safety abstraction of what a guest reaches on someone's own
\* gateway P once enrolled. Kai's guest key gK and Eve's gE are each linked
\* to the person the org's gateway O signed for at enrollment (GuestEnroll.tla
\* follows how). Nothing on P is shared with Eve.
\*
\* Authorities, each read where it is used and never copied:
\* - O's registry: whether Kai is in team T now (`kaiInT`), read only when O
\*   signs a team statement;
\* - P's grant store: the share naming Kai (`shareK`), the one naming T
\*   (`shareT`), and the owner's consent to pay for use (`consent`);
\* - O's team statement, held on P per guest key until it expires (`stmt`).
\*   P keeps nothing past its expiry.
\* The chat's agent is taken to run on an API key (SharedUseCredential.tla).
\*
\* Time moves in ticks. A statement lives `Life` ticks, so a team change at O
\* reaches P no later than the statement P holds expires.

EXTENDS Naturals

Life == 2
Keys == {"gK", "gE"}
Roles == {"none", "read", "drive"}
Link(g) == IF g = "gK" THEN "kai" ELSE "eve"

VARIABLES shareK, shareT, consent, kaiInT, removedAgo, stmt, turn, reachBad

vars == <<shareK, shareT, consent, kaiInT, removedAgo, stmt, turn, reachBad>>

Covers(role, want) == CASE want = "read" -> role \in {"read", "drive"}
                        [] want = "drive" -> role = "drive"

PaidWith(c, want) == want = "drive" => c

\* The rule, as O and the owner mean it, allowing the bounded lag of a team
\* change: Kai, through Kai's own share, or through T while Kai is in T or
\* left it less than a statement's life ago.
Truth(g, want) ==
  /\ Link(g) = "kai"
  /\ (Covers(shareK, want) \/ (Covers(shareT, want) /\ (kaiInT \/ removedAgo < Life)))
  /\ PaidWith(consent, want)

Live(g) == stmt[g].has /\ stmt[g].age < Life

\* What P asks Cedar: the guest's parents are its linked person and, while a
\* statement is live, the teams O signed for that guest key.
DecideWith(sk, st, c, g, want) ==
  /\ ( (Link(g) = "kai" /\ Covers(sk, want))
       \/ (Covers(st, want) /\ Live(g) /\ stmt[g].inT) )
  /\ PaidWith(c, want)

Decide(g, want) == DecideWith(shareK, shareT, consent, g, want)

NoStmt == [has |-> FALSE, inT |-> FALSE, age |-> 0]

TypeOK ==
  /\ shareK \in Roles /\ shareT \in Roles
  /\ consent \in BOOLEAN
  /\ kaiInT \in BOOLEAN /\ removedAgo \in 0..Life
  /\ stmt \in [Keys -> [has: BOOLEAN, inT: BOOLEAN, age: 0..Life]]
  /\ turn \in BOOLEAN /\ reachBad \in BOOLEAN

Init ==
  /\ shareK = "none" /\ shareT = "none" /\ consent = FALSE
  /\ kaiInT = TRUE /\ removedAgo = Life
  /\ stmt = [g \in Keys |-> NoStmt]
  /\ turn = FALSE /\ reachBad = FALSE

\* Someone in the owner shares with Kai or with T, or changes or removes it.
\* Use records the owner's consent to pay in the same write. A write stops a
\* turn P would no longer let drive.
SetShareK(r) ==
  /\ shareK # r /\ shareK' = r
  /\ consent' = (IF r = "drive" THEN TRUE ELSE consent)
  /\ turn' = (turn /\ DecideWith(r, shareT, consent', "gK", "drive"))
  /\ UNCHANGED <<shareT, kaiInT, removedAgo, stmt, reachBad>>

SetShareT(r) ==
  /\ shareT # r /\ shareT' = r
  /\ consent' = (IF r = "drive" THEN TRUE ELSE consent)
  /\ turn' = (turn /\ DecideWith(shareK, r, consent', "gK", "drive"))
  /\ UNCHANGED <<shareK, kaiInT, removedAgo, stmt, reachBad>>

\* The owner withdraws consent to pay; a running turn stops.
Withdraw ==
  /\ consent /\ consent' = FALSE /\ turn' = FALSE
  /\ UNCHANGED <<shareK, shareT, kaiInT, removedAgo, stmt, reachBad>>

\* An org admin removes Kai from T, or adds Kai back. Nothing reaches P.
SetKaiInT(b) ==
  /\ kaiInT # b /\ kaiInT' = b
  /\ removedAgo' = (IF b THEN Life ELSE 0)
  /\ UNCHANGED <<shareK, shareT, consent, stmt, turn, reachBad>>

\* O signs a fresh team statement for the person of the key that asks, and
\* the guest's session hands it to P, which keeps the newest.
Attest(g) ==
  /\ stmt' = [stmt EXCEPT ![g] = [has |-> TRUE,
                                  inT |-> (Link(g) = "kai" /\ kaiInT),
                                  age |-> 0]]
  /\ UNCHANGED <<shareK, shareT, consent, kaiInT, removedAgo, turn, reachBad>>

\* Time passes. A statement that reaches its life is dropped, and a turn
\* resting on it stops at its next check.
Tick ==
  /\ stmt' = [g \in Keys |->
                IF stmt[g].has /\ stmt[g].age + 1 < Life
                THEN [stmt[g] EXCEPT !.age = @ + 1]
                ELSE NoStmt]
  /\ removedAgo' = (IF kaiInT \/ removedAgo = Life THEN removedAgo ELSE removedAgo + 1)
  /\ UNCHANGED <<shareK, shareT, consent, kaiInT, turn, reachBad>>

\* Kai's guest starts a turn on the chat.
StartTurn ==
  /\ ~turn /\ Decide("gK", "drive")
  /\ turn' = TRUE
  /\ reachBad' = (reachBad \/ ~Truth("gK", "drive"))
  /\ UNCHANGED <<shareK, shareT, consent, kaiInT, removedAgo, stmt>>

\* A call of that turn asks again. Refused, the turn stops.
Check ==
  /\ turn
  /\ IF Decide("gK", "drive")
     THEN /\ reachBad' = (reachBad \/ ~Truth("gK", "drive")) /\ turn' = TRUE
     ELSE /\ turn' = FALSE /\ reachBad' = reachBad
  /\ UNCHANGED <<shareK, shareT, consent, kaiInT, removedAgo, stmt>>

\* A guest reads. P asks first.
Read(g) ==
  /\ Decide(g, "read")
  /\ reachBad' = (reachBad \/ ~Truth(g, "read"))
  /\ UNCHANGED <<shareK, shareT, consent, kaiInT, removedAgo, stmt, turn>>

Healthy ==
  /\ ~reachBad /\ ~Decide("gE", "read")
  /\ \A g \in Keys : stmt[g].has => stmt[g].age < Life
  /\ turn => consent

Next ==
  /\ Healthy
  /\ \/ Withdraw \/ Tick \/ StartTurn \/ Check
     \/ \E r \in Roles : SetShareK(r) \/ SetShareT(r)
     \/ \E b \in BOOLEAN : SetKaiInT(b)
     \/ \E g \in Keys : Attest(g) \/ Read(g)

Spec == Init /\ [][Next]_vars

\* A guest reaches the chat only as far as the rule allows, with the team
\* lag bounded by a statement's life.
ReachBounded == ~reachBad

\* Nothing on P is shared with Eve, so her guest never reads.
EveReachesNothing == ~Decide("gE", "read")

\* P never holds a team statement past its life.
NoTeamReachAfterExpiry == \A g \in Keys : stmt[g].has => stmt[g].age < Life

\* A running turn has the owner's consent to pay.
DriveOnlyPaid == turn => consent
====
