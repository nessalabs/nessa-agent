---- MODULE OrgPublication ----------------------------------------------------
\* Enterprise layer, E0: what each org tells the enterprise about itself, and
\* what the enterprise then sends to every other org.
\*
\* Each org publishes its members, its team names, its directory policy and
\* its `needs` (the people and teams it already shares with), numbered by its
\* own publication revision. Publications can arrive late, out of order or
\* twice. The enterprise keeps the newest per org and computes `view_for(X)`
\* from what it holds. The view is not stored: it is a function of the kept
\* publications, the offers and which orgs are Joined.
\*
\* An offer is X's pointer that it shared something with a person or a team.
\* X makes and withdraws it; the enterprise carries it. The enterprise
\* accepts a need from X only while it holds a live offer from X for it, and
\* drops the need when the offer is withdrawn.
\*
\* Three orgs, three people, one team. o1 holds p1 and may come to need p2,
\* p3 and team t2 of o2. o2 holds p2, who is in t2; o2 starts Listed, may
\* turn Hidden and may leave the enterprise. o3 is Hidden from the start and
\* holds p1 and p3, so a Hidden org holds a person a Listed org also holds,
\* and p3 is never sent to o1.
EXTENDS Integers, Sequences, FiniteSets, TLC

Orgs == {"o1", "o2", "o3"}
People == {"p1", "p2", "p3"}
Teams == {"t2"}
Items == People \cup Teams
Leavers == {"o2"}

\* The team's owning org and its members.
TeamOrg(t) == "o2"
TeamMembers(t) == {"p2"}

\* Design choices; a negative control is one edit.
KeepNewest == TRUE          \* FALSE: an older publication replaces a newer one
CheckJoined == TRUE         \* FALSE: an org that has left still publishes
HidePeople == TRUE          \* FALSE: people of a Hidden org are sent to everyone
RowsOnlyForListed == TRUE   \* FALSE: every membership of a person sent is sent
RowsForNeeds == TRUE        \* FALSE: a needed person's Hidden memberships are held back
TeamsOnlyForListed == TRUE  \* FALSE: team names of a Hidden org are sent
SendNeeded == TRUE          \* FALSE: `needs` is ignored when the view is made
SendTeamMembers == TRUE     \* FALSE: a needed team's members are not sent
CheckOffer == TRUE          \* FALSE: a need is accepted without a live offer
LapseOnWithdraw == TRUE     \* FALSE: a need outlives its withdrawn offer
OfferIsEnough == TRUE       \* FALSE: a need also needs the person found in the view now

VARIABLES
  issued,  \* [Orgs -> Seq(publication)]  owner: each org (index = its revision)
  rev,     \* [Orgs -> revision kept]     owner: the enterprise
  acc,     \* [Orgs -> needs accepted]    owner: the enterprise
  joined,  \* [Orgs -> BOOLEAN]           owner: the enterprise
  offers,  \* [Orgs -> items offered]     owner: each org; carried by the enterprise
  peak,    \* ghost: highest revision ever kept per org
  outside, \* ghost: a publication was kept from an org that is not Joined
  lost,    \* ghost: a need with a live offer was trimmed
  why      \* ghost: reasons the enterprise has refused, trimmed or kept with

vars == <<issued, rev, acc, joined, offers, peak, outside, lost, why>>

Pub(m, pol, n) == [members |-> m, policy |-> pol, needs |-> n]

First(o) ==
  IF o = "o1" THEN Pub({"p1"}, "listed", {})
  ELSE IF o = "o2" THEN Pub({"p2"}, "listed", {})
  ELSE Pub({"p1", "p3"}, "hidden", {})

\* What an org may publish next.
Choices(o) ==
  IF o = "o1" THEN {Pub({"p1"}, "listed", {"p2", "p3", "t2"})}
  ELSE {Pub({"p2"}, "hidden", {})}

Cap(o) == IF o = "o3" THEN 1 ELSE 2

Offerers == {"o1"}

Kept(o) == issued[o][rev[o]]
Mem(o) == Kept(o).members
Listed(o) == Kept(o).policy = "listed"
JoinedPeople == UNION {Mem(o) : o \in {q \in Orgs : joined[q]}}

\* The people a set of needs stands for: the people named, and the members
\* of the teams named while the team's org is Joined.
Covered(n) ==
  (n \cap People)
  \cup UNION {TeamMembers(t) \cap Mem(TeamOrg(t)) :
                t \in {u \in n \cap Teams : joined[TeamOrg(u)]}}

\* ---- view_for(X), computed from what the enterprise holds ----

\* What X gets without its needs.
Found(X) ==
  Mem(X)
  \cup UNION {Mem(o) : o \in {q \in Orgs \ {X} : joined[q] /\ (HidePeople => Listed(q))}}

\* The people X's accepted needs bring in.
NeedPeople(X) ==
  IF ~SendNeeded THEN {}
  ELSE IF SendTeamMembers THEN Covered(acc[X])
  ELSE acc[X] \cap People

ViewPeople(X) == Found(X) \cup (NeedPeople(X) \cap JoinedPeople)

ViewRows(X) ==
  {row \in People \X Orgs :
     /\ row[1] \in Mem(row[2])
     /\ \/ row[2] = X
        \/ /\ joined[row[2]] /\ row[1] \in ViewPeople(X)
           /\ \/ Listed(row[2])
              \/ ~RowsOnlyForListed
              \/ RowsForNeeds /\ row[1] \in NeedPeople(X)}

\* A team is named by the org that owns it.
ViewTeams(X) ==
  {o \in Orgs : o = X \/ (joined[o] /\ (TeamsOnlyForListed => Listed(o)))}

\* What X can point an offer at: a person or a team its view carries now.
Offerable(X) ==
  ((ViewPeople(X) \ Mem(X)) \cap People)
  \cup {t \in Teams : TeamOrg(t) \in ViewTeams(X) \ {X}}

Init ==
  /\ issued = [o \in Orgs |-> <<First(o)>>]
  /\ rev = [o \in Orgs |-> 1]
  /\ acc = [o \in Orgs |-> {}]
  /\ joined = [o \in Orgs |-> TRUE]
  /\ offers = [o \in Orgs |-> {}]
  /\ peak = [o \in Orgs |-> 1]
  /\ outside = FALSE /\ lost = FALSE /\ why = {}

\* An org writes its next publication. It may do so after it has left.
Publish(o, c) ==
  /\ Len(issued[o]) < Cap(o)
  /\ issued' = [issued EXCEPT ![o] = Append(@, c)]
  /\ UNCHANGED <<rev, acc, joined, offers, peak, outside, lost, why>>

\* X shares with a person or team it can see, and makes an offer for it.
MakeOffer(X, i) ==
  /\ X \in Offerers /\ i \in Offerable(X) /\ i \notin offers[X]
  /\ offers' = [offers EXCEPT ![X] = @ \cup {i}]
  /\ UNCHANGED <<issued, rev, acc, joined, peak, outside, lost, why>>

\* X ends that share and withdraws the offer. The need lapses with it, so
\* the next view the enterprise sends X no longer carries it.
Withdraw(X, i) ==
  /\ i \in offers[X]
  /\ offers' = [offers EXCEPT ![X] = @ \ {i}]
  /\ acc' = IF LapseOnWithdraw THEN [acc EXCEPT ![X] = @ \ {i}] ELSE acc
  /\ why' = why \cup (IF i \in acc[X] THEN {"lapse"} ELSE {})
  /\ UNCHANGED <<issued, rev, joined, peak, outside, lost>>

\* Any publication an org ever wrote reaches the enterprise, in any order,
\* any number of times.
Deliver(o, r) ==
  /\ r \in 1..Len(issued[o])
  /\ IF CheckJoined /\ ~joined[o] THEN
       /\ why' = why \cup {"notJoined"}
       /\ UNCHANGED <<rev, acc, peak, outside, lost>>
     ELSE IF KeepNewest /\ r <= rev[o] THEN
       /\ why' = why \cup {"stale"}
       /\ UNCHANGED <<rev, acc, peak, outside, lost>>
     ELSE
       LET pub == issued[o][r]
           ok == {i \in pub.needs :
                    /\ i \in offers[o]
                    /\ (OfferIsEnough \/ i \in Found(o) \cup Teams)}
           take == IF CheckOffer THEN ok ELSE pub.needs
           late == {p \in take \cap People : p \notin Found(o) \cup acc[o]}
       IN /\ rev' = [rev EXCEPT ![o] = r]
          /\ acc' = [acc EXCEPT ![o] = take]
          /\ peak' = [peak EXCEPT ![o] = IF r > @ THEN r ELSE @]
          /\ outside' = (outside \/ ~joined[o])
          /\ lost' = (lost \/ ~(pub.needs \cap offers[o] \subseteq take))
          /\ why' = why \cup (IF take # pub.needs THEN {"need"} ELSE {})
                        \cup (IF late # {} THEN {"history"} ELSE {})
  /\ UNCHANGED <<issued, joined, offers>>

Leave(o) ==
  /\ o \in Leavers /\ joined[o]
  /\ joined' = [joined EXCEPT ![o] = FALSE]
  /\ UNCHANGED <<issued, rev, acc, offers, peak, outside, lost, why>>

Receivers == {X \in Orgs : joined[X]}

\* ---- rules ----

\* The enterprise never replaces a publication with an older one.
PublicationNeverGoesBack == \A o \in Orgs : rev[o] = peak[o]

\* A publication from an org that is not Joined is refused.
OnlyJoinedOrgsPublish == ~outside

\* A person whose only memberships are in Hidden orgs other than X, and who
\* is not covered by X's needs, is not in X's view.
HiddenPeopleNotSent ==
  \A X \in Receivers : \A p \in People :
    ( /\ p \notin Mem(X) /\ p \notin Covered(acc[X])
      /\ \A o \in Orgs \ {X} : (joined[o] /\ p \in Mem(o)) => ~Listed(o) )
    => p \notin ViewPeople(X)

\* X's view carries a membership row for a Hidden org other than X only for
\* a person covered by X's accepted needs.
HiddenMembershipOnlyForNeeds ==
  \A X \in Receivers : \A row \in ViewRows(X) :
    row[2] = X \/ Listed(row[2]) \/ row[1] \in Covered(acc[X])

\* X's view never carries a team name of a Hidden org other than X.
HiddenTeamsNotSent ==
  \A X \in Receivers : \A o \in ViewTeams(X) : o = X \/ Listed(o)

\* A person X's needs cover, by name or as a member of a needed team, is in
\* X's view while they are a member of any Joined org.
NeededPeopleStillSent ==
  \A X \in Receivers : \A p \in Covered(acc[X]) :
    p \in JoinedPeople => p \in ViewPeople(X)

\* X's view carries every Joined membership of a person X's needs cover,
\* Hidden or not, so hiding never ends a share or a visitor session.
NeededMembershipStillSent ==
  \A X \in Receivers : \A p \in Covered(acc[X]) : \A o \in Orgs :
    (joined[o] /\ p \in Mem(o)) => <<p, o>> \in ViewRows(X)

\* Every need the enterprise holds for X has a live offer from X.
NeedsOnlyWithLiveOffer == \A X \in Orgs : acc[X] \subseteq offers[X]

\* A need with a live offer is never trimmed, even if X cannot find that
\* person in its view now.
OfferedNeedsKept == ~lost

\* X receives a Hidden org's row for p only while X has a live offer to p,
\* or to a team of that org p is in.
HiddenNeedsTheirOffer ==
  \A X \in Receivers : \A row \in ViewRows(X) :
    row[2] = X \/ Listed(row[2]) \/ row[1] \in Covered(offers[X])

TypeOK ==
  /\ \A o \in Orgs : Len(issued[o]) \in 1..Cap(o) /\ rev[o] \in 1..Len(issued[o])
  /\ acc \in [Orgs -> SUBSET Items]
  /\ offers \in [Orgs -> SUBSET Items]
  /\ joined \in [Orgs -> BOOLEAN]
  /\ peak \in [Orgs -> 1..3]
  /\ outside \in BOOLEAN /\ lost \in BOOLEAN
  /\ why \subseteq {"notJoined", "stale", "need", "history", "lapse"}

\* A broken variant stops growing once a stored-state rule is broken.
Healthy ==
  /\ ~outside /\ ~lost /\ PublicationNeverGoesBack /\ NeedsOnlyWithLiveOffer
  /\ HiddenNeedsTheirOffer

Next ==
  /\ Healthy
  /\ \/ \E o \in Orgs : \E c \in Choices(o) : Publish(o, c)
     \/ \E o \in Orgs, r \in 1..3 : Deliver(o, r)
     \/ \E o \in Orgs : Leave(o)
     \/ \E X \in Orgs, i \in Items : MakeOffer(X, i) \/ Withdraw(X, i)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoStaleDropped == "stale" \notin why
NoOutsiderRefused == "notJoined" \notin why
NoNeedTrimmed == "need" \notin why
NoNeedLapsed == "lapse" \notin why
NoHiddenPerson == "p2" \in ViewPeople("o1")
NoNeedThroughHiding == ~(~Listed("o2") /\ "p2" \in acc["o1"] /\ joined["o2"])
NoTeamNeedThroughHiding ==
  ~(~Listed("o2") /\ acc["o1"] \cap People = {} /\ "t2" \in acc["o1"]
    /\ <<"p2", "o2">> \in ViewRows("o1"))
NoNeedWithoutHome == ~("p2" \in acc["o1"] /\ "p2" \notin JoinedPeople)
NoRowHeldBack == ~("p1" \in ViewPeople("o2") /\ <<"p1", "o3">> \notin ViewRows("o2"))
NoNeededHiddenRow == ~(<<"p2", "o2">> \in ViewRows("o1") /\ ~Listed("o2"))
\* o1 offered p2 while o2 was Listed, but o2's Hidden publication arrived
\* before o1's need. The need is kept because the offer is live.
NoNeedFromHistory == "history" \notin why

Witness == TRUE
=============================================================================
